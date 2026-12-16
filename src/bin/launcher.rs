#![windows_subsystem = "windows"]
// AetherBlock Launcher: installs / updates / starts the game.
//
// Folder layout (next to the launcher exe):
//   game/AetherBlock.exe      installed game (saves & settings live here too)
//   game/version.txt          installed version
//   updates/latest.txt        "version=X.Y.Z", "file=...exe", then "---" and the changelog
//   updates/<file>.exe        the new build

#[path = "../atlas.rs"]
#[allow(dead_code)]
mod atlas;
#[path = "../blocks.rs"]
#[allow(dead_code)]
mod blocks;
#[path = "../ui.rs"]
#[allow(dead_code)]
mod ui;

use miniquad::*;
use std::path::PathBuf;
use ui::Batch;

const VS: &str = r#"#version 140
in vec2 in_pos;
in vec2 in_uv;
in vec4 in_col;
uniform vec4 screen;
out vec2 v_uv;
out vec4 v_col;
void main() {
    vec2 p = in_pos / screen.xy * 2.0 - 1.0;
    gl_Position = vec4(p.x, -p.y, 0.0, 1.0);
    v_uv = in_uv;
    v_col = in_col;
}
"#;
const FS: &str = r#"#version 140
in vec2 v_uv;
in vec4 v_col;
uniform sampler2D tex;
out vec4 frag;
void main() {
    vec4 c = texture(tex, v_uv) * v_col;
    if (c.a < 0.01) discard;
    frag = c;
}
"#;

#[repr(C)]
struct U {
    screen: [f32; 4],
}

#[derive(Clone)]
struct Latest {
    version: String,
    file: String,
    notes: Vec<String>,
    size: u64,
    remote: bool,
}

enum Msg {
    Remote(Option<Latest>),
    Downloaded(Result<Latest, String>),
}

fn base_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

fn parse_ver(v: &str) -> (u32, u32, u32) {
    let mut it = v.trim().trim_start_matches('v').split('.').map(|x| x.trim().parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// where online updates are published (GitHub repository, "release" folder)
const REMOTE_BASE: &str = "https://raw.githubusercontent.com/zGokuX/aetherblock/main/release/";

fn parse_latest(txt: &str, remote: bool) -> Option<Latest> {
    let mut version = String::new();
    let mut file = String::new();
    let mut size = 0u64;
    let mut notes = Vec::new();
    let mut in_notes = false;
    for line in txt.lines() {
        if in_notes {
            notes.push(line.to_string());
        } else if line.trim() == "---" {
            in_notes = true;
        } else if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "version" => version = v.trim().to_string(),
                "file" => file = v.trim().to_string(),
                "size" => size = v.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    if version.is_empty() || file.is_empty() || file.contains('/') || file.contains('\\') || file.contains("..") {
        return None;
    }
    Some(Latest { version, file, notes, size, remote })
}

fn read_latest() -> Option<Latest> {
    let txt = std::fs::read_to_string(base_dir().join("updates").join("latest.txt")).ok()?;
    parse_latest(&txt, false)
}

/// download a URL to a file using the curl.exe that ships with Windows 10/11
fn download(url: &str, dest: &std::path::Path) -> Result<(), String> {
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-sSfL", "--max-time", "300", "-o"]).arg(dest).arg(url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    match cmd.status() {
        Ok(st) if st.success() => Ok(()),
        Ok(st) => Err(format!("download failed ({})", st)),
        Err(e) => Err(format!("curl not available: {}", e)),
    }
}

fn fetch_remote() -> Option<Latest> {
    let dir = base_dir().join("updates");
    let _ = std::fs::create_dir_all(&dir);
    let tmp = dir.join("remote_latest.txt");
    let _ = std::fs::remove_file(&tmp);
    // cache-buster so a fresh copy is fetched
    let url = format!("{}latest.txt?t={}", REMOTE_BASE, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    download(&url, &tmp).ok()?;
    let txt = std::fs::read_to_string(&tmp).ok()?;
    parse_latest(&txt, true)
}

fn installed() -> Option<String> {
    let g = base_dir().join("game");
    if !g.join("AetherBlock.exe").exists() {
        return None;
    }
    Some(std::fs::read_to_string(g.join("version.txt")).map(|s| s.trim().to_string()).unwrap_or_else(|_| "0.0.0".into()))
}

#[derive(Clone, Copy, PartialEq)]
enum Btn {
    Play,
    Update,
    Folder,
}

struct Launcher {
    ctx: Box<dyn RenderingBackend>,
    pipe: Pipeline,
    vb: BufferId,
    ib: BufferId,
    font: TextureId,
    atlas: TextureId,
    size: (f32, f32),
    mouse: (f32, f32),
    t: f64,
    start: f64,
    installed: Option<String>,
    latest: Option<Latest>,
    status: (String, [f32; 4]),
    scan_t: f64,
    remote: Option<Latest>,
    remote_t: f64,
    online: Option<bool>,
    busy: bool,
    tx: std::sync::mpsc::Sender<Msg>,
    rx: std::sync::mpsc::Receiver<Msg>,
    scroll: f32,
}

impl Launcher {
    fn new() -> Self {
        let mut ctx = window::new_rendering_backend();
        let sh = ctx
            .new_shader(
                ShaderSource::Glsl { vertex: VS, fragment: FS },
                ShaderMeta { images: vec!["tex".into()], uniforms: UniformBlockLayout { uniforms: vec![UniformDesc::new("screen", UniformType::Float4)] } },
            )
            .expect("shader");
        let pipe = ctx.new_pipeline(
            &[BufferLayout { stride: 32, ..Default::default() }],
            &[VertexAttribute::new("in_pos", VertexFormat::Float2), VertexAttribute::new("in_uv", VertexFormat::Float2), VertexAttribute::new("in_col", VertexFormat::Float4)],
            sh,
            PipelineParams {
                color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
                ..Default::default()
            },
        );
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<f32>(20000 * 4 * 8));
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Stream, BufferSource::empty::<u32>(20000 * 6));
        let font = ctx.new_texture_from_rgba8(ui::FONT_W as u16, ui::FONT_H as u16, &ui::font_texture());
        ctx.texture_set_filter(font, FilterMode::Nearest, MipmapFilterMode::None);
        let (apx, _) = atlas::build();
        let atlas = ctx.new_texture_from_rgba8(atlas::ATLAS as u16, atlas::ATLAS as u16, &apx);
        ctx.texture_set_filter(atlas, FilterMode::Nearest, MipmapFilterMode::None);
        let now = date::now();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut l = Launcher {
            ctx,
            pipe,
            vb,
            ib,
            font,
            atlas,
            size: window::screen_size(),
            mouse: (0.0, 0.0),
            t: 0.0,
            start: now,
            installed: None,
            latest: None,
            status: (String::new(), [1.0; 4]),
            scan_t: 0.0,
            remote: None,
            remote_t: -1000.0,
            online: None,
            busy: false,
            tx,
            rx,
            scroll: 0.0,
        };
        l.rescan();
        l
    }

    fn rescan(&mut self) {
        self.installed = installed();
        let local = read_latest();
        self.latest = match (local, self.remote.clone()) {
            (Some(a), Some(b)) => Some(if parse_ver(&b.version) > parse_ver(&a.version) { b } else { a }),
            (a, b) => a.or(b),
        };
    }

    fn check_online(&mut self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Remote(fetch_remote()));
        });
    }

    fn update_available(&self) -> bool {
        match (&self.installed, &self.latest) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(i), Some(l)) => parse_ver(&l.version) > parse_ver(i),
        }
    }

    fn sc(&self) -> f32 {
        (self.size.1 / 300.0).clamp(1.5, 4.0).round()
    }

    fn buttons(&self) -> Vec<(Btn, f32, f32, f32, f32)> {
        let (w, h) = self.size;
        let u = self.sc();
        let bw = 120.0 * u;
        let bh = 26.0 * u;
        let x = w - bw - 20.0 * u;
        let y = h - bh - 20.0 * u;
        vec![
            (Btn::Play, x, y, bw, bh),
            (Btn::Update, x - bw - 8.0 * u, y, bw, bh),
            (Btn::Folder, 20.0 * u, y + bh - 14.0 * u, 90.0 * u, 14.0 * u),
        ]
    }

    fn set_status(&mut self, s: &str, c: [f32; 4]) {
        self.status = (s.to_string(), c);
    }

    fn start_update(&mut self) {
        let Some(l) = self.latest.clone() else { return };
        let src = base_dir().join("updates").join(&l.file);
        let have = std::fs::metadata(&src).map(|m| l.size == 0 || m.len() == l.size).unwrap_or(false);
        if l.remote && !have {
            self.busy = true;
            self.set_status(&format!("Downloading v{}...", l.version), [1.0, 1.0, 1.0, 1.0]);
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let part = src.with_extension("part");
                let res = download(&format!("{}{}", REMOTE_BASE, l.file), &part).and_then(|_| {
                    let len = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    let mut head = [0u8; 2];
                    let ok_mz = std::fs::File::open(&part).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).is_ok() && &head == b"MZ";
                    if !ok_mz || (l.size > 0 && len != l.size) {
                        let _ = std::fs::remove_file(&part);
                        return Err("downloaded file is damaged, try again".into());
                    }
                    std::fs::rename(&part, &src).map_err(|e| e.to_string())
                });
                let _ = tx.send(Msg::Downloaded(res.map(|_| l)));
            });
        } else {
            self.do_update();
        }
    }

    fn do_update(&mut self) {
        let Some(l) = self.latest.clone() else { return };
        let base = base_dir();
        let src = base.join("updates").join(&l.file);
        let game = base.join("game");
        let _ = std::fs::create_dir_all(&game);
        let tmp = game.join("AetherBlock.exe.new");
        let dst = game.join("AetherBlock.exe");
        if let Err(e) = std::fs::copy(&src, &tmp) {
            self.set_status(&format!("Update failed: {}", e), [1.0, 0.5, 0.5, 1.0]);
            return;
        }
        if dst.exists() {
            let old = game.join("AetherBlock.exe.old");
            let _ = std::fs::remove_file(&old);
            if std::fs::rename(&dst, &old).is_err() {
                let _ = std::fs::remove_file(&tmp);
                self.set_status("Close AetherBlock before updating", [1.0, 0.7, 0.4, 1.0]);
                return;
            }
        }
        if let Err(e) = std::fs::rename(&tmp, &dst) {
            self.set_status(&format!("Update failed: {}", e), [1.0, 0.5, 0.5, 1.0]);
            return;
        }
        let _ = std::fs::write(game.join("version.txt"), &l.version);
        let _ = std::fs::write(game.join("changelog.txt"), l.notes.join("\n"));
        let _ = std::fs::remove_file(game.join("AetherBlock.exe.old"));
        self.rescan();
        self.set_status(&format!("Updated to v{} - ready to play!", l.version), [0.5, 1.0, 0.7, 1.0]);
    }

    fn play(&mut self) {
        let game = base_dir().join("game");
        let exe = game.join("AetherBlock.exe");
        if !exe.exists() {
            self.set_status("Game not installed yet - click Install", [1.0, 0.7, 0.4, 1.0]);
            return;
        }
        match std::process::Command::new(&exe).current_dir(&game).spawn() {
            Ok(_) => window::order_quit(),
            Err(e) => self.set_status(&format!("Could not start the game: {}", e), [1.0, 0.5, 0.5, 1.0]),
        }
    }

    fn iso(&self, b: &mut Batch, id: u8, cx: f32, cy: f32, s: f32, a: f32) {
        let d = blocks::def(id);
        let ts = 1.0 / atlas::PER_ROW as f32;
        let e = 0.5 / atlas::ATLAS as f32;
        let uvq = |tile: u8| {
            let (u, v) = atlas::tile_uv(tile);
            [[u + e, v + e], [u + ts - e, v + e], [u + ts - e, v + ts - e], [u + e, v + ts - e]]
        };
        let k = 0.866 * s;
        b.quad([[cx, cy - s], [cx + k, cy - s * 0.5], [cx, cy], [cx - k, cy - s * 0.5]], uvq(d.tex[0]), [1.0, 1.0, 1.0, a]);
        let q = uvq(d.tex[1]);
        b.quad([[cx - k, cy - s * 0.5], [cx, cy], [cx, cy + s], [cx - k, cy + s * 0.5]], q, [0.75, 0.75, 0.8, a]);
        b.quad([[cx, cy], [cx + k, cy - s * 0.5], [cx + k, cy + s * 0.5], [cx, cy + s]], q, [0.55, 0.55, 0.65, a]);
    }

    fn grad(b: &mut Batch, x: f32, y: f32, w: f32, h: f32, top: [f32; 4], bot: [f32; 4]) {
        let bi = (b.v.len() / 8) as u32;
        let u = 2.0 / ui::FONT_W as f32;
        let v = 60.0 / ui::FONT_H as f32;
        for (p, c) in [([x, y], top), ([x + w, y], top), ([x + w, y + h], bot), ([x, y + h], bot)] {
            b.v.extend_from_slice(&[p[0], p[1], u, v, c[0], c[1], c[2], c[3]]);
        }
        b.i.extend_from_slice(&[bi, bi + 1, bi + 2, bi, bi + 2, bi + 3]);
    }

    fn flush(&mut self, b: &Batch, tex: TextureId) {
        if b.i.is_empty() {
            return;
        }
        let n = b.i.len().min(20000 * 6);
        self.ctx.buffer_update(self.vb, BufferSource::slice(&b.v[..b.v.len().min(20000 * 4 * 8)]));
        self.ctx.buffer_update(self.ib, BufferSource::slice(&b.i[..n]));
        self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.vb], index_buffer: self.ib, images: vec![tex] });
        self.ctx.draw(0, n as i32, 1);
    }
}

impl EventHandler for Launcher {
    fn update(&mut self) {
        self.t = date::now() - self.start;
        if self.t - self.remote_t > 300.0 {
            self.remote_t = self.t;
            self.check_online();
        }
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Remote(r) => {
                    self.online = Some(r.is_some());
                    if r.is_some() {
                        self.remote = r;
                    }
                    self.rescan();
                }
                Msg::Downloaded(res) => {
                    self.busy = false;
                    match res {
                        Ok(_) => self.do_update(),
                        Err(e) => self.set_status(&format!("Update failed: {}", e), [1.0, 0.5, 0.5, 1.0]),
                    }
                }
            }
        }
        if self.t - self.scan_t > 2.0 {
            self.scan_t = self.t;
            self.rescan();
        }
    }

    fn draw(&mut self) {
        let (w, h) = self.size;
        let u = self.sc();
        let t = self.t as f32;
        let mut bg = Batch::default();
        let mut icons = Batch::default();
        let mut fg = Batch::default();

        // sky gradient + drifting blocks
        Self::grad(&mut bg, 0.0, 0.0, w, h, [0.10, 0.12, 0.30, 1.0], [0.35, 0.18, 0.45, 1.0]);
        Self::grad(&mut bg, 0.0, h * 0.6, w, h * 0.4, [0.0, 0.0, 0.0, 0.0], [0.03, 0.02, 0.08, 0.7]);
        let ids = [1u8, 3, 26, 6, 25, 9, 27, 16, 10, 33];
        for i in 0..14 {
            let fi = i as f32;
            let sp = 8.0 + (fi * 7.3) % 11.0;
            let x = ((fi * 137.0 + t * sp) % (w + 200.0)) - 100.0;
            let y = h * 0.15 + (fi * 53.0) % (h * 0.55) + (t * 0.8 + fi).sin() * 8.0;
            let s = (10.0 + (fi * 13.0) % 16.0) * u * 0.6;
            self.iso(&mut icons, ids[i % ids.len()], x, y, s, 0.35 + (fi % 3.0) * 0.15);
        }

        // title
        let ts = 5.0 * u;
        let title = "AETHERBLOCK";
        let tw = Batch::text_width(title, ts);
        let glow = 0.85 + 0.15 * (t * 2.0).sin();
        fg.text(title, 20.0 * u + ts * 0.5, 16.0 * u + ts * 0.5, ts, [0.05, 0.0, 0.15, 0.8]);
        fg.text(title, 20.0 * u, 16.0 * u, ts, [0.45 * glow, 0.95 * glow, 1.0, 1.0]);
        fg.text_s("Launcher", 20.0 * u + tw + 8.0 * u, 16.0 * u + ts * 7.0 - 7.0 * u, u, [0.85, 0.75, 1.0, 1.0]);

        // info panel
        let px = 20.0 * u;
        let py = 16.0 * u + ts * 7.0 + 14.0 * u;
        let pw = w - 40.0 * u;
        let ph = h - py - 60.0 * u;
        fg.rect(px, py, pw, ph, [0.04, 0.035, 0.09, 0.82]);
        let bc = [0.35, 0.8, 0.95, 0.55];
        fg.rect(px, py, pw, u, bc);
        fg.rect(px, py + ph - u, pw, u, bc);
        fg.rect(px, py, u, ph, bc);
        fg.rect(px + pw - u, py, u, ph, bc);

        let inst = self.installed.clone().map(|v| format!("v{}", v)).unwrap_or_else(|| "not installed".into());
        let avail = self.latest.as_ref().map(|l| format!("v{}", l.version)).unwrap_or_else(|| "-".into());
        let ux = px + 10.0 * u;
        let mut y = py + 10.0 * u;
        fg.text_s("Installed:", ux, y, u, [0.6, 0.95, 1.0, 1.0]);
        fg.text_s(&inst, ux + 70.0 * u, y, u, [1.0, 1.0, 1.0, 1.0]);
        fg.text_s("Latest:", ux + 170.0 * u, y, u, [0.6, 0.95, 1.0, 1.0]);
        let newer = self.update_available();
        fg.text_s(&avail, ux + 220.0 * u, y, u, if newer { [0.5, 1.0, 0.7, 1.0] } else { [1.0, 1.0, 1.0, 1.0] });
        let (os, oc) = match self.online {
            None => ("checking online...", [0.8, 0.8, 0.9, 0.8]),
            Some(true) => ("online", [0.5, 1.0, 0.7, 0.9]),
            Some(false) => ("offline", [1.0, 0.7, 0.5, 0.9]),
        };
        fg.text_s(os, px + pw - Batch::text_width(os, u) - 10.0 * u, y, u, oc);
        if newer {
            let a = 0.6 + 0.4 * (t * 4.0).sin();
            fg.text_s("NEW UPDATE AVAILABLE!", ux + 280.0 * u, y, u, [0.5, 1.0, 0.7, a]);
        }
        y += 14.0 * u;
        fg.rect(ux, y, pw - 20.0 * u, u.max(1.0), [0.35, 0.5, 0.7, 0.5]);
        y += 6.0 * u;
        fg.text_s("What's new", ux, y, u, [0.85, 0.75, 1.0, 1.0]);
        y += 12.0 * u;
        let raw: Vec<String> = if let Some(l) = &self.latest {
            l.notes.clone()
        } else {
            std::fs::read_to_string(base_dir().join("game").join("changelog.txt")).map(|s| s.lines().map(|x| x.to_string()).collect()).unwrap_or_default()
        };
        let line_h = 10.0 * u;
        let max_lines = ((py + ph - 8.0 * u - y) / line_h).max(1.0) as usize;
        let max_chars = ((pw - 30.0 * u) / (6.0 * u)) as usize;
        // word wrap
        let mut notes: Vec<String> = Vec::new();
        for line in raw {
            let indent = if line.starts_with("- ") { "  " } else { "" };
            let mut cur = String::new();
            for word in line.split(' ') {
                if cur.chars().count() + word.chars().count() + 1 > max_chars && !cur.is_empty() {
                    notes.push(cur);
                    cur = indent.to_string();
                }
                if !cur.is_empty() && !cur.ends_with(' ') {
                    cur.push(' ');
                }
                cur.push_str(word);
            }
            notes.push(cur);
        }
        let start = (self.scroll as usize).min(notes.len().saturating_sub(max_lines));
        let mut shown = 0;
        for line in notes.iter().skip(start) {
            if shown >= max_lines {
                break;
            }
            let mut l = line.clone();
            if l.chars().count() > max_chars {
                l = l.chars().take(max_chars.saturating_sub(3)).collect::<String>() + "...";
            }
            let c = if l.starts_with('v') || l.starts_with('#') { [0.6, 0.95, 1.0, 1.0] } else { [0.92, 0.92, 1.0, 0.95] };
            fg.text_s(&l, ux, y, u, c);
            y += line_h;
            shown += 1;
        }

        // buttons
        for (b, x, by, bw, bh) in self.buttons() {
            let hover = self.mouse.0 >= x && self.mouse.0 < x + bw && self.mouse.1 >= by && self.mouse.1 < by + bh;
            let (label, enabled, accent) = match b {
                Btn::Play => ("PLAY", self.installed.is_some(), [0.25, 0.75, 0.5, 1.0]),
                Btn::Update => (
                    if self.busy { "DOWNLOADING" } else if self.installed.is_none() { "INSTALL" } else if newer { "UPDATE" } else { "UP TO DATE" },
                    newer && !self.busy,
                    [0.3, 0.55, 0.95, 1.0],
                ),
                Btn::Folder => ("Open game folder", true, [0.3, 0.3, 0.45, 1.0]),
            };
            let pulse = if b == Btn::Update && newer { 0.15 * (t * 3.0).sin() } else { 0.0 };
            let col = if !enabled {
                [0.15, 0.15, 0.2, 0.85]
            } else if hover {
                [accent[0] * 1.25, accent[1] * 1.25, accent[2] * 1.25, 1.0]
            } else {
                [accent[0] + pulse, accent[1] + pulse, accent[2] + pulse, 0.95]
            };
            fg.rect(x, by, bw, bh, col);
            fg.rect(x, by + bh - 2.0 * u, bw, 2.0 * u, [0.0, 0.0, 0.0, 0.25]);
            let s = if b == Btn::Folder { u } else { u * 2.0 };
            let tw = Batch::text_width(label, s);
            fg.text_s(label, x + (bw - tw) * 0.5, by + (bh - 7.0 * s) * 0.5, s, if enabled { [1.0, 1.0, 1.0, 1.0] } else { [0.6, 0.6, 0.7, 1.0] });
        }
        if !self.status.0.is_empty() {
            let (s, c) = self.status.clone();
            fg.text_s(&s, 20.0 * u, h - 46.0 * u, u, c);
        }

        self.ctx.begin_default_pass(PassAction::clear_color(0.05, 0.05, 0.1, 1.0));
        self.ctx.apply_pipeline(&self.pipe);
        self.ctx.apply_uniforms(UniformsSource::table(&U { screen: [w, h, 0.0, 0.0] }));
        let (font, atl) = (self.font, self.atlas);
        self.flush(&bg, font);
        self.flush(&icons, atl);
        self.flush(&fg, font);
        self.ctx.end_render_pass();
        self.ctx.commit_frame();
    }

    fn resize_event(&mut self, w: f32, h: f32) {
        self.size = (w, h);
    }
    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
    }
    fn mouse_wheel_event(&mut self, _x: f32, y: f32) {
        self.scroll = (self.scroll - y.signum() * 2.0).max(0.0);
    }
    fn mouse_button_down_event(&mut self, b: MouseButton, x: f32, y: f32) {
        if b != MouseButton::Left {
            return;
        }
        for (btn, bx, by, bw, bh) in self.buttons() {
            if x >= bx && x < bx + bw && y >= by && y < by + bh {
                match btn {
                    Btn::Play => self.play(),
                    Btn::Update => {
                        if self.update_available() && !self.busy {
                            self.set_status("Updating...", [1.0, 1.0, 1.0, 1.0]);
                            self.start_update();
                        }
                    }
                    Btn::Folder => {
                        let g = base_dir().join("game");
                        let _ = std::fs::create_dir_all(&g);
                        let _ = std::process::Command::new("explorer").arg(g).spawn();
                    }
                }
            }
        }
    }
}

fn main() {
    miniquad::start(
        conf::Conf {
            window_title: "AetherBlock Launcher".into(),
            window_width: 960,
            window_height: 600,
            window_resizable: true,
            ..Default::default()
        },
        || Box::new(Launcher::new()),
    );
}

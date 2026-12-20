#![windows_subsystem = "windows"]
// AetherBlock Launcher: installs / updates / starts the game.
//
// Folder layout (next to the launcher exe):
//   game/AetherBlock.exe      installed game (saves & settings live here too)
//   game/version.txt          installed version
// Downloads (latest.txt, the new build, a new launcher) go to a temporary folder in the
// system's temp directory and are deleted once installed: no "updates" folder next to the
// launcher any more (the old one is removed).

#[path = "../atlas.rs"]
#[allow(dead_code)]
mod atlas;
#[path = "../blocks.rs"]
#[allow(dead_code)]
mod blocks;
#[path = "../ui.rs"]
#[allow(dead_code)]
mod ui;
#[path = "../http.rs"]
#[allow(dead_code)]
mod http;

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
    Api(Option<String>, Option<String>),
    DeviceCode { user_code: String, uri: String },
    SignedIn { token: String, name: Option<String>, expires: u64 },
    AuthError(String),
    NameResult(Result<String, String>),
    MeCheck(Option<Option<String>>),
    Friends(Social),
    FriendOp(Result<String, String>),
}

#[derive(Clone, Default)]
struct Friend {
    name: String,
    online: bool,
    status: String,
    room: Option<String>,
    world: Option<String>,
    /// when they were last online (None: never, or an old server)
    seen: Option<std::time::Instant>,
}

#[derive(Clone, Default)]
struct Social {
    friends: Vec<Friend>,
    incoming: Vec<String>,
    outgoing: Vec<String>,
    invites: Vec<(i64, String, String, String)>, // id, from, room, world
}

#[derive(Clone)]
struct Account {
    token: String,
    name: Option<String>,
    expires: u64,
}

const SERVER_TXT: &str = "https://raw.githubusercontent.com/zGokuX/aetherblock/main/release/server.txt";

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn load_account() -> Option<Account> {
    let txt = std::fs::read_to_string(base_dir().join("account.txt")).ok()?;
    let mut it = txt.lines();
    let token = it.next()?.trim().to_string();
    let name = it.next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let expires = it.next()?.trim().parse().ok()?;
    if token.is_empty() || expires < now_secs() {
        return None;
    }
    Some(Account { token, name, expires })
}

fn save_account(a: Option<&Account>) {
    let p = base_dir().join("account.txt");
    match a {
        Some(a) => {
            let _ = std::fs::write(p, format!("{}\n{}\n{}\n", a.token, a.name.clone().unwrap_or_default(), a.expires));
        }
        None => {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// API address: env override, else the address published by the server deploy
fn find_api() -> Option<String> {
    if let Ok(v) = std::env::var("AETHER_API") {
        return Some(v);
    }
    let url = format!("{}?t={}", SERVER_TXT, now_secs());
    let r = http::request("GET", &url, None, &[]).ok()?;
    let s = r.body.trim().to_string();
    if r.ok() && s.starts_with("http") {
        Some(s)
    } else {
        None
    }
}

/// where downloads wait to be installed (system temp folder, cleaned up afterwards)
fn work_dir() -> PathBuf {
    let d = std::env::temp_dir().join("AetherBlock-updates");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// the old "updates" folder next to the launcher kept every build ever downloaded: remove it
fn remove_old_updates() {
    let d = base_dir().join("updates");
    if d.is_dir() {
        let _ = std::fs::remove_dir_all(&d);
    }
}

fn base_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

fn parse_ver(v: &str) -> (u32, u32, u32) {
    let mut it = v.trim().trim_start_matches('v').split('.').map(|x| x.trim().parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// the game program inside game/, per system
#[cfg(windows)]
const GAME_EXE: &str = "AetherBlock.exe";
#[cfg(not(windows))]
const GAME_EXE: &str = "AetherBlock";
const GAME_NEW: &str = "AetherBlock.new";
const GAME_OLD: &str = "AetherBlock.old";
/// which builds in latest.txt are ours ("" = the original Windows keys)
#[cfg(windows)]
const OS_KEY: &str = "";
#[cfg(not(windows))]
const OS_KEY: &str = "_linux";

/// is this a program for our system? (Windows: MZ header, Linux: ELF)
fn is_program(head: &[u8]) -> bool {
    if cfg!(windows) {
        head.starts_with(b"MZ")
    } else {
        head.starts_with(b"\x7fELF")
    }
}

/// downloaded programs need the "may run" permission on Linux
fn make_runnable(_p: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(_p, std::fs::Permissions::from_mode(0o755));
    }
}

/// a file name we may download (no paths)
fn safe_name(f: &str) -> bool {
    !f.is_empty() && !f.contains('/') && !f.contains('\\') && !f.contains("..")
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
            let k = k.trim();
            if k == "version" {
                version = v.trim().to_string();
            } else if k == format!("file{}", OS_KEY) {
                file = v.trim().to_string();
            } else if k == format!("size{}", OS_KEY) {
                size = v.trim().parse().unwrap_or(0);
            }
        }
    }
    if version.is_empty() || !safe_name(&file) {
        return None;
    }
    Some(Latest { version, file, notes, size, remote })
}

fn read_latest() -> Option<Latest> {
    // a build copied in by hand for testing (AETHER_LOCAL_UPDATE=folder with latest.txt)
    let dir = std::env::var("AETHER_LOCAL_UPDATE").ok()?;
    let txt = std::fs::read_to_string(PathBuf::from(dir).join("latest.txt")).ok()?;
    parse_latest(&txt, false)
}

/// download a URL to a file (curl on Windows, the built-in client on Linux)
fn download(url: &str, dest: &std::path::Path) -> Result<(), String> {
    http::download(url, dest, &[], 300)
}

/// the newest latest.txt. GitHub's raw file server caches files for ~5 minutes (query strings
/// don't help), so ask the GitHub API first - it is fresh within a minute - and fall back to raw
fn fetch_latest_txt(dest: &std::path::Path, timeout: &str) -> bool {
    let _ = std::fs::remove_file(dest);
    let api = "https://api.github.com/repos/zGokuX/aetherblock/contents/release/latest.txt";
    let secs: u64 = timeout.parse().unwrap_or(20);
    let ok = http::download(api, dest, &[("Accept", "application/vnd.github.raw"), ("User-Agent", "AetherBlock-Launcher")], secs).is_ok() && std::fs::read_to_string(dest).map(|t| t.starts_with("version=")).unwrap_or(false);
    if ok {
        return true;
    }
    let url = format!("{}latest.txt?t={}", REMOTE_BASE, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    download(&url, dest).is_ok()
}

fn fetch_remote() -> Option<Latest> {
    let tmp = work_dir().join("remote_latest.txt");
    let _ = std::fs::remove_file(&tmp);
    if !fetch_latest_txt(&tmp, "20") {
        return None;
    }
    let txt = std::fs::read_to_string(&tmp).ok()?;
    let _ = std::fs::remove_file(&tmp);
    parse_latest(&txt, true)
}

/// where the build named in latest.txt is (downloaded to the temp folder, or a local test copy)
fn build_path(l: &Latest) -> PathBuf {
    match std::env::var("AETHER_LOCAL_UPDATE") {
        Ok(d) if !l.remote => PathBuf::from(d).join(&l.file),
        _ => work_dir().join(&l.file),
    }
}

fn installed() -> Option<String> {
    let g = base_dir().join("game");
    if !g.join(GAME_EXE).exists() {
        return None;
    }
    Some(std::fs::read_to_string(g.join("version.txt")).map(|s| s.trim().to_string()).unwrap_or_else(|_| "0.0.0".into()))
}

#[derive(Clone, PartialEq)]
enum Auth {
    Checking,
    LoggedOut,
    Waiting { code: String, uri: String },
    ChooseName,
    LoggedIn,
}

#[derive(Clone, PartialEq)]
enum Act {
    Play,
    PlayOffline,
    Update,
    Folder,
    SignIn,
    SignOut,
    OpenLink,
    ConfirmName,
    AddFriend,
    Accept(String),
    Decline(String),
    Remove(String),
    Join(String),
    Dismiss(i64),
    Focus(u8),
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
    // account
    api: Option<String>,
    ms_client: Option<String>,
    api_checked: bool,
    account: Option<Account>,
    auth: Auth,
    auth_err: String,
    name_input: String,
    friend_input: String,
    focus: u8, // 1 name, 2 friend
    social: Social,
    social_t: f64,
    hits: Vec<(f32, f32, f32, f32, Act)>,
    /// download in progress: (partial file, expected bytes, start time)
    dl: Option<(PathBuf, u64, f64)>,
}

impl Launcher {
    fn new() -> Self {
        write_server_script();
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
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<f32>(30000 * 4 * 8));
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Stream, BufferSource::empty::<u32>(30000 * 6));
        let font = ctx.new_texture_from_rgba8(ui::FONT_W as u16, ui::FONT_H as u16, &ui::font_texture());
        ctx.texture_set_filter(font, FilterMode::Nearest, MipmapFilterMode::None);
        let (apx, _) = atlas::build();
        let atlas = ctx.new_texture_from_rgba8(atlas::ATLAS as u16, atlas::ATLAS as u16, &apx);
        ctx.texture_set_filter(atlas, FilterMode::Nearest, MipmapFilterMode::None);
        let now = date::now();
        let (tx, rx) = std::sync::mpsc::channel();
        let account = load_account();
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
            api: None,
            ms_client: None,
            api_checked: false,
            auth: if account.is_some() { Auth::Checking } else { Auth::LoggedOut },
            account,
            auth_err: String::new(),
            name_input: String::new(),
            friend_input: String::new(),
            focus: 0,
            social: Social::default(),
            social_t: -1000.0,
            hits: Vec::new(),
            dl: None,
        };
        l.rescan();
        if std::env::var("AETHER_LAUNCHER_UPDATED").is_ok() {
            l.set_status(&format!("Launcher updated to build {}", LAUNCHER_BUILD), [0.5, 1.0, 0.7, 1.0]);
        }
        // find the server, then check the saved session
        let tx = l.tx.clone();
        std::thread::spawn(move || {
            let api = find_api();
            let ms = api.as_ref().and_then(|a| http::request("GET", &format!("{}/config", a), None, &[]).ok()).and_then(|r| if r.json()["google"].as_bool() == Some(true) { Some("google".to_string()) } else { None });
            let _ = tx.send(Msg::Api(api, ms));
        });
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

    fn set_status(&mut self, s: &str, c: [f32; 4]) {
        self.status = (s.to_string(), c);
    }

    fn logged_in(&self) -> bool {
        self.auth == Auth::LoggedIn && self.account.as_ref().map(|a| a.name.is_some()).unwrap_or(false)
    }

    // ---------------- account actions (all network work happens on threads)
    fn api_call(&self, method: &'static str, path: &'static str, body: Option<serde_json::Value>, done: fn(Result<http::Resp, String>) -> Msg) {
        let (Some(api), Some(acc)) = (self.api.clone(), self.account.clone()) else { return };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = http::api(&api, &acc.token, method, path, body);
            let _ = tx.send(done(r));
        });
    }

    fn sign_in(&mut self) {
        if self.ms_client.is_none() {
            self.auth_err = if self.api.is_none() { "Can't reach the AetherBlock server - check your internet".into() } else { "Google sign-in is not configured on the server yet".into() };
            return;
        }
        let Some(api) = self.api.clone() else { return };
        self.auth_err.clear();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = match http::api(&api, "", "POST", "/auth/google/start", Some(serde_json::json!({}))) {
                Ok(r) if r.ok() => r.json(),
                Ok(r) => {
                    let _ = tx.send(Msg::AuthError(r.error()));
                    return;
                }
                Err(e) => {
                    let _ = tx.send(Msg::AuthError(e));
                    return;
                }
            };
            let device = r["device_code"].as_str().unwrap_or("").to_string();
            let code = r["user_code"].as_str().unwrap_or("").to_string();
            let uri = r["verification_url"].as_str().unwrap_or("https://www.google.com/device").to_string();
            let mut interval = r["interval"].as_u64().unwrap_or(5).max(2);
            let expires = now_secs() + r["expires_in"].as_u64().unwrap_or(900);
            http::copy_to_clipboard(&code);
            http::open_url(&uri);
            let _ = tx.send(Msg::DeviceCode { user_code: code, uri });
            while now_secs() < expires {
                std::thread::sleep(std::time::Duration::from_secs(interval));
                let t = match http::api(&api, "", "POST", "/auth/google/poll", Some(serde_json::json!({ "device_code": device }))) {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                if !t.ok() {
                    let _ = tx.send(Msg::AuthError(t.error()));
                    return;
                }
                let j = t.json();
                if j["pending"].as_bool() == Some(true) {
                    if j["slow"].as_bool() == Some(true) {
                        interval += 5;
                    }
                    continue;
                }
                let _ = tx.send(Msg::SignedIn {
                    token: j["token"].as_str().unwrap_or("").to_string(),
                    name: j["name"].as_str().map(|s| s.to_string()),
                    expires: j["expires"].as_u64().unwrap_or(0),
                });
                return;
            }
            let _ = tx.send(Msg::AuthError("The code expired, try again".into()));
        });
    }

    /// local testing only: the dev server accepts a fake login
    fn dev_sign_in(&mut self, id: String) {
        let Some(api) = self.api.clone() else { return };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if let Ok(r) = http::api(&api, "", "POST", "/auth/dev", Some(serde_json::json!({ "id": id }))) {
                let j = r.json();
                let _ = tx.send(Msg::SignedIn { token: j["token"].as_str().unwrap_or("").to_string(), name: j["name"].as_str().map(|s| s.to_string()), expires: j["expires"].as_u64().unwrap_or(0) });
            }
        });
    }

    fn confirm_name(&mut self) {
        let name = self.name_input.trim().to_string();
        let ok = name.len() >= 3 && name.len() <= 16 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !ok {
            self.auth_err = "3-16 characters: letters, numbers and _".into();
            return;
        }
        self.auth_err = "Checking name...".into();
        let (Some(api), Some(acc)) = (self.api.clone(), self.account.clone()) else { return };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = http::api(&api, &acc.token, "POST", "/name", Some(serde_json::json!({ "name": name })));
            let _ = tx.send(Msg::NameResult(match r {
                Ok(r) if r.ok() => Ok(r.json()["name"].as_str().unwrap_or("").to_string()),
                Ok(r) => Err(r.error()),
                Err(e) => Err(e),
            }));
        });
    }

    fn sign_out(&mut self) {
        self.account = None;
        save_account(None);
        self.auth = Auth::LoggedOut;
        self.social = Social::default();
        self.set_status("Signed out", [1.0, 1.0, 1.0, 1.0]);
    }

    fn refresh_social(&mut self) {
        if !self.logged_in() {
            return;
        }
        let (Some(api), Some(acc)) = (self.api.clone(), self.account.clone()) else { return };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = http::api(&api, &acc.token, "POST", "/presence", Some(serde_json::json!({ "status": "In the launcher", "launcher": LAUNCHER_BUILD, "game": installed(), "os": if cfg!(windows) { "Windows" } else { "Linux" } })));
            let Ok(r) = http::api(&api, &acc.token, "GET", "/friends", None) else { return };
            if r.status == 401 {
                let _ = tx.send(Msg::MeCheck(None));
                return;
            }
            let j = r.json();
            let mut s = Social::default();
            for f in j["friends"].as_array().cloned().unwrap_or_default() {
                s.friends.push(Friend {
                    name: f["name"].as_str().unwrap_or("").into(),
                    online: f["online"].as_bool().unwrap_or(false),
                    status: f["status"].as_str().unwrap_or("").into(),
                    room: f["room"].as_str().map(|x| x.to_string()),
                    world: f["world"].as_str().map(|x| x.to_string()),
                    seen: ui::seen_instant(f["seen"].as_u64()),
                });
            }
            s.incoming = j["incoming"].as_array().cloned().unwrap_or_default().iter().filter_map(|v| v.as_str().map(|x| x.to_string())).collect();
            s.outgoing = j["outgoing"].as_array().cloned().unwrap_or_default().iter().filter_map(|v| v.as_str().map(|x| x.to_string())).collect();
            if let Ok(r) = http::api(&api, &acc.token, "GET", "/invites", None) {
                for i in r.json()["invites"].as_array().cloned().unwrap_or_default() {
                    s.invites.push((i["id"].as_i64().unwrap_or(0), i["from_name"].as_str().unwrap_or("").into(), i["room"].as_str().unwrap_or("").into(), i["world"].as_str().unwrap_or("").into()));
                }
            }
            let _ = tx.send(Msg::Friends(s));
        });
    }

    fn friend_op(&mut self, path: &'static str, name: String) {
        let (Some(api), Some(acc)) = (self.api.clone(), self.account.clone()) else { return };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = http::api(&api, &acc.token, "POST", path, Some(serde_json::json!({ "name": name })));
            let res = match r {
                Ok(r) if r.ok() => {
                    let j = r.json();
                    Ok(if j["accepted"].as_bool() == Some(true) {
                        format!("You and {} are now friends!", name)
                    } else if j["pending"].as_bool() == Some(true) {
                        format!("Friend request sent to {}", name)
                    } else {
                        "Done".to_string()
                    })
                }
                Ok(r) => Err(r.error()),
                Err(e) => Err(e),
            };
            let _ = tx.send(Msg::FriendOp(res));
        });
        self.social_t = -1000.0;
    }

    fn start_update(&mut self) {
        let Some(l) = self.latest.clone() else { return };
        let src = build_path(&l);
        let have = std::fs::metadata(&src).map(|m| l.size == 0 || m.len() == l.size).unwrap_or(false);
        if l.remote && !have {
            self.busy = true;
            self.set_status(&format!("Downloading v{}...", l.version), [1.0, 1.0, 1.0, 1.0]);
            let tx = self.tx.clone();
            self.dl = Some((src.with_extension("part"), l.size, self.t));
            std::thread::spawn(move || {
                let part = src.with_extension("part");
                let res = download(&format!("{}{}", REMOTE_BASE, l.file), &part).and_then(|_| {
                    let len = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    let mut head = [0u8; 4];
                    let ok_mz = std::fs::File::open(&part).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).is_ok() && is_program(&head);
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
        let src = build_path(&l);
        let game = base.join("game");
        let _ = std::fs::create_dir_all(&game);
        let tmp = game.join(GAME_NEW);
        let dst = game.join(GAME_EXE);
        if let Err(e) = std::fs::copy(&src, &tmp) {
            self.set_status(&format!("Update failed: {}", e), [1.0, 0.5, 0.5, 1.0]);
            return;
        }
        if dst.exists() {
            let old = game.join(GAME_OLD);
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
        make_runnable(&dst);
        let _ = std::fs::write(game.join("version.txt"), &l.version);
        let _ = std::fs::write(game.join("changelog.txt"), l.notes.join("\n"));
        let _ = std::fs::remove_file(game.join(GAME_OLD));
        // installed: the download isn't needed any more
        if l.remote {
            let _ = std::fs::remove_file(&src);
        }
        self.rescan();
        self.set_status(&format!("Updated to v{} - ready to play!", l.version), [0.5, 1.0, 0.7, 1.0]);
    }


    /// online services can't be reached (or aren't set up yet): singleplayer still works
    fn offline_allowed(&self) -> bool {
        self.api_checked && (self.api.is_none() || self.ms_client.is_none())
    }

    fn play(&mut self, join: Option<String>) {
        if join.is_none() && !self.logged_in() && self.offline_allowed() {
            let game = base_dir().join("game");
            let exe = game.join(GAME_EXE);
            if !exe.exists() {
                self.set_status("Game not installed yet - click Install", [1.0, 0.7, 0.4, 1.0]);
                return;
            }
            let mut cmd = std::process::Command::new(&exe);
            if let Ok(me) = std::env::current_exe() {
                cmd.arg("--launcher").arg(me);
                cmd.arg("--launcher-build").arg(LAUNCHER_BUILD.to_string());
            }
            match cmd.current_dir(&game).spawn() {
                Ok(_) => window::order_quit(),
                Err(e) => self.set_status(&format!("Could not start the game: {}", e), [1.0, 0.5, 0.5, 1.0]),
            }
            return;
        }
        if !self.logged_in() {
            self.set_status("Sign in first", [1.0, 0.7, 0.4, 1.0]);
            return;
        }
        let game = base_dir().join("game");
        let exe = game.join(GAME_EXE);
        if !exe.exists() {
            self.set_status("Game not installed yet - click Install", [1.0, 0.7, 0.4, 1.0]);
            return;
        }
        let acc = self.account.clone().unwrap();
        let mut cmd = std::process::Command::new(&exe);
        cmd.current_dir(&game);
        if let Ok(me) = std::env::current_exe() {
            cmd.arg("--launcher").arg(me);
            cmd.arg("--launcher-build").arg(LAUNCHER_BUILD.to_string());
        }
        cmd.args(["--token", &acc.token, "--name", acc.name.as_deref().unwrap_or(""), "--expires", &acc.expires.to_string()]);
        if let Some(api) = &self.api {
            cmd.args(["--api", api]);
        }
        if let Some(code) = join {
            cmd.args(["--join", &code]);
        }
        match cmd.spawn() {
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


    fn button(&mut self, b: &mut Batch, x: f32, y: f32, w: f32, h: f32, label: &str, enabled: bool, accent: [f32; 4], scale: f32, act: Act) {
        let hover = self.mouse.0 >= x && self.mouse.0 < x + w && self.mouse.1 >= y && self.mouse.1 < y + h;
        let col = if !enabled {
            [0.15, 0.15, 0.2, 0.85]
        } else if hover {
            [accent[0] * 1.25, accent[1] * 1.25, accent[2] * 1.25, 1.0]
        } else {
            accent
        };
        b.rect(x, y, w, h, col);
        b.rect(x, y + h - scale * 0.8, w, scale * 0.8, [0.0, 0.0, 0.0, 0.25]);
        let tw = Batch::text_width(label, scale);
        b.text_s(label, x + (w - tw) * 0.5, y + (h - 7.0 * scale) * 0.5, scale, if enabled { [1.0, 1.0, 1.0, 1.0] } else { [0.6, 0.6, 0.7, 1.0] });
        if enabled {
            self.hits.push((x, y, w, h, act));
        }
    }

    fn field(&mut self, b: &mut Batch, x: f32, y: f32, w: f32, h: f32, value: &str, hint: &str, id: u8, u: f32) {
        let focused = self.focus == id;
        b.rect(x, y, w, h, [0.05, 0.05, 0.1, 0.95]);
        let c = if focused { [0.5, 0.95, 1.0, 1.0] } else { [0.3, 0.45, 0.6, 0.8] };
        b.rect(x, y, w, u, c);
        b.rect(x, y + h - u, w, u, c);
        b.rect(x, y, u, h, c);
        b.rect(x + w - u, y, u, h, c);
        let ty = y + (h - 7.0 * u) * 0.5;
        if value.is_empty() && !focused {
            b.text_s(hint, x + 5.0 * u, ty, u, [0.6, 0.6, 0.7, 0.8]);
        } else {
            b.text_s(value, x + 5.0 * u, ty, u, [1.0, 1.0, 1.0, 1.0]);
            if focused && ((self.t * 2.0) as i64) % 2 == 0 {
                b.rect(x + 5.0 * u + Batch::text_width(value, u) + u, ty - u, u, 9.0 * u, [1.0; 4]);
            }
        }
        self.hits.push((x, y, w, h, Act::Focus(id)));
    }

    fn panel(b: &mut Batch, x: f32, y: f32, w: f32, h: f32, u: f32) {
        b.rect(x, y, w, h, [0.04, 0.035, 0.09, 0.85]);
        let bc = [0.35, 0.8, 0.95, 0.55];
        b.rect(x, y, w, u, bc);
        b.rect(x, y + h - u, w, u, bc);
        b.rect(x, y, u, h, bc);
        b.rect(x + w - u, y, u, h, bc);
    }

    fn act(&mut self, a: Act) {
        match a {
            Act::Play | Act::PlayOffline => self.play(None),
            Act::Join(code) => self.play(Some(code)),
            Act::Update => {
                if self.update_available() && !self.busy {
                    self.set_status("Updating...", [1.0, 1.0, 1.0, 1.0]);
                    self.start_update();
                } else if !self.busy && self.latest.is_none() {
                    self.set_status("Can't reach the update server - check your connection", [1.0, 0.7, 0.4, 1.0]);
                }
            }
            Act::Folder => {
                let g = base_dir().join("game");
                let _ = std::fs::create_dir_all(&g);
                let _ = std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" }).arg(g).spawn();
            }
            Act::SignIn => {
                if let Ok(id) = std::env::var("AETHER_DEV_LOGIN") {
                    self.dev_sign_in(id);
                } else {
                    self.sign_in();
                }
            }
            Act::SignOut => self.sign_out(),
            Act::OpenLink => {
                if let Auth::Waiting { uri, code } = &self.auth {
                    http::copy_to_clipboard(code);
                    http::open_url(uri);
                }
            }
            Act::ConfirmName => self.confirm_name(),
            Act::AddFriend => {
                let n = self.friend_input.trim().to_string();
                if !n.is_empty() {
                    self.friend_input.clear();
                    self.friend_op("/friends/add", n);
                }
            }
            Act::Accept(n) => self.friend_op("/friends/accept", n),
            Act::Decline(n) | Act::Remove(n) => self.friend_op("/friends/remove", n),
            Act::Dismiss(id) => {
                self.social.invites.retain(|i| i.0 != id);
                let (Some(api), Some(acc)) = (self.api.clone(), self.account.clone()) else { return };
                std::thread::spawn(move || {
                    let _ = http::api(&api, &acc.token, "POST", "/invites/dismiss", Some(serde_json::json!({ "id": id })));
                });
            }
            Act::Focus(f) => self.focus = f,
        }
    }

    fn flush(&mut self, b: &Batch, tex: TextureId) {
        if b.i.is_empty() {
            return;
        }
        let n = b.i.len().min(30000 * 6);
        self.ctx.buffer_update(self.vb, BufferSource::slice(&b.v[..b.v.len().min(30000 * 4 * 8)]));
        self.ctx.buffer_update(self.ib, BufferSource::slice(&b.i[..n]));
        self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.vb], index_buffer: self.ib, images: vec![tex] });
        self.ctx.draw(0, n as i32, 1);
    }
}

impl EventHandler for Launcher {
    fn update(&mut self) {
        self.t = date::now() - self.start;
        // test hook: start installing as soon as the update list is known
        if std::env::var("AETHER_AUTOINSTALL").is_ok() && !self.busy && self.dl.is_none() && self.update_available() && self.latest.as_ref().map(|l| l.remote).unwrap_or(false) {
            self.start_update();
        }
        if self.t - self.scan_t > 2.0 {
            self.scan_t = self.t;
            self.rescan();
        }
        if self.t - self.remote_t > 300.0 {
            self.remote_t = self.t;
            self.check_online();
        }
        if self.logged_in() && self.t - self.social_t > 15.0 {
            self.social_t = self.t;
            self.refresh_social();
        }
        if let Some(a) = &self.account {
            if a.expires < now_secs() && self.auth == Auth::LoggedIn {
                self.sign_out();
                self.auth_err = "Your session expired - please sign in again".into();
            }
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
                    self.dl = None;
                    match res {
                        Ok(_) => self.do_update(),
                        Err(e) => self.set_status(&format!("Update failed: {}", e), [1.0, 0.5, 0.5, 1.0]),
                    }
                }
                Msg::Api(api, ms) => {
                    self.api_checked = true;
                    self.api = api;
                    self.ms_client = ms;
                    if let (Some(api), Some(acc)) = (self.api.clone(), self.account.clone()) {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let r = http::api(&api, &acc.token, "GET", "/me", None);
                            let _ = tx.send(Msg::MeCheck(match r {
                                Ok(r) if r.ok() => Some(r.json()["name"].as_str().map(|s| s.to_string())),
                                Ok(_) => None,
                                Err(_) => Some(acc.name.clone()), // offline: trust the saved session
                            }));
                        });
                    } else if self.account.is_some() {
                        // no server reachable: keep the saved session for offline play
                        self.auth = if self.account.as_ref().unwrap().name.is_some() { Auth::LoggedIn } else { Auth::ChooseName };
                    }
                }
                Msg::MeCheck(r) => match r {
                    Some(name) => {
                        if let Some(a) = self.account.as_mut() {
                            a.name = name.clone();
                        }
                        save_account(self.account.as_ref());
                        self.auth = if name.is_some() { Auth::LoggedIn } else { Auth::ChooseName };
                    }
                    None => {
                        self.sign_out();
                        self.auth_err = "Your session expired - please sign in again".into();
                    }
                },
                Msg::DeviceCode { user_code, uri } => {
                    self.auth = Auth::Waiting { code: user_code, uri };
                }
                Msg::SignedIn { token, name, expires } => {
                    let has = name.is_some();
                    self.account = Some(Account { token, name, expires });
                    save_account(self.account.as_ref());
                    self.auth = if has { Auth::LoggedIn } else { Auth::ChooseName };
                    self.focus = if has { 0 } else { 1 };
                    self.auth_err.clear();
                    self.social_t = -1000.0;
                    match self.account.as_ref().and_then(|a| a.name.clone()) {
                        Some(n) => self.set_status(&format!("Signed in as {}", n), [0.5, 1.0, 0.7, 1.0]),
                        None => self.set_status("Signed in - choose your player name", [1.0, 1.0, 1.0, 1.0]),
                    }
                }
                Msg::AuthError(e) => {
                    self.auth = if self.account.is_some() { Auth::ChooseName } else { Auth::LoggedOut };
                    self.auth_err = e;
                }
                Msg::NameResult(r) => match r {
                    Ok(n) => {
                        if let Some(a) = self.account.as_mut() {
                            a.name = Some(n.clone());
                        }
                        save_account(self.account.as_ref());
                        self.auth = Auth::LoggedIn;
                        self.auth_err.clear();
                        self.set_status(&format!("Welcome, {}!", n), [0.5, 1.0, 0.7, 1.0]);
                        self.social_t = -1000.0;
                    }
                    Err(e) => self.auth_err = e,
                },
                Msg::Friends(s) => self.social = s,
                Msg::FriendOp(r) => match r {
                    Ok(s) => self.set_status(&s, [0.5, 1.0, 0.7, 1.0]),
                    Err(e) => self.set_status(&e, [1.0, 0.6, 0.5, 1.0]),
                },
            }
        }
    }

    fn draw(&mut self) {
        let (w, h) = self.size;
        let u = self.sc();
        let t = self.t as f32;
        self.hits.clear();
        let mut bg = Batch::default();
        let mut icons = Batch::default();
        let mut fg = Batch::default();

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

        // ---- top bar: account (left) and title
        let top = 8.0 * u;
        if self.logged_in() {
            let name = self.account.as_ref().and_then(|a| a.name.clone()).unwrap_or_default();
            self.iso(&mut icons, 1, 16.0 * u, top + 7.0 * u, 6.0 * u, 1.0);
            fg.text_s(&name, 26.0 * u, top + 2.0 * u, u * 1.4, [1.0, 1.0, 1.0, 1.0]);
            let days = self.account.as_ref().map(|a| (a.expires.saturating_sub(now_secs()) + 43199) / 86400).unwrap_or(0);
            fg.text_s(&format!("Signed in - {} day{} left", days, if days == 1 { "" } else { "s" }), 26.0 * u, top + 13.0 * u, u * 0.75, [0.7, 0.75, 0.9, 0.9]);
            let sub = format!("Signed in - {} day{} left", days, if days == 1 { "" } else { "s" });
            let nx = 26.0 * u + Batch::text_width(&name, u * 1.4).max(Batch::text_width(&sub, u * 0.75)) + 8.0 * u;
            self.button(&mut fg, nx, top + 1.0 * u, 50.0 * u, 11.0 * u, "Sign out", true, [0.35, 0.25, 0.4, 0.9], u, Act::SignOut);
        }
        let ts = 4.0 * u;
        let title = "AETHERBLOCK";
        let tw = Batch::text_width(title, ts);
        let tx0 = w * 0.5 - tw * 0.5;
        let ty0 = top + 26.0 * u;
        let glow = 0.85 + 0.15 * (t * 2.0).sin();
        fg.text(title, tx0 + ts * 0.5, ty0 + ts * 0.5, ts, [0.05, 0.0, 0.15, 0.8]);
        fg.text(title, tx0, ty0, ts, [0.45 * glow, 0.95 * glow, 1.0, 1.0]);
        let (os, oc) = match self.online {
            None => ("checking...", [0.8, 0.8, 0.9, 0.8]),
            Some(true) => ("online", [0.5, 1.0, 0.7, 0.9]),
            Some(false) => ("offline", [1.0, 0.7, 0.5, 0.9]),
        };
        fg.text_s(os, w - Batch::text_width(os, u) - 10.0 * u, top + 2.0 * u, u, oc);
        let lb = format!("Launcher build {}", LAUNCHER_BUILD);
        fg.text_s(&lb, w - Batch::text_width(&lb, (u * 0.75).max(1.0)) - 10.0 * u, top + 12.0 * u, (u * 0.75).max(1.0), [0.7, 0.7, 0.85, 0.7]);

        let py = ty0 + ts * 7.0 + 10.0 * u;
        let ph = h - py - 50.0 * u;

        if !self.logged_in() {
            // ---- sign-in card
            let cw = 260.0 * u;
            let ch = 120.0 * u;
            let cx = w * 0.5 - cw * 0.5;
            let cy = py + (ph - ch) * 0.3;
            Self::panel(&mut fg, cx, cy, cw, ch, u);
            let auth = self.auth.clone();
            match auth {
                Auth::Checking => {
                    let s = "Checking your account...";
                    fg.text_s(s, w * 0.5 - Batch::text_width(s, u * 1.3) * 0.5, cy + 50.0 * u, u * 1.3, [1.0; 4]);
                }
                Auth::LoggedOut => {
                    let s = "Sign in to play";
                    fg.text_s(s, w * 0.5 - Batch::text_width(s, u * 2.0) * 0.5, cy + 14.0 * u, u * 2.0, [0.6, 0.95, 1.0, 1.0]);
                    let s2 = "Use your Google account. You'll stay signed in for 90 days.";
                    fg.text_s(s2, w * 0.5 - Batch::text_width(s2, u * 0.8) * 0.5, cy + 36.0 * u, u * 0.8, [0.85, 0.85, 1.0, 0.9]);
                    self.button(&mut fg, w * 0.5 - 90.0 * u, cy + 54.0 * u, 180.0 * u, 26.0 * u, "Sign in with Google", self.api.is_some(), [0.18, 0.45, 0.85, 0.95], u * 1.2, Act::SignIn);
                    if self.offline_allowed() {
                        let s3 = "Online services are unavailable right now";
                        fg.text_s(s3, w * 0.5 - Batch::text_width(s3, u * 0.8) * 0.5, cy + 86.0 * u, u * 0.8, [1.0, 0.75, 0.55, 0.95]);
                        self.button(&mut fg, w * 0.5 - 60.0 * u, cy + 97.0 * u, 120.0 * u, 16.0 * u, "Play Offline", true, [0.25, 0.6, 0.45, 0.95], u, Act::PlayOffline);
                    }
                }
                Auth::Waiting { code, .. } => {
                    let s = "Enter this code on the Google page:";
                    fg.text_s(s, w * 0.5 - Batch::text_width(s, u) * 0.5, cy + 10.0 * u, u, [0.85, 0.85, 1.0, 1.0]);
                    fg.text_s(&code, w * 0.5 - Batch::text_width(&code, u * 3.0) * 0.5, cy + 26.0 * u, u * 3.0, [1.0, 1.0, 1.0, 1.0]);
                    let s3 = "(already copied - just paste it)";
                    fg.text_s(s3, w * 0.5 - Batch::text_width(s3, u * 0.8) * 0.5, cy + 52.0 * u, u * 0.8, [0.7, 0.75, 0.9, 0.9]);
                    self.button(&mut fg, w * 0.5 - 80.0 * u, cy + 66.0 * u, 160.0 * u, 20.0 * u, "Open sign-in page", true, [0.18, 0.45, 0.85, 0.95], u, Act::OpenLink);
                    let dots = ".".repeat(((t * 2.0) as usize) % 4);
                    let s4 = format!("Waiting for you to finish signing in{}", dots);
                    fg.text_s(&s4, w * 0.5 - Batch::text_width(&s4, u * 0.8) * 0.5, cy + 95.0 * u, u * 0.8, [0.8, 0.8, 0.9, 0.9]);
                }
                Auth::ChooseName => {
                    let s = "Choose your player name";
                    fg.text_s(s, w * 0.5 - Batch::text_width(s, u * 1.6) * 0.5, cy + 10.0 * u, u * 1.6, [0.6, 0.95, 1.0, 1.0]);
                    let s2 = "It must be unique - other players will see it. 3-16 letters, numbers or _";
                    fg.text_s(s2, w * 0.5 - Batch::text_width(s2, u * 0.75) * 0.5, cy + 28.0 * u, u * 0.75, [0.85, 0.85, 1.0, 0.9]);
                    let v = self.name_input.clone();
                    self.field(&mut fg, w * 0.5 - 90.0 * u, cy + 42.0 * u, 180.0 * u, 20.0 * u, &v, "Your name", 1, u);
                    self.button(&mut fg, w * 0.5 - 50.0 * u, cy + 70.0 * u, 100.0 * u, 20.0 * u, "Confirm", true, [0.25, 0.7, 0.5, 0.95], u, Act::ConfirmName);
                }
                Auth::LoggedIn => {}
            }
            if !self.auth_err.is_empty() {
                let e = self.auth_err.clone();
                fg.text_s(&e, w * 0.5 - Batch::text_width(&e, u) * 0.5, cy + ch + 8.0 * u, u, [1.0, 0.65, 0.55, 1.0]);
            }
        } else {
            // ---- news (left) and friends (right)
            let px = 16.0 * u;
            let fw = (w * 0.36).min(220.0 * u);
            let pw = w - px * 2.0 - fw - 8.0 * u;
            Self::panel(&mut fg, px, py, pw, ph, u);
            let ux = px + 8.0 * u;
            let mut y = py + 8.0 * u;
            let inst = self.installed.clone().map(|v| format!("v{}", v)).unwrap_or_else(|| "not installed".into());
            let avail = self.latest.as_ref().map(|l| format!("v{}", l.version)).unwrap_or_else(|| "-".into());
            let newer = self.update_available();
            // laid out by the real text widths so nothing runs into anything else
            let mut x = ux;
            for (txt, c) in [("Installed: ".to_string(), [0.6, 0.95, 1.0, 1.0]), (inst.clone(), [1.0; 4]), ("    Latest: ".to_string(), [0.6, 0.95, 1.0, 1.0]), (avail.clone(), if newer { [0.5, 1.0, 0.7, 1.0] } else { [1.0; 4] })] {
                fg.text_s(&txt, x, y, u, c);
                x += Batch::text_width(&txt, u);
            }
            y += 12.0 * u;
            if newer {
                let a = 0.6 + 0.4 * (t * 4.0).sin();
                fg.text_s("NEW UPDATE AVAILABLE!", ux, y, u, [0.5, 1.0, 0.7, a]);
            }
            y += 12.0 * u;
            fg.text_s("What's new", ux, y, u, [0.85, 0.75, 1.0, 1.0]);
            y += 12.0 * u;
            let raw: Vec<String> = self.latest.as_ref().map(|l| l.notes.clone()).unwrap_or_default();
            let max_chars = ((pw - 20.0 * u) / (6.0 * u * 0.85)) as usize;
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
            let lh = 9.0 * u;
            let max_lines = ((py + ph - 6.0 * u - y) / lh).max(1.0) as usize;
            let start = (self.scroll as usize).min(notes.len().saturating_sub(max_lines));
            for line in notes.iter().skip(start).take(max_lines) {
                let c = if line.starts_with('v') { [0.6, 0.95, 1.0, 1.0] } else { [0.92, 0.92, 1.0, 0.95] };
                fg.text_s(line, ux, y, u * 0.85, c);
                y += lh;
            }

            // friends panel
            let fx = w - px - fw;
            Self::panel(&mut fg, fx, py, fw, ph, u);
            let mut fy = py + 8.0 * u;
            let fxx = fx + 8.0 * u;
            let inner = fw - 16.0 * u;
            let online = self.social.friends.iter().filter(|f| f.online).count();
            fg.text_s(&format!("Friends  ({} online)", online), fxx, fy, u * 1.1, [0.6, 0.95, 1.0, 1.0]);
            fy += 14.0 * u;
            let fv = self.friend_input.clone();
            self.field(&mut fg, fxx, fy, inner - 44.0 * u, 16.0 * u, &fv, "Add a friend by name", 2, u);
            self.button(&mut fg, fxx + inner - 40.0 * u, fy, 40.0 * u, 16.0 * u, "Add", true, [0.25, 0.6, 0.45, 0.95], u, Act::AddFriend);
            fy += 22.0 * u;
            let social = self.social.clone();
            for (id, from, room, world) in social.invites.iter().take(3) {
                fg.rect(fxx, fy, inner, 24.0 * u, [0.3, 0.2, 0.45, 0.9]);
                fg.text_s(&format!("{} invited you", from), fxx + 4.0 * u, fy + 3.0 * u, u * 0.9, [1.0, 0.9, 0.6, 1.0]);
                fg.text_s(world, fxx + 4.0 * u, fy + 13.0 * u, u * 0.75, [0.85, 0.85, 1.0, 0.9]);
                self.button(&mut fg, fxx + inner - 70.0 * u, fy + 4.0 * u, 34.0 * u, 16.0 * u, "Join", true, [0.25, 0.7, 0.5, 0.95], u * 0.9, Act::Join(room.clone()));
                self.button(&mut fg, fxx + inner - 33.0 * u, fy + 4.0 * u, 30.0 * u, 16.0 * u, "X", true, [0.45, 0.25, 0.3, 0.95], u * 0.9, Act::Dismiss(*id));
                fy += 27.0 * u;
            }
            for n in social.incoming.iter().take(3) {
                fg.rect(fxx, fy, inner, 18.0 * u, [0.12, 0.14, 0.25, 0.9]);
                fg.text_s(&format!("{} wants to be friends", n), fxx + 4.0 * u, fy + 5.0 * u, u * 0.8, [1.0; 4]);
                self.button(&mut fg, fxx + inner - 58.0 * u, fy + 2.0 * u, 28.0 * u, 14.0 * u, "Yes", true, [0.25, 0.7, 0.5, 0.95], u * 0.8, Act::Accept(n.clone()));
                self.button(&mut fg, fxx + inner - 28.0 * u, fy + 2.0 * u, 26.0 * u, 14.0 * u, "No", true, [0.45, 0.25, 0.3, 0.95], u * 0.8, Act::Decline(n.clone()));
                fy += 21.0 * u;
            }
            if social.friends.is_empty() && social.incoming.is_empty() {
                fg.text_s("No friends yet.", fxx, fy, u * 0.9, [0.8, 0.8, 0.9, 0.9]);
                fg.text_s("Add someone by their player name!", fxx, fy + 10.0 * u, u * 0.8, [0.7, 0.7, 0.85, 0.85]);
            }
            for f in social.friends.iter() {
                if fy + 20.0 * u > py + ph - 4.0 * u {
                    break;
                }
                let dot = if f.online { [0.35, 1.0, 0.5, 1.0] } else { [0.5, 0.5, 0.55, 1.0] };
                fg.rect(fxx + 1.0 * u, fy + 3.0 * u, 4.0 * u, 4.0 * u, dot);
                fg.text_s(&f.name, fxx + 8.0 * u, fy, u, [1.0; 4]);
                let st = match (&f.world, f.online) {
                    (Some(wn), true) if f.room.is_some() => format!("Playing {} - open to friends", wn),
                    (_, true) => f.status.clone(),
                    _ => ui::offline_text(f.seen),
                };
                fg.text_s(&st, fxx + 8.0 * u, fy + 9.0 * u, u * 0.7, [0.7, 0.75, 0.9, 0.9]);
                if let (Some(room), true) = (&f.room, f.online) {
                    self.button(&mut fg, fxx + inner - 34.0 * u, fy + 1.0 * u, 34.0 * u, 15.0 * u, "Join", true, [0.25, 0.7, 0.5, 0.95], u * 0.85, Act::Join(room.clone()));
                }
                fy += 20.0 * u;
            }
            for n in social.outgoing.iter() {
                if fy + 12.0 * u > py + ph - 4.0 * u {
                    break;
                }
                fg.text_s(&format!("{} (request sent)", n), fxx + 8.0 * u, fy, u * 0.8, [0.65, 0.65, 0.8, 0.85]);
                fy += 11.0 * u;
            }
        }

        // ---- bottom buttons
        let bw = 110.0 * u;
        let bh = 24.0 * u;
        let bx = w - bw - 16.0 * u;
        let by = h - bh - 14.0 * u;
        let newer = self.update_available();
        let li = self.logged_in();
        let inst = self.installed.is_some();
        // one main button: INSTALL until the game is there, UPDATE when a new version is out,
        // PLAY once everything is up to date
        if self.busy {
            self.button(&mut fg, bx, by, bw, bh, "DOWNLOADING", false, [0.3, 0.55, 0.95, 0.95], u * 1.6, Act::Update);
        } else if !inst || newer {
            let pulse = 0.12 * (t * 3.0).sin();
            self.button(&mut fg, bx, by, bw, bh, if inst { "UPDATE" } else { "INSTALL" }, true, [0.3 + pulse, 0.55 + pulse, 0.95, 0.95], u * 2.0, Act::Update);
        } else {
            self.button(&mut fg, bx, by, bw, bh, "PLAY", li, [0.25, 0.75, 0.5, 0.95], u * 2.0, Act::Play);
        }
        self.button(&mut fg, 16.0 * u, by + bh - 14.0 * u, 90.0 * u, 14.0 * u, "Open game folder", true, [0.3, 0.3, 0.45, 0.95], u, Act::Folder);
        let mb = |b: u64| b as f64 / 1_048_576.0;
        if let Some((part, total, t0)) = &self.dl {
            // progress bar: how much is downloaded, of how much, and how fast
            let got = std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
            // in the strip at the bottom, between "Open game folder" and the buttons,
            // so it never covers the update notes above
            let x0 = 16.0 * u + 100.0 * u;
            let bw2 = (bx - 16.0 * u - x0).max(40.0 * u);
            let y0 = by + 1.0 * u;
            let bh2 = 9.0 * u;
            let f = if *total > 0 { (got as f32 / *total as f32).clamp(0.0, 1.0) } else { 0.0 };
            fg.rect(x0 - 1.0 * u, y0 - 1.0 * u, bw2 + 2.0 * u, bh2 + 2.0 * u, [0.3, 0.6, 0.8, 0.8]);
            fg.rect(x0, y0, bw2, bh2, [0.06, 0.06, 0.12, 1.0]);
            let shine = 0.1 * (t * 4.0).sin();
            fg.rect(x0, y0, bw2 * f, bh2, [0.3 + shine, 0.75 + shine, 1.0, 1.0]);
            let secs = (self.t - *t0).max(0.1);
            let speed = mb(got) / secs;
            let ts = (u * 0.85).max(1.0);
            let left = if speed > 0.01 && *total > got { format!("  {}s left", ((mb(*total - got)) / speed).ceil() as u64) } else { String::new() };
            // the longest version that still fits under the bar
            let mut options = Vec::new();
            if *total > 0 {
                options.push(format!("{:.1} / {:.1} MB  {}%  {:.1} MB/s{}", mb(got), mb(*total), (f * 100.0) as u32, speed, left));
                options.push(format!("{:.1} / {:.1} MB  {}%{}", mb(got), mb(*total), (f * 100.0) as u32, left));
                options.push(format!("{:.1} / {:.1} MB", mb(got), mb(*total)));
                options.push(format!("{}%", (f * 100.0) as u32));
            } else {
                options.push(format!("{:.1} MB  {:.1} MB/s", mb(got), speed));
            }
            let txt = options.iter().find(|o| Batch::text_width(o, ts) <= bw2).cloned().unwrap_or_default();
            fg.text_s(&txt, x0, y0 + bh2 + 4.0 * u, ts, [0.85, 0.9, 1.0, 1.0]);
        } else if (newer || !inst) && !self.busy {
            // how big the download is
            if let Some(l) = self.latest.as_ref().filter(|l| l.size > 0) {
                let here = build_path(l);
                let have = std::fs::metadata(&here).map(|m| m.len() == l.size).unwrap_or(false);
                let txt = if have { "Already downloaded".to_string() } else { format!("Download: {:.1} MB", mb(l.size)) };
                fg.text_s(&txt, bx, by - 8.5 * u, (u * 0.85).max(1.0), [0.7, 0.85, 1.0, 0.95]);
            }
        }
        if !self.status.0.is_empty() {
            let (s, c) = self.status.clone();
            let sy = if self.dl.is_some() { by - 7.0 * u } else { by - 4.0 * u };
            fg.text_s(&s, 16.0 * u, sy, u, c);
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
        let mut hit = None;
        for (hx, hy, hw, hh, a) in self.hits.iter().rev() {
            if x >= *hx && x < hx + hw && y >= *hy && y < hy + hh {
                hit = Some(a.clone());
                break;
            }
        }
        match hit {
            Some(a) => self.act(a),
            None => self.focus = 0,
        }
    }
    fn char_event(&mut self, c: char, _m: KeyMods, _r: bool) {
        if c.is_control() {
            return;
        }
        let f = match self.focus {
            1 => &mut self.name_input,
            2 => &mut self.friend_input,
            _ => return,
        };
        if f.chars().count() < 16 && (c.is_ascii_alphanumeric() || c == '_') {
            f.push(c);
        }
    }
    fn key_down_event(&mut self, k: KeyCode, _m: KeyMods, _r: bool) {
        match k {
            KeyCode::Backspace => {
                match self.focus {
                    1 => {
                        self.name_input.pop();
                    }
                    2 => {
                        self.friend_input.pop();
                    }
                    _ => {}
                }
            }
            KeyCode::Enter | KeyCode::KpEnter => match self.focus {
                1 => self.confirm_name(),
                2 => self.act(Act::AddFriend),
                _ => {}
            },
            _ => {}
        }
    }
}

/// bumped whenever the launcher itself changes; published as "launcher=N" in latest.txt
const LAUNCHER_BUILD: u32 = 16;

/// The launcher updates itself: if GitHub has a newer launcher, download it, swap it in
/// (Windows lets us rename the running exe, not overwrite it) and start the new one.
/// Returns true when the new launcher was started and this one should quit.
fn self_update() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let old = if cfg!(windows) { me.with_extension("old.exe") } else { me.with_extension("old") };
    let _ = std::fs::remove_file(&old); // left over from the last update
    if std::env::var("AETHER_LAUNCHER_UPDATED").is_ok() {
        return false;
    }
    let dir = work_dir();
    let tmp = dir.join("launcher_check.txt");
    let _ = std::fs::remove_file(&tmp);
    if !fetch_latest_txt(&tmp, "6") {
        return false; // offline: just carry on
    }
    let txt = std::fs::read_to_string(&tmp).unwrap_or_default();
    let _ = std::fs::remove_file(&tmp);
    let head: Vec<&str> = txt.lines().take_while(|l| l.trim() != "---").collect();
    let remote: u32 = head.iter().find_map(|l| l.strip_prefix("launcher=")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    // each launcher build also has its own file name, which no cache can mix up
    let lkey = format!("launcher_file{}=", OS_KEY);
    let file = head.iter().find_map(|l| l.strip_prefix(lkey.as_str())).map(|v| v.trim().to_string()).filter(|f| safe_name(f) && (!cfg!(windows) || f.ends_with(".exe")));
    let bkey = format!("launcher{}=", OS_KEY);
    let remote: u32 = head.iter().find_map(|l| l.strip_prefix(bkey.as_str())).and_then(|v| v.trim().parse().ok()).unwrap_or(remote);
    if remote <= LAUNCHER_BUILD {
        return false;
    }
    let new = dir.join(if cfg!(windows) { "launcher_new.exe" } else { "launcher_new" });
    let _ = std::fs::remove_file(&new);
    // cache-buster: GitHub's CDN may otherwise hand out the previous launcher for a few minutes
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let url = match &file {
        Some(f) => format!("{}{}", REMOTE_BASE, f),
        None if cfg!(windows) => format!("{}AetherBlock%20Launcher.exe?t={}", REMOTE_BASE, stamp),
        None => return false,
    };
    if download(&url, &new).is_err() {
        return false;
    }
    // the very same file as ours (stale copy): nothing to do, try again next time
    if std::fs::read(&new).ok() == std::fs::read(&me).ok() {
        let _ = std::fs::remove_file(&new);
        return false;
    }
    // sanity check: a real Windows program of a sensible size
    let ok = std::fs::read(&new).map(|b| b.len() > 200_000 && is_program(&b)).unwrap_or(false);
    if !ok {
        let _ = std::fs::remove_file(&new);
        return false;
    }
    if std::fs::rename(&me, &old).is_err() {
        return false;
    }
    if std::fs::rename(&new, &me).is_err() && std::fs::copy(&new, &me).is_err() {
        let _ = std::fs::rename(&old, &me); // put the old one back
        return false;
    }
    let _ = std::fs::remove_file(&new);
    make_runnable(&me);
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::Command::new(&me).args(args).env("AETHER_LAUNCHER_UPDATED", "1").spawn().is_ok()
}

fn main() {
    remove_old_updates();
    if self_update() {
        return;
    }
    miniquad::start(
        conf::Conf {
            window_title: "AetherBlock Launcher".into(),
            window_width: 1100,
            window_height: 660,
            window_resizable: true,
            ..Default::default()
        },
        || Box::new(Launcher::new()),
    );
}

/// a one-click starter for the dedicated server, next to the launcher
fn write_server_script() {
    #[cfg(windows)]
    let (name, text) = (
        "Start Server.bat",
        "@echo off\r\nrem AetherBlock dedicated server: runs your last played world.\r\nrem Another world: Start Server.bat --world \"My World\"   New world: Start Server.bat --new \"Name\"\r\ncd /d \"%~dp0game\"\r\nstart \"\" AetherBlock.exe --server %*\r\n",
    );
    #[cfg(not(windows))]
    let (name, text) = (
        "start-server.sh",
        "#!/bin/sh\n# AetherBlock dedicated server: runs your last played world.\n# Another world: ./start-server.sh --world \"My World\"   New world: ./start-server.sh --new \"Name\"\ncd \"$(dirname \"$0\")/game\" && exec ./AetherBlock --server \"$@\"\n",
    );
    let p = base_dir().join(name);
    if std::fs::read_to_string(&p).map(|t| t != text).unwrap_or(true) {
        let _ = std::fs::write(&p, text);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
        }
    }
}

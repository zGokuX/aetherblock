// Map and compass. Every chunk you have been near is remembered as a little coloured picture
// (top block colour, shaded by height, water by depth) and saved with the world.
// - M opens the big map (survival: you need a Map in your inventory)
// - holding a Map shows a minimap in the corner, holding a Compass shows a heading strip
//   with a red mark towards your spawn point / bed
use crate::blocks::*;
use crate::menu::{centered, panel, ui_scale};
use crate::ui::Batch;
use crate::world::{idx, CH, CW};
use crate::{Screen, Stage};
use glam::Vec3;
use miniquad::*;
use std::collections::HashMap;

pub const TEX: usize = 256;

#[derive(Default)]
pub struct MapState {
    /// per chunk: (chunk version seen, 16x16 colours + heights)
    pub cols: HashMap<(i32, i32), (u32, Vec<[u8; 4]>)>,
    pub avg: Vec<u8>,
    pub tex: Option<TextureId>,
    /// blocks per texel on the big map
    pub zoom: f32,
    /// what the texture currently shows: (centre x, centre z, zoom, time made)
    pub shown: (i32, i32, f32, f64),
    pub dirty: bool,
}

fn rgb(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

impl MapState {
    fn colour(&self, b: BlockId) -> [f32; 3] {
        match b {
            GRASS => rgb(0x5f9a3c),
            SNOW_GRASS | SNOW => rgb(0xeef2f6),
            OAK_LEAVES | BIRCH_LEAVES => rgb(0x3d7a2c),
            PINE_LEAVES => rgb(0x2e5a34),
            AETHER_LEAVES => rgb(0x46b0c0),
            DEAD_GRASS => rgb(0x8a8068),
            DEAD_LEAVES => rgb(0x6a6250),
            TALL_GRASS | WHEAT => rgb(0x6aa848),
            _ => {
                let t = def(b).tex[0] as usize * 4;
                if t + 2 < self.avg.len() {
                    [self.avg[t] as f32 / 255.0, self.avg[t + 1] as f32 / 255.0, self.avg[t + 2] as f32 / 255.0]
                } else {
                    [0.5, 0.5, 0.5]
                }
            }
        }
    }

    /// picture of one chunk seen from above
    fn scan(&self, blocks: &[u8]) -> Vec<[u8; 4]> {
        let mut out = vec![[0u8; 4]; CW * CW];
        for z in 0..CW {
            for x in 0..CW {
                let mut depth = 0;
                let mut c = [0.0f32; 3];
                let mut top = 0;
                for y in (1..CH).rev() {
                    let b = blocks[idx(x, y, z)];
                    if b == AIR || (is_decor(b) && b != WHEAT) {
                        continue;
                    }
                    if is_water(b) {
                        depth += 1;
                        if depth == 1 {
                            top = y;
                        }
                        continue;
                    }
                    if depth == 0 {
                        top = y;
                    }
                    c = self.colour(b);
                    break;
                }
                if depth > 0 {
                    let k = (depth as f32 / 12.0).min(1.0);
                    let w = rgb(0x3a6ec8);
                    let d = rgb(0x1c3a80);
                    c = [w[0] + (d[0] - w[0]) * k, w[1] + (d[1] - w[1]) * k, w[2] + (d[2] - w[2]) * k];
                }
                if is_lava(blocks[idx(x, top.max(1), z)]) {
                    c = rgb(0xff6a1a);
                }
                out[z * CW + x] = [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, top.min(255) as u8];
            }
        }
        out
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.cols.len() * (8 + 1024));
        for ((cx, cz), (_, c)) in &self.cols {
            v.extend_from_slice(&cx.to_le_bytes());
            v.extend_from_slice(&cz.to_le_bytes());
            for p in c {
                v.extend_from_slice(p);
            }
        }
        v
    }

    pub fn load_bytes(&mut self, b: &[u8]) {
        let rec = 8 + CW * CW * 4;
        for r in b.chunks_exact(rec) {
            let cx = i32::from_le_bytes([r[0], r[1], r[2], r[3]]);
            let cz = i32::from_le_bytes([r[4], r[5], r[6], r[7]]);
            let c: Vec<[u8; 4]> = r[8..].chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
            self.cols.insert((cx, cz), (u32::MAX, c));
        }
    }

    /// RGBA picture centred on (x, z), `zoom` blocks per texel; unknown land stays dark
    fn render(&self, cx: i32, cz: i32, zoom: f32) -> Vec<u8> {
        let mut img = vec![0u8; TEX * TEX * 4];
        let h = TEX as i32 / 2;
        for ty in 0..TEX as i32 {
            for tx in 0..TEX as i32 {
                let wx = cx + ((tx - h) as f32 * zoom).floor() as i32;
                let wz = cz + ((ty - h) as f32 * zoom).floor() as i32;
                let key = (wx.div_euclid(CW as i32), wz.div_euclid(CW as i32));
                let o = ((ty as usize) * TEX + tx as usize) * 4;
                let Some((_, c)) = self.cols.get(&key) else {
                    img[o..o + 4].copy_from_slice(&[46, 40, 34, 255]);
                    continue;
                };
                let lx = wx.rem_euclid(CW as i32) as usize;
                let lz = wz.rem_euclid(CW as i32) as usize;
                let p = c[lz * CW + lx];
                // hill shading from the height of the column to the north
                let nz = wz - zoom.max(1.0) as i32;
                let north = self.cols.get(&(wx.div_euclid(CW as i32), nz.div_euclid(CW as i32))).map(|(_, c)| c[(nz.rem_euclid(CW as i32) as usize) * CW + lx][3]).unwrap_or(p[3]);
                let k = (1.0 + (p[3] as f32 - north as f32) * 0.08).clamp(0.7, 1.3) * (0.85 + p[3] as f32 / 1200.0);
                img[o] = (p[0] as f32 * k).min(255.0) as u8;
                img[o + 1] = (p[1] as f32 * k).min(255.0) as u8;
                img[o + 2] = (p[2] as f32 * k).min(255.0) as u8;
                img[o + 3] = 255;
            }
        }
        img
    }
}

impl Stage {
    pub fn map_reset(&mut self) {
        let avg = std::mem::take(&mut self.map.avg);
        let tex = self.map.tex.take();
        self.map = MapState { avg, tex, zoom: 1.0, ..Default::default() };
    }

    /// remember the land around us: a couple of chunks per frame
    pub fn map_tick(&mut self) {
        if self.map.zoom == 0.0 {
            self.map.zoom = 1.0;
        }
        if !self.spawned || self.map.avg.is_empty() {
            return;
        }
        let me = self.player.pos;
        let (pcx, pcz) = ((me.x / CW as f32).floor() as i32, (me.z / CW as f32).floor() as i32);
        let mut done = 0;
        let r = self.cfg.render_distance.min(12);
        'outer: for d in 0..=r {
            for dz in -d..=d {
                for dx in -d..=d {
                    if dx.abs().max(dz.abs()) != d {
                        continue;
                    }
                    let key = (pcx + dx, pcz + dz);
                    let Some(slot) = self.world.chunks.get(&key) else { continue };
                    let Some(b) = slot.blocks.as_ref() else { continue };
                    if self.map.cols.get(&key).map(|c| c.0 == slot.version).unwrap_or(false) {
                        continue;
                    }
                    let pic = self.map.scan(b);
                    self.map.cols.insert(key, (slot.version, pic));
                    self.map.dirty = true;
                    done += 1;
                    if done >= 2 {
                        break 'outer;
                    }
                }
            }
        }
    }

    pub fn has_item(&self, item: crate::survival::Item) -> bool {
        !self.survival || self.inv.count(item) > 0
    }

    pub fn open_map(&mut self) {
        if self.survival && self.inv.count(crate::survival::MAP) == 0 {
            self.say("You need a map (craft one, or buy it from a cartographer)");
            return;
        }
        self.screen = Screen::Map;
        self.grab(false);
        self.lmb = false;
        self.rmb = false;
        self.map.shown.3 = -1.0;
    }

    pub fn map_scroll(&mut self, dy: f32) {
        let z = self.map.zoom;
        self.map.zoom = if dy > 0.0 { (z * 0.5).max(0.5) } else { (z * 2.0).min(8.0) };
        self.map.shown.3 = -1.0;
    }

    /// make sure the map texture shows the area around the player at this zoom
    pub fn map_texture(&mut self, zoom: f32) -> Option<TextureId> {
        let me = self.player.pos;
        let (cx, cz) = (me.x.floor() as i32, me.z.floor() as i32);
        let s = self.map.shown;
        let moved = (s.0 - cx).abs() as f32 > zoom * 4.0 || (s.1 - cz).abs() as f32 > zoom * 4.0;
        let stale = self.time - s.3 > 1.0 && self.map.dirty;
        if self.map.tex.is_none() || moved || stale || s.2 != zoom || s.3 < 0.0 {
            let img = self.map.render(cx, cz, zoom);
            match self.map.tex {
                Some(t) => self.ctx.texture_update(t, &img),
                None => {
                    let t = self.ctx.new_texture_from_rgba8(TEX as u16, TEX as u16, &img);
                    self.ctx.texture_set_filter(t, FilterMode::Nearest, MipmapFilterMode::None);
                    self.map.tex = Some(t);
                }
            }
            self.map.shown = (cx, cz, zoom, self.time);
            self.map.dirty = false;
        }
        self.map.tex
    }

    /// where on screen the map goes: (x, y, size, zoom); None = no map now
    pub fn map_rect(&self) -> Option<(f32, f32, f32, f32)> {
        let sc = ui_scale(self);
        let (w, h) = self.screen_size;
        if self.screen == Screen::Map {
            let size = (h - 90.0 * sc).min(w - 40.0 * sc).max(100.0);
            return Some((w * 0.5 - size * 0.5, h * 0.5 - size * 0.5 + 6.0 * sc, size, self.map.zoom.max(0.5)));
        }
        if self.screen == Screen::Playing && self.survival && self.held_item() == crate::survival::MAP {
            let size = 110.0 * sc;
            return Some((w - size - 10.0 * sc, 10.0 * sc, size, 0.5));
        }
        None
    }

    /// textured quad for the map (drawn with the map texture)
    pub fn map_quad(&self, b: &mut Batch) {
        let Some((x, y, s, _)) = self.map_rect() else { return };
        b.quad([[x, y], [x + s, y], [x + s, y + s], [x, y + s]], [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], [1.0, 1.0, 1.0, 1.0]);
    }

    /// frame, markers and labels around / on the map (font batch, drawn after the map)
    pub fn map_overlay(&self, b: &mut Batch) {
        let Some((x, y, s, zoom)) = self.map_rect() else { return };
        let sc = ui_scale(self);
        let big = self.screen == Screen::Map;
        let t = sc.max(1.0);
        let c = [0.35, 0.8, 0.95, 0.8];
        b.rect(x - t, y - t, s + 2.0 * t, t, c);
        b.rect(x - t, y + s, s + 2.0 * t, t, c);
        b.rect(x - t, y, t, s, c);
        b.rect(x + s, y, t, s, c);
        let me = self.player.pos;
        let span = TEX as f32 * zoom; // blocks across
        let to_screen = |p: Vec3| -> Option<(f32, f32)> {
            let u = (p.x - me.x) / span + 0.5;
            let v = (p.z - me.z) / span + 0.5;
            if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                Some((x + u * s, y + v * s))
            } else {
                None
            }
        };
        // spawn / bed
        if let Some(sp) = self.spawn_pt {
            if let Some((sx, sy)) = to_screen(sp) {
                b.rect(sx - 3.0 * t, sy - 3.0 * t, 6.0 * t, 6.0 * t, [0.95, 0.85, 0.3, 1.0]);
            }
        }
        // other players
        if let Some(m) = &self.mp {
            for r in m.players.values() {
                if let Some((sx, sy)) = to_screen(r.pos) {
                    b.rect(sx - 2.5 * t, sy - 2.5 * t, 5.0 * t, 5.0 * t, [0.3, 0.7, 1.0, 1.0]);
                    if big {
                        b.text_s(&r.name, sx + 4.0 * t, sy - 3.0 * t, (sc * 0.75).max(1.0), [1.0, 1.0, 1.0, 0.95]);
                    }
                }
            }
        }
        // waypoints and your grave
        for (name, p) in &self.waypoints {
            if let Some((sx, sy)) = to_screen(*p) {
                b.rect(sx - 3.0 * t, sy - 3.0 * t, 6.0 * t, 6.0 * t, [0.0, 0.0, 0.0, 0.8]);
                b.rect(sx - 2.0 * t, sy - 2.0 * t, 4.0 * t, 4.0 * t, [0.4, 0.85, 1.0, 1.0]);
                if big {
                    b.text_s(name, sx + 5.0 * t, sy - 3.0 * t, (sc * 0.75).max(1.0), [0.75, 0.95, 1.0, 1.0]);
                }
            }
        }
        if let Some(g) = self.grave_at {
            if let Some((sx, sy)) = to_screen(Vec3::new(g[0] as f32, g[1] as f32, g[2] as f32)) {
                b.rect(sx - 1.0 * t, sy - 4.0 * t, 2.0 * t, 8.0 * t, [0.9, 0.9, 0.95, 1.0]);
                b.rect(sx - 3.0 * t, sy - 2.0 * t, 6.0 * t, 2.0 * t, [0.9, 0.9, 0.95, 1.0]);
                if big {
                    b.text_s("Grave", sx + 5.0 * t, sy - 3.0 * t, (sc * 0.75).max(1.0), [0.9, 0.9, 0.95, 1.0]);
                }
            }
        }
        // you: a dot and a little line showing where you look
        let (cx, cy) = (x + s * 0.5, y + s * 0.5);
        let dir = (self.player.yaw.sin(), -self.player.yaw.cos());
        for k in 0..6 {
            let d = k as f32 * 1.6 * t;
            b.rect(cx + dir.0 * d - 1.2 * t, cy + dir.1 * d - 1.2 * t, 2.4 * t, 2.4 * t, [1.0, 1.0, 1.0, 1.0]);
        }
        b.rect(cx - 3.0 * t, cy - 3.0 * t, 6.0 * t, 6.0 * t, [0.95, 0.25, 0.2, 1.0]);
        if big {
            let ts = (sc * 0.8).max(1.0);
            centered(b, "MAP", x + s * 0.5, y - 14.0 * sc, sc, [1.0, 0.85, 0.5, 1.0]);
            centered(b, "N", x + s * 0.5, y + 4.0 * t, ts, [1.0, 1.0, 1.0, 0.9]);
            // position and help, kept inside the map
            let pos = format!("X {}  Z {}  ({} blocks)", me.x.floor(), me.z.floor(), span as i32);
            b.rect(x, y, Batch::text_width(&pos, ts) + 8.0 * sc, 9.0 * ts + 2.0 * sc, [0.0, 0.0, 0.0, 0.45]);
            b.text_s(&pos, x + 4.0 * sc, y + 3.0 * sc, ts, [0.9, 0.9, 1.0, 0.9]);
            let lh = 9.0 * ts;
            b.rect(x, y + s - lh * 2.0 - 4.0 * sc, s, lh * 2.0 + 4.0 * sc, [0.0, 0.0, 0.0, 0.45]);
            crate::menu::centered_in(b, "Scroll: zoom   N: mark a waypoint here", x + s * 0.5, y + s - lh * 2.0 - 1.0 * sc, ts, s - 8.0 * sc, [0.9, 0.9, 1.0, 0.9]);
            crate::menu::centered_in(b, "Right click a waypoint: remove   M / Esc: close", x + s * 0.5, y + s - lh - 1.0 * sc, ts, s - 8.0 * sc, [0.9, 0.9, 1.0, 0.9]);
        }
    }

    /// compass strip at the top of the screen while holding a compass
    pub fn draw_compass(&self, b: &mut Batch) {
        if self.screen != Screen::Playing || !self.survival || self.held_item() != crate::survival::COMPASS {
            return;
        }
        let sc = ui_scale(self);
        let (w, _) = self.screen_size;
        let bw = 180.0 * sc;
        let bh = 16.0 * sc;
        let x0 = w * 0.5 - bw * 0.5;
        let y0 = 8.0 * sc;
        panel(b, x0, y0, bw, bh, sc, 0.9);
        let yaw = self.player.yaw;
        let fov = std::f32::consts::PI * 0.9; // what the strip shows
        let place = |ang: f32| -> Option<f32> {
            let mut d = ang - yaw;
            while d > std::f32::consts::PI {
                d -= std::f32::consts::TAU;
            }
            while d < -std::f32::consts::PI {
                d += std::f32::consts::TAU;
            }
            if d.abs() < fov * 0.5 {
                Some(w * 0.5 + d / fov * bw)
            } else {
                None
            }
        };
        let ts = (sc * 0.9).max(1.0);
        // yaw 0 looks towards -Z = north
        for (name, a) in [("N", 0.0f32), ("E", 1.5708), ("S", 3.1416), ("W", -1.5708)] {
            if let Some(px) = place(a) {
                centered(b, name, px, y0 + 4.0 * sc, ts, if name == "N" { [1.0, 0.4, 0.35, 1.0] } else { [1.0, 1.0, 1.0, 0.95] });
            }
        }
        for k in 0..24 {
            let a = k as f32 * std::f32::consts::TAU / 24.0;
            if let Some(px) = place(a) {
                b.rect(px - 0.5 * sc, y0 + bh - 4.0 * sc, sc, 3.0 * sc, [1.0, 1.0, 1.0, 0.5]);
            }
        }
        if let Some(sp) = self.spawn_pt {
            let d = sp - self.player.pos;
            let a = d.x.atan2(-d.z);
            if let Some(px) = place(a) {
                b.rect(px - 2.0 * sc, y0 + 2.0 * sc, 4.0 * sc, bh - 4.0 * sc, [0.95, 0.8, 0.25, 0.9]);
            }
            let dist = Vec3::new(d.x, 0.0, d.z).length();
            centered(b, &format!("Home {} m", dist as i32), w * 0.5, y0 + bh + 3.0 * sc, (sc * 0.75).max(1.0), [0.95, 0.85, 0.5, 0.9]);
        }
        for (name, p) in &self.waypoints {
            let d = *p - self.player.pos;
            if let Some(px) = place(d.x.atan2(-d.z)) {
                b.rect(px - 1.5 * sc, y0 + 2.0 * sc, 3.0 * sc, bh - 4.0 * sc, [0.4, 0.85, 1.0, 0.9]);
                let s = (sc * 0.6).max(1.0);
                let txt = format!("{} {}m", name, Vec3::new(d.x, 0.0, d.z).length() as i32);
                centered(b, &txt, px, y0 + bh + 14.0 * sc, s, [0.75, 0.95, 1.0, 0.9]);
            }
        }
        b.rect(w * 0.5 - 0.5 * sc, y0 + 1.0 * sc, sc, bh - 2.0 * sc, [1.0, 0.3, 0.3, 0.9]);
    }
}

// Boats and fishing, waypoint labels, and the little HUD extras (boss bar, achievement toasts,
// the active favour, the waypoint name prompt).
use crate::audio::Sfx;
use crate::blocks::*;
use crate::character::Species;
use crate::menu::{centered, panel, ui_scale};
use crate::mp::Role;
use crate::survival;
use crate::ui::Batch;
use crate::{Screen, Stage};
use glam::{Mat4, Vec3};

pub struct Bobber {
    pub pos: Vec3,
    pub vel: Vec3,
    pub in_water: bool,
    /// seconds until a fish bites
    pub wait: f32,
    /// > 0 while a fish is on the hook
    pub bite: f32,
    pub age: f32,
}

impl Stage {
    /// right click with a boat: put it on the water in front of us
    pub fn place_boat(&mut self) -> bool {
        let eye = self.player.eye();
        let dir = self.player.look_dir();
        let mut at = None;
        for k in 1..24 {
            let p = eye + dir * (k as f32 * 0.25);
            let c = [p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32];
            let b = self.world.block(c[0], c[1], c[2]);
            if is_water(b) {
                // the surface above
                let mut y = c[1];
                while is_water(self.world.block(c[0], y + 1, c[2])) && y < c[1] + 8 {
                    y += 1;
                }
                at = Some(Vec3::new(p.x, y as f32 + 0.6, p.z));
                break;
            }
            if def(b).solid {
                break;
            }
        }
        let Some(at) = at else {
            self.say("Boats go on water");
            return false;
        };
        self.spawn_boat(at, self.player.yaw);
        if self.survival {
            self.inv.consume(self.slot);
            self.sync_hotbar();
        }
        self.swing = 1.0;
        self.audio.play(Sfx::Splash, 0.6);
        true
    }

    pub fn spawn_boat(&mut self, at: Vec3, yaw: f32) {
        match self.mp_role() {
            Some(Role::Client) => self.fx_send(crate::combat::fx::BOAT, at, Vec3::new(yaw, 0.0, 0.0), ""),
            _ => {
                self.ents.spawn_test(crate::entities::Kind::Animal(Species::Boat), 0, at, yaw);
                if let Some(e) = self.ents.list.last_mut() {
                    e.tame = 1.0;
                    e.saddled = true;
                }
            }
        }
    }

    /// boats that are around, saved with the world (they are not natural creatures)
    pub fn boats_text(&self) -> String {
        self.ents.list.iter().filter(|e| e.kind == crate::entities::Kind::Animal(Species::Boat) && e.dying <= 0.0).map(|e| format!("{},{},{},{}\n", e.pos.x, e.pos.y, e.pos.z, e.yaw)).collect()
    }

    pub fn boats_from(&mut self, t: &str) {
        for line in t.lines() {
            let f: Vec<f32> = line.split(',').filter_map(|x| x.parse().ok()).collect();
            if f.len() == 4 {
                self.spawn_boat(Vec3::new(f[0], f[1] + 0.3, f[2]), f[3]);
            }
        }
    }

    // ------------------------------------------------------------------ fishing
    /// right click with a fishing rod: cast, or pull the line in
    pub fn fish_use(&mut self) {
        self.swing = 1.0;
        if let Some(b) = self.bobber.take() {
            if b.bite > 0.0 {
                self.catch_fish(b.pos);
            } else {
                self.audio.play(Sfx::Whoosh, 0.3);
            }
            if self.survival && self.inv.wear(self.slot) {
                self.say("Your fishing rod broke");
            }
            self.sync_hotbar();
            return;
        }
        let dir = self.player.look_dir();
        let pos = self.player.eye() + dir * 0.6;
        self.bobber = Some(Bobber { pos, vel: dir * 11.0 + Vec3::new(0.0, 2.5, 0.0), in_water: false, wait: 0.0, bite: 0.0, age: 0.0 });
        self.audio.play(Sfx::Whoosh, 0.5);
    }

    fn catch_fish(&mut self, at: Vec3) {
        let r = self.rand();
        let (item, n, what) = if r < 0.72 {
            (survival::RAW_FISH, 1, "a fish")
        } else if r < 0.8 {
            (survival::RAW_FISH, 2, "two fish")
        } else if r < 0.88 {
            ([survival::LEATHER, survival::STICK, survival::FEATHER][(self.rand() * 3.0) as usize % 3], 1, "some junk")
        } else {
            ([survival::AETHER_SHARD, survival::IRON_INGOT, survival::SADDLE, survival::GOLD_INGOT][(self.rand() * 4.0) as usize % 4], 1, "a treasure!")
        };
        let left = if self.survival { self.inv.add(item, n) } else { n };
        if left > 0 {
            let toward = (self.player.eye() - at).normalize_or_zero();
            self.spawn_drop(item, left, at + toward * 0.5);
        }
        self.sync_hotbar();
        self.say(&format!("You caught {}", what));
        self.audio.play(Sfx::Pop, 0.9);
        self.splash_at(at);
        if item == survival::RAW_FISH {
            self.achieve(crate::quests::ach::FISH);
        }
    }

    pub fn fishing_tick(&mut self, dt: f32) {
        let Some(mut b) = self.bobber.take() else { return };
        let holding = self.held_item() == survival::FISHING_ROD && self.screen != Screen::Dead;
        if !holding || (b.pos - self.player.pos).length() > 28.0 || b.age > 120.0 {
            return; // line snaps back
        }
        b.age += dt;
        let c = [b.pos.x.floor() as i32, (b.pos.y - 0.05).floor() as i32, b.pos.z.floor() as i32];
        let here = self.world.block(c[0], c[1], c[2]);
        if is_water(here) {
            if !b.in_water {
                b.in_water = true;
                b.wait = 5.0 + self.rand() * 15.0;
                self.splash_at(b.pos);
                b.vel = Vec3::ZERO;
            }
            // float at the surface
            let surface = c[1] as f32 + 0.9;
            let dip = if b.bite > 0.0 { 0.25 } else { 0.0 };
            b.pos.y += (surface - dip + (b.age * 2.0).sin() * 0.03 - b.pos.y) * (dt * 6.0).min(1.0);
            b.pos.x += b.vel.x * dt;
            b.pos.z += b.vel.z * dt;
            if b.bite > 0.0 {
                b.bite -= dt;
                if b.bite <= 0.0 {
                    b.wait = 4.0 + self.rand() * 12.0; // it got away
                }
            } else {
                b.wait -= dt;
                // a bigger chance when it rains
                if self.rain_local > 0.3 {
                    b.wait -= dt * 0.5;
                }
                if b.wait <= 0.0 {
                    b.bite = 1.3;
                    self.splash_at(b.pos);
                    self.fx_send(crate::combat::fx::SPLASH, b.pos, Vec3::ZERO, "");
                }
            }
        } else if def(here).solid {
            b.vel = Vec3::ZERO;
        } else {
            b.in_water = false;
            b.vel.y -= 18.0 * dt;
            b.vel *= (-dt * 0.4).exp();
            let np = b.pos + b.vel * dt;
            let nb = self.world.block(np.x.floor() as i32, np.y.floor() as i32, np.z.floor() as i32);
            if def(nb).solid {
                b.vel = Vec3::ZERO;
            } else {
                b.pos = np;
            }
        }
        self.bobber = Some(b);
    }

    // ------------------------------------------------------------------ waypoints
    pub fn start_waypoint(&mut self) {
        self.wp_input = Some(String::new());
    }

    pub fn waypoint_key(&mut self, k: miniquad::KeyCode) -> bool {
        let Some(s) = &mut self.wp_input else { return false };
        match k {
            miniquad::KeyCode::Enter | miniquad::KeyCode::KpEnter => {
                let name = s.trim().to_string();
                self.wp_input = None;
                if !name.is_empty() {
                    let p = self.player.pos;
                    self.add_waypoint(name.clone(), p, true);
                    self.say(&format!("Waypoint \"{}\" marked", name));
                }
            }
            miniquad::KeyCode::Escape => self.wp_input = None,
            miniquad::KeyCode::Backspace => {
                s.pop();
            }
            _ => {}
        }
        true
    }

    pub fn waypoint_char(&mut self, c: char) -> bool {
        let Some(s) = &mut self.wp_input else { return false };
        if s.chars().count() < 20 && !c.is_control() {
            s.push(c);
        }
        true
    }

    /// right click on the big map: remove the waypoint under the mouse
    pub fn map_right_click(&mut self, mx: f32, my: f32) {
        let Some((x, y, s, zoom)) = self.map_rect() else { return };
        let me = self.player.pos;
        let span = crate::map::TEX as f32 * zoom;
        let sc = ui_scale(self);
        let hit = self.waypoints.iter().position(|(_, p)| {
            let sx = x + ((p.x - me.x) / span + 0.5) * s;
            let sy = y + ((p.z - me.z) / span + 0.5) * s;
            (sx - mx).abs() < 6.0 * sc && (sy - my).abs() < 6.0 * sc
        });
        if let Some(i) = hit {
            let (n, _) = self.waypoints.remove(i);
            self.say(&format!("Waypoint \"{}\" removed", n));
        }
    }

    /// names floating over waypoints in the world
    pub fn world_labels(&self, b: &mut Batch, vp: Mat4, w: f32, h: f32) {
        if self.screen != Screen::Playing {
            return;
        }
        let sc = ui_scale(self);
        let eye = self.player.eye();
        for (name, p) in &self.waypoints {
            let d = (*p - eye).length();
            let at = *p + Vec3::new(0.0, 2.5 + (d / 30.0).min(6.0), 0.0);
            let c = vp * at.extend(1.0);
            if c.w <= 0.1 || d < 3.0 {
                continue;
            }
            let sx = (c.x / c.w * 0.5 + 0.5) * w;
            let sy = (1.0 - (c.y / c.w * 0.5 + 0.5)) * h;
            if sx < -50.0 || sx > w + 50.0 || sy < -20.0 || sy > h + 20.0 {
                continue;
            }
            let s = (sc * 0.8).max(1.0);
            let txt = format!("{}  {} m", name, d as i32);
            let tw = Batch::text_width(&txt, s);
            b.rect(sx - tw * 0.5 - 4.0, sy - 3.0, tw + 8.0, 7.0 * s + 6.0, [0.05, 0.1, 0.2, 0.55]);
            b.rect(sx - 2.0 * s, sy + 7.0 * s + 3.0, 4.0 * s, 4.0 * s, [0.4, 0.85, 1.0, 0.9]);
            b.text(&txt, sx - tw * 0.5, sy, s, [0.75, 0.95, 1.0, 1.0]);
        }
    }

    /// boss bar, achievement toasts, favour progress, bow draw, waypoint prompt
    pub fn hud_extras(&self, b: &mut Batch) {
        let sc = ui_scale(self);
        let (w, h) = self.screen_size;
        let ts = (sc * 0.8).max(1.0);
        if self.screen == Screen::Playing {
            if let Some((name, f)) = &self.gear.boss_bar {
                let bw = 220.0 * sc;
                let x = w * 0.5 - bw * 0.5;
                let y = 30.0 * sc;
                centered(b, name, w * 0.5, y - 11.0 * sc, sc, [1.0, 0.6, 0.3, 1.0]);
                b.rect(x - 2.0, y - 2.0, bw + 4.0, 8.0 * sc + 4.0, [0.0, 0.0, 0.0, 0.7]);
                b.rect(x, y, bw * f, 8.0 * sc, [0.95, 0.35, 0.1, 1.0]);
                b.rect(x, y, bw * f, 2.0 * sc, [1.0, 0.75, 0.3, 1.0]);
            }
            if let Some(t) = self.favour_hud() {
                let tw = Batch::text_width(&t, ts);
                b.rect(w - tw - 14.0 * sc, h * 0.32 - 3.0 * sc, tw + 8.0 * sc, 7.0 * ts + 6.0 * sc, [0.0, 0.0, 0.0, 0.4]);
                b.text_s(&t, w - tw - 10.0 * sc, h * 0.32, ts, [1.0, 0.9, 0.6, 1.0]);
            }
            if self.gear.draw > 0.0 {
                let bw = 40.0 * sc;
                b.rect(w * 0.5 - bw * 0.5, h * 0.5 + 12.0 * sc, bw, 3.0 * sc, [0.0, 0.0, 0.0, 0.5]);
                let full = self.gear.draw >= 1.0;
                b.rect(w * 0.5 - bw * 0.5, h * 0.5 + 12.0 * sc, bw * self.gear.draw, 3.0 * sc, if full { [1.0, 0.9, 0.4, 1.0] } else { [1.0, 1.0, 1.0, 0.9] });
            }
            if let Some(bb) = &self.bobber {
                if bb.bite > 0.0 {
                    centered(b, "A bite! Right click!", w * 0.5, h * 0.5 + 18.0 * sc, ts, [0.6, 0.9, 1.0, 1.0]);
                }
            }
        }
        // toasts, stacked at the top right
        for (k, (a, left)) in self.goals.toasts.iter().enumerate() {
            let (title, desc) = crate::quests::ACHIEVEMENTS[*a as usize];
            let bw = 170.0 * sc;
            let bh = 30.0 * sc;
            let slide = ((5.0 - left).min(*left) * 4.0).clamp(0.0, 1.0);
            let x = w - (bw + 8.0 * sc) * slide;
            let y = 8.0 * sc + k as f32 * (bh + 4.0 * sc);
            panel(b, x, y, bw, bh, sc, 0.95);
            b.text_s("Achievement get!", x + 8.0 * sc, y + 5.0 * sc, ts, [1.0, 0.85, 0.3, 1.0]);
            b.text_s(title, x + 8.0 * sc, y + 16.0 * sc, sc.max(1.0), [1.0, 1.0, 1.0, 1.0]);
            let _ = desc;
        }
        if let Some(s) = &self.wp_input {
            let bw = 200.0 * sc;
            let bh = 40.0 * sc;
            let x = w * 0.5 - bw * 0.5;
            let y = h * 0.5 - bh * 0.5;
            panel(b, x, y, bw, bh, sc, 1.0);
            centered(b, "Name this place:", w * 0.5, y + 6.0 * sc, ts, [0.6, 0.95, 1.0, 1.0]);
            b.rect(x + 8.0 * sc, y + 18.0 * sc, bw - 16.0 * sc, 14.0 * sc, [0.05, 0.05, 0.1, 0.9]);
            let cur = if (self.time * 2.0) as i64 % 2 == 0 { "_" } else { "" };
            if crate::textedit::selected() && !s.is_empty() {
                let u = sc.max(1.0);
                b.rect(x + 11.0 * sc, y + 20.0 * sc, Batch::text_width(s, u) + 2.0 * u, 9.0 * u, [0.2, 0.45, 0.95, 0.75]);
            }
            b.text_s(&format!("{}{}", s, cur), x + 12.0 * sc, y + 21.0 * sc, sc.max(1.0), [1.0, 1.0, 1.0, 1.0]);
            centered(b, "Enter: save (shared with friends)   Esc: cancel", w * 0.5, y + bh + 4.0 * sc, ts, [0.9, 0.9, 1.0, 0.75]);
        }
    }
}

/// a fishing float and its line from the rod (atlas texture)
pub fn bobber_geom(st: &Stage, hand: Vec3, v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let Some(b) = &st.bobber else { return };
    let l = st.world.light(b.pos.x.floor() as i32, b.pos.y.floor() as i32, b.pos.z.floor() as i32);
    let m = Mat4::from_translation(b.pos);
    crate::character::atlas_box(&m, [-0.08, 0.0, -0.08], [0.08, 0.1, 0.08], t::WOOL0, l, v, ix);
    crate::character::atlas_box(&m, [-0.07, -0.08, -0.07], [0.07, 0.0, 0.07], t::WHITE_WOOL, l, v, ix);
    // the line sags between the rod tip and the float
    let n = 12;
    let mut prev = hand;
    for k in 1..=n {
        let f = k as f32 / n as f32;
        let p = hand.lerp(b.pos + Vec3::new(0.0, 0.1, 0.0), f) - Vec3::new(0.0, (f * (1.0 - f)) * 1.2, 0.0);
        let d = p - prev;
        let len = d.length();
        if len > 1e-3 {
            let rot = glam::Quat::from_rotation_arc(Vec3::Z, d / len);
            let mm = Mat4::from_rotation_translation(rot, prev);
            crate::character::atlas_box(&mm, [-0.008, -0.008, 0.0], [0.008, 0.008, len], t::WHITE_WOOL, l, v, ix);
        }
        prev = p;
    }
}

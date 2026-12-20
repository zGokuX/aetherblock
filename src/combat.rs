// Fighting gear: armour (worn, absorbs damage), shields (hold right mouse to block hits from
// the front), bows and arrows (hold right mouse to draw, let go to shoot), the Magma Warden's
// fire, and graves that keep your things when you die.
use crate::audio::Sfx;
use crate::blocks::*;
use crate::character::Species;
use crate::entities::{Ev, Kind};
use crate::mp::Role;
use crate::net::{self, W};
use crate::survival::{self, Stack};
use crate::Stage;
use glam::Vec3;

pub const ARROW: u8 = 0;
pub const FIREBALL: u8 = 1;

pub struct Shot {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    pub stuck: bool,
    pub kind: u8,
    /// shot by the local player (it can hurt creatures and be picked up)
    pub mine: bool,
    pub dmg: f32,
}

#[derive(Default)]
pub struct Gear {
    pub shots: Vec<Shot>,
    /// how far the bow is drawn (0..1)
    pub draw: f32,
    pub blocking: bool,
    /// the right button was just pressed (one-shot actions like casting a line)
    pub rmb_fresh: bool,
    /// seconds until we look for the volcano's guardian again
    pub boss_cd: f32,
    /// boss bar: (name, health 0..1) of the nearest boss
    pub boss_bar: Option<(String, f32)>,
}

/// network effects relayed between players (M_FX)
pub mod fx {
    pub const ARROW: u8 = 1;
    pub const FIREBALL: u8 = 2;
    pub const QUAKE: u8 = 3;
    pub const WAYPOINT: u8 = 4;
    pub const SPLASH: u8 = 5;
    pub const BOAT: u8 = 6;
    pub const SLEEP: u8 = 7;
}

pub const BOSS_DOWN: &str = "The Magma Warden has been defeated!";

impl Stage {
    pub fn blocking(&self) -> bool {
        self.gear.blocking
    }

    /// right button held with a shield or a bow; arrows, fireballs, graves
    /// test hooks: AETHER_ARMOR=<material 1..3> wears a full set, AETHER_GO=aether travels up,
    /// AETHER_BOSS=1 goes to the nearest volcano heart, AETHER_GRAVE=1 dies once
    fn gear_test_hooks(&mut self) {
        use std::sync::atomic::{AtomicBool, Ordering};
        static DONE: AtomicBool = AtomicBool::new(false);
        if !self.spawned || self.time < 2.0 || DONE.load(Ordering::Relaxed) {
            return;
        }
        DONE.store(true, Ordering::Relaxed);
        if let Ok(m) = std::env::var("AETHER_ARMOR") {
            let m: u16 = m.parse().unwrap_or(2).clamp(1, 3);
            for k in 0..4u16 {
                let item = survival::ARMOR0 + (m - 1) * 4 + k;
                self.inv.armor[k as usize] = Some(Stack { item, count: 1, dur: survival::max_durability(item) });
            }
        }
        if let Ok(v) = std::env::var("AETHER_GO") {
            let p = self.player.pos;
            if v == "big" {
                // hover beside the nearest great island
                if let Some(is) = self.tgen.big_isle_near(crate::terrain::AETHER_X + p.x as i32, p.z as i32) {
                    self.portal.pending = Some((Vec3::new(is.x as f32 - is.r * 1.4, is.y as f32 + 35.0, is.z as f32), true, 0.0));
                    self.portal.exact = true;
                    self.player.flying = true;
                    self.player.yaw = std::f32::consts::FRAC_PI_2;
                    self.player.pitch = -0.35;
                }
            } else {
                self.portal.pending = Some((Vec3::new(p.x + crate::terrain::AETHER_X as f32, p.y, p.z), true, 0.0));
            }
        }
        if std::env::var("AETHER_BOSS").is_ok() {
            let me = self.player.pos;
            let mut best: Option<[i32; 3]> = None;
            for r in [2000, 6000, 15000] {
                for (_, c) in self.tgen.chambers_near(me.x as i32, me.z as i32, r) {
                    let d = |c: [i32; 3]| ((c[0] as f32 - me.x).powi(2) + (c[2] as f32 - me.z).powi(2)).sqrt();
                    if best.map(|b| d(c) < d(b)).unwrap_or(true) {
                        best = Some(c);
                    }
                }
                if best.is_some() {
                    break;
                }
            }
            if let Some(c) = best {
                self.portal.pending = Some((Vec3::new(c[0] as f32 + 7.5, c[1] as f32, c[2] as f32 + 0.5), false, 0.0));
                self.portal.exact = true;
                self.player.flying = false;
            }
        }
        if std::env::var("AETHER_OASIS").is_ok() {
            let me = self.player.pos;
            let mut best: Option<crate::terrain::Oasis> = None;
            for r in [1500, 4000] {
                for o in self.tgen.oases_near(me.x as i32, me.z as i32, r) {
                    let d = |o: &crate::terrain::Oasis| ((o.x as f32 - me.x).powi(2) + (o.z as f32 - me.z).powi(2)).sqrt();
                    if best.map(|b| d(&o) < d(&b)).unwrap_or(true) {
                        best = Some(o);
                    }
                }
                if best.is_some() {
                    break;
                }
            }
            if let Some(o) = best {
                let f: f32 = std::env::var("AETHER_OASIS").ok().and_then(|v| v.parse().ok()).unwrap_or(0.6);
                self.portal.pending = Some((Vec3::new(o.x as f32 + o.rx * f, o.y as f32 + 2.0, o.z as f32 + 0.5), false, 0.0));
                self.portal.exact = true;
                self.player.flying = true;
            }
        }
        if std::env::var("AETHER_SLEEP").is_ok() {
            // build a bed in front of us and lie down in it
            let p = self.player.pos;
            let (x, z) = (p.x.floor() as i32 + 2, p.z.floor() as i32);
            let mut y = crate::world::CH as i32 - 2;
            while y > 1 && !def(self.world.block(x, y - 1, z)).solid {
                y -= 1;
            }
            for k in 0..4 {
                for dx in -2..4 {
                    for dz in -2..3 {
                        self.world.set(x + dx, y + k, z + dz, AIR);
                    }
                }
            }
            self.world.set(x, y, z, BED_HEAD);
            self.world.set(x + 1, y, z, BED_FOOT);
            self.target = Some(crate::world::Hit { pos: [x, y, z], block: BED_HEAD, normal: [0, 1, 0] });
            self.tod = 0.62;
            self.try_sleep_pub();
        }
        if std::env::var("AETHER_FISH").is_ok() {
            self.player.pitch = -0.2;
            self.fish_use();
        }
        if std::env::var("AETHER_GRAVE").is_ok() && self.survival {
            self.hurt(100.0, "tested a grave");
        }
    }

    pub fn gear_tick(&mut self, dt: f32) {
        self.gear_test_hooks();
        // test hook: keep swinging the arm (AETHER_SWING=<phase 0..1> freezes it there)
        if let Ok(v) = std::env::var("AETHER_SWING") {
            self.swing = v.parse::<f32>().unwrap_or(0.5);
        }
        // test hook: AETHER_RMB keeps the right button held (shield up / bow drawn)
        if std::env::var("AETHER_RMB").is_ok() && self.screen == crate::Screen::Playing {
            self.rmb = true;
            self.grabbed = true;
        }
        let playing = self.screen == crate::Screen::Playing && self.grabbed && !self.vit.dead;
        let held = self.held_item();
        self.gear.blocking = playing && self.rmb && held == survival::SHIELD;
        let g = if self.gear.blocking { 1.0 } else { 0.0 };
        self.guard += (g - self.guard) * (dt * 14.0).min(1.0);
        // the bow
        let can_shoot = !self.survival || self.inv.count(survival::ARROW) > 0;
        if playing && self.rmb && held == survival::BOW && can_shoot {
            if self.gear.draw == 0.0 {
                self.audio.play(Sfx::Click, 0.4);
            }
            self.gear.draw = (self.gear.draw + dt * 1.1).min(1.0);
        } else if self.gear.draw > 0.0 {
            let d = self.gear.draw;
            self.gear.draw = 0.0;
            if held == survival::BOW && d > 0.15 && can_shoot && playing {
                self.shoot_arrow(d);
            }
        }
        self.shots_tick(dt);
        self.boss_tick(dt);
        self.fishing_tick(dt);
    }

    fn shoot_arrow(&mut self, charge: f32) {
        let dir = self.player.look_dir();
        let pos = self.player.eye() + dir * 0.4;
        let vel = dir * (14.0 + 30.0 * charge) + self.player.vel * 0.3;
        let dmg = 2.0 + 7.0 * charge * charge;
        if self.survival {
            self.inv.take(survival::ARROW, 1);
            if self.inv.wear(self.slot) {
                self.say("Your bow broke");
            }
            self.sync_hotbar();
        }
        self.gear.shots.push(Shot { pos, vel, life: 0.0, stuck: false, kind: ARROW, mine: true, dmg });
        self.audio.play(Sfx::Whoosh, 0.5 + charge * 0.4);
        self.swing = 0.6;
        self.fx_send(fx::ARROW, pos, vel, "");
    }

    /// arrows and fireballs fly, fall and hit things
    fn shots_tick(&mut self, dt: f32) {
        if self.gear.shots.is_empty() {
            return;
        }
        let me = self.player.pos;
        let mut shots = std::mem::take(&mut self.gear.shots);
        let mut hits: Vec<(u32, f32, Vec3)> = Vec::new();
        let mut burst: Vec<Vec3> = Vec::new();
        let mut kindle: Vec<[i32; 3]> = Vec::new();
        let mut hurt_me: Vec<(f32, Vec3)> = Vec::new();
        let mut picked = 0;
        for s in shots.iter_mut() {
            s.life += dt;
            if s.stuck {
                // stuck arrows can be picked up again
                if s.mine && self.survival && (s.pos - (me + Vec3::new(0.0, 0.8, 0.0))).length() < 1.6 && s.life > 0.4 {
                    s.life = 999.0;
                    picked += 1;
                }
                continue;
            }
            let g = if s.kind == FIREBALL { 12.0 } else { 20.0 };
            s.vel.y -= g * dt;
            s.vel *= (-dt * 0.1).exp();
            let seg = s.vel * dt;
            let n = (seg.length() / 0.3).ceil().max(1.0) as i32;
            let step = seg / n as f32;
            for _ in 0..n {
                let np = s.pos + step;
                // creatures (only our own arrows hurt them: one player decides each hit)
                if s.mine && s.kind == ARROW {
                    let len = step.length().max(1e-4);
                    if let Some((id, d)) = self.ents.pick(s.pos, step / len, len) {
                        if self.riding.map(|r| r.0) != Some(id) {
                            let _ = d;
                            hits.push((id, s.dmg * (s.vel.length() / 40.0).clamp(0.5, 1.2), s.pos));
                            s.life = 999.0;
                            break;
                        }
                    }
                }
                // the local player is hit by fire
                if s.kind == FIREBALL && (np - (me + Vec3::new(0.0, 0.9, 0.0))).length() < 1.0 {
                    hurt_me.push((s.dmg, s.pos));
                    burst.push(np);
                    s.life = 999.0;
                    break;
                }
                let c = [np.x.floor() as i32, np.y.floor() as i32, np.z.floor() as i32];
                let b = self.world.block(c[0], c[1], c[2]);
                if def(b).solid || (s.kind == FIREBALL && is_water(b)) {
                    if s.kind == FIREBALL {
                        burst.push(s.pos);
                        if !is_water(b) {
                            kindle.push([s.pos.x.floor() as i32, s.pos.y.floor() as i32, s.pos.z.floor() as i32]);
                        }
                        if (s.pos - (me + Vec3::new(0.0, 0.9, 0.0))).length() < 2.2 {
                            hurt_me.push((s.dmg * 0.6, s.pos));
                        }
                        s.life = 999.0;
                    } else {
                        s.stuck = true;
                        s.life = 0.0;
                        s.vel = step.normalize_or(Vec3::Y) * 0.01;
                        if (s.pos - me).length() < 24.0 {
                            self.audio.play(Sfx::Place(material(b)), 0.3);
                        }
                    }
                    break;
                }
                s.pos = np;
            }
            // fire leaves a trail
            if s.kind == FIREBALL && self.cfg.particles && !s.stuck {
                let v = Vec3::new(self.rand() - 0.5, self.rand() * 0.5, self.rand() - 0.5);
                let mut p = crate::Particle::new(s.pos, v, 0.5, 0.12, [1.0, 0.5 + self.rand() * 0.3, 0.1, 1.0]);
                p.gravity = -1.0;
                p.glow = true;
                self.particles.push(p);
            }
        }
        shots.retain(|s| if s.stuck { s.life < 40.0 } else { s.life < 8.0 });
        self.gear.shots = shots;
        if picked > 0 {
            self.inv.add(survival::ARROW, picked);
            self.sync_hotbar();
            self.audio.play(Sfx::Pop, 0.5);
        }
        for (id, dmg, from) in hits {
            self.hit_entity(id, dmg, from);
            self.achieve(crate::quests::ach::BOW);
        }
        // fireballs set fire to what they hit (the host runs the fire)
        if self.mp_role() != Some(Role::Client) {
            for c in kindle {
                if self.rand() < 0.6 {
                    self.ignite(c);
                }
            }
        }
        for p in burst {
            self.fire_burst(p);
        }
        for (dmg, from) in hurt_me {
            self.hurt_from(dmg, "was burned by the Magma Warden", from);
        }
    }

    pub fn fire_burst(&mut self, p: Vec3) {
        if (p - self.player.pos).length() < 40.0 {
            self.audio.play(Sfx::Hiss, 0.8);
        }
        if self.cfg.particles {
            for _ in 0..30 {
                let v = Vec3::new(self.rand() - 0.5, self.rand() * 0.8, self.rand() - 0.5) * 6.0;
                let mut q = crate::Particle::new(p, v, 0.6 + self.rand() * 0.4, 0.1, [1.0, 0.4 + self.rand() * 0.5, 0.08, 1.0]);
                q.gravity = 8.0;
                q.glow = true;
                q.collide = true;
                self.particles.push(q);
            }
        }
    }

    /// damage a creature (the host decides, clients ask the host)
    pub fn hit_entity(&mut self, id: u32, dmg: f32, from: Vec3) {
        match self.mp_role() {
            Some(Role::Client) => {
                if let Some(m) = &self.mp {
                    let mut w = W::new();
                    w.u8(net::M_ENT_ACT).u32(id).u8(10 + dmg.round().clamp(1.0, 40.0) as u8);
                    m.conn.send(w.b);
                }
            }
            _ => self.ents.events.push(Ev::Hit { id, from, by: 0, dmg }),
        }
        self.audio.play(Sfx::Pop, 0.6);
    }

    /// damage coming from a point: a shield held towards it blocks most of it
    pub fn hurt_from(&mut self, amount: f32, why: &str, from: Vec3) {
        let mut amount = amount;
        if self.gear.blocking {
            let to = Vec3::new(from.x - self.player.pos.x, 0.0, from.z - self.player.pos.z).normalize_or_zero();
            let look = self.player.look_dir();
            let face = Vec3::new(look.x, 0.0, look.z).normalize_or_zero();
            if to.dot(face) > 0.25 {
                amount *= 0.2;
                self.audio.play(Sfx::Place(Mat::Wood), 1.0);
                self.hand_lag.y += 0.1;
                if self.survival && self.held_item() == survival::SHIELD && self.inv.wear(self.slot) {
                    self.say("Your shield broke");
                    self.sync_hotbar();
                }
            }
        }
        self.hurt(amount, why);
    }

    /// worn armour softens a hit (not falls, drowning or the void) and wears down
    pub fn armor_absorb(&mut self, amount: f32, why: &str) -> f32 {
        if why.contains("fell") || why == "drowned" {
            return amount;
        }
        let p = self.inv.protection();
        if p <= 0.0 {
            return amount;
        }
        for name in self.inv.wear_armor() {
            self.say(&format!("Your {} broke", name.to_lowercase()));
        }
        amount * (1.0 - p)
    }

    /// what the creature update asked for that touches the players
    pub fn boss_out(&mut self, o: crate::entities::Out) {
        use crate::entities::Out;
        match o {
            Out::Fireball(from, vel) => {
                self.gear.shots.push(Shot { pos: from, vel, life: 0.0, stuck: false, kind: FIREBALL, mine: false, dmg: if crate::event::xmas() { 2.0 } else { 4.0 } });
                self.fx_send(fx::FIREBALL, from, vel, "");
                if (from - self.player.pos).length() < 40.0 {
                    self.audio.play(Sfx::Whoosh, 0.9);
                }
            }
            Out::Summon(kind, p) => {
                if let Kind::Animal(sp) = kind {
                    if self.ents.monsters_near(p, 16.0) < 9 {
                        self.ents.spawn_monster(sp, 0, p);
                        self.fire_burst(p);
                    }
                }
            }
            Out::Quake(p, r, dmg) => {
                self.quake(p, r, dmg);
                self.fx_send(fx::QUAKE, p, Vec3::new(r, dmg, 0.0), "");
            }
            _ => {}
        }
    }

    pub fn quake(&mut self, p: Vec3, r: f32, dmg: f32) {
        let d = (self.player.pos - p).length();
        if d < 30.0 {
            self.audio.play(Sfx::Thunder, 0.5);
            self.player.land_shake = 0.25;
        }
        if d < r && self.player.on_ground {
            let away = Vec3::new(self.player.pos.x - p.x, 0.0, self.player.pos.z - p.z).normalize_or(Vec3::X);
            self.player.vel += away * 6.0 + Vec3::new(0.0, 7.0, 0.0);
            let dmg = if crate::event::xmas() { dmg * 0.5 } else { dmg };
            self.hurt(dmg * (1.0 - d / r * 0.5), "was crushed by the Magma Warden");
        }
        if self.cfg.particles {
            for k in 0..40 {
                let a = k as f32 / 40.0 * std::f32::consts::TAU;
                let v = Vec3::new(a.cos() * 7.0, 2.0 + self.rand() * 2.0, a.sin() * 7.0);
                let mut q = crate::Particle::new(p + Vec3::new(0.0, 0.2, 0.0), v, 0.7, 0.12, [0.35, 0.3, 0.28, 1.0]);
                q.gravity = 10.0;
                q.collide = true;
                self.particles.push(q);
            }
        }
    }

    /// share a visible effect with the other players
    pub fn fx_send(&self, kind: u8, pos: Vec3, vel: Vec3, text: &str) {
        let Some(m) = &self.mp else { return };
        let mut w = W::new();
        if m.role == Role::Host {
            w.u32(0);
        }
        w.u8(net::M_FX).u32(m.my_id).u8(kind).f32(pos.x).f32(pos.y).f32(pos.z).f32(vel.x).f32(vel.y).f32(vel.z).str(text);
        m.conn.send(w.b);
    }

    /// an effect from another player (host: also pass it on)
    pub fn fx_recv(&mut self, origin: u32, kind: u8, pos: Vec3, vel: Vec3, text: String) {
        let ok = pos.is_finite() && vel.is_finite() && pos.length() < 1.0e7 && vel.length() < 200.0;
        if !ok {
            return;
        }
        match kind {
            fx::ARROW => {
                self.gear.shots.push(Shot { pos, vel, life: 0.0, stuck: false, kind: ARROW, mine: false, dmg: 0.0 });
                if (pos - self.player.pos).length() < 30.0 {
                    self.audio.play(Sfx::Whoosh, 0.5);
                }
            }
            fx::FIREBALL => {
                self.gear.shots.push(Shot { pos, vel, life: 0.0, stuck: false, kind: FIREBALL, mine: false, dmg: 4.0 });
            }
            fx::QUAKE => self.quake(pos, vel.x.clamp(0.0, 12.0), vel.y.clamp(0.0, 10.0)),
            fx::WAYPOINT => {
                let name: String = text.chars().filter(|c| !c.is_control()).take(24).collect();
                if !name.trim().is_empty() {
                    let who = self.mp.as_ref().and_then(|m| m.players.get(&origin)).map(|p| p.name.clone()).unwrap_or_else(|| "A friend".into());
                    self.add_waypoint(name.clone(), pos, false);
                    self.chat_add(format!("{} shared the waypoint \"{}\"", who, name), [0.6, 0.9, 1.0, 1.0]);
                }
            }
            fx::SPLASH => self.splash_at(pos),
            fx::SLEEP => {
                if self.mp_role() != Some(Role::Client) {
                    let who = self.mp.as_ref().and_then(|m| m.players.get(&origin)).map(|p| p.name.clone()).unwrap_or_else(|| "Someone".into());
                    self.pass_night(Some(who));
                }
            }
            fx::BOAT => {
                if self.mp_role() != Some(Role::Client) {
                    self.spawn_boat(pos, vel.x);
                }
            }
            _ => {}
        }
        // the host passes it on to everyone else
        if let Some(m) = &self.mp {
            if m.role == Role::Host && origin != m.my_id {
                let mut w = W::new();
                w.u32(0).u8(net::M_FX).u32(origin).u8(kind).f32(pos.x).f32(pos.y).f32(pos.z).f32(vel.x).f32(vel.y).f32(vel.z).str(&text);
                m.conn.send(w.b);
            }
        }
    }

    pub fn splash_at(&mut self, p: Vec3) {
        if (p - self.player.pos).length() < 30.0 {
            self.audio.play(Sfx::Splash, 0.5);
        }
        if self.cfg.particles {
            for _ in 0..14 {
                let v = Vec3::new(self.rand() - 0.5, 1.5 + self.rand(), self.rand() - 0.5) * 2.0;
                let mut q = crate::Particle::new(p, v, 0.5, 0.06, [0.75, 0.85, 1.0, 0.8]);
                q.gravity = 14.0;
                self.particles.push(q);
            }
        }
    }

    // ------------------------------------------------------------------ graves
    /// dying in survival: everything you carried goes into a grave where you fell
    pub fn make_grave(&mut self) -> bool {
        let mut items: Vec<Option<Stack>> = Vec::new();
        for s in self.inv.slots.iter().chain(self.inv.armor.iter()) {
            if s.is_some() {
                items.push(*s);
            }
        }
        if let Some(c) = self.inv.cursor.take() {
            items.push(Some(c));
        }
        if items.is_empty() {
            return true;
        }
        // a free spot at (or just above) where we died; never in the void
        let p = self.player.pos;
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        let mut y = (p.y.floor() as i32).clamp(2, crate::world::CH as i32 - 3);
        let free = |b: BlockId| b == AIR || liquid(b).is_some() || def(b).shape == Shape::Cross;
        let mut found = None;
        for k in 0..12 {
            let yy = y + k;
            if free(self.world.block(x, yy, z)) {
                found = Some(yy);
                break;
            }
        }
        let Some(yy) = found else { return false };
        y = yy;
        // fell into the void or lava: rest on the nearest ground below instead, else here
        let pos = [x, y, z];
        self.set_block_any(pos, GRAVE);
        let text = crate::chests::to_text(&items);
        self.chests.map.insert(pos, crate::chests::from_text(&text));
        if let Some(m) = &self.mp {
            if m.role == Role::Client {
                let mut w = W::new();
                w.u8(net::M_CHEST_SET).i32(x).i32(y).i32(z).str(&text);
                m.conn.send(w.b);
            }
        }
        self.grave_at = Some(pos);
        true
    }

    /// right click on a grave: take everything back
    pub fn open_grave(&mut self, pos: [i32; 3]) {
        if self.mp_role() == Some(Role::Client) && !self.chests.map.contains_key(&pos) {
            // ask the host what is inside; `loot_grave` runs when the answer comes
            if let Some(m) = &self.mp {
                let mut w = W::new();
                w.u8(net::M_CHEST_REQ).i32(pos[0]).i32(pos[1]).i32(pos[2]);
                m.conn.send(w.b);
            }
            self.chests.waiting = Some(pos);
            return;
        }
        self.loot_grave(pos);
    }

    pub fn loot_grave(&mut self, pos: [i32; 3]) {
        let items = self.chests.map.remove(&pos).unwrap_or_default();
        let at = Vec3::new(pos[0] as f32 + 0.5, pos[1] as f32 + 0.6, pos[2] as f32 + 0.5);
        let mut n = 0;
        for s in items.into_iter().flatten() {
            n += s.count as u32;
            // armour goes straight back on
            if self.survival {
                if let Some((k, _, _)) = survival::armor(s.item) {
                    if self.inv.armor[k as usize].is_none() {
                        self.inv.armor[k as usize] = Some(s);
                        continue;
                    }
                }
                if let Some(j) = (0..survival::SLOTS).find(|&j| self.inv.slots[j].is_none()) {
                    if survival::max_durability(s.item) > 0 {
                        self.inv.slots[j] = Some(s);
                        continue;
                    }
                }
                let left = self.inv.add(s.item, s.count);
                if left > 0 {
                    self.spawn_drop(s.item, left, at);
                }
            } else {
                self.spawn_drop(s.item, s.count, at);
            }
        }
        if let Some(m) = &self.mp {
            if m.role == Role::Client {
                let mut w = W::new();
                w.u8(net::M_CHEST_SET).i32(pos[0]).i32(pos[1]).i32(pos[2]).str("");
                m.conn.send(w.b);
            }
        }
        self.set_block_any(pos, AIR);
        if self.grave_at == Some(pos) {
            self.grave_at = None;
        }
        self.sync_hotbar();
        self.spawn_break_particles(pos, GRAVE);
        self.audio.play(Sfx::Pop, 1.0);
        self.say(&format!("Recovered {} items from the grave", n));
        self.achieve(crate::quests::ach::GRAVE);
    }

    /// set a block locally and tell the host (or everyone) about it
    pub fn set_block_any(&mut self, p: [i32; 3], id: BlockId) {
        if self.world.set(p[0], p[1], p[2], id) {
            self.fluids.notify(&self.world, p);
        }
        self.mp_local_set(p, id);
    }

    // ------------------------------------------------------------------ the boss
    /// the guardian waits in the heart of every great volcano until it is defeated
    fn boss_tick(&mut self, dt: f32) {
        self.gear.boss_bar = None;
        // the bar shows the nearest boss
        let me = self.player.pos;
        let near = self
            .ents
            .list
            .iter()
            .filter(|e| e.kind == Kind::Animal(Species::MagmaWarden) && e.dying <= 0.0 && (e.pos - me).length() < 40.0)
            .map(|e| e.health / crate::entities::max_health(e.kind))
            .next();
        if let Some(h) = near {
            self.gear.boss_bar = Some(("Magma Warden".into(), h.clamp(0.0, 1.0)));
        }
        if self.mp_role() == Some(Role::Client) {
            return;
        }
        self.gear.boss_cd -= dt;
        if self.gear.boss_cd > 0.0 {
            return;
        }
        self.gear.boss_cd = 2.0;
        for (seed, c) in self.tgen.chambers_near(me.x as i32, me.z as i32, 600) {
            if self.bosses_done.contains(&seed) {
                continue;
            }
            let at = Vec3::new(c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5);
            let close = (at - me).length() < 48.0 || self.mp.as_ref().map(|m| m.players.values().any(|r| (r.pos - at).length() < 48.0)).unwrap_or(false);
            if !close || !self.world.is_loaded(c[0], c[2]) {
                continue;
            }
            let there = self.ents.list.iter().any(|e| e.kind == Kind::Animal(Species::MagmaWarden) && (e.pos - at).length() < 40.0);
            if !there {
                self.ents.spawn_monster(Species::MagmaWarden, 0, at + Vec3::new(0.0, 0.2, 0.0));
                if let Some(e) = self.ents.list.last_mut() {
                    e.seed = seed;
                }
            }
        }
    }

    /// the Warden fell: remember it for good and celebrate
    pub fn boss_defeated(&mut self, seed: u32) {
        if !self.bosses_done.insert(seed) {
            return;
        }
        self.chat_add(BOSS_DOWN.into(), [1.0, 0.7, 0.3, 1.0]);
        self.achieve(crate::quests::ach::BOSS);
    }
}

/// does this item block a click that would otherwise use the block in front (bows, shields)?
pub fn hold_item(item: survival::Item) -> bool {
    item == survival::BOW || item == survival::SHIELD
}

/// geometry for flying and stuck arrows and fireballs (atlas texture)
impl Stage {
    /// Christmas event: greet the player and point the way to Santa's Village
    pub fn xmas_hello(&mut self) {
        if !self.tgen.xmas {
            return;
        }
        let p = self.player.pos;
        let msg = match self.tgen.nearest_santa(p.x as i32, p.z as i32) {
            Some(s) => {
                let (dx, dz) = (s.x as f32 - p.x, s.z as f32 - p.z);
                let dir = if dz.abs() > dx.abs() * 2.0 {
                    if dz < 0.0 { "north" } else { "south" }
                } else if dx.abs() > dz.abs() * 2.0 {
                    if dx < 0.0 { "west" } else { "east" }
                } else {
                    match (dz < 0.0, dx < 0.0) {
                        (true, true) => "north-west",
                        (true, false) => "north-east",
                        (false, true) => "south-west",
                        (false, false) => "south-east",
                    }
                };
                format!("Merry Christmas! Santa's Village is about {} blocks {} ({}, {})", (dx * dx + dz * dz).sqrt() as i32, dir, s.x, s.z)
            }
            None => "Merry Christmas! Look for Santa's Village in the snow".to_string(),
        };
        self.say(&msg);
    }

    /// Christmas event: a decorated fir on the roof of every village well (drawn, not built,
    /// so nothing is left behind in the world after the event)
    pub fn xmas_tree_geom(&mut self, eye: Vec3, v: &mut Vec<f32>, ix: &mut Vec<u32>) {
        if !crate::event::xmas() || eye.x >= crate::terrain::AETHER_START as f32 {
            return;
        }
        if (self.xmas_trees.0 - eye).length() > 32.0 {
            let (x, z) = (eye.x as i32, eye.z as i32);
            let trees = self.tgen.villages_near(x - 160, z - 160, x + 160, z + 160).iter().filter(|vl| vl.biome != crate::terrain::Biome::SantaLand).map(|vl| [vl.cx, vl.y + 5, vl.cz]).collect();
            self.xmas_trees = (eye, trees);
        }
        let tw = self.time as f32;
        for &[x, y, z] in &self.xmas_trees.1 {
            let base = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
            if (base - eye).length() > 150.0 {
                continue;
            }
            // only if the well roof is still there
            if !matches!(self.world.block(x, y - 1, z), DARK_PLANKS | SANDSTONE) {
                continue;
            }
            let l = self.world.light(x, y + 1, z);
            let lit = (l.0, l.1.max(0.55));
            let m = glam::Mat4::from_translation(Vec3::new(x as f32, y as f32, z as f32));
            crate::character::atlas_box(&m, [0.35, 0.0, 0.35], [0.65, 1.0, 0.65], t::PINE_LOG, lit, v, ix);
            // layered cone of festive fir blocks
            for (k, r) in [2.9f32, 2.5, 2.3, 2.0, 1.6, 1.5, 0.9, 0.4].iter().enumerate() {
                let ri = r.ceil() as i32;
                let yy = 1 + k as i32;
                for dz in -ri..=ri {
                    for dx in -ri..=ri {
                        if ((dx * dx + dz * dz) as f32) <= r * r {
                            let o = [dx as f32, yy as f32, dz as f32];
                            crate::character::atlas_box(&m, o, [o[0] + 1.0, o[1] + 1.0, o[2] + 1.0], t::XMAS_LEAVES, lit, v, ix);
                        }
                    }
                }
            }
            // a gold star on top, turning slowly
            let sm = m * glam::Mat4::from_translation(Vec3::new(0.5, 9.6, 0.5)) * glam::Mat4::from_rotation_y(tw * 0.8);
            crate::character::atlas_box(&sm, [-0.35, -0.35, -0.12], [0.35, 0.35, 0.12], t::GILDED, (1.0, 1.0), v, ix);
            let sm2 = sm * glam::Mat4::from_rotation_z(std::f32::consts::FRAC_PI_4);
            crate::character::atlas_box(&sm2, [-0.35, -0.35, -0.1], [0.35, 0.35, 0.1], t::GILDED, (1.0, 1.0), v, ix);
        }
    }
}

pub fn shots_geom(st: &Stage, eye: Vec3, v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    for s in &st.gear.shots {
        if (s.pos - eye).length() > 96.0 {
            continue;
        }
        let l = st.world.light(s.pos.x.floor() as i32, s.pos.y.floor() as i32, s.pos.z.floor() as i32);
        let dir = s.vel.normalize_or(Vec3::NEG_Z);
        if s.kind == FIREBALL {
            let m = glam::Mat4::from_translation(s.pos) * glam::Mat4::from_rotation_y(s.life * 7.0) * glam::Mat4::from_rotation_x(s.life * 5.0);
            crate::character::atlas_box(&m, [-0.3, -0.3, -0.3], [0.3, 0.3, 0.3], T_FIRE, (1.0, 1.0), v, ix);
            crate::character::atlas_box(&m, [-0.2, -0.2, -0.2], [0.2, 0.2, 0.2], T_GLOW, (1.0, 1.0), v, ix);
            continue;
        }
        // arrows: a thin shaft along the flight direction, feathers at the back, a tip at the front
        let rot = glam::Quat::from_rotation_arc(Vec3::NEG_Z, dir);
        let m = glam::Mat4::from_rotation_translation(rot, s.pos);
        crate::character::atlas_box(&m, [-0.03, -0.03, -0.25], [0.03, 0.03, 0.45], t::PLANKS, l, v, ix);
        crate::character::atlas_box(&m, [-0.05, -0.05, -0.4], [0.05, 0.05, -0.25], t::STONE, l, v, ix);
        crate::character::atlas_box(&m, [-0.1, -0.01, 0.3], [0.1, 0.01, 0.5], t::WHITE_WOOL, l, v, ix);
        crate::character::atlas_box(&m, [-0.01, -0.1, 0.3], [0.01, 0.1, 0.5], t::WHITE_WOOL, l, v, ix);
    }
}

const T_FIRE: u8 = t::MAGMA;
const T_GLOW: u8 = t::GLOW_SHROOM;

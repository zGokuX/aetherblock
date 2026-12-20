// Glue between the living-world simulation (entities.rs) and the game: spawning around the
// players, hitting / talking, speech bubbles, sounds, particles and multiplayer sync.
use crate::audio::Sfx;
use crate::entities::{self, Ctx, Ev, Kind, Out};
use crate::mp::Role;
use crate::net::{self, W};
use crate::ui::Batch;
use crate::{Screen, Stage};
use glam::{Mat4, Vec3};

impl Stage {
    pub fn update_entities(&mut self, dt: f32) {
        if !self.spawned || self.current_world.is_none() && self.mp.is_none() && std::env::var("AETHER_AUTOPLAY").is_err() {
            return;
        }
        let role = self.mp_role();
        if role == Some(Role::Client) {
            self.ents.client_update(dt, self.time);
            return;
        }
        // players that animals and villagers react to
        let mut players: Vec<(u32, Vec3, Vec3)> = vec![(0, self.player.pos, self.player.vel)];
        if let Some(m) = &self.mp {
            for (id, r) in &m.players {
                players.push((*id, r.pos, Vec3::new(r.speed, 0.0, 0.0)));
            }
        }
        // populate chunks that just appeared (a couple per frame)
        let mut n = 0;
        let rd = 6;
        let keys: Vec<(i32, i32)> = self
            .world
            .chunks
            .iter()
            .filter(|(k, c)| c.blocks.is_some() && !self.ents.spawned.contains(k))
            .map(|(k, _)| *k)
            .filter(|k| players.iter().any(|p| ((p.1.x / 16.0).floor() as i32 - k.0).abs() <= rd && ((p.1.z / 16.0).floor() as i32 - k.1).abs() <= rd))
            .collect();
        for (cx, cz) in keys {
            // only once the neighbours exist too, so spawns don't fall through the floor
            let ready = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dz)| self.world.chunks.get(&(cx + dx, cz + dz)).map(|c| c.blocks.is_some()).unwrap_or(false));
            if !ready {
                continue;
            }
            self.ents.spawn_chunk(&self.world, &self.tgen, cx, cz, self.tod);
            n += 1;
            if n >= 2 {
                break;
            }
        }
        // players holding wheat (or hay) lure farm animals
        let mut lure: Vec<Vec3> = Vec::new();
        let held = self.held_item();
        let tasty = |h: u16| matches!(h, crate::survival::WHEAT_ITEM | crate::survival::CARROT | crate::survival::SEEDS | crate::survival::APPLE) || h == crate::blocks::WHEAT as u16 || h == crate::blocks::HAY as u16;
        if tasty(held) && self.riding.is_none() {
            lure.push(self.player.pos);
        }
        if let Some(m) = &self.mp {
            for r in m.players.values() {
                if r.st.held == crate::blocks::WHEAT as u16 || r.st.held == crate::blocks::HAY as u16 {
                    lure.push(r.pos);
                }
            }
        }
        let ctx = Ctx { lure: &lure, w: &self.world, players: &players, tod: self.tod, rain: self.rain, time: self.time, hostile: self.survival };
        self.ents.update(dt.min(0.05), &ctx);
        self.ent_clean_t -= dt;
        if self.ent_clean_t <= 0.0 {
            self.ent_clean_t = 2.0;
            let keep = (self.cfg.render_distance as f32 + 2.0) * 16.0;
            let ps: Vec<Vec3> = players.iter().map(|p| p.1).collect();
            self.ents.cleanup(&self.world, &ps, keep);
        }
        // test hook: follow a creature with the camera
        if let Ok(k) = std::env::var("AETHER_WATCH") {
            let start: f64 = std::env::var("AETHER_WATCH_T").ok().and_then(|v| v.parse().ok()).unwrap_or(20.0);
            if self.time > start {
                let want = crate::character::Species::ALL.iter().find(|s| s.name() == k).map(|s| Kind::Animal(*s)).or(Some(Kind::Villager));
                let me = self.player.pos;
                let pick = self.ents.list.iter().filter(|e| Some(e.kind) == want).min_by(|a, b| (a.pos - me).length().total_cmp(&(b.pos - me).length())).map(|e| (e.pos, e.height(), e.yaw));
                if std::env::var("AETHER_DBG").is_ok() && (self.time * 2.0) as i64 != ((self.time - dt as f64) * 2.0) as i64 {
                    if let Some(e) = self.ents.list.iter().filter(|e| Some(e.kind) == want).min_by(|a, b| (a.pos - me).length().total_cmp(&(b.pos - me).length())) {
                        eprintln!("watch t={:.1} {}", self.time, e.debug());
                        if e.debug().contains("stuck=1") || e.debug().contains("stuck=2") {
                            let (x, y, z) = (e.pos.x.floor() as i32, e.pos.y.floor() as i32, e.pos.z.floor() as i32);
                            for dy in [0, 1, 2] {
                                let mut row = String::new();
                                for dz in -2..=2 {
                                    for dx in -2..=2 {
                                        let b = self.world.block(x + dx, y + dy, z + dz);
                                        row.push(if crate::blocks::def(b).solid { '#' } else if b == 0 { '.' } else { 'o' });
                                    }
                                    row.push(' ');
                                }
                                eprintln!("   y+{} {}", dy, row);
                            }
                        }
                    }
                }
                let once = std::env::var("AETHER_WATCH_ONCE").is_ok();
                let placed = once && self.player.flying && self.time > start + 0.5;
                if let (Some((p, h, yaw)), false) = (pick, placed) {
                    let dist: f32 = std::env::var("AETHER_WATCH_D").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0);
                    // stand in front of it
                    let a = yaw + std::env::var("AETHER_WATCH_SIDE").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                    let fwd = Vec3::new(a.sin(), 0.0, -a.cos());
                    let eye_h = 1.62;
                    let cam = p + fwd * dist + Vec3::new(0.0, h * 0.6 + 0.3 - eye_h, 0.0);
                    self.player.pos = cam;
                    self.player.flying = true;
                    self.player.vel = Vec3::ZERO;
                    let to = p + Vec3::new(0.0, h * 0.6, 0.0) - (cam + Vec3::new(0.0, eye_h, 0.0));
                    self.player.yaw = to.x.atan2(-to.z);
                    self.player.pitch = (to.y / to.length()).asin();
                }
            }
        }
        // results: speech, particles, pushes
        let outs = std::mem::take(&mut self.ents.out);
        for o in outs {
            match o {
                Out::Say { id, text } if id == u32::MAX => self.say(&text),
                Out::Say { id, text } => {
                    self.ent_said(id, &text);
                    if let Some(m) = &self.mp {
                        if m.role == Role::Host {
                            let mut w = W::new();
                            w.u32(0).u8(net::M_ENT_SAY).u32(id).str(&text);
                            m.conn.send(w.b);
                        }
                    }
                }
                Out::Poof(p, c) => self.poof(p, c),
                Out::OpenDoor(p) => self.villager_door(p),
                Out::Drop(p, item, n) => self.spawn_drop(item, n, p),
                Out::Hearts(p) => self.hearts(p),
                Out::Died(p, kind, baby) => {
                    self.goals_death(p, kind);
                    if kind == Kind::Animal(crate::character::Species::MagmaWarden) {
                        let near = self.tgen.chambers_near(p.x as i32, p.z as i32, 600).into_iter().find(|(_, c)| (Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) - p).length() < 40.0);
                        if let Some((seed, _)) = near {
                            self.boss_defeated(seed);
                        }
                        if let Some(m) = &self.mp {
                            let mut w = W::new();
                            w.u32(0).u8(net::M_CHAT).str("").str(crate::combat::BOSS_DOWN);
                            m.conn.send(w.b);
                        }
                    }
                    if self.survival && !baby {
                        for (item, n) in death_drops(kind, self.rand(), self.rand()) {
                            self.spawn_drop(item, n, p);
                        }
                    }
                    if self.cfg.particles {
                        for _ in 0..24 {
                            let v = Vec3::new(self.rand() - 0.5, self.rand() * 0.9, self.rand() - 0.5) * 2.5;
                            let g = 0.75 + self.rand() * 0.2;
                            let o = Vec3::new(self.rand() - 0.5, self.rand() * 0.6, self.rand() - 0.5) * 0.8;
                            self.spawn_puff(p + o, v, [g, g, g, 0.9]);
                        }
                    }
                    self.audio.play(Sfx::Pop, 0.9);
                }
                Out::Push { by, vel, dmg, why } => {
                    if by == 0 || Some(by) == self.mp.as_ref().map(|m| m.my_id) {
                        let from = self.player.pos - Vec3::new(vel.x, 0.0, vel.z).normalize_or_zero() * 2.0;
                        let blocked = self.gear.blocking;
                        self.player.vel += if blocked { vel * 0.3 } else { vel };
                        // Christmas event: creatures hit half as hard
                        let dmg = if crate::event::xmas() { dmg * 0.5 } else { dmg };
                        self.hurt_from(dmg, why, from);
                    }
                }
                o @ (Out::Fireball(..) | Out::Summon(..) | Out::Quake(..)) => self.boss_out(o),
                Out::SetBlock(p, id) => {
                    if self.world.set(p[0], p[1], p[2], id) {
                        self.fluids.notify(&self.world, p);
                    }
                }
            }
        }
        // host: stream the creatures to the other players
        if let Some(m) = &self.mp {
            if m.role == Role::Host {
                let near: Vec<Vec3> = m.players.values().map(|r| r.pos).collect();
                if let Some(b) = self.ents.encode(dt, &near) {
                    let mut w = W::new();
                    w.u32(0).u8(net::M_ENTS);
                    w.b.extend_from_slice(&b);
                    m.conn.send(w.b);
                }
            }
        }
    }

    /// a creature said something: bubble + chat line when close
    pub fn ent_said(&mut self, id: u32, text: &str) {
        let eye = self.player.eye();
        let mut info = None;
        if let Some(e) = self.ents.list.iter_mut().find(|e| e.id == id) {
            e.say = Some((text.to_string(), 4.5));
            e.talk = e.talk.max(2.0);
            info = Some((e.name.clone(), (e.pos - eye).length(), e.seed));
        }
        if let Some((name, d, seed)) = info {
            // their voice: soft made-up syllables, each villager low or high
            if d < 24.0 {
                let v = (1.0 - d / 24.0).powf(1.5) * 0.75;
                self.audio.play(Sfx::Babble((seed % 2) as u8), v);
            }
            if d < 14.0 {
                self.chat_add(format!("<{}> {}", name, text), [0.85, 1.0, 0.85, 1.0]);
            }
        }
    }

    /// animals calling: now and then, when scared, when hurt; wolves howl at night, frogs croak
    pub fn entity_voices(&mut self, dt: f32) {
        use crate::audio::voice::*;
        use crate::character::Species as S;
        if dt <= 0.0 || !self.spawned {
            return;
        }
        let eye = self.player.eye();
        let night = entities::is_night(self.tod);
        let mut seen: Vec<u32> = Vec::new();
        let mut plays: Vec<(u8, u8, f32)> = Vec::new();
        let t = self.time;
        // a herd shouldn't sound like a choir: idle calls keep a little gap between them
        let mut gap = self.voices.get(&u32::MAX).map(|g| g.0).unwrap_or(0.0) - dt;
        // sleeping villagers snore softly
        let mut snores: Vec<(u8, f32)> = Vec::new();
        for e in self.ents.list.iter() {
            if !e.sleeping || e.kind != Kind::Villager {
                continue;
            }
            let d = (e.pos - eye).length();
            if d > 14.0 {
                continue;
            }
            let st = self.voices.entry(e.id ^ 0x4000_0000).or_insert((((e.id % 7) as f32) * 0.45, false, false));
            st.0 -= dt;
            if st.0 <= 0.0 {
                st.0 = 3.0 + ((e.id % 5) as f32) * 0.25;
                snores.push(((e.seed % 2) as u8, (1.0 - d / 14.0).powf(1.5) * 0.45));
            }
        }
        for (h, vol) in snores {
            self.audio.play(Sfx::Snore(h), vol);
        }
        for e in self.ents.list.iter_mut() {
            e.call = (e.call - dt * 1.3).max(0.0);
            let Kind::Animal(sp) = e.kind else { continue };
            let d = (e.pos - eye).length();
            if d > 44.0 {
                continue;
            }
            seen.push(e.id);
            // (voice, mean seconds between calls)
            let (v, every) = match sp {
                S::Cow => (COW, 28.0),
                S::Sheep => (SHEEP, 20.0),
                S::Goat => (GOAT, 24.0),
                S::Pig => (PIG, 16.0),
                S::Boar => (BOAR, 18.0),
                S::Hen => (HEN, 11.0),
                S::Duck => (DUCK, 13.0),
                S::Horse => (HORSE, 38.0),
                S::Wolf => if night { (HOWL, 40.0) } else { (BARK, 45.0) },
                S::Fox => (FOX, if night { 22.0 } else { 50.0 }),
                S::Bear => (BEAR, 40.0),
                S::Frog => (FROG, if night { 5.0 } else { 14.0 }),
                S::Crow => (CROW, 15.0),
                S::Rabbit | S::Squirrel => (SQUEAK, 35.0),
                S::Bat => (SQUEAK, 9.0),
                S::Deer => (DEER, 45.0),
                S::Camel => (CAMEL, 34.0),
                S::Penguin => (PENGUIN, 16.0),
                S::Deadwood => (BEAR, 12.0),
                S::Crawler => (CROW, 14.0),
                S::Cinderling => (FOX, 10.0),
                _ => continue,
            };
            let h = |k: u32| {
                let mut x = e.id.wrapping_mul(2654435761) ^ k.wrapping_mul(0x9E37_79B9) ^ ((t * 997.0) as u32);
                x ^= x >> 15;
                x = x.wrapping_mul(0x2C1B_3C6D);
                x ^= x >> 12;
                (x % 10000) as f32 / 10000.0
            };
            let st = self.voices.entry(e.id).or_insert((every * (0.3 + h(1) * 1.4), false, false));
            let pitch = if sp == S::Deadwood || e.scale > 1.2 { 0 } else if e.scale < 0.85 || e.baby > 0.0 { 2 } else { 1 };
            let hurt = e.hurt > 0.0;
            let scared = e.fear > 0.6;
            let mut go: Option<u8> = None;
            if e.dying <= 0.0 && !e.sleeping {
                if hurt && !st.1 {
                    go = Some(2);
                } else if scared && !st.2 && h(2) < 0.6 {
                    go = Some(pitch);
                } else {
                    st.0 -= dt;
                    if st.0 <= 0.0 {
                        if gap > 0.0 {
                            st.0 = 1.5 + h(4) * 5.0;
                        } else {
                            go = Some(pitch);
                            gap = 1.6 + h(5) * 1.5;
                        }
                    }
                }
            }
            st.1 = hurt;
            st.2 = scared;
            if let Some(p) = go {
                st.0 = every * (0.5 + h(3));
                let loud = match v {
                    HOWL => 1.0,
                    SQUEAK | FROG => 0.45,
                    HEN | DUCK | CROW => 0.55,
                    _ => 0.7,
                };
                let range = if v == HOWL { 44.0 } else { 32.0 };
                if d < range {
                    plays.push((v, p, (1.0 - d / range).powf(1.6) * loud));
                }
                e.call = 1.0;
            }
        }
        self.voices.insert(u32::MAX, (gap.max(0.0), false, false));
        for (v, p, vol) in plays {
            self.audio.play_variant(Sfx::Call(v), p, vol);
        }
        if self.voices.len() > 600 {
            self.voices.retain(|k, _| *k == u32::MAX || seen.contains(k));
        }
    }

    fn poof(&mut self, p: Vec3, c: [f32; 3]) {
        if !self.cfg.particles {
            return;
        }
        for _ in 0..10 {
            let v = Vec3::new(self.rand() - 0.5, self.rand() * 0.8, self.rand() - 0.5) * 3.0;
            self.spawn_puff(p, v, [c[0], c[1], c[2], 0.9]);
        }
    }

    /// left click (hit) / right click (talk) on a creature. true if one was targeted
    pub fn ent_interact(&mut self, talk: bool) -> bool {
        let eye = self.player.eye();
        let dir = self.player.look_dir();
        let Some((id, d)) = self.ents.pick(eye, dir, 4.5) else { return false };
        if self.riding.map(|r| r.0) == Some(id) {
            return false;
        }
        // a block in the way?
        if let Some(h) = self.world.raycast(eye.to_array(), dir.to_array(), d) {
            let c = Vec3::new(h.pos[0] as f32 + 0.5, h.pos[1] as f32 + 0.5, h.pos[2] as f32 + 0.5);
            if (c - eye).length() + 0.4 < d {
                return false;
            }
        }
        let kind = self.ents.get(id).map(|e| e.kind);
        if talk && kind != Some(Kind::Villager) {
            return self.animal_use(id);
        }
        if talk && kind == Some(Kind::Villager) && self.survival {
            // talking also opens their stall
            let ok = self.ents.get(id).map(|e| !e.sleeping && e.grudge <= 0.0 && e.dying <= 0.0).unwrap_or(false);
            if ok {
                self.trade_with = Some(id);
                self.trade_open_t = 0.6;
            }
        }
        self.swing = 1.0;
        let from = self.player.pos;
        let held = self.held_item();
        let dmg: f32 = match crate::survival::tool(held) {
            (crate::survival::Tool::Sword, t) => 3.0 + t as f32,
            (crate::survival::Tool::Axe, t) => 2.0 + t as f32,
            (crate::survival::Tool::Pick, t) | (crate::survival::Tool::Shovel, t) => 1.0 + t as f32 * 0.5,
            _ => 1.0,
        };
        match self.mp_role() {
            Some(Role::Client) => {
                if let Some(m) = &self.mp {
                    let mut w = W::new();
                    // 10 + damage = a hit with that damage
                    w.u8(net::M_ENT_ACT).u32(id).u8(if talk { 1 } else { 10 + dmg as u8 });
                    m.conn.send(w.b);
                }
            }
            _ => {
                self.ents.events.push(if talk { Ev::Talk { id, from } } else { Ev::Hit { id, from, by: 0, dmg } });
            }
        }
        if !talk {
            self.audio.play(Sfx::Pop, 0.7);
        }
        true
    }

    /// right click on an animal with whatever is in the hand: feed, tame, saddle, shear, ride
    fn animal_use(&mut self, id: u32) -> bool {
        let item = self.held_item();
        let creative = !self.survival;
        let res = match self.mp_role() {
            Some(Role::Client) => {
                // predict what the host will do with the copy we see
                let Some(e) = self.ents.get(id) else { return false };
                let Kind::Animal(sp) = e.kind else { return false };
                let r = if sp.mount() && e.saddled && e.tame >= 1.0 && e.rider.is_none() && !entities::Ents::likes(sp, item) {
                    entities::Used::Mount
                } else if sp.mount() && creative && e.rider.is_none() {
                    entities::Used::Mount
                } else if entities::Ents::likes(sp, item) || (item == crate::survival::SADDLE && sp.mount() && e.tame >= 1.0 && !e.saddled) {
                    entities::Used::Consumed
                } else if item == crate::survival::SHEARS && sp == crate::character::Species::Sheep && e.sheared <= 0.0 {
                    entities::Used::Tool
                } else {
                    entities::Used::Nothing
                };
                if r != entities::Used::Nothing {
                    if let Some(m) = &self.mp {
                        let mut w = W::new();
                        w.u8(net::M_ENT_ACT).u32(id).u8(if creative { 3 } else { 2 }).u16(item);
                        m.conn.send(w.b);
                    }
                }
                r
            }
            _ => self.ents.use_item(id, 0, item, creative),
        };
        match res {
            entities::Used::Nothing => return false,
            entities::Used::Consumed => {
                if self.survival {
                    self.inv.consume(self.slot);
                    self.sync_hotbar();
                }
                self.audio.play(Sfx::Pop, 0.6);
            }
            entities::Used::Tool => {
                self.tool_used();
                self.audio.play(Sfx::Step(crate::blocks::Mat::Leaves), 1.0);
            }
            entities::Used::Mount => {
                if let Some(Kind::Animal(sp)) = self.ents.get(id).map(|e| e.kind) {
                    self.mount(id, sp);
                }
            }
            entities::Used::Message(m) => self.say(m),
        }
        if let Some(e) = self.ents.get(id) {
            if e.kind == Kind::Animal(crate::character::Species::Horse) && e.tame >= 1.0 {
                self.achieve(crate::quests::ach::TAME);
            }
        }
        self.swing = 1.0;
        true
    }

    fn hearts(&mut self, p: Vec3) {
        if !self.cfg.particles {
            return;
        }
        for _ in 0..6 {
            let v = Vec3::new((self.rand() - 0.5) * 0.8, 1.2 + self.rand() * 0.8, (self.rand() - 0.5) * 0.8);
            let o = Vec3::new((self.rand() - 0.5) * 0.6, self.rand() * 0.3, (self.rand() - 0.5) * 0.6);
            self.spawn_puff(p + o, v, [1.0, 0.35, 0.5, 1.0]);
        }
    }

    /// night and darkness bring monsters (host / singleplayer, survival only)
    pub fn monster_tick(&mut self, dt: f32) {
        use crate::character::Species as S;
        if !self.survival || self.mp_role() == Some(Role::Client) || !self.spawned || dt <= 0.0 {
            return;
        }
        self.monster_t -= dt;
        if self.monster_t > 0.0 {
            return;
        }
        self.monster_t = 1.5;
        let mut players: Vec<Vec3> = vec![self.player.pos];
        if let Some(m) = &self.mp {
            players.extend(m.players.values().map(|r| r.pos));
        }
        let day = !entities::is_night(self.tod);
        for pos in self.ents.monster_cleanup(&players, day, &self.world) {
            self.poof(pos + Vec3::new(0.0, 1.0, 0.0), [0.45, 0.42, 0.36]);
        }
        let night = !day;
        for pp in players {
            if self.ents.monsters_near(pp, 48.0) >= 6 {
                continue;
            }
            // somewhere 14..30 blocks away
            let a = self.rand() * std::f32::consts::TAU;
            let r = 14.0 + self.rand() * 16.0;
            let x = (pp.x + a.cos() * r).floor() as i32;
            let z = (pp.z + a.sin() * r).floor() as i32;
            let col = self.tgen.column(x, z);
            let surface = col.height;
            let deep = pp.y < surface as f32 - 8.0;
            // find standing room near the player's height (caves) or on the surface
            let range: Vec<i32> = if deep { ((pp.y as i32 - 10)..(pp.y as i32 + 10)).collect() } else { ((surface - 4)..(surface + 12)).rev().collect() };
            let mut spot = None;
            for y in range {
                let below = self.world.block(x, y - 1, z);
                if crate::blocks::def(below).opaque && !crate::blocks::is_farmland(below) && below != crate::blocks::WATER && self.world.block(x, y, z) == 0 && self.world.block(x, y + 1, z) == 0 {
                    spot = Some(y);
                    if deep {
                        break;
                    }
                    break;
                }
            }
            let Some(y) = spot else { continue };
            let (sky, blk) = self.world.light(x, y, z);
            // light keeps them away: torches protect your home
            if blk > 0.45 {
                continue;
            }
            let dark = deep || night || col.biome == crate::terrain::Biome::Deadlands && sky < 0.75;
            if !dark || (!deep && sky > 0.5 && day) {
                if col.biome != crate::terrain::Biome::Deadlands {
                    continue;
                }
            }
            // never next to a village
            let at = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
            if self.ents.list.iter().any(|e| e.kind == Kind::Villager && (e.pos - at).length() < 24.0) {
                continue;
            }
            let sp = match col.biome {
                crate::terrain::Biome::Volcanic => S::Cinderling,
                crate::terrain::Biome::Deadlands => {
                    if deep && self.rand() < 0.5 {
                        S::Crawler
                    } else {
                        S::Deadwood
                    }
                }
                _ if deep => {
                    if self.rand() < 0.75 {
                        S::Crawler
                    } else {
                        S::Deadwood
                    }
                }
                _ => {
                    if self.rand() < 0.7 {
                        S::Deadwood
                    } else {
                        S::Crawler
                    }
                }
            };
            // husks from the barrens don't mind the sun
            let variant = if sp == S::Deadwood && col.biome == crate::terrain::Biome::Deadlands { 1 } else { 0 };
            if !deep && day && sp != S::Deadwood {
                continue;
            }
            if !deep && day && variant == 0 {
                continue;
            }
            self.ents.spawn_monster(sp, variant, at);
        }
    }

    /// host: a client hit or talked to a creature
    pub fn ent_remote_act(&mut self, by: u32, id: u32, act: u8, from: Vec3) {
        let dmg = if act >= 10 { (act - 10).min(8) as f32 } else { 1.0 };
        self.ents.events.push(if act == 1 { Ev::Talk { id, from } } else { Ev::Hit { id, from, by, dmg } });
    }

    /// host: a client used an item on a creature (2 = survival, 3 = creative) or got off (5)
    pub fn ent_remote_use(&mut self, by: u32, id: u32, act: u8, item: u16) {
        match act {
            5 => self.ents.set_rider(id, None),
            _ => {
                let _ = self.ents.use_item(id, by, item, act == 3);
            }
        }
    }

    /// geometry for all visible creatures: (texture, first index, count)
    pub fn entity_geometry(&mut self, eye: Vec3, v: &mut Vec<f32>, ix: &mut Vec<u32>, draws: &mut Vec<(miniquad::TextureId, i32, i32)>) {
        let maxd = (self.cfg.render_distance as f32 * 16.0).min(128.0);
        let t = self.time as f32;
        let ids: Vec<(u32, Kind, u8, u32)> = self.ents.list.iter().filter(|e| (e.pos - eye).length_squared() < maxd * maxd).map(|e| (e.id, e.kind, e.skin_variant(), e.seed)).collect();
        let xmas = crate::event::xmas();
        for (id, kind, variant, seed) in ids {
            let key = match kind {
                Kind::Villager => match self.ents.get(id).and_then(|e| e.look) {
                    Some(l) if xmas || crate::entities::xmas_role(seed) != 0 => crate::SkinKey::Look(crate::entities::festive_look(l, seed)),
                    Some(l) => crate::SkinKey::Look(l),
                    None => continue,
                },
                Kind::Animal(sp) => crate::SkinKey::Animal(sp.to_u8(), if xmas && sp.hostile() { variant | 128 } else { variant }),
            };
            let Some((tex, sk)) = self.skin_ready(key) else { continue };
            let Some(e) = self.ents.get(id) else { continue };
            let lp = e.pos + Vec3::new(0.0, 0.5, 0.0);
            let light = self.world.light(lp.x.floor() as i32, lp.y.floor() as i32, lp.z.floor() as i32);
            let (pose, base) = e.pose(t);
            let start = ix.len() as i32;
            match kind {
                Kind::Villager => crate::character::build(&sk, &pose, base, light, v, ix),
                Kind::Animal(sp) => crate::character::build_animal(&sk, sp, &pose, base, light, v, ix),
            }
            draws.push((tex, start, ix.len() as i32 - start));
        }
    }

    /// speech bubbles and names above villagers
    pub fn entity_labels(&self, ui: &mut Batch, vp: Mat4, w: f32, h: f32, sc: f32) {
        if self.screen != Screen::Playing && self.screen != Screen::Paused {
            return;
        }
        let eye = self.player.eye();
        for e in &self.ents.list {
            if e.kind != Kind::Villager {
                continue;
            }
            let d = (e.pos - eye).length();
            let show_name = d < 7.0;
            if e.say.is_none() && !show_name {
                continue;
            }
            let top = if e.sleeping { e.pos + Vec3::new(-1.0, 0.9, 0.0) } else { e.pos + Vec3::new(0.0, e.height() + 0.55, 0.0) };
            let c = vp * top.extend(1.0);
            if c.w <= 0.1 || d > 24.0 {
                continue;
            }
            let sx = (c.x / c.w * 0.5 + 0.5) * w;
            let mut sy = (1.0 - (c.y / c.w * 0.5 + 0.5)) * h;
            let s = (sc * 0.85).max(1.0);
            if let Some((text, t)) = &e.say {
                let a = t.min(1.0);
                let lines = wrap_text(text, 30);
                let lh = 9.0 * s;
                let bw = lines.iter().map(|l| Batch::text_width(l, s)).fold(0.0, f32::max) + 12.0;
                let bh = lines.len() as f32 * lh + 8.0;
                let by = sy - bh - 10.0;
                ui.rect(sx - bw * 0.5, by, bw, bh, [0.97, 0.96, 0.92, 0.92 * a]);
                ui.rect(sx - 3.0, by + bh, 6.0, 5.0, [0.97, 0.96, 0.92, 0.92 * a]);
                for (i, l) in lines.iter().enumerate() {
                    let lw = Batch::text_width(l, s);
                    ui.text_s(l, sx - lw * 0.5, by + 4.0 + i as f32 * lh, s, [0.12, 0.1, 0.14, a]);
                }
                sy = by - 4.0;
            }
            if show_name {
                let tw = Batch::text_width(&e.name, s);
                ui.rect(sx - tw * 0.5 - 4.0, sy - 7.0 * s - 6.0, tw + 8.0, 7.0 * s + 6.0, [0.0, 0.0, 0.0, 0.4]);
                ui.text(&e.name, sx - tw * 0.5, sy - 7.0 * s - 3.0, s, [1.0, 0.95, 0.8, 0.95]);
            }
        }
    }

    /// volcanoes: a thick column of smoke from the crater, lava bursts and embers
    /// steam rising from the hot spring pools
    fn hot_spring_steam(&mut self, dt: f32) {
        if self.biome != crate::terrain::Biome::HotSprings || self.particles.len() > 5000 {
            return;
        }
        let me = self.player.pos;
        let tries = (dt * 40.0) as i32 + (self.rand() < (dt * 40.0).fract()) as i32;
        for _ in 0..tries {
            let x = (me.x + (self.rand() - 0.5) * 48.0).floor() as i32;
            let z = (me.z + (self.rand() - 0.5) * 48.0).floor() as i32;
            let mut y = me.y as i32 + 16;
            while y > me.y as i32 - 24 && self.world.block(x, y, z) == crate::blocks::AIR {
                y -= 1;
            }
            if self.world.block(x, y, z) != crate::blocks::WATER || !matches!(self.world.block(x, y - 1, z), crate::blocks::WATER | crate::blocks::SINTER | crate::blocks::MUD) || y <= crate::terrain::SEA {
                continue;
            }
            let at = Vec3::new(x as f32 + self.rand(), y as f32 + 1.0, z as f32 + self.rand());
            let v = Vec3::new((self.rand() - 0.5) * 0.3, 0.8 + self.rand() * 0.6, (self.rand() - 0.5) * 0.3);
            let g = 0.85 + self.rand() * 0.1;
            let variant = (self.rand() * 15.0) as u8;
            let mut pt = crate::Particle::smoke(at, v, 3.5 + self.rand() * 2.5, 0.3 + self.rand() * 0.2, 3.0, [g, g, g, 0.28], variant);
            pt.gravity = -0.05;
            self.particles.push(pt);
        }
    }

    fn volcano_fx(&mut self, dt: f32) {
        self.volc_t -= dt;
        if self.volc_t > 0.0 {
            return;
        }
        self.volc_t = 0.06;
        if self.time - self.volc_cache.0 > 5.0 {
            let me = self.player.pos;
            self.volc_cache = (self.time, self.tgen.volcanoes_near(me.x as i32, me.z as i32, 420));
        }
        let me = self.player.pos;
        let vols = self.volc_cache.1.clone();
        for vo in vols {
            let c = Vec3::new(vo.x as f32 + 0.5, 0.0, vo.z as f32 + 0.5);
            let d = Vec3::new(c.x - me.x, 0.0, c.z - me.z).length();
            if d > 400.0 {
                continue;
            }
            let lava = self.tgen.column(vo.x, vo.z).lava as f32;
            if lava <= 0.0 {
                continue;
            }
            let top = Vec3::new(c.x, lava + 1.0, c.z);
            // smoke: big, slow, dark puffs leaning with the wind
            for _ in 0..2 {
                let off = Vec3::new((self.rand() - 0.5) * vo.crater, 0.0, (self.rand() - 0.5) * vo.crater);
                let v = Vec3::new(1.2 + self.rand() * 0.6, 4.0 + self.rand() * 2.5, 0.5 + (self.rand() - 0.5) * 0.6);
                let g = 0.08 + self.rand() * 0.1;
                let variant = (self.rand() * 15.0) as u8;
                let mut pt = crate::Particle::smoke(top + off, v, 10.0 + self.rand() * 6.0, 2.5 + self.rand() * 2.5, 1.5 + self.rand(), [g, g * 0.94, g * 0.9, 0.75], variant);
                pt.gravity = -0.25;
                pt.blink = 0.5;
                self.particles.push(pt);
            }
            // glowing embers and lava spatter
            if d < 220.0 && self.rand() < 0.6 {
                let v = Vec3::new((self.rand() - 0.5) * 6.0, 7.0 + self.rand() * 9.0, (self.rand() - 0.5) * 6.0);
                let mut pt = crate::Particle::new(top, v, 2.0 + self.rand() * 1.5, 0.12 + self.rand() * 0.15, [3.5, 1.3, 0.3, 1.0]);
                pt.gravity = 9.0;
                pt.glow = true;
                self.particles.push(pt);
            }
        }
    }

    /// chimney smoke over the villages and leaves drifting down from the trees
    pub fn ambient_life(&mut self, dt: f32) {
        if self.cfg.particles {
            self.volcano_fx(dt);
            self.hot_spring_steam(dt);
        }
        let me = self.player.pos;
        if self.time - self.vill_cache.0 > 6.0 {
            let (x, z) = (me.x as i32, me.z as i32);
            self.vill_cache = (self.time, self.tgen.villages_near(x - 80, z - 80, x + 80, z + 80));
        }
        self.smoke_t -= dt;
        if self.smoke_t <= 0.0 {
            self.smoke_t = 0.18;
            let cold = matches!(self.biome, crate::terrain::Biome::Taiga | crate::terrain::Biome::Tundra | crate::terrain::Biome::SnowyPeaks | crate::terrain::Biome::SantaLand);
            let evening = self.tod > 0.5 || self.tod < 0.05;
            let mut tops = Vec::new();
            for v in &self.vill_cache.1 {
                for h in &v.houses {
                    if h.style == 2 {
                        continue;
                    }
                    let (cx, cz) = (h.x0 + h.w - 2, h.z0 + 1);
                    // new chimneys end one block lower than the old brick ones
                    let new_top = h.y + 5 + h.d / 2 + 2;
                    let top = if self.world.block(cx, new_top, cz) == crate::blocks::CHIMNEY_TOP { new_top } else { new_top + 1 };
                    if (Vec3::new(cx as f32, top as f32, cz as f32) - me).length() < 90.0 && matches!(self.world.block(cx, top, cz), crate::blocks::BRICKS | crate::blocks::CHIMNEY_TOP) {
                        // not every house has a fire going all day
                        let lit = cold || evening || (h.id % 3 == 0);
                        if lit {
                            tops.push(Vec3::new(cx as f32 + 0.5, top as f32 + if self.world.block(cx, top, cz) == crate::blocks::CHIMNEY_TOP { 0.85 } else { 1.1 }, cz as f32 + 0.5));
                        }
                    }
                }
            }
            for p in tops {
                let g = 0.55 + self.rand() * 0.2;
                let wind = Vec3::new(0.35, 0.0, 0.15);
                let v = Vec3::new((self.rand() - 0.5) * 0.25, 0.9 + self.rand() * 0.4, (self.rand() - 0.5) * 0.25) + wind;
                let life = 5.0 + self.rand() * 3.0;
                let variant = (self.rand() * 15.0) as u8;
                let mut pt = crate::Particle::smoke(p, v, life, 0.18 + self.rand() * 0.1, 3.0 + self.rand() * 2.0, [g, g, g * 1.02, 0.4], variant);
                pt.gravity = -0.05;
                self.particles.push(pt);
            }
        }
        // falling leaves near the player
        if self.rand() < dt * 6.0 && self.particles.len() < 1800 {
            let x = me.x + (self.rand() - 0.5) * 24.0;
            let z = me.z + (self.rand() - 0.5) * 24.0;
            let y0 = me.y + 2.0 + self.rand() * 10.0;
            let (xi, zi) = (x.floor() as i32, z.floor() as i32);
            for dy in 0..8 {
                let y = y0.floor() as i32 + dy;
                let b = self.world.block(xi, y, zi);
                let col = match b {
                    crate::blocks::OAK_LEAVES => Some([0.35, 0.55, 0.18]),
                    crate::blocks::BIRCH_LEAVES => Some([0.75, 0.68, 0.25]),
                    crate::blocks::AETHER_LEAVES => Some([0.55, 0.3, 0.7]),
                    _ => None,
                };
                if let Some(c) = col {
                    if self.world.block(xi, y - 1, zi) == crate::blocks::AIR {
                        let k = 0.8 + self.rand() * 0.4;
                        let v = Vec3::new((self.rand() - 0.5) * 0.8 + 0.3, -0.5, (self.rand() - 0.5) * 0.8);
                        let mut pt = crate::Particle::new(Vec3::new(x, y as f32 - 0.05, z), v, 6.0, 0.05, [c[0] * k, c[1] * k, c[2] * k, 1.0]);
                        pt.gravity = 0.15;
                        pt.collide = true;
                        pt.round = false;
                        self.particles.push(pt);
                    }
                    break;
                }
            }
        }
    }

    pub fn entity_debug(&self) -> String {
        let c = entities::kind_counts(&self.ents.list);
        let mut v: Vec<String> = c.iter().map(|(k, n)| format!("{} {}", n, k)).collect();
        v.sort();
        format!("Life: {}", v.join(", "))
    }
}

fn wrap_text(s: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in s.split_whitespace() {
        if !line.is_empty() && line.len() + word.len() + 1 > max {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// what a creature leaves behind
pub fn death_drops(k: Kind, r1: f32, r2: f32) -> Vec<(u16, u16)> {
    use crate::character::Species as S;
    use crate::survival::*;
    let n = |lo: u16, hi: u16, r: f32| lo + (r * (hi - lo + 1) as f32) as u16;
    let mut v = Vec::new();
    let Kind::Animal(sp) = k else { return v };
    match sp {
        S::Cow => {
            v.push((RAW_BEEF, n(1, 3, r1)));
            v.push((LEATHER, n(0, 2, r2)));
        }
        S::Bear => {
            v.push((RAW_BEEF, n(2, 4, r1)));
            v.push((LEATHER, n(1, 2, r2)));
        }
        S::Deer => {
            v.push((RAW_BEEF, n(1, 2, r1)));
            v.push((LEATHER, n(0, 1, r2)));
        }
        S::Pig => v.push((RAW_PORK, n(1, 3, r1))),
        S::Boar => {
            v.push((RAW_PORK, n(1, 3, r1)));
            v.push((LEATHER, n(0, 1, r2)));
        }
        S::Sheep => {
            v.push((RAW_MUTTON, n(1, 2, r1)));
            v.push((crate::blocks::WOOL_BLOCK as u16, 1));
        }
        S::Goat => {
            v.push((RAW_MUTTON, n(1, 2, r1)));
            v.push((LEATHER, n(0, 1, r2)));
        }
        S::Hen | S::Duck => {
            v.push((RAW_CHICKEN, 1));
            v.push((FEATHER, n(0, 2, r2)));
        }
        S::Horse | S::Camel => v.push((LEATHER, n(0, 2, r2))),
        S::Rabbit => v.push((RAW_CHICKEN, n(0, 1, r1))),
        S::Deadwood => {
            v.push((STICK, n(1, 3, r1)));
            v.push((COAL, n(0, 1, r2)));
        }
        S::Crawler => v.push((SILK, n(1, 2, r1))),
        S::MagmaWarden => {
            v.push((HEART_OF_MAGMA, 1));
            v.push((AETHER_SHARD, n(6, 10, r1)));
            v.push((crate::blocks::OBSIDIAN as u16, n(2, 4, r2)));
        }
        S::Boat => v.push((BOAT, 1)),
        S::Puffkin => v.push((crate::blocks::WOOL_BLOCK as u16, n(1, 2, r1))),
        S::Skyray => v.push((FEATHER, n(1, 2, r1))),
        S::Cinderling => {
            v.push((EMBER, 1));
            v.push((crate::blocks::SULFUR as u16, n(0, 1, r2)));
        }
        _ => {}
    }
    v.retain(|x| x.1 > 0);
    v
}

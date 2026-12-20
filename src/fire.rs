// Fire: flames spread to whatever burns next to them. Burning things don't vanish: first they
// burn with their own look, then they turn black with glowing embers (smouldering) and at last
// the flames die and leave them charred and brittle. Leaves end up as bare scorched twigs, hay
// and wool as ash; small wooden objects (fences, chairs, doors...) are eaten by the flames.
// Lava, fireballs and flint and steel start fires; rain and water put them out.
// The host / singleplayer runs the fire; everyone draws flames, smoke and embers.
use crate::audio::Sfx;
use crate::blocks::*;
use crate::mp::Role;
use crate::world::{idx, World, CH, CW};
use crate::{Particle, Stage};
use glam::Vec3;
use std::collections::{BTreeMap, HashMap, HashSet};

/// most flames burning at once (a big forest fire stops growing there)
const MAX_FIRES: usize = 900;

#[derive(Default)]
pub struct Fire {
    queue: BTreeMap<u64, Vec<[i32; 3]>>,
    queued: HashSet<[i32; 3]>,
    now_ms: u64,
    /// blocks on fire: seconds left in the current stage
    burning: HashMap<[i32; 3], f32>,
    /// flames: how many times each one was looked at
    age: HashMap<[i32; 3], u16>,
    /// chunks still to look through (finds flames and embers after loading, lava next to wood)
    sweep: Vec<(i32, i32)>,
    rng: u32,
    /// flames and embers near the player (for the effects)
    fx: Vec<([i32; 3], bool)>,
    fx_t: f64,
    sound_t: f32,
    hurt_t: f32,
    tested: bool,
}

/// what happens to a block that catches fire
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Burn {
    /// cubes: burn, smoulder, then end up as `next`
    Block { catch: f32, secs: f32 },
    /// plants and cobwebs: go up in flames at once
    Flash { catch: f32 },
    /// small wooden things: burn for a while, then the flames take them
    Object { catch: f32, secs: f32 },
}

/// can this block burn, and how
pub fn burns(b: BlockId) -> Option<Burn> {
    use Burn::*;
    Some(match b {
        OAK_LOG | BIRCH_LOG | PINE_LOG | AETHER_LOG | DEAD_LOG | GLOWCAP_STEM | PALM_LOG | REDWOOD_LOG => Block { catch: 0.22, secs: 22.0 },
        SMOLDER_LOG => Block { catch: 0.0, secs: 24.0 },
        PLANKS | DARK_PLANKS | BOOKSHELF | BARREL | PAINTED0..=144 => Block { catch: 0.35, secs: 15.0 },
        SMOLDER_PLANKS => Block { catch: 0.0, secs: 18.0 },
        OAK_LEAVES | BIRCH_LEAVES | PINE_LEAVES | AETHER_LEAVES | XMAS_LEAVES | DEAD_LEAVES | PALM_LEAVES | WILLOW_LEAVES | PLUM_LEAVES | PETAL_WHITE | PETAL_PINK | PETAL_YELLOW | GIANT_STEM => Block { catch: 0.6, secs: 5.0 },
        HAY | THATCH | WOOL_BLOCK | WOOL0..=152 => Block { catch: 0.6, secs: 7.0 },
        106..=111 => Block { catch: 0.55, secs: 9.0 }, // thatch roofs
        TALL_GRASS | FLOWER_RED | FLOWER_YELLOW | DEAD_BUSH | WITHERED_GRASS | COBWEB | WHEAT | WHEAT_0..=WHEAT_2 | CATTAIL | CLOVER => Flash { catch: 0.5 },
        FENCE | TABLE | CHAIR | BED_HEAD | BED_FOOT | DOOR..=DOOR_LAST | 161..=168 | 171 | 172 => Object { catch: 0.3, secs: 10.0 },
        _ => return None,
    })
}

/// the next stage of a burning block (None = burnt out, nothing changes any more)
pub fn burnt(b: BlockId) -> BlockId {
    match b {
        OAK_LOG | BIRCH_LOG | PINE_LOG | AETHER_LOG | DEAD_LOG | GLOWCAP_STEM | PALM_LOG | REDWOOD_LOG => SMOLDER_LOG,
        SMOLDER_LOG => CHARRED_LOG,
        PLANKS | DARK_PLANKS | BOOKSHELF | BARREL | PAINTED0..=144 => SMOLDER_PLANKS,
        SMOLDER_PLANKS => CHARRED_PLANKS,
        OAK_LEAVES | BIRCH_LEAVES | PINE_LEAVES | AETHER_LEAVES | XMAS_LEAVES | DEAD_LEAVES | PALM_LEAVES | WILLOW_LEAVES | PLUM_LEAVES | PETAL_WHITE | PETAL_PINK | PETAL_YELLOW | GIANT_STEM => SCORCHED_LEAVES,
        HAY | THATCH | WOOL_BLOCK | WOOL0..=152 => ASH,
        // a burnt thatch roof keeps its shape, blackened like slate
        106..=111 => roof_id(2, roof_info(b).1),
        _ => FIRE,
    }
}

pub fn smouldering(b: BlockId) -> bool {
    b == SMOLDER_LOG || b == SMOLDER_PLANKS
}

const SIDES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

fn add(p: [i32; 3], d: [i32; 3]) -> [i32; 3] {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

/// something next to this cell can still catch fire
fn fuel_near(w: &World, p: [i32; 3]) -> bool {
    SIDES.iter().any(|d| {
        let q = add(p, *d);
        w.get(q[0], q[1], q[2]).and_then(burns).map(|b| !matches!(b, Burn::Block { catch, .. } if catch <= 0.0)).unwrap_or(false)
    })
}

impl Fire {
    fn rand(&mut self) -> f32 {
        if self.rng == 0 {
            self.rng = 0x2545_f491;
        }
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng % 100_000) as f32 / 100_000.0
    }

    pub fn schedule(&mut self, p: [i32; 3], delay: u64) {
        if self.queued.insert(p) {
            self.queue.entry(self.now_ms + delay).or_default().push(p);
        }
    }

    /// call after a block changed at p: flames and embers around it wake up
    pub fn notify(&mut self, w: &World, p: [i32; 3]) {
        for d in [[0, 0, 0], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            let q = add(p, d);
            if let Some(b) = w.get(q[0], q[1], q[2]) {
                if b == FIRE || smouldering(b) {
                    self.schedule(q, 400);
                }
            }
        }
    }

    pub fn active(&self) -> usize {
        self.age.len() + self.burning.len()
    }

    /// a world was loaded or left
    pub fn reset(&mut self) {
        *self = Fire { rng: self.rng, ..Default::default() };
    }
}

impl Stage {
    fn fire_set(&mut self, p: [i32; 3], id: BlockId) {
        if self.world.set(p[0], p[1], p[2], id) {
            self.fluids.notify(&self.world, p);
            self.fire.notify(&self.world, p);
        }
    }

    /// light a fire in an empty cell (flint and steel, lava, fireballs). True if it caught.
    pub fn ignite(&mut self, p: [i32; 3]) -> bool {
        let b = self.world.block(p[0], p[1], p[2]);
        if let Some(Burn::Flash { .. }) = burns(b) {
            self.fire_set(p, FIRE);
            self.fire.schedule(p, 300);
            return true;
        }
        if b != AIR {
            return false;
        }
        // it needs something to stand on or to burn
        let below = self.world.block(p[0], p[1] - 1, p[2]);
        if !def(below).solid && !fuel_near(&self.world, p) {
            return false;
        }
        self.fire_set(p, FIRE);
        self.fire.schedule(p, 300);
        true
    }

    /// right click with flint and steel: sparks light the cell in front of the clicked face
    pub fn strike_flint(&mut self) {
        let Some(hit) = self.target else { return };
        self.swing = 1.0;
        let q = add(hit.pos, hit.normal);
        let ok = if self.mp_role() == Some(Role::Client) {
            let b = self.world.block(q[0], q[1], q[2]);
            let below = self.world.block(q[0], q[1] - 1, q[2]);
            if b == AIR && (def(below).solid || fuel_near(&self.world, q)) {
                self.set_block_net(q[0], q[1], q[2], FIRE);
                true
            } else {
                false
            }
        } else {
            self.ignite(q)
        };
        let at = Vec3::new(q[0] as f32 + 0.5, q[1] as f32 + 0.3, q[2] as f32 + 0.5);
        if self.cfg.particles {
            for _ in 0..8 {
                let v = Vec3::new((self.rand() - 0.5) * 3.0, 1.0 + self.rand() * 2.0, (self.rand() - 0.5) * 3.0);
                let mut pt = Particle::new(at, v, 0.3 + self.rand() * 0.3, 0.03, [3.5, 2.6, 1.2, 1.0]);
                pt.gravity = 9.0;
                pt.glow = true;
                self.particles.push(pt);
            }
        }
        self.audio.play(Sfx::Crackle, if ok { 0.6 } else { 0.25 });
        if ok && self.survival {
            if self.inv.wear(self.slot) {
                self.say("Your Flint and Steel broke!");
            }
            self.sync_hotbar();
        }
    }

    /// a block catches fire
    fn catch_fire(&mut self, q: [i32; 3]) {
        let b = self.world.block(q[0], q[1], q[2]);
        match burns(b) {
            Some(Burn::Flash { .. }) => {
                self.fire_set(q, FIRE);
                self.fire.schedule(q, 500);
            }
            Some(Burn::Block { secs, .. }) | Some(Burn::Object { secs, .. }) => {
                if !self.fire.burning.contains_key(&q) {
                    let s = secs * (0.7 + self.fire.rand() * 0.6);
                    self.fire.burning.insert(q, s);
                    self.fire.schedule(q, 600);
                }
            }
            None => {}
        }
    }

    /// is this cell rained on right now
    fn rained_on(&self, p: [i32; 3]) -> bool {
        self.rain > 0.35 && self.biome != crate::terrain::Biome::Desert && self.world.light(p[0], p[1] + 1, p[2]).0 >= 0.99
    }

    fn water_next_to(&self, p: [i32; 3]) -> bool {
        SIDES.iter().any(|d| {
            let q = add(*&p, *d);
            is_water(self.world.block(q[0], q[1], q[2]))
        })
    }

    fn hiss_at(&mut self, p: [i32; 3]) {
        let d = (Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) - self.player.eye()).length();
        if d < 20.0 {
            self.audio.play(Sfx::Hiss, (1.0 - d / 20.0) * 0.35);
        }
    }

    /// one flame looked at: burn the neighbours, spread, or die down
    fn flame_update(&mut self, p: [i32; 3]) {
        let age = {
            let a = self.fire.age.entry(p).or_insert(0);
            *a = a.saturating_add(1);
            *a
        };
        let die = |st: &mut Stage, p: [i32; 3]| {
            st.fire.age.remove(&p);
            // the ground under a fire is left scorched
            let below = st.world.block(p[0], p[1] - 1, p[2]);
            if below == GRASS && st.fire.rand() < 0.75 {
                st.fire_set([p[0], p[1] - 1, p[2]], DIRT);
            }
            st.fire_set(p, AIR);
        };
        if self.water_next_to(p) || (self.rained_on(p) && self.fire.rand() < 0.45) {
            self.hiss_at(p);
            die(self, p);
            return;
        }
        // what is there to burn around it
        let mut fuel = Vec::new();
        let mut hot = false;
        for d in SIDES {
            let q = add(p, d);
            let b = self.world.block(q[0], q[1], q[2]);
            if self.fire.burning.contains_key(&q) || smouldering(b) {
                hot = true;
            }
            if let Some(k) = burns(b) {
                let catch = match k {
                    Burn::Block { catch, .. } | Burn::Flash { catch } | Burn::Object { catch, .. } => catch,
                };
                if catch > 0.0 && !self.fire.burning.contains_key(&q) {
                    fuel.push((q, catch));
                }
            }
        }
        for (q, catch) in &fuel {
            // flames lick upwards: what is above catches more easily
            let up = if q[1] > p[1] { 1.6 } else if q[1] < p[1] { 0.6 } else { 1.0 };
            if self.fire.rand() < catch * up * 0.7 {
                self.catch_fire(*q);
                hot = true;
            }
        }
        // jump to a nearby cell (mostly up and sideways)
        if self.fire.active() < MAX_FIRES && (hot || !fuel.is_empty()) {
            for _ in 0..2 {
                let dx = (self.fire.rand() * 3.0) as i32 - 1;
                let dz = (self.fire.rand() * 3.0) as i32 - 1;
                let dy = [-1, 0, 0, 1, 1, 2][(self.fire.rand() * 6.0) as usize % 6];
                if dx == 0 && dy == 0 && dz == 0 {
                    continue;
                }
                let q = [p[0] + dx, p[1] + dy, p[2] + dz];
                let b = self.world.block(q[0], q[1], q[2]);
                let ok = match burns(b) {
                    Some(Burn::Flash { catch }) => self.fire.rand() < catch * 0.8,
                    _ => b == AIR && fuel_near(&self.world, q) && self.fire.rand() < 0.35,
                };
                if ok && !self.rained_on(q) {
                    if b == AIR {
                        self.fire_set(q, FIRE);
                        self.fire.schedule(q, 600);
                    } else {
                        self.catch_fire(q);
                    }
                }
            }
        }
        // nothing left to burn here: the flame dies down
        let lifetime = if hot { 90 } else if fuel.is_empty() { 3 } else { 12 };
        if age > lifetime || (!hot && fuel.is_empty() && self.fire.rand() < 0.4) {
            die(self, p);
            return;
        }
        let next = 700 + (self.fire.rand() * 700.0) as u64;
        self.fire.schedule(p, next);
    }

    /// one burning block looked at (about once a second)
    fn burn_update(&mut self, p: [i32; 3]) {
        let b = self.world.block(p[0], p[1], p[2]);
        let Some(kind) = burns(b) else {
            self.fire.burning.remove(&p);
            return;
        };
        let left = match self.fire.burning.get(&p) {
            Some(&s) => s,
            None => {
                // embers found after loading the world: keep smouldering
                let s = match kind {
                    Burn::Block { secs, .. } => secs * 0.6,
                    _ => 5.0,
                };
                self.fire.burning.insert(p, s);
                s
            }
        };
        let smoulder = smouldering(b);
        // water and rain put it out: it stays as it is now, or turns black if it was smouldering
        let wet = self.water_next_to(p) || (self.rained_on(p) && self.fire.rand() < 0.3);
        if wet {
            self.fire.burning.remove(&p);
            self.hiss_at(p);
            if smoulder {
                self.fire_set(p, burnt(b));
            }
            return;
        }
        // keep flames on it (fewer once it is smouldering)
        let flames = SIDES.iter().filter(|d| self.world.block(p[0] + d[0], p[1] + d[1], p[2] + d[2]) == FIRE).count();
        let want = if smoulder { 1 } else { 2 };
        if flames < want && self.fire.rand() < if smoulder { 0.35 } else { 0.8 } && self.fire.active() < MAX_FIRES {
            let mut cells: Vec<[i32; 3]> = SIDES.iter().map(|d| add(p, *d)).filter(|q| self.world.block(q[0], q[1], q[2]) == AIR).collect();
            // flames prefer the top
            cells.sort_by_key(|q| -(q[1] - p[1]));
            if let Some(&q) = cells.get(if cells.len() > 1 && self.fire.rand() < 0.4 { 1 + (self.fire.rand() * (cells.len() - 1) as f32) as usize } else { 0 }) {
                if !self.rained_on(q) {
                    self.fire_set(q, FIRE);
                    self.fire.schedule(q, 500);
                }
            }
        }
        let left = left - 1.0;
        if left > 0.0 {
            self.fire.burning.insert(p, left);
            self.fire.schedule(p, 1000);
            return;
        }
        // next stage
        self.fire.burning.remove(&p);
        let nb = burnt(b);
        match kind {
            Burn::Object { .. } => {
                // the object collapses into flames
                self.fire_set(p, FIRE);
                self.fire.schedule(p, 600);
            }
            _ => {
                self.fire_set(p, nb);
                if smouldering(nb) {
                    let secs = match burns(nb) {
                        Some(Burn::Block { secs, .. }) => secs,
                        _ => 15.0,
                    };
                    let k = 0.7 + self.fire.rand() * 0.6;
                    self.fire.burning.insert(p, secs * k);
                    self.fire.schedule(p, 1000);
                }
            }
        }
    }

    /// look through one loaded chunk: wake flames and embers, let lava set things alight
    fn fire_sweep(&mut self) {
        if self.fire.sweep.is_empty() {
            // the chunks around every player (fires far from everyone can wait)
            let mut ps = vec![self.player.pos];
            if let Some(m) = &self.mp {
                ps.extend(m.players.values().map(|r| r.pos));
            }
            let rd = 6;
            let mut keys: Vec<(i32, i32)> = self
                .world
                .chunks
                .iter()
                .filter(|(k, c)| c.blocks.is_some() && ps.iter().any(|p| ((p.x / 16.0).floor() as i32 - k.0).abs() <= rd && ((p.z / 16.0).floor() as i32 - k.1).abs() <= rd))
                .map(|(k, _)| *k)
                .collect();
            keys.sort();
            self.fire.sweep = keys;
            return;
        }
        for _ in 0..3 {
            self.fire_sweep_one();
        }
    }

    fn fire_sweep_one(&mut self) {
        let Some(key) = self.fire.sweep.pop() else { return };
        let Some(blocks) = self.world.chunks.get(&key).and_then(|c| c.blocks.clone()) else { return };
        let mut lava: Vec<[i32; 3]> = Vec::new();
        let mut seen = 0u32;
        for y in 1..CH - 2 {
            let row = &blocks[idx(0, y, 0)..idx(0, y + 1, 0)];
            for (i, &b) in row.iter().enumerate() {
                if b == AIR || b == STONE {
                    continue;
                }
                let p = [key.0 * CW as i32 + (i % CW) as i32, y as i32, key.1 * CW as i32 + (i / CW) as i32];
                if b == FIRE || smouldering(b) {
                    if !self.fire.queued.contains(&p) {
                        let d = 200 + (self.fire.rand() * 800.0) as u64;
                        self.fire.schedule(p, d);
                    }
                } else if is_lava(b) && blocks[idx(i % CW, y + 1, i / CW)] == AIR {
                    // keep a fair random sample of the open lava
                    seen += 1;
                    if lava.len() < 24 {
                        lava.push(p);
                    } else {
                        let k = (self.fire.rand() * seen as f32) as usize;
                        if k < 24 {
                            lava[k] = p;
                        }
                    }
                }
            }
        }
        // hot lava sets fire to wood and plants close to it
        for p in lava {
            for _ in 0..3 {
                let q = [p[0] + (self.fire.rand() * 5.0) as i32 - 2, p[1] + 1 + (self.fire.rand() * 2.0) as i32, p[2] + (self.fire.rand() * 5.0) as i32 - 2];
                let b = self.world.block(q[0], q[1], q[2]);
                let can = matches!(burns(b), Some(Burn::Flash { .. })) || (b == AIR && fuel_near(&self.world, q));
                if can && self.fire.rand() < 0.5 && !self.rained_on(q) {
                    self.ignite(q);
                }
            }
        }
    }

    /// every frame: the host runs the fire, everyone gets the effects
    pub fn fire_tick(&mut self, dt: f32) {
        if !self.spawned {
            return;
        }
        self.fire_fx(dt);
        if self.mp_role() == Some(Role::Client) {
            return;
        }
        // test hook: look at the nearest block of a kind (AETHER_SEEK=id[,distance])
        if let Ok(v) = std::env::var("AETHER_SEEK") {
            if !self.fire.tested && self.time > 4.0 {
                self.fire.tested = true;
                let a: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                let want = a.first().copied().unwrap_or(0.0) as u8;
                let dist = a.get(1).copied().unwrap_or(9.0);
                let c = self.player.pos;
                let mut best: Option<([i32; 3], i32)> = None;
                for dz in -48..=48 {
                    for dx in -48..=48 {
                        for dy in -30..=30 {
                            let p = [c.x as i32 + dx, c.y as i32 + dy, c.z as i32 + dz];
                            if self.world.block(p[0], p[1], p[2]) == want {
                                let d = dx * dx + dz * dz + dy * dy;
                                if best.map(|b| d < b.1).unwrap_or(true) {
                                    best = Some((p, d));
                                }
                            }
                        }
                    }
                }
                if let Some((p, _)) = best {
                    let at = Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 1.0, p[2] as f32 + 0.5);
                    self.player.pos = at + Vec3::new(dist * 0.7, dist * 0.35, dist * 0.7);
                    // underground: stand in the open cave nearby instead of inside the rock
                    let open = |w: &crate::world::World, q: Vec3| (0..3).all(|k| w.block(q.x.floor() as i32, q.y.floor() as i32 + k, q.z.floor() as i32) == AIR);
                    if !open(&self.world, self.player.pos) {
                        'find: for r in [6.0f32, 8.0, 10.0, 12.0, 5.0, 4.0] {
                            for k in 0..16 {
                                let a = k as f32 / 16.0 * std::f32::consts::TAU;
                                for dy in [-4.0f32, -3.0, -5.0, -2.0, -6.0, 0.0] {
                                    let q = at + Vec3::new(a.cos() * r, dy, a.sin() * r);
                                    if open(&self.world, q) {
                                        self.player.pos = q;
                                        break 'find;
                                    }
                                }
                            }
                        }
                    }
                    self.player.flying = true;
                    let to = at - self.player.eye();
                    self.player.yaw = to.x.atan2(-to.z);
                    self.player.pitch = (to.y / to.length()).asin();
                    eprintln!("SEEK {} at {:?}", want, p);
                }
            }
        }
        // test hook: a little wooden scene (tree, plank wall, hay, grass) set alight
        if std::env::var("AETHER_FIRESCENE").is_ok() && !self.fire.tested && self.time > 3.0 {
            self.fire.tested = true;
            let c = self.player.pos;
            let (x0, z0) = (c.x as i32, c.z as i32 - 10);
            let mut g = c.y as i32 + 10;
            while g > 1 && !def(self.world.block(x0, g, z0)).solid {
                g -= 1;
            }
            for dz in -4..=4 {
                for dx in -6..=6 {
                    for dy in 1..10 {
                        self.world.set(x0 + dx, g + dy, z0 + dz, AIR);
                    }
                    self.world.set(x0 + dx, g, z0 + dz, GRASS);
                    if (dx + dz * 3).rem_euclid(3) != 0 && dz > 0 {
                        self.world.set(x0 + dx, g + 1, z0 + dz, TALL_GRASS);
                    }
                }
            }
            // tree
            for dy in 1..6 {
                self.world.set(x0 - 3, g + dy, z0, OAK_LOG);
            }
            for dz in -2..=2 {
                for dx in -2..=2 {
                    for dy in 4..7 {
                        if dx * dx + dz * dz + (dy - 5) * (dy - 5) <= 5 && !(dx == 0 && dz == 0 && dy < 6) {
                            self.world.set(x0 - 3 + dx, g + dy, z0 + dz, OAK_LEAVES);
                        }
                    }
                }
            }
            // a plank wall and hay
            for dx in 1..5 {
                for dy in 1..4 {
                    self.world.set(x0 + dx, g + dy, z0 - 1, PLANKS);
                }
            }
            self.world.set(x0 + 2, g + 1, z0, HAY);
            self.world.set(x0 + 3, g + 1, z0, FENCE);
            self.world.set(x0 + 5, g + 1, z0 - 1, OAK_LOG);
            if std::env::var("AETHER_FIRESCENE").unwrap_or_default() == "lava" {
                self.world.set(x0 - 1, g, z0, LAVA);
                self.world.set(x0, g, z0, LAVA);
            } else if std::env::var("AETHER_FIRESCENE").unwrap_or_default() == "torch" {
                // wall torches on the plank wall and round a stone pillar
                self.world.set(x0 + 2, g + 2, z0, wall_torch_for([0, 0, -1]));
                for dy in 1..5 {
                    self.world.set(x0 - 1, g + dy, z0 + 2, COBBLE);
                }
                self.world.set(x0, g + 3, z0 + 2, wall_torch_for([-1, 0, 0]));
                self.world.set(x0 - 2, g + 3, z0 + 2, wall_torch_for([1, 0, 0]));
                self.world.set(x0 - 1, g + 3, z0 + 3, wall_torch_for([0, 0, -1]));
                self.world.set(x0 + 4, g + 2, z0, TORCH);
            } else {
                for p in [[x0 - 2, g + 1, z0], [x0, g + 1, z0], [x0 + 1, g + 1, z0]] {
                    self.fire_set(p, FIRE);
                    self.fire.schedule(p, 100);
                }
            }
            self.player.pos = Vec3::new(x0 as f32 + 0.5, g as f32 + 3.5, z0 as f32 + 7.0);
            self.player.flying = true;
            self.player.yaw = 0.0;
            self.player.pitch = std::env::var("AETHER_SCENEPITCH").ok().and_then(|v| v.parse().ok()).unwrap_or(-0.2);
            if std::env::var("AETHER_FIRESCENE").unwrap_or_default() == "side" {
                // flames on the side of the trunk, up in the air
                for p in [[x0 - 2, g + 3, z0], [x0 - 3, g + 3, z0 + 1], [x0 - 2, g + 2, z0]] {
                    self.fire_set(p, FIRE);
                    self.fire.schedule(p, 100);
                }
                self.player.pos = Vec3::new(x0 as f32 + 1.5, g as f32 + 2.2, z0 as f32 + 4.0);
                self.player.yaw = -0.75;
                self.player.pitch = -0.05;
            }
        }
        // test hook: light a fire at the foot of the nearest tree
        if std::env::var("AETHER_IGNITE").is_ok() && !self.fire.tested && self.time > 3.0 {
            self.fire.tested = true;
            let c = self.player.pos;
            let mut best: Option<([i32; 3], f32)> = None;
            for dz in -24..=24 {
                for dx in -24..=24 {
                    for dy in -6..=6 {
                        let p = [c.x as i32 + dx, c.y as i32 + dy, c.z as i32 + dz];
                        let b = self.world.block(p[0], p[1], p[2]);
                        if matches!(b, OAK_LOG | BIRCH_LOG | PINE_LOG) && self.world.block(p[0] + 1, p[1], p[2]) == AIR {
                            let d = (dx * dx + dz * dz + dy * dy) as f32;
                            if best.map(|b| d < b.1).unwrap_or(true) {
                                best = Some(([p[0] + 1, p[1], p[2]], d));
                            }
                        }
                    }
                }
            }
            if let Some((p, _)) = best {
                eprintln!("IGNITE at {:?}", p);
                if let Ok(d) = std::env::var("AETHER_IGNITE").unwrap_or_default().parse::<f32>() {
                    let at = Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 2.0, p[2] as f32 + 0.5);
                    self.player.pos = at + Vec3::new(d, d * 0.25, 0.0);
                    self.player.flying = true;
                    let to = at - self.player.eye();
                    self.player.yaw = to.x.atan2(-to.z);
                    self.player.pitch = (to.y / to.length()).asin();
                }
                self.fire_set(p, FIRE);
                self.fire.schedule(p, 100);
            }
        }
        let speed: f32 = std::env::var("AETHER_FIRESPEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
        self.fire.now_ms += (dt * 1000.0 * speed) as u64;
        self.fire_sweep();
        let mut budget = 90;
        while budget > 0 {
            let Some((&t, _)) = self.fire.queue.iter().next() else { break };
            if t > self.fire.now_ms {
                break;
            }
            let list = self.fire.queue.remove(&t).unwrap_or_default();
            for p in list {
                self.fire.queued.remove(&p);
                budget -= 1;
                let b = self.world.block(p[0], p[1], p[2]);
                if b == FIRE {
                    self.flame_update(p);
                } else if smouldering(b) || self.fire.burning.contains_key(&p) {
                    self.burn_update(p);
                } else {
                    self.fire.age.remove(&p);
                    self.fire.burning.remove(&p);
                }
            }
        }
        // creatures standing in flames get hurt
        self.fire.hurt_t -= dt;
        if self.fire.hurt_t <= 0.0 {
            self.fire.hurt_t = 0.6;
            let hits: Vec<(u32, Vec3)> = self
                .ents
                .list
                .iter()
                .filter(|e| e.dying <= 0.0)
                .filter(|e| {
                    let (x, y, z) = (e.pos.x.floor() as i32, e.pos.y.floor() as i32, e.pos.z.floor() as i32);
                    self.world.block(x, y, z) == FIRE || self.world.block(x, y + 1, z) == FIRE || is_lava(self.world.block(x, y, z))
                })
                .map(|e| (e.id, e.pos))
                .collect();
            for (id, pos) in hits {
                self.ents.events.push(crate::entities::Ev::Hit { id, from: pos + Vec3::new(0.3, 0.0, 0.2), by: 0, dmg: 2.0 });
            }
        }
    }

    /// flames, embers, smoke and crackling around the player
    fn fire_fx(&mut self, dt: f32) {
        let eye = self.player.eye();
        if self.time - self.fire.fx_t > 0.5 {
            self.fire.fx_t = self.time;
            self.fire.fx.clear();
            let (pcx, pcz) = ((eye.x.floor() as i32).div_euclid(CW as i32), (eye.z.floor() as i32).div_euclid(CW as i32));
            let (y0, y1) = ((eye.y as i32 - 40).max(1) as usize, (eye.y as i32 + 40).clamp(2, CH as i32 - 1) as usize);
            'scan: for cz in pcz - 2..=pcz + 2 {
                for cx in pcx - 2..=pcx + 2 {
                    let Some(blocks) = self.world.chunks.get(&(cx, cz)).and_then(|c| c.blocks.clone()) else { continue };
                    for y in y0..y1 {
                        let row = &blocks[idx(0, y, 0)..idx(0, y + 1, 0)];
                        for (i, &b) in row.iter().enumerate() {
                            if b == FIRE || smouldering(b) {
                                self.fire.fx.push(([cx * CW as i32 + (i % CW) as i32, y as i32, cz * CW as i32 + (i / CW) as i32], b == FIRE));
                                if self.fire.fx.len() >= 500 {
                                    break 'scan;
                                }
                            }
                        }
                    }
                }
            }
        }
        if self.fire.fx.is_empty() {
            return;
        }
        // crackling
        let near = self.fire.fx.iter().filter(|(_, f)| *f).map(|(p, _)| (Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 0.5, p[2] as f32 + 0.5) - eye).length()).fold(f32::MAX, f32::min);
        self.fire.sound_t -= dt;
        if self.fire.sound_t <= 0.0 && near < 18.0 {
            let count = self.fire.fx.iter().filter(|(p, f)| *f && (Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) - eye).length() < 18.0).count();
            self.fire.sound_t = 0.9 + self.rand() * 0.6;
            let vol = (1.0 - near / 18.0) * (0.35 + (count as f32 / 20.0).min(0.5));
            self.audio.play(Sfx::Crackle, vol);
        }
        if !self.cfg.particles || self.particles.len() > 6000 {
            return;
        }
        let n = self.fire.fx.len();
        let rate = (n as f32).min(50.0) * 2.4 * dt;
        let mut k = rate.floor() as i32 + (self.rand() < rate.fract()) as i32;
        while k > 0 {
            k -= 1;
            let k = (self.rand() * n as f32) as usize % n;
            let (p, flame) = self.fire.fx[k];
            let base = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
            if (base - eye).length() > 64.0 {
                continue;
            }
            let at = base + Vec3::new(0.15 + self.rand() * 0.7, if flame { 0.2 + self.rand() * 0.6 } else { 1.02 }, 0.15 + self.rand() * 0.7);
            if flame && self.rand() < 0.35 {
                // glowing embers flying up
                let v = Vec3::new((self.rand() - 0.5) * 0.8, 1.5 + self.rand() * 2.0, (self.rand() - 0.5) * 0.8);
                let mut pt = Particle::new(at, v, 0.6 + self.rand() * 0.9, 0.04 + self.rand() * 0.05, [3.2, 1.2 + self.rand() * 0.8, 0.25, 1.0]);
                pt.gravity = -0.6;
                pt.glow = true;
                pt.blink = 6.0;
                self.particles.push(pt);
            } else {
                // smoke rising into the sky: thick and dark over the flames, thin and pale over embers
                let g = if flame { 0.09 + self.rand() * 0.06 } else { 0.24 + self.rand() * 0.1 };
                let v = Vec3::new((self.rand() - 0.5) * 0.5, 2.2 + self.rand() * 1.4, (self.rand() - 0.5) * 0.5);
                let variant = (self.rand() * 15.0) as u8;
                let (life, size, grow, alpha) = if flame { (8.0 + self.rand() * 6.0, 0.5 + self.rand() * 0.3, 4.0 + self.rand() * 3.0, 0.62) } else { (4.0 + self.rand() * 3.0, 0.35 + self.rand() * 0.2, 3.0, 0.45) };
                let mut pt = Particle::smoke(at + Vec3::new(0.0, 0.6, 0.0), v, life, size, grow, [g, g * 0.96, g * 0.92, alpha], variant);
                pt.gravity = -0.12;
                // lit from below by the flames
                pt.blink = if flame { 0.6 + self.rand() * 0.4 } else { 0.15 };
                self.particles.push(pt);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn burning_always_ends() {
        // every block that burns ends up, within a few stages, as something that can't burn
        for b in 0..NUM_BLOCKS as u8 {
            let mut cur = b;
            let mut stages = 0;
            while let Some(k) = burns(cur) {
                match k {
                    Burn::Flash { .. } | Burn::Object { .. } => break,
                    Burn::Block { .. } => {
                        cur = burnt(cur);
                        stages += 1;
                        assert!(stages < 4, "{} keeps burning", def(b).name);
                    }
                }
            }
            if stages > 0 {
                assert!(burns(cur).is_none() && cur != AIR, "{} burns away into nothing", def(b).name);
            }
        }
        assert_eq!(burnt(OAK_LOG), SMOLDER_LOG);
        assert_eq!(burnt(SMOLDER_LOG), CHARRED_LOG);
        assert_eq!(burnt(PLANKS), SMOLDER_PLANKS);
        assert_eq!(burnt(SMOLDER_PLANKS), CHARRED_PLANKS);
        assert_eq!(burnt(OAK_LEAVES), SCORCHED_LEAVES);
        assert!(burns(CHARRED_PLANKS).is_none() && burns(CHARRED_LOG).is_none() && burns(STONE).is_none());
        // charred wood breaks faster than fresh wood
        assert!(crate::survival::break_time(CHARRED_PLANKS, 0) < crate::survival::break_time(PLANKS, 0));
        assert!(crate::survival::break_time(CHARRED_LOG, 0) < crate::survival::break_time(OAK_LOG, 0));
    }
}

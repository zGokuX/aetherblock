// Living world: animals that graze, sleep, drink, hunt and run away, and villagers who
// live in houses, follow a daily routine, chat with each other and react to the player.
// The host (or singleplayer) simulates; multiplayer clients only display and interpolate.
use crate::blocks::*;
use crate::character::{self, expr, Look, Pose, Species};
use crate::net::{R, W};
use crate::terrain::{Generator, Village};
use crate::world::World;
use glam::{Mat4, Vec3};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Animal(Species),
    Villager,
}

impl Kind {
    pub fn to_u8(self) -> u8 {
        match self {
            Kind::Animal(s) => s.to_u8(),
            Kind::Villager => 10,
        }
    }
    pub fn from_u8(v: u8) -> Kind {
        if v >= 10 {
            Kind::Villager
        } else {
            Kind::Animal(Species::from_u8(v))
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Idle,
    Wander,
    Graze,
    Flee,
    Sleep,
    Drink,
    Chase,
    Charge,
    GoHome,
    Leave,
    Chat,
    Listen,
    Farm,
}

struct Params {
    hw: f32,
    h: f32,
    walk: f32,
    run: f32,
    fear_r: f32,
    fear_k: f32,
}

fn params(k: Kind) -> Params {
    match k {
        Kind::Animal(Species::Deer) => Params { hw: 0.42, h: 1.35, walk: 1.5, run: 6.8, fear_r: 13.0, fear_k: 2.2 },
        Kind::Animal(Species::Rabbit) => Params { hw: 0.22, h: 0.5, walk: 1.6, run: 6.2, fear_r: 7.0, fear_k: 2.6 },
        Kind::Animal(Species::Boar) => Params { hw: 0.42, h: 0.85, walk: 1.3, run: 5.2, fear_r: 4.0, fear_k: 0.5 },
        Kind::Animal(Species::Fox) => Params { hw: 0.28, h: 0.7, walk: 1.9, run: 6.4, fear_r: 9.0, fear_k: 1.7 },
        Kind::Animal(Species::Hen) => Params { hw: 0.22, h: 0.6, walk: 1.0, run: 3.6, fear_r: 3.5, fear_k: 1.2 },
        Kind::Villager => Params { hw: 0.3, h: 1.8, walk: 2.1, run: 4.6, fear_r: 0.0, fear_k: 0.0 },
    }
}

#[derive(Clone)]
pub struct Home {
    pub bed: Vec3,
    pub door_in: Vec3,
    pub door_out: Vec3,
    pub center: Vec3,
    pub farm: Option<Vec3>,
    /// x0, z0, x1, z1, floor y
    pub house: [i32; 5],
}

impl Home {
    fn inside(&self, p: Vec3) -> bool {
        let [x0, z0, x1, z1, y] = self.house;
        p.x >= x0 as f32 && p.x <= x1 as f32 + 1.0 && p.z >= z0 as f32 && p.z <= z1 as f32 + 1.0 && p.y >= y as f32 && p.y < y as f32 + 6.0
    }
}

pub struct Ent {
    pub id: u32,
    pub kind: Kind,
    pub variant: u8,
    pub seed: u32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
    on_ground: bool,
    state: State,
    timer: f32,
    target: Option<Vec3>,
    path: Vec<Vec3>,
    pub fear: f32,
    threat: Vec3,
    pub anger: f32,
    hits: u8,
    pub health: f32,
    /// >0 while playing the death animation
    pub dying: f32,
    /// villagers stay wary of someone who hit them for a while
    pub grudge: f32,
    pub hurt: f32,
    pub expr: u8,
    pub talk: f32,
    pub say: Option<(String, f32)>,
    pub walk: f32,
    pub spd: f32,
    pub graze: f32,
    pub lie: f32,
    pub sleeping: bool,
    pub wave: f32,
    pub home: Option<Home>,
    pub look: Option<Look>,
    pub name: String,
    partner: Option<u32>,
    stuck: f32,
    detour: f32,
    detour_sign: f32,
    flee_dir: Vec3,
    flee_t: f32,
    greet_cd: f32,
    surprise: f32,
    pub scale: f32,
    // client-side interpolation targets
    net_pos: Vec3,
    net_yaw: f32,
    pub net_seen: f64,
}

pub enum Ev {
    Broke(Vec3),
    Hit { id: u32, from: Vec3, by: u32, dmg: f32 },
    Talk { id: u32, from: Vec3 },
}

pub enum Out {
    Say { id: u32, text: String },
    Poof(Vec3, [f32; 3]),
    Push { by: u32, vel: Vec3 },
    /// a villager walks through a closed door
    OpenDoor([i32; 3]),
    /// a creature died here
    Died(Vec3),
}

pub struct Ctx<'a> {
    pub w: &'a World,
    /// (player id, position of the feet, velocity); id 0 = the host's own player
    pub players: &'a [(u32, Vec3, Vec3)],
    pub tod: f32,
    pub rain: f32,
    pub time: f64,
}

pub struct Ents {
    pub list: Vec<Ent>,
    next_id: u32,
    pub spawned: HashSet<(i32, i32)>,
    rng: u64,
    pub out: Vec<Out>,
    pub events: Vec<Ev>,
    send_t: f32,
}

const FIRST: [&str; 32] = [
    "Alda", "Bren", "Cora", "Dain", "Elsa", "Finn", "Greta", "Hollis", "Ida", "Jory", "Kesta", "Lorin", "Mira", "Nils", "Odile", "Perrin", "Quinn", "Rosa", "Sten", "Tilda",
    "Ulric", "Vera", "Wes", "Yara", "Bram", "Clem", "Dora", "Emil", "Fenna", "Gil", "Hana", "Ivo",
];

fn hashu(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E3779B1) ^ b.wrapping_mul(0x85EBCA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B3C6D);
    h ^= h >> 12;
    h
}

pub fn villager_name(seed: u32) -> String {
    FIRST[(hashu(seed, 5) % FIRST.len() as u32) as usize].to_string()
}

pub fn villager_look(seed: u32) -> Look {
    let mut l = Look::random(seed as u64 * 7919 + 13);
    // villagers dress for village life
    if l.hair_col >= 8 {
        l.hair_col = (seed % 8) as u8;
    }
    l.acc = [0, 0, 0, 1, 3, 4][(hashu(seed, 9) % 6) as usize];
    l.ears = 0;
    if hashu(seed, 11) % 3 == 0 {
        l.top = 0;
    }
    l
}

fn is_night(tod: f32) -> bool {
    tod > 0.6 || tod < 0.0
}
fn sleep_time(tod: f32) -> bool {
    tod > 0.63
}
fn evening(tod: f32) -> bool {
    tod > 0.57
}

/// solid for path finding: doors count as passable (villagers open them)
fn solid(w: &World, x: i32, y: i32, z: i32) -> bool {
    let b = w.block(x, y, z);
    def(b).solid && !is_door(b)
}

fn collides(w: &World, p: Vec3, hw: f32, h: f32) -> bool {
    collides_k(w, p, hw, h, false)
}

/// `doors_block`: closed doors stop this creature (animals); villagers walk through and open them
fn collides_k(w: &World, p: Vec3, hw: f32, h: f32, doors_block: bool) -> bool {
    let (x0, x1) = ((p.x - hw).floor() as i32, (p.x + hw).floor() as i32);
    let (z0, z1) = ((p.z - hw).floor() as i32, (p.z + hw).floor() as i32);
    let (y0, y1) = (p.y.floor() as i32, (p.y + h - 0.01).floor() as i32);
    for y in y0..=y1 {
        for z in z0..=z1 {
            for x in x0..=x1 {
                if solid(w, x, y, z) || (doors_block && def(w.block(x, y, z)).solid) {
                    return true;
                }
            }
        }
    }
    false
}

/// first spot with solid ground and 2 free blocks above, scanning down from y + 6
fn ground_at(w: &World, x: i32, z: i32, y: i32) -> Option<i32> {
    for yy in (y - 12..=y + 6).rev() {
        if solid(w, x, yy, z) && !solid(w, x, yy + 1, z) && !solid(w, x, yy + 2, z) && !is_water(w.block(x, yy + 1, z)) {
            return Some(yy + 1);
        }
    }
    None
}

fn wrap(a: f32) -> f32 {
    let mut a = a;
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// yaw that faces along a direction (same convention as the player: forward = (sin, -cos))
fn yaw_of(d: Vec3) -> f32 {
    d.x.atan2(-d.z)
}

impl Ent {
    fn new(id: u32, kind: Kind, variant: u8, seed: u32, pos: Vec3) -> Ent {
        let scale = match kind {
            Kind::Animal(Species::Deer) if variant == 2 => 0.7,
            _ => 1.0,
        };
        Ent {
            id,
            kind,
            variant,
            seed,
            pos,
            vel: Vec3::ZERO,
            yaw: (seed % 628) as f32 / 100.0,
            head_yaw: 0.0,
            head_pitch: 0.0,
            on_ground: false,
            state: State::Idle,
            timer: 1.0 + (seed % 300) as f32 / 100.0,
            target: None,
            path: Vec::new(),
            fear: 0.0,
            threat: Vec3::ZERO,
            anger: 0.0,
            hits: 0,
            health: max_health(kind),
            dying: 0.0,
            grudge: 0.0,
            hurt: 0.0,
            expr: 0,
            talk: 0.0,
            say: None,
            walk: 0.0,
            spd: 0.0,
            graze: 0.0,
            lie: 0.0,
            sleeping: false,
            wave: 0.0,
            home: None,
            look: if kind == Kind::Villager { Some(villager_look(seed)) } else { None },
            name: if kind == Kind::Villager { villager_name(seed) } else { String::new() },
            partner: None,
            stuck: 0.0,
            detour: 0.0,
            detour_sign: 1.0,
            flee_dir: Vec3::X,
            flee_t: 0.0,
            greet_cd: 0.0,
            surprise: 0.0,
            scale,
            net_pos: pos,
            net_yaw: 0.0,
            net_seen: 0.0,
        }
    }

    pub fn debug(&self) -> String {
        format!("{:?} pos=({:.2},{:.2},{:.2}) vel=({:.2},{:.2},{:.2}) fear={:.2} t={:.1} ground={} stuck={:.1} detour={:.1}", self.state, self.pos.x, self.pos.y, self.pos.z, self.vel.x, self.vel.y, self.vel.z, self.fear, self.timer, self.on_ground, self.stuck, self.detour)
    }

    pub fn height(&self) -> f32 {
        params(self.kind).h * self.scale
    }
    pub fn half_width(&self) -> f32 {
        params(self.kind).hw * self.scale.max(0.6)
    }

    /// pose + model matrix for rendering
    pub fn pose(&self, time: f32) -> (Pose, Mat4) {
        let t = time + (self.seed % 1000) as f32 * 0.37;
        let mut e = self.expr;
        if self.talk > 0.0 && e != expr::SLEEP && e != expr::BLINK {
            // the mouth moves while the speech bubble is being "said"
            let m = character::talk_expr(time, (self.seed % 97) as f32);
            if m != expr::NEUTRAL || e == expr::NEUTRAL || e == expr::HAPPY {
                e = m;
            }
        }
        let pose = Pose {
            walk: self.walk,
            amount: (self.spd / 4.0).min(1.0),
            swing: 0.0,
            pitch: self.head_pitch,
            time: t,
            // eyes wander when idle; straight at you when talking, busy or scared
            expr: character::eye_expr(t, (self.seed % 997) as f32, if self.talk > 0.0 || self.fear > 0.3 || self.spd > 2.5 || self.sleeping { 0.0 } else if self.spd < 0.3 { 0.45 } else { 0.2 }, e),
            head_yaw: self.head_yaw,
            graze: self.graze,
            lie: self.lie,
            alert: if self.state == State::Flee || self.fear > 0.5 { 1.0 } else { 0.0 },
            wave: self.wave,
        };
        let base = if self.kind == Kind::Villager && self.sleeping {
            // lying in bed, head on the pillow (beds run along X, head at -X)
            Mat4::from_translation(self.pos) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2)
        } else {
            Mat4::from_translation(self.pos) * Mat4::from_rotation_y(-self.yaw) * Mat4::from_scale(Vec3::splat(self.scale))
        };
        (pose, base)
    }

    fn say(&mut self, out: &mut Vec<Out>, text: &str) {
        self.say = Some((text.to_string(), 4.5));
        // talk for about as long as it takes to say the line
        self.talk = (text.chars().count() as f32 * 0.065).clamp(0.7, 4.0);
        out.push(Out::Say { id: self.id, text: text.to_string() });
    }

    /// walk/run towards `target` (horizontal), returns true when close
    fn steer(&mut self, w: &World, target: Vec3, speed: f32, dt: f32, avoid_water: bool) -> bool {
        let mut d = Vec3::new(target.x - self.pos.x, 0.0, target.z - self.pos.z);
        let dist = d.length();
        if dist < 0.45 {
            self.vel.x *= 0.5;
            self.vel.z *= 0.5;
            return true;
        }
        d /= dist;
        if self.detour > 0.0 {
            self.detour -= dt;
            let s = self.detour_sign;
            d = Vec3::new(d.x * 0.3 - d.z * s, 0.0, d.z * 0.3 + d.x * s).normalize_or_zero();
        }
        // don't walk off cliffs or into water
        let ahead = self.pos + d * 0.9;
        let (ax, az) = (ahead.x.floor() as i32, ahead.z.floor() as i32);
        let fy = self.pos.y.floor() as i32;
        let water = is_water(w.block(ax, fy, az)) || is_water(w.block(ax, fy - 1, az));
        let drop = !solid(w, ax, fy - 1, az) && !solid(w, ax, fy - 2, az) && !solid(w, ax, fy - 3, az) && !is_water(w.block(ax, fy - 1, az));
        if (water && avoid_water) || drop {
            self.detour = 0.8;
            self.detour_sign = if self.seed % 2 == 0 { 1.0 } else { -1.0 };
            d = Vec3::new(-d.z * self.detour_sign, 0.0, d.x * self.detour_sign);
        }
        let k = (dt * 9.0).min(1.0);
        self.vel.x += (d.x * speed - self.vel.x) * k;
        self.vel.z += (d.z * speed - self.vel.z) * k;
        false
    }

    /// best direction to run away: mostly away from the threat, avoiding water, cliffs and walls
    fn pick_escape(&mut self, w: &World, rnd: f32) {
        let away = Vec3::new(self.pos.x - self.threat.x, 0.0, self.pos.z - self.threat.z).normalize_or(Vec3::X);
        let fy = self.pos.y.floor() as i32;
        let mut best = (f32::MIN, away);
        for k in 0..16 {
            let a = k as f32 / 16.0 * std::f32::consts::TAU + rnd * 0.3;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let mut score = d.dot(away) * 2.0;
            let side = Vec3::new(-d.z, 0.0, d.x) * (self.half_width() * 0.9);
            for (step, off) in [(0.8f32, 0.0f32), (0.8, 1.0), (0.8, -1.0), (1.5, 0.0), (3.0, 0.0), (5.0, 0.0)] {
                let q = self.pos + d * step + side * off;
                let (qx, qz) = (q.x.floor() as i32, q.z.floor() as i32);
                let h1 = solid(w, qx, fy, qz);
                let h2 = solid(w, qx, fy + 1, qz);
                if h1 && h2 || (h1 && solid(w, qx, fy + 2, qz)) {
                    score -= 6.0 / step; // wall or tree trunk: can't jump that
                    break;
                }
                if h2 && !h1 {
                    score -= 1.0 / step; // low branch / overhang
                }
                if is_water(w.block(qx, fy - 1, qz)) || is_water(w.block(qx, fy, qz)) {
                    score -= 1.4 / step;
                }
                let mut depth = 0;
                while depth < 6 && !solid(w, qx, fy - 1 - depth, qz) && !is_water(w.block(qx, fy - 1 - depth, qz)) {
                    depth += 1;
                }
                if depth >= 4 {
                    score -= 2.5 / step; // big drop
                }
            }
            // keep the previous direction a bit, so they don't zig-zag (unless we're stuck on it)
            if self.stuck > 0.3 {
                score -= d.dot(self.flee_dir).max(0.0) * 4.0;
            } else {
                score += d.dot(self.flee_dir) * 0.4;
            }
            if score > best.0 {
                best = (score, d);
            }
        }
        self.flee_dir = best.1;
    }

    /// run along `flee_dir` (no ledge / water avoidance: a panicking animal jumps and swims)
    fn run(&mut self, speed: f32, dt: f32) {
        let k = (dt * 9.0).min(1.0);
        self.vel.x += (self.flee_dir.x * speed - self.vel.x) * k;
        self.vel.z += (self.flee_dir.z * speed - self.vel.z) * k;
    }

    fn physics(&mut self, w: &World, dt: f32) {
        let p = params(self.kind);
        let db = self.kind != Kind::Villager;
        let (hw, h) = (p.hw * self.scale.max(0.6), p.h * self.scale);
        let feet = w.block(self.pos.x.floor() as i32, (self.pos.y + 0.3).floor() as i32, self.pos.z.floor() as i32);
        let in_water = is_water(feet);
        if in_water {
            self.vel.y = (self.vel.y + 14.0 * dt).min(2.2);
            self.vel.x *= 0.92;
            self.vel.z *= 0.92;
        } else {
            self.vel.y = (self.vel.y - 26.0 * dt).max(-30.0);
        }
        // never fall out of loaded chunks: wait until the ground exists
        if !w.is_loaded(self.pos.x.floor() as i32, self.pos.z.floor() as i32) {
            self.vel = Vec3::ZERO;
            return;
        }
        let mut blocked = false;
        let ny = self.pos + Vec3::new(0.0, self.vel.y * dt, 0.0);
        if collides_k(w, ny, hw, h, db) {
            if self.vel.y < 0.0 {
                self.pos.y = self.pos.y.floor().max(ny.y.floor() + 1.0).min(self.pos.y);
            }
            self.vel.y = 0.0;
        } else {
            self.pos = ny;
        }
        for axis in [Vec3::X, Vec3::Z] {
            let step = axis * (self.vel.dot(axis) * dt);
            let np = self.pos + step;
            if collides_k(w, np, hw, h, db) {
                blocked = true;
                if axis == Vec3::X {
                    self.vel.x = 0.0;
                } else {
                    self.vel.z = 0.0;
                }
            } else {
                self.pos = np;
            }
        }
        self.on_ground = collides_k(w, self.pos - Vec3::new(0.0, 0.06, 0.0), hw * 0.9, 0.05, db);
        if blocked {
            self.stuck += dt;
            // step up a single block
            if (self.on_ground || in_water) && !collides_k(w, self.pos + Vec3::new(0.0, 1.05, 0.0), hw, h, db) {
                self.vel.y = if in_water { 5.0 } else { 7.4 };
            }
            if self.stuck > 1.2 && self.detour <= 0.0 {
                self.detour = 1.0;
                self.detour_sign = -self.detour_sign;
                self.stuck = 0.0;
            }
        } else {
            self.stuck = (self.stuck - dt).max(0.0);
        }
    }
}

impl Ents {
    pub fn new() -> Ents {
        Ents { list: Vec::new(), next_id: 1, spawned: HashSet::new(), rng: 0x1234_5678_9abc, out: Vec::new(), events: Vec::new(), send_t: 0.0 }
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.spawned.clear();
        self.out.clear();
        self.events.clear();
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % 100000) as f32 / 100000.0
    }

    pub fn get(&self, id: u32) -> Option<&Ent> {
        self.list.iter().find(|e| e.id == id)
    }

    fn add(&mut self, kind: Kind, variant: u8, seed: u32, pos: Vec3) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.list.push(Ent::new(id, kind, variant, seed, pos));
        self.list.len() - 1
    }

    // ------------------------------------------------------------------ spawning
    /// populate a freshly loaded chunk (host / singleplayer only)
    pub fn spawn_chunk(&mut self, w: &World, tg: &Generator, cx: i32, cz: i32, tod: f32) {
        if !self.spawned.insert((cx, cz)) || self.list.len() > 160 {
            return;
        }
        let bx = cx * 16;
        let bz = cz * 16;
        let h = hashu(hashu(cx as u32, cz as u32), tg.seed as u32);
        let r = |k: u32| (hashu(h, k) % 10000) as f32 / 10000.0;
        let col = tg.column(bx + 8, bz + 8);
        use crate::terrain::Biome::*;
        let groups: &[(Species, f32, u32)] = match col.biome {
            Forest => &[(Species::Deer, 0.08, 3), (Species::Boar, 0.05, 2), (Species::Fox, 0.03, 1), (Species::Rabbit, 0.04, 2)],
            Plains => &[(Species::Rabbit, 0.07, 3), (Species::Deer, 0.04, 3), (Species::Fox, 0.02, 1)],
            Taiga => &[(Species::Deer, 0.06, 2), (Species::Fox, 0.04, 1), (Species::Rabbit, 0.04, 2)],
            Tundra => &[(Species::Rabbit, 0.06, 2), (Species::Fox, 0.03, 1)],
            Desert => &[(Species::Rabbit, 0.03, 1)],
            CrystalGlade => &[(Species::Deer, 0.05, 2), (Species::Rabbit, 0.05, 2)],
            _ => &[],
        };
        for (gi, (sp, chance, max)) in groups.iter().enumerate() {
            if r(10 + gi as u32) > *chance {
                continue;
            }
            let n = 1 + (r(20 + gi as u32) * *max as f32) as u32;
            let ox = bx + 3 + (r(30 + gi as u32) * 10.0) as i32;
            let oz = bz + 3 + (r(40 + gi as u32) * 10.0) as i32;
            for k in 0..n {
                let x = ox + (r(50 + k * 7 + gi as u32) * 5.0) as i32 - 2;
                let z = oz + (r(60 + k * 7 + gi as u32) * 5.0) as i32 - 2;
                let Some(y) = ground_at(w, x, z, col.height) else { continue };
                let under = w.block(x, y - 1, z);
                if matches!(under, OAK_LEAVES | BIRCH_LEAVES | PINE_LEAVES | AETHER_LEAVES) {
                    continue;
                }
                let variant = match sp {
                    Species::Deer => {
                        if k == 0 && r(70 + k) < 0.5 {
                            1
                        } else if r(80 + k) < 0.25 {
                            2
                        } else {
                            0
                        }
                    }
                    Species::Rabbit => match col.biome {
                        Tundra => 2,
                        Desert => 3,
                        _ => (r(90 + k) * 2.0) as u8,
                    },
                    Species::Fox => {
                        if col.biome == Tundra {
                            1
                        } else {
                            0
                        }
                    }
                    Species::Hen => (r(95 + k) * 2.0) as u8,
                    Species::Boar => 0,
                };
                let i = self.add(Kind::Animal(*sp), variant, hashu(h, 100 + k + gi as u32 * 10), Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5));
                if is_night(tod) && *sp != Species::Fox {
                    self.list[i].state = State::Sleep;
                    self.list[i].lie = 1.0;
                }
            }
        }
        // villages: residents of houses whose bed is in this chunk, hens around the well
        for v in tg.villages_near(bx, bz, bx + 15, bz + 15) {
            self.spawn_village_part(w, &v, bx, bz, tod);
        }
    }

    fn spawn_village_part(&mut self, w: &World, v: &Village, bx: i32, bz: i32, tod: f32) {
        let inside = |x: i32, z: i32| x >= bx && x < bx + 16 && z >= bz && z < bz + 16;
        let center = Vec3::new(v.cx as f32 + 0.5, v.y as f32 + 1.0, v.cz as f32 + 0.5);
        for hs in &v.houses {
            if !inside(hs.bed[0], hs.bed[2]) {
                continue;
            }
            let (din, dout) = hs.door_cells();
            for k in 0..hs.residents {
                let mut bed = Vec3::new(hs.bed[0] as f32 + 0.5, hs.y as f32 + 1.0, hs.bed[2] as f32 + 0.5);
                if k == 1 {
                    bed.z += if hs.door_side == 0 { -2.0 } else { 2.0 };
                }
                let home = Home {
                    bed,
                    door_in: Vec3::new(din[0] as f32 + 0.5, din[1] as f32, din[2] as f32 + 0.5),
                    door_out: Vec3::new(dout[0] as f32 + 0.5, dout[1] as f32, dout[2] as f32 + 0.5),
                    center,
                    farm: v.farm.map(|(fx, fz, fw, fd, fy)| Vec3::new((fx + fw / 2) as f32 + 0.5, fy as f32 + 1.0, (fz + fd + 1) as f32 + 0.5)),
                    house: [hs.x0, hs.z0, hs.x0 + hs.w - 1, hs.z0 + hs.d - 1, hs.y],
                };
                let seed = hashu(hs.id, k as u32 + 1);
                let night = sleep_time(tod);
                let start = if night { bed } else { home.door_out + Vec3::new(k as f32, 0.0, 0.0) };
                let i = self.add(Kind::Villager, 0, seed, start);
                let e = &mut self.list[i];
                if night {
                    e.sleeping = true;
                    e.state = State::Sleep;
                    e.pos = sleeping_pos(&home);
                }
                e.home = Some(home);
            }
        }
        if inside(v.cx, v.cz) {
            for k in 0..4u32 {
                let x = v.cx + [-4, 4, 3, -3][k as usize];
                let z = v.cz + [3, -2, 4, -4][k as usize];
                if let Some(y) = ground_at(w, x, z, v.y + 2) {
                    self.add(Kind::Animal(Species::Hen), (k % 2) as u8, hashu(v.id, 900 + k), Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5));
                }
            }
        }
    }

    /// drop entities far from every player and forget chunks that were unloaded
    pub fn cleanup(&mut self, w: &World, players: &[Vec3], keep: f32) {
        self.list.retain(|e| players.iter().any(|p| (p.x - e.pos.x).abs() < keep && (p.z - e.pos.z).abs() < keep));
        self.spawned.retain(|k| w.chunks.contains_key(k));
    }

    // ------------------------------------------------------------------ simulation
    pub fn update(&mut self, dt: f32, ctx: &Ctx) {
        let events: Vec<Ev> = std::mem::take(&mut self.events);
        let snapshot: Vec<(u32, Kind, Vec3, f32, State, bool)> = self.list.iter().map(|e| (e.id, e.kind, e.pos, e.fear, e.state, e.sleeping)).collect();
        let mut caught: Vec<u32> = Vec::new();
        let mut out = std::mem::take(&mut self.out);
        let n = self.list.len();
        for i in 0..n {
            let rr = [self.rand(), self.rand(), self.rand(), self.rand()];
            let e = &mut self.list[i];
            // reactions to events
            for ev in &events {
                match ev {
                    Ev::Hit { id, from, by, dmg } if *id == e.id && e.dying <= 0.0 && e.hurt <= 0.0 => {
                        // half a second of invulnerability after each hit, so click spam can't
                        // stack knockback and launch creatures into the air
                        let dir = Vec3::new(e.pos.x - from.x, 0.0, e.pos.z - from.z).normalize_or(Vec3::X);
                        let kb = if e.kind == Kind::Animal(Species::Boar) { 3.0 } else { 4.5 };
                        e.vel.x = dir.x * kb;
                        e.vel.z = dir.z * kb;
                        if e.on_ground {
                            e.vel.y = e.vel.y.max(3.2);
                        }
                        e.hurt = 0.5;
                        e.health -= dmg.clamp(0.0, 20.0);
                        e.threat = *from;
                        e.hits = e.hits.saturating_add(1);
                        e.sleeping = false;
                        e.lie = 0.0;
                        if e.health <= 0.0 {
                            e.dying = 0.001;
                            e.say = None;
                            out.push(Out::Poof(e.pos + Vec3::new(0.0, e.height() * 0.6, 0.0), [0.85, 0.2, 0.2]));
                            continue;
                        }
                        out.push(Out::Poof(e.pos + Vec3::new(0.0, e.height() * 0.6, 0.0), [0.85, 0.2, 0.2]));
                        match e.kind {
                            Kind::Animal(Species::Boar) => {
                                e.anger = 1.0;
                                e.state = State::Charge;
                                e.timer = 7.0;
                                e.partner = Some(*by);
                            }
                            Kind::Villager => {
                                e.surprise = 0.7;
                                if e.hits >= 3 {
                                    e.anger = 1.0;
                                    let lines = ["Stop that right now!", "What is wrong with you?!", "Leave me alone!"];
                                    e.say(&mut out, lines[(rr[0] * 3.0) as usize % 3]);
                                } else {
                                    let lines = ["Ouch! Hey!", "Ow! Watch it!", "Hey, that hurt!"];
                                    e.say(&mut out, lines[(rr[0] * 3.0) as usize % 3]);
                                }
                                e.fear = 1.0;
                                e.state = State::Flee;
                                e.timer = 6.0;
                                e.grudge = 14.0 + 6.0 * e.hits.min(4) as f32;
                            }
                            _ => {
                                e.fear = 1.0;
                                e.state = State::Flee;
                                e.timer = 6.0;
                            }
                        }
                    }
                    Ev::Talk { id, from } if *id == e.id && e.kind == Kind::Villager && e.grudge > 0.0 => {
                        // still upset: keep running instead of stopping to chat
                        e.threat = *from;
                        e.fear = 1.0;
                        e.state = State::Flee;
                        e.timer = e.timer.max(4.0);
                        e.surprise = 0.4;
                        if e.say.is_none() {
                            let lines = ["Stay away from me!", "Don't come any closer!", "No! Leave me alone!", "I'm not talking to you!"];
                            e.say(&mut out, lines[(rr[1] * 4.0) as usize % 4]);
                        }
                    }
                    Ev::Talk { id, from } if *id == e.id && e.kind == Kind::Villager => {
                        let line = dialogue(e, ctx, rr[1]);
                        if e.sleeping {
                            e.surprise = 0.5;
                            e.anger = e.anger.max(0.4);
                        }
                        e.state = State::Listen;
                        e.timer = 5.0;
                        e.target = Some(*from);
                        e.vel.x = 0.0;
                        e.vel.z = 0.0;
                        e.say(&mut out, &line);
                    }
                    Ev::Broke(p) => {
                        let d = (*p - e.pos).length();
                        match e.kind {
                            Kind::Animal(_) if d < 8.0 => {
                                e.fear = (e.fear + 0.45 * (1.0 - d / 8.0) * params(e.kind).fear_k).min(1.0);
                                e.threat = *p;
                            }
                            Kind::Villager => {
                                let mine = e.home.as_ref().map(|h| {
                                    let [x0, z0, x1, z1, y] = h.house;
                                    p.x >= x0 as f32 - 1.0 && p.x <= x1 as f32 + 2.0 && p.z >= z0 as f32 - 1.0 && p.z <= z1 as f32 + 2.0 && p.y >= y as f32 - 1.0 && p.y < y as f32 + 10.0
                                });
                                if mine == Some(true) && d < 24.0 && e.greet_cd < 25.0 {
                                    e.anger = (e.anger + 0.6).min(1.0);
                                    e.surprise = 0.6;
                                    e.greet_cd = 30.0;
                                    e.sleeping = false;
                                    let lines = ["Hey! That's my house!", "What are you doing to my home?!", "Stop breaking my house!"];
                                    e.say(&mut out, lines[(rr[2] * 3.0) as usize % 3]);
                                } else if d < 5.0 && e.surprise <= 0.0 && !e.sleeping {
                                    e.surprise = 0.5;
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            if e.dying > 0.0 {
                // death: tip over, flash red, then vanish in a puff of smoke
                e.dying += dt;
                e.hurt = 0.3;
                e.lie = (e.dying * 3.0).min(1.0);
                e.expr = crate::character::expr::SLEEP;
                e.vel.x *= (-dt * 4.0).exp();
                e.vel.z *= (-dt * 4.0).exp();
                e.physics(ctx.w, dt);
                continue;
            }
            e.hurt = (e.hurt - dt).max(0.0);
            e.grudge = (e.grudge - dt).max(0.0);
            e.surprise = (e.surprise - dt).max(0.0);
            e.anger = (e.anger - dt * 0.02).max(0.0);
            e.greet_cd = (e.greet_cd - dt).max(0.0);
            e.talk = (e.talk - dt).max(0.0);
            e.wave = (e.wave - dt * 1.2).max(0.0);
            if let Some((_, t)) = &mut e.say {
                *t -= dt;
                if *t <= 0.0 {
                    e.say = None;
                }
            }

            // nearest player
            let mut np: Option<(u32, Vec3, Vec3, f32)> = None;
            for (pid, pp, pv) in ctx.players {
                let d = (*pp - e.pos).length();
                if np.map(|n| d < n.3).unwrap_or(true) {
                    np = Some((*pid, *pp, *pv, d));
                }
            }

            match e.kind {
                Kind::Animal(sp) => animal_ai(e, sp, dt, ctx, np, &snapshot, rr, &mut caught, &mut out),
                Kind::Villager => villager_ai(e, dt, ctx, np, &snapshot, rr, &mut out),
            }

            if !(e.kind == Kind::Villager && e.sleeping) {
                e.physics(ctx.w, dt);
            }
            if e.kind == Kind::Villager && !e.sleeping && e.spd > 0.2 {
                // open a door we are about to walk through
                let ahead = e.pos + Vec3::new(e.vel.x, 0.0, e.vel.z).normalize_or_zero() * 0.7;
                for p in [e.pos, ahead] {
                    let c = [p.x.floor() as i32, (p.y + 0.3).floor() as i32, p.z.floor() as i32];
                    let b = ctx.w.block(c[0], c[1], c[2]);
                    if is_door(b) && !door_info(b).1 {
                        out.push(Out::OpenDoor(c));
                    }
                }
            }
            let hs = Vec3::new(e.vel.x, 0.0, e.vel.z).length();
            e.spd += (hs - e.spd) * (dt * 8.0).min(1.0);
            e.walk += dt * e.spd * if e.kind == Kind::Villager { 2.6 } else { 3.2 };
            if hs > 0.3 && !e.sleeping {
                let want = yaw_of(e.vel);
                e.yaw += wrap(want - e.yaw) * (dt * 8.0).min(1.0);
            }
            if e.pos.y < -20.0 {
                e.pos.y = 300.0;
            }
        }
        // creatures whose death animation finished
        for e in self.list.iter().filter(|e| e.dying > 0.8) {
            out.push(Out::Died(e.pos + Vec3::new(0.0, e.height() * 0.4, 0.0)));
        }
        self.list.retain(|e| e.dying <= 0.8);
        // a fox caught a rabbit
        if !caught.is_empty() {
            for id in &caught {
                if let Some(e) = self.list.iter().find(|e| e.id == *id) {
                    out.push(Out::Poof(e.pos + Vec3::new(0.0, 0.3, 0.0), [0.85, 0.8, 0.75]));
                }
            }
            self.list.retain(|e| !caught.contains(&e.id));
        }
        // conversations: pair partners face each other
        let pairs: Vec<(u32, u32)> = self.list.iter().filter(|e| e.state == State::Chat).filter_map(|e| e.partner.map(|p| (e.id, p))).collect();
        for (a, b) in pairs {
            let pb = self.list.iter().find(|e| e.id == b).map(|e| (e.pos, e.state));
            if let Some((pos_b, st)) = pb {
                if let Some(ea) = self.list.iter_mut().find(|e| e.id == a) {
                    if st != State::Chat && st != State::Wander && st != State::Idle {
                        ea.state = State::Idle;
                        ea.partner = None;
                    } else {
                        let d = pos_b - ea.pos;
                        if d.length() < 2.4 {
                            ea.vel.x = 0.0;
                            ea.vel.z = 0.0;
                            ea.yaw += wrap(yaw_of(d) - ea.yaw) * (dt * 6.0).min(1.0);
                            // take turns talking
                            let turn = ((ctx.time * 0.4) as u32 + if a < b { 0 } else { 1 }) % 2 == 0;
                            if turn && ea.talk <= 0.05 {
                                ea.talk = 0.4;
                            }
                        }
                    }
                }
            }
        }
        self.out = out;
    }

    // ------------------------------------------------------------------ queries
    /// first entity hit by a ray (within max distance)
    pub fn pick(&self, from: Vec3, dir: Vec3, max: f32) -> Option<(u32, f32)> {
        let mut best: Option<(u32, f32)> = None;
        for e in &self.list {
            let hw = e.half_width() + 0.08;
            let h = if e.sleeping && e.kind == Kind::Villager { 0.7 } else { e.height() };
            let (mn, mx) = if e.sleeping && e.kind == Kind::Villager {
                (e.pos + Vec3::new(-1.9, 0.0, -0.4), e.pos + Vec3::new(0.1, h, 0.4))
            } else {
                (e.pos - Vec3::new(hw, 0.0, hw), e.pos + Vec3::new(hw, h, hw))
            };
            let inv = Vec3::new(1.0 / dir.x, 1.0 / dir.y, 1.0 / dir.z);
            let t1 = (mn - from) * inv;
            let t2 = (mx - from) * inv;
            let tmin = t1.min(t2).max_element();
            let tmax = t1.max(t2).min_element();
            if tmax >= tmin.max(0.0) && tmin < max && best.map(|b| tmin < b.1).unwrap_or(true) {
                best = Some((e.id, tmin.max(0.0)));
            }
        }
        best
    }

    // ------------------------------------------------------------------ network
    /// host: state of the entities near any of the given positions
    pub fn encode(&mut self, dt: f32, near: &[Vec3]) -> Option<Vec<u8>> {
        self.send_t -= dt;
        if self.send_t > 0.0 || near.is_empty() {
            return None;
        }
        self.send_t = 0.12;
        let list: Vec<&Ent> = self.list.iter().filter(|e| near.iter().any(|p| (*p - e.pos).length_squared() < 100.0 * 100.0)).take(400).collect();
        let mut w = W::new();
        w.u16(list.len() as u16);
        for e in list {
            w.u32(e.id).u8(e.kind.to_u8()).u8(e.variant).u32(e.seed);
            w.f32(e.pos.x).f32(e.pos.y).f32(e.pos.z).f32(e.yaw);
            w.u8(((e.head_yaw.clamp(-1.5, 1.5) * 80.0) as i32 + 128) as u8);
            w.u8(((e.head_pitch.clamp(-1.5, 1.5) * 80.0) as i32 + 128) as u8);
            w.u8(e.expr | if e.sleeping { 128 } else { 0 } | if e.state == State::Flee || e.fear > 0.5 { 64 } else { 0 });
            w.u8((e.spd.min(12.0) * 20.0) as u8).u8((e.graze * 255.0) as u8).u8((e.lie * 255.0) as u8).u8((e.wave * 255.0) as u8).u8((e.talk.min(2.5) * 100.0) as u8);
        }
        Some(w.b)
    }

    /// client: apply a state message
    pub fn decode(&mut self, r: &mut R, now: f64) -> Option<()> {
        let n = r.u16()?;
        for _ in 0..n {
            let id = r.u32()?;
            let kind = Kind::from_u8(r.u8()?);
            let variant = r.u8()?;
            let seed = r.u32()?;
            let pos = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
            let yaw = r.f32()?;
            let hy = (r.u8()? as f32 - 128.0) / 80.0;
            let hp = (r.u8()? as f32 - 128.0) / 80.0;
            let fl = r.u8()?;
            let spd = r.u8()? as f32 / 20.0;
            let graze = r.u8()? as f32 / 255.0;
            let lie = r.u8()? as f32 / 255.0;
            let wave = r.u8()? as f32 / 255.0;
            let talk = r.u8()? as f32 / 100.0;
            let idx = match self.list.iter().position(|e| e.id == id) {
                Some(i) => i,
                None => {
                    self.list.push(Ent::new(id, kind, variant, seed, pos));
                    self.list.len() - 1
                }
            };
            let e = &mut self.list[idx];
            e.net_pos = pos;
            e.net_yaw = yaw;
            e.head_yaw = hy;
            e.head_pitch = hp;
            e.expr = fl & 31;
            e.sleeping = fl & 128 != 0;
            e.fear = if fl & 64 != 0 { 1.0 } else { 0.0 };
            e.spd = spd;
            e.graze = graze;
            e.lie = lie;
            e.wave = wave;
            e.talk = talk;
            e.net_seen = now;
        }
        Some(())
    }

    /// client: smooth movement towards the last received state
    pub fn client_update(&mut self, dt: f32, now: f64) {
        self.list.retain(|e| now - e.net_seen < 3.0);
        for e in &mut self.list {
            let d = e.net_pos - e.pos;
            if d.length() > 6.0 {
                e.pos = e.net_pos;
            } else {
                e.pos += d * (dt * 10.0).min(1.0);
            }
            e.yaw += wrap(e.net_yaw - e.yaw) * (dt * 10.0).min(1.0);
            e.walk += dt * e.spd * if e.kind == Kind::Villager { 2.6 } else { 3.2 };
            if let Some((_, t)) = &mut e.say {
                *t -= dt;
                if *t <= 0.0 {
                    e.say = None;
                }
            }
        }
    }
}

pub fn sleeping_pos(h: &Home) -> Vec3 {
    // feet at the foot end of the bed, lying on the mattress
    Vec3::new(h.bed.x + 1.45, h.bed.y + 0.6, h.bed.z)
}

#[allow(clippy::too_many_arguments)]
fn animal_ai(e: &mut Ent, sp: Species, dt: f32, ctx: &Ctx, np: Option<(u32, Vec3, Vec3, f32)>, others: &[(u32, Kind, Vec3, f32, State, bool)], rr: [f32; 4], caught: &mut Vec<u32>, out: &mut Vec<Out>) {
    let p = params(e.kind);
    let w = ctx.w;
    // ---- fear from players
    if let Some((_, pp, pv, d)) = np {
        let speed = Vec3::new(pv.x, 0.0, pv.z).length();
        if d < p.fear_r && sp != Species::Hen || (sp == Species::Hen && d < p.fear_r && speed > 3.0) {
            let k = (1.0 - d / p.fear_r) * (0.5 + speed * 0.35) * p.fear_k;
            e.fear = (e.fear + dt * k).min(1.0);
            e.threat = pp;
        }
        // curious foxes and calm boars look at the player
        if d < 8.0 && e.state != State::Flee && e.state != State::Sleep {
            let want = wrap(yaw_of(pp - e.pos) - e.yaw);
            e.head_yaw += (want.clamp(-0.9, 0.9) - e.head_yaw) * (dt * 4.0).min(1.0);
        } else {
            e.head_yaw *= 1.0 - (dt * 2.0).min(1.0);
        }
    }
    // ---- herd panic, predators
    for (oid, ok, op, of, ost, _) in others {
        if *oid == e.id {
            continue;
        }
        let d = (*op - e.pos).length();
        if *ok == e.kind && *ost == State::Flee && *of > 0.6 && d < 10.0 && sp == Species::Deer {
            e.fear = e.fear.max(0.65);
            e.threat = e.pos * 2.0 - *op + (*op - e.pos) * 0.0;
        }
        if sp == Species::Rabbit && *ok == Kind::Animal(Species::Fox) && d < 8.0 {
            e.fear = (e.fear + dt * 2.0).min(1.0);
            e.threat = *op;
        }
    }
    e.fear = (e.fear - dt * 0.12).max(0.0);

    let night = is_night(ctx.tod);
    let nocturnal = sp == Species::Fox;
    let want_sleep = if nocturnal { ctx.tod > 0.18 && ctx.tod < 0.32 } else { night };
    let grass_under = matches!(w.block(e.pos.x.floor() as i32, e.pos.y.floor() as i32 - 1, e.pos.z.floor() as i32), GRASS | SNOW_GRASS | CRYSTAL_GRASS);

    // ---- state changes
    if e.fear > 0.55 && e.state != State::Flee && e.state != State::Charge {
        e.state = State::Flee;
        e.timer = 3.0 + rr[0] * 3.0;
        e.lie = 0.0;
        e.flee_t = 0.0;
        e.flee_dir = Vec3::new(e.pos.x - e.threat.x, 0.0, e.pos.z - e.threat.z).normalize_or(Vec3::X);
    }
    e.timer -= dt;
    match e.state {
        State::Flee => {
            e.flee_t -= dt;
            if e.flee_t <= 0.0 || e.stuck > 0.4 {
                e.flee_t = 0.45;
                e.pick_escape(w, rr[3]);
            }
            e.run(p.run, dt);
            e.graze = 0.0;
            if sp == Species::Rabbit && e.on_ground && rr[1] < dt * 3.0 {
                e.vel.y = 5.5;
            }
            if e.timer <= 0.0 && e.fear < 0.4 {
                e.state = State::Idle;
                e.timer = 2.0;
            }
        }
        State::Charge => {
            let tgt = ctx.players.iter().find(|pl| Some(pl.0) == e.partner).map(|pl| pl.1).or(np.map(|n| n.1));
            if let Some(t) = tgt {
                e.steer(w, t, p.run, dt, true);
                if (t - e.pos).length() < 1.3 && e.anger > 0.5 {
                    // ram!
                    let dir = Vec3::new(t.x - e.pos.x, 0.0, t.z - e.pos.z).normalize_or(Vec3::X);
                    out.push(Out::Push { by: e.partner.unwrap_or(0), vel: dir * 7.0 + Vec3::new(0.0, 4.5, 0.0) });
                    e.anger -= 0.6;
                    e.vel = -e.vel * 0.5 + Vec3::new(0.0, 4.0, 0.0);
                }
            }
            e.expr = expr::ANGRY;
            if e.timer <= 0.0 || e.anger <= 0.0 {
                e.state = State::Idle;
                e.timer = 3.0;
            }
        }
        State::Sleep => {
            e.vel.x = 0.0;
            e.vel.z = 0.0;
            e.lie = (e.lie + dt).min(1.0);
            e.graze = 0.0;
            if !want_sleep || e.fear > 0.3 {
                e.state = State::Idle;
                e.timer = 1.0;
            }
        }
        State::Chase => {
            let prey = e.partner.and_then(|pid| others.iter().find(|o| o.0 == pid));
            match prey {
                Some(o) if e.timer > 0.0 => {
                    let d = (o.2 - e.pos).length();
                    e.steer(w, o.2, p.run * 0.95, dt, true);
                    if d < 0.9 {
                        if rr[2] < 0.35 {
                            caught.push(o.0);
                        }
                        e.state = State::Idle;
                        e.timer = 20.0;
                        e.partner = None;
                    }
                }
                _ => {
                    e.state = State::Idle;
                    e.timer = 10.0;
                    e.partner = None;
                }
            }
        }
        State::Graze | State::Drink => {
            e.vel.x *= 0.8;
            e.vel.z *= 0.8;
            e.graze = (e.graze + dt * 2.0).min(1.0);
            if e.timer <= 0.0 {
                e.state = State::Idle;
                e.timer = 1.0 + rr[0] * 3.0;
            }
        }
        State::Wander => {
            e.graze = (e.graze - dt * 3.0).max(0.0);
            e.lie = (e.lie - dt * 2.0).max(0.0);
            if let Some(t) = e.target {
                let near = e.steer(w, t, p.walk, dt, true);
                if near || e.timer <= 0.0 {
                    e.target = None;
                    e.state = State::Idle;
                    e.timer = 1.0 + rr[1] * 4.0;
                }
            } else {
                e.state = State::Idle;
            }
        }
        _ => {
            // idle: decide what to do next
            e.vel.x *= 0.85;
            e.vel.z *= 0.85;
            e.graze = (e.graze - dt * 3.0).max(0.0);
            e.lie = (e.lie - dt * 2.0).max(0.0);
            if e.timer <= 0.0 {
                if want_sleep {
                    e.state = State::Sleep;
                } else if sp == Species::Fox && rr[0] < 0.45 {
                    if let Some(o) = others.iter().filter(|o| o.1 == Kind::Animal(Species::Rabbit) && (o.2 - e.pos).length() < 16.0).min_by(|a, b| (a.2 - e.pos).length().partial_cmp(&(b.2 - e.pos).length()).unwrap()) {
                        e.state = State::Chase;
                        e.partner = Some(o.0);
                        e.timer = 8.0;
                    }
                }
                if e.state == State::Idle {
                    let roll = rr[1];
                    if roll < 0.45 && (grass_under || sp == Species::Hen || sp == Species::Boar) {
                        e.state = State::Graze;
                        e.timer = 3.0 + rr[2] * 5.0;
                    } else if roll < 0.55 {
                        // look for water nearby to drink
                        let mut found = None;
                        for k in 0..8 {
                            let a = k as f32 / 8.0 * std::f32::consts::TAU + rr[3];
                            for dist in [3.0f32, 6.0, 9.0] {
                                let q = e.pos + Vec3::new(a.cos() * dist, 0.0, a.sin() * dist);
                                let (qx, qz) = (q.x.floor() as i32, q.z.floor() as i32);
                                let qy = e.pos.y.floor() as i32;
                                if is_water(w.block(qx, qy - 1, qz)) || is_water(w.block(qx, qy, qz)) {
                                    found = Some(e.pos + (q - e.pos) * ((dist - 1.2) / dist));
                                    break;
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                        }
                        if let Some(t) = found {
                            e.target = Some(t);
                            e.state = State::Wander;
                            e.timer = 8.0;
                        } else {
                            e.timer = 1.0;
                        }
                    } else {
                        let a = rr[2] * std::f32::consts::TAU;
                        let r = 3.0 + rr[3] * 7.0;
                        e.target = Some(e.pos + Vec3::new(a.cos() * r, 0.0, a.sin() * r));
                        e.state = State::Wander;
                        e.timer = 10.0;
                    }
                }
            }
        }
    }
    // after reaching water: drink
    if e.state == State::Idle && e.timer > 0.9 && e.timer < 1.0 {
        let (x, y, z) = (e.pos.x.floor() as i32, e.pos.y.floor() as i32, e.pos.z.floor() as i32);
        let near_water = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| is_water(w.block(x + dx, y - 1, z + dz)) || is_water(w.block(x + dx, y, z + dz)));
        if near_water {
            e.state = State::Drink;
            e.timer = 4.0;
        }
    }
    // expressions
    e.expr = if e.state == State::Sleep && e.lie > 0.6 {
        expr::SLEEP
    } else if e.state == State::Charge {
        expr::ANGRY
    } else if e.state == State::Flee || e.fear > 0.5 {
        expr::SCARED
    } else {
        expr::NEUTRAL
    };
}

fn dialogue(e: &Ent, ctx: &Ctx, r: f32) -> String {
    let pick = |l: &[&str]| l[((r * l.len() as f32) as usize).min(l.len() - 1)].to_string();
    if e.sleeping {
        return pick(&["Zzz... huh? It's the middle of the night!", "Mmh... let me sleep...", "Wha-? Oh. It's you. Goodnight."]);
    }
    if e.anger > 0.5 {
        return pick(&["I don't want to talk to you.", "Go away.", "Hmph."]);
    }
    if ctx.rain > 0.4 {
        return pick(&["Rain again... the fields will be happy at least.", "I hope my roof holds up.", "Come in out of the rain, friend!", "Lovely weather for ducks."]);
    }
    let greet = if ctx.tod < 0.15 {
        "Good morning!"
    } else if ctx.tod < 0.45 {
        "Hello there!"
    } else {
        "Good evening!"
    };
    let lines = [
        format!("{} I'm {}.", greet, e.name),
        "Have you seen the deer down by the river? Beautiful animals.".to_string(),
        "Careful in the caves. Strange lights glow down there.".to_string(),
        "The wheat is coming along nicely this year.".to_string(),
        "Foxes keep sneaking around the hen coop...".to_string(),
        "They say there are old ruins buried under the hills.".to_string(),
        "Fresh water from the well, best in the valley!".to_string(),
        format!("{} Nice to see a new face around here.", greet),
        "If you climb the peaks, bring a warm coat.".to_string(),
        "My grandmother built this house with her own hands.".to_string(),
    ];
    lines[((r * lines.len() as f32) as usize).min(lines.len() - 1)].clone()
}

#[allow(clippy::too_many_arguments)]
fn villager_ai(e: &mut Ent, dt: f32, ctx: &Ctx, np: Option<(u32, Vec3, Vec3, f32)>, others: &[(u32, Kind, Vec3, f32, State, bool)], rr: [f32; 4], out: &mut Vec<Out>) {
    let p = params(e.kind);
    let w = ctx.w;
    let Some(home) = e.home.clone() else { return };
    e.fear = (e.fear - dt * 0.15).max(0.0);
    e.timer -= dt;
    let night = sleep_time(ctx.tod);
    let raining = ctx.rain > 0.55;
    let at_home = home.inside(e.pos);

    // look at a nearby player, greet them
    let mut player_near = false;
    if let Some((_, pp, _, d)) = np {
        // someone hit us not long ago: don't let them get close
        if e.grudge > 0.0 && d < 5.0 && !e.sleeping && e.state != State::Flee {
            e.threat = pp;
            e.fear = 1.0;
            e.state = State::Flee;
            e.timer = 3.0;
            e.flee_t = 0.0;
        }
    }
    if let Some((_, pp, pv, d)) = np {
        if d < 6.0 && !e.sleeping && e.state != State::Flee && e.grudge <= 0.0 {
            player_near = true;
            let to = pp + Vec3::new(0.0, 1.5, 0.0) - (e.pos + Vec3::new(0.0, 1.6, 0.0));
            let want = wrap(yaw_of(to) - e.yaw);
            e.head_yaw += (want.clamp(-1.1, 1.1) - e.head_yaw) * (dt * 5.0).min(1.0);
            let hp = (to.y / to.length().max(0.1)).asin();
            e.head_pitch += (hp - e.head_pitch) * (dt * 5.0).min(1.0);
            if d < 4.5 && e.greet_cd <= 0.0 && e.anger < 0.3 && e.state != State::Chat {
                e.greet_cd = 45.0;
                e.wave = 1.0;
                let line = if ctx.tod < 0.15 {
                    "Morning!"
                } else if evening(ctx.tod) {
                    "Evening, traveller."
                } else {
                    ["Hello!", "Hi there!", "Oh, hello!", "Welcome!"][(rr[0] * 4.0) as usize % 4]
                };
                e.say(out, line);
            }
            let speed = Vec3::new(pv.x, 0.0, pv.z).length();
            if speed > 6.0 && d < 3.0 {
                e.surprise = e.surprise.max(0.4);
            }
        } else {
            e.head_yaw *= 1.0 - (dt * 2.0).min(1.0);
            e.head_pitch *= 1.0 - (dt * 2.0).min(1.0);
        }
    }

    let follow = |e: &mut Ent, speed: f32| -> bool {
        // walk along the waypoint list, true when done
        while let Some(&wp) = e.path.first() {
            if e.steer(w, wp, speed, dt, false) || (wp - e.pos).length() < 0.6 {
                e.path.remove(0);
            } else {
                break;
            }
        }
        if e.stuck > 6.0 && !e.path.is_empty() {
            // hopelessly stuck: hop to the next waypoint (only noticed rarely)
            e.pos = e.path.remove(0);
            e.stuck = 0.0;
        }
        e.path.is_empty()
    };

    match e.state {
        State::Sleep => {
            if !night && !e.sleeping {
                e.state = State::Idle;
            }
            if e.sleeping {
                e.pos = sleeping_pos(&home);
                e.vel = Vec3::ZERO;
                if !night || e.fear > 0.5 {
                    // wake up and get out of bed
                    e.sleeping = false;
                    e.pos = home.bed + Vec3::new(0.0, 0.0, if home.bed.z < home.door_in.z { 1.0 } else { -1.0 });
                    e.state = State::Idle;
                    e.timer = 2.0;
                }
            }
        }
        State::GoHome => {
            if follow(e, p.walk) {
                if night {
                    e.sleeping = true;
                    e.state = State::Sleep;
                } else {
                    e.state = State::Idle;
                    e.timer = 6.0 + rr[0] * 8.0;
                }
            }
        }
        State::Leave => {
            if follow(e, p.walk) {
                e.state = State::Idle;
                e.timer = 1.0;
            }
        }
        State::Flee => {
            e.flee_t -= dt;
            if e.flee_t <= 0.0 || e.stuck > 0.4 {
                e.flee_t = 0.5;
                e.pick_escape(w, rr[3]);
            }
            e.run(p.run, dt);
            if e.timer <= 0.0 {
                e.state = State::Idle;
                e.timer = 2.0;
                e.fear = 0.0;
            }
        }
        State::Listen => {
            e.vel.x = 0.0;
            e.vel.z = 0.0;
            if let Some(t) = e.target {
                e.yaw += wrap(yaw_of(t - e.pos) - e.yaw) * (dt * 6.0).min(1.0);
            }
            if e.timer <= 0.0 {
                e.state = if e.sleeping { State::Sleep } else { State::Idle };
                e.target = None;
            }
        }
        State::Chat => {
            if let Some(t) = e.target {
                if (t - e.pos).length() > 1.8 {
                    e.steer(w, t, p.walk, dt, true);
                }
            }
            if e.timer <= 0.0 || night {
                e.state = State::Idle;
                e.partner = None;
                e.timer = 3.0;
            }
        }
        State::Farm => {
            if let Some(t) = e.target {
                if e.steer(w, t, p.walk, dt, true) {
                    e.graze = (e.graze + dt * 1.5).min(0.8);
                }
            }
            if e.timer <= 0.0 {
                e.graze = 0.0;
                e.state = State::Idle;
                e.timer = 2.0;
            }
        }
        State::Wander => {
            if let Some(t) = e.target {
                if e.steer(w, t, p.walk, dt, true) || e.timer <= 0.0 {
                    e.state = State::Idle;
                    e.target = None;
                    e.timer = 2.0 + rr[1] * 5.0;
                }
            } else {
                e.state = State::Idle;
            }
        }
        _ => {
            e.vel.x *= 0.8;
            e.vel.z *= 0.8;
            e.graze = (e.graze - dt * 2.0).max(0.0);
            if player_near {
                e.timer = e.timer.max(0.5);
            }
            if e.timer <= 0.0 {
                if (night || evening(ctx.tod) || raining) && !(at_home && !night) {
                    // go home (and to bed at night)
                    let mut path = Vec::new();
                    if !at_home {
                        path.push(home.door_out);
                        path.push(home.door_in);
                    }
                    if night {
                        path.push(home.bed + Vec3::new(0.0, 0.0, if home.bed.z < home.door_in.z { 1.0 } else { -1.0 }));
                    } else {
                        let [x0, z0, x1, z1, _] = home.house;
                        path.push(Vec3::new((x0 + x1) as f32 * 0.5 + 0.5, home.door_in.y, (z0 + z1) as f32 * 0.5 + 0.5));
                    }
                    e.path = path;
                    e.state = State::GoHome;
                } else if at_home && !night && !raining && !evening(ctx.tod) {
                    e.path = vec![home.door_in, home.door_out];
                    e.state = State::Leave;
                } else if at_home {
                    // pottering around the house
                    let [x0, z0, x1, z1, _] = home.house;
                    let t = Vec3::new(x0 as f32 + 1.5 + rr[0] * (x1 - x0 - 2).max(1) as f32, home.door_in.y, z0 as f32 + 1.5 + rr[1] * (z1 - z0 - 2).max(1) as f32);
                    e.target = Some(t);
                    e.state = State::Wander;
                    e.timer = 6.0;
                } else {
                    let roll = rr[2];
                    // chat with a neighbour?
                    let friend = others.iter().filter(|o| o.1 == Kind::Villager && o.0 != e.id && !o.5 && matches!(o.4, State::Idle | State::Wander) && (o.2 - e.pos).length() < 14.0).min_by(|a, b| (a.2 - e.pos).length().partial_cmp(&(b.2 - e.pos).length()).unwrap());
                    if roll < 0.3 && friend.is_some() {
                        let f = friend.unwrap();
                        e.state = State::Chat;
                        e.partner = Some(f.0);
                        e.target = Some(f.2);
                        e.timer = 8.0 + rr[3] * 8.0;
                    } else if roll < 0.45 && home.farm.is_some() {
                        e.state = State::Farm;
                        e.target = home.farm.map(|f| f + Vec3::new(rr[3] * 4.0 - 2.0, 0.0, 0.0));
                        e.timer = 10.0 + rr[3] * 6.0;
                    } else {
                        // stroll around the village
                        let a = rr[3] * std::f32::consts::TAU;
                        let r = 3.0 + rr[0] * 15.0;
                        let tx = home.center.x + a.cos() * r;
                        let tz = home.center.z + a.sin() * r;
                        if let Some(y) = ground_at(w, tx.floor() as i32, tz.floor() as i32, home.center.y as i32) {
                            e.target = Some(Vec3::new(tx, y as f32, tz));
                            e.state = State::Wander;
                            e.timer = 14.0;
                        } else {
                            e.timer = 1.0;
                        }
                    }
                }
            }
        }
    }
    // a partner who wants to chat with us: stop and turn around
    if e.state == State::Idle || e.state == State::Wander {
        if let Some(o) = others.iter().find(|o| o.1 == Kind::Villager && o.4 == State::Chat && (o.2 - e.pos).length() < 2.6) {
            e.state = State::Chat;
            e.partner = Some(o.0);
            e.target = Some(o.2);
            e.timer = 8.0;
        }
    }

    // ---- face
    e.expr = if e.sleeping {
        expr::SLEEP
    } else if e.surprise > 0.0 {
        expr::SURPRISED
    } else if e.state == State::Flee || e.fear > 0.5 {
        expr::SCARED
    } else if e.anger > 0.4 {
        expr::ANGRY
    } else if raining && !at_home {
        expr::SAD
    } else if player_near || e.state == State::Chat || e.wave > 0.0 {
        expr::HAPPY
    } else {
        expr::NEUTRAL
    };
}

pub fn kind_counts(list: &[Ent]) -> HashMap<&'static str, usize> {
    let mut m = HashMap::new();
    for e in list {
        let k = match e.kind {
            Kind::Villager => "villagers",
            Kind::Animal(Species::Deer) => "deer",
            Kind::Animal(Species::Rabbit) => "rabbits",
            Kind::Animal(Species::Boar) => "boars",
            Kind::Animal(Species::Fox) => "foxes",
            Kind::Animal(Species::Hen) => "hens",
        };
        *m.entry(k).or_insert(0) += 1;
    }
    m
}

/// hit points of each kind of creature
pub fn max_health(k: Kind) -> f32 {
    match k {
        Kind::Villager => 20.0,
        Kind::Animal(Species::Deer) => 10.0,
        Kind::Animal(Species::Boar) => 12.0,
        Kind::Animal(Species::Fox) => 8.0,
        Kind::Animal(Species::Rabbit) => 3.0,
        Kind::Animal(Species::Hen) => 4.0,
    }
}

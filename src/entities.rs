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
            Kind::Villager => 200,
        }
    }
    pub fn from_u8(v: u8) -> Kind {
        if v >= 200 {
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
    use Species::*;
    let pr = |hw: f32, h: f32, walk: f32, run: f32, fear_r: f32, fear_k: f32| Params { hw, h, walk, run, fear_r, fear_k };
    match k {
        Kind::Villager => pr(0.3, 1.8, 2.1, 4.6, 0.0, 0.0),
        Kind::Animal(sp) => match sp {
            Deer => pr(0.42, 1.35, 1.5, 6.8, 13.0, 2.2),
            Rabbit => pr(0.22, 0.5, 1.6, 6.2, 7.0, 2.6),
            Boar => pr(0.42, 0.85, 1.3, 5.2, 4.0, 0.5),
            Fox => pr(0.28, 0.7, 1.9, 6.4, 9.0, 1.7),
            Hen => pr(0.22, 0.6, 1.0, 3.6, 3.5, 1.2),
            Sheep => pr(0.4, 1.0, 1.1, 4.4, 4.0, 0.9),
            Cow => pr(0.5, 1.3, 0.9, 3.8, 3.0, 0.6),
            Pig => pr(0.38, 0.8, 1.0, 4.0, 3.5, 0.9),
            Horse => pr(0.45, 1.6, 1.6, 8.0, 7.0, 1.4),
            Goat => pr(0.32, 1.05, 1.4, 5.5, 5.0, 0.7),
            Wolf => pr(0.3, 0.85, 2.0, 7.0, 0.0, 0.0),
            Bear => pr(0.55, 1.3, 1.3, 6.0, 0.0, 0.0),
            Squirrel => pr(0.14, 0.35, 1.8, 6.0, 6.0, 2.6),
            Duck => pr(0.2, 0.55, 0.9, 3.4, 5.0, 1.6),
            Frog => pr(0.15, 0.25, 1.2, 4.0, 4.0, 2.0),
            Turtle => pr(0.3, 0.35, 0.4, 0.7, 2.5, 0.6),
            Crab => pr(0.2, 0.25, 1.1, 2.6, 3.5, 1.6),
            Penguin => pr(0.18, 0.7, 0.8, 1.8, 3.5, 1.0),
            Camel => pr(0.45, 1.8, 1.2, 5.0, 3.0, 0.5),
            Scorpion => pr(0.18, 0.2, 1.0, 3.2, 0.0, 0.0),
            Lizard => pr(0.12, 0.15, 1.6, 6.5, 5.0, 2.4),
            Butterfly => pr(0.12, 0.15, 1.6, 3.4, 3.0, 2.0),
            Crow => pr(0.16, 0.35, 1.0, 6.5, 7.0, 2.2),
            Bat => pr(0.12, 0.2, 4.0, 6.0, 3.0, 1.5),
            Fish => pr(0.12, 0.15, 1.2, 4.0, 4.5, 2.4),
            Salamander => pr(0.12, 0.15, 1.2, 4.5, 4.0, 1.8),
            Deadwood => pr(0.35, 2.1, 1.1, 3.4, 0.0, 0.0),
            Crawler => pr(0.55, 0.75, 1.5, 4.6, 0.0, 0.0),
            Cinderling => pr(0.3, 1.0, 1.8, 5.0, 0.0, 0.0),
            Boat => pr(0.6, 0.5, 0.0, 0.0, 0.0, 0.0),
            MagmaWarden => pr(0.55, 2.0, 1.2, 3.2, 0.0, 0.0),
            Skyray => pr(0.4, 0.3, 2.2, 6.0, 5.0, 1.6),
            Puffkin => pr(0.3, 0.7, 1.0, 3.4, 4.0, 1.4),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Move {
    Walk,
    /// flies around in the air (lands to rest)
    Fly,
    /// lives in water
    Swim,
    /// walks and also swims on/in water
    Paddle,
    /// walks over and swims in lava
    Lava,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Temper {
    /// runs away from players
    Skittish,
    /// only startled by fast movement close by; runs when hit
    Calm,
    /// charges whoever hits it
    Defensive,
    /// attacks players who come too close
    Aggressive,
}

struct Traits {
    mv: Move,
    temper: Temper,
    nocturnal: bool,
    herd: bool,
    /// follows a player holding wheat
    tempt: bool,
    /// eats grass and plants
    grazer: bool,
    prey: &'static [Species],
    /// damage of a bite / charge and the death message
    hit: (f32, &'static str),
}

fn traits(sp: Species) -> Traits {
    use Species::*;
    let t = |mv, temper, nocturnal, herd, tempt, grazer, prey: &'static [Species], hit: (f32, &'static str)| Traits { mv, temper, nocturnal, herd, tempt, grazer, prey, hit };
    const NONE: &[Species] = &[];
    match sp {
        Deer => t(Move::Walk, Temper::Skittish, false, true, false, true, NONE, (0.0, "")),
        Rabbit => t(Move::Walk, Temper::Skittish, false, false, false, true, NONE, (0.0, "")),
        Boar => t(Move::Walk, Temper::Defensive, false, false, false, true, NONE, (3.0, "was charged by a boar")),
        Fox => t(Move::Walk, Temper::Skittish, true, false, false, false, &[Rabbit, Hen, Squirrel, Duck], (0.0, "")),
        Hen => t(Move::Walk, Temper::Calm, false, false, true, true, NONE, (0.0, "")),
        Sheep => t(Move::Walk, Temper::Calm, false, true, true, true, NONE, (0.0, "")),
        Cow => t(Move::Walk, Temper::Calm, false, true, true, true, NONE, (0.0, "")),
        Pig => t(Move::Walk, Temper::Calm, false, false, true, true, NONE, (0.0, "")),
        Horse => t(Move::Walk, Temper::Skittish, false, true, true, true, NONE, (0.0, "")),
        Goat => t(Move::Walk, Temper::Defensive, false, true, true, true, NONE, (3.0, "was rammed by a goat")),
        Wolf => t(Move::Walk, Temper::Defensive, true, true, false, false, &[Deer, Sheep, Rabbit, Goat, Hen], (4.0, "was bitten by a wolf")),
        Bear => t(Move::Paddle, Temper::Aggressive, false, false, false, false, &[Fish], (6.0, "was mauled by a bear")),
        Squirrel => t(Move::Walk, Temper::Skittish, false, false, false, false, NONE, (0.0, "")),
        Duck => t(Move::Paddle, Temper::Skittish, false, true, true, false, NONE, (0.0, "")),
        Frog => t(Move::Paddle, Temper::Skittish, false, false, false, false, &[Butterfly], (0.0, "")),
        Turtle => t(Move::Paddle, Temper::Calm, false, false, false, false, NONE, (0.0, "")),
        Crab => t(Move::Paddle, Temper::Skittish, false, false, false, false, NONE, (0.0, "")),
        Penguin => t(Move::Paddle, Temper::Calm, false, true, false, false, &[Fish], (0.0, "")),
        Camel => t(Move::Walk, Temper::Calm, false, true, true, true, NONE, (0.0, "")),
        Scorpion => t(Move::Walk, Temper::Aggressive, true, false, false, false, NONE, (2.0, "was stung by a scorpion")),
        Lizard => t(Move::Walk, Temper::Skittish, false, false, false, false, &[Butterfly], (0.0, "")),
        Butterfly => t(Move::Fly, Temper::Skittish, false, false, false, false, NONE, (0.0, "")),
        Crow => t(Move::Fly, Temper::Skittish, false, true, false, false, NONE, (0.0, "")),
        Bat => t(Move::Fly, Temper::Skittish, true, true, false, false, NONE, (0.0, "")),
        Fish => t(Move::Swim, Temper::Skittish, false, true, false, false, NONE, (0.0, "")),
        Salamander => t(Move::Lava, Temper::Calm, false, false, false, false, NONE, (0.0, "")),
        Deadwood => t(Move::Walk, Temper::Aggressive, true, false, false, false, NONE, (3.0, "was clawed by a deadwood husk")),
        Crawler => t(Move::Walk, Temper::Aggressive, true, false, false, false, NONE, (2.5, "was bitten by a cave crawler")),
        Cinderling => t(Move::Lava, Temper::Aggressive, true, false, false, false, NONE, (2.0, "was burned by a cinderling")),
        Boat => t(Move::Paddle, Temper::Calm, false, false, false, false, NONE, (0.0, "")),
        MagmaWarden => t(Move::Lava, Temper::Aggressive, false, false, false, false, NONE, (7.0, "was crushed by the Magma Warden")),
        Skyray => t(Move::Fly, Temper::Skittish, false, true, false, false, NONE, (0.0, "")),
        Puffkin => t(Move::Walk, Temper::Calm, false, true, true, true, NONE, (0.0, "")),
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
    /// 0..1 calling out (sound + head up), set by the sound code
    pub call: f32,
    /// in the air (birds, bats, butterflies)
    pub flying: bool,
    /// horses and camels: 0..1 taming progress (1 = tame), wears a saddle, who rides it
    pub tame: f32,
    pub saddled: bool,
    pub rider: Option<u32>,
    /// ready to breed (seconds left) and the pause before it can breed again
    pub love: f32,
    pub love_cd: f32,
    /// >0: a young one, seconds until fully grown
    pub baby: f32,
    /// sheep: seconds until the wool has grown back
    pub sheared: f32,
    /// hens: seconds until the next egg
    pub egg_t: f32,
    /// monsters: time until the next attack
    pub atk_cd: f32,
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
    Push { by: u32, vel: Vec3, dmg: f32, why: &'static str },
    /// an animal changed the world (ate grass, rooted up the ground)
    SetBlock([i32; 3], BlockId),
    /// a villager walks through a closed door
    OpenDoor([i32; 3]),
    /// the boss throws a ball of fire (from, velocity)
    Fireball(Vec3, Vec3),
    /// the boss calls for help
    Summon(Kind, Vec3),
    /// the boss pounds the ground: everyone within the radius is hurt
    Quake(Vec3, f32, f32),
    /// a creature died here: (where, what, was a baby)
    Died(Vec3, Kind, bool),
    /// something to pick up appears (an egg, sheared wool)
    Drop(Vec3, u16, u16),
    /// little hearts (taming, breeding)
    Hearts(Vec3),
}

/// what happened when a player used an item on a creature
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Used {
    Nothing,
    /// the item was used up (food, saddle)
    Consumed,
    /// the tool was used (shears)
    Tool,
    /// the player climbs on
    Mount,
    Message(&'static str),
}

/// seconds a baby needs to grow up
pub const GROW_TIME: f32 = 600.0;

pub struct Ctx<'a> {
    /// players holding wheat (farm animals follow them)
    pub lure: &'a [Vec3],
    pub w: &'a World,
    /// (player id, position of the feet, velocity); id 0 = the host's own player
    pub players: &'a [(u32, Vec3, Vec3)],
    pub tod: f32,
    pub rain: f32,
    pub time: f64,
    /// survival: monsters attack players
    pub hostile: bool,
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
    match xmas_role(seed) {
        2 => "Santa Claus".to_string(),
        1 => format!("{} the Elf", ["Jingle", "Sprinkle", "Holly", "Tinsel", "Pepper", "Snowdrop", "Buddy", "Twinkle", "Cocoa", "Bells"][(hashu(seed, 5) % 10) as usize]),
        _ => FIRST[(hashu(seed, 5) % FIRST.len() as u32) as usize].to_string(),
    }
}

/// villager seeds in Santa's Village carry a mark in their low bits
pub const ELF_MARK: u32 = 0xE1F;
pub const SANTA_MARK: u32 = 0x5A7;

/// 0 an ordinary villager, 1 one of Santa's elves, 2 Santa himself
pub fn xmas_role(seed: u32) -> u8 {
    match seed & 0xFFF {
        ELF_MARK => 1,
        SANTA_MARK => 2,
        _ => 0,
    }
}

/// Christmas clothes (during the event every villager wears them)
pub fn festive_look(mut l: Look, seed: u32) -> Look {
    if l.hair == 1 || l.hair == 4 || l.hair == 5 {
        l.hair = 0;
    }
    match xmas_role(seed) {
        2 => {
            l.hair = 2;
            l.hair_col = 6;
            l.facial = 3;
            l.top = 3;
            l.top_col = 5;
            l.pants_col = 5;
            l.shoes_col = 12;
            l.gloves = 0;
            l.acc = 6;
        }
        1 => {
            l.ears = 1;
            l.top = 0;
            l.top_col = 3;
            l.pants_col = if seed & 0x1000 != 0 { 5 } else { 10 };
            l.shoes_col = 13;
            l.facial = 0;
            l.acc = 7;
        }
        _ => {
            // red or green jumpers, white or dark trousers and a Santa hat
            let h = hashu(seed, 77);
            l.top_col = [5, 3, 6, 5][(h % 4) as usize];
            l.top = if h & 16 != 0 { 2 } else { 3 };
            l.pants_col = [10, 12, 2][((h >> 8) % 3) as usize];
            l.acc = 6;
        }
    }
    l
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

pub fn is_night(tod: f32) -> bool {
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

/// the nearest place around `p` where a creature of this size fits (standing on something
/// unless it can fly or swim); None if there is no room at all nearby
fn free_spot(w: &World, p: Vec3, hw: f32, h: f32, doors_block: bool, floats: bool) -> Option<Vec3> {
    let mut best: Option<(f32, Vec3)> = None;
    let (bx, by, bz) = (p.x.floor(), p.y.floor(), p.z.floor());
    for dy in [0i32, 1, 2, -1, 3] {
        for dz in -3i32..=3 {
            for dx in -3i32..=3 {
                // keep the position inside the cell if possible, otherwise its centre
                for c in [Vec3::new(p.x - bx, 0.0, p.z - bz), Vec3::new(0.5, 0.0, 0.5)] {
                    let q = Vec3::new(bx + dx as f32 + c.x, by + dy as f32, bz + dz as f32 + c.z);
                    if collides_k(w, q, hw, h, doors_block) {
                        continue;
                    }
                    if !floats && !collides_k(w, q - Vec3::new(0.0, 0.1, 0.0), hw * 0.9, 0.05, doors_block) {
                        continue;
                    }
                    let d = (q - p).length() + if dy < 0 { 1.5 } else { dy as f32 * 0.3 };
                    if best.map(|b| d < b.0).unwrap_or(true) {
                        best = Some((d, q));
                    }
                }
            }
        }
        if best.map(|b| b.0 < 1.6).unwrap_or(false) {
            break;
        }
    }
    best.map(|b| b.1)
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
        // big animals are really big; a little natural size variation for everyone
        let var = 0.92 + (seed % 17) as f32 / 100.0;
        let scale = match kind {
            Kind::Animal(Species::Deer) if variant == 2 => 0.75, // fawn
            Kind::Animal(Species::Deer) => 1.15 * var,
            Kind::Animal(Species::Horse) => 1.55 * var,
            Kind::Animal(Species::Camel) => 1.6 * var,
            Kind::Animal(Species::Boat) => 1.0,
            Kind::Animal(Species::MagmaWarden) => 2.3,
            Kind::Animal(Species::Skyray) => 1.4 * var,
            Kind::Animal(Species::Bear) if variant == 1 => 1.85 * var, // polar bears are the biggest
            Kind::Animal(Species::Bear) => 1.7 * var,
            Kind::Animal(Species::Cow) => 1.35 * var,
            Kind::Animal(Species::Wolf) => 1.15 * var,
            Kind::Animal(Species::Boar) => 1.15 * var,
            Kind::Animal(Species::Goat) => 1.1 * var,
            Kind::Animal(Species::Sheep) | Kind::Animal(Species::Pig) => 1.1 * var,
            Kind::Animal(Species::Turtle) if variant == 1 => 1.6, // the odd giant sea turtle
            Kind::Villager => 1.0,
            _ => var,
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
            call: 0.0,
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
            flying: false,
            tame: 0.0,
            saddled: false,
            rider: None,
            love: 0.0,
            love_cd: 0.0,
            baby: 0.0,
            sheared: 0.0,
            egg_t: 200.0 + (seed % 300) as f32,
            atk_cd: 0.0,
            net_pos: pos,
            net_yaw: 0.0,
            net_seen: 0.0,
        }
    }

    pub fn debug(&self) -> String {
        format!("{:?} pos=({:.2},{:.2},{:.2}) vel=({:.2},{:.2},{:.2}) fear={:.2} t={:.1} ground={} stuck={:.1} detour={:.1}", self.state, self.pos.x, self.pos.y, self.pos.z, self.vel.x, self.vel.y, self.vel.z, self.fear, self.timer, self.on_ground, self.stuck, self.detour)
    }

    /// size including growing up
    pub fn size(&self) -> f32 {
        if self.baby > 0.0 {
            self.scale * (0.5 + 0.5 * (1.0 - self.baby / GROW_TIME).clamp(0.0, 1.0))
        } else {
            self.scale
        }
    }
    pub fn height(&self) -> f32 {
        params(self.kind).h * self.size()
    }
    pub fn half_width(&self) -> f32 {
        params(self.kind).hw * self.size().max(0.6)
    }
    /// skin variant including the saddle / sheared wool
    pub fn skin_variant(&self) -> u8 {
        (self.variant & 31) | if self.saddled { 64 } else { 0 } | if self.sheared > 0.0 { 32 } else { 0 }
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
            // AI head_yaw is (look - body); the model turns the other way round
            head_yaw: -self.head_yaw,
            graze: self.graze,
            lie: self.lie,
            alert: if self.state == State::Flee || self.fear > 0.5 || (self.state == State::Charge && matches!(self.kind, Kind::Animal(sp) if sp.hostile())) { 1.0 } else { 0.0 },
            wave: if self.flying { 1.0 } else { self.wave },
            run: if self.kind == Kind::Villager { ((self.spd - 3.6) / 2.0).clamp(0.0, 1.0) } else { 0.0 },
            air: if self.on_ground || self.flying || self.kind != Kind::Villager { 0.0 } else { (self.vel.y / 6.0).clamp(-1.0, 1.0) },
            turn: 0.0,
            turn_phase: 0.0,
            swim: 0.0,
            idle: 0,
            idle_k: 0.0,
            call: self.call,
            sit: 0.0,
            guard: 0.0,
            aim: 0.0,
            hold: 0,
        };
        let mut pose = pose;
        self.idle_pose(&mut pose, t);
        let base = if self.kind == Kind::Villager && self.sleeping {
            // lying in bed, head on the pillow (beds run along X, head at -X)
            Mat4::from_translation(self.pos) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2)
        } else {
            Mat4::from_translation(self.pos) * Mat4::from_rotation_y(-self.yaw) * Mat4::from_scale(Vec3::splat(self.size()))
        };
        (pose, base)
    }

    /// little things creatures do when nothing is going on, so they never stand there like statues
    fn idle_pose(&self, pose: &mut Pose, t: f32) {
        use character::idle::*;
        // test hook: AETHER_POSE=<idle code> forces an idle action on everyone, k follows the clock
        static FORCE: std::sync::OnceLock<Option<u8>> = std::sync::OnceLock::new();
        if let Some(v) = *FORCE.get_or_init(|| std::env::var("AETHER_POSE").ok().and_then(|v| v.parse().ok())) {
            pose.idle = v;
            pose.idle_k = 0.3 + (t * 0.05).fract() * 0.4;
            return;
        }
        let calm = self.spd < 0.35 && !self.sleeping && self.dying <= 0.0 && self.fear < 0.3 && !self.flying && self.graze < 0.2 && self.lie < 0.1;
        match self.kind {
            Kind::Villager => {
                if self.talk > 0.0 || self.state == State::Chat {
                    pose.idle = P_TALK;
                    return;
                }
                if !calm || self.wave > 0.05 {
                    return;
                }
                const L: [u8; 9] = [P_LOOK, P_STRETCH, P_SCRATCH, P_HIPS, P_SHIFT, P_KICK, P_SKY, P_LOOK, P_SHIFT];
                let (i, k) = character::idle_action(t, self.seed, 7.5, L.len() as u32);
                if i > 0 {
                    pose.idle = L[i as usize - 1];
                    pose.idle_k = k;
                }
            }
            Kind::Animal(sp) => {
                let p = params(self.kind);
                pose.run = ((self.spd - p.walk * 1.25) / (p.run - p.walk * 1.25).max(0.5)).clamp(0.0, 1.0);
                if !calm {
                    return;
                }
                let l = character::animal_idles(sp);
                let period = if self.scale > 1.3 { 9.0 } else { 6.5 };
                let (i, k) = character::idle_action(t, self.seed, period, l.len() as u32);
                if i > 0 {
                    pose.idle = l[i as usize - 1];
                    pose.idle_k = k;
                }
            }
        }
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
        let lava_ok = self.kind == Kind::Animal(Species::Salamander);
        let water = is_water(w.block(ax, fy, az)) || is_water(w.block(ax, fy - 1, az));
        let lava = !lava_ok && (is_lava(w.block(ax, fy, az)) || is_lava(w.block(ax, fy - 1, az)));
        let drop = !solid(w, ax, fy - 1, az) && !solid(w, ax, fy - 2, az) && !solid(w, ax, fy - 3, az) && !is_water(w.block(ax, fy - 1, az));
        if (water && avoid_water) || drop || lava {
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
            // straight away from the danger is best; anything towards it is out of the question
            let along = d.dot(away);
            let mut score = along * 3.0 - if along < -0.1 { 6.0 } else { 0.0 };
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
                // never run through flames or into lava
                let (b0, b1) = (w.block(qx, fy, qz), w.block(qx, fy + 1, qz));
                if b0 == FIRE || b1 == FIRE || is_lava(b0) || is_lava(w.block(qx, fy - 1, qz)) {
                    score -= 8.0 / step;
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
        let mv = match self.kind {
            Kind::Animal(sp) => traits(sp).mv,
            Kind::Villager => Move::Walk,
        };
        // big animals keep a manageable hit box so they can still get between trees
        let (hw, h) = ((p.hw * self.size().max(0.6)).min(0.62), (p.h * self.size()).min(1.9));
        let feet = w.block(self.pos.x.floor() as i32, (self.pos.y + 0.3).floor() as i32, self.pos.z.floor() as i32);
        let in_water = is_water(feet) || (mv == Move::Lava && is_lava(feet));
        if self.flying {
            // flying: the AI steers in 3D, a little drag
            self.vel *= (-dt * 0.8).exp();
        } else if mv == Move::Swim && is_water(feet) {
            self.vel *= (-dt * 1.5).exp();
        } else if in_water {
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
        // wedged inside blocks (spawned in a tree, woke up in a wall, a door shut on it,
        // grew up under a roof...): every move would collide, so it would never move again
        if collides_k(w, self.pos, hw, h, db) {
            if let Some(p) = free_spot(w, self.pos, hw, h, db, self.flying || mv == Move::Swim) {
                self.pos = p;
                self.vel = Vec3::ZERO;
                self.stuck = 0.0;
            }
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

    /// test hook: put a creature somewhere (awake, standing still)
    pub fn spawn_test(&mut self, kind: Kind, variant: u8, pos: Vec3, yaw: f32) {
        let i = self.add(kind, variant, 7 + self.next_id * 13, pos);
        let e = &mut self.list[i];
        e.yaw = yaw;
        e.state = State::Graze;
        e.timer = 1.0e6;
        if let Kind::Animal(sp) = kind {
            e.flying = traits(sp).mv == Move::Fly && std::env::var("AETHER_ZOO_FLY").is_ok();
        }
    }

    /// a creature that goes about its life normally
    pub fn spawn_free(&mut self, kind: Kind, variant: u8, pos: Vec3, yaw: f32) {
        let i = self.add(kind, variant, 7 + self.next_id * 13, pos);
        self.list[i].yaw = yaw;
        if let Kind::Animal(sp) = kind {
            self.list[i].flying = traits(sp).mv == Move::Fly;
        }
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
        if !self.spawned.insert((cx, cz)) || self.list.len() > 220 {
            return;
        }
        let bx = cx * 16;
        let bz = cz * 16;
        let h = hashu(hashu(cx as u32, cz as u32), tg.seed as u32);
        let r = |k: u32| (hashu(h, k) % 10000) as f32 / 10000.0;
        let col = tg.column(bx + 8, bz + 8);
        use crate::terrain::Biome::*;
        use Species::*;
        // (species, chance per chunk, max group size)
        let groups: &[(Species, f32, u32)] = match col.biome {
            Forest => &[(Deer, 0.07, 3), (Boar, 0.04, 2), (Fox, 0.03, 1), (Rabbit, 0.04, 2), (Wolf, 0.02, 3), (Bear, 0.012, 1), (Squirrel, 0.08, 2), (Pig, 0.02, 2), (Butterfly, 0.05, 2), (Bat, 0.03, 2), (Crow, 0.015, 2)],
            Plains => &[(Rabbit, 0.06, 3), (Deer, 0.03, 3), (Fox, 0.02, 1), (Sheep, 0.06, 4), (Cow, 0.05, 3), (Horse, 0.035, 3), (Pig, 0.03, 2), (Butterfly, 0.09, 3), (Crow, 0.02, 2), (Duck, 0.03, 3), (Frog, 0.03, 2)],
            Taiga => &[(Deer, 0.05, 2), (Fox, 0.03, 1), (Rabbit, 0.04, 2), (Wolf, 0.04, 4), (Bear, 0.02, 1), (Squirrel, 0.05, 2)],
            Tundra => &[(Rabbit, 0.05, 2), (Fox, 0.03, 1), (Penguin, 0.04, 4), (Wolf, 0.02, 3), (Bear, 0.012, 1)],
            Desert => &[(Rabbit, 0.03, 1), (Camel, 0.04, 3), (Scorpion, 0.05, 2), (Lizard, 0.06, 2)],
            Mountains => &[(Goat, 0.07, 3), (Crow, 0.02, 2), (Rabbit, 0.02, 1)],
            SnowyPeaks => &[(Goat, 0.04, 2)],
            CrystalGlade => &[(Deer, 0.05, 2), (Rabbit, 0.05, 2), (Butterfly, 0.14, 4)],
            Beach => &[(Crab, 0.09, 3), (Turtle, 0.04, 2), (Fish, 0.05, 3)],
            River => &[(Duck, 0.08, 3), (Frog, 0.07, 3), (Fish, 0.12, 4)],
            Ocean => &[(Fish, 0.12, 5), (Turtle, 0.01, 1)],
            Volcanic => &[(Lizard, 0.03, 1), (Salamander, 0.07, 2), (Crow, 0.02, 2)],
            Deadlands => &[(Crow, 0.08, 3), (Bat, 0.05, 3), (Wolf, 0.015, 2), (Scorpion, 0.02, 1)],
            Aether => &[(Puffkin, 0.12, 3), (Skyray, 0.08, 3), (Butterfly, 0.05, 2)],
            SantaLand => &[(Rabbit, 0.06, 2), (Penguin, 0.06, 4), (Fox, 0.02, 1)],
            Redwood => &[(Deer, 0.06, 3), (Bear, 0.025, 1), (Squirrel, 0.1, 3), (Wolf, 0.02, 3), (Crow, 0.02, 2)],
            PlumGrove => &[(Deer, 0.06, 2), (Rabbit, 0.05, 2), (Fox, 0.03, 1), (Butterfly, 0.08, 3), (Crow, 0.03, 3)],
            WillowSwamp => &[(Frog, 0.12, 4), (Duck, 0.07, 3), (Turtle, 0.04, 2), (Fish, 0.06, 3), (Bat, 0.03, 2)],
            LotusWoods => &[(Frog, 0.08, 3), (Duck, 0.06, 3), (Butterfly, 0.1, 3), (Boar, 0.03, 2), (Turtle, 0.03, 1)],
            GiantFlowers => &[(Butterfly, 0.25, 5), (Rabbit, 0.06, 3), (Sheep, 0.04, 3), (Horse, 0.03, 2)],
            Shrubland => &[(Rabbit, 0.05, 2), (Horse, 0.04, 3), (Lizard, 0.05, 2), (Goat, 0.03, 2), (Crow, 0.02, 2)],
            HotSprings => &[(Deer, 0.05, 2), (Fox, 0.03, 1), (Wolf, 0.03, 3), (Squirrel, 0.05, 2)],
            AutumnMarsh => &[(Duck, 0.08, 3), (Frog, 0.08, 3), (Fox, 0.03, 1), (Crow, 0.04, 3), (Deer, 0.03, 2)],
            TropicalBeach => &[(Crab, 0.14, 4), (Turtle, 0.08, 3), (Fish, 0.06, 3)],
        };
        for (gi, (sp, chance, max)) in groups.iter().enumerate() {
            if r(10 + gi as u32) > *chance {
                continue;
            }
            let tr = traits(*sp);
            let n = 1 + (r(20 + gi as u32) * *max as f32) as u32;
            let ox = bx + 3 + (r(30 + gi as u32) * 10.0) as i32;
            let oz = bz + 3 + (r(40 + gi as u32) * 10.0) as i32;
            for k in 0..n {
                let x = ox + (r(50 + k * 7 + gi as u32) * 5.0) as i32 - 2;
                let z = oz + (r(60 + k * 7 + gi as u32) * 5.0) as i32 - 2;
                let ground = tg.column(x, z).height;
                if ground < 0 {
                    continue; // open sky
                }
                // where does this creature live?
                let pos = match tr.mv {
                    Move::Swim => {
                        // somewhere in the water column
                        if !is_water(w.block(x, ground + 1, z)) {
                            continue;
                        }
                        let mut top = ground + 1;
                        while is_water(w.block(x, top + 1, z)) && top < ground + 40 {
                            top += 1;
                        }
                        let y = ground + 1 + ((top - ground) as f32 * r(65 + k)) as i32;
                        Vec3::new(x as f32 + 0.5, y as f32 + 0.2, z as f32 + 0.5)
                    }
                    Move::Paddle if is_water(w.block(x, ground + 1, z)) && matches!(sp, Duck | Turtle) => {
                        let mut top = ground + 1;
                        while is_water(w.block(x, top + 1, z)) && top < ground + 40 {
                            top += 1;
                        }
                        Vec3::new(x as f32 + 0.5, top as f32 + 0.6, z as f32 + 0.5)
                    }
                    Move::Lava => {
                        // near lava or on the hot rock
                        let Some(y) = ground_at(w, x, z, ground) else { continue };
                        Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5)
                    }
                    _ => {
                        let Some(y) = ground_at(w, x, z, ground) else { continue };
                        let under = w.block(x, y - 1, z);
                        if matches!(under, OAK_LEAVES | BIRCH_LEAVES | PINE_LEAVES | AETHER_LEAVES | DEAD_LEAVES) || is_lava(w.block(x, y, z)) {
                            continue;
                        }
                        // water birds and frogs only next to water
                        if matches!(sp, Duck | Frog) {
                            let near_water = (-4..=4).any(|d| is_water(w.block(x + d, y - 1, z)) || is_water(w.block(x, y - 1, z + d)));
                            if !near_water {
                                continue;
                            }
                        }
                        let up = if tr.mv == Move::Fly { 1.5 + r(66 + k) * 3.0 } else { 0.0 };
                        Vec3::new(x as f32 + 0.5, y as f32 + up, z as f32 + 0.5)
                    }
                };
                let variant = match sp {
                    Deer => {
                        if k == 0 && r(70 + k) < 0.5 {
                            1
                        } else if r(80 + k) < 0.25 {
                            2
                        } else {
                            0
                        }
                    }
                    Rabbit => match col.biome {
                        Tundra => 2,
                        Desert => 3,
                        _ => (r(90 + k) * 2.0) as u8,
                    },
                    Fox => (col.biome == Tundra) as u8,
                    Wolf => match col.biome {
                        Tundra => 1,
                        Deadlands => 2,
                        _ => 0,
                    },
                    Bear => match col.biome {
                        Tundra => 1,
                        Taiga => (r(91 + k) < 0.4) as u8 * 2,
                        _ => 0,
                    },
                    Goat => if col.biome == SnowyPeaks { 0 } else { (r(92 + gi as u32) * 3.0) as u8 },
                    // a herd mostly shares a colour
                    Sheep | Cow | Horse | Camel | Pig => {
                        if r(93 + k) < 0.75 {
                            (r(94 + gi as u32) * 4.0) as u8
                        } else {
                            (r(95 + k) * 4.0) as u8
                        }
                    }
                    Butterfly => (r(96 + k) * 5.0) as u8,
                    Fish => if col.biome == Ocean { 1 + (r(97 + gi as u32) * 3.0) as u8 } else { (r(97 + gi as u32) * 4.0) as u8 },
                    Scorpion | Lizard => (col.biome == Desert) as u8,
                    _ => (r(98 + k) * 3.0) as u8,
                };
                let i = self.add(Kind::Animal(*sp), variant, hashu(h, 100 + k + gi as u32 * 10), pos);
                let night = is_night(tod);
                let asleep = if tr.nocturnal { !night } else { night };
                if asleep && !matches!(tr.mv, Move::Swim) {
                    self.list[i].state = State::Sleep;
                    self.list[i].lie = 1.0;
                    if tr.mv == Move::Fly {
                        // resting birds and bats sit on the ground
                        self.list[i].pos.y = pos.y.floor();
                    }
                } else if tr.mv == Move::Fly {
                    self.list[i].flying = true;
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
            let santa_land = v.biome == crate::terrain::Biome::SantaLand;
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
                let mut seed = hashu(hs.id, k as u32 + 1);
                if santa_land {
                    seed = (seed & !0xFFF) | if hs.style == 4 && k == 0 { SANTA_MARK } else { ELF_MARK };
                } else if xmas_role(seed) != 0 {
                    seed ^= 1;
                }
                let night = sleep_time(tod) && w.get(hs.bed[0], hs.bed[1], hs.bed[2]).map(|b| b == BED_HEAD || b == BED_FOOT).unwrap_or(true);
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
        if inside(v.cx, v.cz) && v.biome != crate::terrain::Biome::SantaLand {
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
                            Kind::Animal(sp) if matches!(traits(sp).temper, Temper::Defensive | Temper::Aggressive) => {
                                e.anger = 1.0;
                                e.state = State::Charge;
                                e.timer = 7.0;
                                e.partner = Some(*by);
                                e.flying = false;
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

            static FROZEN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *FROZEN.get_or_init(|| std::env::var("AETHER_ZOO").is_ok()) {
                continue; // test line-up: hold still for the camera
            }
            // growing up, love, wool, eggs
            e.baby = (e.baby - dt).max(0.0);
            e.love = (e.love - dt).max(0.0);
            e.love_cd = (e.love_cd - dt).max(0.0);
            e.sheared = (e.sheared - dt).max(0.0);
            e.atk_cd = (e.atk_cd - dt).max(0.0);
            if e.kind == Kind::Animal(Species::Hen) && e.baby <= 0.0 {
                e.egg_t -= dt;
                if e.egg_t <= 0.0 {
                    e.egg_t = 300.0 + rr[2] * 300.0;
                    out.push(Out::Drop(e.pos + Vec3::new(0.0, 0.3, 0.0), crate::survival::EGG, 1));
                }
            }
            // carrying a rider: it goes where the rider steers
            if let Some(rid) = e.rider {
                match ctx.players.iter().find(|p| p.0 == rid) {
                    Some(&(_, pp, _)) => {
                        let d = Vec3::new(pp.x - e.pos.x, 0.0, pp.z - e.pos.z);
                        let sp_now = d.length() / dt.max(1e-3);
                        if d.length() > 0.01 {
                            e.yaw += wrap(yaw_of(d) - e.yaw) * (dt * 8.0).min(1.0);
                        }
                        e.pos = pp;
                        e.vel = Vec3::ZERO;
                        e.spd += (sp_now.min(14.0) - e.spd) * (dt * 8.0).min(1.0);
                        e.walk += dt * e.spd * 3.2;
                        e.state = State::Idle;
                        e.fear = 0.0;
                        e.graze = 0.0;
                        e.lie = 0.0;
                        e.sleeping = false;
                        continue;
                    }
                    None => e.rider = None,
                }
            }
            match e.kind {
                // a boat just floats where it was left
                Kind::Animal(Species::Boat) => {
                    e.vel.x *= (-dt * 2.0).exp();
                    e.vel.z *= (-dt * 2.0).exp();
                    e.state = State::Idle;
                }
                Kind::Animal(Species::MagmaWarden) => warden_ai(e, dt, ctx, np, rr, &mut out),
                Kind::Animal(sp) if sp.hostile() => hostile_ai(e, sp, dt, ctx, np, rr, &mut out),
                Kind::Animal(sp) => match traits(sp).mv {
                    Move::Fly => flyer_ai(e, sp, dt, ctx, np, rr),
                    Move::Swim => fish_ai(e, sp, dt, ctx, np, &snapshot, rr),
                    _ => animal_ai(e, sp, dt, ctx, np, &snapshot, rr, &mut caught, &mut out),
                },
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
            // lava burns everything except salamanders
            let fb = ctx.w.block(e.pos.x.floor() as i32, (e.pos.y + 0.2).floor() as i32, e.pos.z.floor() as i32);
            let fireproof = matches!(e.kind, Kind::Animal(Species::Salamander | Species::Cinderling | Species::MagmaWarden));
            if is_lava(fb) && !fireproof && e.dying <= 0.0 {
                e.health = 0.0;
                e.dying = 0.001;
                e.say = None;
                out.push(Out::Poof(e.pos + Vec3::new(0.0, 0.5, 0.0), [1.0, 0.45, 0.1]));
            }
            // flames hurt and scare (they used to walk through fire as if it wasn't there)
            let body = ctx.w.block(e.pos.x.floor() as i32, (e.pos.y + 0.9).floor() as i32, e.pos.z.floor() as i32);
            if (fb == FIRE || body == FIRE) && !fireproof && e.dying <= 0.0 && !e.flying {
                e.health -= 2.5 * dt;
                e.hurt = e.hurt.max(0.2);
                e.sleeping = false;
                e.lie = 0.0;
                e.threat = Vec3::new(e.pos.x.floor() + 0.5, e.pos.y, e.pos.z.floor() + 0.5) - Vec3::new(e.vel.x, 0.0, e.vel.z).normalize_or(Vec3::X) * 0.3;
                if e.state != State::Flee {
                    e.fear = 1.0;
                    e.state = State::Flee;
                    e.timer = 4.0;
                    e.flee_t = e.flee_t.max(4.0);
                    if e.kind == Kind::Villager && e.say.is_none() {
                        e.say(&mut out, "Fire! Fire!");
                    }
                }
                // jump out of the flames straight away, whatever it was doing
                e.pick_escape(ctx.w, rr[0]);
                e.run(params(e.kind).run, 1.0);
                if e.health <= 0.0 {
                    e.dying = 0.001;
                    e.say = None;
                    out.push(Out::Poof(e.pos + Vec3::new(0.0, 0.5, 0.0), [1.0, 0.45, 0.1]));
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
            out.push(Out::Died(e.pos + Vec3::new(0.0, e.height() * 0.4, 0.0), e.kind, e.baby > 0.0));
        }
        self.breed(dt, &mut out);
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

    // ------------------------------------------------------------------ players and animals
    /// what food a species likes (taming, breeding, luring)
    pub fn likes(sp: Species, item: u16) -> bool {
        use crate::survival::*;
        match sp {
            Species::Cow | Species::Sheep | Species::Goat => item == WHEAT_ITEM,
            Species::Horse | Species::Camel => item == WHEAT_ITEM || item == APPLE || item == CARROT,
            Species::Pig | Species::Rabbit => item == CARROT,
            Species::Hen | Species::Duck => item == SEEDS || item == WHEAT_ITEM,
            Species::Wolf | Species::Fox => item == RAW_BEEF || item == RAW_PORK || item == RAW_MUTTON || item == RAW_CHICKEN,
            _ => false,
        }
    }

    /// a player right-clicked a creature holding `item` (host / singleplayer decides)
    pub fn use_item(&mut self, id: u32, by: u32, item: u16, creative: bool) -> Used {
        use crate::survival::*;
        let r = self.rand();
        let Some(e) = self.list.iter_mut().find(|e| e.id == id) else { return Used::Nothing };
        if e.dying > 0.0 {
            return Used::Nothing;
        }
        let Kind::Animal(sp) = e.kind else { return Used::Nothing };
        let top = e.pos + Vec3::new(0.0, e.height(), 0.0);
        if sp == Species::Boat {
            if e.rider.is_some() {
                return Used::Nothing;
            }
            e.tame = 1.0;
            e.saddled = true;
            return Used::Mount;
        }
        if sp.mount() {
            if creative && e.baby <= 0.0 && item != SADDLE {
                // creative: every horse is ready to ride
                e.tame = 1.0;
                e.saddled = true;
            }
            if e.tame < 1.0 && Ents::likes(sp, item) {
                e.tame += 0.25 + r * 0.2;
                e.fear = 0.0;
                e.state = State::Idle;
                if e.tame >= 1.0 {
                    e.tame = 1.0;
                    self.out.push(Out::Hearts(top));
                    self.out.push(Out::Say { id: u32::MAX, text: format!("The {} trusts you now", sp.name()) });
                } else {
                    self.out.push(Out::Poof(top, [0.85, 0.75, 0.6]));
                }
                return Used::Consumed;
            }
            if e.tame >= 1.0 && item == SADDLE && !e.saddled && e.baby <= 0.0 {
                e.saddled = true;
                return Used::Consumed;
            }
            if e.tame >= 1.0 && e.saddled && e.rider.is_none() && !(Ents::likes(sp, item) && e.love <= 0.0 && e.love_cd <= 0.0) {
                e.rider = Some(by);
                e.state = State::Idle;
                return Used::Mount;
            }
            if e.tame < 1.0 && item == SADDLE {
                return Used::Message("It is too wild for a saddle - feed it first");
            }
            if e.tame < 1.0 {
                return Used::Message("It is too wild to ride - feed it to tame it");
            }
            if !e.saddled && !Ents::likes(sp, item) {
                return Used::Message("It needs a saddle");
            }
        }
        if sp == Species::Sheep && item == SHEARS && e.sheared <= 0.0 && e.baby <= 0.0 {
            e.sheared = 420.0 + r * 240.0;
            let n = 1 + (r * 2.9) as u16;
            self.out.push(Out::Drop(e.pos + Vec3::new(0.0, 0.8, 0.0), crate::blocks::WOOL_BLOCK as u16, n));
            return Used::Tool;
        }
        if Ents::likes(sp, item) && e.baby <= 0.0 && e.love <= 0.0 && e.love_cd <= 0.0 && (!sp.mount() || e.tame >= 1.0) {
            e.love = 30.0;
            e.fear = 0.0;
            e.state = State::Idle;
            self.out.push(Out::Hearts(top));
            return Used::Consumed;
        }
        if Ents::likes(sp, item) && e.baby > 0.0 {
            // feeding the young makes them grow faster
            e.baby = (e.baby - GROW_TIME * 0.1).max(0.0);
            self.out.push(Out::Hearts(top));
            return Used::Consumed;
        }
        Used::Nothing
    }

    pub fn set_rider(&mut self, id: u32, rider: Option<u32>) {
        if let Some(e) = self.list.iter_mut().find(|e| e.id == id) {
            e.rider = rider;
        }
    }

    /// two animals in love find each other and have a young one
    fn breed(&mut self, dt: f32, out: &mut Vec<Out>) {
        let lovers: Vec<(usize, Kind, Vec3)> = self.list.iter().enumerate().filter(|(_, e)| e.love > 0.0 && e.dying <= 0.0).map(|(i, e)| (i, e.kind, e.pos)).collect();
        let mut born: Vec<(Kind, u8, Vec3, f32)> = Vec::new();
        let mut done: Vec<usize> = Vec::new();
        for (i, k, p) in &lovers {
            if done.contains(i) {
                continue;
            }
            let mate = lovers.iter().filter(|(j, k2, _)| j != i && k2 == k && !done.contains(j)).min_by(|a, b| (a.2 - *p).length().total_cmp(&(b.2 - *p).length()));
            let Some(&(j, _, q)) = mate else { continue };
            let d = (q - *p).length();
            if d > 10.0 {
                continue;
            }
            if d < 1.6 {
                done.push(*i);
                done.push(j);
                born.push((*k, self.list[*i].variant & 31, (*p + q) * 0.5, self.list[*i].tame.max(self.list[j].tame)));
            } else {
                // walk towards each other
                for (a, t) in [(*i, q), (j, *p)] {
                    let e = &mut self.list[a];
                    e.state = State::Wander;
                    e.target = Some(t);
                    e.timer = 1.0;
                    let _ = dt;
                }
            }
        }
        for i in done {
            let e = &mut self.list[i];
            e.love = 0.0;
            e.love_cd = 300.0;
        }
        for (k, v, p, tame) in born {
            let seed = (self.rand() * 1.0e6) as u32;
            let i = self.add(k, v, seed, p);
            self.list[i].baby = GROW_TIME;
            self.list[i].tame = tame;
            out.push(Out::Hearts(p + Vec3::new(0.0, 1.0, 0.0)));
        }
    }

    /// put a monster in the world (host spawner)
    pub fn spawn_monster(&mut self, sp: Species, variant: u8, pos: Vec3) {
        let seed = (self.rand() * 1.0e6) as u32;
        let i = self.add(Kind::Animal(sp), variant, seed, pos);
        self.list[i].state = State::Wander;
    }

    pub fn monsters_near(&self, p: Vec3, r: f32) -> usize {
        self.list.iter().filter(|e| matches!(e.kind, Kind::Animal(sp) if sp.hostile()) && (e.pos - p).length() < r).count()
    }

    /// monsters far from every player disappear; husks crumble in the sun
    pub fn monster_cleanup(&mut self, players: &[Vec3], day: bool, w: &World) -> Vec<Vec3> {
        let mut gone = Vec::new();
        for e in self.list.iter_mut() {
            let Kind::Animal(sp) = e.kind else { continue };
            if !sp.hostile() || e.dying > 0.0 {
                continue;
            }
            let near = players.iter().map(|p| (*p - e.pos).length()).fold(f32::MAX, f32::min);
            if near > 72.0 {
                e.dying = 0.9; // silently removed
                continue;
            }
            // a husk born outside the barrens falls apart in daylight under the open sky
            if sp == Species::Deadwood && e.variant == 0 && day {
                let top = (e.pos.y + 2.2).floor() as i32;
                let open = (top..top + 40).all(|y| !crate::blocks::def(w.block(e.pos.x.floor() as i32, y, e.pos.z.floor() as i32)).opaque);
                if open && self_rand(e.seed, e.walk) < 0.01 {
                    e.health = 0.0;
                    e.dying = 0.001;
                    gone.push(e.pos);
                }
            }
        }
        gone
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
            let fl2 = if e.saddled { 1 } else { 0 } | if e.sheared > 0.0 { 2 } else { 0 } | if e.love > 0.0 { 4 } else { 0 } | if e.tame >= 1.0 { 8 } else { 0 } | if e.rider.is_some() { 16 } else { 0 } | if e.state == State::Charge { 32 } else { 0 };
            w.u8(fl2).u8((e.baby / GROW_TIME * 255.0).clamp(0.0, 255.0) as u8);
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
            let fl2 = r.u8()?;
            let growth = r.u8()? as f32 / 255.0 * GROW_TIME;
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
            e.saddled = fl2 & 1 != 0;
            e.sheared = if fl2 & 2 != 0 { 1.0 } else { 0.0 };
            e.love = if fl2 & 4 != 0 { 1.0 } else { 0.0 };
            e.tame = if fl2 & 8 != 0 { 1.0 } else { 0.0 };
            e.rider = if fl2 & 16 != 0 { Some(u32::MAX) } else { None };
            if fl2 & 32 != 0 {
                e.state = State::Charge;
            } else if e.state == State::Charge {
                e.state = State::Idle;
            }
            e.baby = growth;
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

/// the villager's bed is still there (not burnt or broken)
pub fn bed_ok(w: &World, h: &Home) -> bool {
    let (x, y, z) = (h.bed.x.floor() as i32, h.bed.y.floor() as i32, h.bed.z.floor() as i32);
    [(x, z), (x + 1, z), (x - 1, z)].iter().any(|&(x, z)| matches!(w.get(x, y, z), Some(BED_HEAD) | Some(BED_FOOT) | None))
}

#[allow(clippy::too_many_arguments)]
fn nearest_prey<'a>(e: &Ent, prey: &[Species], others: &'a [(u32, Kind, Vec3, f32, State, bool)], range: f32) -> Option<&'a (u32, Kind, Vec3, f32, State, bool)> {
    others
        .iter()
        .filter(|o| matches!(o.1, Kind::Animal(s) if prey.contains(&s)) && o.0 != e.id && (o.2 - e.pos).length() < range)
        .min_by(|a, b| (a.2 - e.pos).length().total_cmp(&(b.2 - e.pos).length()))
}

/// a water cell near `from` (for ducks, turtles, drinking)
fn water_near(w: &World, from: Vec3, a0: f32, swim_in: bool) -> Option<Vec3> {
    for k in 0..8 {
        let a = k as f32 / 8.0 * std::f32::consts::TAU + a0;
        for dist in [3.0f32, 6.0, 9.0] {
            let q = from + Vec3::new(a.cos() * dist, 0.0, a.sin() * dist);
            let (qx, qz) = (q.x.floor() as i32, q.z.floor() as i32);
            let qy = from.y.floor() as i32;
            for y in [qy, qy - 1] {
                if is_water(w.block(qx, y, qz)) {
                    return Some(if swim_in { Vec3::new(qx as f32 + 0.5, y as f32 + 0.5, qz as f32 + 0.5) } else { from + (q - from) * ((dist - 1.2) / dist) });
                }
            }
        }
    }
    None
}

fn animal_ai(e: &mut Ent, sp: Species, dt: f32, ctx: &Ctx, np: Option<(u32, Vec3, Vec3, f32)>, others: &[(u32, Kind, Vec3, f32, State, bool)], rr: [f32; 4], caught: &mut Vec<u32>, out: &mut Vec<Out>) {
    let p = params(e.kind);
    let tr = traits(sp);
    let w = ctx.w;
    let swimmer = tr.mv == Move::Paddle || tr.mv == Move::Lava;
    // ---- players
    if let Some((pid, pp, pv, d)) = np {
        let speed = Vec3::new(pv.x, 0.0, pv.z).length();
        let scared = e.tame < 1.0 && match tr.temper {
            Temper::Skittish => d < p.fear_r,
            // calm animals only mind someone running at them (walking is 4.6, sprinting 7.2)
            Temper::Calm => d < p.fear_r && speed > 6.0,
            _ => false,
        };
        if scared {
            let k = (1.0 - d / p.fear_r.max(0.1)) * (0.5 + speed * 0.35) * p.fear_k;
            e.fear = (e.fear + dt * k).min(1.0);
            e.threat = pp;
        }
        // bears and scorpions don't like company
        if tr.temper == Temper::Aggressive && e.state != State::Sleep && e.state != State::Charge {
            let reach = if sp == Species::Bear { 3.2 } else { 1.8 };
            if d < reach {
                e.state = State::Charge;
                e.partner = Some(pid);
                e.anger = 1.0;
                e.timer = if sp == Species::Bear { 5.0 } else { 2.5 };
            }
        }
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
        if *ok == e.kind && *ost == State::Flee && *of > 0.6 && d < 10.0 && tr.herd && tr.temper != Temper::Defensive {
            e.fear = e.fear.max(0.65);
            // run from the same danger as the rest of the herd (the nearest player), not from
            // each other: that only made them run in circles
            match np {
                Some((_, pp, _, pd)) if pd < 32.0 => e.threat = pp,
                _ => {
                    if e.state != State::Flee {
                        e.threat = e.pos * 2.0 - *op;
                    }
                }
            }
        }
        if let Kind::Animal(os) = ok {
            if *ost != State::Sleep && d < 9.0 && traits(*os).prey.contains(&sp) {
                e.fear = (e.fear + dt * 2.0).min(1.0);
                e.threat = *op;
            }
        }
    }
    e.fear = (e.fear - dt * 0.12).max(0.0);

    let night = is_night(ctx.tod);
    let want_sleep = if tr.nocturnal { ctx.tod > 0.18 && ctx.tod < 0.32 } else { night };
    let below = w.block(e.pos.x.floor() as i32, e.pos.y.floor() as i32 - 1, e.pos.z.floor() as i32);
    let grass_under = matches!(below, GRASS | SNOW_GRASS | CRYSTAL_GRASS | DEAD_GRASS);
    let in_water = is_water(w.block(e.pos.x.floor() as i32, (e.pos.y + 0.3).floor() as i32, e.pos.z.floor() as i32));

    // ---- a player holding wheat: farm animals come over
    let lure = if tr.tempt && e.state != State::Flee && e.state != State::Charge && e.fear < 0.3 {
        ctx.lure.iter().filter(|l| (**l - e.pos).length() < 10.0).min_by(|a, b| (**a - e.pos).length().total_cmp(&(**b - e.pos).length())).copied()
    } else {
        None
    };
    if let Some(l) = lure {
        if e.state == State::Sleep {
            e.lie = 0.0;
        }
        let d = Vec3::new(l.x - e.pos.x, 0.0, l.z - e.pos.z);
        e.state = State::Wander;
        e.target = Some(if d.length() > 2.0 { l - d.normalize_or_zero() * 1.8 } else { e.pos });
        e.timer = 1.0;
        let want = wrap(yaw_of(d) - e.yaw);
        e.head_yaw += (want.clamp(-0.9, 0.9) - e.head_yaw) * (dt * 4.0).min(1.0);
    }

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
            // keep running away from the player who scared them while they are around
            if let Some((_, pp, _, pd)) = np {
                // (only if it is the player they are running from, not a fox)
                if pd < p.fear_r * 2.5 && tr.temper != Temper::Defensive && (e.threat - pp).length() < 8.0 {
                    e.threat = pp;
                }
            }
            e.flee_t -= dt;
            if e.flee_t <= 0.0 || e.stuck > 0.4 {
                e.flee_t = 0.45;
                e.pick_escape(w, rr[3]);
            }
            // ducks, frogs and turtles escape into the water
            if swimmer && sp != Species::Bear && rr[0] < 0.02 {
                if let Some(t) = water_near(w, e.pos, rr[1] * 6.3, true) {
                    e.flee_dir = Vec3::new(t.x - e.pos.x, 0.0, t.z - e.pos.z).normalize_or(e.flee_dir);
                }
            }
            e.run(p.run, dt);
            e.graze = 0.0;
            if sp.hops() && e.on_ground && rr[1] < dt * 3.0 {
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
                e.steer(w, t, p.run, dt, !swimmer);
                let reach = (p.hw + 0.9).max(1.2);
                if (t - e.pos).length() < reach && e.anger > 0.5 {
                    // ram / bite / sting
                    let dir = Vec3::new(t.x - e.pos.x, 0.0, t.z - e.pos.z).normalize_or(Vec3::X);
                    let force = match sp {
                        Species::Scorpion => 2.0,
                        Species::Wolf => 4.0,
                        Species::Bear => 8.0,
                        _ => 7.0,
                    };
                    out.push(Out::Push { by: e.partner.unwrap_or(0), vel: dir * force + Vec3::new(0.0, force * 0.6, 0.0), dmg: tr.hit.0, why: tr.hit.1 });
                    e.anger -= if tr.temper == Temper::Aggressive { 1.0 } else { 0.6 };
                    e.vel = -e.vel * 0.5 + Vec3::new(0.0, 4.0, 0.0);
                }
            }
            e.expr = expr::ANGRY;
            if e.timer <= 0.0 || e.anger <= 0.0 {
                e.state = State::Idle;
                e.timer = 3.0;
                // the aggressive ones back off for a while after an attack
                if tr.temper == Temper::Aggressive {
                    e.target = Some(e.pos + (e.pos - tgt.unwrap_or(e.pos)).normalize_or_zero() * 6.0);
                    e.state = State::Wander;
                    e.timer = 4.0;
                }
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
                    let flat = Vec3::new(o.2.x - e.pos.x, 0.0, o.2.z - e.pos.z).length();
                    e.steer(w, o.2, p.run * 0.95, dt, !swimmer);
                    if sp.hops() && e.on_ground && rr[1] < dt * 4.0 {
                        e.vel.y = 5.0;
                    }
                    if flat < 0.9 && (o.2.y - e.pos.y).abs() < 1.8 {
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
                let near = e.steer(w, t, p.walk, dt, !swimmer);
                if sp.hops() && e.on_ground && e.spd > 0.4 && rr[1] < dt * 2.5 {
                    e.vel.y = if sp == Species::Frog { 5.0 } else { 4.2 };
                }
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
                if want_sleep && !in_water {
                    e.state = State::Sleep;
                } else if !tr.prey.is_empty() && rr[0] < 0.4 {
                    if let Some(o) = nearest_prey(e, tr.prey, others, 16.0) {
                        e.state = State::Chase;
                        e.partner = Some(o.0);
                        e.timer = 8.0;
                    }
                }
                if e.state == State::Idle {
                    let roll = rr[1];
                    // the herd sticks together
                    let mut herd_c = None;
                    if tr.herd {
                        let (mut c, mut n) = (Vec3::ZERO, 0);
                        for o in others.iter().filter(|o| o.1 == e.kind && o.0 != e.id && (o.2 - e.pos).length() < 18.0) {
                            c += o.2;
                            n += 1;
                        }
                        if n > 0 && (c / n as f32 - e.pos).length() > 6.0 {
                            herd_c = Some(c / n as f32);
                        }
                    }
                    let water_lover = matches!(sp, Species::Duck | Species::Turtle | Species::Penguin | Species::Frog);
                    if let Some(c) = herd_c {
                        let a = rr[2] * std::f32::consts::TAU;
                        e.target = Some(c + Vec3::new(a.cos(), 0.0, a.sin()) * 3.0);
                        e.state = State::Wander;
                        e.timer = 10.0;
                    } else if water_lover && roll < 0.35 {
                        if let Some(t) = water_near(w, e.pos, rr[3] * 6.3, true) {
                            e.target = Some(t);
                            e.state = State::Wander;
                            e.timer = 8.0;
                        } else {
                            e.timer = 1.0;
                        }
                    } else if roll < 0.45 && (grass_under || !tr.grazer) && !in_water {
                        e.state = State::Graze;
                        e.timer = 3.0 + rr[2] * 5.0;
                        // grazers really eat: tall grass and flowers disappear, the turf gets worn
                        if tr.grazer && rr[3] < 0.35 {
                            let c = [e.pos.x.floor() as i32, e.pos.y.floor() as i32, e.pos.z.floor() as i32];
                            let here = w.block(c[0], c[1], c[2]);
                            if matches!(here, TALL_GRASS | WITHERED_GRASS | FLOWER_RED | FLOWER_YELLOW | WHEAT) {
                                out.push(Out::SetBlock(c, AIR));
                            } else if matches!(sp, Species::Pig | Species::Sheep) && below == GRASS && rr[0] < 0.25 {
                                out.push(Out::SetBlock([c[0], c[1] - 1, c[2]], DIRT));
                            }
                        }
                    } else if roll < 0.55 && !swimmer {
                        if let Some(t) = water_near(w, e.pos, rr[3], false) {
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
    if e.state == State::Idle && e.timer > 0.9 && e.timer < 1.0 && !in_water {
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
    } else if lure.is_some() {
        expr::HAPPY
    } else {
        expr::NEUTRAL
    };
}

/// highest solid block under a point (searching down a little)
fn self_rand(seed: u32, t: f32) -> f32 {
    (hashu(seed, (t * 1000.0) as u32) % 10000) as f32 / 10000.0
}

/// the Magma Warden guards its chamber: slams up close, throws fire from afar, pounds the ground
/// and calls cinderlings; it gets angrier when half its strength is gone
fn warden_ai(e: &mut Ent, dt: f32, ctx: &Ctx, np: Option<(u32, Vec3, Vec3, f32)>, rr: [f32; 4], out: &mut Vec<Out>) {
    let p = params(e.kind);
    let w = ctx.w;
    let home = *e.target.get_or_insert(e.pos);
    let rage = if e.health < max_health(e.kind) * 0.5 { 1.6 } else { 1.0 };
    e.egg_t -= dt * rage; // fire
    e.love_cd -= dt * rage; // summons
    e.timer -= dt * rage; // quake
    let target = np.filter(|n| ctx.hostile && n.3 < 26.0 && (n.1 - home).length() < 30.0);
    let Some((pid, pp, _, d)) = target else {
        // nobody around: walk back to the middle of the chamber and wait
        if (e.pos - home).length() > 2.0 {
            e.steer(w, home, p.walk, dt, false);
        } else {
            e.vel.x *= 0.8;
            e.vel.z *= 0.8;
            e.state = State::Idle;
        }
        e.expr = expr::NEUTRAL;
        return;
    };
    e.state = State::Charge;
    e.partner = Some(pid);
    e.expr = expr::ANGRY;
    let want = wrap(yaw_of(pp - e.pos) - e.yaw);
    e.head_yaw += (want.clamp(-0.8, 0.8) - e.head_yaw) * (dt * 5.0).min(1.0);
    if (e.pos - home).length() < 16.0 && d > 2.6 {
        e.steer(w, pp, p.run * if rage > 1.0 { 1.25 } else { 1.0 }, dt, false);
    } else {
        e.vel.x *= 0.8;
        e.vel.z *= 0.8;
        if d > 0.5 {
            e.yaw += wrap(yaw_of(pp - e.pos) - e.yaw) * (dt * 4.0).min(1.0);
        }
    }
    let dir = Vec3::new(pp.x - e.pos.x, 0.0, pp.z - e.pos.z).normalize_or(Vec3::X);
    // slam
    if d < 3.4 && (pp.y - e.pos.y).abs() < 3.0 && e.atk_cd <= 0.0 {
        e.atk_cd = 1.6 / rage;
        e.wave = 1.0;
        out.push(Out::Push { by: pid, vel: dir * 9.0 + Vec3::new(0.0, 6.0, 0.0), dmg: 7.0, why: "was crushed by the Magma Warden" });
    }
    // ground pound
    if d < 8.0 && e.timer <= 0.0 && e.on_ground {
        e.timer = 9.0 + rr[0] * 4.0;
        e.vel.y = 7.0;
        out.push(Out::Quake(e.pos, 7.0, 4.0));
    }
    // fire from afar
    if d > 4.0 && e.egg_t <= 0.0 {
        e.egg_t = 3.5 + rr[1] * 2.5;
        let from = e.pos + Vec3::new(0.0, 4.2, 0.0) + dir * 1.2;
        let to = pp + Vec3::new(0.0, 0.9, 0.0);
        let flat = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
        let t = (flat.length() / 16.0).max(0.35);
        // a lob that lands on the target with gravity 12
        let vel = flat / t + Vec3::new(0.0, (to.y - from.y) / t + 6.0 * t, 0.0);
        out.push(Out::Fireball(from, vel));
        e.wave = 0.6;
    }
    // call for help
    if e.love_cd <= 0.0 {
        e.love_cd = 18.0 + rr[2] * 8.0;
        for k in 0..2 {
            let a = rr[3] * std::f32::consts::TAU + k as f32 * 3.0;
            out.push(Out::Summon(Kind::Animal(Species::Cinderling), e.pos + Vec3::new(a.cos() * 3.0, 0.5, a.sin() * 3.0)));
        }
    }
}

/// monsters: hunt the nearest player in survival, wander otherwise
fn hostile_ai(e: &mut Ent, sp: Species, dt: f32, ctx: &Ctx, np: Option<(u32, Vec3, Vec3, f32)>, rr: [f32; 4], out: &mut Vec<Out>) {
    let p = params(e.kind);
    let tr = traits(sp);
    let w = ctx.w;
    let sense = match sp {
        Species::Crawler => 18.0,
        Species::Cinderling => 16.0,
        _ => 22.0,
    };
    let target = np.filter(|n| ctx.hostile && n.3 < sense);
    if let Some((pid, pp, _, d)) = target {
        e.state = State::Charge;
        e.partner = Some(pid);
        let want = wrap(yaw_of(pp - e.pos) - e.yaw);
        e.head_yaw += (want.clamp(-0.9, 0.9) - e.head_yaw) * (dt * 6.0).min(1.0);
        let speed = if d < 6.0 { p.run } else { p.run * 0.8 };
        e.steer(w, pp, speed, dt, false);
        // crawlers climb walls when something is in the way
        if sp == Species::Crawler && e.stuck > 0.2 {
            e.vel.y = e.vel.y.max(4.0);
        }
        // cinderlings hop around
        if sp == Species::Cinderling && e.on_ground && rr[1] < dt * 2.0 {
            e.vel.y = 6.0;
        }
        let reach = p.hw * e.size() + 1.0;
        let dy = (pp.y - e.pos.y).abs();
        if d < reach && dy < 2.2 && e.atk_cd <= 0.0 {
            e.atk_cd = if sp == Species::Cinderling { 0.8 } else { 1.1 };
            let dir = Vec3::new(pp.x - e.pos.x, 0.0, pp.z - e.pos.z).normalize_or(Vec3::X);
            out.push(Out::Push { by: pid, vel: dir * 5.0 + Vec3::new(0.0, 3.5, 0.0), dmg: tr.hit.0, why: tr.hit.1 });
            if sp == Species::Crawler {
                e.vel.y = 4.0; // pounce back
            }
        }
        e.expr = expr::ANGRY;
    } else {
        if e.state == State::Charge {
            e.state = State::Idle;
            e.timer = 1.0;
        }
        e.timer -= dt;
        if e.timer <= 0.0 {
            e.timer = 3.0 + rr[0] * 5.0;
            if rr[1] < 0.6 {
                let a = rr[2] * std::f32::consts::TAU;
                e.target = Some(e.pos + Vec3::new(a.sin(), 0.0, -a.cos()) * (3.0 + rr[3] * 6.0));
                e.state = State::Wander;
            } else {
                e.target = None;
                e.state = State::Idle;
            }
        }
        match (e.state, e.target) {
            (State::Wander, Some(t)) => {
                if e.steer(w, t, p.walk, dt, true) {
                    e.state = State::Idle;
                }
            }
            _ => {
                e.vel.x *= (-dt * 6.0).exp();
                e.vel.z *= (-dt * 6.0).exp();
            }
        }
        e.head_yaw *= 1.0 - (dt * 2.0).min(1.0);
    }
}

fn floor_below(w: &World, p: Vec3) -> f32 {
    let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
    let mut y = p.y.floor() as i32;
    for _ in 0..30 {
        let b = w.block(x, y, z);
        if def(b).solid || is_water(b) || is_lava(b) {
            return y as f32 + 1.0;
        }
        y -= 1;
    }
    p.y - 30.0
}

/// butterflies, crows and bats
fn flyer_ai(e: &mut Ent, sp: Species, dt: f32, ctx: &Ctx, np: Option<(u32, Vec3, Vec3, f32)>, rr: [f32; 4]) {
    let p = params(e.kind);
    let tr = traits(sp);
    let w = ctx.w;
    let night = is_night(ctx.tod);
    let active = if tr.nocturnal { night || ctx.tod > 0.47 } else { !night && !(sp == Species::Butterfly && ctx.rain > 0.5) };
    if let Some((_, pp, pv, d)) = np {
        let speed = Vec3::new(pv.x, 0.0, pv.z).length();
        if d < p.fear_r && (e.state != State::Sleep || d < 1.5 || speed > 3.0) {
            e.fear = 1.0;
            e.threat = pp;
        }
    }
    e.fear = (e.fear - dt * 0.35).max(0.0);
    e.timer -= dt;
    let gy = floor_below(w, e.pos);
    if e.fear > 0.5 && e.state != State::Flee {
        // take off and get away, upwards
        let away = Vec3::new(e.pos.x - e.threat.x, 0.0, e.pos.z - e.threat.z).normalize_or(Vec3::X);
        e.flying = true;
        e.lie = 0.0;
        e.graze = 0.0;
        e.state = State::Flee;
        e.target = Some(e.pos + away * 10.0 + Vec3::new(0.0, 5.0 + rr[0] * 4.0, 0.0));
        e.timer = 2.5;
        e.vel.y = e.vel.y.max(3.0);
    }
    if !e.flying {
        // resting or pecking on the ground
        e.vel.x *= 0.8;
        e.vel.z *= 0.8;
        if !active && e.fear < 0.5 {
            e.state = State::Sleep;
            e.lie = (e.lie + dt).min(1.0);
        } else if e.state == State::Graze && e.timer > 0.0 {
            e.graze = 0.5 + 0.5 * (ctx.time as f32 * 6.0 + e.seed as f32).sin().abs();
            if sp == Species::Crow && rr[0] < dt * 0.8 {
                // a few hops while pecking
                let a = rr[1] * std::f32::consts::TAU;
                e.vel = Vec3::new(a.cos() * 1.2, 3.0, a.sin() * 1.2);
            }
        } else {
            e.flying = true;
            e.state = State::Wander;
            e.target = None;
            e.lie = 0.0;
            e.graze = 0.0;
            e.vel.y = 2.5;
        }
    } else {
        let need = e.target.map(|t| (t - e.pos).length() < 0.6).unwrap_or(true) || e.timer <= 0.0;
        if !active && e.fear < 0.5 && e.state != State::Drink {
            // time to rest: come down
            e.state = State::Drink;
            e.target = Some(Vec3::new(e.pos.x, gy + 0.05, e.pos.z));
            e.timer = 8.0;
        } else if need && e.state != State::Drink {
            e.state = State::Wander;
            let a = rr[0] * std::f32::consts::TAU;
            match sp {
                Species::Butterfly => {
                    // flowers attract butterflies
                    let mut t = None;
                    for k in 0..6 {
                        let aa = a + k as f32;
                        let q = e.pos + Vec3::new(aa.cos(), 0.0, aa.sin()) * (1.0 + k as f32 * 0.7);
                        let (qx, qz) = (q.x.floor() as i32, q.z.floor() as i32);
                        let qg = floor_below(w, Vec3::new(q.x, e.pos.y + 2.0, q.z)) as i32;
                        if matches!(w.block(qx, qg, qz), FLOWER_RED | FLOWER_YELLOW) {
                            t = Some(Vec3::new(qx as f32 + 0.5, qg as f32 + 0.75, qz as f32 + 0.5));
                            break;
                        }
                    }
                    match t {
                        Some(f) if rr[1] < 0.5 => {
                            e.state = State::Drink; // settle on the flower
                            e.target = Some(f);
                        }
                        _ => {
                            let r = 1.5 + rr[1] * 3.5;
                            e.target = Some(Vec3::new(e.pos.x + a.cos() * r, gy + 0.8 + rr[2] * 2.2, e.pos.z + a.sin() * r));
                        }
                    }
                    e.timer = 2.0 + rr[3] * 2.0;
                }
                Species::Crow => {
                    if rr[1] < 0.2 {
                        e.state = State::Drink; // land somewhere
                        let r = 4.0 + rr[2] * 8.0;
                        let q = e.pos + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
                        e.target = Some(Vec3::new(q.x, floor_below(w, Vec3::new(q.x, e.pos.y + 4.0, q.z)) + 0.05, q.z));
                    } else {
                        let r = 6.0 + rr[2] * 10.0;
                        e.target = Some(Vec3::new(e.pos.x + a.cos() * r, gy + 4.0 + rr[3] * 7.0, e.pos.z + a.sin() * r));
                    }
                    e.timer = 6.0;
                }
                _ => {
                    // bats: quick erratic turns
                    let r = 2.0 + rr[1] * 4.0;
                    e.target = Some(Vec3::new(e.pos.x + a.cos() * r, gy + 1.5 + rr[2] * 4.0, e.pos.z + a.sin() * r));
                    e.timer = 0.5 + rr[3] * 0.8;
                }
            }
        }
        if let Some(t) = e.target {
            let d = t - e.pos;
            let dist = d.length();
            let speed = if e.state == State::Flee { p.run } else { p.walk };
            let dir = if dist > 0.01 { d / dist } else { Vec3::ZERO };
            let k = (dt * if sp == Species::Bat { 6.0 } else { 3.0 }).min(1.0);
            let mut want = dir * speed.min(dist * 2.0 + 0.3);
            // butterflies flutter
            if sp == Species::Butterfly {
                want.y += (ctx.time as f32 * 9.0 + e.seed as f32).sin() * 0.8;
            }
            e.vel += (want - e.vel) * k;
            // landed?
            if e.state == State::Drink && (dist < 0.35 || (e.on_ground && dist < 1.5)) {
                e.flying = false;
                e.vel = Vec3::ZERO;
                e.state = State::Graze;
                e.timer = if active { 2.0 + rr[1] * 5.0 } else { 999.0 };
            }
            if e.state == State::Flee && e.timer <= 0.0 {
                e.state = State::Wander;
                e.target = None;
            }
        }
        // don't wander off into the sky
        if e.pos.y > gy + 16.0 {
            e.vel.y -= 4.0 * dt;
        }
    }
    e.expr = if e.state == State::Sleep && e.lie > 0.6 {
        expr::SLEEP
    } else if e.state == State::Flee {
        expr::SCARED
    } else {
        expr::NEUTRAL
    };
}

/// fish: swim in schools, dart away from swimmers and bears, flop on dry land
fn fish_ai(e: &mut Ent, sp: Species, dt: f32, ctx: &Ctx, np: Option<(u32, Vec3, Vec3, f32)>, others: &[(u32, Kind, Vec3, f32, State, bool)], rr: [f32; 4]) {
    let p = params(e.kind);
    let w = ctx.w;
    let here = |q: Vec3| is_water(w.block(q.x.floor() as i32, q.y.floor() as i32, q.z.floor() as i32));
    if !here(e.pos + Vec3::new(0.0, 0.1, 0.0)) {
        // out of the water: flop around, maybe back in
        e.flying = false;
        if e.on_ground && rr[0] < dt * 3.0 {
            let a = rr[1] * std::f32::consts::TAU;
            e.vel = Vec3::new(a.cos() * 1.6, 4.0, a.sin() * 1.6);
        }
        e.expr = expr::SCARED;
        return;
    }
    if let Some((_, pp, _, d)) = np {
        if d < p.fear_r {
            e.fear = 1.0;
            e.threat = pp;
        }
    }
    for o in others {
        if let Kind::Animal(os) = o.1 {
            if traits(os).prey.contains(&sp) && (o.2 - e.pos).length() < 5.0 {
                e.fear = 1.0;
                e.threat = o.2;
            }
        }
    }
    e.fear = (e.fear - dt * 0.4).max(0.0);
    e.timer -= dt;
    let fleeing = e.fear > 0.5;
    let need = e.target.map(|t| (t - e.pos).length() < 0.6 || !here(t)).unwrap_or(true) || e.timer <= 0.0;
    if need || (fleeing && e.state != State::Flee) {
        e.state = if fleeing { State::Flee } else { State::Wander };
        // school: drift towards the others
        let (mut c, mut n) = (Vec3::ZERO, 0);
        for o in others.iter().filter(|o| o.1 == e.kind && o.0 != e.id && (o.2 - e.pos).length() < 8.0) {
            c += o.2;
            n += 1;
        }
        let mut pick = None;
        for k in 0..10 {
            let a = rr[0] * std::f32::consts::TAU + k as f32 * 0.7;
            let r = 2.0 + rr[1] * 4.0;
            let mut q = e.pos + Vec3::new(a.cos() * r, (rr[2] - 0.5) * 2.0, a.sin() * r);
            if fleeing {
                q = e.pos + (e.pos - e.threat).normalize_or(Vec3::X) * 5.0 + Vec3::new(a.cos(), -0.5, a.sin()) * 1.5;
            } else if n > 0 {
                q = (q + c / n as f32) * 0.5;
            }
            if here(q) && here(q + Vec3::new(0.0, 0.5, 0.0)) {
                pick = Some(q);
                break;
            }
        }
        e.target = pick;
        e.timer = if fleeing { 1.0 } else { 2.0 + rr[3] * 3.0 };
    }
    if let Some(t) = e.target {
        let d = t - e.pos;
        let dist = d.length().max(0.01);
        let speed = if fleeing { p.run } else { p.walk };
        let want = d / dist * speed.min(dist * 2.0 + 0.2);
        e.vel += (want - e.vel) * (dt * 4.0).min(1.0);
    } else {
        e.vel *= 0.9;
    }
    e.expr = if fleeing { expr::SCARED } else { expr::NEUTRAL };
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
                // the bed is gone (burnt, broken): get up
                if !night || e.fear > 0.5 || !bed_ok(w, &home) {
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
                if night && bed_ok(w, &home) {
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
                    let friend = others.iter().filter(|o| o.1 == Kind::Villager && o.0 != e.id && !o.5 && matches!(o.4, State::Idle | State::Wander) && (o.2 - e.pos).length() < 14.0).min_by(|a, b| (a.2 - e.pos).length().total_cmp(&(b.2 - e.pos).length()));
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
            Kind::Animal(sp) => sp.name(),
        };
        *m.entry(k).or_insert(0) += 1;
    }
    m
}

/// hit points of each kind of creature
pub fn max_health(k: Kind) -> f32 {
    use Species::*;
    match k {
        Kind::Villager => 20.0,
        Kind::Animal(sp) => match sp {
            Deer => 10.0,
            Boar => 12.0,
            Fox => 8.0,
            Rabbit => 3.0,
            Hen => 4.0,
            Sheep => 8.0,
            Cow => 10.0,
            Pig => 10.0,
            Horse => 15.0,
            Goat => 10.0,
            Wolf => 10.0,
            Bear => 24.0,
            Squirrel => 2.0,
            Duck => 4.0,
            Frog => 2.0,
            Turtle => 12.0,
            Crab => 4.0,
            Penguin => 6.0,
            Camel => 15.0,
            Scorpion => 5.0,
            Lizard => 2.0,
            Butterfly => 1.0,
            Crow => 3.0,
            Bat => 2.0,
            Fish => 2.0,
            Salamander => 4.0,
            Deadwood => 16.0,
            Crawler => 12.0,
            Cinderling => 8.0,
            Boat => 6.0,
            MagmaWarden => 160.0,
            Skyray => 6.0,
            Puffkin => 8.0,
        },
    }
}

#[cfg(test)]
mod ride_tests {
    use super::*;
    #[test]
    fn tame_saddle_and_ride_a_horse() {
        let mut es = Ents::new();
        es.spawn_test(Kind::Animal(Species::Horse), 0, Vec3::new(0.0, 70.0, 0.0), 0.0);
        let id = es.list[0].id;
        assert_eq!(es.use_item(id, 0, crate::survival::SADDLE, false), Used::Message("It is too wild for a saddle - feed it first"));
        let mut n = 0;
        while es.list[0].tame < 1.0 {
            assert_eq!(es.use_item(id, 0, crate::survival::APPLE, false), Used::Consumed);
            n += 1;
            assert!(n < 6);
        }
        assert_eq!(es.use_item(id, 0, crate::survival::SADDLE, false), Used::Consumed);
        assert_eq!(es.use_item(id, 0, 0, false), Used::Mount);
        assert_eq!(es.list[0].rider, Some(0));
    }
    #[test]
    fn two_fed_cows_have_a_calf() {
        let mut es = Ents::new();
        es.spawn_test(Kind::Animal(Species::Cow), 0, Vec3::new(0.0, 70.0, 0.0), 0.0);
        es.spawn_test(Kind::Animal(Species::Cow), 0, Vec3::new(1.0, 70.0, 0.0), 0.0);
        let (a, b) = (es.list[0].id, es.list[1].id);
        assert_eq!(es.use_item(a, 0, crate::survival::WHEAT_ITEM, false), Used::Consumed);
        assert_eq!(es.use_item(b, 0, crate::survival::WHEAT_ITEM, false), Used::Consumed);
        let mut out = Vec::new();
        es.breed(0.1, &mut out);
        assert_eq!(es.list.len(), 3);
        assert!(es.list[2].baby > 0.0);
        assert!(es.list[2].size() < es.list[0].size());
    }
    #[test]
    fn monsters_drop_their_loot() {
        let d = crate::life::death_drops(Kind::Animal(Species::Crawler), 0.9, 0.9);
        assert!(d.iter().any(|x| x.0 == crate::survival::SILK));
        let c = crate::life::death_drops(Kind::Animal(Species::Cow), 0.5, 0.9);
        assert!(c.iter().any(|x| x.0 == crate::survival::RAW_BEEF));
    }

    #[test]
    fn a_scared_herd_runs_away_from_the_player() {
        use crate::world::{idx, ChunkSlot, World, CH, CW};
        let mut w = World::new(1);
        for cz in -4..=4 {
            for cx in -4..=4 {
                let mut b = vec![AIR; CW * CW * CH];
                for z in 0..CW {
                    for x in 0..CW {
                        for y in 0..70 {
                            b[idx(x, y, z)] = STONE;
                        }
                        b[idx(x, 69, z)] = GRASS;
                    }
                }
                let mut s = ChunkSlot::new();
                s.blocks = Some(std::sync::Arc::new(b));
                w.chunks.insert((cx, cz), s);
            }
        }
        let mut es = Ents::new();
        let start = [Vec3::new(0.0, 70.0, 0.0), Vec3::new(2.0, 70.0, 1.0), Vec3::new(-1.5, 70.0, 2.0), Vec3::new(1.0, 70.0, -2.0), Vec3::new(-2.0, 70.0, -1.0)];
        for p in start {
            es.spawn_test(Kind::Animal(Species::Deer), 0, p, 0.0);
        }
        // the player runs at them from the -X side
        let mut player = Vec3::new(-9.0, 70.0, 0.0);
        for _ in 0..200 {
            player.x += 3.0 * 0.02;
            let players = [(0u32, player, Vec3::new(3.0, 0.0, 0.0))];
            let ctx = Ctx { lure: &[], w: &w, players: &players, tod: 0.3, rain: 0.0, time: 0.0, hostile: false };
            es.update(0.02, &ctx);
        }
        for (e, s) in es.list.iter().zip(start) {
            let moved = e.pos - s;
            // all of them ran off towards +X (away from the player), none circled back
            eprintln!("{:?} -> {:?}", s, e.pos);
            assert!(moved.x > 3.0, "a deer ran the wrong way: {:?} -> {:?}", s, e.pos);
            assert!(e.pos.x > player.x, "a deer ended up behind the player");
        }
    }

    #[test]
    fn creatures_stuck_inside_blocks_get_out() {
        use crate::world::{idx, ChunkSlot, World, CH, CW};
        let mut w = World::new(1);
        for cz in -2..=2 {
            for cx in -2..=2 {
                let mut b = vec![AIR; CW * CW * CH];
                for z in 0..CW {
                    for x in 0..CW {
                        for y in 0..70 {
                            b[idx(x, y, z)] = STONE;
                        }
                    }
                }
                // a tree trunk and a stone pillar right where they spawn
                if cx == 0 && cz == 0 {
                    for y in 70..74 {
                        b[idx(4, y, 4)] = OAK_LOG;
                        b[idx(8, y, 8)] = STONE;
                    }
                }
                let mut s = ChunkSlot::new();
                s.blocks = Some(std::sync::Arc::new(b));
                w.chunks.insert((cx, cz), s);
            }
        }
        let mut es = Ents::new();
        // one sunk half into the ground, one inside the trunk, a villager inside the pillar
        es.spawn_test(Kind::Animal(Species::Deer), 0, Vec3::new(2.5, 69.4, 2.5), 0.0);
        es.spawn_test(Kind::Animal(Species::Sheep), 0, Vec3::new(4.5, 71.0, 4.5), 0.0);
        es.spawn_test(Kind::Villager, 0, Vec3::new(8.5, 70.0, 8.5), 0.0);
        for _ in 0..100 {
            let ctx = Ctx { lure: &[], w: &w, players: &[], tod: 0.3, rain: 0.0, time: 0.0, hostile: false };
            es.update(0.02, &ctx);
        }
        for e in &es.list {
            let p = params(e.kind);
            let (hw, h) = ((p.hw * e.size().max(0.6)).min(0.62), (p.h * e.size()).min(1.9));
            assert!(!collides_k(&w, e.pos, hw, h, true), "{:?} still inside a block at {:?}", e.kind, e.pos);
            assert!(e.pos.y >= 69.99 && e.pos.y < 71.0, "{:?} ended up at {:?}", e.kind, e.pos);
        }
    }

    #[test]
    fn creatures_run_out_of_fire() {
        use crate::world::{idx, ChunkSlot, World, CH, CW};
        let mut w = World::new(1);
        for cz in -2..=2 {
            for cx in -2..=2 {
                let mut b = vec![AIR; CW * CW * CH];
                for z in 0..CW {
                    for x in 0..CW {
                        for y in 0..70 {
                            b[idx(x, y, z)] = STONE;
                        }
                    }
                }
                if cx == 0 && cz == 0 {
                    for z in 3..6 {
                        for x in 3..6 {
                            b[idx(x, 70, z)] = FIRE;
                        }
                    }
                }
                let mut s = ChunkSlot::new();
                s.blocks = Some(std::sync::Arc::new(b));
                w.chunks.insert((cx, cz), s);
            }
        }
        let mut es = Ents::new();
        es.spawn_test(Kind::Animal(Species::Sheep), 0, Vec3::new(4.5, 70.0, 4.5), 0.0);
        es.spawn_test(Kind::Villager, 0, Vec3::new(4.2, 70.0, 4.8), 0.0);
        let start: Vec<f32> = es.list.iter().map(|e| e.health).collect();
        for _ in 0..250 {
            let ctx = Ctx { lure: &[], w: &w, players: &[], tod: 0.3, rain: 0.0, time: 0.0, hostile: false };
            es.update(0.02, &ctx);
        }
        for (e, h0) in es.list.iter().zip(start) {
            let b = w.block(e.pos.x.floor() as i32, e.pos.y.floor() as i32, e.pos.z.floor() as i32);
            eprintln!("{:?} at {:?} health {} -> {}", e.kind, e.pos, h0, e.health);
            assert!(e.health < h0, "{:?} was not hurt by the flames", e.kind);
            assert!(b != FIRE, "{:?} is still standing in the fire", e.kind);
        }
    }
}

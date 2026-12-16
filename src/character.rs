// Player character: appearance options, colour palette and the blocky 3D model
// (chunky stylised proportions: big head, sturdy body, mitten hands, 3D hair).
use crate::blocks::t;
use glam::{Mat4, Vec3};

pub const LOOK_LEN: usize = 11;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub skin: u8,
    pub hair: u8,
    pub hair_col: u8,
    pub eyes: u8,
    pub facial: u8,
    pub top: u8,
    pub top_col: u8,
    pub pants_col: u8,
    pub shoes_col: u8,
    pub acc: u8,
    pub acc_col: u8,
}

pub const SKINS: [(&str, u32); 8] = [
    ("Porcelain", 0xf6d7c3),
    ("Fair", 0xeec3a3),
    ("Peach", 0xe2a984),
    ("Tan", 0xc98d64),
    ("Olive", 0xb07a50),
    ("Bronze", 0x8f5c3b),
    ("Brown", 0x6e4329),
    ("Deep", 0x4a2c1b),
];
pub const HAIR_STYLES: [&str; 8] = ["Short", "Spiky", "Long", "Ponytail", "Mohawk", "Bun", "Swept", "Bald"];
pub const HAIR_COLORS: [(&str, u32); 10] = [
    ("Black", 0x1e1a1a),
    ("Dark Brown", 0x3d2618),
    ("Brown", 0x6b4226),
    ("Auburn", 0x8e3b1f),
    ("Ginger", 0xc8642a),
    ("Blonde", 0xe2bf6b),
    ("Platinum", 0xeee6d2),
    ("Grey", 0x8d8d92),
    ("Blue", 0x3c6fd1),
    ("Pink", 0xe06aa6),
];
pub const EYE_COLORS: [(&str, u32); 6] = [
    ("Brown", 0x5a3a22),
    ("Hazel", 0x8a6a2e),
    ("Green", 0x3f8a4a),
    ("Blue", 0x3a7cc9),
    ("Grey", 0x7d8794),
    ("Violet", 0x8a5ad0),
];
pub const FACIAL: [&str; 4] = ["None", "Stubble", "Mustache", "Beard"];
pub const TOPS: [&str; 4] = ["Tunic", "T-Shirt", "Hoodie", "Jacket"];
pub const CLOTH: [(&str, u32); 14] = [
    ("Teal", 0x2a9d9a),
    ("Sky", 0x5aa8e0),
    ("Navy", 0x2c3e74),
    ("Forest", 0x3b7a3e),
    ("Moss", 0x7d9a45),
    ("Red", 0xb8352f),
    ("Wine", 0x7a2340),
    ("Orange", 0xe07b2a),
    ("Gold", 0xd9a83a),
    ("Purple", 0x6a3fa0),
    ("White", 0xe8e4dc),
    ("Grey", 0x6d6e74),
    ("Charcoal", 0x2e2f35),
    ("Leather", 0x7a4e2c),
];
pub const ACCESSORIES: [&str; 6] = ["None", "Scarf", "Backpack", "Glasses", "Headband", "Cape"];

// fixed colours
const C_WHITE: u32 = 0xf4f1ea;
const C_PUPIL: u32 = 0x151218;
const C_MOUTH: u32 = 0x8a3b36;
const C_BELT: u32 = 0x4a2e1a;
const C_BUCKLE: u32 = 0xe0b84a;
const C_FRAME: u32 = 0x22222a;
const C_LENS: u32 = 0x9fd0e8;
const C_SOLE: u32 = 0x2a2420;

/// every colour the model can use, in palette order (base, dark, light variants are generated)
fn base_colors() -> Vec<u32> {
    let mut c = Vec::new();
    c.extend(SKINS.iter().map(|s| s.1));
    c.extend(HAIR_COLORS.iter().map(|s| s.1));
    c.extend(EYE_COLORS.iter().map(|s| s.1));
    c.extend(CLOTH.iter().map(|s| s.1));
    c.extend([C_WHITE, C_PUPIL, C_MOUTH, C_BELT, C_BUCKLE, C_FRAME, C_LENS, C_SOLE]);
    c
}
const O_SKIN: usize = 0;
const O_HAIR: usize = 8;
const O_EYE: usize = 18;
const O_CLOTH: usize = 24;
const O_FIXED: usize = 38;
const NBASE: usize = 46;

pub const PAL_TILE0: u8 = t::PALETTE0;
pub const PAL_TILES: usize = 3;

/// paints the palette into atlas tiles (2x2 texels per colour, 64 colours per tile)
pub fn palette_tiles() -> Vec<[[[u8; 4]; 16]; 16]> {
    let base = base_colors();
    let mut out = vec![[[[0u8, 0, 0, 255]; 16]; 16]; PAL_TILES];
    for variant in 0..3 {
        for (i, &c) in base.iter().enumerate() {
            let k = variant * NBASE + i;
            let f = [1.0, 0.72, 1.15][variant];
            let ch = |s: u32| (((c >> s) & 255) as f32 * f).min(255.0) as u8;
            let px = [ch(16), ch(8), ch(0), 255];
            let tile = k / 64;
            let b = k % 64;
            let (bx, by) = ((b % 8) * 2, (b / 8) * 2);
            for dy in 0..2 {
                for dx in 0..2 {
                    out[tile][by + dy][bx + dx] = px;
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy)]
pub struct Col(usize);
impl Col {
    fn dark(self) -> Col {
        Col(self.0 % NBASE + NBASE)
    }
    fn light(self) -> Col {
        Col(self.0 % NBASE + NBASE * 2)
    }
}

/// tile + texel-centre uv rect for rig boxes
pub fn pal(c: Col) -> (u8, [f32; 4]) {
    let tile = PAL_TILE0 + (c.0 / 64) as u8;
    let b = c.0 % 64;
    let (x, y) = ((b % 8) * 2 + 1, (b / 8) * 2 + 1);
    (tile, [x as f32, y as f32, x as f32, y as f32])
}

impl Look {
    pub fn default_look() -> Look {
        Look { skin: 2, hair: 0, hair_col: 2, eyes: 3, facial: 0, top: 0, top_col: 0, pants_col: 2, shoes_col: 13, acc: 0, acc_col: 5 }
    }
    fn counts() -> [u8; LOOK_LEN] {
        [
            SKINS.len() as u8,
            HAIR_STYLES.len() as u8,
            HAIR_COLORS.len() as u8,
            EYE_COLORS.len() as u8,
            FACIAL.len() as u8,
            TOPS.len() as u8,
            CLOTH.len() as u8,
            CLOTH.len() as u8,
            CLOTH.len() as u8,
            ACCESSORIES.len() as u8,
            CLOTH.len() as u8,
        ]
    }
    pub fn to_bytes(&self) -> [u8; LOOK_LEN] {
        [self.skin, self.hair, self.hair_col, self.eyes, self.facial, self.top, self.top_col, self.pants_col, self.shoes_col, self.acc, self.acc_col]
    }
    pub fn from_bytes(b: &[u8]) -> Look {
        let mut a = Look::default_look().to_bytes();
        let n = Look::counts();
        for i in 0..LOOK_LEN.min(b.len()) {
            a[i] = b[i] % n[i].max(1);
        }
        Look { skin: a[0], hair: a[1], hair_col: a[2], eyes: a[3], facial: a[4], top: a[5], top_col: a[6], pants_col: a[7], shoes_col: a[8], acc: a[9], acc_col: a[10] }
    }
    pub fn get(&self, field: usize) -> u8 {
        self.to_bytes()[field]
    }
    pub fn step(&mut self, field: usize, d: i32) {
        let mut a = self.to_bytes();
        let n = Look::counts()[field] as i32;
        a[field] = (a[field] as i32 + d).rem_euclid(n) as u8;
        *self = Look::from_bytes(&a);
    }
    pub fn random(seed: u64) -> Look {
        let mut s = seed | 1;
        let mut a = [0u8; LOOK_LEN];
        for (i, n) in Look::counts().iter().enumerate() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            a[i] = (s % *n as u64) as u8;
        }
        let mut l = Look::from_bytes(&a);
        if s % 3 != 0 {
            l.acc = 0;
        }
        l
    }
    pub fn value_name(&self, field: usize) -> &'static str {
        let v = self.get(field) as usize;
        match field {
            0 => SKINS[v].0,
            1 => HAIR_STYLES[v],
            2 => HAIR_COLORS[v].0,
            3 => EYE_COLORS[v].0,
            4 => FACIAL[v],
            5 => TOPS[v],
            6 | 7 | 8 | 10 => CLOTH[v].0,
            _ => ACCESSORIES[v],
        }
    }
    /// rgb of the swatch shown in the editor (None for style options)
    pub fn swatch(&self, field: usize) -> Option<u32> {
        let v = self.get(field) as usize;
        match field {
            0 => Some(SKINS[v].1),
            2 => Some(HAIR_COLORS[v].1),
            3 => Some(EYE_COLORS[v].1),
            6 | 7 | 8 | 10 => Some(CLOTH[v].1),
            _ => None,
        }
    }

    fn c_skin(&self) -> Col {
        Col(O_SKIN + self.skin as usize)
    }
    fn c_hair(&self) -> Col {
        Col(O_HAIR + self.hair_col as usize)
    }
    fn c_eye(&self) -> Col {
        Col(O_EYE + self.eyes as usize)
    }
    fn c_top(&self) -> Col {
        Col(O_CLOTH + self.top_col as usize)
    }
    fn c_pants(&self) -> Col {
        Col(O_CLOTH + self.pants_col as usize)
    }
    fn c_shoes(&self) -> Col {
        Col(O_CLOTH + self.shoes_col as usize)
    }
    fn c_acc(&self) -> Col {
        Col(O_CLOTH + self.acc_col as usize)
    }

    // ---------------- persistence
    fn path() -> std::path::PathBuf {
        let mut p = crate::world::save_path();
        p.set_file_name("aetherblock_character.txt");
        p
    }
    pub fn load() -> Option<Look> {
        let s = std::fs::read_to_string(Look::path()).ok()?;
        let v: Vec<u8> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if v.len() < LOOK_LEN {
            return None;
        }
        Some(Look::from_bytes(&v))
    }
    pub fn save(&self) {
        let s: Vec<String> = self.to_bytes().iter().map(|b| b.to_string()).collect();
        let _ = std::fs::write(Look::path(), s.join(","));
    }
}

pub const FIELD_NAMES: [&str; LOOK_LEN] = ["Skin", "Hair", "Hair Color", "Eyes", "Facial Hair", "Outfit", "Outfit Color", "Pants", "Shoes", "Accessory", "Accessory Color"];

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub walk: f32,   // walk cycle phase
    pub amount: f32, // 0 = standing, 1 = full stride
    pub swing: f32,  // right arm punch 0..1
    pub pitch: f32,  // head pitch (radians, + = looking up)
    pub time: f32,   // for idle breathing
}

struct Mesh<'a> {
    v: &'a mut Vec<f32>,
    ix: &'a mut Vec<u32>,
    light: (f32, f32),
}

impl Mesh<'_> {
    /// box in model pixels (1/16 block) under transform m
    fn bx(&mut self, m: &Mat4, mn: [f32; 3], mx: [f32; 3], c: Col) {
        let (tile, uv) = pal(c);
        let (tu, tv) = crate::atlas::tile_uv(tile);
        let px = 1.0 / crate::atlas::ATLAS as f32;
        let (u, v) = (tu + uv[0] * px, tv + uv[1] * px);
        let p = |x: f32, y: f32, z: f32| m.transform_point3(Vec3::new(x, y, z));
        let (a, b) = (mn, mx);
        let faces: [([Vec3; 4], Vec3); 6] = [
            ([p(b[0], a[1], b[2]), p(b[0], a[1], a[2]), p(b[0], b[1], a[2]), p(b[0], b[1], b[2])], Vec3::X),
            ([p(a[0], a[1], a[2]), p(a[0], a[1], b[2]), p(a[0], b[1], b[2]), p(a[0], b[1], a[2])], Vec3::NEG_X),
            ([p(a[0], b[1], b[2]), p(b[0], b[1], b[2]), p(b[0], b[1], a[2]), p(a[0], b[1], a[2])], Vec3::Y),
            ([p(a[0], a[1], a[2]), p(b[0], a[1], a[2]), p(b[0], a[1], b[2]), p(a[0], a[1], b[2])], Vec3::NEG_Y),
            ([p(a[0], a[1], b[2]), p(b[0], a[1], b[2]), p(b[0], b[1], b[2]), p(a[0], b[1], b[2])], Vec3::Z),
            ([p(b[0], a[1], a[2]), p(a[0], a[1], a[2]), p(a[0], b[1], a[2]), p(b[0], b[1], a[2])], Vec3::NEG_Z),
        ];
        let bl = self.light.1;
        for (q, n) in faces.iter() {
            let wn = m.transform_vector3(*n).normalize_or_zero();
            // closest axis for the lighting shader: 0 +x, 1 -x, 2 +y, 3 -y, 4 +z, 5 -z
            let ax = wn.abs();
            let face = if ax.x >= ax.y && ax.x >= ax.z {
                if wn.x > 0.0 { 0.0 } else { 1.0 }
            } else if ax.y >= ax.z {
                if wn.y > 0.0 { 2.0 } else { 3.0 }
            } else if wn.z > 0.0 {
                4.0
            } else {
                5.0
            };
            let ao = if face == 3.0 { 0.75 } else { 1.0 };
            let base = (self.v.len() / 12) as u32;
            for k in 0..4 {
                self.v.extend_from_slice(&[q[k].x, q[k].y, q[k].z, u, v, self.light.0, ao, 0.0, face, bl, bl * 0.8, bl * 0.6]);
            }
            self.ix.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
}

fn mirror(a: [f32; 3], b: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    ([-b[0], a[1], a[2]], [-a[0], b[1], b[2]])
}

/// whole character. `base` maps model space (pixels, feet at origin, facing -Z) into the world.
pub fn build(look: &Look, pose: &Pose, base: Mat4, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let mut g = Mesh { v, ix, light };
    let m = base * Mat4::from_scale(Vec3::splat(1.0 / 16.0));
    let skin = look.c_skin();
    let hair = look.c_hair();
    let top = look.c_top();
    let pants = look.c_pants();
    let shoes = look.c_shoes();
    let acc = look.c_acc();
    let stride = pose.walk.sin() * pose.amount * 0.75;
    let breathe = (pose.time * 1.6).sin() * 0.15;

    // ---- legs + shoes
    for side in [-1.0f32, 1.0] {
        let leg = m * Mat4::from_translation(Vec3::new(side * 2.0, 10.0, 0.0)) * Mat4::from_rotation_x(stride * side);
        g.bx(&leg, [-1.8, -8.2, -1.7], [1.8, 0.0, 1.7], pants);
        g.bx(&leg, [-1.85, -8.6, -1.75], [1.85, -7.6, 1.75], pants.dark()); // cuff
        g.bx(&leg, [-2.0, -10.0, -2.8], [2.0, -7.8, 2.0], shoes);
        g.bx(&leg, [-2.05, -10.0, -2.85], [2.05, -9.4, 2.05], Col(O_FIXED + 7)); // sole
    }

    // ---- body
    let body = m * Mat4::from_translation(Vec3::new(0.0, breathe * 0.3, 0.0));
    let long_top = look.top == 0;
    g.bx(&body, [-4.2, 10.4, -2.3], [4.2, 19.0, 2.3], top);
    g.bx(&body, [-4.6, 15.0, -2.6], [4.6, 19.8, 2.6], top); // broad chest/shoulders
    if long_top {
        // tunic: skirt over the hips, darker hem and a collar
        g.bx(&body, [-4.5, 7.4, -2.55], [4.5, 10.6, 2.55], top);
        g.bx(&body, [-4.55, 7.2, -2.6], [4.55, 7.9, 2.6], top.dark());
        g.bx(&body, [-2.4, 19.2, -2.75], [2.4, 20.0, -1.0], top.dark());
        g.bx(&body, [-4.7, 9.6, -2.8], [4.7, 11.0, 2.8], Col(O_FIXED + 3)); // belt
        g.bx(&body, [-0.9, 9.8, -2.95], [0.9, 10.8, -2.7], Col(O_FIXED + 4)); // buckle
    } else {
        g.bx(&body, [-4.3, 9.4, -2.4], [4.3, 11.0, 2.4], Col(O_FIXED + 3));
        g.bx(&body, [-0.8, 9.6, -2.55], [0.8, 10.8, -2.35], Col(O_FIXED + 4));
    }
    match look.top {
        2 => {
            // hoodie: bunched hood behind the neck, front pocket, strings
            g.bx(&body, [-3.6, 17.0, 2.0], [3.6, 20.8, 3.8], top.dark());
            g.bx(&body, [-2.8, 11.6, -2.75], [2.8, 14.4, -2.4], top.dark());
            g.bx(&body, [-1.2, 15.4, -2.75], [-0.7, 19.0, -2.55], Col(O_FIXED));
            g.bx(&body, [0.7, 15.4, -2.75], [1.2, 19.0, -2.55], Col(O_FIXED));
        }
        3 => {
            // open jacket over a white shirt, lapels
            g.bx(&body, [-1.3, 11.0, -2.75], [1.3, 19.5, -2.5], Col(O_FIXED));
            g.bx(&body, [-2.2, 15.0, -2.85], [-1.3, 19.6, -2.55], top.dark());
            g.bx(&body, [1.3, 15.0, -2.85], [2.2, 19.6, -2.55], top.dark());
        }
        1 => {
            g.bx(&body, [-2.0, 18.8, -2.7], [2.0, 19.6, -2.4], top.dark()); // neckline
        }
        _ => {}
    }
    g.bx(&body, [-1.6, 19.4, -1.6], [1.6, 21.0, 1.6], skin); // neck

    // ---- arms (pivot at the shoulder)
    for side in [-1.0f32, 1.0] {
        let mut rot = -stride * side;
        let mut out = 0.06;
        if side > 0.0 && pose.swing > 0.0 {
            let s = (pose.swing * std::f32::consts::PI).sin();
            rot -= s * 1.5;
            out -= s * 0.25;
        }
        let arm = body * Mat4::from_translation(Vec3::new(side * 6.1, 19.0, 0.0)) * Mat4::from_rotation_z(out * side) * Mat4::from_rotation_x(rot);
        let short = look.top == 1;
        if short {
            g.bx(&arm, [-1.75, -3.8, -1.75], [1.75, 0.8, 1.75], top);
            g.bx(&arm, [-1.5, -8.0, -1.5], [1.5, -3.6, 1.5], skin);
        } else {
            g.bx(&arm, [-1.7, -7.8, -1.7], [1.7, 0.8, 1.7], top);
            g.bx(&arm, [-1.8, -8.4, -1.8], [1.8, -7.4, 1.8], top.dark()); // cuff
        }
        // chunky mitten hand with a thumb
        g.bx(&arm, [-1.9, -11.0, -1.9], [1.9, -8.2, 1.9], skin);
        g.bx(&arm, [-0.7, -10.0, -2.6], [0.7, -8.6, -1.8], skin.dark());
        g.bx(&arm, [-1.95, 0.0, -1.95], [1.95, 0.9, 1.95], top.light()); // shoulder cap
    }

    // ---- accessories on the body
    match look.acc {
        1 => {
            g.bx(&body, [-3.8, 18.6, -3.0], [3.8, 20.8, 3.0], acc);
            g.bx(&body, [0.8, 13.4, -3.2], [2.8, 18.8, -2.7], acc);
            g.bx(&body, [0.8, 13.0, -3.25], [2.8, 13.6, -2.75], acc.dark());
        }
        2 => {
            g.bx(&body, [-3.6, 10.8, 2.4], [3.6, 18.6, 5.6], acc);
            g.bx(&body, [-3.7, 15.6, 2.3], [3.7, 18.8, 5.8], acc.dark());
            g.bx(&body, [-2.4, 11.6, 5.5], [2.4, 14.4, 6.3], acc.dark());
            for side in [-1.0f32, 1.0] {
                g.bx(&body, [side * 2.6 - 0.6, 11.0, -2.7], [side * 2.6 + 0.6, 19.9, -2.45], Col(O_FIXED + 3));
            }
        }
        5 => {
            let cape = body * Mat4::from_translation(Vec3::new(0.0, 19.6, 2.6)) * Mat4::from_rotation_x(0.08 + pose.amount * 0.35);
            g.bx(&cape, [-4.8, -16.5, 0.0], [4.8, 0.0, 0.8], acc);
            g.bx(&cape, [-4.9, -0.6, -0.3], [4.9, 0.6, 1.0], acc.dark());
        }
        _ => {}
    }

    // ---- head (pivot at the neck)
    let head = body * Mat4::from_translation(Vec3::new(0.0, 20.6, 0.0)) * Mat4::from_rotation_x(pose.pitch.clamp(-1.2, 1.2) * 0.85);
    g.bx(&head, [-5.0, 0.0, -4.8], [5.0, 9.6, 4.8], skin);
    // ears
    let (a, b) = ([-5.6, 3.0, -0.8], [-5.0, 5.6, 0.9]);
    g.bx(&head, a, b, skin);
    let (a, b) = mirror(a, b);
    g.bx(&head, a, b, skin);
    // eyes: white, iris, pupil + highlight
    for side in [-1.0f32, 1.0] {
        let cx = side * 2.25;
        g.bx(&head, [cx - 1.3, 3.4, -4.95], [cx + 1.3, 6.0, -4.8], Col(O_FIXED));
        g.bx(&head, [cx - 0.95 + side * 0.25, 3.4, -5.02], [cx + 0.95 + side * 0.25, 5.6, -4.9], look.c_eye());
        g.bx(&head, [cx - 0.45 + side * 0.25, 3.7, -5.08], [cx + 0.45 + side * 0.25, 5.0, -4.98], Col(O_FIXED + 1));
        g.bx(&head, [cx + side * 0.25 - 0.9, 4.9, -5.1], [cx + side * 0.25 - 0.4, 5.4, -5.05], Col(O_FIXED));
        // eyebrows
        g.bx(&head, [cx - 1.4, 6.5, -5.0], [cx + 1.4, 7.2, -4.75], hair.dark());
    }
    g.bx(&head, [-0.6, 2.8, -5.35], [0.6, 4.4, -4.8], skin.dark()); // nose
    g.bx(&head, [-1.4, 1.4, -4.92], [1.4, 1.95, -4.8], Col(O_FIXED + 2)); // mouth
    // cheeks
    g.bx(&head, [-4.2, 2.2, -4.86], [-3.0, 3.0, -4.8], skin.light());
    g.bx(&head, [3.0, 2.2, -4.86], [4.2, 3.0, -4.8], skin.light());

    match look.facial {
        1 => {
            g.bx(&head, [-4.6, 0.0, -4.86], [-1.6, 2.6, -4.81], hair.dark());
            g.bx(&head, [1.6, 0.0, -4.86], [4.6, 2.6, -4.81], hair.dark());
            g.bx(&head, [-1.6, 0.0, -4.86], [1.6, 1.3, -4.81], hair.dark());
        }
        2 => {
            g.bx(&head, [-2.2, 2.0, -5.1], [2.2, 2.8, -4.8], hair);
            g.bx(&head, [-2.6, 1.4, -5.1], [-1.8, 2.4, -4.8], hair);
            g.bx(&head, [1.8, 1.4, -5.1], [2.6, 2.4, -4.8], hair);
        }
        3 => {
            g.bx(&head, [-5.1, -1.8, -5.2], [5.1, 1.3, -3.6], hair);
            g.bx(&head, [-5.2, -0.6, -4.9], [-4.7, 4.6, 1.0], hair);
            g.bx(&head, [4.7, -0.6, -4.9], [5.2, 4.6, 1.0], hair);
            g.bx(&head, [-2.2, 1.9, -5.15], [2.2, 2.8, -4.8], hair);
            g.bx(&head, [-1.2, 0.9, -5.25], [1.2, 1.4, -5.15], Col(O_FIXED + 2));
        }
        _ => {}
    }

    // ---- hair
    let cap = |g: &mut Mesh| {
        g.bx(&head, [-5.35, 8.4, -5.15], [5.35, 10.6, 5.15], hair);
        g.bx(&head, [-5.35, 2.8, 4.0], [5.35, 9.6, 5.35], hair);
        g.bx(&head, [-5.45, 5.4, -3.4], [-4.85, 9.6, 4.9], hair);
        g.bx(&head, [4.85, 5.4, -3.4], [5.45, 9.6, 4.9], hair);
    };
    let fringe = |g: &mut Mesh| {
        g.bx(&head, [-5.35, 7.4, -5.3], [-1.6, 9.0, -4.6], hair);
        g.bx(&head, [-1.6, 7.9, -5.3], [2.2, 9.0, -4.6], hair.dark());
        g.bx(&head, [2.2, 7.0, -5.3], [5.35, 9.0, -4.6], hair);
    };
    match look.hair {
        0 => {
            cap(&mut g);
            fringe(&mut g);
        }
        1 => {
            cap(&mut g);
            fringe(&mut g);
            for (i, (x, z)) in [(-3.0, -2.6), (0.0, -3.0), (3.0, -2.4), (-2.4, 1.0), (1.4, 0.6), (-0.6, 3.4), (3.2, 2.8)].iter().enumerate() {
                let tilt = Vec3::new(*x, 0.0, *z).normalize_or_zero();
                let sp = head * Mat4::from_translation(Vec3::new(*x, 10.0, *z)) * Mat4::from_rotation_z(-tilt.x * 0.45) * Mat4::from_rotation_x(tilt.z * 0.45 + 0.1 * (i % 2) as f32);
                g.bx(&sp, [-1.3, 0.0, -1.3], [1.3, 3.2 + (i % 3) as f32 * 0.6, 1.3], if i % 2 == 0 { hair } else { hair.light() });
            }
        }
        2 => {
            cap(&mut g);
            fringe(&mut g);
            g.bx(&head, [-5.4, -5.0, 3.6], [5.4, 9.6, 5.8], hair);
            g.bx(&head, [-5.7, -1.0, -3.0], [-4.9, 7.0, 4.0], hair);
            g.bx(&head, [4.9, -1.0, -3.0], [5.7, 7.0, 4.0], hair);
            g.bx(&head, [-5.45, -5.4, 4.0], [5.45, -4.6, 5.9], hair.dark());
        }
        3 => {
            cap(&mut g);
            fringe(&mut g);
            g.bx(&head, [-1.2, 5.6, 5.2], [1.2, 7.6, 6.2], acc.dark());
            let tail = head * Mat4::from_translation(Vec3::new(0.0, 6.6, 6.0)) * Mat4::from_rotation_x(0.35 + pose.amount * 0.3);
            g.bx(&tail, [-1.4, -9.0, -0.2], [1.4, 0.0, 2.2], hair);
            g.bx(&tail, [-1.0, -10.6, 0.0], [1.0, -8.8, 1.8], hair.light());
        }
        4 => {
            g.bx(&head, [-1.3, 8.2, -4.9], [1.3, 13.2, 5.2], hair);
            g.bx(&head, [-1.0, 12.8, -4.3], [1.0, 14.0, 4.0], hair.light());
            g.bx(&head, [-5.1, 8.0, -4.4], [-1.3, 9.8, 4.9], skin.dark());
            g.bx(&head, [1.3, 8.0, -4.4], [5.1, 9.8, 4.9], skin.dark());
        }
        5 => {
            cap(&mut g);
            g.bx(&head, [-5.35, 7.6, -5.3], [5.35, 9.0, -4.6], hair);
            g.bx(&head, [-2.4, 9.8, 0.4], [2.4, 13.8, 4.8], hair);
            g.bx(&head, [-2.5, 9.8, 0.3], [2.5, 10.6, 4.9], acc.dark());
        }
        6 => {
            cap(&mut g);
            let q = head * Mat4::from_translation(Vec3::new(0.0, 9.6, -4.6)) * Mat4::from_rotation_x(-0.45);
            g.bx(&q, [-5.4, -1.0, -1.4], [5.4, 2.6, 5.0], hair);
            g.bx(&q, [-4.6, 1.8, -1.2], [4.6, 3.6, 4.0], hair.light());
        }
        _ => {}
    }

    // ---- head accessories
    match look.acc {
        3 => {
            let f = Col(O_FIXED + 5);
            for side in [-1.0f32, 1.0] {
                let cx = side * 2.3;
                g.bx(&head, [cx - 1.8, 3.0, -5.3], [cx + 1.8, 3.5, -5.1], f);
                g.bx(&head, [cx - 1.8, 6.0, -5.3], [cx + 1.8, 6.5, -5.1], f);
                g.bx(&head, [cx - 1.8, 3.0, -5.3], [cx - 1.3, 6.5, -5.1], f);
                g.bx(&head, [cx + 1.3, 3.0, -5.3], [cx + 1.8, 6.5, -5.1], f);
                g.bx(&head, [side * 5.0 - 0.3, 5.4, -5.3], [side * 5.0 + 0.3, 6.0, 2.0], f);
            }
            g.bx(&head, [-0.5, 5.2, -5.35], [0.5, 5.8, -5.1], f);
            let _ = C_LENS;
        }
        4 => {
            g.bx(&head, [-5.55, 7.0, -5.35], [5.55, 8.4, 5.4], acc);
            g.bx(&head, [-0.8, 6.8, -5.5], [0.8, 8.6, -5.3], acc.light());
        }
        _ => {}
    }
}

/// first-person right arm, same coordinate frame as the old hand rig:
/// wrist at the origin, forearm along -Y (blocks), fist on top facing -Z
pub fn fp_arm(look: &Look, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let mut g = Mesh { v, ix, light };
    let m = Mat4::from_scale(Vec3::splat(1.0 / 16.0));
    let skin = look.c_skin();
    let top = look.c_top();
    if look.top == 1 {
        g.bx(&m, [-2.0, -21.6, -2.0], [2.0, -13.0, 2.0], top);
        g.bx(&m, [-1.85, -13.4, -1.85], [1.85, -0.2, 1.85], skin);
    } else {
        g.bx(&m, [-2.0, -21.6, -2.0], [2.0, -1.4, 2.0], top);
        g.bx(&m, [-2.15, -1.8, -2.15], [2.15, -0.3, 2.15], top.dark());
    }
    // mitten fist + thumb
    g.bx(&m, [-2.1, -0.4, -2.1], [2.1, 4.4, 2.1], skin);
    g.bx(&m, [-2.15, 0.6, -2.7], [2.15, 4.2, -1.9], skin.dark());
    g.bx(&m, [-2.9, 0.4, -1.2], [-1.9, 3.4, 1.0], skin);
}

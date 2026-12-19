// Player character: appearance options and a blocky 3D model with hand-painted
// (procedurally generated) textures: shaded skin, big expressive eyes, strand hair,
// laced tunics, chunky boots and gloves.
use glam::{Mat4, Vec3};

pub const LOOK_LEN: usize = 17;

/// facial expressions (each has its own painted face)
pub mod expr {
    pub const NEUTRAL: u8 = 0;
    pub const BLINK: u8 = 1;
    pub const HAPPY: u8 = 2;
    pub const TALK: u8 = 3;
    pub const SURPRISED: u8 = 4;
    pub const ANGRY: u8 = 5;
    pub const SAD: u8 = 6;
    pub const SCARED: u8 = 7;
    pub const SLEEP: u8 = 8;
    /// neutral face, eyes looking to one side (the character's left / right), up or down
    pub const LOOK_L: u8 = 9;
    pub const LOOK_R: u8 = 10;
    pub const LOOK_UP: u8 = 11;
    pub const LOOK_DOWN: u8 = 12;
    /// speaking, mouth half open
    pub const TALK_HALF: u8 = 13;
}
pub const NEXPR: usize = 14;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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
    pub ears: u8,
    pub gloves: u8,
    pub eye_shape: u8,
    pub brows: u8,
    pub nose: u8,
    pub mouth: u8,
}

pub const SKINS: [(&str, u32); 8] = [
    ("Porcelain", 0xf7dcc8),
    ("Fair", 0xf0c7a6),
    ("Peach", 0xe4ab86),
    ("Tan", 0xcb9066),
    ("Olive", 0xb27b51),
    ("Bronze", 0x92603e),
    ("Brown", 0x6f452b),
    ("Deep", 0x4b2d1c),
];
pub const HAIR_STYLES: [&str; 8] = ["Short", "Spiky", "Long", "Ponytail", "Mohawk", "Bun", "Swept", "Bald"];
pub const HAIR_COLORS: [(&str, u32); 10] = [
    ("Black", 0x24201f),
    ("Dark Brown", 0x4a2e1d),
    ("Brown", 0x7a4e2d),
    ("Auburn", 0x973f22),
    ("Ginger", 0xcf6a2c),
    ("Blonde", 0xe0bd6c),
    ("Platinum", 0xeee4cc),
    ("Grey", 0x92939a),
    ("Blue", 0x3f72d6),
    ("Pink", 0xe26fa9),
];
pub const EYE_COLORS: [(&str, u32); 6] = [
    ("Brown", 0x6a4326),
    ("Hazel", 0x9a7a34),
    ("Green", 0x3f9a52),
    ("Blue", 0x3aa0e0),
    ("Grey", 0x8b98a6),
    ("Violet", 0x9460d8),
];
pub const FACIAL: [&str; 4] = ["None", "Stubble", "Mustache", "Beard"];
pub const TOPS: [&str; 4] = ["Tunic", "T-Shirt", "Hoodie", "Jacket"];
pub const CLOTH: [(&str, u32); 14] = [
    ("Teal", 0x2b9c9b),
    ("Sky", 0x5aa8e0),
    ("Navy", 0x2c3e74),
    ("Forest", 0x3b7a3e),
    ("Moss", 0x7d9a45),
    ("Red", 0xb8352f),
    ("Wine", 0x7a2340),
    ("Orange", 0xe07b2a),
    ("Gold", 0xd9a83a),
    ("Purple", 0x6a3fa0),
    ("White", 0xe8e2d4),
    ("Grey", 0x6d6e74),
    ("Charcoal", 0x2e2f35),
    ("Leather", 0x7a4e2c),
];
pub const ACCESSORIES: [&str; 6] = ["None", "Scarf", "Backpack", "Glasses", "Headband", "Cape"];
pub const EARS: [&str; 2] = ["Round", "Pointed"];
pub const GLOVES: [&str; 2] = ["None", "Leather"];
pub const EYE_SHAPES: [&str; 8] = ["Round", "Almond", "Big", "Sleepy", "Narrow", "Cat", "Lashes", "Fierce"];
pub const BROWS: [&str; 8] = ["Soft", "Thick", "Thin", "Arched", "Straight", "Bushy", "Raised", "None"];
pub const NOSES: [&str; 7] = ["Button", "Small", "Long", "Wide", "Pointed", "Freckles", "Rosy"];
pub const MOUTHS: [&str; 8] = ["Smile", "Neutral", "Grin", "Smirk", "Full Lips", "Small", "Fangs", "Pout"];
pub const FIELD_NAMES: [&str; LOOK_LEN] = [
    "Skin", "Hair", "Hair Color", "Eye Color", "Facial Hair", "Outfit", "Outfit Color", "Pants", "Boots", "Accessory", "Accessory Color", "Ears", "Gloves", "Eyes", "Eyebrows", "Nose", "Mouth",
];
/// order of the rows in the editor (indices into the look fields)
pub const EDITOR_ORDER: [usize; LOOK_LEN] = [0, 11, 13, 3, 14, 15, 16, 1, 2, 4, 5, 6, 7, 8, 12, 9, 10];

impl Look {
    pub fn default_look() -> Look {
        Look { skin: 2, hair: 0, hair_col: 1, eyes: 0, facial: 0, top: 0, top_col: 5, pants_col: 11, shoes_col: 13, acc: 0, acc_col: 2, ears: 0, gloves: 0, eye_shape: 0, brows: 0, nose: 0, mouth: 0 }
    }
    fn counts() -> [u8; LOOK_LEN] {
        let c = CLOTH.len() as u8;
        [
            SKINS.len() as u8,
            HAIR_STYLES.len() as u8,
            HAIR_COLORS.len() as u8,
            EYE_COLORS.len() as u8,
            FACIAL.len() as u8,
            TOPS.len() as u8,
            c,
            c,
            c,
            ACCESSORIES.len() as u8,
            c,
            EARS.len() as u8,
            GLOVES.len() as u8,
            EYE_SHAPES.len() as u8,
            BROWS.len() as u8,
            NOSES.len() as u8,
            MOUTHS.len() as u8,
        ]
    }
    pub fn to_bytes(&self) -> [u8; LOOK_LEN] {
        [self.skin, self.hair, self.hair_col, self.eyes, self.facial, self.top, self.top_col, self.pants_col, self.shoes_col, self.acc, self.acc_col, self.ears, self.gloves, self.eye_shape, self.brows, self.nose, self.mouth]
    }
    pub fn from_bytes(b: &[u8]) -> Look {
        let mut a = Look::default_look().to_bytes();
        let n = Look::counts();
        for i in 0..LOOK_LEN.min(b.len()) {
            a[i] = b[i] % n[i].max(1);
        }
        Look {
            skin: a[0],
            hair: a[1],
            hair_col: a[2],
            eyes: a[3],
            facial: a[4],
            top: a[5],
            top_col: a[6],
            pants_col: a[7],
            shoes_col: a[8],
            acc: a[9],
            acc_col: a[10],
            ears: a[11],
            gloves: a[12],
            eye_shape: a[13],
            brows: a[14],
            nose: a[15],
            mouth: a[16],
        }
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
        let mut next = |n: u8| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s % n as u64) as u8
        };
        let n = Look::counts();
        let mut a = [0u8; LOOK_LEN];
        for i in 0..LOOK_LEN {
            a[i] = next(n[i]);
        }
        let mut l = Look::from_bytes(&a);
        // keep random looks tasteful: fewer accessories and beards, natural hair more often
        if next(3) != 0 {
            l.acc = 0;
        }
        if next(3) != 0 {
            l.facial = 0;
        }
        if next(4) != 0 {
            l.hair_col = next(8);
        }
        if l.hair == 7 && next(2) == 0 {
            l.hair = 0;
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
            9 => ACCESSORIES[v],
            11 => EARS[v],
            12 => GLOVES[v],
            13 => EYE_SHAPES[v],
            14 => BROWS[v],
            15 => NOSES[v],
            _ => MOUTHS[v],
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

    fn path() -> std::path::PathBuf {
        let mut p = crate::world::save_path();
        p.set_file_name("aetherblock_character.txt");
        p
    }
    pub fn load() -> Option<Look> {
        let s = std::fs::read_to_string(Look::path()).ok()?;
        let v: Vec<u8> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if v.len() < 11 {
            return None;
        }
        Some(Look::from_bytes(&v))
    }
    pub fn save(&self) {
        let s: Vec<String> = self.to_bytes().iter().map(|b| b.to_string()).collect();
        let _ = std::fs::write(Look::path(), s.join(","));
    }
}

// ======================================================================= painting

type Rgb = [f32; 3];
fn rgb(c: u32) -> Rgb {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}
fn mul(c: Rgb, f: f32) -> Rgb {
    [c[0] * f, c[1] * f, c[2] * f]
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// warm-shift shadows and cool-shift highlights a little: reads as "painted"
fn shade(c: Rgb, f: f32) -> Rgb {
    if f < 1.0 {
        let d = mul(c, f);
        mix(d, [d[0] * 0.92, d[1] * 0.9, d[2] * 1.06], (1.0 - f) * 0.8)
    } else {
        mix(c, [1.0, 0.98, 0.92], (f - 1.0) * 0.9)
    }
}
fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ s.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Flesh,
    Hair,
    Cloth,
    Leather,
    Metal,
    Plain,
    Fur,
}

#[derive(Clone, Copy, PartialEq)]
enum Deco {
    None,
    Face,
    Tunic,
    TShirt,
    Hoodie,
    Jacket,
    Hem,
    Belt,
    Buckle,
    Boot,
    Glove,
    Pants,
    Sole,
    Bangs,
    /// animal eyes: on the side faces (or both on the front face when `front`)
    AnimalEye { u: f32, v: f32, size: u8, front: bool },
    /// lighter underside (belly) colour
    Belly(u32),
    /// fur seen from the front of a snout: dark nose / nostrils
    Nose(u32),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Bone {
    Body,
    LegL,
    LegR,
    ArmL,
    ArmR,
    Head,
    Cape,
    Tail,
    /// first-person only: the long sleeve going off screen
    FpExt,
}

pub struct Part {
    bone: Bone,
    local: Mat4,
    mn: [f32; 3],
    mx: [f32; 3],
    uv: [[f32; 4]; 6],
    /// faces whose texture depends on the expression: (face, uv per expression)
    expr: Vec<(usize, [[f32; 4]; NEXPR])>,
}

pub struct Skin {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
    pub parts: Vec<Part>,
    pub used: usize,
}

const TW: usize = 512;
const TH: usize = 512;
/// faces (eyes, mouths, animal eyes) are painted this many times finer, with smooth edges
const SS: usize = 4;
const D: f32 = 2.0; // texels per model pixel

struct Builder<'a> {
    look: &'a Look,
    img: Vec<Rgb>,
    x: usize,
    y: usize,
    row: usize,
    parts: Vec<Part>,
    seed: u32,
    expr: u8,
}

/// face order: 0 +X, 1 -X, 2 +Y (top), 3 -Y (bottom), 4 +Z (back), 5 -Z (front)
fn face_dims(mn: [f32; 3], mx: [f32; 3], f: usize) -> (f32, f32) {
    let (sx, sy, sz) = (mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]);
    match f {
        0 | 1 => (sz, sy),
        2 | 3 => (sx, sz),
        _ => (sx, sy),
    }
}

impl Builder<'_> {
    fn alloc(&mut self, w: usize, h: usize) -> (usize, usize) {
        if self.x + w > TW {
            self.x = 0;
            self.y += self.row;
            self.row = 0;
        }
        let p = (self.x, self.y.min(TH - h));
        self.x += w;
        self.row = self.row.max(h);
        p
    }

    fn part(&mut self, bone: Bone, local: Mat4, mn: [f32; 3], mx: [f32; 3], kind: Kind, col: Rgb, deco: Deco) {
        let mut uv = [[0.0; 4]; 6];
        let mut exprs = Vec::new();
        self.seed = self.seed.wrapping_add(97);
        for f in 0..6 {
            let (fw, fh) = face_dims(mn, mx, f);
            let w = ((fw * D).round() as usize).max(1);
            let h = ((fh * D).round() as usize).max(1);
            let varies = match deco {
                Deco::Face => f == 5,
                Deco::AnimalEye { front, .. } => if front { f == 5 } else { f == 0 || f == 1 },
                _ => false,
            };
            let n = if varies { NEXPR } else { 1 };
            let ss = if varies { SS } else { 1 };
            let mut rects = [[0.0f32; 4]; NEXPR];
            for e in 0..n {
                self.expr = e as u8;
                let (x0, y0) = self.alloc(w * ss, h * ss);
                if ss == 1 {
                    for y in 0..h {
                        for x in 0..w {
                            let c = self.paint(kind, col, deco, f, x, y, w, h);
                            self.img[(y0 + y) * TW + x0 + x] = c;
                        }
                    }
                } else {
                    // the material stays blocky like the rest of the body; the features on top
                    // are drawn with 4x4 supersampling so their edges are smooth
                    for y in 0..h * ss {
                        for x in 0..w * ss {
                            let (lx, ly) = (x / ss, y / ss);
                            let base = self.paint(kind, col, Deco::None, f, lx, ly, w, h);
                            let n = hash(lx as i32, ly as i32, self.seed + f as u32 * 13);
                            let sample = |sx: f32, sy: f32| -> Rgb {
                                let u = (x as f32 + sx) / ss as f32;
                                let v = (y as f32 + sy) / ss as f32;
                                match deco {
                                    Deco::Face => self.face_hd(base, u, v, n, (x / 2, y / 2)),
                                    Deco::AnimalEye { u: eu, v: ev, size, front } => self.animal_eye_hd(base, u, v, w, h, f, eu, ev, size, front),
                                    _ => base,
                                }
                            };
                            // quick check: flat texels need just a few samples
                            let probe = [sample(0.125, 0.125), sample(0.875, 0.125), sample(0.125, 0.875), sample(0.875, 0.875), sample(0.5, 0.5)];
                            let flat = probe.iter().all(|p| (p[0] - probe[0][0]).abs() + (p[1] - probe[0][1]).abs() + (p[2] - probe[0][2]).abs() < 0.002);
                            let mut acc = [0.0f32; 3];
                            if flat {
                                acc = [probe[0][0] * 16.0, probe[0][1] * 16.0, probe[0][2] * 16.0];
                            } else {
                                for sy in 0..4 {
                                    for sx in 0..4 {
                                        let c = sample((sx as f32 + 0.5) / 4.0, (sy as f32 + 0.5) / 4.0);
                                        for k in 0..3 {
                                            acc[k] += c[k];
                                        }
                                    }
                                }
                            }
                            self.img[(y0 + y) * TW + x0 + x] = [acc[0] / 16.0, acc[1] / 16.0, acc[2] / 16.0];
                        }
                    }
                }
                let eps = 0.02;
                let (pw, ph) = (w * ss, h * ss);
                rects[e] = [(x0 as f32 + eps) / TW as f32, (y0 as f32 + eps) / TH as f32, ((x0 + pw) as f32 - eps) / TW as f32, ((y0 + ph) as f32 - eps) / TH as f32];
            }
            self.expr = 0;
            uv[f] = rects[0];
            if varies {
                exprs.push((f, rects));
            }
        }
        self.parts.push(Part { bone, local, mn, mx, uv, expr: exprs });
    }

    fn bx(&mut self, bone: Bone, mn: [f32; 3], mx: [f32; 3], kind: Kind, col: Rgb, deco: Deco) {
        self.part(bone, Mat4::IDENTITY, mn, mx, kind, col, deco);
    }

    /// a floppy Christmas hat: fur brim, cloth cone drooping back, a pompom at the tip.
    /// `top` is the top-centre of the head, `s` its size (1 = a person's head)
    fn xmas_hat(&mut self, bone: Bone, top: [f32; 3], s: f32, cone: Rgb, trim: Rgb) {
        let pieces: [([f32; 3], [f32; 3], bool); 6] = [
            ([-5.9, -1.2, -5.5], [5.9, 0.8, 5.4], true),
            ([-5.0, 0.8, -4.4], [5.0, 3.0, 4.8], false),
            ([-3.8, 3.0, -2.8], [3.8, 5.0, 4.9], false),
            ([-2.6, 4.6, -0.6], [2.6, 6.2, 5.6], false),
            ([-1.6, 4.0, 4.6], [1.6, 5.4, 7.4], false),
            ([-1.6, 2.4, 6.6], [1.6, 5.0, 9.2], true),
        ];
        for (a, c, fur) in pieces {
            let mn = [top[0] + a[0] * s, top[1] + a[1] * s, top[2] + a[2] * s];
            let mx = [top[0] + c[0] * s, top[1] + c[1] * s, top[2] + c[2] * s];
            self.bx(bone, mn, mx, if fur { Kind::Fur } else { Kind::Cloth }, if fur { trim } else { cone }, Deco::None);
        }
    }

    /// colour of one texel. x,y: texel in the face, (0,0) = top-left seen from outside
    #[allow(clippy::too_many_arguments)]
    fn paint(&self, kind: Kind, col: Rgb, deco: Deco, f: usize, x: usize, y: usize, w: usize, h: usize) -> Rgb {
        let s = self.seed + f as u32 * 13;
        let (xi, yi) = (x as i32, y as i32);
        let n = hash(xi, yi, s);
        let t = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.5 };
        let edge = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
        // base light: lit from above, darker towards the bottom of each side
        let mut v = match f {
            2 => 1.1,
            3 => 0.72,
            _ => 1.08 - 0.2 * t,
        };
        match kind {
            Kind::Flesh => v += (n - 0.5) * 0.03,
            Kind::Hair => {
                // strands: vertical streaks with darker gaps and a shiny band
                let strand = hash(xi, 0, s);
                v *= 0.86 + 0.2 * strand;
                if (x + (s as usize % 3)) % 3 == 0 {
                    v *= 0.88;
                }
                if f != 2 && f != 3 && (0.12..0.32).contains(&t) {
                    v *= 1.08 + 0.06 * strand;
                }
                v += (n - 0.5) * 0.05;
            }
            Kind::Cloth => {
                v *= 0.97 + 0.03 * (((x + y) % 2) as f32);
                v += (n - 0.5) * 0.06;
            }
            Kind::Leather => {
                v += (n - 0.5) * 0.08;
                if f != 2 && f != 3 && h > 5 && (y * 7 + (x / 3)) % 9 == 0 {
                    v *= 0.85; // creases
                }
            }
            Kind::Metal => {
                v = 1.35 - 0.55 * t + (n - 0.5) * 0.05;
                if x == 1 && y == 1 {
                    v = 1.6;
                }
            }
            Kind::Plain => v += (n - 0.5) * 0.02,
            Kind::Fur => {
                v *= 0.93 + 0.1 * hash(xi, yi / 2, s);
                if (x + y * 2 + (s as usize % 5)) % 7 == 0 {
                    v *= 0.9;
                }
            }
        }
        if edge && kind != Kind::Metal {
            v *= if kind == Kind::Flesh { 0.93 } else { 0.86 };
        }
        let mut c = shade(col, v);

        let look = self.look;
        let skin = rgb(SKINS[look.skin as usize].1);
        let dark = |c: Rgb, k: f32| shade(c, k);
        let cx = w as f32 * 0.5;
        let front = f == 5;
        match deco {
            Deco::Face if front => {
                c = self.paint_face(c, x, y, n);
            }
            Deco::Tunic if front => {
                // V collar showing skin, laced with a cord
                let d = (x as f32 + 0.5 - cx).abs();
                if (y as f32) < 4.5 - d * 1.2 {
                    c = shade(skin, 0.95);
                } else if (y as f32) < 5.5 - d * 1.2 {
                    c = dark(col, 0.7);
                }
                if (4..=9).contains(&y) && d < 1.6 {
                    let cross = (y % 2 == 0) == ((x as f32) < cx);
                    if cross {
                        c = [0.62, 0.48, 0.3];
                    }
                }
                if d > cx - 1.5 {
                    c = dark(c, 0.92); // side seams
                }
            }
            Deco::TShirt if front || f == 4 => {
                let d = (x as f32 + 0.5 - cx).abs();
                if front && (y as f32) < 2.0 - d * 0.35 + 0.5 && d < 3.5 {
                    c = shade(skin, 0.95);
                } else if front && y < 3 && d < 4.0 {
                    c = dark(col, 0.78);
                }
            }
            Deco::Hoodie if front => {
                let d = (x as f32 + 0.5 - cx).abs();
                // pocket
                let py0 = h * 55 / 100;
                if y >= py0 && y < h - 1 && d < cx - 1.5 {
                    c = dark(col, 0.9);
                    if y == py0 || (d > cx - 2.5) {
                        c = dark(col, 0.75);
                    }
                }
                // strings
                if (x as f32 - (cx - 2.0)).abs() < 0.6 && y < h * 45 / 100 || (x as f32 - (cx + 1.0)).abs() < 0.6 && y < h * 40 / 100 {
                    c = [0.93, 0.92, 0.88];
                }
                if y < 2 && d < 3.0 {
                    c = dark(col, 0.65);
                }
            }
            Deco::Jacket if front => {
                let d = (x as f32 + 0.5 - cx).abs();
                if d < 1.5 {
                    c = shade([0.9, 0.88, 0.84], 1.0 - t * 0.15);
                } else if d < 2.5 {
                    c = dark(col, 0.72); // edge of the opening
                }
                if y < h / 2 && d < 1.5 + (h / 2 - y) as f32 * 0.3 && d >= 1.5 {
                    c = dark(col, 0.82); // lapels
                }
                if d >= 2.5 && y > h * 6 / 10 && y < h * 6 / 10 + 2 && (d - 4.5).abs() < 2.0 {
                    c = dark(col, 0.7); // pocket flaps
                }
            }
            Deco::Hem => {
                // frayed bottom edge
                if y + 1 == h && (x % 2 == 0) {
                    c = dark(col, 0.65);
                } else if y + 2 >= h {
                    c = dark(col, 0.82);
                }
            }
            Deco::Pants if f != 2 && f != 3 => {
                if x == w / 2 && f == 5 && y > 1 {
                    c = dark(c, 0.88); // crease
                }
            }
            Deco::Belt if f != 2 && f != 3 => {
                if y == 0 || y + 1 == h {
                    c = dark(col, 0.75);
                } else if x % 3 == 1 && y == h / 2 {
                    c = shade(col, 1.25); // stitches
                }
            }
            Deco::Buckle if front => {
                if x > 0 && y > 0 && x + 1 < w && y + 1 < h {
                    c = [0.25, 0.16, 0.08];
                }
            }
            Deco::Boot if f != 2 && f != 3 => {
                if y < 2 {
                    c = shade(col, 1.18);
                } else if y == 2 {
                    c = dark(col, 0.7); // under the turned-down cuff
                }
                if y > 3 && y + 3 < h && (y + x / 2) % 5 == 0 {
                    c = dark(c, 0.88); // folds
                }
                if front && y + 4 >= h && y + 2 < h {
                    c = shade(c, 1.08); // toe cap
                }
            }
            Deco::Sole => c = shade(rgb(0xc9a57a), 1.0 - t * 0.3),
            Deco::Glove if f != 2 => {
                if y < 2 {
                    c = shade(col, 1.15); // cuff
                }
                if (front || f == 4) && y > h / 2 && x > 0 && x + 1 < w && x % 2 == 0 {
                    c = dark(c, 0.8); // fingers
                }
            }
            Deco::Bangs => {
                if y + 1 == h && x % 2 == 1 {
                    c = dark(c, 0.8);
                }
            }
            Deco::Belly(bc) => {
                let bcol = rgb(bc);
                if f == 3 {
                    c = shade(bcol, 0.85 + n * 0.1);
                } else if f != 2 && t > 0.62 {
                    c = shade(mix(col, bcol, ((t - 0.62) * 4.0).min(1.0)), v);
                }
            }
            Deco::Nose(nc) if front => {
                let d = (x as f32 + 0.5 - cx).abs();
                if y < (h / 3).max(1) && d < (w as f32 * 0.22).max(1.0) {
                    c = shade(rgb(nc), 0.9 + n * 0.1);
                }
                if y + 2 == h && d < 0.6 {
                    c = mix(c, rgb(nc), 0.5);
                }
            }
            Deco::AnimalEye { u, v: ev, size, front: fr } => {
                let sz = size as i32;
                let ey = (ev * h as f32) as i32;
                let centres: Vec<i32> = if fr {
                    if f == 5 {
                        let g = (u * w as f32) as i32;
                        vec![w as i32 / 2 - g - sz, w as i32 / 2 + g]
                    } else {
                        vec![]
                    }
                } else if f == 0 {
                    vec![w as i32 - 1 - (u * w as f32) as i32 - (sz - 1)]
                } else if f == 1 {
                    vec![(u * w as f32) as i32]
                } else {
                    vec![]
                };
                for ex in centres {
                    c = self.paint_animal_eye(c, xi, yi, ex, ey, sz, f, fr);
                }
            }
            _ => {}
        }
        c
    }

    /// smooth animal eye at face coordinates (u, v in texels of the low-res face)
    #[allow(clippy::too_many_arguments)]
    fn animal_eye_hd(&self, c: Rgb, u: f32, v: f32, w: usize, h: usize, f: usize, eu: f32, ev: f32, size: u8, front: bool) -> Rgb {
        let e = self.expr;
        let sz = size as f32;
        let ey = (ev * h as f32).floor() + sz * 0.5;
        let centres: Vec<f32> = if front {
            if f == 5 {
                let g = (eu * w as f32).floor();
                vec![w as f32 / 2.0 - g - sz * 0.5, w as f32 / 2.0 + g + sz * 0.5]
            } else {
                vec![]
            }
        } else if f == 0 {
            vec![w as f32 - (eu * w as f32).floor() - sz * 0.5]
        } else if f == 1 {
            vec![(eu * w as f32).floor() + sz * 0.5]
        } else {
            vec![]
        };
        let black = [0.06, 0.045, 0.05];
        let mut out = c;
        for ex in centres {
            let r = sz * 0.5 + 0.05;
            let (dx, dy) = (u - ex, v - ey);
            let d = (dx * dx + dy * dy).sqrt();
            if e == expr::BLINK || e == expr::SLEEP {
                // closed: a little curved line
                let arc = ey + 0.15 + if e == expr::SLEEP { -0.35 * (1.0 - (dx / r).powi(2)) } else { 0.0 };
                if dx.abs() < r && (v - arc).abs() < 0.22 {
                    out = mix(out, black, 0.85);
                }
                continue;
            }
            let wide = e == expr::SCARED || e == expr::SURPRISED;
            if wide && d < r + 0.45 && d >= r {
                out = [0.95, 0.93, 0.9];
            }
            let (gx, gy) = match e {
                expr::LOOK_L => (r * 0.25, 0.0),
                expr::LOOK_R => (-r * 0.25, 0.0),
                expr::LOOK_UP => (0.0, -r * 0.2),
                expr::LOOK_DOWN => (0.0, r * 0.2),
                _ => (0.0, 0.0),
            };
            let (dx, dy) = (dx - gx, dy - gy);
            if d < r {
                out = mix(black, [0.22, 0.15, 0.12], ((dy / r) * 0.5 + 0.5).clamp(0.0, 1.0) * 0.5);
                // catch lights: a big one high up, a small one low on the other side
                let side = if front { -1.0 } else if f == 0 { 1.0 } else { -1.0 };
                let h1 = ((dx - side * r * 0.35).powi(2) + (dy + r * 0.38).powi(2)).sqrt();
                let h2 = ((dx + side * r * 0.35).powi(2) + (dy - r * 0.42).powi(2)).sqrt();
                if h1 < r * 0.3 || (h2 < r * 0.14 && sz >= 2.0) {
                    out = [0.97, 0.97, 0.98];
                }
            }
            if e == expr::ANGRY {
                // a frowning brow over the eye, lower on the inner side
                let inner = if front { if ex < w as f32 / 2.0 { 1.0 } else { -1.0 } } else { 0.4 };
                let by = ey - r - 0.15 + dx * inner * 0.35;
                if dx.abs() < r + 0.35 && (v - by).abs() < 0.28 {
                    out = mix(c, black, 0.8);
                }
                if d < r && v < by + 0.2 {
                    out = mix(c, black, 0.35);
                }
            }
        }
        out
    }

    /// smooth human face. (u, v) in units of the old 20 x 20 face, (0,0) top-left
    fn face_hd(&self, base: Rgb, u: f32, v: f32, n: f32, cell: (usize, usize)) -> Rgb {
        let look = self.look;
        let e = self.expr;
        let skin = rgb(SKINS[look.skin as usize].1);
        let hair = rgb(HAIR_COLORS[look.hair_col as usize].1);
        let eye = rgb(EYE_COLORS[look.eyes as usize].1);
        let lash = mix(hair, [0.07, 0.05, 0.06], 0.8);
        let mut c = base;
        let closed = e == expr::BLINK || e == expr::SLEEP;
        let wide = e == expr::SURPRISED || e == expr::SCARED;
        let seg = |u: f32, v: f32, a: (f32, f32), b: (f32, f32)| -> f32 {
            let (px, py, dx, dy) = (u - a.0, v - a.1, b.0 - a.0, b.1 - a.1);
            let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            ((px - dx * t).powi(2) + (py - dy * t).powi(2)).sqrt()
        };

        // blush first so everything else draws over it
        let blush = match e {
            expr::HAPPY => 0.3,
            expr::SCARED | expr::ANGRY => 0.0,
            expr::SLEEP => 0.18,
            _ => 0.13,
        };
        for bx in [4.4f32, 15.6] {
            let d = ((u - bx) / 1.9).powi(2) + ((v - 16.0) / 1.0).powi(2);
            if d < 1.0 {
                c = mix(c, [1.0, 0.5, 0.52], blush * (1.0 - d).sqrt());
            }
        }

        // ---- facial hair
        let in_mouth = ((u - 10.0) / 2.6).powi(2) + ((v - 17.5) / 1.25).powi(2) < 1.0;
        match look.facial {
            1 if v > 15.2 && !in_mouth && hash(cell.0 as i32, cell.1 as i32, 913) < 0.33 => c = mix(c, shade(hair, 0.7), 0.5),
            2 => {
                let m = ((u - 10.0) / 3.4).powi(2) + ((v - 16.2) / 0.85).powi(2);
                if m < 1.0 && !(u > 9.6 && u < 10.4 && v > 16.4) {
                    c = shade(hair, 0.9);
                }
            }
            3 if v > 15.0 && !in_mouth => c = shade(hair, 0.84 + n * 0.14 + if v < 15.6 { 0.1 } else { 0.0 }),
            _ => {}
        }

        // ---- eyes
        let (brow_in, brow_out) = match e {
            expr::SURPRISED => (4.0, 4.0),
            expr::SCARED => (4.2, 5.8),
            expr::ANGRY => (7.6, 5.0),
            expr::SAD => (4.4, 6.8),
            expr::HAPPY => (5.6, 5.0),
            expr::SLEEP => (6.6, 6.6),
            _ => (6.4, 5.9),
        };
        let (gx, gy) = match e {
            expr::LOOK_L => (0.75, 0.0),
            expr::LOOK_R => (-0.75, 0.0),
            expr::LOOK_UP => (0.0, -0.55),
            expr::LOOK_DOWN => (0.0, 0.5),
            _ => (0.0, 0.0),
        };
        // eye shape: (width, height, iris size, outer corner lift, height offset)
        let shape = look.eye_shape;
        let (sa, sb, sir, tilt, oy) = match shape {
            1 => (1.1, 0.78, 1.0, 0.22, 0.0),  // almond
            2 => (1.12, 1.25, 1.15, 0.0, -0.25), // big
            3 => (1.05, 1.0, 1.0, 0.0, 0.1),   // sleepy
            4 => (1.05, 0.62, 0.82, 0.05, 0.1), // narrow
            5 => (1.1, 0.8, 1.05, 0.3, 0.0),   // cat
            7 => (1.0, 0.92, 1.0, 0.4, 0.0),   // upturned
            _ => (1.0, 1.0, 1.0, 0.0, 0.0),
        };
        for (cx, inner_right) in [(6.5f32, true), (13.5f32, false)] {
            let cy = 11.6 + oy;
            let a = 2.35 * sa;
            let b = if wide { 2.3 } else { 1.9 } * sb;
            let out_dir = if inner_right { -1.0 } else { 1.0 }; // towards the outer corner
            let dx = u - cx;
            // the outer corner sits higher for almond, cat and upturned eyes
            let dy = v - cy + tilt * (dx * out_dir / a).max(-0.5) * 1.2;
            let en = ((dx / a).powi(2) + (dy / b).powi(2)).sqrt();
            if closed {
                // closed lids: blink is a straight lash line, sleep a soft downward curve
                let k = (dx / a).clamp(-1.0, 1.0);
                let arc = cy + 0.4 + if e == expr::SLEEP { 0.75 * (1.0 - k * k) } else { 0.15 * (1.0 - k * k) };
                if dx.abs() < a + 0.1 && (v - arc).abs() < 0.32 {
                    c = lash;
                }
                if dx * out_dir > a - 0.3 && dx * out_dir < a + 0.6 && (v - (arc - (dx * out_dir - a + 0.3) * 0.5)).abs() < 0.25 {
                    c = lash;
                }
            } else {
                if en < 1.0 {
                    // white with a soft shadow under the upper lid
                    let shadow = ((dy + b) / (b * 0.9)).clamp(0.0, 1.0);
                    c = mix([0.78, 0.76, 0.78], [0.97, 0.96, 0.95], shadow);
                    // iris
                    let pdy = if e == expr::SAD { 0.45 } else { 0.0 };
                    let ir = if wide { 1.55 } else { 1.85 } * sir * if sb < 0.8 { 0.9 } else { 1.0 };
                    let (ix, iy) = (dx + out_dir * -0.1 - gx, dy - pdy - 0.1 - gy);
                    let id = (ix * ix + iy * iy).sqrt();
                    if id < ir {
                        let t = ((iy / ir) * 0.5 + 0.5).clamp(0.0, 1.0);
                        c = mix(shade(eye, 0.55), shade(eye, 1.3), t);
                        // ring and pupil
                        if id > ir - 0.22 {
                            c = shade(eye, 0.45);
                        }
                        let pr = if e == expr::SCARED { 0.42 } else { 0.72 };
                        let pupil = if shape == 5 { ix.abs() < 0.3 && iy.abs() < ir * 0.8 } else { id < pr };
                        if pupil {
                            c = [0.05, 0.04, 0.06];
                        }
                    }
                    // catch lights
                    let hx = cx + out_dir * -0.55 - out_dir * 0.0;
                    let h1 = ((u - gx - (hx + 0.45 * -out_dir)).powi(2) + (v - gy - (cy - 0.75 - pdy)).powi(2)).sqrt();
                    let h2 = ((u - gx - (cx + out_dir * 0.55)).powi(2) + (v - gy - (cy + 0.75 - pdy)).powi(2)).sqrt();
                    if h1 < 0.48 || h2 < 0.22 {
                        c = [1.0, 1.0, 1.0];
                    }
                    // sleepy: a relaxed lid covers the top of the eye
                    if shape == 3 && dy < -b * 0.2 {
                        c = shade(skin, 0.9);
                        if dy > -b * 0.2 - 0.35 {
                            c = lash;
                        }
                    }
                    // heavy lid (angry) and cheek push (happy)
                    if e == expr::ANGRY {
                        let lid = cy - b + 1.3 + (dx * -out_dir) * 0.35;
                        if v < lid {
                            c = shade(skin, 0.86);
                        }
                    }
                    if e == expr::HAPPY {
                        // cheeks push up: the lower part of the eye is hidden behind a curved lid
                        let cheek = cy + b * 0.35 - (dx / a).powi(2) * 0.6;
                        if v > cheek + 0.22 {
                            c = base;
                        } else if v > cheek - 0.05 {
                            c = mix(base, shade(skin, 0.7), 0.7);
                        }
                    }
                }
                // upper lash line, thicker at the outer corner, with a little wing
                if dy < 0.25 && en >= 0.92 && en < 1.0 + 0.3 + 0.15 * (dx * out_dir / a).max(0.0) {
                    c = lash;
                }
                if seg(u, v, (cx + out_dir * (a - 0.15), cy - 0.35 - tilt), (cx + out_dir * (a + 0.75), cy - 1.05 - tilt * 1.3)) < 0.27 {
                    c = lash;
                }
                // long lashes: three little strokes over the outer half
                if shape == 6 {
                    for k in 0..3 {
                        let f = 0.25 + k as f32 * 0.28;
                        let bx = cx + out_dir * a * f;
                        let by = cy - b * (1.0 - f * f).max(0.0).sqrt() - 0.1;
                        if seg(u, v, (bx, by), (bx + out_dir * 0.55, by - 0.85)) < 0.2 {
                            c = lash;
                        }
                    }
                }
                // lower lid: a soft line
                if dy > 0.4 && en >= 0.97 && en < 1.12 && e != expr::HAPPY {
                    c = mix(c, shade(skin, 0.75), 0.6);
                }
            }
            // brows: tapered strokes sloped by the expression
            let (ix, ox) = (cx - out_dir * 2.5, cx + out_dir * 2.7);
            let lift = if e == expr::LOOK_UP { 0.4 } else { 0.0 } + if look.brows == 6 { 0.7 } else { 0.0 } + oy.min(0.0);
            let (bi, bo) = if look.brows == 4 { ((brow_in + brow_out) * 0.5, (brow_in + brow_out) * 0.5) } else { (brow_in, brow_out) };
            let along = ((u - ix) / (ox - ix)).clamp(0.0, 1.0);
            // arched brows bow upwards in the middle
            let vv = if look.brows == 3 { v + 0.85 * (along * std::f32::consts::PI).sin() } else { v };
            let d = seg(u, vv, (ix, bi - lift), (ox, bo - lift));
            let thick = match look.brows {
                1 => 1.1 - 0.35 * along,
                2 => 0.38,
                5 => 1.0 + (hash(cell.0 as i32, cell.1 as i32, 917) - 0.5) * 0.5,
                7 => -1.0,
                _ => 0.75 - 0.3 * along,
            };
            if d < thick {
                c = shade(hair, if look.brows == 5 { 0.6 + hash(cell.0 as i32, cell.1 as i32, 918) * 0.25 } else { 0.72 });
            }
        }

        // ---- nose: a soft shadow under a highlight
        let nshadow = [0.5, 0.3, 0.24];
        match look.nose {
            1 => {
                let nd = ((u - 10.0) / 0.5).powi(2) + ((v - 15.4) / 0.3).powi(2);
                if nd < 1.0 {
                    c = mix(c, nshadow, 0.3 * (1.0 - nd));
                }
            }
            2 => {
                if seg(u, v, (10.55, 12.6), (10.85, 15.2)) < 0.26 {
                    c = mix(c, nshadow, 0.22);
                }
                let nd = ((u - 10.0) / 0.9).powi(2) + ((v - 15.6) / 0.42).powi(2);
                if nd < 1.0 {
                    c = mix(c, nshadow, 0.35 * (1.0 - nd));
                }
            }
            3 => {
                let nd = ((u - 10.0) / 1.5).powi(2) + ((v - 15.5) / 0.5).powi(2);
                if nd < 1.0 {
                    c = mix(c, nshadow, 0.22 * (1.0 - nd));
                }
                for nx in [9.0f32, 11.0] {
                    if ((u - nx) / 0.4).powi(2) + ((v - 15.65) / 0.28).powi(2) < 1.0 {
                        c = mix(c, nshadow, 0.55);
                    }
                }
            }
            4 => {
                if v > 13.4 && v < 15.8 && (u - 10.0).abs() < (v - 13.4) * 0.45 {
                    c = mix(c, nshadow, 0.12 + 0.18 * ((v - 13.4) / 2.4));
                }
                if (u - 10.0).abs() < 0.9 && (v - 15.75).abs() < 0.2 {
                    c = mix(c, nshadow, 0.4);
                }
            }
            _ => {
                let nd = ((u - 10.0) / 0.95).powi(2) + ((v - 15.55) / 0.45).powi(2);
                if nd < 1.0 {
                    c = mix(c, nshadow, 0.32 * (1.0 - nd));
                }
                if ((u - 9.7) / 0.5).powi(2) + ((v - 14.5) / 0.55).powi(2) < 1.0 {
                    c = mix(c, shade(skin, 1.15), 0.5);
                }
                // freckles over the nose and cheeks
                if look.nose == 5 {
                    for (fx, fy) in [(5.0f32, 14.6f32), (6.4, 15.3), (4.2, 15.6), (7.4, 14.4), (12.6, 14.4), (13.6, 15.3), (15.8, 15.6), (15.0, 14.6), (9.2, 13.9), (10.8, 13.9)] {
                        if ((u - fx).powi(2) + (v - fy).powi(2)).sqrt() < 0.3 {
                            c = mix(c, [0.55, 0.32, 0.2], 0.55);
                        }
                    }
                }
                // rosy: a warm nose tip and cheeks
                if look.nose == 6 {
                    let rd = ((u - 10.0) / 1.0).powi(2) + ((v - 15.0) / 0.7).powi(2);
                    if rd < 1.0 {
                        c = mix(c, [1.0, 0.45, 0.45], 0.25 * (1.0 - rd));
                    }
                    for bx in [4.6f32, 15.4] {
                        let d = ((u - bx) / 1.6).powi(2) + ((v - 15.6) / 0.9).powi(2);
                        if d < 1.0 {
                            c = mix(c, [1.0, 0.42, 0.45], 0.3 * (1.0 - d));
                        }
                    }
                }
            }
        }

        // ---- mouth
        let lip = [0.55, 0.2, 0.19];
        let dark = [0.3, 0.07, 0.09];
        let k = ((u - 10.0) / 2.0).clamp(-1.6, 1.6);
        match e {
            expr::HAPPY => {
                // smile: open crescent
                let top = 16.9 - 0.25 * k * k;
                let bot = 17.4 + 1.0 * (1.0 - k * k).max(0.0);
                if (u - 10.0).abs() < 2.2 && v > top && v < bot {
                    c = dark;
                    if v < top + 0.45 {
                        c = [0.96, 0.95, 0.92];
                    }
                    if v > bot - 0.5 && (u - 10.0).abs() < 1.0 {
                        c = [0.85, 0.42, 0.45];
                    }
                }
            }
            expr::TALK => {
                let m = ((u - 10.0) / 1.7).powi(2) + ((v - 17.6) / 1.1).powi(2);
                if m < 1.0 {
                    c = dark;
                    if v < 16.95 {
                        c = [0.95, 0.93, 0.9];
                    }
                    if v > 18.1 {
                        c = [0.85, 0.42, 0.45];
                    }
                }
            }
            expr::TALK_HALF => {
                let m = ((u - 10.0) / 1.6).powi(2) + ((v - 17.45) / 0.6).powi(2);
                if m < 1.0 {
                    c = dark;
                    if v < 17.15 {
                        c = [0.95, 0.93, 0.9];
                    }
                } else if m < 1.35 && v > 17.45 {
                    c = mix(c, lip, 0.4);
                }
            }
            expr::SURPRISED => {
                let m = ((u - 10.0) / 0.95).powi(2) + ((v - 17.6) / 1.15).powi(2);
                if m < 1.0 {
                    c = dark;
                } else if m < 1.45 {
                    c = mix(c, lip, 0.45);
                }
            }
            expr::ANGRY | expr::SAD => {
                // frown
                let y = 17.0 + 0.45 * k * k;
                if (u - 10.0).abs() < 2.0 && (v - y).abs() < 0.3 {
                    c = mix(skin, lip, 0.8);
                }
            }
            expr::SCARED => {
                let y = 17.4 + 0.3 * ((u - 10.0) * 2.6).sin();
                if (u - 10.0).abs() < 2.1 && (v - y).abs() < 0.28 {
                    c = mix(skin, dark, 0.75);
                }
            }
            expr::SLEEP => {
                if (u - 10.0).abs() < 1.0 && (v - 17.5).abs() < 0.25 {
                    c = mix(skin, lip, 0.5);
                }
            }
            _ => {
                let du = u - 10.0;
                match look.mouth {
                    1 => {
                        // neutral: a straight line
                        if du.abs() < 1.8 && (v - 17.4).abs() < 0.24 {
                            c = mix(skin, lip, 0.7);
                        }
                    }
                    2 => {
                        // grin: an open smile with teeth
                        let top = 16.9 - 0.25 * k * k;
                        let bot = 17.3 + 0.8 * (1.0 - k * k).max(0.0);
                        if du.abs() < 2.1 && v > top && v < bot {
                            c = if v < top + 0.5 { [0.96, 0.95, 0.92] } else { dark };
                        }
                    }
                    3 => {
                        // smirk: one corner up
                        let s = (du / 2.0).clamp(-1.0, 1.0);
                        let y = 17.45 - 0.45 * s.max(0.0).powi(2) - 0.08 * s;
                        if du.abs() < 2.0 && (v - y).abs() < 0.25 {
                            c = mix(skin, lip, 0.75);
                        }
                    }
                    4 => {
                        // full lips
                        let m = (du / 2.1).powi(2) + ((v - 17.35) / 0.75).powi(2);
                        if m < 1.0 {
                            c = mix(skin, [0.72, 0.28, 0.3], 0.75);
                            if (v - (17.3 + 0.1 * (1.0 - k * k).max(0.0))).abs() < 0.15 {
                                c = mix(skin, dark, 0.7);
                            }
                        }
                    }
                    5 => {
                        // small mouth
                        let y = 17.4 - 0.12 * (1.0 - (du / 1.0).powi(2)).max(0.0);
                        if du.abs() < 1.0 && (v - y).abs() < 0.24 {
                            c = mix(skin, lip, 0.75);
                        }
                    }
                    6 => {
                        // smile with two little fangs
                        let y = 17.4 - 0.22 * (1.0 - k * k).max(0.0) + 0.1;
                        if du.abs() < 2.0 && (v - y).abs() < 0.26 {
                            c = mix(skin, lip, 0.8);
                        }
                        for fx in [-0.9f32, 0.9] {
                            if v > y + 0.2 && v < y + 0.95 && (u - 10.0 - fx).abs() < 0.32 * (1.0 - (v - y - 0.2) / 0.75) {
                                c = [0.97, 0.96, 0.94];
                            }
                        }
                    }
                    7 => {
                        // pout: a small round mouth
                        let m = (du / 0.9).powi(2) + ((v - 17.5) / 0.55).powi(2);
                        if m < 1.0 {
                            c = mix(skin, [0.7, 0.3, 0.32], 0.8);
                            if m < 0.25 {
                                c = mix(c, dark, 0.5);
                            }
                        }
                    }
                    _ => {
                        // gentle closed smile
                        let y = 17.4 - 0.22 * (1.0 - k * k).max(0.0) + 0.1;
                        if du.abs() < 2.0 && (v - y).abs() < 0.26 {
                            c = mix(skin, lip, 0.75 - 0.25 * (du.abs() / 2.0));
                        }
                        if du.abs() < 1.2 && v > y + 0.3 && v < y + 0.65 {
                            c = mix(c, shade(skin, 0.85), 0.5);
                        }
                    }
                }
            }
        }
        c
    }

    /// one animal eye (top-left texel at ex, ey, size sz) for the current expression
    #[allow(clippy::too_many_arguments)]
    fn paint_animal_eye(&self, c: Rgb, x: i32, y: i32, ex: i32, ey: i32, sz: i32, f: usize, front: bool) -> Rgb {
        let e = self.expr;
        let black = [0.07, 0.05, 0.05];
        let inside = x >= ex && x < ex + sz && y >= ey && y < ey + sz;
        let closed = e == expr::BLINK || e == expr::SLEEP;
        if closed {
            if y == ey + sz - 1 && x >= ex && x < ex + sz {
                return mix(c, black, 0.8);
            }
            return c;
        }
        let wide = e == expr::SCARED || e == expr::SURPRISED;
        if wide && !inside && x >= ex - 1 && x <= ex + sz && y >= ey - 1 && y <= ey + sz {
            return [0.95, 0.93, 0.9];
        }
        if e == expr::ANGRY && y == ey - 1 && x >= ex - 1 && x <= ex + sz {
            return mix(c, black, 0.7);
        }
        if inside {
            // highlight towards the front-top
            let hx = if front { ex } else if f == 0 { ex + sz - 1 } else { ex };
            if sz > 1 && x == hx && y == ey && !wide {
                return [0.95, 0.95, 0.95];
            }
            return black;
        }
        c
    }

    /// human face, 20 x 20 texels, for the current expression
    fn paint_face(&self, base: Rgb, x: usize, y: usize, n: f32) -> Rgb {
        let look = self.look;
        let e = self.expr;
        let skin = rgb(SKINS[look.skin as usize].1);
        let hair = rgb(HAIR_COLORS[look.hair_col as usize].1);
        let eye = rgb(EYE_COLORS[look.eyes as usize].1);
        let lash = mix(hair, [0.08, 0.06, 0.07], 0.75);
        let mut c = base;
        let (xi, yi) = (x as i32, y as i32);
        // per-expression parameters
        let closed = e == expr::BLINK || e == expr::SLEEP;
        let wide = e == expr::SURPRISED || e == expr::SCARED;
        let lid = e == expr::ANGRY; // heavy upper lid
        let squint = e == expr::HAPPY; // cheeks push the lower lid up
        let (brow_in, brow_out) = match e {
            expr::SURPRISED => (3, 3),
            expr::SCARED => (3, 5),
            expr::ANGRY => (7, 4),
            expr::SAD => (3, 6),
            expr::HAPPY => (5, 4),
            expr::SLEEP => (6, 6),
            _ => (6, 5),
        };
        let pupil_dy = match e {
            expr::SAD => 1,
            _ => 0,
        };
        for (ex, inner_right) in [(4usize, true), (11usize, false)] {
            let (top, bot) = if wide { (8usize, 14usize) } else { (9usize, 13usize) };
            if !closed && y >= top && y <= bot && x >= ex && x < ex + 5 {
                let lx = x - ex;
                let ly = y - top;
                let iris = (1..=3).contains(&lx) && ly >= if wide { 1 } else { 0 } && y + if wide { 1 } else { 0 } <= bot;
                c = [0.96, 0.95, 0.93];
                if iris {
                    let k = [0.62, 0.85, 1.0, 1.12, 1.25, 1.3, 1.3][ly.min(6)];
                    c = shade(eye, k);
                    let pupil_x = ex + 2;
                    let py = 10 + pupil_dy + if wide { 1 } else { 0 };
                    let small = e == expr::SCARED;
                    if x == pupil_x && (y as i32 == py as i32 || (!small && y as i32 == py as i32 + 1)) {
                        c = [0.06, 0.05, 0.08];
                    }
                    let hi_x = if inner_right { ex + 1 } else { ex + 3 };
                    if x == hi_x && y == top + if wide { 2 } else { 1 } {
                        c = [1.0, 1.0, 1.0];
                    }
                }
                if y == bot && !iris {
                    c = mix(c, skin, 0.4);
                }
                if lid && y <= 10 {
                    c = shade(skin, 0.82);
                }
                if squint && y == bot {
                    c = shade(skin, 1.02);
                }
            }
            // lash line
            let lash_y = if lid { 11 } else if wide { 7 } else { 8 };
            let wing_x = if inner_right { ex as i32 - 1 } else { ex as i32 + 5 };
            if !closed && ((y == lash_y && x >= ex && x < ex + 5) || (y == lash_y + 1 && xi == wing_x)) {
                c = lash;
            }
            if closed {
                // closed eye: a soft curve (sleep curves down, blink is straight)
                let mid = (2..=2).contains(&(x as i32 - ex as i32));
                let row = if e == expr::SLEEP && !mid { 10 } else { 11 };
                if x >= ex && x < ex + 5 && y == row {
                    c = lash;
                }
                if e == expr::SLEEP && x >= ex + 1 && x < ex + 4 && y == 11 {
                    c = lash;
                }
            }
            // brows: thick, sloped by the expression
            let bx0 = if inner_right { ex as i32 - 1 } else { ex as i32 };
            if xi >= bx0 && xi < bx0 + 6 {
                let k = (xi - bx0) as f32 / 5.0;
                let tin = if inner_right { k } else { 1.0 - k }; // 1 at the inner end
                let by = (brow_out as f32 + (brow_in - brow_out) as f32 * tin).round() as i32;
                if yi == by || yi == by - 1 {
                    c = shade(hair, 0.75);
                }
            }
        }
        // nose
        if (x == 9 || x == 10) && y == 15 {
            c = mix(skin, [0.55, 0.32, 0.25], 0.35);
        }
        if x == 9 && y == 14 {
            c = shade(skin, 1.12);
        }
        // mouth
        let lip = [0.5, 0.18, 0.16];
        let dark = [0.32, 0.08, 0.1];
        match e {
            expr::HAPPY => {
                if (y == 17 && (9..=10).contains(&x)) || (y == 16 && (x == 8 || x == 11)) {
                    c = mix(skin, lip, 0.7);
                }
                if y == 16 && (x == 7 || x == 12) {
                    c = mix(skin, lip, 0.3);
                }
            }
            expr::TALK => {
                if (16..=18).contains(&y) && (8..=11).contains(&x) {
                    c = dark;
                    if y == 18 && (9..=10).contains(&x) {
                        c = [0.85, 0.42, 0.45];
                    }
                    if y == 16 && (9..=10).contains(&x) {
                        c = [0.95, 0.93, 0.9];
                    }
                }
            }
            expr::SURPRISED => {
                if (16..=18).contains(&y) && (9..=10).contains(&x) {
                    c = dark;
                }
                if y == 17 && (x == 8 || x == 11) {
                    c = mix(skin, lip, 0.6);
                }
            }
            expr::ANGRY | expr::SAD => {
                if (y == 16 && (9..=10).contains(&x)) || (y == 17 && (x == 8 || x == 11)) {
                    c = mix(skin, lip, 0.7);
                }
            }
            expr::SCARED => {
                if (y == 17 && (x == 8 || x == 10)) || (y == 16 && (x == 9 || x == 11)) {
                    c = mix(skin, dark, 0.7);
                }
            }
            expr::SLEEP => {
                if y == 17 && (9..=10).contains(&x) {
                    c = mix(skin, lip, 0.45);
                }
            }
            _ => {
                if y == 17 && (8..=11).contains(&x) {
                    c = mix(skin, lip, if x == 8 || x == 11 { 0.35 } else { 0.6 });
                }
            }
        }
        // blush (stronger when happy, none when scared)
        let blush = match e {
            expr::HAPPY => 0.25,
            expr::SCARED | expr::ANGRY => 0.0,
            expr::SLEEP => 0.16,
            _ => 0.12,
        };
        if (15..=16).contains(&y) && ((3..=5).contains(&x) || (14..=16).contains(&x)) {
            c = mix(c, [1.0, 0.55, 0.55], blush);
        }
        if e == expr::ANGRY && (y == 15) && ((3..=5).contains(&x) || (14..=16).contains(&x)) {
            c = mix(c, [0.9, 0.3, 0.3], 0.18);
        }
        let mouth_rows = |y: usize, x: usize| (16..=18).contains(&y) && (7..=12).contains(&x);
        match look.facial {
            1 if y >= 15 && (x + y) % 2 == 0 && !mouth_rows(y, x) => c = mix(c, shade(hair, 0.7), 0.45),
            2 if y == 15 && (6..=13).contains(&x) => c = shade(hair, 0.9),
            3 if y >= 15 && !mouth_rows(y, x) => c = shade(hair, 0.85 + n * 0.15),
            _ => {}
        }
        c
    }
}

/// builds the textured model for a look (done once per look, then posed every frame)
pub fn make_skin(look: &Look) -> Skin {
    let mut b = Builder { look, img: vec![[0.0, 0.0, 0.0]; TW * TH], x: 0, y: 0, row: 0, parts: Vec::new(), seed: 7, expr: 0 };
    let skin = rgb(SKINS[look.skin as usize].1);
    let hair = rgb(HAIR_COLORS[look.hair_col as usize].1);
    let top = rgb(CLOTH[look.top_col as usize].1);
    let pants = rgb(CLOTH[look.pants_col as usize].1);
    let boots = rgb(CLOTH[look.shoes_col as usize].1);
    let acc = rgb(CLOTH[look.acc_col as usize].1);
    let leather = rgb(0x5a3a22);
    let undershirt = rgb(0xe9dcc0);
    let gold = rgb(0xe2b54a);
    let dk = |c: Rgb, k: f32| shade(c, k);
    use Bone::*;
    use Deco as Dc;
    use Kind::*;

    // ---- head (pivot at the neck)
    b.bx(Head, [-5.0, 0.0, -4.6], [5.0, 10.0, 4.6], Flesh, skin, Dc::Face);
    // ears
    if look.ears == 1 {
        for side in [-1.0f32, 1.0] {
            let m = Mat4::from_translation(Vec3::new(side * 4.9, 5.0, 0.6)) * Mat4::from_rotation_z(side * 0.5);
            let (a, c) = if side < 0.0 { ([-4.4, -0.9, -0.5], [0.0, 1.3, 1.0]) } else { ([0.0, -0.9, -0.5], [4.4, 1.3, 1.0]) };
            b.part(Head, m, a, c, Flesh, skin, Dc::None);
        }
    } else {
        b.bx(Head, [-5.6, 3.4, -0.6], [-5.0, 6.0, 1.0], Flesh, skin, Dc::None);
        b.bx(Head, [5.0, 3.4, -0.6], [5.6, 6.0, 1.0], Flesh, skin, Dc::None);
    }
    if look.facial == 3 {
        b.bx(Head, [-5.1, -1.6, -5.0], [5.1, 1.4, -3.2], Hair, hair, Dc::Bangs);
        b.bx(Head, [-5.2, -0.6, -4.7], [-4.7, 4.4, 0.8], Hair, hair, Dc::None);
        b.bx(Head, [4.7, -0.6, -4.7], [5.2, 4.4, 0.8], Hair, hair, Dc::None);
    }

    // ---- hair
    let style = look.hair;
    let has_cap = !matches!(style, 4 | 7);
    if has_cap {
        b.bx(Head, [-5.4, 7.8, -4.95], [5.4, 10.9, 4.95], Hair, hair, Dc::None); // top
        let back_low = match style {
            2 => -4.5,
            3 | 5 => 3.0,
            _ => 2.2,
        };
        b.bx(Head, [-5.4, back_low, 3.5], [5.4, 10.6, 5.2], Hair, hair, Dc::Bangs); // back
        // side strands: in front of the ears and behind them
        let side_low = if style == 2 { -1.0 } else { 3.6 };
        for side in [-1.0f32, 1.0] {
            let (x0, x1) = if side < 0.0 { (-5.55, -4.85) } else { (4.85, 5.55) };
            b.bx(Head, [x0, side_low, -4.6], [x1, 10.4, -1.0], Hair, hair, Dc::Bangs);
            b.bx(Head, [x0, side_low + 1.0, 1.2], [x1, 10.4, 4.9], Hair, hair, Dc::Bangs);
        }
        if style != 6 {
            // bangs: strands of different lengths over the forehead
            let strands = [(-5.3, -2.9, 7.0), (-3.1, -0.7, 7.8), (-0.9, 1.7, 7.2), (1.5, 3.5, 8.0), (3.3, 5.3, 6.8)];
            for (i, (x0, x1, low)) in strands.iter().enumerate() {
                let z0 = -5.35 + (i % 2) as f32 * 0.1;
                b.bx(Head, [*x0, *low, z0], [*x1, 10.6, -4.4], Hair, if i % 2 == 0 { hair } else { dk(hair, 0.93) }, Dc::Bangs);
            }
        }
    }
    match style {
        1 => {
            for (i, (x, z)) in [(-3.0f32, -2.4f32), (0.2, -2.9), (3.1, -2.2), (-2.6, 1.2), (1.6, 0.8), (-0.4, 3.4), (3.3, 2.9)].iter().enumerate() {
                let tilt = Vec3::new(*x, 0.0, *z).normalize_or_zero();
                let m = Mat4::from_translation(Vec3::new(*x, 10.2, *z)) * Mat4::from_rotation_z(-tilt.x * 0.5) * Mat4::from_rotation_x(tilt.z * 0.5);
                let hgt = 3.0 + (i % 3) as f32 * 0.7;
                b.part(Head, m, [-1.4, -0.6, -1.4], [1.4, hgt, 1.4], Hair, if i % 2 == 0 { hair } else { shade(hair, 1.08) }, Dc::None);
            }
        }
        2 => {
            b.bx(Head, [-5.45, -4.9, 4.0], [5.45, -3.9, 5.4], Hair, dk(hair, 0.9), Dc::Bangs);
        }
        3 => {
            b.bx(Head, [-1.2, 5.6, 5.1], [1.2, 7.6, 6.1], Leather, leather, Dc::None);
            b.bx(Tail, [-1.5, -9.0, -0.2], [1.5, 0.0, 2.4], Hair, hair, Dc::Bangs);
            b.bx(Tail, [-1.0, -10.6, 0.1], [1.0, -8.8, 2.0], Hair, shade(hair, 1.05), Dc::Bangs);
        }
        4 => {
            b.bx(Head, [-1.4, 8.4, -4.8], [1.4, 13.4, 5.2], Hair, hair, Dc::Bangs);
            b.bx(Head, [-5.1, 8.0, -4.5], [-1.4, 10.1, 4.7], Flesh, dk(skin, 0.9), Dc::None);
            b.bx(Head, [1.4, 8.0, -4.5], [5.1, 10.1, 4.7], Flesh, dk(skin, 0.9), Dc::None);
        }
        5 => {
            b.bx(Head, [-2.5, 10.2, 0.2], [2.5, 14.2, 4.6], Hair, hair, Dc::Bangs);
            b.bx(Head, [-2.6, 10.4, 0.1], [2.6, 11.2, 4.7], Leather, acc, Dc::None);
        }
        6 => {
            let m = Mat4::from_translation(Vec3::new(0.0, 9.8, -4.5)) * Mat4::from_rotation_x(-0.5);
            b.part(Head, m, [-5.4, -1.0, -1.4], [5.4, 2.8, 5.4], Hair, hair, Dc::None);
            b.part(Head, m, [-4.4, 2.2, -1.2], [4.4, 3.9, 4.2], Hair, shade(hair, 1.08), Dc::None);
        }
        _ => {}
    }
    if look.facial == 2 {
        b.bx(Head, [-2.4, 1.6, -4.95], [-1.4, 2.6, -4.6], Hair, hair, Dc::None);
        b.bx(Head, [1.4, 1.6, -4.95], [2.4, 2.6, -4.6], Hair, hair, Dc::None);
    }
    match look.acc {
        3 => {
            let fr = rgb(0x26262e);
            for side in [-1.0f32, 1.0] {
                let ex = side * 2.75;
                b.bx(Head, [ex - 2.0, 2.9, -5.05], [ex + 2.0, 3.4, -4.75], Plain, fr, Dc::None);
                b.bx(Head, [ex - 2.0, 6.0, -5.05], [ex + 2.0, 6.5, -4.75], Plain, fr, Dc::None);
                b.bx(Head, [ex - 2.0, 2.9, -5.05], [ex - 1.5, 6.5, -4.75], Plain, fr, Dc::None);
                b.bx(Head, [ex + 1.5, 2.9, -5.05], [ex + 2.0, 6.5, -4.75], Plain, fr, Dc::None);
                b.bx(Head, [side * 5.2 - 0.3, 5.6, -4.9], [side * 5.2 + 0.3, 6.1, 1.5], Plain, fr, Dc::None);
            }
            b.bx(Head, [-0.75, 5.3, -5.05], [0.75, 5.8, -4.75], Plain, fr, Dc::None);
        }
        4 => {
            b.bx(Head, [-5.6, 7.2, -5.45], [5.6, 8.6, 5.3], Cloth, acc, Dc::None);
        }
        // Christmas event only (not in the editor): Santa hat and elf hat
        6 => b.xmas_hat(Head, [0.0, 9.6, 0.0], 1.0, rgb(0xc8282c), rgb(0xf4f1ea)),
        7 => b.xmas_hat(Head, [0.0, 9.6, 0.0], 1.0, rgb(0x2f8a3c), rgb(0xe0b83a)),
        _ => {}
    }

    // ---- body
    let tunic = look.top == 0;
    let deco = match look.top {
        0 => Dc::Tunic,
        1 => Dc::TShirt,
        2 => Dc::Hoodie,
        _ => Dc::Jacket,
    };
    b.bx(Body, [-4.0, 10.2, -2.2], [4.0, 19.2, 2.2], Cloth, top, deco);
    b.bx(Body, [-1.5, 18.8, -1.5], [1.5, 20.4, 1.5], Flesh, skin, Dc::None); // neck
    if tunic {
        b.bx(Body, [-4.35, 6.8, -2.5], [4.35, 10.6, 2.5], Cloth, top, Dc::Hem);
    }
    if look.top == 2 {
        b.bx(Body, [-3.5, 17.0, 1.9], [3.5, 20.6, 3.6], Cloth, dk(top, 0.85), Dc::None); // hood
    }
    if look.top != 2 {
        b.bx(Body, [-4.4, 9.8, -2.6], [4.4, 11.4, 2.6], Leather, leather, Dc::Belt);
        b.bx(Body, [-1.2, 9.9, -2.85], [1.2, 11.3, -2.55], Metal, gold, Dc::Buckle);
        if tunic {
            b.bx(Body, [2.4, 8.0, -2.9], [4.0, 10.0, -2.2], Leather, dk(leather, 1.05), Dc::None); // pouch
        }
    }
    match look.acc {
        1 => {
            b.bx(Body, [-3.6, 18.2, -2.9], [3.6, 20.4, 2.9], Cloth, acc, Dc::Hem);
            b.bx(Body, [0.6, 13.2, -3.1], [2.6, 18.4, -2.55], Cloth, acc, Dc::Hem);
        }
        2 => {
            b.bx(Body, [-3.4, 11.0, 2.3], [3.4, 18.4, 5.4], Leather, acc, Dc::None);
            b.bx(Body, [-3.5, 15.6, 2.2], [3.5, 18.6, 5.6], Leather, dk(acc, 0.85), Dc::Belt);
            b.bx(Body, [-0.6, 14.6, 5.4], [0.6, 15.8, 5.7], Metal, gold, Dc::None);
            for side in [-1.0f32, 1.0] {
                b.bx(Body, [side * 2.4 - 0.55, 10.8, -2.45], [side * 2.4 + 0.55, 19.3, -2.25], Leather, leather, Dc::None);
            }
        }
        5 => {
            b.bx(Cape, [-4.6, -16.0, 0.0], [4.6, 0.0, 0.8], Cloth, acc, Dc::Hem);
            b.bx(Cape, [-4.7, -0.6, -0.3], [4.7, 0.6, 1.0], Cloth, dk(acc, 0.8), Dc::None);
            b.bx(Cape, [-0.7, -0.8, -3.0], [0.7, 0.8, -2.2], Metal, gold, Dc::None);
        }
        _ => {}
    }

    // ---- legs and boots (pivot at the hip)
    for bone in [LegL, LegR] {
        b.bx(bone, [-1.6, -10.4, -1.6], [1.6, 0.4, 1.6], Cloth, pants, Dc::Pants);
        b.bx(bone, [-2.05, -15.0, -2.55], [2.05, -9.6, 2.05], Leather, boots, Dc::Boot);
        b.bx(bone, [-2.15, -15.5, -2.75], [2.15, -14.8, 2.15], Leather, boots, Dc::Sole);
    }

    // ---- arms (pivot at the shoulder)
    let short = look.top == 1;
    for bone in [ArmL, ArmR] {
        if short {
            b.bx(bone, [-1.6, -3.4, -1.6], [1.6, 0.8, 1.6], Cloth, top, Dc::Hem);
            b.bx(bone, [-1.35, -8.0, -1.35], [1.35, -3.2, 1.35], Flesh, skin, Dc::None);
        } else {
            b.bx(bone, [-1.6, -5.0, -1.6], [1.6, 0.8, 1.6], Cloth, top, if tunic { Dc::Hem } else { Dc::None });
            let fore = if tunic { undershirt } else { dk(top, 0.95) };
            b.bx(bone, [-1.4, -8.0, -1.4], [1.4, -4.8, 1.4], Cloth, fore, Dc::None);
        }
        if look.gloves == 1 {
            b.bx(bone, [-1.85, -11.4, -1.85], [1.85, -7.2, 1.85], Leather, boots, Dc::Glove);
            b.bx(bone, [-2.0, -8.2, -2.0], [2.0, -6.9, 2.0], Leather, shade(boots, 1.12), Dc::None);
        } else {
            b.bx(bone, [-1.6, -10.8, -1.6], [1.6, -7.8, 1.6], Flesh, skin, Dc::None);
            b.bx(bone, [-0.6, -10.0, -2.2], [0.6, -8.4, -1.6], Flesh, skin, Dc::None); // thumb
        }
    }
    // first-person sleeve extension
    let ext = if short { skin } else if tunic { undershirt } else { dk(top, 0.95) };
    b.bx(FpExt, [-1.4, 0.4, -1.4], [1.4, 14.6, 1.4], if short { Flesh } else { Cloth }, ext, Dc::None);

    let mut rgba = vec![0u8; TW * TH * 4];
    for (i, c) in b.img.iter().enumerate() {
        let lin = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        rgba[i * 4] = lin(c[0]);
        rgba[i * 4 + 1] = lin(c[1]);
        rgba[i * 4 + 2] = lin(c[2]);
        rgba[i * 4 + 3] = 255;
    }
    let used = b.y + b.row;
    Skin { w: TW, h: TH, rgba, parts: b.parts, used }
}

/// mouth shape while speaking: changes ~10 times a second between open, half open and
/// closed in an irregular, syllable-like pattern, with short pauses between "words"
pub fn talk_expr(t: f32, seed: f32) -> u8 {
    let k = (t * 10.0 + seed * 3.1).floor() as i32;
    let word = (t * 2.6 + seed).floor() as i32;
    if hash(word, seed as i32, 811) < 0.22 && hash(k, 1, 812) < 0.7 {
        return expr::NEUTRAL; // pause between words
    }
    let h = hash(k, seed as i32, 813);
    if h < 0.2 {
        expr::NEUTRAL
    } else if h < 0.6 {
        expr::TALK_HALF
    } else {
        expr::TALK
    }
}

/// eyes that move: with a neutral face the character now and then glances to the side, up
/// or down for a moment. `roam` 0..1 is how restless the eyes are (0 = always straight ahead,
/// 1 = looking around a lot, e.g. a player who has been away from the keyboard). Blinks on top
pub fn eye_expr(t: f32, seed: f32, roam: f32, e: u8) -> u8 {
    if e != expr::NEUTRAL || roam <= 0.0 {
        return blink_expr(t, e);
    }
    let period = 3.2 - 1.4 * roam;
    let tt = t + seed * 1.37;
    let k = (tt / period).floor();
    let ph = tt - k * period;
    let r = hash(k as i32, seed as i32, 4242);
    let mut out = e;
    if r < 0.15 + 0.75 * roam {
        // a glance: starts a little into the window and lasts ~0.6-1.6 s
        let start = 0.2 + hash(k as i32, seed as i32, 17) * 0.4;
        let len = 0.6 + hash(k as i32, seed as i32, 29) * (0.4 + 0.6 * roam);
        if ph > start && ph < start + len {
            let d = hash(k as i32, seed as i32, 53);
            out = if d < 0.36 {
                expr::LOOK_L
            } else if d < 0.72 {
                expr::LOOK_R
            } else if d < 0.86 {
                expr::LOOK_UP
            } else {
                expr::LOOK_DOWN
            };
        }
    }
    blink_expr(t, out)
}

/// natural blinking on top of an expression: closes the eyes for ~0.12 s every few seconds
pub fn blink_expr(t: f32, e: u8) -> u8 {
    if e == expr::SLEEP || e == expr::BLINK {
        return e;
    }
    let period = 3.7;
    let k = (t / period).floor();
    let off = hash(k as i32, 0, 77) * 1.8;
    let ph = t - k * period;
    if ph > off && ph < off + 0.13 {
        expr::BLINK
    } else {
        e
    }
}

/// what a character holds in the right hand (`Pose::hold`)
pub mod hold {
    pub const NONE: u8 = 0;
    pub const BLOCK: u8 = 1;
    pub const TORCH: u8 = 2;
    pub const SWORD: u8 = 3;
    pub const TOOL: u8 = 4;
    pub const BOW: u8 = 5;
    pub const ITEM: u8 = 6;
    pub const SHIELD: u8 = 7;
}

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub walk: f32,   // walk cycle phase
    pub amount: f32, // 0 = standing, 1 = full stride
    pub swing: f32,  // right arm punch 0..1
    pub pitch: f32,  // head pitch (radians, + = looking up)
    pub time: f32,   // idle breathing
    pub expr: u8,
    pub head_yaw: f32, // head turn relative to the body (radians)
    pub graze: f32,    // 0..1 head lowered to the ground
    pub lie: f32,      // 0..1 lying down (animals)
    pub alert: f32,    // 0..1 tail up / ears up
    pub wave: f32,     // 0..1 waving hand
    pub run: f32,      // 0..1 sprinting: longer strides, forward lean, pumping arms
    pub air: f32,      // >0 going up after a jump, <0 falling, 0 on the ground
    pub turn: f32,     // 0..1 shuffling the feet while turning on the spot
    pub turn_phase: f32,
    pub swim: f32, // 0..1 swimming
    /// small idle action (see `idle_action`) and how far into it we are (0..1)
    pub idle: u8,
    pub idle_k: f32,
    /// 0..1 calling out (animals lift the head and open up)
    pub call: f32,
    /// 0..1 sitting astride a mount
    pub sit: f32,
    /// holding a shield up (0..1)
    pub guard: f32,
    /// drawing a bow (0..1)
    pub aim: f32,
    /// what the right hand holds, for the stance and the swing: see `hold::*`
    pub hold: u8,
}

pub mod idle {
    pub const LOOK: u8 = 1;
    pub const SHAKE: u8 = 2;
    pub const SNIFF: u8 = 3;
    pub const SWISH: u8 = 4;
    pub const SIT: u8 = 5;
    pub const SCRATCH: u8 = 6;
    pub const STAMP: u8 = 7;
    pub const STRETCH: u8 = 8;
    pub const PECK: u8 = 9;
    pub const PREEN: u8 = 10;
    pub const WINGS: u8 = 11;
    pub const SITUP: u8 = 12;
    // people
    pub const P_LOOK: u8 = 20;
    pub const P_STRETCH: u8 = 21;
    pub const P_SCRATCH: u8 = 22;
    pub const P_HIPS: u8 = 23;
    pub const P_SHIFT: u8 = 24;
    pub const P_KICK: u8 = 25;
    pub const P_SKY: u8 = 26;
    pub const P_TALK: u8 = 27;
}

/// a little idle action every few seconds, picked only from the time and the creature's seed
/// (so every player in a multiplayer game sees the same thing without sending anything).
/// Returns (index into the creature's repertoire + 1, progress 0..1) or (0, 0) when just standing
pub fn idle_action(t: f32, seed: u32, period: f32, count: u32) -> (u32, f32) {
    if count == 0 {
        return (0, 0.0);
    }
    let off = (seed % 1000) as f32 * 0.7371;
    let x = (t + off) / period;
    let slot = x.floor() as i64;
    let mut h = (slot as u64 ^ (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 31;
    let h = h as u32;
    if h % 5 == 0 {
        return (0, 0.0); // sometimes they just stand there
    }
    let dur = (0.3 + (h >> 8) as f32 % 100.0 / 100.0 * 0.25) * period;
    let start = ((h >> 16) % 100) as f32 / 100.0 * (period - dur);
    let within = (x - slot as f32) * period - start;
    if within < 0.0 || within > dur {
        return (0, 0.0);
    }
    (1 + (h >> 3) % count, within / dur)
}

/// 0 -> 1 -> 0 envelope for an action with ease in/out
pub fn bump(k: f32, edge: f32) -> f32 {
    let e = (k / edge).min((1.0 - k) / edge).clamp(0.0, 1.0);
    e * e * (3.0 - 2.0 * e)
}

/// how a body turns, like players in Minecraft: while moving the body faces the way you walk
/// (or the opposite way when walking backwards) and the head may look at most 75 degrees to the
/// side; standing still the body only turns when the head goes past 50 degrees, and after
/// half a second it slowly lines up with the head. Returns (signed forward speed, turn speed)
pub fn follow_body(body: &mut f32, head: f32, vel: Vec3, still: &mut f32, dt: f32) -> (f32, f32) {
    let wrap = |mut a: f32| {
        while a > std::f32::consts::PI {
            a -= std::f32::consts::TAU;
        }
        while a < -std::f32::consts::PI {
            a += std::f32::consts::TAU;
        }
        a
    };
    let before = *body;
    let hv = Vec3::new(vel.x, 0.0, vel.z);
    let speed = hv.length();
    let mut fwd = speed;
    if speed > 0.4 {
        *still = 0.0;
        let mut mv = hv.x.atan2(-hv.z);
        // walking backwards: face the head's way and run the legs in reverse
        if wrap(mv - head).abs() > 1.75 {
            mv = wrap(mv + std::f32::consts::PI);
            fwd = -speed;
        }
        let k = (dt * 10.0).min(1.0);
        *body = wrap(*body + wrap(mv - *body) * k);
        let lim = 75f32.to_radians();
        let off = wrap(head - *body);
        if off.abs() > lim {
            *body = wrap(head - off.signum() * lim);
        }
    } else {
        *still += dt;
        let lim = 50f32.to_radians();
        let off = wrap(head - *body);
        if off.abs() > lim {
            *body = wrap(head - off.signum() * lim);
        } else if *still > 0.5 {
            *body = wrap(*body + off * (dt * 2.5).min(1.0));
        }
    }
    let turned = wrap(*body - before).abs() / dt.max(1e-4);
    (fwd, turned)
}

// Proportions (model pixels, 16 = one block, before the overall scale):
// about four and a half heads tall, like Hytale's adventurers, but with our own touches:
// a slightly smaller head than theirs, a longer torso and sturdy boots.
const FIT: f32 = 0.86; // overall scale: hair top ends a little under two blocks
const HIP: f32 = 15.5; // hip pivot height
const BODY_S: Vec3 = Vec3::new(0.9, 1.1, 0.92); // torso: slimmer and taller than the parts are built
const BODY_Y: f32 = 15.0 - 10.2 * 1.1; // puts the belt line just under the hips' pivot
const HEAD_S: f32 = 0.8;

fn bone_mats(pose: &Pose, root: Mat4) -> [Mat4; 9] {
    let root = root * Mat4::from_scale(Vec3::splat(FIT));
    let amt = pose.amount.clamp(0.0, 1.0);
    let run = pose.run.clamp(0.0, 1.0);
    let w = pose.walk;
    let t = pose.time;
    let airk = pose.air.abs().min(1.0);
    let swim = pose.swim.clamp(0.0, 1.0);
    // idle actions (people): ease in/out, only while standing
    let ak = pose.idle_k;
    let ie = bump(ak, 0.2) * (1.0 - amt) * (1.0 - airk);
    let is = |a: u8| if pose.idle == a { ie } else { 0.0 };
    let (i_look, i_stretch, i_scratch, i_hips, i_shift, i_kick, i_sky, i_talk) =
        (is(idle::P_LOOK), is(idle::P_STRETCH), is(idle::P_SCRATCH), is(idle::P_HIPS), is(idle::P_SHIFT), is(idle::P_KICK), is(idle::P_SKY), if pose.idle == idle::P_TALK { 1.0 - amt } else { 0.0 });
    // walk cycle (contact - down - passing - up): legs swing opposite, the arms swing against
    // the legs a little behind them, the body is lowest on contact and highest when the legs
    // pass, it rolls over the supporting leg and the shoulders counter-rotate against the hips
    let stride = w.sin() * amt * (0.62 + 0.16 * run) * (1.0 - airk);
    let arm_sw = (w - 0.35).sin() * amt * (0.42 + 0.33 * run) * (1.0 - airk);
    let bob = w.cos() * w.cos() * amt * (0.6 + 0.6 * run) - amt * 0.35;
    // standing people slowly shift their weight from one leg to the other
    let roll = w.sin() * 0.045 * amt + (t * 0.37).sin() * 0.03 * (1.0 - amt) + i_shift * 0.07;
    let twist = w.sin() * (0.1 + 0.08 * run) * amt;
    let lean = 0.05 * amt + 0.22 * run + swim * 1.25 - i_stretch * 0.18 + i_kick * 0.08;
    let breathe = (t * 1.6).sin() * 0.12;
    let hip_y = 10.2 * BODY_S.y;
    let chest = root
        * Mat4::from_translation(Vec3::new(0.0, BODY_Y + breathe + bob + i_stretch * 0.5 - i_shift * 0.3, 0.0))
        * Mat4::from_translation(Vec3::new(0.0, hip_y, 0.0))
        * Mat4::from_rotation_x(-lean)
        * Mat4::from_rotation_y(twist)
        * Mat4::from_rotation_z(roll)
        * Mat4::from_translation(Vec3::new(0.0, -hip_y, 0.0));
    let at = |x: f32, y: f32, z: f32| Mat4::from_translation(Vec3::new(x * BODY_S.x, y * BODY_S.y, z * BODY_S.z));
    let body = chest * Mat4::from_scale(BODY_S);
    // feet: shuffle while turning on the spot, a jump / fall pose in the air, flutter kick when swimming
    let leg = |side: f32| {
        let mut rx = stride * side;
        rx += (pose.turn_phase + if side > 0.0 { 0.0 } else { std::f32::consts::PI }).sin().max(0.0) * -0.35 * pose.turn * (1.0 - amt);
        rx += airk * if side > 0.0 { -0.45 } else { 0.25 } * if pose.air > 0.0 { 1.0 } else { 0.6 };
        rx += swim * (t * 9.0 + side * 1.5).sin() * 0.35;
        // weight on one leg, the other knee relaxed forward; a bored little kick at the ground
        if side < 0.0 {
            rx += i_shift * 0.22;
        } else {
            rx += i_kick * ((ak * 4.0 * std::f32::consts::PI).sin().max(0.0) * 0.6);
        }
        let mut rz = airk * side * 0.06;
        // riding: thighs forward and apart around the saddle
        rx = rx * (1.0 - pose.sit) + pose.sit * 1.3;
        rz += pose.sit * side * 0.42;
        root * Mat4::from_translation(Vec3::new(side * 1.75, HIP + bob * 0.6, 0.0)) * Mat4::from_rotation_x(rx - swim * lean * 0.9) * Mat4::from_rotation_z(rz)
    };
    let arm = |side: f32| {
        let mut rot = -arm_sw * side - run * 0.15 * amt;
        let mut out = 0.07 + (t * 1.6).sin() * 0.015 + airk * 0.45 + run * 0.05;
        if pose.air > 0.0 {
            rot -= airk * 0.5; // arms up a bit on the way up
        }
        if swim > 0.0 {
            // breaststroke-ish: arms reach forward and sweep out
            let st = (t * 3.2 + side * 0.4).sin();
            rot = rot * (1.0 - swim) + swim * (-2.4 + st * 0.6);
            out = out * (1.0 - swim) + swim * (0.3 + st.max(0.0) * 0.5);
        }
        // stretching both arms up, hands on the hips
        rot = rot * (1.0 - i_stretch) - i_stretch * 2.9;
        out += i_stretch * 0.25 + i_hips * 0.62;
        rot += i_hips * 0.35;
        if side > 0.0 {
            // scratching the head / shading the eyes to look at the sky
            rot = rot * (1.0 - i_scratch) - i_scratch * (2.75 + (t * 14.0).sin() * 0.12);
            out -= i_scratch * 0.55;
            rot = rot * (1.0 - i_sky) - i_sky * 2.5;
            out -= i_sky * 0.6;
        }
        // talking with the hands
        if i_talk > 0.0 {
            let g = (t * if side > 0.0 { 3.1 } else { 2.3 } + side).sin();
            rot -= i_talk * (0.35 + g.max(0.0) * 0.55) * if side > 0.0 { 1.0 } else { 0.6 };
            out += i_talk * g.max(0.0) * 0.15;
        }
        if side > 0.0 && pose.swing > 0.0 && pose.hold != hold::SWORD && pose.hold != hold::TOOL {
            // a punch (empty hand, blocks, food): straight forward
            let s = (pose.swing * std::f32::consts::PI).sin();
            rot -= s * 1.5;
            out -= s * 0.25;
        }
        if side > 0.0 && pose.wave > 0.0 {
            rot = -2.6 * pose.wave;
            out += (t * 9.0).sin() * 0.35 * pose.wave;
        }
        rot -= pose.graze * 0.7;
        // holding the reins
        rot = rot * (1.0 - pose.sit * 0.7) - pose.sit * 0.55;
        // the poses above were written with "negative = forward / up", but on this rig a positive
        // turn about X moves the arm forward: keep the walking swing (it is matched to the legs)
        // and mirror everything else so swings, reaches, waves and the reins go to the front
        let mut walk = -arm_sw * side * (1.0 - swim) * (1.0 - i_stretch) * (1.0 - pose.sit * 0.7);
        if side > 0.0 {
            walk *= (1.0 - i_scratch) * (1.0 - i_sky);
            if pose.wave > 0.0 {
                walk = 0.0;
            }
        }
        let mut rot = 2.0 * walk - rot;
        // holding something: the forearm comes forward a little, different for every kind of item,
        // and swords and tools have their own swing (a slash across the body, a chop from above)
        let mut twist = 0.0;
        if side > 0.0 && pose.hold != hold::NONE {
            let calm = (1.0 - pose.sit * 0.5) * (1.0 - swim) * (1.0 - i_stretch) * (1.0 - i_scratch) * (1.0 - i_sky) * (1.0 - pose.wave.min(1.0));
            // the upper arm only comes forward a little: the elbow (see `elbow`) does the rest
            let hr = hold_shoulder(pose.hold);
            let (ho, ht) = match pose.hold {
                hold::BLOCK => (0.04, 0.0),
                hold::TORCH => (0.08, -0.1),
                hold::SWORD => (0.1, -0.12),
                hold::TOOL => (0.08, -0.1),
                hold::BOW => (0.0, 0.0),
                _ => (0.04, 0.0),
            };
            rot += hr * calm * (1.0 - walk.abs() * 0.5);
            out += ho * calm;
            twist += ht * calm;
            if pose.swing > 0.0 {
                let pi = std::f32::consts::PI;
                let p = (1.0 - pose.swing).clamp(0.0, 1.0);
                match pose.hold {
                    hold::TOOL => {
                        // lift it high over the shoulder, then strike down in front
                        let lift = if p < 0.35 { (p / 0.35).powf(0.7) } else { 1.0 - ((p - 0.35) / 0.65).powf(0.6) };
                        let hit = if p < 0.35 { 0.0 } else { ((p - 0.35) / 0.65 * pi).sin() };
                        rot += lift * 2.3 + hit * 0.25;
                        out += lift * 0.1;
                    }
                    hold::SWORD => {
                        // raised out to the side, then a sweep across the body
                        let s = (p * pi).sin();
                        rot += s * 1.0;
                        twist += s * (-0.9 + 2.0 * p) * 1.1;
                        out += s * 0.15;
                    }
                    _ => {}
                }
            }
        }
        // shield up in front of the chest; bow held out with both hands
        if side > 0.0 {
            rot = rot * (1.0 - pose.guard) + pose.guard * 1.35;
        }
        rot = rot * (1.0 - pose.aim) + pose.aim * if side > 0.0 { 1.5 } else { 1.35 };
        chest * at(side * 6.25, 18.6, 0.0) * Mat4::from_rotation_y(twist) * Mat4::from_rotation_z(out * side) * Mat4::from_rotation_x(rot) * Mat4::from_scale(Vec3::new(1.22, 1.28, 1.22))
    };
    // the head keeps looking where it looks: it cancels the torso's twist and lean
    let head = chest
        * at(0.0, 20.0, 0.0)
        * Mat4::from_rotation_y((pose.head_yaw + i_look * (ak * std::f32::consts::TAU).sin() * 0.85).clamp(-1.35, 1.35) - twist * 0.8)
        * Mat4::from_rotation_x(pose.pitch.clamp(-1.2, 1.2) * 0.85 - pose.graze * 0.6 + lean * 0.85 + i_sky * 0.6 - i_kick * 0.35 + i_stretch * 0.3 + i_talk * (t * 4.3).sin().max(0.0) * 0.08)
        * Mat4::from_rotation_z(i_scratch * 0.25 - i_look * 0.05)
        * Mat4::from_scale(Vec3::splat(HEAD_S));
    let cape = chest * at(0.0, 19.4, 2.4) * Mat4::from_rotation_x(0.08 + amt * 0.35 + run * 0.3 + airk * 0.4) * Mat4::from_scale(Vec3::new(BODY_S.x, 1.2, 1.0));
    let tail = head * Mat4::from_translation(Vec3::new(0.0, 6.6, 5.6)) * Mat4::from_rotation_x(0.35 + amt * 0.3 + run * 0.3);
    // Body, LegL, LegR, ArmL, ArmR, Head, Cape, Tail, FpExt
    [body, leg(-1.0), leg(1.0), arm(-1.0), arm(1.0), head, cape, tail, Mat4::ZERO]
}

fn emit_part(p: &Part, m: &Mat4, light: (f32, f32), ex: u8, v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let m = *m * p.local;
    let (a, b) = (p.mn, p.mx);
    let q = |x: f32, y: f32, z: f32| m.transform_point3(Vec3::new(x, y, z));
    let faces: [([Vec3; 4], Vec3); 6] = [
        ([q(b[0], a[1], b[2]), q(b[0], a[1], a[2]), q(b[0], b[1], a[2]), q(b[0], b[1], b[2])], Vec3::X),
        ([q(a[0], a[1], a[2]), q(a[0], a[1], b[2]), q(a[0], b[1], b[2]), q(a[0], b[1], a[2])], Vec3::NEG_X),
        ([q(a[0], b[1], b[2]), q(b[0], b[1], b[2]), q(b[0], b[1], a[2]), q(a[0], b[1], a[2])], Vec3::Y),
        ([q(a[0], a[1], a[2]), q(b[0], a[1], a[2]), q(b[0], a[1], b[2]), q(a[0], a[1], b[2])], Vec3::NEG_Y),
        ([q(a[0], a[1], b[2]), q(b[0], a[1], b[2]), q(b[0], b[1], b[2]), q(a[0], b[1], b[2])], Vec3::Z),
        ([q(b[0], a[1], a[2]), q(a[0], a[1], a[2]), q(a[0], b[1], a[2]), q(b[0], b[1], a[2])], Vec3::NEG_Z),
    ];
    let bl = light.1;
    for (fi, (c, n)) in faces.iter().enumerate() {
        let wn = m.transform_vector3(*n).normalize_or_zero();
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
        let mut uv = p.uv[fi];
        if ex != 0 {
            if let Some((_, r)) = p.expr.iter().find(|(f, _)| *f == fi) {
                uv = r[(ex as usize).min(NEXPR - 1)];
            }
        }
        let uvs = [(uv[0], uv[3]), (uv[2], uv[3]), (uv[2], uv[1]), (uv[0], uv[1])];
        let base = (v.len() / 12) as u32;
        for k in 0..4 {
            v.extend_from_slice(&[c[k].x, c[k].y, c[k].z, uvs[k].0, uvs[k].1, light.0, 1.0, 64.0, face, bl, bl * 0.8, bl * 0.6]);
        }
        ix.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// how far the right upper arm comes forward at rest for what the hand holds
pub fn hold_shoulder(hold: u8) -> f32 {
    match hold {
        hold::SWORD | hold::TORCH => 0.42,
        hold::TOOL => 0.3,
        hold::BLOCK => 0.35,
        hold::BOW => 0.15,
        hold::NONE | hold::SHIELD => 0.0,
        _ => 0.3,
    }
}

/// how far the right elbow bends at rest for what the hand holds (radians, forward)
pub fn hold_elbow(hold: u8) -> f32 {
    match hold {
        hold::SWORD | hold::TORCH => 1.25,
        hold::TOOL => 0.95,
        hold::BLOCK => 1.05,
        hold::ITEM => 0.9,
        hold::BOW => 0.35,
        _ => 0.0,
    }
}

/// the right elbow bend now: the rest bend, eased off while swimming, sitting or shooting,
/// and straightened by chops and slashes
pub fn elbow(pose: &Pose) -> f32 {
    let mut e = hold_elbow(pose.hold) * (1.0 - pose.swim.clamp(0.0, 1.0)) * (1.0 - pose.sit * 0.4) * (1.0 - pose.aim) * (1.0 - pose.guard) * (1.0 - pose.wave.min(1.0));
    if pose.idle >= idle::P_LOOK {
        e *= 1.0 - pose.idle_k.clamp(0.0, 1.0);
    }
    if pose.swing > 0.0 && (pose.hold == hold::SWORD || pose.hold == hold::TOOL) {
        let s = ((1.0 - pose.swing).clamp(0.0, 1.0) * std::f32::consts::PI).sin();
        e *= 1.0 - s * 0.7;
    }
    e
}

/// the right forearm: the arm's frame bent at the elbow (arm units, the elbow 4.9 below the shoulder)
fn forearm(arm: Mat4, bend: f32) -> Mat4 {
    if bend == 0.0 {
        return arm;
    }
    arm * Mat4::from_translation(Vec3::new(0.0, -4.9, 0.0)) * Mat4::from_rotation_x(bend) * Mat4::from_translation(Vec3::new(0.0, 4.9, 0.0))
}

/// parts of the right arm below the elbow
fn below_elbow(p: &Part) -> bool {
    p.bone == Bone::ArmR && p.local.transform_point3(Vec3::new(0.0, (p.mn[1] + p.mx[1]) * 0.5, 0.0)).y < -4.9
}

fn bone_index(b: Bone) -> usize {
    match b {
        Bone::Body => 0,
        Bone::LegL => 1,
        Bone::LegR => 2,
        Bone::ArmL => 3,
        Bone::ArmR => 4,
        Bone::Head => 5,
        Bone::Cape => 6,
        Bone::Tail => 7,
        Bone::FpExt => 8,
    }
}

/// whole posed character. `base` maps model space (feet at origin, facing -Z, 1 unit = 1 block) into the world
pub fn build(skin: &Skin, pose: &Pose, base: Mat4, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let mats = bone_mats(pose, base * Mat4::from_scale(Vec3::splat(1.0 / 16.0)));
    let bend = elbow(pose);
    let fore = forearm(mats[4], bend);
    for p in &skin.parts {
        if p.bone == Bone::FpExt {
            continue;
        }
        let m = if bend != 0.0 && below_elbow(p) { &fore } else { &mats[bone_index(p.bone)] };
        emit_part(p, m, light, pose.expr, v, ix);
    }
}

/// a textured box (atlas tile) in a bone's frame, in the block vertex format
#[allow(clippy::too_many_arguments)]
pub fn atlas_box(m: &Mat4, mn: [f32; 3], mx: [f32; 3], tile: u8, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let (tu, tv) = crate::atlas::tile_uv(tile);
    let ts = 1.0 / crate::atlas::PER_ROW as f32;
    let e = 0.5 / crate::atlas::ATLAS as f32;
    let (u0, v0, u1, v1) = (tu + e, tv + e, tu + ts - e, tv + ts - e);
    let c = |x: f32, y: f32, z: f32| m.transform_point3(Vec3::new(x, y, z));
    let [x0, y0, z0] = mn;
    let [x1, y1, z1] = mx;
    // (corners, face index, shade)
    let faces = [
        ([c(x1, y0, z1), c(x1, y0, z0), c(x1, y1, z0), c(x1, y1, z1)], 0.0, 0.8),
        ([c(x0, y0, z0), c(x0, y0, z1), c(x0, y1, z1), c(x0, y1, z0)], 1.0, 0.8),
        ([c(x0, y1, z1), c(x1, y1, z1), c(x1, y1, z0), c(x0, y1, z0)], 2.0, 1.0),
        ([c(x0, y0, z0), c(x1, y0, z0), c(x1, y0, z1), c(x0, y0, z1)], 3.0, 0.55),
        ([c(x0, y0, z1), c(x1, y0, z1), c(x1, y1, z1), c(x0, y1, z1)], 4.0, 0.7),
        ([c(x1, y0, z0), c(x0, y0, z0), c(x0, y1, z0), c(x1, y1, z0)], 5.0, 0.9),
    ];
    let bl = light.1;
    for (p, face, sh) in faces {
        let b = (v.len() / 12) as u32;
        let uv = [(u0, v1), (u1, v1), (u1, v0), (u0, v0)];
        for k in 0..4 {
            v.extend_from_slice(&[p[k].x, p[k].y, p[k].z, uv[k].0, uv[k].1, light.0, sh, 0.0, face, bl, bl * 0.8, bl * 0.6]);
        }
        ix.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
}

/// worn armour on a person: `code` packs 2 bits per piece (head, body, legs, feet), drawn with the atlas
pub fn armor_geom(code: u8, pose: &Pose, base: Mat4, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    if code == 0 {
        return;
    }
    let mats = bone_mats(pose, base * Mat4::from_scale(Vec3::splat(1.0 / 16.0)));
    let piece = |k: usize| (code >> (k * 2)) & 3;
    let tile = |m: u8| crate::blocks::t::ARMOR_TEX0 + m - 1;
    let (body, legl, legr, arml, armr, head) = (mats[0], mats[1], mats[2], mats[3], mats[4], mats[5]);
    let h = piece(0);
    if h > 0 {
        let t = tile(h);
        atlas_box(&head, [-5.7, 8.4, -5.3], [5.7, 11.4, 5.3], t, light, v, ix); // cap
        atlas_box(&head, [-5.7, 1.0, 1.4], [5.7, 8.4, 5.4], t, light, v, ix); // back
        atlas_box(&head, [-5.8, 3.6, -4.6], [-5.0, 8.4, 1.4], t, light, v, ix);
        atlas_box(&head, [5.0, 3.6, -4.6], [5.8, 8.4, 1.4], t, light, v, ix);
        atlas_box(&head, [-5.7, 8.0, -5.5], [5.7, 8.9, -4.7], t, light, v, ix); // brim
    }
    let c = piece(1);
    if c > 0 {
        let t = tile(c);
        atlas_box(&body, [-4.5, 10.8, -2.7], [4.5, 19.5, 2.7], t, light, v, ix);
        for a in [arml, armr] {
            atlas_box(&a, [-2.0, -4.2, -2.0], [2.0, 1.2, 2.0], t, light, v, ix); // shoulder pads
        }
    }
    let l = piece(2);
    if l > 0 {
        let t = tile(l);
        atlas_box(&body, [-4.5, 9.2, -2.6], [4.5, 11.0, 2.6], t, light, v, ix); // belt
        for g in [legl, legr] {
            atlas_box(&g, [-2.1, -9.6, -2.1], [2.1, 0.8, 2.1], t, light, v, ix);
        }
    }
    let f = piece(3);
    if f > 0 {
        let t = tile(f);
        for g in [legl, legr] {
            atlas_box(&g, [-2.2, -15.6, -2.6], [2.2, -10.0, 2.2], t, light, v, ix);
        }
    }
}

/// frame of the right fist in world space (block units): origin in the fist, -Z forward, +Y up
/// when the arm hangs down, so held items follow every swing of the arm
pub fn hand_frame(pose: &Pose, base: Mat4) -> Mat4 {
    let m = forearm(bone_mats(pose, base * Mat4::from_scale(Vec3::splat(1.0 / 16.0)))[4], elbow(pose));
    let p = m.transform_point3(Vec3::new(0.0, -10.2, -0.4));
    let k = base.x_axis.truncate().length();
    Mat4::from_cols(
        (m.x_axis.truncate().normalize() * k).extend(0.0),
        (m.y_axis.truncate().normalize() * k).extend(0.0),
        (m.z_axis.truncate().normalize() * k).extend(0.0),
        p.extend(1.0),
    )
}

/// first-person right arm: wrist at the origin, forearm along -Y, fist on top facing -Z (block units)
pub fn fp_arm(skin: &Skin, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let m = Mat4::from_scale(Vec3::splat(1.0 / 16.0)) * Mat4::from_translation(Vec3::new(0.0, -7.6, 0.0)) * Mat4::from_rotation_z(std::f32::consts::PI);
    for p in &skin.parts {
        if p.bone == Bone::ArmR || p.bone == Bone::FpExt {
            emit_part(p, &m, light, 0, v, ix);
        }
    }
}

#[cfg(test)]
mod tests {
    /// FACEDUMP=path writes every expression of a few faces (and animals) as one PPM picture
    #[test]
    fn face_dump() {
        let Ok(path) = std::env::var("FACEDUMP") else { return };
        let mut tiles: Vec<(usize, usize, Vec<[u8; 3]>)> = Vec::new();
        let grab = |tiles: &mut Vec<(usize, usize, Vec<[u8; 3]>)>, s: &super::Skin| {
            for p in &s.parts {
                for (_, rects) in &p.expr {
                    for r in rects.iter() {
                        let (x0, y0) = ((r[0] * s.w as f32) as usize, (r[1] * s.h as f32) as usize);
                        let (x1, y1) = ((r[2] * s.w as f32).ceil() as usize, (r[3] * s.h as f32).ceil() as usize);
                        let mut px = Vec::new();
                        for y in y0..y1 {
                            for x in x0..x1 {
                                let i = (y * s.w + x) * 4;
                                px.push([s.rgba[i], s.rgba[i + 1], s.rgba[i + 2]]);
                            }
                        }
                        tiles.push((x1 - x0, y1 - y0, px));
                    }
                }
            }
        };
        if std::env::var("FACEOPTS").is_ok() {
            // one neutral face per option of each new face field
            for i in 0..8u8 {
                let mut l = super::Look::default_look();
                l.eye_shape = i % super::EYE_SHAPES.len() as u8;
                l.brows = i % super::BROWS.len() as u8;
                l.nose = i % super::NOSES.len() as u8;
                l.mouth = i % super::MOUTHS.len() as u8;
                let s = super::make_skin(&l);
                let before = tiles.len();
                grab(&mut tiles, &s);
                // keep only the biggest tile (the face, neutral)
                let best = (before..tiles.len()).rev().max_by_key(|&k| tiles[k].0 * tiles[k].1).unwrap();
                let t = tiles[best].clone();
                tiles.truncate(before);
                tiles.push(t);
            }
        } else {
            for i in 0..3u64 {
                grab(&mut tiles, &super::make_skin(&super::Look::random(i * 31 + 5)));
            }
            grab(&mut tiles, &super::make_animal(super::Species::Deer, 0));
            grab(&mut tiles, &super::make_animal(super::Species::Fox, 0));
        }
        let cell = 84;
        let cols = 14;
        let rows = tiles.len().div_ceil(cols);
        let (w, h) = (cols * cell, rows * cell);
        let mut img = vec![[40u8, 40, 48]; w * h];
        for (k, (tw, th, px)) in tiles.iter().enumerate() {
            let (ox, oy) = ((k % cols) * cell, (k / cols) * cell);
            for y in 0..*th.min(&cell) {
                for x in 0..*tw.min(&cell) {
                    img[(oy + y) * w + ox + x] = px[y * tw + x];
                }
            }
        }
        let mut out = format!("P6 {} {} 255\n", w, h).into_bytes();
        for p in img {
            out.extend_from_slice(&p);
        }
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn animal_skins_fit() {
        for sp in super::Species::ALL {
            for v in 0..5 {
                let s = super::make_animal(sp, v);
                assert!(!s.parts.is_empty());
                assert!(s.used <= super::TH, "{:?} texture overflow {}", sp, s.used);
            }
        }
    }

    #[test]
    fn skins_fit() {
        for i in 0..400u64 {
            let l = super::Look::random(i * 7919 + 1);
            let s = super::make_skin(&l);
            assert!(!s.parts.is_empty());
            assert!(s.used <= super::TH, "texture overflow {}", s.used);
        }
    }
}

// ======================================================================= animals

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Species {
    Deer,
    Rabbit,
    Boar,
    Fox,
    Hen,
    Sheep,
    Cow,
    Pig,
    Horse,
    Goat,
    Wolf,
    Bear,
    Squirrel,
    Duck,
    Frog,
    Turtle,
    Crab,
    Penguin,
    Camel,
    Scorpion,
    Lizard,
    Butterfly,
    Crow,
    Bat,
    Fish,
    Salamander,
    // creatures of the night and the deep
    Deadwood,
    Crawler,
    Cinderling,
    // later additions
    Boat,
    MagmaWarden,
    Skyray,
    Puffkin,
}

impl Species {
    pub const ALL: [Species; 33] = [
        Species::Deer,
        Species::Rabbit,
        Species::Boar,
        Species::Fox,
        Species::Hen,
        Species::Sheep,
        Species::Cow,
        Species::Pig,
        Species::Horse,
        Species::Goat,
        Species::Wolf,
        Species::Bear,
        Species::Squirrel,
        Species::Duck,
        Species::Frog,
        Species::Turtle,
        Species::Crab,
        Species::Penguin,
        Species::Camel,
        Species::Scorpion,
        Species::Lizard,
        Species::Butterfly,
        Species::Crow,
        Species::Bat,
        Species::Fish,
        Species::Salamander,
        Species::Deadwood,
        Species::Crawler,
        Species::Cinderling,
        Species::Boat,
        Species::MagmaWarden,
        Species::Skyray,
        Species::Puffkin,
    ];
    pub fn from_u8(v: u8) -> Species {
        Species::ALL[(v as usize).min(Species::ALL.len() - 1)]
    }
    pub fn to_u8(self) -> u8 {
        self as u8
    }
    pub fn name(self) -> &'static str {
        match self {
            Species::Deer => "deer",
            Species::Rabbit => "rabbit",
            Species::Boar => "boar",
            Species::Fox => "fox",
            Species::Hen => "hen",
            Species::Sheep => "sheep",
            Species::Cow => "cow",
            Species::Pig => "pig",
            Species::Horse => "horse",
            Species::Goat => "goat",
            Species::Wolf => "wolf",
            Species::Bear => "bear",
            Species::Squirrel => "squirrel",
            Species::Duck => "duck",
            Species::Frog => "frog",
            Species::Turtle => "turtle",
            Species::Crab => "crab",
            Species::Penguin => "penguin",
            Species::Camel => "camel",
            Species::Scorpion => "scorpion",
            Species::Lizard => "lizard",
            Species::Butterfly => "butterfly",
            Species::Crow => "crow",
            Species::Bat => "bat",
            Species::Fish => "fish",
            Species::Salamander => "salamander",
            Species::Deadwood => "deadwood husk",
            Species::Crawler => "cave crawler",
            Species::Cinderling => "cinderling",
            Species::Boat => "boat",
            Species::MagmaWarden => "Magma Warden",
            Species::Skyray => "skyray",
            Species::Puffkin => "puffkin",
        }
    }
    /// hunts players at night / in the dark
    pub fn hostile(self) -> bool {
        matches!(self, Species::Deadwood | Species::Crawler | Species::Cinderling | Species::MagmaWarden)
    }
    /// walks on two legs; the front bones are arms
    pub fn biped(self) -> bool {
        matches!(self, Species::Deadwood | Species::Cinderling | Species::MagmaWarden)
    }
    /// can carry a rider
    pub fn mount(self) -> bool {
        matches!(self, Species::Horse | Species::Camel | Species::Boat)
    }
    /// wings on the front bones (flap instead of walking)
    pub fn winged(self) -> bool {
        matches!(self, Species::Hen | Species::Duck | Species::Penguin | Species::Crow | Species::Butterfly | Species::Bat)
    }
    /// moves in hops
    pub fn hops(self) -> bool {
        matches!(self, Species::Rabbit | Species::Frog | Species::Squirrel)
    }
}

struct Rig {
    back: [f32; 3],
    front: [f32; 3],
    head: [f32; 3],
    tail: [f32; 3],
    leg: f32,
}

fn rig(sp: Species) -> Rig {
    match sp {
        Species::Deer => Rig { back: [2.0, 10.0, 5.2], front: [2.0, 10.0, -5.2], head: [0.0, 15.0, -6.0], tail: [0.0, 15.0, 7.0], leg: 10.0 },
        Species::Rabbit => Rig { back: [1.4, 3.0, 2.6], front: [1.1, 3.0, -1.8], head: [0.0, 4.5, -2.5], tail: [0.0, 4.2, 3.5], leg: 3.0 },
        Species::Boar => Rig { back: [2.3, 5.0, 4.2], front: [2.3, 5.0, -4.2], head: [0.0, 8.5, -6.0], tail: [0.0, 10.0, 6.0], leg: 5.0 },
        Species::Fox => Rig { back: [1.3, 4.5, 3.6], front: [1.3, 4.5, -3.6], head: [0.0, 7.5, -5.0], tail: [0.0, 7.0, 5.0], leg: 4.5 },
        Species::Hen => Rig { back: [0.9, 2.5, 0.5], front: [2.0, 6.0, 0.0], head: [0.0, 6.0, -2.0], tail: [0.0, 5.5, 3.0], leg: 2.5 },
        Species::Sheep => Rig { back: [2.0, 7.0, 3.8], front: [2.0, 7.0, -3.8], head: [0.0, 12.0, -5.5], tail: [0.0, 12.5, 6.0], leg: 7.0 },
        Species::Cow => Rig { back: [2.6, 9.0, 5.0], front: [2.6, 9.0, -5.0], head: [0.0, 15.0, -7.0], tail: [0.0, 16.0, 7.0], leg: 9.0 },
        Species::Pig => Rig { back: [2.0, 5.0, 3.6], front: [2.0, 5.0, -3.4], head: [0.0, 8.5, -5.2], tail: [0.0, 10.0, 5.5], leg: 5.0 },
        Species::Horse => Rig { back: [2.0, 11.5, 6.2], front: [2.0, 11.5, -6.3], head: [0.0, 16.2, -7.4], tail: [0.0, 17.4, 8.7], leg: 11.5 },
        Species::Goat => Rig { back: [1.6, 8.0, 3.4], front: [1.6, 8.0, -3.4], head: [0.0, 13.0, -4.8], tail: [0.0, 13.0, 5.0], leg: 8.0 },
        Species::Wolf => Rig { back: [1.4, 7.0, 4.0], front: [1.4, 7.0, -4.0], head: [0.0, 11.0, -5.6], tail: [0.0, 11.0, 5.5], leg: 7.0 },
        Species::Bear => Rig { back: [3.0, 8.0, 5.0], front: [3.0, 8.0, -5.0], head: [0.0, 15.0, -7.5], tail: [0.0, 14.0, 7.0], leg: 8.0 },
        Species::Squirrel => Rig { back: [0.7, 1.5, 0.8], front: [0.6, 1.5, -0.9], head: [0.0, 3.6, -1.4], tail: [0.0, 2.8, 1.5], leg: 1.5 },
        Species::Duck => Rig { back: [0.8, 2.0, 0.6], front: [1.8, 4.6, 0.2], head: [0.0, 5.2, -2.2], tail: [0.0, 4.4, 3.0], leg: 2.0 },
        Species::Frog => Rig { back: [1.2, 1.0, 1.0], front: [1.1, 1.0, -1.0], head: [0.0, 2.0, -1.0], tail: [0.0, 1.5, 1.6], leg: 1.0 },
        Species::Turtle => Rig { back: [2.2, 1.6, 2.4], front: [2.2, 1.6, -2.4], head: [0.0, 2.6, -3.4], tail: [0.0, 2.2, 3.5], leg: 1.6 },
        Species::Crab => Rig { back: [2.0, 1.6, 0.6], front: [2.2, 2.2, -1.4], head: [0.0, 3.0, -1.3], tail: [0.0, 2.0, 1.4], leg: 1.6 },
        Species::Penguin => Rig { back: [0.8, 1.5, 0.2], front: [1.9, 6.8, 0.1], head: [0.0, 8.0, -0.2], tail: [0.0, 2.0, 1.8], leg: 1.5 },
        Species::Camel => Rig { back: [2.2, 13.0, 5.0], front: [2.2, 13.0, -5.0], head: [0.0, 18.0, -6.8], tail: [0.0, 18.0, 7.0], leg: 13.0 },
        Species::Scorpion => Rig { back: [1.6, 0.9, 1.0], front: [1.9, 1.4, -2.0], head: [0.0, 1.5, -2.0], tail: [0.0, 1.6, 2.0], leg: 0.9 },
        Species::Lizard => Rig { back: [1.3, 0.8, 1.6], front: [1.3, 0.8, -1.6], head: [0.0, 1.3, -2.5], tail: [0.0, 1.2, 2.5], leg: 0.8 },
        Species::Butterfly => Rig { back: [0.2, 0.2, 0.0], front: [0.2, 0.3, 0.0], head: [0.0, 0.3, -0.7], tail: [0.0, 0.2, 0.7], leg: 0.2 },
        Species::Crow => Rig { back: [0.6, 2.0, 0.4], front: [1.3, 4.0, 0.0], head: [0.0, 4.4, -2.0], tail: [0.0, 3.4, 2.4], leg: 2.0 },
        Species::Bat => Rig { back: [0.4, 0.4, 0.4], front: [0.8, 1.2, 0.0], head: [0.0, 1.6, -0.5], tail: [0.0, 0.4, 0.8], leg: 0.4 },
        Species::Fish => Rig { back: [0.0, 0.8, 0.0], front: [0.6, 0.8, -0.6], head: [0.0, 0.8, -2.0], tail: [0.0, 0.8, 2.0], leg: 0.0 },
        Species::Salamander => Rig { back: [1.3, 0.8, 1.6], front: [1.3, 0.8, -1.6], head: [0.0, 1.3, -2.5], tail: [0.0, 1.2, 2.5], leg: 0.8 },
        Species::Deadwood => Rig { back: [1.5, 13.0, 0.0], front: [3.4, 24.0, 0.0], head: [0.0, 25.0, 0.0], tail: [0.0, 20.0, 1.6], leg: 13.0 },
        Species::Crawler => Rig { back: [2.6, 4.0, 2.4], front: [2.6, 4.0, -2.2], head: [0.0, 4.4, -4.6], tail: [0.0, 5.0, 3.0], leg: 4.0 },
        Species::Cinderling => Rig { back: [1.2, 6.0, 0.0], front: [2.6, 12.0, 0.0], head: [0.0, 12.5, 0.0], tail: [0.0, 8.0, 1.4], leg: 6.0 },
        Species::Boat => Rig { back: [0.0, 0.0, 0.0], front: [0.0, 0.0, 0.0], head: [0.0, 3.0, -9.0], tail: [0.0, 3.0, 9.0], leg: 0.0 },
        Species::MagmaWarden => Rig { back: [1.8, 9.0, 0.0], front: [4.4, 18.0, 0.0], head: [0.0, 19.0, -0.4], tail: [0.0, 12.0, 2.0], leg: 9.0 },
        Species::Skyray => Rig { back: [0.0, 1.0, 1.0], front: [1.4, 1.0, -0.4], head: [0.0, 1.2, -3.0], tail: [0.0, 1.0, 3.2], leg: 0.0 },
        Species::Puffkin => Rig { back: [1.4, 2.0, 0.6], front: [1.4, 2.0, -0.6], head: [0.0, 6.5, -1.0], tail: [0.0, 4.0, 2.6], leg: 2.0 },
    }
}

/// textured model of an animal (variant picks colours / antlers)
pub fn make_animal(sp: Species, variant: u8) -> Skin {
    // bit 6: wears a saddle, bit 5: sheared (sheep)
    let festive = variant & 128 != 0;
    let saddled = variant & 64 != 0;
    let sheared = variant & 32 != 0;
    let variant = variant & 31;
    let dl = Look::default_look();
    let mut b = Builder { look: &dl, img: vec![[0.0, 0.0, 0.0]; TW * TH], x: 0, y: 0, row: 0, parts: Vec::new(), seed: 11 + variant as u32 * 31, expr: 0 };
    use Bone::*;
    use Deco as Dc;
    use Kind::*;
    let id = Mat4::IDENTITY;
    let eye = |u: f32, v: f32, size: u8| Dc::AnimalEye { u, v, size, front: false };
    match sp {
        Species::Deer => {
            let fur = rgb([0x9a6a3e, 0x8a5c34, 0xb07a48][variant as usize % 3]);
            let belly = 0xe8d8bc;
            b.bx(Body, [-3.0, 10.0, -7.0], [3.0, 16.0, 7.0], Fur, fur, Dc::Belly(belly));
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-0.9, -9.2, -0.9], [0.9, 0.6, 0.9], Fur, fur, Dc::None);
                b.bx(bone, [-1.0, -10.0, -1.0], [1.0, -9.0, 1.0], Plain, rgb(0x2e2420), Dc::None);
            }
            // neck + head
            let neck = Mat4::from_rotation_x(-0.35);
            b.part(Head, neck, [-1.5, -1.0, -2.2], [1.5, 7.0, 1.0], Fur, fur, Dc::Belly(belly));
            let hm = Mat4::from_translation(Vec3::new(0.0, 7.0, -3.4));
            b.part(Head, hm, [-2.0, -1.0, -4.5], [2.0, 3.2, 0.5], Fur, fur, eye(0.32, 0.28, 2));
            b.part(Head, hm, [-1.3, -0.9, -7.0], [1.3, 1.6, -4.4], Fur, shade(fur, 1.15), Dc::Nose(0x2a2020));
            for side in [-1.0f32, 1.0] {
                let em = hm * Mat4::from_translation(Vec3::new(side * 1.8, 2.6, -0.6)) * Mat4::from_rotation_z(side * 0.45);
                let (a, c) = if side < 0.0 { ([-3.0, -0.5, -0.4], [0.0, 0.7, 0.7]) } else { ([0.0, -0.5, -0.4], [3.0, 0.7, 0.7]) };
                b.part(Head, em, a, c, Fur, fur, Dc::None);
            }
            if variant == 1 {
                // stag antlers
                let ant = rgb(0xd8c8a8);
                for side in [-1.0f32, 1.0] {
                    let am = hm * Mat4::from_translation(Vec3::new(side * 1.1, 3.0, -1.2)) * Mat4::from_rotation_z(side * -0.3);
                    b.part(Head, am, [-0.35, 0.0, -0.35], [0.35, 5.0, 0.35], Plain, ant, Dc::None);
                    let br = am * Mat4::from_translation(Vec3::new(0.0, 2.2, 0.0)) * Mat4::from_rotation_x(-0.9);
                    b.part(Head, br, [-0.3, 0.0, -0.3], [0.3, 2.4, 0.3], Plain, ant, Dc::None);
                    let br2 = am * Mat4::from_translation(Vec3::new(0.0, 4.2, 0.0)) * Mat4::from_rotation_z(side * -0.8);
                    b.part(Head, br2, [-0.3, 0.0, -0.3], [0.3, 2.0, 0.3], Plain, ant, Dc::None);
                }
            }
            b.bx(Tail, [-1.0, -2.6, -0.2], [1.0, 0.4, 1.2], Fur, rgb(0xf0ece4), Dc::None);
        }
        Species::Rabbit => {
            let fur = rgb([0x8a6a4c, 0x8a8a8c, 0xf2f0ec, 0xc9a878][variant as usize % 4]);
            b.bx(Body, [-2.0, 1.4, -2.4], [2.0, 5.4, 3.4], Fur, fur, Dc::Belly(0xf0e8dc));
            b.bx(Head, [-1.9, -0.2, -3.4], [1.9, 3.2, 0.3], Fur, fur, eye(0.28, 0.25, 2));
            b.bx(Head, [-1.0, 0.0, -4.0], [1.0, 1.4, -3.3], Fur, rgb(0xf2ece4), Dc::Nose(0xd88a8a));
            for side in [-1.0f32, 1.0] {
                let em = Mat4::from_translation(Vec3::new(side * 0.9, 2.9, -0.9)) * Mat4::from_rotation_x(0.3) * Mat4::from_rotation_z(side * -0.12);
                b.part(Head, em, [-0.6, 0.0, -0.4], [0.6, 5.2, 0.4], Fur, fur, Dc::None);
                b.part(Head, em, [-0.35, 0.6, -0.45], [0.35, 4.6, -0.38], Plain, rgb(0xe8a8a8), Dc::None);
            }
            for bone in [LegL, LegR] {
                b.bx(bone, [-0.8, -3.0, -2.6], [0.8, 0.2, 0.6], Fur, fur, Dc::None);
            }
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-0.5, -3.0, -0.5], [0.5, 0.2, 0.5], Fur, fur, Dc::None);
            }
            b.bx(Tail, [-0.9, -0.9, -0.2], [0.9, 0.9, 1.3], Fur, rgb(0xfaf8f4), Dc::None);
        }
        Species::Boar => {
            let fur = rgb(0x5a3e2c);
            b.bx(Body, [-3.5, 5.0, -6.0], [3.5, 11.5, 6.0], Fur, fur, Dc::Belly(0x7a5a44));
            b.bx(Body, [-1.0, 11.2, -5.5], [1.0, 12.8, 3.0], Hair, rgb(0x2e2018), Dc::Bangs);
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-1.1, -5.0, -1.1], [1.1, 0.6, 1.1], Fur, shade(fur, 0.85), Dc::None);
            }
            b.bx(Head, [-2.8, -3.2, -5.0], [2.8, 2.6, 0.5], Fur, fur, eye(0.3, 0.3, 2));
            b.bx(Head, [-1.7, -3.0, -7.2], [1.7, 0.0, -5.0], Fur, rgb(0xa8786a), Dc::Nose(0x5a3a34));
            for side in [-1.0f32, 1.0] {
                let x = side * 1.5;
                b.bx(Head, [x - 0.3, -1.6, -6.6], [x + 0.3, 0.6, -6.0], Plain, rgb(0xf0e8d8), Dc::None);
                let em = Mat4::from_translation(Vec3::new(side * 2.0, 2.4, -1.0)) * Mat4::from_rotation_z(side * -0.4);
                b.part(Head, em, [-0.7, 0.0, -0.4], [0.7, 1.8, 0.6], Fur, fur, Dc::None);
            }
            b.bx(Tail, [-0.3, -3.0, 0.0], [0.3, 0.0, 0.5], Fur, fur, Dc::None);
        }
        Species::Fox => {
            let (fur, white) = if variant == 1 { (rgb(0xeeeef0), rgb(0xffffff)) } else { (rgb(0xd8692c), rgb(0xf4ece0)) };
            let dark = if variant == 1 { rgb(0x9aa0a8) } else { rgb(0x2a1e1a) };
            b.bx(Body, [-2.0, 4.5, -5.0], [2.0, 8.5, 5.0], Fur, fur, Dc::Belly(0xf4ece0));
            b.bx(Body, [-1.7, 4.4, -5.3], [1.7, 7.6, -3.2], Fur, white, Dc::None);
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-0.7, -4.5, -0.7], [0.7, 0.6, 0.7], Fur, dark, Dc::None);
            }
            b.bx(Head, [-2.3, -1.5, -3.8], [2.3, 2.5, 0.3], Fur, fur, Dc::AnimalEye { u: 0.12, v: 0.3, size: 2, front: true });
            b.bx(Head, [-2.4, -1.6, -3.0], [2.4, -0.2, 0.2], Fur, white, Dc::None);
            b.bx(Head, [-1.0, -1.4, -6.0], [1.0, 0.4, -3.8], Fur, white, Dc::Nose(0x1a1414));
            for side in [-1.0f32, 1.0] {
                let em = Mat4::from_translation(Vec3::new(side * 1.4, 2.4, -1.4));
                b.part(Head, em, [-0.8, 0.0, -0.4], [0.8, 2.2, 0.5], Fur, fur, Dc::None);
                b.part(Head, em, [-0.8, 2.0, -0.45], [0.8, 2.8, 0.55], Fur, dark, Dc::None);
            }
            b.bx(Tail, [-1.5, -1.5, 0.0], [1.5, 1.5, 6.5], Fur, fur, Dc::None);
            b.bx(Tail, [-1.5, -1.5, 6.5], [1.5, 1.5, 8.6], Fur, white, Dc::None);
        }
        Species::Sheep => {
            let wool = rgb([0xf0ece2, 0xd8d4cc, 0x5a5048, 0xe8dcc0][variant as usize % 4]);
            let face = if variant == 2 { rgb(0x2a2420) } else { rgb([0x3a302a, 0xe8d8c4][variant as usize % 2]) };
            if sheared {
                b.bx(Body, [-2.6, 7.8, -4.8], [2.6, 12.6, 5.2], Fur, rgb(0xe8d8c8), Dc::None);
            } else {
                b.bx(Body, [-3.6, 7.0, -5.6], [3.6, 14.2, 6.0], Fur, wool, Dc::None);
                b.bx(Body, [-3.2, 13.6, -4.6], [3.2, 14.8, 5.0], Fur, shade(wool, 1.06), Dc::None);
            }
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-0.9, -6.6, -0.9], [0.9, 0.6, 0.9], Fur, face, Dc::None);
                b.bx(bone, [-1.4, -2.2, -1.4], [1.4, 0.8, 1.4], Fur, wool, Dc::None);
            }
            b.bx(Head, [-1.9, -2.6, -4.6], [1.9, 2.0, 0.4], Fur, face, eye(0.34, 0.3, 2));
            b.bx(Head, [-2.3, 0.8, -3.4], [2.3, 3.0, 0.8], Fur, wool, Dc::None);
            b.bx(Head, [-1.1, -2.6, -5.1], [1.1, -0.6, -4.5], Fur, shade(face, 0.85), Dc::Nose(0x1a1414));
            for side in [-1.0f32, 1.0] {
                let em = Mat4::from_translation(Vec3::new(side * 1.9, 0.6, -1.6)) * Mat4::from_rotation_z(side * 0.9);
                let (a, c) = if side < 0.0 { ([-2.2, -0.4, -0.5], [0.0, 0.5, 0.8]) } else { ([0.0, -0.4, -0.5], [2.2, 0.5, 0.8]) };
                b.part(Head, em, a, c, Fur, face, Dc::None);
            }
            b.bx(Tail, [-1.0, -2.0, -0.4], [1.0, 0.4, 1.2], Fur, wool, Dc::None);
        }
        Species::Cow => {
            let (base, spot) = [(0xf2eee6, 0x2a2624), (0x8a5a34, 0xf0e8dc), (0x3a2c24, 0xe8e0d4), (0xb07a48, 0x6a4628)][variant as usize % 4];
            b.bx(Body, [-4.0, 9.0, -7.2], [4.0, 17.0, 7.2], Fur, rgb(base), Dc::Belly(spot));
            // patches
            for (k, (x, z)) in [(-4.05, -3.0f32), (4.05, 2.0), (-4.05, 4.5)].iter().enumerate() {
                let (x0, x1) = if *x < 0.0 { (-4.15, -3.95) } else { (3.95, 4.15) };
                b.bx(Body, [x0, 11.0 + k as f32, z - 2.0], [x1, 15.0 + k as f32 * 0.5, z + 2.2], Fur, rgb(spot), Dc::None);
            }
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-1.2, -8.2, -1.2], [1.2, 0.6, 1.2], Fur, rgb(base), Dc::None);
                b.bx(bone, [-1.3, -9.0, -1.3], [1.3, -8.0, 1.3], Plain, rgb(0x2a2420), Dc::None);
            }
            b.bx(Head, [-2.8, -3.0, -5.2], [2.8, 3.0, 0.6], Fur, rgb(base), eye(0.3, 0.3, 2));
            b.bx(Head, [-2.0, -3.2, -6.4], [2.0, -0.4, -5.0], Fur, rgb(0xe8b8a8), Dc::Nose(0x6a4a44));
            for side in [-1.0f32, 1.0] {
                let hm = Mat4::from_translation(Vec3::new(side * 2.6, 2.4, -2.2)) * Mat4::from_rotation_z(side * -1.1);
                b.part(Head, hm, [-0.4, 0.0, -0.4], [0.4, 2.4, 0.4], Plain, rgb(0xe8e0c8), Dc::None);
                let em = Mat4::from_translation(Vec3::new(side * 2.8, 1.2, -1.0)) * Mat4::from_rotation_z(side * 1.2);
                let (a, c) = if side < 0.0 { ([-1.8, -0.4, -0.5], [0.0, 0.6, 0.6]) } else { ([0.0, -0.4, -0.5], [1.8, 0.6, 0.6]) };
                b.part(Head, em, a, c, Fur, rgb(base), Dc::None);
            }
            b.bx(Tail, [-0.4, -7.0, -0.2], [0.4, 0.2, 0.6], Fur, rgb(base), Dc::None);
            b.bx(Tail, [-0.7, -8.6, -0.4], [0.7, -6.8, 0.8], Hair, rgb(spot), Dc::None);
        }
        Species::Pig => {
            let skin = rgb([0xf0a8a0, 0xe89a8e, 0x6a4a3e][variant as usize % 3]);
            b.bx(Body, [-3.2, 5.0, -5.2], [3.2, 11.2, 5.6], Flesh, skin, Dc::Belly(0xf8c0b8));
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-1.0, -5.0, -1.0], [1.0, 0.6, 1.0], Flesh, shade(skin, 0.95), Dc::None);
            }
            b.bx(Head, [-2.8, -2.8, -4.4], [2.8, 2.6, 0.5], Flesh, skin, eye(0.3, 0.3, 2));
            b.bx(Head, [-1.4, -2.0, -5.4], [1.4, 0.0, -4.4], Flesh, shade(skin, 0.85), Dc::Nose(0x9a5a5a));
            for side in [-1.0f32, 1.0] {
                let em = Mat4::from_translation(Vec3::new(side * 1.8, 2.4, -2.6)) * Mat4::from_rotation_x(-0.6);
                b.part(Head, em, [-0.9, 0.0, -0.3], [0.9, 1.8, 0.3], Flesh, shade(skin, 0.95), Dc::None);
            }
            let tm = Mat4::from_rotation_x(0.8);
            b.part(Tail, tm, [-0.3, -0.3, 0.0], [0.3, 0.3, 1.6], Flesh, skin, Dc::None);
        }
        Species::Horse => {
            // classic proportions: about two and a half head-lengths tall at the withers and as long
            // as it is tall, chest as deep as the legs are long, a neck one and a half heads long
            let v = variant as usize % 4;
            let coat = rgb([0x7a4a28, 0x262020, 0xd8d4cc, 0xa8602c][v]);
            let mane = rgb([0x1e1612, 0x121010, 0xb8b2a8, 0x6a3818][v]);
            // bay horses have black "points" (lower legs), the chestnut has white socks and a blaze
            let points = rgb([0x1e1814, 0x1a1616, 0xc8c2b8, 0xa8602c][v]);
            let white = rgb(0xf2eee6);
            let hoof = rgb(0x3a3430);
            // body: barrel, deeper shoulders with the withers on top, round hindquarters
            b.bx(Body, [-3.1, 10.6, -7.0], [3.1, 17.4, 7.0], Fur, coat, Dc::None);
            b.bx(Body, [-3.2, 11.2, -8.6], [3.2, 18.2, -3.6], Fur, coat, Dc::None);
            b.bx(Body, [-3.25, 11.0, 3.6], [3.25, 17.9, 8.8], Fur, coat, Dc::None);
            b.bx(Body, [-2.6, 17.8, 4.4], [2.6, 18.4, 8.2], Fur, coat, Dc::None); // round croup
            b.bx(Body, [-2.4, 18.0, -8.0], [2.4, 18.8, -5.2], Fur, coat, Dc::None); // withers
            for (k, bone) in [LegL, LegR, ArmL, ArmR].into_iter().enumerate() {
                let front = k >= 2;
                let sock = if v == 3 && (k == 1 || k == 2) { white } else { points };
                if front {
                    b.bx(bone, [-1.3, -5.0, -1.4], [1.3, 0.8, 1.4], Fur, coat, Dc::None); // forearm
                    b.bx(bone, [-1.1, -6.3, -1.2], [1.1, -4.8, 1.2], Fur, if v == 0 { sock } else { coat }, Dc::None); // knee
                } else {
                    b.bx(bone, [-1.4, -5.2, -1.3], [1.4, 0.8, 1.9], Fur, coat, Dc::None); // gaskin
                    b.bx(bone, [-1.1, -6.6, -1.0], [1.1, -5.0, 1.7], Fur, if v == 0 { sock } else { coat }, Dc::None); // hock
                }
                b.bx(bone, [-0.85, -10.0, -0.9], [0.85, -6.0, 0.9], Fur, sock, Dc::None); // cannon
                b.bx(bone, [-1.0, -10.7, -1.05], [1.0, -9.8, 1.1], Hair, sock, Dc::None); // fetlock
                b.bx(bone, [-1.15, -11.5, -1.3], [1.15, -10.6, 1.05], Plain, hoof, Dc::None); // hoof
            }
            // neck: thick at the shoulders, thinner up at the head, leaning forward
            let neck = Mat4::from_rotation_x(-0.72);
            b.part(Head, neck, [-1.7, -2.0, -3.0], [1.7, 6.0, 2.2], Fur, coat, Dc::None);
            b.part(Head, neck, [-1.45, 5.0, -2.2], [1.45, 10.6, 1.7], Fur, coat, Dc::None);
            // mane along the crest, forelock between the ears
            b.part(Head, neck, [-0.55, -0.5, 1.6], [0.55, 11.4, 2.9], Hair, mane, Dc::Bangs);
            b.part(Head, neck, [-1.75, 2.0, 1.2], [-0.4, 10.8, 2.5], Hair, mane, Dc::Bangs);
            // head: hangs forward and down from the poll
            let poll = neck.transform_point3(Vec3::new(0.0, 10.2, -0.3));
            let hm = Mat4::from_translation(poll) * Mat4::from_rotation_x(-0.62);
            b.part(Head, hm, [-1.75, -2.0, -4.6], [1.75, 1.4, 1.0], Fur, coat, eye(0.62, 0.3, 2)); // skull
            b.part(Head, hm, [-1.85, -3.3, -3.2], [1.85, -1.6, 0.9], Fur, coat, Dc::None); // cheeks / jaw
            b.part(Head, hm, [-1.35, -2.2, -7.6], [1.35, 0.8, -4.4], Fur, shade(coat, 0.92), Dc::Nose(0x1a1414)); // muzzle
            if v == 3 || v == 0 {
                // white blaze / star down the face
                b.part(Head, hm, [-0.45, 0.75, -7.0], [0.45, 1.45, -1.5], Fur, white, Dc::None);
            }
            b.part(Head, hm, [-0.7, 1.3, -1.2], [0.7, 2.0, 0.6], Hair, mane, Dc::Bangs); // forelock
            for side in [-1.0f32, 1.0] {
                let em = hm * Mat4::from_translation(Vec3::new(side * 0.95, 1.2, 0.3)) * Mat4::from_rotation_x(0.25) * Mat4::from_rotation_z(-side * 0.15);
                b.part(Head, em, [-0.45, 0.0, -0.3], [0.45, 2.1, 0.35], Fur, coat, Dc::None);
            }
            // tail: a short dock, then long hair falling down
            let dock = Mat4::from_rotation_x(-0.6);
            b.part(Tail, dock, [-0.75, -2.6, -0.4], [0.75, 0.5, 1.1], Hair, mane, Dc::None);
            let hair = dock * Mat4::from_translation(Vec3::new(0.0, -2.2, 0.4)) * Mat4::from_rotation_x(0.45);
            b.part(Tail, hair, [-1.05, -9.0, -0.7], [1.05, 0.3, 0.9], Hair, mane, Dc::Bangs);
            if saddled {
                let leather = rgb(0x6a3a1a);
                b.bx(Body, [-3.4, 18.2, -4.0], [3.4, 18.9, 1.6], Leather, leather, Dc::None);
                b.bx(Body, [-2.2, 18.8, 0.6], [2.2, 19.8, 1.8], Leather, shade(leather, 0.9), Dc::None); // cantle
                b.bx(Body, [-1.6, 18.8, -4.2], [1.6, 19.6, -3.2], Leather, shade(leather, 0.9), Dc::None); // pommel
                for sd in [-1.0f32, 1.0] {
                    let x0 = if sd < 0.0 { -3.55 } else { 3.35 };
                    b.bx(Body, [x0, 12.0, -2.2], [x0 + 0.2, 18.4, -1.6], Leather, shade(leather, 0.8), Dc::None); // girth strap
                    b.bx(Body, [x0 - sd * 0.1, 11.0, -2.6], [x0 + 0.3, 12.0, -1.2], Metal, rgb(0xb8b8c0), Dc::None); // stirrup
                }
                // bridle
                b.part(Head, hm, [-1.8, -1.2, -5.2], [1.8, -0.7, -4.8], Leather, leather, Dc::None);
            }
        }
        Species::Goat => {
            let coat = rgb([0xeeeae2, 0x8a7a68, 0x4a3a30][variant as usize % 3]);
            b.bx(Body, [-2.5, 8.0, -4.6], [2.5, 13.6, 5.0], Fur, coat, Dc::Belly(0xd8d0c4));
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-0.7, -7.4, -0.7], [0.7, 0.6, 0.7], Fur, coat, Dc::None);
                b.bx(bone, [-0.8, -8.0, -0.8], [0.8, -7.2, 0.8], Plain, rgb(0x3a3430), Dc::None);
            }
            b.bx(Head, [-1.6, -2.2, -4.6], [1.6, 2.2, 0.4], Fur, coat, eye(0.3, 0.3, 2));
            b.bx(Head, [-1.0, -2.2, -5.4], [1.0, -0.2, -4.6], Fur, shade(coat, 0.9), Dc::Nose(0x3a2a2a));
            b.bx(Head, [-0.5, -4.4, -4.6], [0.5, -2.2, -3.6], Hair, shade(coat, 0.85), Dc::Bangs); // beard
            for side in [-1.0f32, 1.0] {
                let hm = Mat4::from_translation(Vec3::new(side * 0.9, 2.0, -1.8)) * Mat4::from_rotation_x(0.9);
                b.part(Head, hm, [-0.4, 0.0, -0.4], [0.4, 3.6, 0.5], Plain, rgb(0x8a7e6a), Dc::None);
                let em = Mat4::from_translation(Vec3::new(side * 1.6, 1.0, -1.2)) * Mat4::from_rotation_z(side * 1.3);
                let (a, c) = if side < 0.0 { ([-1.6, -0.3, -0.4], [0.0, 0.5, 0.5]) } else { ([0.0, -0.3, -0.4], [1.6, 0.5, 0.5]) };
                b.part(Head, em, a, c, Fur, coat, Dc::None);
            }
            b.bx(Tail, [-0.5, -0.4, -0.2], [0.5, 1.8, 0.8], Fur, coat, Dc::None);
        }
        Species::Wolf => {
            let (fur, light) = [(0x7a7a80, 0xd8d4cc), (0xeeeeec, 0xffffff), (0x3a3634, 0x7a706a)][variant as usize % 3];
            let (fur, light) = (rgb(fur), rgb(light));
            b.bx(Body, [-2.2, 7.0, -5.6], [2.2, 11.8, 5.4], Fur, fur, Dc::Belly(0xd8d4cc));
            b.bx(Body, [-2.6, 8.2, -5.8], [2.6, 12.6, -1.6], Fur, shade(fur, 1.08), Dc::None); // ruff
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-0.8, -7.0, -0.8], [0.8, 0.6, 0.8], Fur, fur, Dc::None);
            }
            b.bx(Head, [-2.0, -1.6, -3.8], [2.0, 2.2, 0.4], Fur, fur, Dc::AnimalEye { u: 0.14, v: 0.3, size: 2, front: true });
            b.bx(Head, [-1.0, -1.6, -6.4], [1.0, 0.4, -3.8], Fur, light, Dc::Nose(0x141010));
            for side in [-1.0f32, 1.0] {
                let em = Mat4::from_translation(Vec3::new(side * 1.2, 2.2, -1.2));
                b.part(Head, em, [-0.7, 0.0, -0.4], [0.7, 2.0, 0.4], Fur, fur, Dc::None);
            }
            let tm = Mat4::from_rotation_x(-0.9);
            b.part(Tail, tm, [-0.9, -0.9, 0.0], [0.9, 0.9, 6.0], Fur, fur, Dc::None);
            b.part(Tail, tm, [-0.9, -0.9, 5.8], [0.9, 0.9, 7.0], Fur, light, Dc::None);
        }
        Species::Bear => {
            let fur = rgb([0x5a3a22, 0xf2f0ea, 0x2a201c][variant as usize % 3]);
            b.bx(Body, [-4.4, 8.0, -7.0], [4.4, 17.0, 7.0], Fur, fur, Dc::None);
            b.bx(Body, [-4.0, 15.0, -5.6], [4.0, 18.2, 0.0], Fur, shade(fur, 1.05), Dc::None); // hump
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-1.6, -8.0, -1.6], [1.6, 1.0, 1.6], Fur, shade(fur, 0.92), Dc::None);
                b.bx(bone, [-1.7, -8.0, -2.4], [1.7, -7.0, 1.0], Plain, rgb(0x2a2420), Dc::None);
            }
            b.bx(Head, [-3.0, -2.6, -4.6], [3.0, 2.8, 0.6], Fur, fur, Dc::AnimalEye { u: 0.18, v: 0.35, size: 2, front: true });
            b.bx(Head, [-1.6, -2.6, -6.8], [1.6, 0.0, -4.6], Fur, shade(fur, if variant == 1 { 0.9 } else { 1.25 }), Dc::Nose(0x141010));
            for side in [-1.0f32, 1.0] {
                b.bx(Head, [side * 2.2 - 0.9, 2.4, -2.4], [side * 2.2 + 0.9, 3.8, -1.2], Fur, fur, Dc::None);
            }
            b.bx(Tail, [-0.8, -0.8, -0.2], [0.8, 0.8, 1.2], Fur, fur, Dc::None);
        }
        Species::Squirrel => {
            let fur = rgb([0xb0582a, 0x7a7678][variant as usize % 2]);
            b.bx(Body, [-1.0, 1.4, -1.6], [1.0, 3.8, 1.6], Fur, fur, Dc::Belly(0xf0e4d0));
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-0.4, -1.5, -0.5], [0.4, 0.2, 0.4], Fur, fur, Dc::None);
            }
            b.bx(Head, [-1.0, -0.6, -1.6], [1.0, 1.4, 0.4], Fur, fur, eye(0.3, 0.3, 1));
            for side in [-1.0f32, 1.0] {
                b.bx(Head, [side * 0.6 - 0.25, 1.4, -0.4], [side * 0.6 + 0.25, 2.2, 0.0], Fur, fur, Dc::None);
            }
            let tm = Mat4::from_rotation_x(-1.0);
            b.part(Tail, tm, [-0.9, -0.6, 0.0], [0.9, 0.9, 4.2], Fur, shade(fur, 1.1), Dc::None);
            let tm2 = Mat4::from_rotation_x(-2.2) * Mat4::from_translation(Vec3::new(0.0, 0.0, -1.0));
            b.part(Tail, tm2, [-0.9, -3.4, -0.9], [0.9, -0.6, 0.9], Fur, shade(fur, 1.15), Dc::None);
        }
        Species::Duck => {
            let (bodyc, headc) = if variant == 1 { (0xc8b08a, 0xa8906a) } else { (0x9a8a78, 0x2a6a3a) };
            b.bx(Body, [-1.8, 2.0, -2.6], [1.8, 4.8, 3.2], Fur, rgb(bodyc), Dc::Belly(0xe8e0d4));
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-0.4, -2.4, -1.8], [0.4, 0.2, 2.4], Fur, shade(rgb(bodyc), 0.85), Dc::Bangs);
            }
            for bone in [LegL, LegR] {
                b.bx(bone, [-0.25, -2.0, -0.25], [0.25, 0.2, 0.25], Plain, rgb(0xf09030), Dc::None);
                b.bx(bone, [-0.6, -2.0, -1.0], [0.6, -1.8, 0.3], Plain, rgb(0xf09030), Dc::None);
            }
            b.bx(Head, [-1.0, -0.4, -1.6], [1.0, 2.0, 0.6], Fur, rgb(headc), eye(0.32, 0.3, 1));
            b.bx(Head, [-0.6, 0.0, -2.8], [0.6, 0.6, -1.6], Plain, rgb(0xf0b030), Dc::None);
            b.bx(Tail, [-0.8, -0.2, 0.0], [0.8, 0.8, 1.2], Fur, rgb(bodyc), Dc::None);
        }
        Species::Frog => {
            let skin = rgb([0x4a9a3a, 0x6a8a2a, 0x3a7a8a][variant as usize % 3]);
            b.bx(Body, [-1.5, 0.4, -1.4], [1.5, 2.2, 1.8], Flesh, skin, Dc::Belly(0xe8e0a0));
            for bone in [LegL, LegR] {
                b.bx(bone, [-0.6, -1.0, -1.6], [0.6, 0.4, 0.6], Flesh, shade(skin, 0.9), Dc::None);
            }
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-0.3, -1.0, -0.3], [0.3, 0.2, 0.3], Flesh, skin, Dc::None);
            }
            b.bx(Head, [-1.4, -0.2, -1.6], [1.4, 1.0, 0.4], Flesh, skin, Dc::None);
            for side in [-1.0f32, 1.0] {
                b.bx(Head, [side * 0.8 - 0.5, 0.8, -1.2], [side * 0.8 + 0.5, 1.7, -0.3], Flesh, skin, Dc::AnimalEye { u: 0.15, v: 0.1, size: 2, front: true });
            }
        }
        Species::Turtle => {
            let shell = rgb([0x3a5a2a, 0x5a4a2a][variant as usize % 2]);
            let skin = rgb(0x6a8a4a);
            b.bx(Body, [-3.0, 1.4, -3.4], [3.0, 3.2, 3.4], Leather, shell, Dc::None);
            b.bx(Body, [-2.4, 3.2, -2.6], [2.4, 4.6, 2.6], Leather, shade(shell, 1.1), Dc::None);
            b.bx(Body, [-2.8, 0.9, -3.0], [2.8, 1.5, 3.0], Plain, rgb(0xc8b87a), Dc::None);
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-0.8, -1.6, -0.8], [0.8, 0.4, 0.8], Flesh, skin, Dc::None);
            }
            b.bx(Head, [-0.9, -0.6, -2.2], [0.9, 1.0, 0.2], Flesh, skin, eye(0.3, 0.35, 1));
            b.bx(Tail, [-0.3, -0.3, 0.0], [0.3, 0.3, 1.0], Flesh, skin, Dc::None);
        }
        Species::Crab => {
            let c = rgb([0xd8482a, 0xc87a3a][variant as usize % 2]);
            b.bx(Body, [-2.2, 1.4, -1.6], [2.2, 3.0, 1.6], Leather, c, Dc::None);
            for bone in [LegL, LegR] {
                for k in 0..3 {
                    let z = -1.0 + k as f32;
                    b.bx(bone, [-0.25, -1.6, z - 0.2], [0.25, 0.2, z + 0.2], Leather, shade(c, 0.9), Dc::None);
                }
            }
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-0.4, -0.4, -1.8], [0.4, 0.4, 0.2], Leather, c, Dc::None);
                b.bx(bone, [-0.8, -0.6, -3.2], [0.8, 0.8, -1.6], Leather, shade(c, 1.1), Dc::None);
            }
            for side in [-1.0f32, 1.0] {
                b.bx(Head, [side * 0.8 - 0.2, 0.0, -0.2], [side * 0.8 + 0.2, 1.2, 0.2], Leather, c, Dc::None);
                b.bx(Head, [side * 0.8 - 0.4, 1.0, -0.4], [side * 0.8 + 0.4, 1.8, 0.4], Plain, rgb(0x141010), Dc::None);
            }
        }
        Species::Penguin => {
            b.bx(Body, [-1.9, 1.5, -1.6], [1.9, 8.0, 1.9], Fur, rgb(0x1e2228), Dc::Belly(0xf4f2ee));
            b.bx(Body, [-1.5, 1.6, -1.75], [1.5, 7.0, -1.5], Fur, rgb(0xf4f2ee), Dc::None);
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-0.3, -4.6, -0.8], [0.3, 0.2, 0.8], Fur, rgb(0x1e2228), Dc::None);
            }
            for bone in [LegL, LegR] {
                b.bx(bone, [-0.6, -1.5, -1.0], [0.6, -1.1, 0.4], Plain, rgb(0xf0a030), Dc::None);
            }
            b.bx(Head, [-1.5, 0.0, -1.5], [1.5, 2.6, 1.4], Fur, rgb(0x1e2228), Dc::AnimalEye { u: 0.15, v: 0.35, size: 1, front: true });
            b.bx(Head, [-1.1, 0.2, -1.6], [1.1, 1.4, -1.45], Fur, rgb(0xf4f2ee), Dc::None);
            b.bx(Head, [-0.4, 0.6, -2.4], [0.4, 1.2, -1.5], Plain, rgb(0xf0a030), Dc::None);
        }
        Species::Camel => {
            let coat = rgb([0xc8a068, 0xa8804a][variant as usize % 2]);
            b.bx(Body, [-3.1, 12.6, -7.2], [3.1, 19.4, 7.2], Fur, coat, Dc::None);
            b.bx(Body, [-2.5, 18.8, -3.0], [2.5, 23.2, 3.4], Fur, shade(coat, 1.05), Dc::None); // hump
            b.bx(Body, [-1.8, 22.8, -1.8], [1.8, 24.0, 2.2], Fur, shade(coat, 1.08), Dc::None);
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-1.25, -5.0, -1.25], [1.25, 0.6, 1.25], Fur, coat, Dc::None);
                b.bx(bone, [-1.05, -6.2, -1.05], [1.05, -4.8, 1.05], Fur, shade(coat, 0.92), Dc::None); // knee
                b.bx(bone, [-0.85, -12.4, -0.85], [0.85, -6.0, 0.85], Fur, coat, Dc::None);
                b.bx(bone, [-1.4, -13.0, -1.6], [1.4, -12.2, 1.3], Plain, rgb(0x6a5a4a), Dc::None);
            }
            let neck = Mat4::from_rotation_x(-0.9);
            b.part(Head, neck, [-1.4, -1.5, -1.6], [1.4, 7.4, 1.6], Fur, coat, Dc::None);
            let hm = Mat4::from_translation(Vec3::new(0.0, 5.6, -4.6)) * Mat4::from_rotation_x(0.2);
            b.part(Head, hm, [-1.4, -1.0, -4.8], [1.4, 1.8, 0.6], Fur, coat, eye(0.25, 0.25, 2));
            b.part(Head, hm, [-1.0, -1.1, -5.6], [1.0, 0.6, -4.6], Fur, shade(coat, 0.85), Dc::Nose(0x3a2a20));
            b.bx(Tail, [-0.4, -5.0, -0.2], [0.4, 0.3, 0.6], Fur, coat, Dc::None);
            if saddled {
                // a blanket and a seat behind the hump
                let cloth = rgb(0xa83a2a);
                b.bx(Body, [-3.3, 15.0, 2.8], [3.3, 19.8, 6.4], Cloth, cloth, Dc::Hem);
                b.bx(Body, [-2.4, 19.6, 3.2], [2.4, 20.6, 6.0], Leather, rgb(0x6a3a1a), Dc::None);
            }
        }
        Species::Deadwood => {
            // a walking husk of dead wood with a cold light in its eyes
            let bark = rgb([0x6a6258, 0x4a4038][variant as usize % 2]);
            let dark = shade(bark, 0.7);
            let glow = rgb(0xd8ff6a);
            b.bx(Body, [-2.4, 12.0, -1.3], [2.4, 18.0, 1.3], Leather, bark, Dc::None); // hips & belly
            b.bx(Body, [-3.0, 17.5, -1.6], [3.0, 24.2, 1.6], Leather, bark, Dc::None); // chest
            for k in 0..3 {
                let y = 18.4 + k as f32 * 1.7;
                b.bx(Body, [-3.15, y, -1.75], [3.15, y + 0.5, 1.75], Leather, dark, Dc::None); // rib-like rings
            }
            b.bx(Body, [-0.5, 21.0, 1.5], [0.5, 27.0, 2.3], Leather, dark, Dc::None); // a branch from the back
            for bone in [LegL, LegR] {
                b.bx(bone, [-1.0, -13.0, -1.0], [1.0, 0.5, 1.0], Leather, bark, Dc::None);
                b.bx(bone, [-1.3, -13.0, -1.8], [1.3, -12.0, 1.0], Leather, dark, Dc::None); // root feet
            }
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-0.8, -12.5, -0.8], [0.8, 0.8, 0.8], Leather, bark, Dc::None);
                b.bx(bone, [-1.1, -14.0, -1.1], [1.1, -12.0, 1.1], Leather, dark, Dc::None); // twig claws
            }
            b.bx(Head, [-2.0, 0.0, -2.0], [2.0, 4.8, 2.0], Leather, bark, Dc::None);
            for sd in [-1.0f32, 1.0] {
                b.bx(Head, [sd * 0.9 - 0.45, 2.3, -2.15], [sd * 0.9 + 0.45, 3.0, -1.95], Plain, glow, Dc::None);
                let cm = Mat4::from_translation(Vec3::new(sd * 1.2, 4.6, 0.0)) * Mat4::from_rotation_z(-sd * 0.5);
                b.part(Head, cm, [-0.3, 0.0, -0.3], [0.3, 3.2, 0.3], Leather, dark, Dc::None); // twig crown
            }
            b.bx(Head, [-0.8, 0.8, -2.1], [0.8, 1.3, -1.95], Plain, rgb(0x1a1612), Dc::None); // mouth crack
        }
        Species::Crawler => {
            // a big cave spider-beetle: shiny black shell, many red eyes, legs spread wide
            let shell = rgb([0x2a2430, 0x3a2a22][variant as usize % 2]);
            let eye_c = rgb(0xe8302a);
            b.bx(Body, [-2.2, 2.6, -3.2], [2.2, 5.6, 0.6], Leather, shell, Dc::None); // front body
            b.bx(Body, [-3.0, 2.8, 0.2], [3.0, 7.2, 6.4], Leather, shade(shell, 1.15), Dc::None); // abdomen
            b.bx(Body, [-1.0, 6.9, 1.6], [1.0, 7.4, 5.2], Leather, rgb(0x6a2a3a), Dc::None); // stripe
            for (bone, sd) in [(LegL, -1.0f32), (LegR, 1.0), (ArmL, -1.0), (ArmR, 1.0)] {
                let (x0, x1) = if sd < 0.0 { (-3.6, 0.0) } else { (0.0, 3.6) };
                b.bx(bone, [x0, -0.3, -0.4], [x1, 0.5, 0.4], Leather, shell, Dc::None); // thigh out to the side
                let kx = sd * 3.3;
                b.bx(bone, [kx - 0.4, -4.0, -0.4], [kx + 0.4, 0.3, 0.4], Leather, shade(shell, 0.8), Dc::None);
                // a second pair close by
                b.bx(bone, [x0 * 0.9, -0.2, -1.6], [x1 * 0.9, 0.5, -1.0], Leather, shell, Dc::None);
                let kx2 = sd * 3.0;
                b.bx(bone, [kx2 - 0.35, -4.0, -1.6], [kx2 + 0.35, 0.3, -1.0], Leather, shade(shell, 0.8), Dc::None);
            }
            b.bx(Head, [-1.6, -1.4, -2.4], [1.6, 1.2, 0.4], Leather, shell, Dc::None);
            for (x, y) in [(-0.9f32, 0.4f32), (0.9, 0.4), (-0.4, 0.8), (0.4, 0.8), (-1.2, -0.2), (1.2, -0.2)] {
                b.bx(Head, [x - 0.22, y - 0.22, -2.55], [x + 0.22, y + 0.22, -2.35], Plain, eye_c, Dc::None);
            }
            for sd in [-1.0f32, 1.0] {
                b.bx(Head, [sd * 0.6 - 0.25, -2.4, -2.6], [sd * 0.6 + 0.25, -1.2, -2.0], Plain, rgb(0xd8d0c0), Dc::None); // fangs
            }
        }
        Species::Boat => {
            // a wooden rowing boat: hull, rim, two benches and oars
            let wood = rgb([0xa8784a, 0x5a3a22, 0xc8a870][variant as usize % 3]);
            let dark = shade(wood, 0.75);
            b.bx(Body, [-5.0, 0.0, -9.0], [5.0, 1.2, 9.0], Leather, dark, Dc::None); // bottom
            for sd in [-1.0f32, 1.0] {
                let x0 = if sd < 0.0 { -6.0 } else { 5.0 };
                b.bx(Body, [x0, 0.0, -9.0], [x0 + 1.0, 5.0, 9.0], Leather, wood, Dc::None); // sides
                let z0 = if sd < 0.0 { -10.0 } else { 9.0 };
                b.bx(Body, [-5.0, 0.6, z0], [5.0, 5.0, z0 + 1.0], Leather, wood, Dc::None); // ends
                b.bx(Body, [x0 - 0.2, 4.6, -9.4], [x0 + 1.2, 5.4, 9.4], Leather, shade(wood, 1.12), Dc::None); // rim
                // oars resting in their locks
                let om = Mat4::from_translation(Vec3::new(sd * 6.4, 4.6, 0.0)) * Mat4::from_rotation_z(sd * 0.25) * Mat4::from_rotation_x(0.2);
                b.part(Body, om, [-0.35, -0.35, -7.0], [0.35, 0.35, 5.0], Leather, shade(wood, 1.05), Dc::None);
                b.part(Body, om, [-0.2, -1.3, -10.0], [0.2, 1.3, -7.0], Leather, shade(wood, 1.05), Dc::None);
            }
            b.bx(Body, [-5.0, 3.0, -1.0], [5.0, 3.8, 1.5], Leather, shade(wood, 1.1), Dc::None); // bench
            b.bx(Body, [-5.0, 3.0, 5.0], [5.0, 3.8, 7.0], Leather, shade(wood, 1.1), Dc::None);
        }
        Species::MagmaWarden => {
            // the guardian of the volcano's heart: a hulking giant of basalt with molten seams
            let rock = rgb(0x2a2220);
            let rock2 = rgb(0x3e3430);
            let fire = rgb(0xff6a10);
            let glow = rgb(0xffd040);
            b.bx(Body, [-4.4, 9.0, -2.8], [4.4, 18.6, 3.0], Leather, rock, Dc::None);
            b.bx(Body, [-4.8, 15.0, -3.2], [4.8, 19.4, 3.4], Leather, rock2, Dc::None); // shoulders
            b.bx(Body, [-0.6, 9.6, -3.0], [0.6, 17.8, -2.8], Plain, fire, Dc::None); // molten core seam
            b.bx(Body, [-3.0, 13.4, -3.0], [3.0, 14.2, -2.8], Plain, fire, Dc::None);
            b.bx(Body, [-1.6, 12.0, -3.1], [1.6, 15.6, -2.9], Plain, glow, Dc::None); // the heart
            for (x, y) in [(-3.6f32, 19.4f32), (3.6, 19.4), (-2.0, 19.4), (2.0, 19.4)] {
                b.bx(Body, [x - 0.6, y, -0.6], [x + 0.6, y + 2.4, 0.6], Leather, rock2, Dc::None); // spikes
                b.bx(Body, [x - 0.3, y + 2.4, -0.3], [x + 0.3, y + 3.0, 0.3], Plain, fire, Dc::None);
            }
            for bone in [LegL, LegR] {
                b.bx(bone, [-1.6, -9.0, -1.8], [1.6, 0.4, 1.8], Leather, rock, Dc::None);
                b.bx(bone, [-1.8, -9.0, -2.4], [1.8, -7.6, 1.8], Leather, rock2, Dc::None);
                b.bx(bone, [-0.3, -6.0, -1.9], [0.3, -1.0, -1.8], Plain, fire, Dc::None);
            }
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-1.6, -9.0, -1.6], [1.6, 0.8, 1.6], Leather, rock, Dc::None);
                b.bx(bone, [-2.2, -11.4, -2.2], [2.2, -8.4, 2.2], Leather, rock2, Dc::None); // huge fists
                b.bx(bone, [-2.3, -10.4, -1.0], [2.3, -9.6, 1.0], Plain, fire, Dc::None);
            }
            b.bx(Head, [-2.4, 0.0, -2.6], [2.4, 4.4, 2.2], Leather, rock, Dc::None);
            b.bx(Head, [-2.6, 3.6, -2.8], [2.6, 4.6, 2.4], Leather, rock2, Dc::None); // brow
            for sd in [-1.0f32, 1.0] {
                b.bx(Head, [sd * 1.1 - 0.55, 2.2, -2.75], [sd * 1.1 + 0.55, 3.0, -2.6], Plain, glow, Dc::None);
                let hm = Mat4::from_translation(Vec3::new(sd * 2.4, 3.8, 0.0)) * Mat4::from_rotation_z(-sd * 0.9);
                b.part(Head, hm, [-0.5, 0.0, -0.5], [0.5, 3.0, 0.5], Leather, rock2, Dc::None);
                b.part(Head, hm, [-0.3, 3.0, -0.3], [0.3, 4.0, 0.3], Plain, fire, Dc::None);
            }
            b.bx(Head, [-1.4, 0.6, -2.75], [1.4, 1.2, -2.6], Plain, fire, Dc::None); // mouth glow
            b.bx(Tail, [-0.1, -0.1, 0.0], [0.1, 0.1, 0.2], Plain, rock, Dc::None);
        }
        Species::Skyray => {
            // a gliding ray of the sky islands, pale with glowing spots
            let c = rgb([0x9ad8f0, 0xc8b0f0][variant as usize % 2]);
            let belly = rgb(0xf0f8ff);
            b.bx(Body, [-2.0, 0.4, -3.0], [2.0, 1.8, 3.0], Flesh, c, Dc::None);
            b.bx(Body, [-1.6, 0.2, -2.6], [1.6, 0.5, 2.6], Flesh, belly, Dc::None);
            for (bone, sd) in [(ArmL, -1.0f32), (ArmR, 1.0)] {
                let (x0, x1) = if sd < 0.0 { (-6.5, 0.0) } else { (0.0, 6.5) };
                b.bx(bone, [x0, -0.3, -2.4], [x1, 0.3, 2.0], Flesh, c, Dc::None);
                b.bx(bone, [sd * 3.2 - 0.4, 0.3, -0.6], [sd * 3.2 + 0.4, 0.45, 0.2], Plain, rgb(0xd0ffff), Dc::None);
            }
            b.bx(Head, [-1.4, -0.6, -1.6], [1.4, 0.8, 0.2], Flesh, c, eye(0.25, 0.3, 1));
            b.bx(Tail, [-0.3, -0.3, 0.0], [0.3, 0.3, 6.0], Flesh, shade(c, 0.9), Dc::None);
            b.bx(Tail, [-0.5, -0.5, 5.6], [0.5, 0.5, 6.6], Plain, rgb(0xd0ffff), Dc::None);
        }
        Species::Puffkin => {
            // a round fluffy cloud critter with tiny feet
            let c = rgb([0xf4f6fa, 0xf8e0f0, 0xe0f0ff][variant as usize % 3]);
            b.bx(Body, [-3.0, 2.0, -3.0], [3.0, 7.6, 3.0], Fur, c, Dc::None);
            b.bx(Body, [-3.4, 3.0, -2.4], [3.4, 6.8, 2.4], Fur, shade(c, 0.96), Dc::None);
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-0.6, -2.0, -0.6], [0.6, 0.2, 0.6], Plain, rgb(0x8a7a9a), Dc::None);
            }
            b.bx(Head, [-2.0, -1.6, -2.2], [2.0, 1.6, -1.2], Fur, c, eye(0.3, 0.35, 1));
            b.bx(Head, [-0.5, -0.8, -2.35], [0.5, -0.2, -2.2], Plain, rgb(0xf08aa8), Dc::None);
            b.bx(Tail, [-0.8, -0.8, 0.0], [0.8, 0.8, 1.4], Fur, c, Dc::None);
        }
        Species::Cinderling => {
            // a little fire imp of basalt with glowing cracks and ember horns
            let rock = rgb(0x2e2826);
            let fire = rgb(0xff7a1a);
            b.bx(Body, [-2.0, 5.8, -1.4], [2.0, 12.4, 1.4], Leather, rock, Dc::None);
            b.bx(Body, [-0.4, 6.4, -1.55], [0.4, 11.6, -1.4], Plain, fire, Dc::None); // glowing seam
            b.bx(Body, [-1.6, 9.0, -1.55], [1.6, 9.5, -1.4], Plain, fire, Dc::None);
            for bone in [LegL, LegR] {
                b.bx(bone, [-0.8, -6.0, -0.8], [0.8, 0.4, 0.8], Leather, rock, Dc::None);
            }
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-0.6, -6.0, -0.6], [0.6, 0.6, 0.6], Leather, rock, Dc::None);
                b.bx(bone, [-0.75, -6.8, -0.75], [0.75, -5.6, 0.75], Plain, fire, Dc::None); // burning hands
            }
            b.bx(Head, [-1.9, 0.0, -1.8], [1.9, 3.6, 1.8], Leather, rock, Dc::None);
            for sd in [-1.0f32, 1.0] {
                b.bx(Head, [sd * 0.85 - 0.4, 1.6, -1.95], [sd * 0.85 + 0.4, 2.3, -1.8], Plain, rgb(0xffe060), Dc::None);
                let hm = Mat4::from_translation(Vec3::new(sd * 1.3, 3.4, 0.0)) * Mat4::from_rotation_z(-sd * 0.4);
                b.part(Head, hm, [-0.35, 0.0, -0.35], [0.35, 2.0, 0.35], Plain, fire, Dc::None);
            }
            b.bx(Tail, [-0.3, -0.3, 0.0], [0.3, 0.3, 3.0], Leather, rock, Dc::None);
            b.bx(Tail, [-0.5, -0.5, 2.8], [0.5, 0.5, 3.8], Plain, fire, Dc::None);
        }
        Species::Scorpion => {
            let c = rgb([0x2a2420, 0xc8a050][variant as usize % 2]);
            b.bx(Body, [-1.4, 0.7, -2.2], [1.4, 1.9, 2.0], Leather, c, Dc::None);
            for bone in [LegL, LegR] {
                for k in 0..3 {
                    let z = -1.4 + k as f32 * 1.1;
                    b.bx(bone, [-0.15, -0.9, z - 0.15], [1.2, -0.6, z + 0.15], Leather, shade(c, 0.9), Dc::None);
                }
            }
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-0.3, -0.3, -1.6], [0.3, 0.3, 0.2], Leather, c, Dc::None);
                b.bx(bone, [-0.6, -0.4, -2.8], [0.6, 0.4, -1.4], Leather, shade(c, 1.15), Dc::None);
            }
            b.bx(Head, [-0.9, -0.3, -0.8], [0.9, 0.5, 0.2], Leather, c, Dc::AnimalEye { u: 0.2, v: 0.2, size: 1, front: true });
            // the tail curls up over the back, sting at the tip
            for k in 0..4 {
                let m = Mat4::from_rotation_x(-0.55 * k as f32) * Mat4::from_translation(Vec3::new(0.0, 0.0, 1.1 * k as f32));
                b.part(Tail, m, [-0.4, -0.3, 0.0], [0.4, 0.5, 1.2], Leather, shade(c, 1.0 + k as f32 * 0.05), Dc::None);
            }
            let sm = Mat4::from_rotation_x(-2.2) * Mat4::from_translation(Vec3::new(0.0, 0.0, 4.2));
            b.part(Tail, sm, [-0.3, -0.2, 0.0], [0.3, 0.4, 1.2], Plain, rgb(0x8a2a1a), Dc::None);
        }
        Species::Lizard | Species::Salamander => {
            let (c, spot) = if sp == Species::Salamander { (rgb(0x1e1a1a), rgb(0xf06018)) } else { [(rgb(0x5a8a3a), rgb(0x3a6a2a)), (rgb(0xc8a868), rgb(0x8a6a3a))][variant as usize % 2] };
            b.bx(Body, [-1.0, 0.5, -2.6], [1.0, 1.7, 2.6], Flesh, c, Dc::None);
            for (k, z) in [-1.6f32, 0.0, 1.4].iter().enumerate() {
                let x = if k % 2 == 0 { -0.6 } else { 0.2 };
                b.bx(Body, [x, 1.65, z - 0.4], [x + 0.6, 1.8, z + 0.4], Plain, spot, Dc::None);
            }
            for bone in [LegL, LegR, ArmL, ArmR] {
                b.bx(bone, [-0.3, -0.8, -0.3], [0.9, 0.0, 0.3], Flesh, c, Dc::None);
            }
            b.bx(Head, [-0.8, -0.6, -1.8], [0.8, 0.5, 0.2], Flesh, c, eye(0.3, 0.3, 1));
            let tm = Mat4::from_rotation_x(0.1);
            b.part(Tail, tm, [-0.5, -0.5, 0.0], [0.5, 0.3, 4.0], Flesh, c, Dc::None);
            b.part(Tail, tm, [-0.3, -0.4, 3.8], [0.3, 0.1, 5.6], Flesh, shade(c, 0.9), Dc::None);
        }
        Species::Butterfly => {
            let (w1, w2) = [(0xf09020, 0x2a1a14), (0x3a8af0, 0x141a2a), (0xf0e050, 0x3a2a14), (0xe85aa8, 0x2a142a), (0xf4f4ee, 0x6a6a7a)][variant as usize % 5];
            b.bx(Body, [-0.2, 0.0, -0.8], [0.2, 0.4, 0.8], Plain, rgb(0x1a1414), Dc::None);
            for (bone, side) in [(ArmL, -1.0f32), (ArmR, 1.0)] {
                let (a, c) = if side < 0.0 { ([-2.6, -0.05, -1.4], [0.0, 0.05, 1.0]) } else { ([0.0, -0.05, -1.4], [2.6, 0.05, 1.0]) };
                b.bx(bone, a, c, Plain, rgb(w1), Dc::None);
                let (a2, c2) = if side < 0.0 { ([-2.7, -0.07, -1.5], [-2.0, 0.07, -0.6]) } else { ([2.0, -0.07, -1.5], [2.7, 0.07, -0.6]) };
                b.bx(bone, a2, c2, Plain, rgb(w2), Dc::None);
                let (a3, c3) = if side < 0.0 { ([-1.8, -0.06, 0.4], [-0.2, 0.06, 1.6]) } else { ([0.2, -0.06, 0.4], [1.8, 0.06, 1.6]) };
                b.bx(bone, a3, c3, Plain, shade(rgb(w1), 0.85), Dc::None);
            }
            for side in [-1.0f32, 1.0] {
                b.bx(Head, [side * 0.2 - 0.05, 0.1, -0.8], [side * 0.2 + 0.05, 0.9, -0.7], Plain, rgb(0x1a1414), Dc::None);
            }
        }
        Species::Crow => {
            let black = rgb(0x1a1a22);
            b.bx(Body, [-1.2, 2.0, -2.0], [1.2, 4.4, 2.4], Fur, black, Dc::None);
            for (bone, side) in [(ArmL, -1.0f32), (ArmR, 1.0)] {
                let (a, c) = if side < 0.0 { ([-0.4, -2.2, -1.6], [0.2, 0.2, 2.6]) } else { ([-0.2, -2.2, -1.6], [0.4, 0.2, 2.6]) };
                b.bx(bone, a, c, Fur, shade(black, 1.2), Dc::Bangs);
            }
            for bone in [LegL, LegR] {
                b.bx(bone, [-0.2, -2.0, -0.2], [0.2, 0.2, 0.2], Plain, rgb(0x2a2a2a), Dc::None);
            }
            b.bx(Head, [-0.9, -0.2, -1.4], [0.9, 1.6, 0.4], Fur, black, eye(0.3, 0.3, 1));
            b.bx(Head, [-0.3, 0.2, -2.6], [0.3, 0.8, -1.4], Plain, rgb(0x2a2a30), Dc::None);
            b.bx(Tail, [-0.8, -0.2, 0.0], [0.8, 0.3, 2.2], Fur, black, Dc::None);
        }
        Species::Bat => {
            let c = rgb(0x3a2e2a);
            b.bx(Body, [-0.7, 0.0, -0.8], [0.7, 1.4, 0.8], Fur, c, Dc::None);
            for (bone, side) in [(ArmL, -1.0f32), (ArmR, 1.0)] {
                let (a, cc) = if side < 0.0 { ([-3.0, -0.05, -1.0], [0.0, 0.08, 1.0]) } else { ([0.0, -0.05, -1.0], [3.0, 0.08, 1.0]) };
                b.bx(bone, a, cc, Leather, rgb(0x2a201e), Dc::None);
            }
            b.bx(Head, [-0.6, -0.2, -0.9], [0.6, 0.8, 0.3], Fur, c, Dc::AnimalEye { u: 0.15, v: 0.3, size: 1, front: true });
            for side in [-1.0f32, 1.0] {
                b.bx(Head, [side * 0.35 - 0.2, 0.8, -0.4], [side * 0.35 + 0.2, 1.5, -0.1], Fur, c, Dc::None);
            }
        }
        Species::Fish => {
            let (c, fin) = [(0x8a9aa8, 0xc86a4a), (0x3a7ad0, 0xf0d040), (0xf0a030, 0xf0f0f0), (0x6a8a5a, 0x3a5a3a)][variant as usize % 4];
            b.bx(Body, [-0.6, 0.2, -2.0], [0.6, 1.6, 1.8], Fur, rgb(c), Dc::AnimalEye { u: 0.12, v: 0.3, size: 1, front: false });
            b.bx(Body, [-0.1, 1.6, -0.8], [0.1, 2.2, 0.8], Plain, rgb(fin), Dc::None);
            b.bx(Tail, [-0.1, -0.7, 0.0], [0.1, 0.7, 1.4], Plain, rgb(fin), Dc::None);
        }
        Species::Hen => {
            let feather = rgb(if variant == 1 { 0xa8683a } else { 0xf2eee4 });
            b.bx(Body, [-2.0, 2.5, -2.5], [2.0, 6.5, 3.0], Fur, feather, Dc::None);
            for bone in [ArmL, ArmR] {
                b.bx(bone, [-0.45, -3.0, -2.0], [0.45, 0.2, 2.6], Fur, shade(feather, 0.92), Dc::Bangs);
            }
            for bone in [LegL, LegR] {
                b.bx(bone, [-0.3, -2.5, -0.3], [0.3, 0.2, 0.3], Plain, rgb(0xe8b030), Dc::None);
                b.bx(bone, [-0.6, -2.5, -1.1], [0.6, -2.2, 0.4], Plain, rgb(0xe8b030), Dc::None);
            }
            b.bx(Head, [-1.2, 0.0, -1.7], [1.2, 3.0, 0.8], Fur, feather, eye(0.3, 0.3, 1));
            b.bx(Head, [-0.35, 3.0, -1.4], [0.35, 4.3, 0.5], Plain, rgb(0xd8302a), Dc::None);
            b.bx(Head, [-0.5, 1.3, -2.6], [0.5, 2.1, -1.7], Plain, rgb(0xf0b030), Dc::None);
            b.bx(Head, [-0.4, 0.3, -2.0], [0.4, 1.3, -1.6], Plain, rgb(0xd8302a), Dc::None);
            let tm = Mat4::from_rotation_x(-0.5);
            b.part(Tail, tm, [-1.3, 0.0, -0.5], [1.3, 3.5, 1.0], Fur, shade(feather, 0.9), Dc::Bangs);
        }
    }
    if festive {
        // Christmas event: monsters wear a Santa hat
        let hat = match sp {
            Species::Deadwood => Some(([0.0, 4.6, 0.0], 0.42)),
            Species::MagmaWarden => Some(([0.0, 4.5, -0.1], 0.5)),
            Species::Cinderling => Some(([0.0, 3.5, 0.0], 0.36)),
            Species::Crawler => Some(([0.0, 1.1, -1.0], 0.3)),
            _ => None,
        };
        if let Some((top, s)) = hat {
            b.xmas_hat(Head, top, s, rgb(0xc8282c), rgb(0xf4f1ea));
        }
    }
    let _ = id;
    let mut rgba = vec![0u8; TW * TH * 4];
    for (i, c) in b.img.iter().enumerate() {
        let lin = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        rgba[i * 4] = lin(c[0]);
        rgba[i * 4 + 1] = lin(c[1]);
        rgba[i * 4 + 2] = lin(c[2]);
        rgba[i * 4 + 3] = 255;
    }
    let used = b.y + b.row;
    Skin { w: TW, h: TH, rgba, parts: b.parts, used }
}

/// what a species does when it has nothing to do
pub fn animal_idles(sp: Species) -> &'static [u8] {
    use idle::*;
    match sp {
        Species::Wolf | Species::Fox => &[LOOK, SIT, SCRATCH, STRETCH, SHAKE, SNIFF, LOOK],
        Species::Bear => &[LOOK, SNIFF, SIT, STRETCH, SHAKE],
        Species::Horse | Species::Cow | Species::Camel | Species::Deer => &[LOOK, SWISH, STAMP, SHAKE, SNIFF, SWISH],
        Species::Goat | Species::Sheep | Species::Boar | Species::Pig => &[LOOK, SHAKE, SNIFF, STAMP, SWISH],
        Species::Hen | Species::Duck | Species::Crow => &[PECK, PREEN, WINGS, LOOK, PECK],
        Species::Penguin => &[PREEN, WINGS, LOOK, SHAKE],
        Species::Rabbit | Species::Squirrel => &[SITUP, LOOK, SNIFF, SITUP],
        Species::Frog | Species::Lizard | Species::Salamander | Species::Turtle => &[LOOK, SNIFF],
        Species::Crab | Species::Scorpion => &[LOOK, SWISH],
        Species::Butterfly | Species::Bat | Species::Fish => &[],
        Species::Deadwood | Species::Cinderling => &[LOOK, SHAKE],
        Species::Crawler => &[LOOK, SNIFF],
        Species::Boat | Species::Skyray => &[],
        Species::MagmaWarden => &[LOOK, STAMP, SHAKE],
        Species::Puffkin => &[LOOK, SHAKE, SNIFF, SITUP],
    }
}

fn animal_mats(sp: Species, pose: &Pose, root: Mat4) -> [Mat4; 9] {
    use idle::*;
    let r = rig(sp);
    let t = pose.time;
    let amt = pose.amount.clamp(0.0, 1.0);
    let run = pose.run.clamp(0.0, 1.0);
    let lie = pose.lie;
    let w = pose.walk;
    let act = pose.idle;
    let ak = pose.idle_k;
    let e = bump(ak, 0.18) * (1.0 - amt) * (1.0 - lie);
    let is = |a: u8| if act == a { e } else { 0.0 };
    let quad = !sp.winged() && !sp.hops() && !matches!(sp, Species::Fish | Species::Crab | Species::Scorpion);
    let big = matches!(sp, Species::Horse | Species::Cow | Species::Camel | Species::Bear | Species::Deer);

    // breathing: slow for big animals, quick for small ones
    let br_rate = if big { 1.5 } else if r.leg < 3.0 { 4.0 } else { 2.2 };
    let breathe = (t * br_rate).sin() * 0.18 * (1.0 - amt * 0.5);
    // body bobs twice per stride, gallop rocks the body
    let bob = (w * 2.0).cos() * 0.35 * amt * (1.0 - run) + (w).sin().abs() * 1.2 * run * amt;
    let mut body = root * Mat4::from_translation(Vec3::new(0.0, -lie * r.leg * 0.75 + breathe * 0.4 + bob, 0.0));
    if quad {
        // gallop rocks nose-up / nose-down, walking rolls a little over the supporting legs
        let rock = w.cos() * 0.12 * run * amt;
        let roll = w.sin() * 0.03 * amt * (1.0 - run);
        body = body * Mat4::from_translation(Vec3::new(0.0, r.back[1], 0.0)) * Mat4::from_rotation_x(rock) * Mat4::from_rotation_z(roll) * Mat4::from_translation(Vec3::new(0.0, -r.back[1], 0.0));
    }
    if sp == Species::Penguin {
        body = body * Mat4::from_rotation_z(w.sin() * 0.18 * amt);
    }
    if sp == Species::Fish {
        body = body * Mat4::from_rotation_y((t * 6.0).sin() * 0.12);
    }
    if matches!(sp, Species::Hen | Species::Duck | Species::Crow) {
        body = body * Mat4::from_rotation_z(w.sin() * 0.08 * amt);
    }
    if sp.hops() {
        let hop = w.sin().abs() * amt;
        body = body * Mat4::from_translation(Vec3::new(0.0, hop * 3.0, 0.0)) * Mat4::from_rotation_x(w.cos() * 0.3 * amt);
    }
    // sitting (dogs, bears) / sitting up on the hind legs (rabbits, squirrels): pivot on the hips
    let sit = is(SIT) + is(SITUP) * 1.4;
    let stretch = is(STRETCH);
    if sit > 0.0 || stretch > 0.0 {
        let a = sit * 0.55 - stretch * 0.35;
        let drop = sit * r.leg * 0.35 + stretch * r.leg * 0.15;
        body = body
            * Mat4::from_translation(Vec3::new(0.0, r.back[1] - drop, r.back[2]))
            * Mat4::from_rotation_x(a)
            * Mat4::from_translation(Vec3::new(0.0, -r.back[1], -r.back[2]));
    }
    let fold = lie * 1.35;
    // walk: lateral sequence (back-left, front-left, back-right, front-right a quarter apart);
    // gallop: the back pair and the front pair land almost together
    let phase = |side: f32, front: bool| -> f32 {
        let walkp = match (side < 0.0, front) {
            (true, false) => 0.0,
            (true, true) => 1.5708,
            (false, false) => 3.1416,
            (false, true) => 4.7124,
        };
        let gallp = match (side < 0.0, front) {
            (true, false) => 0.0,
            (false, false) => 0.5,
            (true, true) => 3.1416,
            (false, true) => 3.6416,
        };
        walkp + (gallp - walkp) * run
    };
    let biped = sp.biped();
    let leg = |p: [f32; 3], side: f32, front: bool| {
        let ph = if biped { (if side < 0.0 { 0.0 } else { 3.1416 }) + (if front { 3.1416 } else { 0.0 }) } else { phase(side, front) };
        let mut swing = if sp.hops() { -w.cos() * amt * 0.9 } else { (w + ph).sin() * amt * (0.6 + 0.35 * run) };
        if biped && front {
            // arms reach out for you when hunting, sway a little when idle
            swing = swing * 0.6 + pose.alert * (1.25 + (t * 5.0 + side).sin() * 0.12) + (t * 1.3 + side).sin() * 0.05;
        }
        let f = if front { -fold } else { fold };
        // sitting: hind legs fold forward under the body, front legs stay upright
        if front {
            swing -= sit * 0.55 - stretch * 0.9;
        } else {
            swing += sit * 1.3 - stretch * 0.35;
        }
        // stamping / pawing with the front right hoof
        if front && side > 0.0 {
            let st = is(STAMP);
            swing += st * (((ak * 6.0) * std::f32::consts::PI).sin().max(0.0) * 0.8);
        }
        // scratching the ear with a hind leg
        if !front && side > 0.0 {
            let sc = is(SCRATCH);
            swing += sc * (1.4 + (t * 22.0).sin() * 0.35);
        }
        body * Mat4::from_translation(Vec3::new(side * p[0], p[1], p[2])) * Mat4::from_rotation_x(swing + f)
    };
    let (bl, br, fl, fr);
    if sp.winged() {
        bl = leg(r.back, -1.0, false);
        br = leg(r.back, 1.0, false);
        let flying = pose.wave > 0.5;
        let wings = is(WINGS);
        let flap = if flying {
            match sp {
                Species::Butterfly => (t * 11.0).sin() * 1.1,
                Species::Bat => (t * 18.0).sin() * 0.9,
                _ => (t * 14.0).sin() * 0.8 + 0.1,
            }
        } else if sp == Species::Penguin {
            0.25 + w.sin().abs() * 0.4 * amt + pose.alert * (t * 16.0).sin().abs() * 0.6 + wings * (0.6 + (t * 12.0).sin() * 0.3)
        } else if matches!(sp, Species::Butterfly | Species::Bat) {
            -1.3 + (t * 0.9).sin().max(0.0) * 0.4 // resting: wings folded up, opening now and then
        } else {
            pose.alert * (t * 22.0).sin().abs() * 0.9 + wings * (0.9 + (t * 16.0).sin().abs() * 0.5)
        };
        fl = body * Mat4::from_translation(Vec3::new(-r.front[0], r.front[1], r.front[2])) * Mat4::from_rotation_z(-flap);
        fr = body * Mat4::from_translation(Vec3::new(r.front[0], r.front[1], r.front[2])) * Mat4::from_rotation_z(flap);
    } else {
        bl = leg(r.back, -1.0, false);
        br = leg(r.back, 1.0, false);
        fl = leg(r.front, -1.0, true);
        fr = leg(r.front, 1.0, true);
    }
    // head: nods with the stride (horses, deer), birds thrust it back and forth as they walk
    let mut hyaw = pose.head_yaw;
    let mut hpitch = pose.pitch * 0.6 - pose.graze * 1.15 - lie * 0.25 + (t * 2.2).sin() * 0.04;
    let mut hpos = Vec3::from(r.head);
    let bird = matches!(sp, Species::Hen | Species::Duck | Species::Crow | Species::Penguin);
    if quad {
        hpitch += (w * 2.0).sin() * 0.07 * amt * if big { 1.5 } else { 1.0 } - run * amt * 0.15;
    }
    if bird {
        hpos.z += ((w * 2.0).sin() * 0.9) * amt;
    }
    // idle actions on the head
    let look = is(LOOK);
    hyaw += look * (ak * std::f32::consts::TAU).sin() * 0.9;
    hpitch += look * 0.1;
    let shake = is(SHAKE);
    hyaw += shake * (t * 26.0).sin() * 0.35;
    let sniff = is(SNIFF);
    hpitch -= sniff * (0.7 + (t * 14.0).sin() * 0.08);
    let peck = is(PECK);
    hpitch -= peck * ((ak * 7.0 * std::f32::consts::PI).sin().max(0.0) * 1.2);
    hpos.z -= peck * 0.6;
    let preen = is(PREEN);
    hyaw += preen * 2.3 * if pose.idle_k > 0.0 { 1.0 } else { 0.0 };
    hpitch -= preen * (0.5 + (t * 9.0).sin() * 0.15);
    hyaw += is(SCRATCH) * 0.35;
    hpitch += is(SCRATCH) * 0.25 + sit * 0.35 + is(SITUP) * 0.2;
    hpitch -= stretch * 0.2;
    // calling out: head goes up (a wolf howls at the sky)
    let call = pose.call.clamp(0.0, 1.0);
    hpitch += call * if matches!(sp, Species::Wolf) { 0.9 } else { 0.35 };
    let head = body * Mat4::from_translation(hpos) * Mat4::from_rotation_y(hyaw.clamp(-2.4, 2.4)) * Mat4::from_rotation_x(hpitch) * Mat4::from_rotation_z(is(SCRATCH) * 0.3);
    let swish = is(SWISH);
    let wag = match sp {
        Species::Fox => (t * 7.0).sin() * (0.15 + 0.25 * pose.alert) - 0.5 + pose.alert * 0.4,
        Species::Deer => -pose.alert * 1.1 + (t * 5.0).sin() * 0.06,
        Species::Wolf => (t * 6.0).sin() * (0.12 + 0.3 * pose.alert) - pose.alert * 0.4 - sit * 0.6,
        Species::Cow | Species::Horse | Species::Camel => (t * 1.7).sin() * 0.25 + amt * 0.2,
        Species::Fish => 0.0,
        Species::Scorpion => -pose.alert * 0.5 + (t * 3.0).sin() * 0.05 - swish * 0.4,
        Species::Squirrel => (t * 5.0).sin() * 0.12 - pose.alert * 0.3 - sit * 0.3,
        _ => (t * 4.0).sin() * 0.08,
    };
    let tail = if sp == Species::Fish || matches!(sp, Species::Lizard | Species::Salamander) {
        let k = if sp == Species::Fish { 0.6 + 0.6 * amt } else { 0.25 + 0.4 * amt };
        body * Mat4::from_translation(Vec3::from(r.tail)) * Mat4::from_rotation_y((t * if sp == Species::Fish { 9.0 } else { 6.0 } + w).sin() * k)
    } else {
        // swatting flies: a fast side-to-side swish
        body * Mat4::from_translation(Vec3::from(r.tail)) * Mat4::from_rotation_x(wag) * Mat4::from_rotation_y((t * 13.0).sin() * swish * 0.7 + (t * 9.0).sin() * shake * 0.4)
    };
    // Body, LegL, LegR, ArmL, ArmR, Head, Cape, Tail, FpExt
    [body, bl, br, fl, fr, head, Mat4::ZERO, tail, Mat4::ZERO]
}

/// posed animal. `base` maps model space (feet at origin, facing -Z, 1 unit = 1 block) into the world
pub fn build_animal(skin: &Skin, sp: Species, pose: &Pose, base: Mat4, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let mats = animal_mats(sp, pose, base * Mat4::from_scale(Vec3::splat(1.0 / 16.0)));
    for p in &skin.parts {
        let m = mats[bone_index(p.bone)];
        if m == Mat4::ZERO {
            continue;
        }
        emit_part(p, &m, light, pose.expr, v, ix);
    }
}

/// animation state of a walking person (local player in third person, other players):
/// body yaw that follows the head like in Minecraft, stride phase, sprint, jump/fall and turning feet
#[derive(Clone, Copy, Default)]
pub struct Gait {
    pub body: f32,
    still: f32,
    pub walk: f32,
    pub amount: f32,
    pub run: f32,
    pub air: f32,
    pub turn: f32,
    pub turn_phase: f32,
    pub swim: f32,
    init: bool,
}

impl Gait {
    /// `vel` is the real velocity, `head` the look yaw (radians, 0 = -Z, clockwise)
    pub fn update(&mut self, head: f32, vel: Vec3, grounded: bool, swimming: bool, flying: bool, dt: f32) {
        if !self.init {
            self.body = head;
            self.init = true;
        }
        if dt <= 0.0 {
            return;
        }
        let (fwd, turned) = follow_body(&mut self.body, head, vel, &mut self.still, dt);
        let k = |r: f32| 1.0 - (-dt * r).exp();
        let speed = fwd.abs();
        // flying: legs just dangle and drift, no running in the air
        let amount = (speed / 4.3).min(1.0) * if flying { 0.3 } else { 1.0 };
        self.amount += (amount - self.amount) * k(10.0);
        let run = if flying { 0.0 } else { ((speed - 4.8) / 1.5).clamp(0.0, 1.0) };
        self.run += (run - self.run) * k(6.0);
        // stride phase: ~one step per 0.9 blocks walked, backwards runs the legs in reverse
        self.walk += dt * fwd.signum() * speed.min(if flying { 3.0 } else { 7.5 }) * 2.6;
        if speed < 0.4 {
            // settle the legs back to standing instead of freezing mid-stride
            let target = (self.walk / std::f32::consts::PI).round() * std::f32::consts::PI;
            self.walk += (target - self.walk) * k(8.0);
        }
        let air = if grounded || swimming { 0.0 } else { (vel.y / 7.0).clamp(-1.0, 1.0) };
        self.air += (air - self.air) * k(12.0);
        let sw = if swimming && speed > 0.5 { 1.0 } else { 0.0 };
        self.swim += (sw - self.swim) * k(4.0);
        // turning on the spot: little foot shuffle while the body catches up with the head
        let turning = if speed < 0.4 && turned > 0.6 { 1.0 } else { 0.0 };
        self.turn += (turning - self.turn) * k(if turning > 0.0 { 12.0 } else { 5.0 });
        if self.turn > 0.01 {
            self.turn_phase += dt * 11.0;
        }
    }

    pub fn pose(&self, head: f32, pitch: f32, time: f32, seed: u32) -> Pose {
        let wrap = |mut a: f32| {
            while a > std::f32::consts::PI {
                a -= std::f32::consts::TAU;
            }
            while a < -std::f32::consts::PI {
                a += std::f32::consts::TAU;
            }
            a
        };
        let mut p = Pose { walk: self.walk, amount: self.amount, pitch, time, head_yaw: wrap(self.body - head), run: self.run, air: self.air, turn: self.turn, turn_phase: self.turn_phase, swim: self.swim, ..Default::default() };
        // someone who stands still for a while starts fidgeting
        if self.still > 4.0 && self.amount < 0.05 && self.air.abs() < 0.05 && self.swim < 0.05 {
            const L: [u8; 6] = [idle::P_SHIFT, idle::P_STRETCH, idle::P_HIPS, idle::P_KICK, idle::P_SCRATCH, idle::P_SHIFT];
            let (i, k) = idle_action(time, seed.wrapping_mul(7919), 9.0, L.len() as u32);
            if i > 0 {
                p.idle = L[i as usize - 1];
                p.idle_k = k;
            }
        }
        p
    }
}

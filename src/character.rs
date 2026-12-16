// Player character: appearance options and a blocky 3D model with hand-painted
// (procedurally generated) textures: shaded skin, big expressive eyes, strand hair,
// laced tunics, chunky boots and gloves.
use glam::{Mat4, Vec3};

pub const LOOK_LEN: usize = 13;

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
pub const FIELD_NAMES: [&str; LOOK_LEN] = [
    "Skin", "Hair", "Hair Color", "Eyes", "Facial Hair", "Outfit", "Outfit Color", "Pants", "Boots", "Accessory", "Accessory Color", "Ears", "Gloves",
];
/// order of the rows in the editor (indices into the look fields)
pub const EDITOR_ORDER: [usize; LOOK_LEN] = [0, 11, 3, 1, 2, 4, 5, 6, 7, 8, 12, 9, 10];

impl Look {
    pub fn default_look() -> Look {
        Look { skin: 2, hair: 0, hair_col: 1, eyes: 0, facial: 0, top: 0, top_col: 5, pants_col: 11, shoes_col: 13, acc: 0, acc_col: 2, ears: 0, gloves: 0 }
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
        ]
    }
    pub fn to_bytes(&self) -> [u8; LOOK_LEN] {
        [self.skin, self.hair, self.hair_col, self.eyes, self.facial, self.top, self.top_col, self.pants_col, self.shoes_col, self.acc, self.acc_col, self.ears, self.gloves]
    }
    pub fn from_bytes(b: &[u8]) -> Look {
        let mut a = Look::default_look().to_bytes();
        let n = Look::counts();
        for i in 0..LOOK_LEN.min(b.len()) {
            a[i] = b[i] % n[i].max(1);
        }
        Look { skin: a[0], hair: a[1], hair_col: a[2], eyes: a[3], facial: a[4], top: a[5], top_col: a[6], pants_col: a[7], shoes_col: a[8], acc: a[9], acc_col: a[10], ears: a[11], gloves: a[12] }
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
            _ => GLOVES[v],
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
}

pub struct Skin {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
    pub parts: Vec<Part>,
    pub used: usize,
}

const TW: usize = 256;
const TH: usize = 256;
const D: f32 = 2.0; // texels per model pixel

struct Builder<'a> {
    look: &'a Look,
    img: Vec<Rgb>,
    x: usize,
    y: usize,
    row: usize,
    parts: Vec<Part>,
    seed: u32,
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
        self.seed = self.seed.wrapping_add(97);
        for f in 0..6 {
            let (fw, fh) = face_dims(mn, mx, f);
            let w = ((fw * D).round() as usize).max(1);
            let h = ((fh * D).round() as usize).max(1);
            let (x0, y0) = self.alloc(w, h);
            for y in 0..h {
                for x in 0..w {
                    let c = self.paint(kind, col, deco, f, x, y, w, h);
                    self.img[(y0 + y) * TW + x0 + x] = c;
                }
            }
            let e = 0.02;
            uv[f] = [(x0 as f32 + e) / TW as f32, (y0 as f32 + e) / TH as f32, ((x0 + w) as f32 - e) / TW as f32, ((y0 + h) as f32 - e) / TH as f32];
        }
        self.parts.push(Part { bone, local, mn, mx, uv });
    }

    fn bx(&mut self, bone: Bone, mn: [f32; 3], mx: [f32; 3], kind: Kind, col: Rgb, deco: Deco) {
        self.part(bone, Mat4::IDENTITY, mn, mx, kind, col, deco);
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
        }
        if edge && kind != Kind::Metal {
            v *= if kind == Kind::Flesh { 0.93 } else { 0.86 };
        }
        let mut c = shade(col, v);

        let look = self.look;
        let skin = rgb(SKINS[look.skin as usize].1);
        let hair = rgb(HAIR_COLORS[look.hair_col as usize].1);
        let dark = |c: Rgb, k: f32| shade(c, k);
        let cx = w as f32 * 0.5;
        let front = f == 5;
        match deco {
            Deco::Face if front => {
                // 20 x 20 texels; eyes, brows, nose, mouth, blush, facial hair
                let eye = rgb(EYE_COLORS[look.eyes as usize].1);
                for (ex, inner_right) in [(4usize, true), (11usize, false)] {
                    // eye box: 5 wide, rows 9..13; the iris sits towards the nose
                    if (9..=13).contains(&y) && x >= ex && x < ex + 5 {
                        let lx = x - ex;
                        let iris = (1..=3).contains(&lx);
                        c = [0.96, 0.95, 0.93];
                        if iris {
                            let k = [0.62, 0.85, 1.0, 1.12, 1.25][y - 9];
                            c = shade(eye, k);
                            let pupil_x = ex + 2;
                            if x == pupil_x && (10..=11).contains(&y) {
                                c = [0.06, 0.05, 0.08];
                            }
                            let hi_x = if inner_right { ex + 1 } else { ex + 3 };
                            if x == hi_x && y == 10 {
                                c = [1.0, 1.0, 1.0];
                            }
                        }
                        if y == 13 && !iris {
                            c = mix(c, skin, 0.4);
                        }
                    }
                    // upper lash line with a small wing on the outside
                    let wing_x = if inner_right { ex as i32 - 1 } else { ex as i32 + 5 };
                    if (y == 8 && x >= ex && x < ex + 5) || (y == 9 && xi == wing_x) {
                        c = mix(hair, [0.08, 0.06, 0.07], 0.75);
                    }
                    // brows: thick, a little lower towards the nose
                    let bx0 = if inner_right { ex as i32 - 1 } else { ex as i32 };
                    if xi >= bx0 && xi < bx0 + 6 {
                        let k = xi - bx0;
                        let low = if inner_right { k >= 3 } else { k <= 2 };
                        let by = if low { 6 } else { 5 };
                        if yi == by || yi == by - 1 {
                            c = dark(hair, 0.75);
                        }
                    }
                }
                // nose: soft shadow + highlight
                if (x == 9 || x == 10) && y == 15 {
                    c = mix(skin, [0.55, 0.32, 0.25], 0.35);
                }
                if x == 9 && y == 14 {
                    c = shade(skin, 1.12);
                }
                // mouth
                if y == 17 && (8..=11).contains(&x) {
                    c = mix(skin, [0.5, 0.18, 0.16], if x == 8 || x == 11 { 0.35 } else { 0.6 });
                }
                // blush
                if (15..=16).contains(&y) && ((3..=5).contains(&x) || (14..=16).contains(&x)) {
                    c = mix(c, [1.0, 0.55, 0.55], 0.12);
                }
                match look.facial {
                    1 if y >= 15 && (x + y) % 2 == 0 && !(y == 17 && (8..=11).contains(&x)) => c = mix(c, dark(hair, 0.7), 0.45),
                    2 if y == 16 && (6..=13).contains(&x) => c = dark(hair, 0.9),
                    3 if y >= 15 && !(y == 17 && (8..=11).contains(&x)) => c = dark(hair, 0.85 + n * 0.15),
                    _ => {}
                }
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
            _ => {}
        }
        c
    }
}

/// builds the textured model for a look (done once per look, then posed every frame)
pub fn make_skin(look: &Look) -> Skin {
    let mut b = Builder { look, img: vec![[0.0, 0.0, 0.0]; TW * TH], x: 0, y: 0, row: 0, parts: Vec::new(), seed: 7 };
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
        b.bx(bone, [-1.75, -7.0, -1.75], [1.75, 0.4, 1.75], Cloth, pants, Dc::Pants);
        b.bx(bone, [-2.2, -11.5, -2.6], [2.2, -6.2, 2.2], Leather, boots, Dc::Boot);
        b.bx(bone, [-2.3, -12.0, -2.8], [2.3, -11.3, 2.3], Leather, boots, Dc::Sole);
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

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub walk: f32,   // walk cycle phase
    pub amount: f32, // 0 = standing, 1 = full stride
    pub swing: f32,  // right arm punch 0..1
    pub pitch: f32,  // head pitch (radians, + = looking up)
    pub time: f32,   // idle breathing
}

fn bone_mats(pose: &Pose, root: Mat4) -> [Mat4; 9] {
    let stride = pose.walk.sin() * pose.amount * 0.75;
    let breathe = (pose.time * 1.6).sin() * 0.12;
    let body = root * Mat4::from_translation(Vec3::new(0.0, breathe + 1.5, 0.0));
    let leg = |side: f32| root * Mat4::from_translation(Vec3::new(side * 1.95, 12.0, 0.0)) * Mat4::from_rotation_x(stride * side);
    let arm = |side: f32| {
        let mut rot = -stride * side;
        let mut out = 0.07 + (pose.time * 1.6).sin() * 0.015;
        if side > 0.0 && pose.swing > 0.0 {
            let s = (pose.swing * std::f32::consts::PI).sin();
            rot -= s * 1.5;
            out -= s * 0.25;
        }
        body * Mat4::from_translation(Vec3::new(side * 5.6, 18.6, 0.0)) * Mat4::from_rotation_z(out * side) * Mat4::from_rotation_x(rot)
    };
    let head = body * Mat4::from_translation(Vec3::new(0.0, 20.2, 0.0)) * Mat4::from_rotation_x(pose.pitch.clamp(-1.2, 1.2) * 0.85);
    let cape = body * Mat4::from_translation(Vec3::new(0.0, 19.4, 2.4)) * Mat4::from_rotation_x(0.08 + pose.amount * 0.35);
    let tail = head * Mat4::from_translation(Vec3::new(0.0, 6.6, 5.6)) * Mat4::from_rotation_x(0.35 + pose.amount * 0.3);
    // Body, LegL, LegR, ArmL, ArmR, Head, Cape, Tail, FpExt
    [body, leg(-1.0), leg(1.0), arm(-1.0), arm(1.0), head, cape, tail, Mat4::ZERO]
}

fn emit_part(p: &Part, m: &Mat4, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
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
        let uv = p.uv[fi];
        let uvs = [(uv[0], uv[3]), (uv[2], uv[3]), (uv[2], uv[1]), (uv[0], uv[1])];
        let base = (v.len() / 12) as u32;
        for k in 0..4 {
            v.extend_from_slice(&[c[k].x, c[k].y, c[k].z, uvs[k].0, uvs[k].1, light.0, 1.0, 0.0, face, bl, bl * 0.8, bl * 0.6]);
        }
        ix.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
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
    for p in &skin.parts {
        if p.bone == Bone::FpExt {
            continue;
        }
        emit_part(p, &mats[bone_index(p.bone)], light, v, ix);
    }
}

/// first-person right arm: wrist at the origin, forearm along -Y, fist on top facing -Z (block units)
pub fn fp_arm(skin: &Skin, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let m = Mat4::from_scale(Vec3::splat(1.0 / 16.0)) * Mat4::from_translation(Vec3::new(0.0, -7.6, 0.0)) * Mat4::from_rotation_z(std::f32::consts::PI);
    for p in &skin.parts {
        if p.bone == Bone::ArmR || p.bone == Bone::FpExt {
            emit_part(p, &m, light, v, ix);
        }
    }
}

#[cfg(test)]
mod tests {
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

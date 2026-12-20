// Terrain generation: noise, biomes, caves, ores, trees.
use crate::blocks::*;
use crate::world::{idx, CH, CW};

pub struct Perlin {
    p: [u8; 512],
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn grad3(h: u8, x: f32, y: f32, z: f32) -> f32 {
    let h = h & 15;
    let u = if h < 8 { x } else { y };
    let v = if h < 4 { y } else if h == 12 || h == 14 { x } else { z };
    (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
}
fn grad2(h: u8, x: f32, y: f32) -> f32 {
    match h & 7 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        3 => -x - y,
        4 => x,
        5 => -x,
        6 => y,
        _ => -y,
    }
}

impl Perlin {
    pub fn new(seed: u64) -> Self {
        let mut perm: [u8; 256] = [0; 256];
        for (i, v) in perm.iter_mut().enumerate() {
            *v = i as u8;
        }
        let mut s = seed ^ 0x9E3779B97F4A7C15;
        for i in (1..256).rev() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let j = (s % (i as u64 + 1)) as usize;
            perm.swap(i, j);
        }
        let mut p = [0u8; 512];
        for i in 0..512 {
            p[i] = perm[i & 255];
        }
        Perlin { p }
    }

    pub fn n2(&self, x: f32, y: f32) -> f32 {
        let xf = x.floor();
        let yf = y.floor();
        let xi = (xf as i32 & 255) as usize;
        let yi = (yf as i32 & 255) as usize;
        let x = x - xf;
        let y = y - yf;
        let u = fade(x);
        let v = fade(y);
        let p = &self.p;
        let aa = p[p[xi] as usize + yi];
        let ab = p[p[xi] as usize + yi + 1];
        let ba = p[p[xi + 1] as usize + yi];
        let bb = p[p[xi + 1] as usize + yi + 1];
        lerp(
            lerp(grad2(aa, x, y), grad2(ba, x - 1.0, y), u),
            lerp(grad2(ab, x, y - 1.0), grad2(bb, x - 1.0, y - 1.0), u),
            v,
        ) * 0.7
    }

    pub fn n3(&self, x: f32, y: f32, z: f32) -> f32 {
        let xf = x.floor();
        let yf = y.floor();
        let zf = z.floor();
        let xi = (xf as i32 & 255) as usize;
        let yi = (yf as i32 & 255) as usize;
        let zi = (zf as i32 & 255) as usize;
        let x = x - xf;
        let y = y - yf;
        let z = z - zf;
        let u = fade(x);
        let v = fade(y);
        let w = fade(z);
        let p = &self.p;
        let a = p[xi] as usize + yi;
        let aa = p[a] as usize + zi;
        let ab = p[a + 1] as usize + zi;
        let b = p[xi + 1] as usize + yi;
        let ba = p[b] as usize + zi;
        let bb = p[b + 1] as usize + zi;
        lerp(
            lerp(
                lerp(grad3(p[aa], x, y, z), grad3(p[ba], x - 1.0, y, z), u),
                lerp(grad3(p[ab], x, y - 1.0, z), grad3(p[bb], x - 1.0, y - 1.0, z), u),
                v,
            ),
            lerp(
                lerp(grad3(p[aa + 1], x, y, z - 1.0), grad3(p[ba + 1], x - 1.0, y, z - 1.0), u),
                lerp(
                    grad3(p[ab + 1], x, y - 1.0, z - 1.0),
                    grad3(p[bb + 1], x - 1.0, y - 1.0, z - 1.0),
                    u,
                ),
                v,
            ),
            w,
        )
    }

    pub fn fbm2(&self, x: f32, y: f32, oct: u32) -> f32 {
        let mut sum = 0.0;
        let mut amp = 1.0;
        let mut f = 1.0;
        let mut norm = 0.0;
        for i in 0..oct {
            sum += self.n2(x * f + i as f32 * 17.3, y * f - i as f32 * 9.1) * amp;
            norm += amp;
            amp *= 0.5;
            f *= 2.0;
        }
        sum / norm
    }
}

pub fn hash2(x: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x27d4eb2d) ^ (z as u32).wrapping_mul(0x165667b1) ^ seed.wrapping_mul(0x9e3779b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x85ebca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2ae35);
    h ^ (h >> 16)
}
pub fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    hash2(x ^ (y.wrapping_mul(0x5bd1e995u32 as i32)), z, seed)
}
fn rnd(h: u32) -> f32 {
    (h & 0xffffff) as f32 / 16777216.0
}

pub const SEA: i32 = 62;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Biome {
    Plains,
    Forest,
    Desert,
    Tundra,
    CrystalGlade,
    Mountains,
    Beach,
    Ocean,
    Taiga,
    River,
    SnowyPeaks,
    Volcanic,
    Deadlands,
    Aether,
    /// only during the Christmas event: snowy land with Santa's house and the elves
    SantaLand,
    // v0.31
    /// giant redwoods with 2x2 trunks
    Redwood,
    /// purple-leaved trees over golden grass and fallen petals
    PlumGrove,
    /// shallow green water, mud, willows with hanging leaves, lily pads
    WillowSwamp,
    /// umbrella trees and rivers full of lotus flowers
    LotusWoods,
    /// a meadow of giant flowers and clovers
    GiantFlowers,
    /// dry sandy hills, golden grass and poppies
    Shrubland,
    /// spruce woods with steaming pools ringed by coloured minerals
    HotSprings,
    /// rust-orange marsh grass, reeds and bog pools
    AutumnMarsh,
    /// white sand, palm trees and seashells
    TropicalBeach,
}

impl Biome {
    pub fn name(self) -> &'static str {
        match self {
            Biome::Plains => "Meadowlands",
            Biome::Forest => "Elderwood Forest",
            Biome::Desert => "Sunscar Dunes",
            Biome::Tundra => "Frostveil Tundra",
            Biome::CrystalGlade => "Aether Glade",
            Biome::Mountains => "Skyspine Peaks",
            Biome::Beach => "Shoreline",
            Biome::Ocean => "Ocean",
            Biome::Taiga => "Pinewood Taiga",
            Biome::River => "River",
            Biome::SnowyPeaks => "Frozen Summits",
            Biome::Volcanic => "Cinderpeak Wastes",
            Biome::Deadlands => "Withered Barrens",
            Biome::Aether => "Aether Isles",
            Biome::SantaLand => "Santa's Village",
            Biome::Redwood => "Redwood Giants",
            Biome::PlumGrove => "Plum Grove",
            Biome::WillowSwamp => "Willow Swamp",
            Biome::LotusWoods => "Lotus Woods",
            Biome::GiantFlowers => "Giant Flower Fields",
            Biome::Shrubland => "Golden Shrubland",
            Biome::HotSprings => "Hot Springs",
            Biome::AutumnMarsh => "Autumn Marsh",
            Biome::TropicalBeach => "Palm Coast",
        }
    }
}

pub struct Generator {
    pub seed: u64,
    hn: Perlin,
    cont: Perlin,
    mnt: Perlin,
    temp: Perlin,
    hum: Perlin,
    weird: Perlin,
    cave: Perlin,
    cave2: Perlin,
    detail: Perlin,
    ero: Perlin,
    river: Perlin,
    special: Perlin,
    /// Santa's Village exists (fixed when the world is loaded, so all chunks agree)
    pub xmas: bool,
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn spline(x: f32, pts: &[(f32, f32)]) -> f32 {
    if x <= pts[0].0 {
        return pts[0].1;
    }
    for w in pts.windows(2) {
        let (x0, y0) = w[0];
        let (x1, y1) = w[1];
        if x <= x1 {
            let t = (x - x0) / (x1 - x0);
            let t = t * t * (3.0 - 2.0 * t);
            return y0 + (y1 - y0) * t;
        }
    }
    pts[pts.len() - 1].1
}

pub struct Column {
    pub height: i32,
    pub biome: Biome,
    /// volcanic lava: surface of a crater lake / lava pool above `height` (0 = none)
    pub lava: i32,
    /// a lava stream runs over this column's surface
    pub lava_flow: bool,
    /// 0..1 how close to a volcano's crater (for rock colours, vents, smoke)
    pub volcano: f32,
}

/// one volcano: centre, base radius, height above the land, crater radius
#[derive(Clone, Copy, Debug)]
pub struct Volcano {
    pub x: i32,
    pub z: i32,
    pub r: f32,
    pub h: f32,
    pub crater: f32,
    pub seed: u32,
}

pub const VOLCANO_CELL: i32 = 560;
/// the Aether islands are a far-off region of the same world: portals add this to x
pub const AETHER_X: i32 = 60_000;
/// everything east of this is sky
pub const AETHER_START: i32 = 52_000;
/// the size of one island cell
const ISLE: i32 = 56;
/// the cell of the great islands
const BIG_ISLE: i32 = 300;

pub fn in_aether(x: f32) -> bool {
    x >= AETHER_START as f32
}

/// a hidden underground oasis
#[derive(Clone, Copy, Debug)]
pub struct Oasis {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub rx: f32,
    pub ry: f32,
    pub seed: u32,
}
const OASIS_CELL: i32 = 640;

/// one floating island
#[derive(Clone, Copy)]
pub struct Isle {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub r: f32,
    pub seed: u32,
}
/// volcanoes at least this tall have a heart chamber with a guardian
pub const GREAT_VOLCANO: f32 = 100.0;

impl Generator {
    pub fn new(seed: u64) -> Self {
        Generator {
            seed,
            hn: Perlin::new(seed),
            cont: Perlin::new(seed.wrapping_add(1)),
            mnt: Perlin::new(seed.wrapping_add(2)),
            temp: Perlin::new(seed.wrapping_add(3)),
            hum: Perlin::new(seed.wrapping_add(4)),
            weird: Perlin::new(seed.wrapping_add(5)),
            cave: Perlin::new(seed.wrapping_add(6)),
            cave2: Perlin::new(seed.wrapping_add(7)),
            detail: Perlin::new(seed.wrapping_add(8)),
            ero: Perlin::new(seed.wrapping_add(9)),
            river: Perlin::new(seed.wrapping_add(10)),
            special: Perlin::new(seed.wrapping_add(11)),
            xmas: crate::event::xmas(),
        }
    }

    /// -1..1 noise that decides where the volcanic (high) and dead (low) lands are
    pub fn special_at(&self, x: f32, z: f32) -> f32 {
        self.special.fbm2(x / 1300.0 + 17.0, z / 1300.0 - 41.0, 3) * 2.2
    }

    /// the volcano of a grid cell, if it has one
    pub fn volcano_in(&self, gx: i32, gz: i32) -> Option<Volcano> {
        let s = self.seed as u32;
        let hh = hash2(gx, gz, s + 4100);
        // at most one volcano in a wide area, and not in every one
        if rnd(hash2(gx, gz, s + 4102)) > 0.6 {
            return None;
        }
        let x = gx * VOLCANO_CELL + 120 + (hh % (VOLCANO_CELL as u32 - 240)) as i32;
        let z = gz * VOLCANO_CELL + 120 + ((hh >> 12) % (VOLCANO_CELL as u32 - 240)) as i32;
        if self.special_at(x as f32, z as f32) < 0.5 {
            return None;
        }
        let r = |k: i32| rnd(hash2(gx * 31 + k, gz * 17 - k, s + 4101));
        Some(Volcano { x, z, r: 62.0 + r(1) * 34.0, h: 72.0 + r(2) * 50.0, crater: 8.0 + r(3) * 5.0, seed: hh })
    }

    /// the hearts of the great volcanoes, where the Magma Warden waits: (volcano seed, floor centre)
    pub fn chambers_near(&self, x: i32, z: i32, pad: i32) -> Vec<(u32, [i32; 3])> {
        self.volcanoes_near(x, z, pad).into_iter().filter(|v| v.h >= GREAT_VOLCANO).map(|v| (v.seed, self.chamber_of(&v))).collect()
    }

    pub fn chamber_of(&self, v: &Volcano) -> [i32; 3] {
        // the land beside the mountain sets the height of the chamber floor
        let base = self.column(v.x + v.r as i32 + 8, v.z).height.min(self.column(v.x - v.r as i32 - 8, v.z).height);
        [v.x, base + 3, v.z]
    }

    /// carve the heart chamber (and the tunnel that leads to it) into a chunk
    fn carve_chamber(&self, b: &mut [u8], bx: i32, bz: i32, v: &Volcano) {
        let [cx, fy, cz] = self.chamber_of(v);
        let (rx, ry) = (12.0f32, 8.0f32);
        let s = self.seed as u32;
        let tunnel_end = cx + v.r as i32 + 6;
        for lz in 0..CW as i32 {
            for lx in 0..CW as i32 {
                let (x, z) = (bx + lx, bz + lz);
                let (dx, dz) = ((x - cx) as f32, (z - cz) as f32);
                let in_tunnel = x > cx && x <= tunnel_end && (z - cz).abs() <= 1;
                let tunnel_wall = x > cx && x <= tunnel_end && (z - cz).abs() == 2;
                if dx.abs() > rx + 2.0 && !in_tunnel && !tunnel_wall {
                    continue;
                }
                if dz.abs() > rx + 2.0 && !in_tunnel && !tunnel_wall {
                    continue;
                }
                let hd = (dx * dx + dz * dz).sqrt();
                for y in (fy - 2).max(1)..(fy + ry as i32 + 2).min(CH as i32 - 1) {
                    let i = idx(lx as usize, y as usize, lz as usize);
                    let dy = (y - fy) as f32;
                    let d = ((dx / rx).powi(2) + (dy.max(0.0) / ry).powi(2) + (dz / rx).powi(2)).sqrt();
                    if y >= fy && d < 1.0 {
                        b[i] = AIR;
                        // magma pillars hold up the roof
                        for (px, pz) in [(6, 0), (-6, 0), (0, 6), (0, -6)] {
                            if (x - cx - px).abs() <= 1 && (z - cz - pz).abs() <= 1 {
                                b[i] = if (y + x + z) % 3 == 0 { MAGMA } else { BASALT };
                            }
                        }
                    } else if y == fy - 1 && hd < rx + 1.0 {
                        // the floor, with a ring of lava around the arena
                        b[i] = if hd > 9.2 && hd < 10.6 { LAVA } else if rnd(hash3(x, y, z, s + 77)) < 0.12 { MAGMA } else { BASALT };
                    } else if d >= 1.0 && d < 1.3 && y >= fy - 1 {
                        b[i] = if rnd(hash3(x, y, z, s + 78)) < 0.2 { OBSIDIAN } else { BASALT };
                    }
                    // the tunnel in from the mountain's side
                    if in_tunnel && y >= fy && y < fy + 4 && d >= 0.9 {
                        b[i] = AIR;
                    } else if in_tunnel && y == fy - 1 {
                        b[i] = BASALT;
                    } else if (tunnel_wall || (in_tunnel && y == fy + 4)) && y >= fy - 1 && y <= fy + 4 && d >= 1.0 && b[i] != AIR {
                        b[i] = BASALT;
                    }
                    // lights along the tunnel
                    if in_tunnel && y == fy + 3 && (z - cz).abs() == 1 && (x - cx) % 6 == 0 && d >= 1.0 {
                        b[i] = MAGMA;
                    }
                }
            }
        }
    }

    /// the underground oases around a point
    pub fn oases_near(&self, x: i32, z: i32, pad: i32) -> Vec<Oasis> {
        let mut v = Vec::new();
        if x >= AETHER_START - 2000 {
            return v;
        }
        let s = self.seed as u32;
        for gz in (z - pad - OASIS_CELL).div_euclid(OASIS_CELL)..=(z + pad + OASIS_CELL).div_euclid(OASIS_CELL) {
            for gx in (x - pad - OASIS_CELL).div_euclid(OASIS_CELL)..=(x + pad + OASIS_CELL).div_euclid(OASIS_CELL) {
                let h = hash2(gx, gz, s + 8100);
                if rnd(h) > 0.45 {
                    continue;
                }
                let r = |k: i32| rnd(hash2(gx * 31 + k, gz * 17 - k, s + 8101));
                let o = Oasis {
                    x: gx * OASIS_CELL + 120 + (r(1) * (OASIS_CELL - 240) as f32) as i32,
                    z: gz * OASIS_CELL + 120 + (r(2) * (OASIS_CELL - 240) as f32) as i32,
                    y: 30 + (r(3) * 12.0) as i32,
                    rx: 34.0 + r(4) * 14.0,
                    ry: 15.0 + r(5) * 5.0,
                    seed: h,
                };
                if (o.x - x).abs() < o.rx as i32 + pad + 8 && (o.z - z).abs() < o.rx as i32 + pad + 8 {
                    v.push(o);
                }
            }
        }
        v
    }

    /// is this spot inside an oasis cavern (0 = centre, >= 1 outside)
    pub fn oasis_shape(&self, o: &Oasis, x: i32, y: i32, z: i32) -> f32 {
        let (dx, dy, dz) = ((x - o.x) as f32, (y - o.y) as f32, (z - o.z) as f32);
        let ang = dz.atan2(dx);
        let wob = 1.0 + 0.16 * self.detail.n2(ang * 2.1 + o.seed as f32 * 0.0001, y as f32 / 9.0) + 0.05 * self.weird.n2(x as f32 / 9.0, z as f32 / 9.0);
        let r = o.rx * wob;
        // a flatter, shallow bowl below the middle, a high dome above
        let ryy = if dy < 0.0 { o.ry * 0.75 } else { o.ry * (1.0 + 0.15 * self.detail.n2(x as f32 / 14.0, z as f32 / 14.0)) };
        ((dx / r).powi(2) + (dy / ryy).powi(2) + (dz / r).powi(2)).sqrt()
    }

    pub fn oasis_lake(o: &Oasis) -> i32 {
        o.y - (o.ry * 0.45) as i32
    }

    #[allow(clippy::too_many_arguments)]
    fn carve_oasis(&self, b: &mut [u8], bx: i32, bz: i32, o: &Oasis, rh: &dyn Fn(i32, i32) -> i32) {
        let s = o.seed;
        let lake = Self::oasis_lake(o);
        let (y0, y1) = ((o.y as f32 - o.ry - 3.0) as i32, (o.y as f32 + o.ry * 1.3 + 3.0) as i32);
        for lz in 0..CW as i32 {
            for lx in 0..CW as i32 {
                let (x, z) = (bx + lx, bz + lz);
                // the way in: a winding tunnel that climbs from the cavern to the surface
                let x0 = o.x + (o.rx * 0.8) as i32;
                let t = (x - x0) as f32;
                if t >= -6.0 && t < 160.0 && ((z - o.z) as f32).abs() < 12.0 {
                    let py = Self::oasis_lake(o) as f32 + 2.0 + t.max(0.0) * 0.55;
                    let pz = o.z as f32 + 7.0 * (t / 13.0).sin();
                    let surf = rh(lx, lz);
                    for y in (py - 3.0) as i32..=(py + 3.0) as i32 {
                        if y <= Self::oasis_lake(o) || y > surf || y < 3 {
                            continue;
                        }
                        let dd = (z as f32 - pz).powi(2) + (y as f32 - py).powi(2);
                        if dd <= 5.5 {
                            let i = idx(lx as usize, y as usize, lz as usize);
                            if b[i] != WATER {
                                b[i] = AIR;
                            }
                        }
                    }
                }
                if ((x - o.x) as f32).abs() > o.rx * 1.3 + 2.0 || ((z - o.z) as f32).abs() > o.rx * 1.3 + 2.0 {
                    continue;
                }
                let colour = self.hum.n2(x as f32 / 16.0 + 70.0, z as f32 / 16.0);
                for y in y0.max(3)..y1.min(CH as i32 - 2) {
                    let i = idx(lx as usize, y as usize, lz as usize);
                    let d = self.oasis_shape(o, x, y, z);
                    if d < 1.0 {
                        b[i] = if y <= lake { WATER } else { AIR };
                    } else if d < 1.22 {
                        // the shell: sand under the lake, glowing moss on the floor, mossy walls
                        let above_d = self.oasis_shape(o, x, y + 1, z);
                        // smooth patches, never single scattered blocks
                        let (xf, yf, zf) = (x as f32, y as f32, z as f32);
                        let patch = self.cave.n3(xf / 7.0 + 300.0, yf / 7.0, zf / 7.0);
                        let patch2 = self.cave2.n3(xf / 11.0, yf / 9.0 - 200.0, zf / 11.0);
                        b[i] = if y <= lake + 1 && y < o.y {
                            // glowing moss meadows on the lake bed light the water from below
                            if patch > 0.08 { MOSS_TEAL } else if patch < -0.3 { MOSS_PINK } else { SAND }
                        } else if above_d < 1.0 && y < o.y {
                            if colour > 0.0 { MOSS_PINK } else { MOSS_TEAL }
                        } else if patch > 0.28 {
                            // big glowing patches on the walls and the ceiling
                            if colour > 0.0 { MOSS_PINK } else { MOSS_TEAL }
                        } else if patch2 > 0.42 {
                            AMETHYST
                        } else if patch2 < -0.1 {
                            MOSSY_STONE
                        } else {
                            CAVE_MOSS
                        };
                    }
                }
                // floor plants and hanging vines
                for y in (lake + 1).max(y0)..y1.min(CH as i32 - 3) {
                    let i = idx(lx as usize, y as usize, lz as usize);
                    if b[i] != AIR {
                        continue;
                    }
                    let below = b[idx(lx as usize, (y - 1) as usize, lz as usize)];
                    let above = b[idx(lx as usize, (y + 1) as usize, lz as usize)];
                    let r = rnd(hash3(x, y, z, s + 2));
                    if below == MOSS_PINK || below == MOSS_TEAL {
                        b[i] = if r < 0.12 { BLOOM0 + (hash3(x, y, z, s + 3) % 3) as u8 } else if r < 0.32 { TALL_GRASS } else if r < 0.36 { GLOW_SHROOM } else { AIR };
                    } else if def(above).opaque && above != WATER && r < 0.14 && self.cave2.n3(x as f32 / 6.0, 50.0, z as f32 / 6.0) > 0.18 {
                        let len = 2 + (rnd(hash3(x, y, z, s + 4)) * 7.0) as i32;
                        for k in 0..len {
                            let j = idx(lx as usize, (y - k).max(1) as usize, lz as usize);
                            if b[j] != AIR {
                                break;
                            }
                            b[j] = GLOW_VINES;
                        }
                    }
                }
            }
        }
        // giant glowing mushrooms on the shore
        for k in 0..12 {
            let a = rnd(hash2(o.x + k, o.z, s + 5)) * std::f32::consts::TAU;
            let dist = (0.35 + rnd(hash2(o.x, o.z + k, s + 6)) * 0.5) * o.rx;
            let (mx, mz) = (o.x + (a.cos() * dist) as i32, o.z + (a.sin() * dist) as i32);
            // floor height under the mushroom: first spot above the lake that is outside the shape below
            let mut fy = None;
            for y in (lake + 1)..o.y {
                if self.oasis_shape(o, mx, y, mz) < 1.0 && self.oasis_shape(o, mx, y - 1, mz) >= 1.0 {
                    fy = Some(y);
                    break;
                }
            }
            let Some(fy) = fy else { continue };
            let hgt = 5 + (hash2(mx, mz, s + 7) % 7) as i32;
            let rad = 2 + (hash2(mz, mx, s + 8) % 3) as i32;
            let cap = GLOWCAP0 + (hash2(mx, mz, s + 9) % 3) as u8;
            let mut put = |x: i32, y: i32, z: i32, id: u8| {
                let (lx, lz) = (x - bx, z - bz);
                if lx < 0 || lz < 0 || lx >= CW as i32 || lz >= CW as i32 || y < 2 || y >= CH as i32 - 1 {
                    return;
                }
                let i = idx(lx as usize, y as usize, lz as usize);
                if b[i] == AIR || b[i] == GLOW_VINES || def(b[i]).shape == Shape::Cross {
                    b[i] = id;
                }
            };
            for y in fy..fy + hgt {
                put(mx, y, mz, GLOWCAP_STEM);
            }
            for dy in 0..=rad {
                let rr = rad - dy / 2;
                for dz in -rr..=rr {
                    for dx in -rr..=rr {
                        if dx * dx + dz * dz <= rr * rr + 1 && (dy == 0 || dx * dx + dz * dz <= (rr - 1).max(0) * (rr - 1).max(0) + 1 || dy == rad) {
                            put(mx + dx, fy + hgt + dy, mz + dz, cap);
                        }
                    }
                }
            }
        }
    }

    pub fn volcanoes_near(&self, x: i32, z: i32, pad: i32) -> Vec<Volcano> {
        let mut v = Vec::new();
        for gz in (z - pad).div_euclid(VOLCANO_CELL)..=(z + pad).div_euclid(VOLCANO_CELL) {
            for gx in (x - pad).div_euclid(VOLCANO_CELL)..=(x + pad).div_euclid(VOLCANO_CELL) {
                if let Some(vo) = self.volcano_in(gx, gz) {
                    v.push(vo);
                }
            }
        }
        v
    }

    /// the island of a grid cell (every cell has one, of varying size)
    pub fn isle_in(&self, gx: i32, gz: i32) -> Isle {
        let s = self.seed as u32;
        let h = hash2(gx, gz, s + 7100);
        let r = |k: u32| rnd(hash2(gx * 13 + k as i32, gz * 7 - k as i32, s + 7101));
        let x = gx * ISLE + 14 + (h % (ISLE as u32 - 28)) as i32;
        let z = gz * ISLE + 14 + ((h >> 11) % (ISLE as u32 - 28)) as i32;
        let big = r(1) < 0.25;
        Isle { x, z, y: 150 + (r(2) * 60.0) as i32, r: if big { 17.0 + r(3) * 7.0 } else { 7.0 + r(3) * 8.0 }, seed: h }
    }

    /// top and bottom of the island ground at a column (None = open sky)
    /// the great islands: whole lands in the sky, some cells have one
    pub fn big_isle_in(&self, gx: i32, gz: i32) -> Option<Isle> {
        let s = self.seed as u32;
        let h = hash2(gx, gz, s + 7500);
        if rnd(h) > 0.75 {
            return None;
        }
        let r = |k: u32| rnd(hash2(gx * 7 + k as i32, gz * 11 - k as i32, s + 7501));
        let m = 95;
        Some(Isle {
            x: gx * BIG_ISLE + m + (r(1) * (BIG_ISLE - 2 * m) as f32) as i32,
            z: gz * BIG_ISLE + m + (r(2) * (BIG_ISLE - 2 * m) as f32) as i32,
            y: 165 + (r(3) * 35.0) as i32,
            r: 45.0 + r(4) * 40.0,
            seed: h | 1,
        })
    }

    pub fn big_isle_near(&self, x: i32, z: i32) -> Option<Isle> {
        let (gx, gz) = (x.div_euclid(BIG_ISLE), z.div_euclid(BIG_ISLE));
        let mut best: Option<Isle> = None;
        for dz in -2..=2 {
            for dx in -2..=2 {
                if let Some(is) = self.big_isle_in(gx + dx, gz + dz) {
                    let d = |i: &Isle| (i.x - x).pow(2) + (i.z - z).pow(2);
                    if best.map(|b| d(&is) < d(&b)).unwrap_or(true) {
                        best = Some(is);
                    }
                }
            }
        }
        best
    }

    /// the islands that may reach a spot (small and great)
    fn isles_around(&self, x: i32, z: i32, pad: i32) -> Vec<Isle> {
        let mut v = Vec::new();
        let (g0x, g0z) = ((x - pad).div_euclid(ISLE) - 1, (z - pad).div_euclid(ISLE) - 1);
        let (g1x, g1z) = ((x + pad).div_euclid(ISLE) + 1, (z + pad).div_euclid(ISLE) + 1);
        for gz in g0z..=g1z {
            for gx in g0x..=g1x {
                v.push(self.isle_in(gx, gz));
            }
        }
        let (b0x, b0z) = ((x - pad).div_euclid(BIG_ISLE) - 1, (z - pad).div_euclid(BIG_ISLE) - 1);
        let (b1x, b1z) = ((x + pad).div_euclid(BIG_ISLE) + 1, (z + pad).div_euclid(BIG_ISLE) + 1);
        for gz in b0z..=b1z {
            for gx in b0x..=b1x {
                if let Some(is) = self.big_isle_in(gx, gz) {
                    v.push(is);
                }
            }
        }
        v
    }

    /// top and bottom of one island at a column
    fn isle_shape(&self, is: &Isle, x: i32, z: i32) -> Option<(i32, i32)> {
        let (fx, fz) = ((x - is.x) as f32, (z - is.z) as f32);
        if fx.abs() > is.r * 1.3 || fz.abs() > is.r * 1.3 {
            return None;
        }
        let ang = fz.atan2(fx);
        let wob = 1.0 + 0.18 * self.detail.n2(ang * 1.7 + is.seed as f32 * 0.001, 5.1) + 0.06 * (ang * 5.0 + (is.seed % 7) as f32).sin();
        let rr = is.r * wob;
        let d = (fx * fx + fz * fz).sqrt();
        if d >= rr {
            return None;
        }
        let f = 1.0 - d / rr;
        let big = is.r > 40.0;
        // great islands have rolling hills on top
        let hills = if big { (self.cont.n2(x as f32 / 45.0 + 300.0, z as f32 / 45.0) * 9.0 + self.detail.n2(x as f32 / 15.0, z as f32 / 15.0) * 3.0) * f.min(0.3) / 0.3 } else { 0.0 };
        let top = is.y + (f.sqrt() * if big { 6.0 } else { 3.0 } + self.detail.n2(x as f32 / 9.0, z as f32 / 9.0) * 1.5 * f + hills) as i32;
        let depth = if big { rr * 0.55 } else { rr * 0.9 };
        let bottom = is.y - (f.powf(0.7) * depth + self.detail.n2(x as f32 / 5.0 + 30.0, z as f32 / 5.0) * 2.0) as i32;
        Some((top, bottom))
    }

    pub fn isle_column(&self, x: i32, z: i32) -> Option<(i32, i32, Isle)> {
        let mut best: Option<(i32, i32, Isle)> = None;
        for is in self.isles_around(x, z, 0) {
            if let Some((top, bottom)) = self.isle_shape(&is, x, z) {
                if best.map(|b| top > b.0).unwrap_or(true) {
                    best = Some((top, bottom.min(best.map(|b| b.1).unwrap_or(bottom)), is));
                }
            }
        }
        best
    }

    /// a chunk of the Aether: floating islands of skystone with turquoise grass, sky ore,
    /// aether trees, cloud banks and old ruins
    fn generate_aether(&self, cx: i32, cz: i32) -> Vec<u8> {
        let mut b = vec![AIR; CW * CW * CH];
        let s = self.seed as u32;
        let bx = cx * CW as i32;
        let bz = cz * CW as i32;
        for lz in 0..CW {
            for lx in 0..CW {
                let (x, z) = (bx + lx as i32, bz + lz as i32);
                if let Some((top, bottom, _)) = self.isle_column(x, z) {
                    for y in bottom.max(2)..=top {
                        let r = rnd(hash3(x, y, z, s + 7200));
                        b[idx(lx, y as usize, lz)] = if y == top {
                            SKYGRASS
                        } else if y < top - 2 && r < 0.025 {
                            SKY_ORE
                        } else if y < top - 3 && r < 0.04 {
                            AETHER_ORE
                        } else {
                            SKYSTONE
                        };
                    }
                    // little crystals and flowers on the grass
                    let r = rnd(hash2(x, z, s + 7201));
                    if (top as usize) + 1 < CH {
                        if r < 0.025 {
                            b[idx(lx, top as usize + 1, lz)] = CRYSTAL_SHARD;
                        } else if r < 0.07 {
                            b[idx(lx, top as usize + 1, lz)] = TALL_GRASS;
                        }
                    }
                }
                // banks of cloud drifting between the islands
                let (xf, zf) = (x as f32, z as f32);
                let c = self.hum.n2(xf / 40.0 + 500.0, zf / 40.0) + self.detail.n2(xf / 12.0, zf / 12.0) * 0.3;
                if c > 0.42 {
                    let thick = ((c - 0.42) * 10.0).min(3.0) as i32;
                    let cy = 128 + (self.temp.n2(xf / 120.0, zf / 120.0 + 90.0) * 20.0) as i32;
                    for y in (cy - thick)..=(cy + thick / 2) {
                        let i = idx(lx, y as usize, lz);
                        if b[i] == AIR {
                            b[i] = CLOUD;
                        }
                    }
                }
            }
        }
        // trees and ruins of the islands whose centre is in or near this chunk
        {
            for is in self.isles_around(bx + 8, bz + 8, 8) {
                if (is.x - (bx + 8)).abs() as f32 > is.r + 24.0 || (is.z - (bz + 8)).abs() as f32 > is.r + 24.0 {
                    continue;
                }
                // aether trees around the island (whole woods on the great islands)
                let n = if is.r > 40.0 { (is.r * is.r / 110.0) as i32 } else { (is.r / 4.0) as i32 };
                for k in 0..n {
                    let a = rnd(hash2(is.x + k, is.z, s + 7300)) * std::f32::consts::TAU;
                    let d = rnd(hash2(is.x, is.z + k, s + 7301)).sqrt() * is.r * 0.75;
                    let (tx, tz) = (is.x + (a.cos() * d) as i32, is.z + (a.sin() * d) as i32);
                    if tx < bx - 4 || tz < bz - 4 || tx > bx + CW as i32 + 4 || tz > bz + CW as i32 + 4 {
                        continue;
                    }
                    let Some((top, _, _)) = self.isle_column(tx, tz) else { continue };
                    self.aether_tree(&mut b, bx, bz, tx, top + 1, tz, is.seed.wrapping_add(k as u32));
                }
                // a ruined shrine with treasure on the big islands
                if is.r > 17.0 {
                    let Some((top, _, _)) = self.isle_column(is.x, is.z) else { continue };
                    let base = top + 1;
                    for dz in -4..=4i32 {
                        for dx in -4..=4i32 {
                            let (x, z) = (is.x + dx, is.z + dz);
                            let (lx, lz) = (x - bx, z - bz);
                            if lx < 0 || lz < 0 || lx >= CW as i32 || lz >= CW as i32 {
                                continue;
                            }
                            let ring = dx.abs().max(dz.abs());
                            let r = rnd(hash3(x, base, z, s + 7400));
                            b[idx(lx as usize, (base - 1) as usize, lz as usize)] = if r < 0.7 { STONE_BRICKS } else { SKYSTONE };
                            for y in base..base + 5 {
                                b[idx(lx as usize, y as usize, lz as usize)] = AIR;
                            }
                            // broken pillars at the corners
                            if ring == 4 && dx.abs() == 4 && dz.abs() == 4 {
                                let hgt = 2 + (r * 4.0) as i32;
                                for y in base..base + hgt {
                                    b[idx(lx as usize, y as usize, lz as usize)] = STONE_BRICKS;
                                }
                            }
                            if dx == 0 && dz == 0 {
                                b[idx(lx as usize, base as usize, lz as usize)] = ANCIENT_CHEST;
                            }
                            if ring == 1 && (dx == 0 || dz == 0) {
                                b[idx(lx as usize, base as usize, lz as usize)] = SLAB0 + 1;
                            }
                        }
                    }
                }
            }
        }
        b
    }

    #[allow(clippy::too_many_arguments)]
    fn aether_tree(&self, b: &mut [u8], bx: i32, bz: i32, x: i32, y: i32, z: i32, seed: u32) {
        let h = 4 + (seed % 3) as i32;
        let mut put = |x: i32, y: i32, z: i32, id: u8, over: bool| {
            let (lx, lz) = (x - bx, z - bz);
            if lx < 0 || lz < 0 || lx >= CW as i32 || lz >= CW as i32 || y < 1 || y >= CH as i32 - 1 {
                return;
            }
            let i = idx(lx as usize, y as usize, lz as usize);
            if over || b[i] == AIR {
                b[i] = id;
            }
        };
        for dy in -2..=2i32 {
            let rad: i32 = if dy.abs() == 2 { 1 } else { 2 };
            for dz in -rad..=rad {
                for dx in -rad..=rad {
                    if dx.abs() == rad && dz.abs() == rad && (seed >> (dx + dz + 4) as u32) & 1 == 0 {
                        continue;
                    }
                    put(x + dx, y + h + dy, z + dz, AETHER_LEAVES, false);
                }
            }
        }
        for k in 0..h + 1 {
            put(x, y + k, z, AETHER_LOG, true);
        }
    }

    pub fn column(&self, x: i32, z: i32) -> Column {
        let mut c = self.column_base(x, z);
        if self.xmas && x < AETHER_START {
            if let Some(s) = self.santa_near(x, z) {
                let d = (((x - s.x) as f32).powi(2) + ((z - s.z) as f32).powi(2)).sqrt();
                if d < s.r {
                    // a gentle snowy plain around Santa's house
                    let k = smoothstep(s.r, s.r * 0.6, d);
                    let wob = self.detail.n2(x as f32 / 18.0, z as f32 / 18.0) * 1.5 * (1.0 - k * 0.6);
                    c.height = ((c.height as f32) * (1.0 - k) + (s.y as f32 + wob) * k).round() as i32;
                    if d < s.r * 0.85 {
                        c.biome = Biome::SantaLand;
                        c.lava = 0;
                        c.lava_flow = false;
                        c.volcano = 0.0;
                    }
                }
            }
        }
        c
    }

    /// Santa's Village of a grid cell (only exists during the Christmas event; see `column`)
    pub fn santa_at(&self, gx: i32, gz: i32) -> Option<SantaLand> {
        let s = self.seed as u32;
        if rnd(hash2(gx, gz, s + 3100)) > 0.75 {
            return None;
        }
        let r = |k: i32| rnd(hash2(gx * 41 + k, gz * 23 - k * 5, s + 3101));
        let cx = gx * SANTA_CELL + 160 + (r(1) * (SANTA_CELL - 320) as f32) as i32;
        let cz = gz * SANTA_CELL + 160 + (r(2) * (SANTA_CELL - 320) as f32) as i32;
        // never on top of the world's start, where people usually build
        if (cx as i64).pow(2) + (cz as i64).pow(2) < 260 * 260 {
            return None;
        }
        let c = self.column_base(cx, cz);
        if !matches!(c.biome, Biome::Plains | Biome::Forest | Biome::Taiga | Biome::Tundra | Biome::Desert | Biome::CrystalGlade) || c.height <= SEA + 2 || c.height > 120 {
            return None;
        }
        Some(SantaLand { x: cx, z: cz, y: c.height, r: 74.0 })
    }

    /// the Santa's Village whose land covers this column, if any
    pub fn santa_near(&self, x: i32, z: i32) -> Option<SantaLand> {
        let (gx, gz) = (x.div_euclid(SANTA_CELL), z.div_euclid(SANTA_CELL));
        for dz in -1..=1 {
            for dx in -1..=1 {
                if let Some(s) = self.santa_at(gx + dx, gz + dz) {
                    if ((x - s.x) as f32).powi(2) + ((z - s.z) as f32).powi(2) < s.r * s.r {
                        return Some(s);
                    }
                }
            }
        }
        None
    }

    /// a saved chunk that was built during the Christmas event inside Santa's Village
    /// (removed once the event is over, so the land goes back to how it was)
    pub fn xmas_leftover(&self, cx: i32, cz: i32, blocks: &[u8]) -> bool {
        if !blocks.iter().any(|&b| b == XMAS_LEAVES || b == GIFT) {
            return false;
        }
        let (x, z) = (cx * CW as i32, cz * CW as i32);
        [(8, 8), (0, 0), (15, 0), (0, 15), (15, 15)].iter().any(|&(dx, dz)| self.santa_near(x + dx, z + dz).is_some())
    }

    /// the nearest Santa's Village (for the event message)
    pub fn nearest_santa(&self, x: i32, z: i32) -> Option<SantaLand> {
        let (gx, gz) = (x.div_euclid(SANTA_CELL), z.div_euclid(SANTA_CELL));
        let mut best: Option<SantaLand> = None;
        for dz in -2..=2 {
            for dx in -2..=2 {
                if let Some(s) = self.santa_at(gx + dx, gz + dz) {
                    let d = |s: &SantaLand| ((x - s.x) as f32).powi(2) + ((z - s.z) as f32).powi(2);
                    if best.as_ref().map(|b| d(&s) < d(b)).unwrap_or(true) {
                        best = Some(s);
                    }
                }
            }
        }
        best
    }

    fn column_base(&self, x: i32, z: i32) -> Column {
        if x >= AETHER_START {
            let h = self.isle_column(x, z).map(|c| c.0).unwrap_or(-100);
            return Column { height: h, biome: Biome::Aether, lava: 0, lava_flow: false, volcano: 0.0 };
        }
        let xf = x as f32;
        let zf = z as f32;
        // domain warp so features don't look grid-aligned
        let wx = xf + self.detail.fbm2(xf / 380.0, zf / 380.0, 3) * 90.0;
        let wz = zf + self.detail.fbm2(xf / 380.0 + 71.0, zf / 380.0 - 13.0, 3) * 90.0;

        // continentalness: oceans <-> inland
        let cont = (self.cont.fbm2(wx / 1500.0, wz / 1500.0, 5) * 2.0 + 0.12).clamp(-1.0, 1.0);
        // erosion: high = flat plains, low = rugged / mountainous
        let ero = (self.ero.fbm2(wx / 1000.0, wz / 1000.0, 4) * 2.0).clamp(-1.0, 1.0);
        // peaks & valleys: ridged noise
        let pv = 1.0 - (self.mnt.fbm2(wx / 480.0, wz / 480.0, 6) * 2.4).abs().min(1.0);

        let base = spline(cont, &[(-1.0, 26.0), (-0.55, 34.0), (-0.3, 46.0), (-0.16, 58.0), (-0.08, 63.0), (0.05, 66.0), (0.3, 72.0), (0.6, 82.0), (1.0, 96.0)]);
        let inland = smoothstep(-0.12, 0.2, cont);
        // mountains: low erosion, inland
        let mamt = smoothstep(0.12, -0.45, ero) * inland;
        let crags = (1.0 - (self.hn.fbm2(wx / 95.0 + 33.0, wz / 95.0, 4) * 2.2).abs().min(1.0)).powf(2.0);
        let peaks = pv.powf(1.6) * 215.0 * mamt + mamt * 24.0 + crags * 44.0 * mamt * (0.3 + pv);
        // rolling hills where erosion is medium; almost flat where it's high
        let rough = spline(ero, &[(-1.0, 18.0), (-0.2, 14.0), (0.15, 7.0), (0.45, 2.5), (1.0, 1.2)]);
        let hills = self.hn.fbm2(wx / 170.0, wz / 170.0, 5) * 2.0 * rough;
        let small = self.detail.n2(xf / 28.0, zf / 28.0) * (0.6 + rough * 0.12);
        let mut h = base + hills + peaks + small;

        // ---- volcanic and dead lands (only inland, away from big mountain ranges)
        let sp = self.special_at(xf, zf) * inland * (1.0 - smoothstep(0.3, 0.7, mamt));
        let mut lava = 0;
        let mut lava_flow = false;
        let mut vol_k = 0.0f32;
        if sp > 0.3 {
            // rough, broken ground
            let k = smoothstep(0.3, 0.55, sp);
            h += (1.0 - (self.detail.fbm2(wx / 60.0, wz / 60.0, 3) * 2.0).abs()) * 7.0 * k - 2.0 * k;
            // lava pools in the lowlands
            let pool = self.detail.n2(wx / 55.0 + 400.0, wz / 55.0 - 90.0);
            if pool > 0.45 && k > 0.5 {
                let depth = ((pool - 0.45) * 30.0).min(4.0);
                let surf = h.round();
                h -= depth + 1.0;
                lava = surf as i32 - 1;
            }
        }
        for vo in self.volcanoes_near(x, z, 130) {
            let (dx, dz) = (xf - vo.x as f32, zf - vo.z as f32);
            let d = (dx * dx + dz * dz).sqrt();
            // wobbly outline and ridges running down the sides
            let ang = dz.atan2(dx);
            let wob = 1.0 + 0.12 * self.detail.n2(ang * 2.0 + vo.seed as f32 * 0.001, 3.3);
            let rr = vo.r * wob;
            if d >= rr {
                continue;
            }
            let f = 1.0 - d / rr;
            let ridge = 1.0 + 0.08 * (ang * 9.0 + self.detail.n2(xf / 30.0, zf / 30.0) * 2.0).sin() * f;
            let cone = vo.h * f.powf(1.55) * ridge;
            let rim_f = 1.0 - vo.crater / rr;
            let rim = vo.h * rim_f.powf(1.55);
            let land = h;
            let top = if d < vo.crater {
                // the crater: a bowl with a lake of lava
                let bowl = rim - (vo.crater - d) * 1.6;
                lava = (land + rim - 5.0) as i32;
                bowl.max(rim - 14.0)
            } else {
                cone
            };
            h = land + top * smoothstep(0.0, 0.12, f).max(if d < vo.crater { 1.0 } else { 0.0 });
            vol_k = vol_k.max(f);
            // lava streams pouring down from the rim
            let streams = 5.0 + (vo.seed % 3) as f32;
            let a = (ang / std::f32::consts::TAU * streams + self.detail.n2(d / 25.0, vo.seed as f32 * 0.01) * 0.6 + (vo.seed % 97) as f32 * 0.1).fract();
            if d > vo.crater + 1.0 && d < rr * 0.8 && (a - 0.5).abs() < 0.022 + 0.02 * (1.0 - d / rr) {
                lava_flow = true;
            }
        }

        // humid lowlands turn into swamps and marshes: flat, with shallow water and mud flats
        let hum0 = self.hum.fbm2(xf / 900.0, zf / 900.0, 3) * 2.0;
        let temp0 = self.temp.fbm2(xf / 1100.0, zf / 1100.0, 3) * 2.0;
        let marsh = smoothstep(0.24, 0.42, hum0) * inland * (1.0 - smoothstep(0.05, 0.3, mamt)) * (1.0 - smoothstep(0.25, 0.45, sp.abs())) * smoothstep(-0.4, -0.25, temp0);
        if marsh > 0.0 && vol_k <= 0.0 {
            let k = marsh * smoothstep(SEA as f32 + 26.0, SEA as f32 + 8.0, h);
            let flat = SEA as f32 + 0.4 + self.detail.n2(xf / 14.0, zf / 14.0) * 1.6;
            h += (flat - h) * k;
        }

        // hot springs: the ground around the pools settles into flat terraces
        let var0 = self.weird.fbm2(xf / 650.0 + 913.0, zf / 650.0 - 377.0, 3) * 2.0;
        if temp0 < -0.3 && hum0 > 0.0 && var0 > 0.28 && h > SEA as f32 + 2.0 && mamt < 0.3 {
            let p = self.detail.n2(xf / 15.0 + 517.0, zf / 15.0 - 211.0);
            if p > 0.12 {
                let terr = (h / 2.0).floor() * 2.0;
                h += (terr - h) * smoothstep(0.12, 0.2, p);
            }
        }

        // rivers: winding channels cut down to sea level (not through big mountains)
        let rv = self.river.fbm2(wx / 900.0, wz / 900.0, 3).abs();
        let rw = 0.011;
        let mut river = 0.0;
        if cont > -0.12 && rv < rw * 2.5 && vol_k <= 0.0 {
            river = smoothstep(rw * 2.5, rw * 0.6, rv) * (1.0 - smoothstep(0.15, 0.55, mamt));
            let bed = SEA as f32 - 3.0 - smoothstep(rw, 0.0, rv) * 3.0;
            h = h + (bed - h).min(0.0) * river;
        }
        let h = if h > 300.0 { 300.0 + (h - 300.0) * 0.45 } else { h };
        let height = (h as i32).clamp(6, CH as i32 - 24);
        // lava never stands in a tall column (e.g. where a river cut the ground away)
        if lava > 0 && (lava - height > 12 || river > 0.2) {
            lava = 0;
        }
        if river > 0.2 {
            lava_flow = false;
        }

        let temp = self.temp.fbm2(xf / 1100.0, zf / 1100.0, 3) * 2.0 - (height - 90).max(0) as f32 * 0.008;
        let hum = self.hum.fbm2(xf / 900.0, zf / 900.0, 3) * 2.0;
        let weird = self.weird.fbm2(xf / 600.0, zf / 600.0, 3) * 2.0;

        // a second "flavour" noise splits the big biomes into the special ones
        let var = self.weird.fbm2(xf / 650.0 + 913.0, zf / 650.0 - 377.0, 3) * 2.0;
        let biome = if height < SEA - 4 && river < 0.5 {
            Biome::Ocean
        } else if river > 0.6 && height <= SEA + 1 {
            Biome::River
        } else if height <= SEA + 1 && cont < -0.02 && temp > 0.12 && marsh < 0.3 {
            Biome::TropicalBeach
        } else if height <= SEA + 1 && cont < -0.02 && temp > -0.35 && marsh < 0.3 {
            Biome::Beach
        } else if vol_k > 0.02 || sp > 0.38 {
            Biome::Volcanic
        } else if sp < -0.38 {
            Biome::Deadlands
        } else if height > 175 {
            Biome::SnowyPeaks
        } else if mamt > 0.35 && height > 105 {
            Biome::Mountains
        } else if weird > 0.5 {
            Biome::CrystalGlade
        } else if marsh > 0.35 && height <= SEA + 3 {
            if temp < 0.0 { Biome::AutumnMarsh } else { Biome::WillowSwamp }
        } else if temp < -0.32 {
            if hum > 0.0 {
                if var > 0.28 { Biome::HotSprings } else { Biome::Taiga }
            } else {
                Biome::Tundra
            }
        } else if temp > 0.32 && hum < 0.05 {
            if hum > -0.06 { Biome::Shrubland } else { Biome::Desert }
        } else if hum > 0.15 {
            if temp > 0.1 && hum > 0.26 {
                Biome::LotusWoods
            } else if temp < -0.12 {
                Biome::Redwood
            } else if var > 0.38 {
                Biome::PlumGrove
            } else {
                Biome::Forest
            }
        } else if var > 0.33 {
            Biome::GiantFlowers
        } else if temp > 0.26 {
            Biome::Shrubland
        } else if var < -0.5 {
            Biome::PlumGrove
        } else {
            Biome::Plains
        };
        Column { height, biome, lava, lava_flow, volcano: vol_k }
    }

    /// pond noise (lotus woods, swamps, marshes)
    fn pond(&self, x: i32, z: i32) -> f32 {
        self.detail.n2(x as f32 / 19.0 + 900.0, z as f32 / 19.0 - 50.0) + self.detail.n2(x as f32 / 5.0, z as f32 / 5.0 - 7.0) * 0.08
    }

    /// how wet a biome is: ponds where the pond noise is above this
    fn pond_threshold(b: Biome) -> Option<f32> {
        match b {
            Biome::LotusWoods => Some(0.3),
            Biome::WillowSwamp => Some(0.05),
            Biome::AutumnMarsh => Some(0.15),
            _ => None,
        }
    }

    /// under this column there are glowshroom caverns
    fn glow_cave(&self, xf: f32, zf: f32) -> bool {
        self.hum.n2(xf / 95.0 - 520.0, zf / 95.0 + 310.0) > 0.3
    }

    /// is this inside one of the (rare) open ravines?
    fn ravine_at(&self, x: i32, y: i32, z: i32, surface: i32) -> bool {
        let (xf, zf) = (x as f32, z as f32);
        let rv = self.detail.n2(xf / 190.0 + 500.0, zf / 190.0);
        let rmask = self.weird.n2(xf / 400.0, zf / 400.0 - 300.0);
        if rmask > 0.24 && rv.abs() < 0.025 {
            let floor = 14 + (self.detail.n2(xf / 40.0, zf / 40.0) * 6.0) as i32;
            if y >= floor && y <= surface {
                let k = (y - floor) as f32 / ((surface - floor).max(1)) as f32;
                return rv.abs() < 0.025 * (0.25 + 0.75 * k);
            }
        }
        false
    }

    /// lowest-level cave test (no water checks)
    fn cave_kind(&self, x: i32, y: i32, z: i32, surface: i32) -> bool {
        if y <= 3 {
            return false;
        }
        let (xf, yf, zf) = (x as f32, y as f32, z as f32);
        // spaghetti tunnels (two crossing noise sheets)
        let a = self.cave.n3(xf / 52.0, yf / 30.0, zf / 52.0);
        let b = self.cave2.n3(xf / 52.0, yf / 30.0, zf / 52.0);
        let thick = 0.014 + if y < 40 { 0.01 } else { 0.0 };
        if a * a + b * b < thick {
            return true;
        }
        // noodle caves: thin winding passages
        let c = self.cave.n3(xf / 22.0 + 100.0, yf / 18.0, zf / 22.0);
        let d2 = self.cave2.n3(xf / 22.0 - 50.0, yf / 18.0, zf / 22.0);
        if y < surface - 8 && c.abs() < 0.035 && d2.abs() < 0.035 {
            return true;
        }
        // cheese caverns: large open chambers deep down
        if y < 58 && y < surface - 10 {
            let ch = self.cave.n3(xf / 85.0 + 31.0, yf / 34.0, zf / 85.0) + self.cave2.n3(xf / 30.0, yf / 20.0, zf / 30.0 + 7.0) * 0.25;
            let depth_bias = ((58 - y) as f32 / 34.0).min(1.0) * 0.1;
            if ch > 0.37 - depth_bias {
                return true;
            }
        }
        // mega caverns: rare, enormous halls
        if y > 12 && y < 120 && y < surface - 14 {
            let mask = self.detail.n2(xf / 520.0, zf / 520.0 + 900.0);
            if mask > 0.12 {
                let m = self.cave2.n3(xf / 140.0 - 77.0, yf / 55.0, zf / 140.0) + self.cave.n3(xf / 40.0, yf / 25.0, zf / 40.0 + 3.0) * 0.12;
                if m > 0.35 - (mask - 0.12) * 0.35 {
                    return true;
                }
            }
        }
        // ravines: deep narrow canyons following a noise line
        let rv = self.detail.n2(xf / 190.0 + 500.0, zf / 190.0);
        let rmask = self.weird.n2(xf / 400.0, zf / 400.0 - 300.0);
        if rmask > 0.24 && rv.abs() < 0.025 {
            let floor = 14 + (self.detail.n2(xf / 40.0, zf / 40.0) * 6.0) as i32;
            if y >= floor && y <= surface {
                let k = (y - floor) as f32 / ((surface - floor).max(1)) as f32;
                if rv.abs() < 0.025 * (0.25 + 0.75 * k) {
                    return true;
                }
            }
        }
        false
    }

    pub fn generate(&self, cx: i32, cz: i32) -> Vec<u8> {
        if cx * CW as i32 >= AETHER_START {
            return self.generate_aether(cx, cz);
        }
        let mut b = vec![AIR; CW * CW * CH];
        const M: i32 = 2; // border for water-safety checks
        const RW: usize = CW + 2 * M as usize;
        let mut hgt = vec![0i32; RW * RW];
        let mut bio = vec![Biome::Plains; RW * RW];
        let mut lav = vec![(0i32, false, 0.0f32); RW * RW];
        let s = self.seed as u32;
        let bx = cx * CW as i32;
        let bz = cz * CW as i32;
        for z in 0..RW {
            for x in 0..RW {
                let c = self.column(bx + x as i32 - M, bz + z as i32 - M);
                hgt[z * RW + x] = c.height;
                bio[z * RW + x] = c.biome;
                lav[z * RW + x] = (c.lava, c.lava_flow, c.volcano);
            }
        }
        let rh = |lx: i32, lz: i32| hgt[((lz + M) as usize) * RW + (lx + M) as usize];
        let rb = |lx: i32, lz: i32| bio[((lz + M) as usize) * RW + (lx + M) as usize];
        let rl = |lx: i32, lz: i32| lav[((lz + M) as usize) * RW + (lx + M) as usize];

        let lake_level = 11;
        for lz in 0..CW {
            for lx in 0..CW {
                let wx = bx + lx as i32;
                let wz = bz + lz as i32;
                let h = rh(lx as i32, lz as i32);
                let biome = rb(lx as i32, lz as i32);
                // caves must stay below any nearby water: find the lowest wet neighbour floor
                let mut wet_floor = i32::MAX;
                for dz in -M..=M {
                    for dx in -M..=M {
                        let nh = rh(lx as i32 + dx, lz as i32 + dz);
                        if nh < SEA + 1 {
                            wet_floor = wet_floor.min(nh);
                        }
                    }
                }
                let mut slope = 0;
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    slope = slope.max((rh(lx as i32 + dx, lz as i32 + dz) - h).abs());
                }
                let snow_line = 160 + (rnd(hash2(wx, wz, s + 6)) * 6.0) as i32 + (self.detail.n2(wx as f32 / 45.0, wz as f32 / 45.0) * 14.0) as i32;
                let (mut top, mut filler, mut fill_depth) = match biome {
                    Biome::Desert => (SAND, SANDSTONE, 5),
                    Biome::Beach | Biome::Ocean => {
                        if h < SEA - 8 && rnd(hash2(wx, wz, s + 5)) < 0.5 { (GRAVEL, GRAVEL, 3) } else { (SAND, SAND, 4) }
                    }
                    Biome::River => {
                        if h < SEA - 1 && rnd(hash2(wx / 2, wz / 2, s + 7)) < 0.4 { (GRAVEL, GRAVEL, 2) } else { (SAND, SAND, 3) }
                    }
                    Biome::Tundra | Biome::SantaLand => (SNOW_GRASS, DIRT, 4),
                    Biome::CrystalGlade => (CRYSTAL_GRASS, DIRT, 4),
                    Biome::SnowyPeaks => (SNOW, STONE, 1),
                    Biome::Mountains => {
                        if rnd(hash2(wx / 3, wz / 3, s + 8)) < 0.12 { (GRAVEL, STONE, 2) } else { (GRASS, DIRT, 2) }
                    }
                    Biome::Volcanic => {
                        // ash plains, dark basalt and porous scoria; near the crater it gets hotter
                        let vk = rl(lx as i32, lz as i32).2;
                        let n = self.detail.n2(wx as f32 / 22.0, wz as f32 / 22.0);
                        let r = rnd(hash2(wx, wz, s + 41));
                        if vk > 0.82 {
                            if r < 0.12 { (MAGMA, BASALT, 3) } else if r < 0.3 { (OBSIDIAN, BASALT, 3) } else { (SCORIA, BASALT, 3) }
                        } else if vk > 0.35 {
                            if n > 0.25 { (BASALT, BASALT, 4) } else if r < 0.04 { (MAGMA, SCORIA, 3) } else { (SCORIA, BASALT, 3) }
                        } else if n > 0.3 {
                            (BASALT, BASALT, 3)
                        } else if n < -0.35 {
                            (SCORIA, BASALT, 3)
                        } else {
                            (ASH, ASH, 3)
                        }
                    }
                    Biome::Deadlands => {
                        let r = rnd(hash2(wx / 2, wz / 2, s + 42));
                        if r < 0.08 { (GRAVEL, DIRT, 3) } else if r < 0.14 { (DIRT, DIRT, 3) } else { (DEAD_GRASS, DIRT, 4) }
                    }
                    Biome::TropicalBeach => (SAND, SAND, 5),
                    Biome::Shrubland => {
                        // sandy soil with patches of dark earth where the poppies grow
                        let n = self.detail.n2(wx as f32 / 16.0 + 70.0, wz as f32 / 16.0);
                        let r = rnd(hash2(wx / 3, wz / 3, s + 46));
                        if n > 0.32 { (DIRT, DIRT, 3) } else if h <= SEA + 1 || r < 0.25 { (SAND, SAND, 3) } else { (PATH, SANDSTONE, 4) }
                    }
                    Biome::PlumGrove => (LEAF_LITTER, DIRT, 4),
                    Biome::AutumnMarsh => {
                        if h <= SEA && rnd(hash2(wx / 2, wz / 2, s + 44)) < 0.6 { (MUD, MUD, 2) } else { (RUST_GRASS, DIRT, 3) }
                    }
                    Biome::WillowSwamp => {
                        if h <= SEA { (MUD, MUD, 2) } else if rnd(hash2(wx / 2, wz / 2, s + 45)) < 0.15 { (MUD, DIRT, 2) } else { (GRASS, DIRT, 3) }
                    }
                    Biome::GiantFlowers => {
                        // bare earth between the flowers
                        if self.detail.n2(wx as f32 / 9.0, wz as f32 / 9.0 + 33.0) > 0.38 { (DIRT, DIRT, 3) } else { (GRASS, DIRT, 4) }
                    }
                    Biome::Redwood => {
                        let n = self.detail.n2(wx as f32 / 12.0 - 40.0, wz as f32 / 12.0);
                        if n > 0.3 { (DIRT, DIRT, 3) } else if n < -0.45 { (MOSSY_STONE, STONE, 2) } else { (GRASS, DIRT, 4) }
                    }
                    _ => (GRASS, DIRT, 4),
                };
                // steep slopes become bare rock cliffs
                let cliff = slope >= 4 || (slope >= 3 && h > 100);
                if cliff && top != SAND && top != GRAVEL {
                    let rock = match biome {
                        Biome::Desert => SANDSTONE,
                        Biome::Volcanic => {
                            if rnd(hash2(wx, wz / 2, s + 43)) < 0.5 { BASALT } else { SCORIA }
                        }
                        _ => STONE,
                    };
                    top = rock;
                    filler = rock;
                    fill_depth = 1;
                } else if biome == Biome::Volcanic {
                    // no snow on hot ground
                } else if h > snow_line && top != SAND {
                    top = SNOW;
                    filler = STONE;
                    fill_depth = 1;
                } else if h > snow_line - 12 && top == GRASS {
                    top = SNOW_GRASS;
                }
                let top = if top == GRASS && h < SEA { DIRT } else { top };
                let lava_at = |x: i32, z: i32| self.weird.n2(x as f32 / 120.0 + 77.0, z as f32 / 120.0) > 0.15;
                let lava_region = lava_at(wx, wz);
                // where lava and water lakes would meet, the liquid hardens into obsidian
                let border = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| lava_at(wx + dx, wz + dz) != lava_region);
                let deep_edge = 14 + (rnd(hash2(wx, wz, s + 11)) * 4.0) as i32;
                for y in 0..CH as i32 {
                    let i = idx(lx, y as usize, lz);
                    let blk = if y == 0 || (y <= 3 && rnd(hash3(wx, y, wz, s + 1)) < 0.5) {
                        BEDROCK
                    } else if y < h - fill_depth {
                        if y < deep_edge { DEEPSLATE } else { STONE }
                    } else if y < h {
                        filler
                    } else if y == h {
                        top
                    } else if y <= SEA {
                        if y == SEA && (biome == Biome::Tundra || biome == Biome::SantaLand || (biome == Biome::Taiga && rnd(hash2(wx, wz, s + 9)) < 0.5)) { ICE } else { WATER }
                    } else {
                        AIR
                    };
                    b[i] = blk;
                }
                // volcanic lava: crater lakes, pools and streams running down the slopes
                let (lava_top, flow, vk) = rl(lx as i32, lz as i32);
                if biome == Biome::Volcanic || lava_top > 0 {
                    if lava_top > h {
                        for y in (h + 1)..=lava_top.min(CH as i32 - 2) {
                            b[idx(lx, y as usize, lz)] = LAVA;
                        }
                        b[idx(lx, h as usize, lz)] = if vk > 0.5 { MAGMA } else { BASALT };
                    } else if flow && h > SEA {
                        b[idx(lx, h as usize, lz)] = LAVA;
                        b[idx(lx, (h - 1).max(1) as usize, lz)] = MAGMA;
                    }
                    // sulfur crusts and steaming vents around hot spots
                    if vk > 0.25 && vk < 0.8 && rnd(hash2(wx / 3, wz / 3, s + 44)) < 0.02 && b[idx(lx, h as usize, lz)] != LAVA {
                        b[idx(lx, h as usize, lz)] = SULFUR;
                    }
                    // deep down the volcano is hot: magma veins
                    for y in (h - 18).max(4)..(h - 3).max(4) {
                        let i = idx(lx, y as usize, lz);
                        if b[i] == STONE {
                            b[i] = if self.detail.n3(wx as f32 / 9.0, y as f32 / 9.0, wz as f32 / 9.0) > 0.55 { MAGMA } else { BASALT };
                        }
                    }
                }
                // carve caves
                let max_y = h.min(CH as i32 - 2);
                let cave_mouth = self.detail.n2(wx as f32 / 48.0 - 210.0, wz as f32 / 48.0 + 37.0) > 0.05;
                for y in 4..=max_y {
                    // keep a solid roof under oceans / next to water
                    if wet_floor != i32::MAX && y >= wet_floor - 3 {
                        break;
                    }
                    if h <= SEA + 1 && y >= h - 4 {
                        break;
                    }
                    if (lava_top > 0 || flow) && y >= h - 6 {
                        break;
                    }
                    // near the surface the tunnels only break through at a few cave entrances
                    if y > h - 6 && !cave_mouth && !self.ravine_at(wx, y, wz, h) {
                        continue;
                    }
                    if self.cave_kind(wx, y, wz, h) {
                        let i = idx(lx, y as usize, lz);
                        b[i] = if y <= lake_level {
                            if border { OBSIDIAN } else if lava_region { LAVA } else { WATER }
                        } else {
                            AIR
                        };
                    }
                }
                // ore veins (blob noise + random) and stone variety
                for y in 1..(h - 2).max(1) {
                    let i = idx(lx, y as usize, lz);
                    if b[i] != STONE && b[i] != DEEPSLATE {
                        continue;
                    }
                    let r = rnd(hash3(wx, y, wz, s + 77));
                    if r > 0.12 {
                        continue;
                    }
                    let (xf, yf, zf) = (wx as f32, y as f32, wz as f32);
                    let vein = |k: f32, sc: f32| self.detail.n3(xf / sc + k, yf / sc, zf / sc - k);
                    let ore = if vein(11.0, 5.0) > 0.42 && r < 0.11 {
                        COAL_ORE
                    } else if y < 64 && vein(23.0, 4.0) > 0.45 && r < 0.09 {
                        IRON_ORE
                    } else if y < 34 && vein(37.0, 3.5) > 0.5 && r < 0.08 {
                        GOLD_ORE
                    } else if y < 26 && vein(51.0, 3.5) > 0.52 && r < 0.08 {
                        AETHER_ORE
                    } else if vein(70.0, 9.0) > 0.5 && r < 0.05 {
                        GRAVEL
                    } else {
                        continue;
                    };
                    b[i] = ore;
                }
            }
        }

        // ---- geodes: hollow crystal spheres deep underground ----
        let gcell = 44;
        for gz in (bz - 8).div_euclid(gcell)..=(bz + CW as i32 + 8).div_euclid(gcell) {
            for gx in (bx - 8).div_euclid(gcell)..=(bx + CW as i32 + 8).div_euclid(gcell) {
                let hh = hash2(gx, gz, s + 900);
                if rnd(hh) > 0.4 {
                    continue;
                }
                let ccx = gx * gcell + 8 + (hh % (gcell as u32 - 16)) as i32;
                let ccz = gz * gcell + 8 + ((hh >> 10) % (gcell as u32 - 16)) as i32;
                let r = 4.0 + rnd(hash2(gx, gz, s + 901)) * 2.5;
                let ccy = 14 + (rnd(hash2(gx, gz, s + 902)) * 22.0) as i32;
                let surf = self.column(ccx, ccz).height;
                if ccy as f32 + r + 4.0 > surf as f32 {
                    continue;
                }
                let ri = r.ceil() as i32 + 1;
                for y in (ccy - ri).max(1)..=(ccy + ri) {
                    for z in (ccz - ri)..=(ccz + ri) {
                        for x in (ccx - ri)..=(ccx + ri) {
                            let lx = x - bx;
                            let lz = z - bz;
                            if lx < 0 || lz < 0 || lx >= CW as i32 || lz >= CW as i32 {
                                continue;
                            }
                            let d = (((x - ccx) * (x - ccx) + (y - ccy) * (y - ccy) + (z - ccz) * (z - ccz)) as f32).sqrt()
                                + (rnd(hash3(x, y, z, s + 903)) - 0.5) * 0.6;
                            let i = idx(lx as usize, y as usize, lz as usize);
                            if b[i] == BEDROCK {
                                continue;
                            }
                            if b[i] == WATER || b[i] == LAVA {
                                b[i] = CALCITE;
                                continue;
                            }
                            b[i] = if d > r {
                                if d < r + 1.0 { CALCITE } else { continue }
                            } else if d > r - 1.1 {
                                CRYSTAL
                            } else {
                                AIR
                            };
                        }
                    }
                }
            }
        }

        // ---- the hearts of the great volcanoes ----
        for vo in self.volcanoes_near(bx + 8, bz + 8, 150) {
            if vo.h >= GREAT_VOLCANO {
                self.carve_chamber(&mut b, bx, bz, &vo);
            }
        }

        // ---- cave decoration: underground biomes paint the cave walls ----
        let surface_cold = |bi: Biome| matches!(bi, Biome::Tundra | Biome::SnowyPeaks | Biome::Taiga | Biome::SantaLand);
        for lz in 0..CW {
            for lx in 0..CW {
                let wx = bx + lx as i32;
                let wz = bz + lz as i32;
                let h = rh(lx as i32, lz as i32);
                let sb = rb(lx as i32, lz as i32);
                let (xf, zf) = (wx as f32, wz as f32);
                let lush = self.hum.n2(xf / 70.0 + 40.0, zf / 70.0) > 0.2;
                let drip = self.temp.n2(xf / 110.0 + 300.0, zf / 110.0) > 0.22;
                let amethyst = self.weird.n2(xf / 90.0 - 200.0, zf / 90.0 + 50.0) > 0.33;
                let ember = self.weird.n2(xf / 120.0 + 77.0, zf / 120.0) > 0.15;
                let glow = self.glow_cave(xf, zf);
                for y in 5..(h - 3).max(5) {
                    let y = y as usize;
                    let i = idx(lx, y, lz);
                    if b[i] != AIR {
                        continue;
                    }
                    let yi = y as i32;
                    let cb = if ember && yi < 30 {
                        4 // basalt & magma
                    } else if surface_cold(sb) && yi > 30 {
                        5 // frost
                    } else if glow && yi < 80 {
                        6 // glowshroom caverns
                    } else if lush {
                        1
                    } else if amethyst && yi < 75 {
                        3
                    } else if drip {
                        2
                    } else {
                        0
                    };
                    let r = rnd(hash3(wx, yi, wz, s + 90));
                    let stoneish = |v: u8| v == STONE || v == DEEPSLATE || v == GRAVEL;
                    // paint the surrounding walls
                    if cb != 0 {
                        for (dx, dy, dz) in [(1i32, 0i32, 0i32), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                            let nx = lx as i32 + dx;
                            let nz = lz as i32 + dz;
                            let ny = yi + dy;
                            if nx < 0 || nz < 0 || nx >= CW as i32 || nz >= CW as i32 || ny < 1 {
                                continue;
                            }
                            let ni = idx(nx as usize, ny as usize, nz as usize);
                            if !stoneish(b[ni]) {
                                continue;
                            }
                            let rr = rnd(hash3(wx + dx, ny, wz + dz, s + 95));
                            b[ni] = match cb {
                                1 => if rr < 0.8 { CAVE_MOSS } else { MOSSY_STONE },
                                2 => if rr < 0.85 { DRIPSTONE } else { b[ni] },
                                3 => if rr < 0.45 { AMETHYST } else if rr < 0.8 { CALCITE } else { b[ni] },
                                4 => if rr < 0.1 { MAGMA } else if rr < 0.85 { BASALT } else { b[ni] },
                                6 => {
                                    if dy == -1 {
                                        if rr < 0.22 { MOSS_TEAL } else { CAVE_MOSS }
                                    } else if rr < 0.08 {
                                        MOSS_TEAL
                                    } else if rr < 0.5 {
                                        DEEPSLATE
                                    } else {
                                        b[ni]
                                    }
                                }
                                _ => if dy == -1 { SNOW } else if rr < 0.6 { ICE } else { b[ni] },
                            };
                        }
                    }
                    let below = b[idx(lx, y - 1, lz)];
                    let above = b[idx(lx, y + 1, lz)];
                    let solid_below = def(below).opaque;
                    let solid_above = def(above).opaque;
                    if below == CRYSTAL && r < 0.35 {
                        b[i] = CRYSTAL_SHARD;
                        continue;
                    }
                    if solid_below {
                        b[i] = match cb {
                            1 => if r < 0.06 { GLOW_SHROOM } else if r < 0.2 { TALL_GRASS } else { AIR },
                            2 => if r < 0.2 { STALAGMITE } else { AIR },
                            3 => if r < 0.14 { CRYSTAL_SHARD } else { AIR },
                            4 => AIR,
                            5 => AIR,
                            6 => if r < 0.12 { GLOW_SHROOM } else if r < 0.16 { TALL_GRASS } else { AIR },
                            _ => if r < 0.03 { GLOW_SHROOM } else if r < 0.08 { STALAGMITE } else { AIR },
                        };
                        continue;
                    }
                    if solid_above {
                        match cb {
                            1 => {
                                if r < 0.25 {
                                    let len = 1 + (rnd(hash3(wx, yi, wz, s + 91)) * 5.0) as usize;
                                    for k in 0..len {
                                        if y < k + 2 || b[idx(lx, y - k, lz)] != AIR {
                                            break;
                                        }
                                        b[idx(lx, y - k, lz)] = GLOW_VINES;
                                    }
                                }
                            }
                            2 => {
                                if r < 0.3 {
                                    b[i] = STALACTITE;
                                }
                            }
                            6 => {
                                if r < 0.18 {
                                    let len = 2 + (rnd(hash3(wx, yi, wz, s + 92)) * 7.0) as usize;
                                    for k in 0..len {
                                        if y < k + 2 || b[idx(lx, y - k, lz)] != AIR {
                                            break;
                                        }
                                        b[idx(lx, y - k, lz)] = GLOW_VINES;
                                    }
                                }
                            }
                            3 => {
                                if r < 0.1 {
                                    b[i] = CRYSTAL_SHARD;
                                }
                            }
                            0 => {
                                if r < 0.07 {
                                    b[i] = STALACTITE;
                                } else if r < 0.1 && yi < 60 {
                                    b[i] = COBWEB;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        // ---- giant glowing mushrooms in the glowshroom caverns ----
        for (gx, gz) in [(3usize, 3usize), (8, 3), (12, 3), (3, 8), (8, 8), (12, 8), (3, 12), (8, 12), (12, 12)] {
            let (wx, wz) = (bx + gx as i32, bz + gz as i32);
            if !self.glow_cave(wx as f32, wz as f32) || rnd(hash2(wx, wz, s + 240)) > 0.55 {
                continue;
            }
            let h = rh(gx as i32, gz as i32);
            let mut y = 8;
            while y < (h - 10).min(78) {
                let floor = def(b[idx(gx, y as usize, gz)]).opaque;
                let room = (1..9).all(|k| b[idx(gx, (y + k) as usize, gz)] == AIR || def(b[idx(gx, (y + k) as usize, gz)]).shape == Shape::Cross);
                if floor && room {
                    break;
                }
                y += 1;
            }
            if y >= (h - 10).min(78) {
                continue;
            }
            let r = hash2(wx, wz, s + 241);
            let stem = 4 + (r % 4) as i32;
            for k in 1..=stem {
                b[idx(gx, (y + k) as usize, gz)] = GLOWCAP_STEM;
            }
            let top = y + stem + 1;
            let rad = 2.2 + (r % 3) as f32 * 0.5;
            let ri = rad.ceil() as i32;
            for dz in -ri..=ri {
                for dx in -ri..=ri {
                    let d = ((dx * dx + dz * dz) as f32).sqrt();
                    let (px, pz) = (bx + gx as i32 + dx, bz + gz as i32 + dz);
                    if d <= rad {
                        Self::put(&mut b, cx, cz, px, top, pz, BLUE_CAP);
                        if d <= rad - 1.2 {
                            Self::put(&mut b, cx, cz, px, top + 1, pz, BLUE_CAP);
                        }
                        // glowing threads hanging from the rim
                        if d > rad - 1.0 && rnd(hash2(px, pz, s + 242)) < 0.7 {
                            let len = 2 + (rnd(hash2(px, pz, s + 243)) * 4.0) as i32;
                            for k in 1..=len {
                                let (lx2, lz2) = (gx as i32 + dx, gz as i32 + dz);
                                if lx2 < 0 || lz2 < 0 || lx2 >= CW as i32 || lz2 >= CW as i32 || b[idx(lx2 as usize, (top - k) as usize, lz2 as usize)] != AIR {
                                    break;
                                }
                                b[idx(lx2 as usize, (top - k) as usize, lz2 as usize)] = GLOW_VINES;
                            }
                        }
                    }
                }
            }
        }

        // ---- hidden oases: huge glowing caverns with a lake and a whole ecosystem ----
        for o in self.oases_near(bx + 8, bz + 8, 220) {
            self.carve_oasis(&mut b, bx, bz, &o, &rh);
        }

        self.ancient_structures(&mut b, cx, cz);

        // ---- hot springs: pools ringed by bands of white sinter and yellow, orange and red crusts
        for lz in 0..CW {
            for lx in 0..CW {
                if rb(lx as i32, lz as i32) != Biome::HotSprings {
                    continue;
                }
                let h = rh(lx as i32, lz as i32);
                if h <= SEA || h + 2 >= CH as i32 {
                    continue;
                }
                let (wx, wz) = (bx + lx as i32, bz + lz as i32);
                let p = self.detail.n2(wx as f32 / 15.0 + 517.0, wz as f32 / 15.0 - 211.0) + self.detail.n2(wx as f32 / 5.0, wz as f32 / 5.0 + 90.0) * 0.06;
                if p < 0.16 {
                    continue;
                }
                // a pool sits at the height of its lowest neighbour, so it never spills
                let low = (0..4).map(|k| {
                    let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][k];
                    rh(lx as i32 + dx, lz as i32 + dz)
                }).min().unwrap_or(h).min(h);
                if p > 0.33 && h - low <= 2 && low > SEA {
                    for y in low + 1..=h + 1 {
                        b[idx(lx, y as usize, lz)] = AIR;
                    }
                    b[idx(lx, low as usize, lz)] = WATER;
                    b[idx(lx, low as usize - 1, lz)] = if p > 0.42 { WATER } else { SINTER };
                    b[idx(lx, low as usize - 2, lz)] = SINTER;
                    continue;
                }
                let (top, under) = if p > 0.33 {
                    (SINTER, SINTER)
                } else if p > 0.29 {
                    (MINERAL_RED, MINERAL_ORANGE)
                } else if p > 0.25 {
                    (MINERAL_ORANGE, MINERAL_YELLOW)
                } else if p > 0.21 {
                    (MINERAL_YELLOW, SINTER)
                } else {
                    (SINTER, SINTER)
                };
                // clear plants above, then lay the crust (or the pool)
                b[idx(lx, h as usize + 1, lz)] = AIR;
                b[idx(lx, h as usize, lz)] = top;
                b[idx(lx, h as usize - 1, lz)] = under;
                if top == WATER {
                    b[idx(lx, h as usize - 2, lz)] = if p > 0.5 { WATER } else { SINTER };
                    b[idx(lx, h as usize - 3, lz)] = SINTER;
                }
            }
        }

        // ---- surface plants ----
        for lz in 0..CW {
            for lx in 0..CW {
                let h = rh(lx as i32, lz as i32);
                if h + 1 >= CH as i32 || h < SEA {
                    continue;
                }
                let wx = bx + lx as i32;
                let wz = bz + lz as i32;
                let ground = b[idx(lx, h as usize, lz)];
                let above = idx(lx, h as usize + 1, lz);
                if b[above] != AIR {
                    continue;
                }
                let r = rnd(hash2(wx, wz, s + 200));
                let plant = match (rb(lx as i32, lz as i32), ground) {
                    (Biome::Plains, GRASS) => {
                        if r < 0.28 { TALL_GRASS } else if r < 0.30 { FLOWER_RED } else if r < 0.32 { FLOWER_YELLOW } else { AIR }
                    }
                    (Biome::Forest, GRASS) => {
                        if r < 0.2 { TALL_GRASS } else if r < 0.21 { FLOWER_RED } else if r < 0.215 { GLOW_SHROOM } else { AIR }
                    }
                    (Biome::Desert, SAND) => {
                        if r < 0.012 { DEAD_BUSH } else { AIR }
                    }
                    (Biome::CrystalGlade, CRYSTAL_GRASS) => {
                        if r < 0.05 { GLOW_SHROOM } else if r < 0.06 { CRYSTAL_SHARD } else if r < 0.14 { TALL_GRASS } else { AIR }
                    }
                    (Biome::Taiga, GRASS) => {
                        // lakeside meadows under the spruces
                        if r < 0.2 { TALL_GRASS } else if r < 0.22 { FLOWER_YELLOW } else if r < 0.235 { FLOWER_RED } else { AIR }
                    }
                    (Biome::Mountains, GRASS) => {
                        if r < 0.16 { TALL_GRASS } else if r < 0.17 { FLOWER_YELLOW } else { AIR }
                    }
                    (Biome::Tundra, SNOW_GRASS) => {
                        if r < 0.03 { DEAD_BUSH } else { AIR }
                    }
                    (Biome::SantaLand, SNOW_GRASS) => {
                        if r < 0.004 { GIFT } else { AIR }
                    }
                    (Biome::Deadlands, DEAD_GRASS) => {
                        if r < 0.22 { WITHERED_GRASS } else if r < 0.26 { DEAD_BUSH } else { AIR }
                    }
                    (Biome::Deadlands, GRAVEL) | (Biome::Deadlands, DIRT) => {
                        if r < 0.04 { DEAD_BUSH } else { AIR }
                    }
                    (Biome::Volcanic, ASH) => {
                        if r < 0.015 { DEAD_BUSH } else { AIR }
                    }
                    (Biome::HotSprings, GRASS) => {
                        if r < 0.16 { TALL_GRASS } else if r < 0.19 { FLOWER_YELLOW } else if r < 0.21 { FLOWER_RED } else { AIR }
                    }
                    (Biome::Redwood, GRASS) | (Biome::Redwood, DIRT) => {
                        // ferns everywhere under the giants
                        if r < 0.42 { TALL_GRASS } else if r < 0.425 { GLOW_SHROOM } else { AIR }
                    }
                    (Biome::PlumGrove, LEAF_LITTER) => {
                        if r < 0.3 { WITHERED_GRASS } else if r < 0.33 { TALL_GRASS } else { AIR }
                    }
                    (Biome::WillowSwamp, GRASS) | (Biome::WillowSwamp, MUD) => {
                        let shore = h <= SEA + 1;
                        if shore && r < 0.12 { CATTAIL } else if r < 0.35 { TALL_GRASS } else if r < 0.36 { FLOWER_RED } else { AIR }
                    }
                    (Biome::LotusWoods, GRASS) => {
                        if r < 0.38 { TALL_GRASS } else if r < 0.4 { FLOWER_RED } else if r < 0.41 { FLOWER_YELLOW } else { AIR }
                    }
                    (Biome::GiantFlowers, GRASS) | (Biome::GiantFlowers, DIRT) => {
                        if r < 0.05 { CLOVER } else if r < 0.5 { TALL_GRASS } else if r < 0.53 { FLOWER_RED } else if r < 0.56 { FLOWER_YELLOW } else { AIR }
                    }
                    (Biome::Shrubland, SAND) | (Biome::Shrubland, PATH) => {
                        if r < 0.22 { WITHERED_GRASS } else if r < 0.25 { DEAD_BUSH } else { AIR }
                    }
                    (Biome::Shrubland, DIRT) => {
                        if r < 0.45 { FLOWER_RED } else if r < 0.65 { WITHERED_GRASS } else { AIR }
                    }
                    (Biome::AutumnMarsh, RUST_GRASS) | (Biome::AutumnMarsh, MUD) => {
                        let shore = h <= SEA + 1;
                        if shore && r < 0.16 { CATTAIL } else if r < 0.4 { WITHERED_GRASS } else if r < 0.43 { DEAD_BUSH } else { AIR }
                    }
                    (Biome::TropicalBeach, SAND) => {
                        if r < 0.025 { SHELL } else if r < 0.05 && h > SEA + 1 { TALL_GRASS } else { AIR }
                    }
                    (Biome::Beach, SAND) => {
                        if r < 0.008 { SHELL } else { AIR }
                    }
                    _ => AIR,
                };
                if plant != AIR {
                    b[above] = plant;
                }
            }
        }

        // ---- ponds in the lotus woods, swamps and marshes (above sea level too)
        for lz in 0..CW {
            for lx in 0..CW {
                let biome = rb(lx as i32, lz as i32);
                let Some(th) = Self::pond_threshold(biome) else { continue };
                let h = rh(lx as i32, lz as i32);
                if h <= SEA || h + 2 >= CH as i32 {
                    continue;
                }
                let (wx, wz) = (bx + lx as i32, bz + lz as i32);
                let p = self.pond(wx, wz);
                let level = (0..4).all(|k| {
                    let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][k];
                    rh(lx as i32 + dx, lz as i32 + dz) >= h
                });
                if p < th || !level {
                    continue;
                }
                b[idx(lx, h as usize, lz)] = WATER;
                if p > th + 0.12 {
                    b[idx(lx, h as usize - 1, lz)] = WATER;
                    b[idx(lx, h as usize - 2, lz)] = MUD;
                } else {
                    b[idx(lx, h as usize - 1, lz)] = MUD;
                }
                let r = rnd(hash2(wx, wz, s + 231));
                let pad = match biome {
                    Biome::LotusWoods => if r < 0.12 { LOTUS } else if r < 0.4 { LILY_PAD } else { AIR },
                    Biome::WillowSwamp => if r < 0.25 { LILY_PAD } else if r < 0.27 { LOTUS } else { AIR },
                    _ => if r < 0.06 { LILY_PAD } else { AIR },
                };
                b[idx(lx, h as usize + 1, lz)] = pad;
            }
        }

        // ---- floating plants: lily pads and lotus flowers on calm, shallow water
        for lz in 0..CW {
            for lx in 0..CW {
                let h = rh(lx as i32, lz as i32);
                if h >= SEA || h < SEA - 4 || SEA + 1 >= CH as i32 {
                    continue;
                }
                if b[idx(lx, SEA as usize, lz)] != WATER || b[idx(lx, SEA as usize + 1, lz)] != AIR {
                    continue;
                }
                // in the biome, or along the banks of a river flowing through it
                let mut kind = None;
                for dz in -M..=M {
                    for dx in -M..=M {
                        match rb(lx as i32 + dx, lz as i32 + dz) {
                            Biome::LotusWoods => kind = Some(Biome::LotusWoods),
                            Biome::WillowSwamp if kind.is_none() => kind = Some(Biome::WillowSwamp),
                            Biome::AutumnMarsh if kind.is_none() => kind = Some(Biome::AutumnMarsh),
                            _ => {}
                        }
                    }
                }
                let Some(k) = kind else { continue };
                let (wx, wz) = (bx + lx as i32, bz + lz as i32);
                let r = rnd(hash2(wx, wz, s + 230));
                let clump = self.detail.n2(wx as f32 / 7.0 + 300.0, wz as f32 / 7.0) > -0.1;
                let plant = match k {
                    Biome::LotusWoods if clump => {
                        if r < 0.1 { LOTUS } else if r < 0.32 { LILY_PAD } else { AIR }
                    }
                    Biome::WillowSwamp if clump => {
                        if r < 0.2 { LILY_PAD } else if r < 0.22 { LOTUS } else { AIR }
                    }
                    Biome::AutumnMarsh => {
                        if r < 0.05 { LILY_PAD } else { AIR }
                    }
                    _ => AIR,
                };
                if plant != AIR {
                    b[idx(lx, SEA as usize + 1, lz)] = plant;
                }
            }
        }

        let villages = self.villages_near(bx - 12, bz - 12, bx + CW as i32 + 12, bz + CW as i32 + 12);
        // ---- trees: one candidate per 7x7 cell, may cross chunk borders ----
        let cell = 7;
        for gz in (bz - 9).div_euclid(cell)..=(bz + CW as i32 + 9).div_euclid(cell) {
            for gx in (bx - 9).div_euclid(cell)..=(bx + CW as i32 + 9).div_euclid(cell) {
                let hh = hash2(gx, gz, s + 300);
                let tx = gx * cell + 1 + (hh % (cell as u32 - 2)) as i32;
                let tz = gz * cell + 1 + ((hh >> 8) % (cell as u32 - 2)) as i32;
                let col = self.column(tx, tz);
                let chance = match col.biome {
                    Biome::Forest => 0.95,
                    Biome::Taiga => 0.9,
                    Biome::Plains => 0.12,
                    Biome::Tundra => 0.3,
                    Biome::SantaLand => 0.35,
                    Biome::CrystalGlade => 0.6,
                    Biome::Desert => 0.12,
                    Biome::Mountains => 0.35,
                    Biome::Deadlands => 0.22,
                    Biome::Volcanic => 0.1,
                    Biome::Redwood => 0.75,
                    Biome::PlumGrove => 0.7,
                    Biome::WillowSwamp => 0.45,
                    Biome::LotusWoods => 0.55,
                    Biome::GiantFlowers => 0.5,
                    Biome::Shrubland => 0.07,
                    Biome::HotSprings => 0.55,
                    Biome::AutumnMarsh => 0.3,
                    Biome::TropicalBeach => 0.5,
                    _ => 0.0,
                };
                let wet_ok = (col.biome == Biome::WillowSwamp && col.height >= SEA - 2) || (col.biome == Biome::TropicalBeach && col.height >= SEA);
                if rnd(hash2(gx, gz, s + 301)) >= chance || (col.height <= SEA && !wet_ok) || col.height > 148 {
                    continue;
                }
                // not in the ponds
                if let Some(th) = Self::pond_threshold(col.biome) {
                    if col.height > SEA && self.pond(tx, tz) > th - 0.05 {
                        continue;
                    }
                }
                // not in the hot spring pools or on their crusts
                if col.biome == Biome::HotSprings && self.detail.n2(tx as f32 / 15.0 + 517.0, tz as f32 / 15.0 - 211.0) > 0.15 {
                    continue;
                }
                // no trees on cliffs
                let mut steep = false;
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if (self.column(tx + dx, tz + dz).height - col.height).abs() >= 3 {
                        steep = true;
                    }
                }
                if steep {
                    continue;
                }
                if villages.iter().any(|v| (v.cx - tx).abs() < 34 && (v.cz - tz).abs() < 34) {
                    continue;
                }
                if self.cave_kind(tx, col.height, tz, col.height) {
                    continue;
                }
                let r2 = hash2(gx, gz, s + 302);
                self.place_tree(&mut b, cx, cz, tx, col.height + 1, tz, col.biome, r2);
            }
        }
        self.dead_structures(&mut b, cx, cz);
        self.volcanic_structures(&mut b, cx, cz);
        for v in &villages {
            self.stamp_village(&mut b, cx, cz, v);
        }
        b
    }

    /// ground height used by structures (inside the chunk the real surface is read back)
    fn ground(&self, b: &[u8], cx: i32, cz: i32, x: i32, z: i32) -> i32 {
        let lx = x - cx * CW as i32;
        let lz = z - cz * CW as i32;
        if lx >= 0 && lz >= 0 && lx < CW as i32 && lz < CW as i32 {
            let mut y = CH as i32 - 2;
            while y > 1 {
                let v = b[idx(lx as usize, y as usize, lz as usize)];
                if def(v).solid && !matches!(v, DEAD_LOG | DEAD_LEAVES | CHARRED_LOG) {
                    return y;
                }
                y -= 1;
            }
        }
        self.column(x, z).height
    }

    /// a ruined town needs fairly flat dead land all around
    fn town_ok(&self, x: i32, z: i32, half: i32) -> bool {
        let c = self.column(x, z);
        if c.biome != Biome::Deadlands || c.height <= SEA + 1 {
            return false;
        }
        for (dx, dz) in [(-1, -1), (1, -1), (-1, 1), (1, 1), (0, 1), (1, 0), (0, -1), (-1, 0)] {
            let o = self.column(x + dx * half, z + dz * half);
            if (o.height - c.height).abs() > 7 || o.height <= SEA {
                return false;
            }
        }
        true
    }

    /// debug: nearest ruined tower (town = false) or ruined town centre (town = true)
    pub fn find_ruin(&self, town: bool) -> Option<(i32, i32, i32)> {
        let s = self.seed as u32;
        let (cell, salt, salt2, off, span) = if town { (300, 5200, 5201, 60.0, 180.0) } else { (112, 5000, 5001, 20.0, 72.0) };
        let chance = if town { 0.7 } else { 0.6 };
        for ring in 0i32..40 {
            for gz in -ring..=ring {
                for gx in -ring..=ring {
                    if gx.abs().max(gz.abs()) != ring || rnd(hash2(gx, gz, s + salt)) > chance {
                        continue;
                    }
                    let r = |k: i32| if town { rnd(hash2(gx * 13 + k, gz * 7 - k, s + salt2)) } else { rnd(hash2(gx * 11 + k, gz * 5 - k, s + salt2)) };
                    let x = gx * cell + off as i32 + (r(1) * span) as i32;
                    let z = gz * cell + off as i32 + (r(2) * span) as i32;
                    let c = self.column(x, z);
                    if c.biome == Biome::Deadlands && c.height > SEA + 1 && (!town || self.town_ok(x, z, 22)) {
                        return Some((x, c.height, z));
                    }
                }
            }
        }
        None
    }

    /// Withered Barrens: crumbling watchtowers and the ruins of fallen towns
    fn dead_structures(&self, b: &mut [u8], cx: i32, cz: i32) {
        let s = self.seed as u32;
        let bx = cx * CW as i32;
        let bz = cz * CW as i32;
        let wall_block = |x: i32, y: i32, z: i32| -> u8 {
            let q = rnd(hash3(x, y, z, s + 5100));
            if q < 0.45 {
                CRACKED_BRICKS
            } else if q < 0.75 {
                ANCIENT_BRICKS
            } else if q < 0.9 {
                MOSSY_BRICKS
            } else {
                COBBLE
            }
        };
        // ---- ruined towers
        let cell = 112;
        for gz in (bz - 20).div_euclid(cell)..=(bz + CW as i32 + 20).div_euclid(cell) {
            for gx in (bx - 20).div_euclid(cell)..=(bx + CW as i32 + 20).div_euclid(cell) {
                let hh = hash2(gx, gz, s + 5000);
                if rnd(hh) > 0.6 {
                    continue;
                }
                let r = |k: i32| rnd(hash2(gx * 11 + k, gz * 5 - k, s + 5001));
                let tx = gx * cell + 20 + (r(1) * 72.0) as i32;
                let tz = gz * cell + 20 + (r(2) * 72.0) as i32;
                if (tx - bx).abs() > 40 || (tz - bz).abs() > 40 {
                    continue;
                }
                let col = self.column(tx, tz);
                if col.biome != Biome::Deadlands || col.height <= SEA + 1 {
                    continue;
                }
                let base = col.height;
                let rad = 3.0 + r(3).round();
                let hgt = 15 + (r(4) * 12.0) as i32;
                let ri = rad as i32 + 1;
                let door_dir = (r(5) * 4.0) as i32 % 4;
                let chest_floor = (r(6) * 3.0) as i32; // which floor keeps the treasure
                for z in tz - ri - 4..=tz + ri + 4 {
                    for x in tx - ri - 4..=tx + ri + 4 {
                        let lx = x - bx;
                        let lz = z - bz;
                        if lx < 0 || lz < 0 || lx >= CW as i32 || lz >= CW as i32 {
                            continue;
                        }
                        let (dx, dz) = ((x - tx) as f32, (z - tz) as f32);
                        let d = (dx * dx + dz * dz).sqrt();
                        if d > rad + 0.5 {
                            // fallen stones around the base
                            if d < rad + 4.5 && rnd(hash2(x, z, s + 5002)) < 0.16 {
                                let g = self.ground(b, cx, cz, x, z);
                                Self::put(b, cx, cz, x, g + 1, z, wall_block(x, g, z));
                            }
                            continue;
                        }
                        // foundation down to the ground
                        for y in base - 6..=base {
                            Self::put(b, cx, cz, x, y, z, if d > rad - 0.5 { wall_block(x, y, z) } else { COBBLE });
                        }
                        // the broken top: lower on one side, jagged
                        let ang = dz.atan2(dx);
                        let top = base + hgt - (((ang + r(7) * 6.0).sin() * 0.5 + 0.5).powf(1.5) * 7.0) as i32 - (rnd(hash2(x, z, s + 5003)) * 3.0) as i32;
                        let wall = d > rad - 0.5;
                        for y in base + 1..=base + hgt + 1 {
                            let mut id = AIR;
                            if wall && y <= top {
                                id = wall_block(x, y, z);
                                // arrow slits
                                let k = (y - base) % 6;
                                let slit = (k == 3 || k == 4) && ((ang * 2.0 / std::f32::consts::PI).round() as i32).rem_euclid(4) != door_dir && (dx.abs() < 0.6 || dz.abs() < 0.6);
                                if slit {
                                    id = AIR;
                                }
                                // the doorway
                                let (ddx, ddz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][door_dir as usize];
                                if y <= base + 2 && (x - tx) * ddx + (z - tz) * ddz > 0 && ((x - tx) * ddz + (z - tz) * ddx) == 0 {
                                    id = AIR;
                                }
                            } else if !wall && (y - base) % 6 == 0 && y < top - 1 {
                                // rotten floors with holes
                                id = if rnd(hash3(x, y, z, s + 5004)) < 0.28 { AIR } else { DARK_PLANKS };
                            }
                            Self::put(b, cx, cz, x, y, z, id);
                        }
                    }
                }
                // treasure: on a floor that still holds, else on the ground
                let fy = base + 1 + chest_floor * 6;
                let (kx, kz) = (tx + 1, tz);
                if r(8) < 0.85 && fy < base + hgt - 6 {
                    Self::put(b, cx, cz, kx, fy - 1, kz, DARK_PLANKS);
                    Self::put(b, cx, cz, kx, fy, kz, CHEST);
                } else if r(8) < 0.85 {
                    Self::put(b, cx, cz, kx, base + 1, kz, CHEST);
                }
                Self::put(b, cx, cz, tx - 1, base + 1, tz + 1, ANCIENT_URN);
            }
        }
        // ---- ruined towns
        let cell = 300;
        let block = 11; // street grid
        for gz in (bz - 40).div_euclid(cell)..=(bz + CW as i32 + 40).div_euclid(cell) {
            for gx in (bx - 40).div_euclid(cell)..=(bx + CW as i32 + 40).div_euclid(cell) {
                let hh = hash2(gx, gz, s + 5200);
                if rnd(hh) > 0.7 {
                    continue;
                }
                let r = |k: i32| rnd(hash2(gx * 13 + k, gz * 7 - k, s + 5201));
                let ccx = gx * cell + 60 + (r(1) * 180.0) as i32;
                let ccz = gz * cell + 60 + (r(2) * 180.0) as i32;
                let half = 22 + (r(3) * 2.0) as i32 * block / 2;
                if ccx + half < bx || ccx - half > bx + CW as i32 || ccz + half < bz || ccz - half > bz + CW as i32 {
                    continue;
                }
                if !self.town_ok(ccx, ccz, half) {
                    continue;
                }
                for lz in 0..CW as i32 {
                    for lx in 0..CW as i32 {
                        let (x, z) = (bx + lx, bz + lz);
                        let (ox, oz) = (x - ccx + half, z - ccz + half);
                        if ox < 0 || oz < 0 || ox > 2 * half || oz > 2 * half {
                            continue;
                        }
                        let g = self.ground(b, cx, cz, x, z);
                        if g <= SEA || self.column(x, z).biome != Biome::Deadlands {
                            continue;
                        }
                        let (sx, sz) = (ox.rem_euclid(block), oz.rem_euclid(block));
                        let (bi, bj) = (ox / block, oz / block);
                        let street = sx < 3 || sz < 3;
                        let plaza = bi == half / block && bj == half / block;
                        // clear plants and trees standing here
                        for y in g + 1..g + 12 {
                            Self::put(b, cx, cz, x, y, z, AIR);
                        }
                        if street || plaza {
                            // old paving, broken up
                            let q = rnd(hash2(x, z, s + 5202));
                            let p = if q < 0.45 { COBBLE } else if q < 0.7 { GRAVEL } else if q < 0.85 { MOSSY_STONE } else { DEAD_GRASS };
                            Self::put(b, cx, cz, x, g, z, p);
                            if plaza {
                                // a dry fountain and fallen pillars
                                let (px, pz) = (sx - 7, sz - 7);
                                let pd = px * px + pz * pz;
                                if (4..=6).contains(&pd) {
                                    Self::put(b, cx, cz, x, g + 1, z, ANCIENT_BRICKS);
                                }
                                if pd == 0 {
                                    for y in g + 1..g + 3 + (r(9) * 3.0) as i32 {
                                        Self::put(b, cx, cz, x, y, z, ANCIENT_PILLAR);
                                    }
                                }
                                if pd == 1 && r(10) < 0.8 {
                                    Self::put(b, cx, cz, x, g + 1, z, CHEST);
                                }
                            }
                            continue;
                        }
                        // a house plot: walls of varying broken height
                        let bh = hash2(bi + gx * 50, bj + gz * 50, s + 5203);
                        let collapsed = rnd(bh) < 0.25;
                        let (ix, iz) = (sx - 3, sz - 3); // 0..7 inside the plot
                        let edge = ix == 0 || ix == 7 || iz == 0 || iz == 7;
                        Self::put(b, cx, cz, x, g, z, if edge { COBBLE } else if rnd(hash2(x, z, s + 5204)) < 0.6 { COBBLE } else { DIRT });
                        if edge {
                            let wh = if collapsed { (rnd(hash2(x, z, s + 5205)) * 2.0) as i32 } else { (2.0 + (rnd(bh >> 3) * 4.0) + self.detail.n2(x as f32 / 4.0, z as f32 / 4.0) * 3.0).max(0.0) as i32 };
                            let door = (ix == 3 || ix == 4) && iz == 0;
                            for y in g + 1..=g + wh {
                                if door && y <= g + 2 {
                                    continue;
                                }
                                let window = (y == g + 3) && (ix == 2 || ix == 5 || iz == 2 || iz == 5);
                                if !window {
                                    Self::put(b, cx, cz, x, y, z, wall_block(x, y, z));
                                }
                            }
                        } else if collapsed && rnd(hash2(x, z, s + 5206)) < 0.3 {
                            Self::put(b, cx, cz, x, g + 1, z, wall_block(x, g, z)); // rubble
                        } else if !collapsed && ix == 6 && iz == 6 && rnd(bh >> 7) < 0.35 {
                            Self::put(b, cx, cz, x, g + 1, z, CHEST);
                        } else if ix == 1 && iz == 6 && rnd(bh >> 9) < 0.4 {
                            Self::put(b, cx, cz, x, g + 1, z, ANCIENT_URN);
                        } else if rnd(hash2(x, z, s + 5207)) < 0.06 {
                            Self::put(b, cx, cz, x, g + 1, z, WITHERED_GRASS);
                        }
                    }
                }
            }
        }
    }

    /// Cinderpeak Wastes: old obsidian shrines on the ash plains
    fn volcanic_structures(&self, b: &mut [u8], cx: i32, cz: i32) {
        let s = self.seed as u32;
        let bx = cx * CW as i32;
        let bz = cz * CW as i32;
        let cell = 96;
        for gz in (bz - 12).div_euclid(cell)..=(bz + CW as i32 + 12).div_euclid(cell) {
            for gx in (bx - 12).div_euclid(cell)..=(bx + CW as i32 + 12).div_euclid(cell) {
                let hh = hash2(gx, gz, s + 5300);
                if rnd(hh) > 0.55 {
                    continue;
                }
                let r = |k: i32| rnd(hash2(gx * 19 + k, gz * 3 - k, s + 5301));
                let tx = gx * cell + 16 + (r(1) * 64.0) as i32;
                let tz = gz * cell + 16 + (r(2) * 64.0) as i32;
                if (tx - bx).abs() > 30 || (tz - bz).abs() > 30 {
                    continue;
                }
                let col = self.column(tx, tz);
                if col.biome != Biome::Volcanic || col.volcano > 0.3 || col.lava > 0 || col.height <= SEA + 1 {
                    continue;
                }
                let base = col.height;
                for z in tz - 4..=tz + 4 {
                    for x in tx - 4..=tx + 4 {
                        let (dx, dz) = ((x - tx).abs(), (z - tz).abs());
                        // stepped platform
                        for y in base - 4..=base {
                            Self::put(b, cx, cz, x, y, z, if dx == 4 || dz == 4 { BASALT } else { OBSIDIAN });
                        }
                        for y in base + 1..=base + 7 {
                            Self::put(b, cx, cz, x, y, z, AIR);
                        }
                        if dx <= 3 && dz <= 3 && (dx == 3 || dz == 3) {
                            Self::put(b, cx, cz, x, base + 1, z, BASALT);
                        }
                        // four pillars crowned with glowing magma
                        if dx == 3 && dz == 3 {
                            let ph = 3 + (rnd(hash2(x, z, s + 5302)) * 3.0) as i32;
                            for y in base + 1..base + 1 + ph {
                                Self::put(b, cx, cz, x, y, z, OBSIDIAN);
                            }
                            Self::put(b, cx, cz, x, base + 1 + ph, z, MAGMA);
                        }
                    }
                }
                // the altar with its chest
                Self::put(b, cx, cz, tx, base + 1, tz, GILDED);
                Self::put(b, cx, cz, tx, base + 2, tz, CHEST);
                Self::put(b, cx, cz, tx + 1, base + 1, tz, SULFUR);
                Self::put(b, cx, cz, tx - 1, base + 1, tz, SULFUR);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn place_tree(&self, b: &mut [u8], cx: i32, cz: i32, x: i32, y: i32, z: i32, biome: Biome, r: u32) {
        let set = |b: &mut [u8], wx: i32, wy: i32, wz: i32, id: u8, replace: bool| {
            let lx = wx - cx * CW as i32;
            let lz = wz - cz * CW as i32;
            if lx < 0 || lz < 0 || lx >= CW as i32 || lz >= CW as i32 || wy < 1 || wy >= CH as i32 {
                return;
            }
            let i = idx(lx as usize, wy as usize, lz as usize);
            let cur = b[i];
            let soft = cur == AIR || def(cur).shape == Shape::Cross;
            if soft || (replace && !def(cur).opaque && cur != WATER) || (replace && def(cur).wave) {
                b[i] = id;
            }
        };
        let rf = |k: i32| rnd(hash2(r as i32, k, 9));
        // ellipsoid of leaves with ragged edges
        let blob = |b: &mut [u8], ox: i32, oy: i32, oz: i32, rx: f32, ry: f32, rz: f32, leaf: u8, seed: i32| {
            let (ix, iy, iz) = (rx.ceil() as i32, ry.ceil() as i32, rz.ceil() as i32);
            for dy in -iy..=iy {
                for dz in -iz..=iz {
                    for dx in -ix..=ix {
                        let d = (dx as f32 / rx).powi(2) + (dy as f32 / ry).powi(2) + (dz as f32 / rz).powi(2);
                        let jit = rnd(hash3(ox + dx, oy + dy, oz + dz, seed as u32 + 4242));
                        if d <= 1.0 - jit * 0.35 {
                            set(b, ox + dx, oy + dy, oz + dz, leaf, false);
                        }
                    }
                }
            }
        };
        let column = |b: &mut [u8], x: i32, y0: i32, h: i32, id: u8| {
            for i in 0..h {
                set(b, x, y0 + i, z, id, true);
            }
        };
        let _ = column;
        match biome {
            Biome::Desert => {
                if r % 6 == 0 {
                    // dead acacia-like tree
                    let h = 4 + (r % 3) as i32;
                    for i in 0..h {
                        set(b, x, y + i, z, OAK_LOG, true);
                    }
                    let (dx, dz) = if r % 2 == 0 { (1, 0) } else { (0, 1) };
                    for i in 1..3 {
                        set(b, x + dx * i, y + h - 1 + i / 2, z + dz * i, OAK_LOG, true);
                        set(b, x - dx * i, y + h - 2 + i / 2, z - dz * i, OAK_LOG, true);
                    }
                } else {
                    let h = 2 + (r % 3) as i32;
                    for i in 0..h {
                        set(b, x, y + i, z, CACTUS, false);
                    }
                }
            }
            Biome::Volcanic => {
                // a burnt-out trunk, sometimes with a couple of stubby branches
                let h = 3 + (r % 4) as i32;
                for i in 0..h {
                    set(b, x, y + i, z, CHARRED_LOG, true);
                }
                if r % 3 != 0 {
                    let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][(r / 7 % 4) as usize];
                    set(b, x + dx, y + h - 2, z + dz, CHARRED_LOG, true);
                    set(b, x + dx * 2, y + h - 1, z + dz * 2, CHARRED_LOG, true);
                }
            }
            Biome::Deadlands => {
                // twisted grey trees: a leaning trunk, crooked bare branches, a few dry leaves
                let h = 5 + (r % 5) as i32;
                let (lx, lz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][(r % 4) as usize];
                let mut px = x;
                let mut pz = z;
                for i in 0..h {
                    if i > 2 && rf(i) < 0.3 {
                        px += lx;
                        pz += lz;
                    }
                    set(b, px, y + i, pz, DEAD_LOG, true);
                }
                let top = y + h - 1;
                let branches = 2 + (r % 3) as i32;
                for k in 0..branches {
                    let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][((r as i64 + k as i64 * 3).rem_euclid(4)) as usize];
                    let len = 2 + (rf(20 + k) * 3.0) as i32;
                    let by = top - (rf(30 + k) * 3.0) as i32;
                    let mut bx2 = px;
                    let mut bz2 = pz;
                    let mut yy = by;
                    for j in 1..=len {
                        bx2 += dx;
                        bz2 += dz;
                        if j % 2 == 0 {
                            yy += 1;
                        }
                        set(b, bx2, yy, bz2, DEAD_LOG, true);
                        if rf(40 + k * 5 + j) < 0.35 {
                            set(b, bx2, yy + 1, bz2, DEAD_LEAVES, false);
                        }
                    }
                }
                if rf(60) < 0.5 {
                    set(b, px, top + 1, pz, DEAD_LEAVES, false);
                }
            }
            Biome::Redwood => {
                if r % 5 != 0 {
                    // a giant: 2x2 trunk rising bare for half its height, roots, a narrow layered crown
                    let h = 24 + (r % 15) as i32;
                    for i in -1..h {
                        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            set(b, x + dx, y + i, z + dz, REDWOOD_LOG, true);
                        }
                    }
                    // buttress roots
                    for (k, (dx, dz)) in [(-1, 0), (2, 1), (0, -1), (1, 2), (-1, 1), (2, 0), (1, -1), (0, 2)].into_iter().enumerate() {
                        let rh = (rf(k as i32 + 100) * 3.0) as i32;
                        for i in -1..rh {
                            set(b, x + dx, y + i, z + dz, REDWOOD_LOG, true);
                        }
                    }
                    let c0 = y + h * 11 / 20;
                    let mut ly = c0;
                    while ly <= y + h + 1 {
                        let t = (ly - c0) as f32 / (y + h + 1 - c0) as f32;
                        let rad = 4.4 * (1.0 - t).powf(0.7) + 1.3 + if (ly - c0) % 3 == 0 { 0.6 } else { 0.0 };
                        let ri = rad.ceil() as i32 + 1;
                        for dz in -ri..=ri + 1 {
                            for dx in -ri..=ri + 1 {
                                let (fx, fz) = (dx as f32 - 0.5, dz as f32 - 0.5);
                                let d = (fx * fx + fz * fz).sqrt();
                                if d <= rad - rf(dx * 7 + dz * 13 + ly) * 0.9 {
                                    set(b, x + dx, ly, z + dz, PINE_LEAVES, false);
                                }
                            }
                        }
                        ly += 1;
                    }
                    // a few bare branches below the crown
                    for k in 0..3 {
                        let a = rf(k + 110) * std::f32::consts::TAU;
                        let by = c0 - 2 - (rf(k + 120) * 5.0) as i32;
                        for i in 2..5 {
                            set(b, x + (a.cos() * i as f32).round() as i32, by + i / 3, z + (a.sin() * i as f32).round() as i32, REDWOOD_LOG, true);
                        }
                    }
                } else {
                    // a young redwood
                    let h = 12 + (r % 6) as i32;
                    for i in 0..h {
                        set(b, x, y + i, z, REDWOOD_LOG, true);
                    }
                    for ly in y + h / 2..=y + h + 1 {
                        let t = (ly - y - h / 2) as f32 / (h / 2 + 1) as f32;
                        let rad = 2.6 * (1.0 - t) + 0.8;
                        let ri = rad.ceil() as i32;
                        for dz in -ri..=ri {
                            for dx in -ri..=ri {
                                if ((dx * dx + dz * dz) as f32).sqrt() <= rad - rf(dx * 5 + dz * 11 + ly) * 0.6 {
                                    set(b, x + dx, ly, z + dz, PINE_LEAVES, false);
                                }
                            }
                        }
                    }
                }
            }
            Biome::PlumGrove => {
                // dark trunk and a wide, heavy purple crown
                let h = 5 + (r % 4) as i32;
                for i in 0..h {
                    set(b, x, y + i, z, DEAD_LOG, true);
                }
                let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][(r / 3 % 4) as usize];
                set(b, x + dx, y + h - 2, z + dz, DEAD_LOG, true);
                set(b, x + dx * 2, y + h - 1, z + dz * 2, DEAD_LOG, true);
                blob(b, x, y + h, z, 4.6, 2.4, 4.6, PLUM_LEAVES, r as i32);
                blob(b, x + dx * 2, y + h + 1, z + dz * 2, 3.0, 1.8, 3.0, PLUM_LEAVES, r as i32 + 5);
                // a few leaves hanging under the crown
                for k in 0..6 {
                    let a = rf(k + 130) * std::f32::consts::TAU;
                    let rr = 2.0 + rf(k + 140) * 2.5;
                    let (vx, vz) = (x + (a.cos() * rr) as i32, z + (a.sin() * rr) as i32);
                    set(b, vx, y + h - 2, vz, PLUM_LEAVES, false);
                }
            }
            Biome::WillowSwamp => {
                // weeping willow: short trunk (often standing in the water), flat crown, long curtains
                let h = 5 + (r % 3) as i32;
                let lx0 = cx * CW as i32;
                let lz0 = cz * CW as i32;
                let put_any = |b: &mut [u8], wx: i32, wy: i32, wz: i32, id: u8| {
                    let (lx, lz) = (wx - lx0, wz - lz0);
                    if lx >= 0 && lz >= 0 && lx < CW as i32 && lz < CW as i32 && wy >= 1 && wy < CH as i32 {
                        let i = idx(lx as usize, wy as usize, lz as usize);
                        if b[i] == AIR || b[i] == WATER || def(b[i]).shape != Shape::Cube {
                            b[i] = id;
                        }
                    }
                };
                for i in -1..h {
                    put_any(b, x, y + i, z, OAK_LOG);
                }
                // roots spreading into the mud
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if rf(dx * 3 + dz + 150) < 0.6 {
                        put_any(b, x + dx, y - 1, z + dz, OAK_LOG);
                        put_any(b, x + dx, y, z + dz, OAK_LOG);
                    }
                }
                let top = y + h;
                blob(b, x, top, z, 4.2, 1.6, 4.2, OAK_LEAVES, r as i32);
                blob(b, x, top + 1, z, 2.6, 1.2, 2.6, OAK_LEAVES, r as i32 + 1);
                for k in 0..15 {
                    let a = rf(k + 160) * std::f32::consts::TAU;
                    let rr = 2.0 + rf(k + 170) * 2.4;
                    let (vx, vz) = (x + (a.cos() * rr).round() as i32, z + (a.sin() * rr).round() as i32);
                    let len = 1 + (rf(k + 180) * 4.0) as i32;
                    for i in 0..len {
                        set(b, vx, top - 1 - i, vz, WILLOW_LEAVES, false);
                    }
                }
            }
            Biome::LotusWoods => {
                // umbrella tree: tall dark trunk, a flat wide canopy, stubby side branches
                let h = 7 + (r % 5) as i32;
                let (lx, lz) = [(1, 0), (0, 1), (-1, 0), (0, -1)][(r % 4) as usize];
                for i in 0..h {
                    let off = if i > h * 3 / 4 { 1 } else { 0 };
                    set(b, x + lx * off, y + i, z + lz * off, PINE_LOG, true);
                }
                let (tx, tz) = (x + lx, z + lz);
                let top = y + h;
                for dz in -4i32..=4 {
                    for dx in -4i32..=4 {
                        let d = ((dx * dx + dz * dz) as f32).sqrt();
                        if d <= 4.2 - rf(dx * 9 + dz * 3 + 190) * 0.8 {
                            set(b, tx + dx, top, tz + dz, OAK_LEAVES, false);
                        }
                        if d <= 2.6 - rf(dx * 5 + dz * 7 + 191) * 0.6 {
                            set(b, tx + dx, top + 1, tz + dz, OAK_LEAVES, false);
                        }
                    }
                }
                for k in 0..2 {
                    let (bx2, bz2) = [(1, 0), (-1, 0), (0, 1), (0, -1)][((r / 5 + k) % 4) as usize];
                    let by = y + h / 2 + k as i32;
                    set(b, x + bx2, by, z + bz2, PINE_LOG, true);
                    blob(b, x + bx2 * 2, by + 1, z + bz2 * 2, 1.8, 0.9, 1.8, OAK_LEAVES, r as i32 + k as i32);
                }
            }
            Biome::GiantFlowers => {
                // a giant flower: stem, a couple of clover leaves, and a big head
                let h = 4 + (r % 6) as i32;
                for i in 0..h {
                    set(b, x, y + i, z, GIANT_STEM, true);
                }
                for k in 0..2 {
                    let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][((r / 7 + k * 2) % 4) as usize];
                    set(b, x + dx, y + 1 + (k as i32) * 2, z + dz, CLOVER, false);
                }
                let top = y + h;
                let kind = r / 11 % 3;
                let (petal, centre) = match kind {
                    0 => (PETAL_WHITE, PETAL_YELLOW),
                    1 => (PETAL_PINK, PETAL_WHITE),
                    _ => (PETAL_YELLOW, MINERAL_ORANGE),
                };
                if kind == 1 {
                    // a tulip-like cup
                    set(b, x, top, z, centre, true);
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        for i in 0..3 {
                            set(b, x + dx, top + i, z + dz, petal, false);
                        }
                    }
                    for (dx, dz) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                        set(b, x + dx, top + 1, z + dz, petal, false);
                    }
                } else {
                    // a daisy: a flat ring of petals, the tips bending down
                    set(b, x, top, z, centre, true);
                    for dz in -2i32..=2 {
                        for dx in -2i32..=2 {
                            let d = dx.abs() + dz.abs();
                            if d == 0 || (dx.abs() == 2 && dz.abs() == 2) {
                                continue;
                            }
                            let dy = if d >= 3 { -1 } else { 0 };
                            set(b, x + dx, top + dy, z + dz, petal, false);
                        }
                    }
                    set(b, x, top + 1, z, centre, false);
                }
            }
            Biome::TropicalBeach => {
                // palm: a curving trunk and drooping fronds
                let h = 6 + (r % 4) as i32;
                let a = rf(200) * std::f32::consts::TAU;
                let bend = 1.5 + rf(201) * 2.0;
                let mut top = (x, y, z);
                for i in 0..h {
                    let t = i as f32 / h as f32;
                    let (ox, oz) = ((a.cos() * bend * t * t).round() as i32, (a.sin() * bend * t * t).round() as i32);
                    top = (x + ox, y + i, z + oz);
                    set(b, top.0, top.1, top.2, PALM_LOG, true);
                }
                let (tx, ty, tz) = (top.0, top.1 + 1, top.2);
                set(b, tx, ty, tz, PALM_LEAVES, false);
                set(b, tx, ty + 1, tz, PALM_LEAVES, false);
                let arms = 7 + (r % 3) as i32;
                for k in 0..arms {
                    let ang = k as f32 / arms as f32 * std::f32::consts::TAU + rf(k + 210) * 0.4;
                    let len = 4 + (rf(k + 220) * 2.0) as i32;
                    for i in 1..=len {
                        let fx = tx + (ang.cos() * i as f32).round() as i32;
                        let fz = tz + (ang.sin() * i as f32).round() as i32;
                        // up a little, then arching down towards the tips
                        let fy = ty + match i {
                            1 => 1,
                            2 | 3 => 0,
                            _ => 3 - i,
                        };
                        set(b, fx, fy, fz, PALM_LEAVES, false);
                        if i == len {
                            set(b, fx, fy - 1, fz, PALM_LEAVES, false);
                        }
                    }
                }
            }
            Biome::AutumnMarsh | Biome::Shrubland => {
                if r % 3 != 0 {
                    // low bushes: dark red in the marsh, dry green on the hills
                    let leaf = if biome == Biome::AutumnMarsh { PLUM_LEAVES } else { OAK_LEAVES };
                    set(b, x, y, z, OAK_LOG, true);
                    blob(b, x, y + 1, z, 1.6, 1.1, 1.6, leaf, r as i32);
                } else {
                    // a lonely little spruce
                    let h = 5 + (r % 3) as i32;
                    for i in 0..h {
                        set(b, x, y + i, z, PINE_LOG, true);
                    }
                    for ly in y + 2..=y + h + 1 {
                        let rad = 2.2 * (1.0 - (ly - y - 2) as f32 / (h as f32)) + 0.6;
                        let ri = rad.ceil() as i32;
                        for dz in -ri..=ri {
                            for dx in -ri..=ri {
                                if ((dx * dx + dz * dz) as f32).sqrt() <= rad && !(dx == 0 && dz == 0 && ly < y + h) {
                                    set(b, x + dx, ly, z + dz, PINE_LEAVES, false);
                                }
                            }
                        }
                    }
                }
            }
            Biome::Tundra | Biome::Mountains | Biome::Taiga | Biome::SnowyPeaks | Biome::SantaLand | Biome::HotSprings => {
                // layered pine (decorated in Santa's Village)
                let needles = if biome == Biome::SantaLand { XMAS_LEAVES } else { PINE_LEAVES };
                let h = 9 + (r % 6) as i32;
                for i in 0..h {
                    set(b, x, y + i, z, PINE_LOG, true);
                }
                let mut ly = y + 3;
                let mut layer = 0;
                while ly <= y + h {
                    let t = (ly - y - 3) as f32 / (h - 3) as f32;
                    let rad = (3.6 * (1.0 - t) + 1.0) * if layer % 2 == 0 { 1.0 } else { 0.7 };
                    let ri = rad.ceil() as i32;
                    for dz in -ri..=ri {
                        for dx in -ri..=ri {
                            let d = ((dx * dx + dz * dz) as f32).sqrt();
                            if d <= rad - rf(dx * 7 + dz * 13 + ly) * 0.6 && !(dx == 0 && dz == 0) {
                                set(b, x + dx, ly, z + dz, needles, false);
                            }
                        }
                    }
                    layer += 1;
                    ly += 1;
                }
                set(b, x, y + h, z, needles, false);
                set(b, x, y + h + 1, z, needles, false);
                set(b, x, y + h + 2, z, needles, false);
            }
            Biome::CrystalGlade => {
                if r % 3 == 0 {
                    // crystal spire cluster
                    let h = 3 + (r % 6) as i32;
                    for i in 0..h {
                        set(b, x, y + i - 1, z, CRYSTAL, true);
                    }
                    for (k, (dx, dz)) in [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().enumerate() {
                        if rf(k as i32 + 7) < 0.6 {
                            let hh = 1 + (rf(k as i32 + 20) * h as f32 * 0.6) as i32;
                            for i in 0..hh {
                                set(b, x + dx, y + i - 1, z + dz, CRYSTAL, true);
                            }
                            set(b, x + dx, y + hh - 1, z + dz, CRYSTAL_SHARD, false);
                        }
                    }
                    set(b, x, y + h - 1, z, CRYSTAL_SHARD, false);
                } else {
                    // aetherwood: tall curved trunk + wide glowing umbrella canopy
                    let h = 8 + (r % 5) as i32;
                    let (lx, lz) = if r % 2 == 0 { (1, 0) } else { (0, 1) };
                    for i in 0..h {
                        let off = if i > h * 2 / 3 { 1 } else { 0 };
                        set(b, x + lx * off, y + i, z + lz * off, AETHER_LOG, true);
                    }
                    let (tx, ty, tz) = (x + lx, y + h, z + lz);
                    blob(b, tx, ty, tz, 4.8, 1.6, 4.8, AETHER_LEAVES, r as i32);
                    blob(b, tx, ty + 1, tz, 3.0, 1.3, 3.0, AETHER_LEAVES, r as i32 + 1);
                    for k in 0..7 {
                        let a = rf(k + 40) * std::f32::consts::TAU;
                        let rr = 2.0 + rf(k + 50) * 2.5;
                        let vx = tx + (a.cos() * rr) as i32;
                        let vz = tz + (a.sin() * rr) as i32;
                        let len = 1 + (rf(k + 60) * 4.0) as i32;
                        for i in 0..len {
                            set(b, vx, ty - 2 - i, vz, AETHER_LEAVES, false);
                        }
                    }
                }
            }
            _ => {
                let forest = biome == Biome::Forest;
                let kind = r % 100;
                if forest && kind < 7 {
                    // elder oak: 2x2 trunk, huge crown, branches and roots
                    let h = 13 + (r % 6) as i32;
                    for i in -1..h {
                        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            set(b, x + dx, y + i, z + dz, OAK_LOG, true);
                        }
                    }
                    for (k, (dx, dz)) in [(-1, 0), (2, 1), (0, -1), (1, 2)].into_iter().enumerate() {
                        if rf(k as i32 + 70) < 0.75 {
                            set(b, x + dx, y, z + dz, OAK_LOG, true);
                            set(b, x + dx, y - 1, z + dz, OAK_LOG, true);
                        }
                    }
                    let top = y + h;
                    for k in 0..4 {
                        let a = k as f32 * 1.57 + rf(k + 80);
                        let len = 4 + (rf(k + 90) * 2.0) as i32;
                        let by = y + h - 5 - (rf(k + 95) * 3.0) as i32;
                        let mut ex = x;
                        let mut ez = z;
                        let mut ey = by;
                        for i in 1..=len {
                            ex = x + (a.cos() * i as f32) as i32;
                            ez = z + (a.sin() * i as f32) as i32;
                            ey = by + i / 2;
                            set(b, ex, ey, ez, OAK_LOG, true);
                        }
                        blob(b, ex, ey + 1, ez, 3.2, 2.2, 3.2, OAK_LEAVES, k + r as i32);
                    }
                    blob(b, x, top, z, 6.0, 3.6, 6.0, OAK_LEAVES, r as i32);
                    blob(b, x + 1, top + 2, z + 1, 4.0, 2.5, 4.0, OAK_LEAVES, r as i32 + 9);
                } else if forest && kind < 30 {
                    // big branching oak
                    let h = 8 + (r % 4) as i32;
                    for i in 0..h {
                        set(b, x, y + i, z, OAK_LOG, true);
                    }
                    let top = y + h;
                    for k in 0..3 {
                        let a = k as f32 * 2.1 + rf(k + 30);
                        let len = 2 + (rf(k + 31) * 2.0) as i32;
                        let by = y + h - 3 - k;
                        let mut ex = x;
                        let mut ez = z;
                        let mut ey = by;
                        for i in 1..=len {
                            ex = x + (a.cos() * i as f32).round() as i32;
                            ez = z + (a.sin() * i as f32).round() as i32;
                            ey = by + i;
                            set(b, ex, ey, ez, OAK_LOG, true);
                        }
                        blob(b, ex, ey + 1, ez, 2.6, 1.9, 2.6, OAK_LEAVES, k + r as i32);
                    }
                    blob(b, x, top, z, 3.8, 2.8, 3.8, OAK_LEAVES, r as i32);
                } else if forest && kind < 55 {
                    // birch
                    let h = 7 + (r % 4) as i32;
                    for i in 0..h {
                        set(b, x, y + i, z, BIRCH_LOG, true);
                    }
                    blob(b, x, y + h - 1, z, 2.4, 3.2, 2.4, BIRCH_LEAVES, r as i32);
                    set(b, x, y + h + 2, z, BIRCH_LEAVES, false);
                } else {
                    // classic round oak
                    let h = 5 + (r % 3) as i32;
                    for i in 0..h {
                        set(b, x, y + i, z, OAK_LOG, true);
                    }
                    blob(b, x, y + h, z, 3.0, 2.4, 3.0, OAK_LEAVES, r as i32);
                    if r % 3 == 0 {
                        let (dx, dz) = if r % 2 == 0 { (1, 0) } else { (0, -1) };
                        set(b, x + dx, y + h - 2, z + dz, OAK_LOG, true);
                        set(b, x + dx * 2, y + h - 1, z + dz * 2, OAK_LOG, true);
                        blob(b, x + dx * 2, y + h, z + dz * 2, 2.0, 1.6, 2.0, OAK_LEAVES, r as i32 + 3);
                    }
                }
            }
        }
    }

    /// puts a block if (x,y,z) is inside chunk (cx,cz)
    fn put(b: &mut [u8], cx: i32, cz: i32, x: i32, y: i32, z: i32, id: u8) {
        let lx = x - cx * CW as i32;
        let lz = z - cz * CW as i32;
        if lx < 0 || lz < 0 || lx >= CW as i32 || lz >= CW as i32 || y < 1 || y >= CH as i32 {
            return;
        }
        let i = idx(lx as usize, y as usize, lz as usize);
        if b[i] != BEDROCK {
            b[i] = id;
        }
    }

    /// buried temple halls and ruined stone circles
    fn ancient_structures(&self, b: &mut [u8], cx: i32, cz: i32) {
        let s = self.seed as u32;
        let bx = cx * CW as i32;
        let bz = cz * CW as i32;
        // ---- underground halls ----
        let cell = 80;
        for gz in (bz - 40).div_euclid(cell)..=(bz + CW as i32 + 40).div_euclid(cell) {
            for gx in (bx - 40).div_euclid(cell)..=(bx + CW as i32 + 40).div_euclid(cell) {
                let hh = hash2(gx, gz, s + 1500);
                if rnd(hh) > 0.32 {
                    continue;
                }
                let r = |k: i32| rnd(hash2(gx * 7 + k, gz * 13 - k, s + 1501));
                let hx = gx * cell + 20 + (r(1) * 40.0) as i32;
                let hz = gz * cell + 20 + (r(2) * 40.0) as i32;
                let hy = 16 + (r(3) * 34.0) as i32;
                if self.column(hx, hz).height < hy + 22 {
                    continue;
                }
                let half_w = 5 + (r(4) * 3.0) as i32;
                let half_d = 6 + (r(5) * 3.0) as i32;
                let hgt = 7 + (r(6) * 3.0) as i32;
                let (x0, x1, z0, z1, y0, y1) = (hx - half_w, hx + half_w, hz - half_d, hz + half_d, hy, hy + hgt);
                if x1 < bx - 20 || x0 > bx + CW as i32 + 20 || z1 < bz - 20 || z0 > bz + CW as i32 + 20 {
                    continue;
                }
                for y in y0..=y1 {
                    for z in z0..=z1 {
                        for x in x0..=x1 {
                            let shell = x == x0 || x == x1 || z == z0 || z == z1 || y == y0 || y == y1;
                            let q = rnd(hash3(x, y, z, s + 1502));
                            let id = if shell {
                                if y != y0 && q < 0.06 {
                                    continue; // crumbled holes
                                }
                                if q < 0.4 { MOSSY_BRICKS } else { ANCIENT_BRICKS }
                            } else {
                                AIR
                            };
                            Self::put(b, cx, cz, x, y, z, id);
                        }
                    }
                }
                // pillars with embedded lanterns along both long sides
                let mut k = 0;
                let mut z = z0 + 2;
                while z <= z1 - 2 {
                    for x in [x0 + 2, x1 - 2] {
                        for y in (y0 + 1)..y1 {
                            let id = if y == y0 + 4 && k % 2 == 0 { LANTERN } else { ANCIENT_PILLAR };
                            Self::put(b, cx, cz, x, y, z, id);
                        }
                    }
                    k += 1;
                    z += 3;
                }
                // altar with a chest at the far end
                Self::put(b, cx, cz, hx - 1, y0 + 1, z1 - 2, GILDED);
                Self::put(b, cx, cz, hx, y0 + 1, z1 - 2, GILDED);
                Self::put(b, cx, cz, hx + 1, y0 + 1, z1 - 2, GILDED);
                Self::put(b, cx, cz, hx, y0 + 2, z1 - 2, ANCIENT_CHEST);
                Self::put(b, cx, cz, hx - 2, y0 + 1, z1 - 1, LANTERN);
                Self::put(b, cx, cz, hx + 2, y0 + 1, z1 - 1, LANTERN);
                // urns along the walls
                for u in 0..8 {
                    let side = u % 2 == 0;
                    let ux = if side { x0 + 1 } else { x1 - 1 };
                    let uz = z0 + 1 + (r(20 + u) * (2 * half_d - 2) as f32) as i32;
                    Self::put(b, cx, cz, ux, y0 + 1, uz, ANCIENT_URN);
                }
                // rubble pile from a collapsed corner
                let (rx, rz) = (if r(30) > 0.5 { x0 + 2 } else { x1 - 2 }, z0 + 2);
                for dy in 0..3 {
                    for dz in -2..=2i32 {
                        for dx in -2..=2i32 {
                            if dx * dx + dz * dz + dy * dy * 3 <= 5 && r(40 + dx + dz * 5) > 0.2 {
                                Self::put(b, cx, cz, rx + dx, y0 + 1 + dy, rz + dz, if dy == 0 { GRAVEL } else { COBBLE });
                            }
                        }
                    }
                }
                // entrance corridor
                let dir = if r(50) > 0.5 { 1 } else { -1 };
                let sx = if dir > 0 { x1 } else { x0 };
                for i in 0..18 {
                    let x = sx + dir * i;
                    for dz in -1..=1 {
                        for dy in 1..=3 {
                            Self::put(b, cx, cz, x, y0 + dy, hz + dz, AIR);
                        }
                        Self::put(b, cx, cz, x, y0, hz + dz, if r(60 + i) < 0.3 { MOSSY_BRICKS } else { ANCIENT_BRICKS });
                    }
                }
            }
        }

        // ---- surface ruins: broken stone circles ----
        let cell = 112;
        for gz in (bz - 12).div_euclid(cell)..=(bz + CW as i32 + 12).div_euclid(cell) {
            for gx in (bx - 12).div_euclid(cell)..=(bx + CW as i32 + 12).div_euclid(cell) {
                let hh = hash2(gx, gz, s + 1600);
                if rnd(hh) > 0.3 {
                    continue;
                }
                let r = |k: i32| rnd(hash2(gx * 11 + k, gz * 5 - k, s + 1601));
                let ox = gx * cell + 16 + (r(1) * 80.0) as i32;
                let oz = gz * cell + 16 + (r(2) * 80.0) as i32;
                if ox + 8 < bx || ox - 8 > bx + CW as i32 || oz + 8 < bz || oz - 8 > bz + CW as i32 {
                    continue;
                }
                let c = self.column(ox, oz);
                if !matches!(c.biome, Biome::Plains | Biome::Forest | Biome::Desert | Biome::Taiga | Biome::Tundra) {
                    continue;
                }
                let rad = 4.0 + r(3) * 2.5;
                for k in 0..10 {
                    if r(10 + k) < 0.3 {
                        continue;
                    }
                    let a = k as f32 / 10.0 * std::f32::consts::TAU;
                    let px = ox + (a.cos() * rad).round() as i32;
                    let pz = oz + (a.sin() * rad).round() as i32;
                    let gh = self.column(px, pz).height;
                    let ph = 1 + (r(20 + k) * 6.0) as i32;
                    for y in 1..=ph {
                        let id = if y == ph && r(30 + k) > 0.5 { MOSSY_BRICKS } else { ANCIENT_PILLAR };
                        Self::put(b, cx, cz, px, gh + y, pz, id);
                    }
                    Self::put(b, cx, cz, px, gh, pz, ANCIENT_BRICKS);
                }
                // a fallen pillar and an urn in the middle
                let fy = self.column(ox + 1, oz).height + 1;
                for i in 0..4 {
                    Self::put(b, cx, cz, ox - 1 + i, fy, oz + 1, if i == 3 { MOSSY_BRICKS } else { ANCIENT_PILLAR });
                }
                Self::put(b, cx, cz, ox, c.height + 1, oz - 1, ANCIENT_URN);
            }
        }
    }

    /// debug helper: position inside the nearest underground hall
    pub fn find_hall(&self) -> Option<(f32, f32, f32)> {
        let s = self.seed as u32;
        let cell = 80;
        for rr in 0..8 {
            for gz in -rr..=rr {
                for gx in -rr..=rr {
                    let hh = hash2(gx, gz, s + 1500);
                    if rnd(hh) > 0.32 {
                        continue;
                    }
                    let r = |k: i32| rnd(hash2(gx * 7 + k, gz * 13 - k, s + 1501));
                    let hx = gx * cell + 20 + (r(1) * 40.0) as i32;
                    let hz = gz * cell + 20 + (r(2) * 40.0) as i32;
                    let hy = 16 + (r(3) * 34.0) as i32;
                    if self.column(hx, hz).height < hy + 22 {
                        continue;
                    }
                    let half_d = 6 + (r(5) * 3.0) as i32;
                    return Some((hx as f32 + 0.5, hy as f32 + 1.0, (hz - half_d + 2) as f32 + 0.5));
                }
            }
        }
        None
    }

    /// debug helper: find a spot standing on a cave floor
    pub fn find_cave(&self, min_y: i32, max_y: i32) -> Option<(f32, f32, f32)> {
        for r in 0..200 {
            for k in 0..12 {
                let a = k as f32 / 12.0 * std::f32::consts::TAU;
                let x = (a.cos() * r as f32 * 5.0) as i32;
                let z = (a.sin() * r as f32 * 5.0) as i32;
                let h = self.column(x, z).height;
                for y in min_y..max_y.min(h - 10) {
                    if self.cave_kind(x, y, z, h) && self.cave_kind(x, y + 1, z, h) && self.cave_kind(x, y + 2, z, h) && !self.cave_kind(x, y - 1, z, h) && y > 12 {
                        return Some((x as f32 + 0.5, y as f32, z as f32 + 0.5));
                    }
                }
            }
        }
        None
    }

    pub fn spawn_point(&self) -> (f32, f32, f32) {
        // search outward for dry land that isn't a mountain
        for r in 0..400 {
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4 + r as f32 * 0.37;
                let x = (a.cos() * r as f32 * 8.0) as i32;
                let z = (a.sin() * r as f32 * 8.0) as i32;
                let c = self.column(x, z);
                if c.height > SEA + 2 && c.height < 95 && c.biome != Biome::Ocean && c.biome != Biome::River {
                    return (x as f32 + 0.5, c.height as f32 + 2.0, z as f32 + 0.5);
                }
            }
        }
        (0.5, 100.0, 0.5)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dump_map() {
        let g = super::Generator::new(99);
        let n = 512;
        let step = 8;
        let mut out = format!("P6 {} {} 255\n", n, n).into_bytes();
        let mut hist = std::collections::HashMap::new();
        let mut maxh = 0;
        for z in 0..n {
            for x in 0..n {
                let wx = (x as i32 - n as i32 / 2) * step;
                let wz = (z as i32 - n as i32 / 2) * step;
                let c = g.column(wx, wz);
                maxh = maxh.max(c.height);
                *hist.entry(format!("{:?}", c.biome)).or_insert(0) += 1;
                let h = c.height as f32;
                let shade = |r: f32, gg: f32, b: f32| {
                    let k = 0.55 + (h - 40.0) / 300.0;
                    [(r * k * 255.0).min(255.0) as u8, (gg * k * 255.0).min(255.0) as u8, (b * k * 255.0).min(255.0) as u8]
                };
                use super::Biome::*;
                let px = match c.biome {
                    Ocean => [20, 50, (120.0 + h) as u8],
                    River => [40, 90, 200],
                    Beach => [220, 210, 150],
                    Plains => shade(0.5, 0.85, 0.35),
                    Forest => shade(0.2, 0.6, 0.2),
                    Desert => shade(0.95, 0.85, 0.5),
                    Tundra => shade(0.9, 0.95, 1.0),
                    Taiga => shade(0.25, 0.45, 0.35),
                    CrystalGlade => shade(0.7, 0.4, 0.95),
                    Mountains => shade(0.55, 0.55, 0.55),
                    SnowyPeaks => [250, 250, 255],
                    Volcanic => if c.lava > 0 || c.lava_flow { [255, 90, 20] } else { shade(0.35, 0.22, 0.2) },
                    Deadlands => shade(0.6, 0.58, 0.5),
                    Aether => shade(0.5, 0.85, 0.8),
                    SantaLand => [240, 60, 60],
                    Redwood => shade(0.45, 0.2, 0.12),
                    PlumGrove => shade(0.5, 0.2, 0.55),
                    WillowSwamp => shade(0.3, 0.45, 0.3),
                    LotusWoods => shade(0.95, 0.55, 0.7),
                    GiantFlowers => shade(1.0, 0.9, 0.2),
                    Shrubland => shade(0.8, 0.6, 0.35),
                    HotSprings => shade(0.2, 0.85, 0.9),
                    AutumnMarsh => shade(0.85, 0.45, 0.15),
                    TropicalBeach => [255, 250, 200],
                };
                out.extend_from_slice(&px);
            }
        }
        std::fs::write("/tmp/map.ppm", out).unwrap();
        println!("max height {} {:?}", maxh, hist);
    }
}

#[cfg(test)]
mod perf {
    #[test]
    fn gen_mesh_speed() {
        use std::sync::Arc;
        let g = super::Generator::new(99);
        let t = std::time::Instant::now();
        let mut cs = Vec::new();
        for cz in -1..=1 {
            for cx in -1..=1 {
                cs.push(Arc::new(g.generate(cx, cz)));
            }
        }
        let tg = t.elapsed() / 9;
        let arr: [Arc<Vec<u8>>; 9] = cs.try_into().unwrap();
        let t2 = std::time::Instant::now();
        let (m, _) = crate::mesh::build(&arr, 0, 0);
        println!("gen per chunk {:?}, mesh {:?}, verts {}", tg, t2.elapsed(), m.opaque_v.len() / 12);
    }
}

// ======================================================================= villages

#[derive(Clone, Debug)]
pub struct House {
    pub id: u32,
    pub x0: i32,
    pub z0: i32,
    pub w: i32,
    pub d: i32,
    /// floor level (the floor blocks are at y, people stand at y + 1)
    pub y: i32,
    /// 0 = door on -Z, 1 = +Z, 2 = -X, 3 = +X
    pub door_side: u8,
    pub style: u8,
    /// head block of the bed (the foot is at x + 1)
    pub bed: [i32; 3],
    pub residents: u8,
}

impl House {
    /// block cell just inside and just outside the door (at standing height)
    pub fn door_cells(&self) -> ([i32; 3], [i32; 3]) {
        let y = self.y + 1;
        match self.door_side {
            0 => {
                let x = self.x0 + self.w / 2;
                ([x, y, self.z0 + 1], [x, y, self.z0 - 1])
            }
            1 => {
                let x = self.x0 + self.w / 2;
                ([x, y, self.z0 + self.d - 2], [x, y, self.z0 + self.d])
            }
            2 => {
                let z = self.z0 + self.d / 2;
                ([self.x0 + 1, y, z], [self.x0 - 1, y, z])
            }
            _ => {
                let z = self.z0 + self.d / 2;
                ([self.x0 + self.w - 2, y, z], [self.x0 + self.w, y, z])
            }
        }
    }
    pub fn contains(&self, x: i32, y: i32, z: i32) -> bool {
        x >= self.x0 - 1 && x <= self.x0 + self.w && z >= self.z0 - 1 && z <= self.z0 + self.d && y >= self.y && y <= self.y + 6 + self.d / 2
    }
}

#[derive(Clone, Debug)]
pub struct Village {
    pub id: u32,
    pub cx: i32,
    pub cz: i32,
    pub y: i32,
    pub biome: Biome,
    pub houses: Vec<House>,
    /// small wheat field (x0, z0, w, d, y)
    pub farm: Option<(i32, i32, i32, i32, i32)>,
}

pub const VILLAGE_CELL: i32 = 176;
pub const SANTA_CELL: i32 = 900;

#[derive(Clone, Copy, Debug)]
pub struct SantaLand {
    pub x: i32,
    pub z: i32,
    pub y: i32,
    pub r: f32,
}

impl Generator {
    /// the village whose cell is (gx, gz), if there is one
    pub fn village_at(&self, gx: i32, gz: i32) -> Option<Village> {
        let s = self.seed as u32;
        let hh = hash2(gx, gz, s + 2100);
        if rnd(hh) > 0.55 {
            return None;
        }
        let r = |k: i32| rnd(hash2(gx * 31 + k, gz * 17 - k * 3, s + 2101));
        let cx = gx * VILLAGE_CELL + 40 + (r(1) * (VILLAGE_CELL - 80) as f32) as i32;
        let cz = gz * VILLAGE_CELL + 40 + (r(2) * (VILLAGE_CELL - 80) as f32) as i32;
        let c = self.column(cx, cz);
        let style = match c.biome {
            Biome::Plains | Biome::Forest | Biome::GiantFlowers | Biome::PlumGrove => 0,
            Biome::Taiga | Biome::Tundra | Biome::HotSprings | Biome::Redwood => 1,
            Biome::Desert | Biome::Shrubland => 2,
            _ => return None,
        };
        if c.height <= SEA + 1 || c.height > 130 {
            return None;
        }
        // the middle must be fairly flat
        for (dx, dz) in [(6, 0), (-6, 0), (0, 6), (0, -6)] {
            if (self.column(cx + dx, cz + dz).height - c.height).abs() > 3 {
                return None;
            }
        }
        let id = hash2(gx, gz, s + 2102);
        let n = 4 + (r(3) * 4.0) as usize;
        let mut houses: Vec<House> = Vec::new();
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU + r(10 + i as i32) * 0.6;
            let rad = 12.0 + r(20 + i as i32) * 9.0;
            let w = 7 + (r(30 + i as i32) * 3.0) as i32;
            let d = 6 + (r(40 + i as i32) * 2.0) as i32;
            let hx = cx + (a.cos() * rad) as i32 - w / 2;
            let hz = cz + (a.sin() * rad) as i32 - d / 2;
            // door faces the village centre
            let (dx, dz) = ((cx - (hx + w / 2)) as f32, (cz - (hz + d / 2)) as f32);
            let door_side = if dx.abs() > dz.abs() {
                if dx < 0.0 { 2 } else { 3 }
            } else if dz < 0.0 {
                0
            } else {
                1
            };
            // flat enough and dry?
            let mut hs = Vec::new();
            for (sx, sz) in [(0, 0), (w - 1, 0), (0, d - 1), (w - 1, d - 1), (w / 2, d / 2)] {
                let col = self.column(hx + sx, hz + sz);
                hs.push(col.height);
                if col.biome == Biome::River || col.biome == Biome::Ocean {
                    hs.push(-999);
                }
            }
            let lo = *hs.iter().min().unwrap();
            let hi = *hs.iter().max().unwrap();
            if lo <= SEA || hi - lo > 4 {
                continue;
            }
            let overlap = houses.iter().any(|o| hx < o.x0 + o.w + 3 && hx + w + 3 > o.x0 && hz < o.z0 + o.d + 3 && hz + d + 3 > o.z0);
            if overlap {
                continue;
            }
            let y = hs[4].max(lo + 1).min(hi);
            let bz = if door_side == 0 { hz + d - 2 } else { hz + 1 };
            let bed = [hx + 1, y + 1, bz];
            let residents = if r(50 + i as i32) < 0.35 { 2 } else { 1 };
            houses.push(House { id: hash2(hx, hz, s + 2103), x0: hx, z0: hz, w, d, y, door_side, style, bed, residents });
        }
        if houses.len() < 3 {
            return None;
        }
        let farm = if r(60) < 0.8 {
            let a = r(61) * std::f32::consts::TAU;
            let fx = cx + (a.cos() * 9.0) as i32 - 3;
            let fz = cz + (a.sin() * 9.0) as i32 - 3;
            let ok = !houses.iter().any(|o| fx < o.x0 + o.w + 2 && fx + 9 > o.x0 && fz < o.z0 + o.d + 2 && fz + 7 > o.z0);
            let fy = self.column(fx + 3, fz + 2).height;
            if ok && fy > SEA && (fx - cx).abs() > 3 { Some((fx, fz, 7, 5, fy)) } else { None }
        } else {
            None
        };
        Some(Village { id, cx, cz, y: c.height, biome: c.biome, houses, farm })
    }

    /// debug helper: centre of the nearest village
    pub fn find_village(&self) -> Option<(f32, f32, f32)> {
        for rr in 0i32..10 {
            for gz in -rr..=rr {
                for gx in -rr..=rr {
                    if gx.abs().max(gz.abs()) != rr {
                        continue;
                    }
                    if let Some(v) = self.village_at(gx, gz) {
                        return Some((v.cx as f32 + 0.5, v.y as f32 + 1.0, v.cz as f32 + 3.5));
                    }
                }
            }
        }
        None
    }

    /// villages whose area touches the rectangle
    pub fn villages_near(&self, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<Village> {
        let mut out = Vec::new();
        for gz in (z0 - 48).div_euclid(VILLAGE_CELL)..=(z1 + 48).div_euclid(VILLAGE_CELL) {
            for gx in (x0 - 48).div_euclid(VILLAGE_CELL)..=(x1 + 48).div_euclid(VILLAGE_CELL) {
                if let Some(v) = self.village_at(gx, gz) {
                    if v.cx + 40 >= x0 && v.cx - 40 <= x1 && v.cz + 40 >= z0 && v.cz - 40 <= z1 {
                        out.push(v);
                    }
                }
            }
        }
        if self.xmas {
            for gz in (z0 - 48).div_euclid(SANTA_CELL)..=(z1 + 48).div_euclid(SANTA_CELL) {
                for gx in (x0 - 48).div_euclid(SANTA_CELL)..=(x1 + 48).div_euclid(SANTA_CELL) {
                    if let Some(s) = self.santa_at(gx, gz) {
                        if s.x + 40 >= x0 && s.x - 40 <= x1 && s.z + 40 >= z0 && s.z - 40 <= z1 {
                            out.push(self.santa_village(&s));
                        }
                    }
                }
            }
        }
        out
    }

    /// Santa's house (style 4) in the middle of a ring of elf cottages (style 3)
    pub fn santa_village(&self, sl: &SantaLand) -> Village {
        let s = self.seed as u32;
        let (cx, cz, y) = (sl.x, sl.z, sl.y);
        let mut houses = Vec::new();
        // Santa's house, north of the tree, door facing it
        let (w, d) = (13, 9);
        let (hx, hz) = (cx - w / 2, cz - 12 - d);
        houses.push(House { id: hash2(hx, hz, s + 3110), x0: hx, z0: hz, w, d, y, door_side: 1, style: 4, bed: [hx + 1, y + 1, hz + 1], residents: 2 });
        // the elves' cottages around the south half
        for i in 0..6 {
            let a = std::f32::consts::PI * (0.05 + i as f32 * 0.18);
            let rad = 18.0;
            let (w, d) = (7, 6);
            let hx = cx + (a.cos() * rad) as i32 - w / 2;
            let hz = cz + (a.sin() * rad) as i32 - d / 2;
            let (dx, dz) = ((cx - (hx + w / 2)) as f32, (cz - (hz + d / 2)) as f32);
            let door_side = if dx.abs() > dz.abs() {
                if dx < 0.0 { 2 } else { 3 }
            } else if dz < 0.0 {
                0
            } else {
                1
            };
            if houses.iter().any(|o: &House| hx < o.x0 + o.w + 2 && hx + w + 2 > o.x0 && hz < o.z0 + o.d + 2 && hz + d + 2 > o.z0) {
                continue;
            }
            let bz = if door_side == 0 { hz + d - 2 } else { hz + 1 };
            houses.push(House { id: hash2(hx, hz, s + 3111), x0: hx, z0: hz, w, d, y, door_side, style: 3, bed: [hx + 1, y + 1, bz], residents: 2 });
        }
        Village { id: hash2(cx, cz, s + 3112), cx, cz, y, biome: Biome::SantaLand, houses, farm: None }
    }

    /// a decorated fir made of blocks (the big tree in Santa's Village)
    fn stamp_xmas_tree(b: &mut [u8], cx: i32, cz: i32, x: i32, y: i32, z: i32, h: i32) {
        for i in 0..h {
            Self::put(b, cx, cz, x, y + i, z, PINE_LOG);
        }
        for i in 2..h {
            let t = (i - 2) as f32 / (h - 2) as f32;
            let rad = 4.6 * (1.0 - t) + 0.6 - if i % 3 == 0 { 0.6 } else { 0.0 };
            let ri = rad.ceil() as i32;
            for dz in -ri..=ri {
                for dx in -ri..=ri {
                    if (dx != 0 || dz != 0) && ((dx * dx + dz * dz) as f32) <= rad * rad {
                        Self::put(b, cx, cz, x + dx, y + i, z + dz, XMAS_LEAVES);
                    }
                }
            }
        }
        Self::put(b, cx, cz, x, y + h, z, XMAS_LEAVES);
        Self::put(b, cx, cz, x, y + h + 1, z, GILDED);
    }

    fn stamp_village(&self, b: &mut [u8], cx: i32, cz: i32, v: &Village) {
        let bx = cx * CW as i32;
        let bz = cz * CW as i32;
        let inside = |x: i32, z: i32| x >= bx && x < bx + CW as i32 && z >= bz && z < bz + CW as i32;
        let get = |b: &[u8], x: i32, y: i32, z: i32| -> u8 {
            let (lx, lz) = (x - bx, z - bz);
            if lx < 0 || lz < 0 || lx >= CW as i32 || lz >= CW as i32 || y < 0 || y >= CH as i32 {
                return AIR;
            }
            b[idx(lx as usize, y as usize, lz as usize)]
        };
        let surface = |b: &[u8], x: i32, z: i32| -> i32 {
            let mut y = 200;
            while y > 1 && matches!(get(b, x, y, z), AIR | TALL_GRASS | FLOWER_RED | FLOWER_YELLOW | DEAD_BUSH | OAK_LEAVES | BIRCH_LEAVES | PINE_LEAVES | OAK_LOG | BIRCH_LOG | PINE_LOG | SNOW) {
                y -= 1;
            }
            y
        };
        let s = self.seed as u32;
        // ---- paths from the well to every door
        for h in &v.houses {
            let (_, out) = h.door_cells();
            let (mut x, mut z) = (v.cx, v.cz);
            let mut steps = 0;
            while (x, z) != (out[0], out[2]) && steps < 80 {
                steps += 1;
                if (out[0] - x).abs() > (out[2] - z).abs() {
                    x += (out[0] - x).signum();
                } else {
                    z += (out[2] - z).signum();
                }
                for (ox, oz) in [(0, 0), (1, 0), (0, 1)] {
                    let (px, pz) = (x + ox, z + oz);
                    if inside(px, pz) {
                        let y = surface(b, px, pz);
                        if matches!(get(b, px, y, pz), GRASS | DIRT | SNOW_GRASS | SAND) && rnd(hash2(px, pz, s + 2110)) < 0.85 {
                            Self::put(b, cx, cz, px, y, pz, if v.biome == Biome::Desert { SANDSTONE } else { PATH });
                            Self::put(b, cx, cz, px, y + 1, pz, AIR);
                        }
                    }
                }
            }
        }
        let santa = v.biome == Biome::SantaLand;
        if santa {
            // snowy square, the big tree and presents under it
            for dz in -6..=6i32 {
                for dx in -6..=6i32 {
                    let (x, z) = (v.cx + dx, v.cz + dz);
                    if !inside(x, z) || dx * dx + dz * dz > 36 {
                        continue;
                    }
                    for y in v.y + 1..v.y + 14 {
                        Self::put(b, cx, cz, x, y, z, AIR);
                    }
                    Self::put(b, cx, cz, x, v.y, z, if (dx + dz) % 2 == 0 { PATH } else { SNOW_GRASS });
                    let ring = dx * dx + dz * dz;
                    if (9..=16).contains(&ring) && rnd(hash2(x, z, s + 3120)) < 0.35 {
                        Self::put(b, cx, cz, x, v.y + 1, z, GIFT);
                    }
                }
            }
            if v.cx + 6 >= bx && v.cx - 6 < bx + CW as i32 && v.cz + 6 >= bz && v.cz - 6 < bz + CW as i32 {
                // `put` ignores cells outside this chunk
                Self::stamp_xmas_tree(b, cx, cz, v.cx, v.y + 1, v.cz, 12);
            }
        }
        // ---- well
        let wy = v.y;
        for dz in -2..=2 {
            if santa {
                break;
            }
            for dx in -2..=2 {
                let (x, z) = (v.cx + dx, v.cz + dz);
                if !inside(x, z) {
                    continue;
                }
                for y in (wy - 6)..=wy + 4 {
                    Self::put(b, cx, cz, x, y, z, AIR);
                }
                let ring = dx.abs() == 2 || dz.abs() == 2;
                for y in (wy - 5)..=wy {
                    Self::put(b, cx, cz, x, y, z, if ring { COBBLE } else if y < wy { WATER } else { AIR });
                }
                Self::put(b, cx, cz, x, wy - 6, z, COBBLE);
                if ring {
                    Self::put(b, cx, cz, x, wy + 1, z, if (dx + dz) % 2 == 0 { COBBLE } else { AIR });
                    if dx.abs() == 2 && dz.abs() == 2 {
                        Self::put(b, cx, cz, x, wy + 1, z, FENCE);
                        Self::put(b, cx, cz, x, wy + 2, z, FENCE);
                        Self::put(b, cx, cz, x, wy + 3, z, FENCE);
                    }
                }
                if dx.abs() <= 2 && dz.abs() <= 2 {
                    Self::put(b, cx, cz, x, wy + 4, z, if v.biome == Biome::Desert { SANDSTONE } else { DARK_PLANKS });
                }
            }
        }
        if inside(v.cx, v.cz) && !santa {
            Self::put(b, cx, cz, v.cx, wy + 3, v.cz, LANTERN);
        }
        // ---- farm
        if let Some((fx, fz, fw, fd, fy)) = v.farm {
            for z in fz - 1..=fz + fd {
                for x in fx - 1..=fx + fw {
                    if !inside(x, z) {
                        continue;
                    }
                    let edge = x == fx - 1 || x == fx + fw || z == fz - 1 || z == fz + fd;
                    for y in fy + 1..fy + 4 {
                        Self::put(b, cx, cz, x, y, z, AIR);
                    }
                    let mut y = fy - 1;
                    while y > fy - 6 && get(b, x, y, z) == AIR {
                        Self::put(b, cx, cz, x, y, z, DIRT);
                        y -= 1;
                    }
                    if edge {
                        Self::put(b, cx, cz, x, fy, z, if v.biome == Biome::Desert { SANDSTONE } else { GRASS });
                        let gate = z == fz - 1 && x == fx + fw / 2;
                        if !gate {
                            Self::put(b, cx, cz, x, fy + 1, z, FENCE);
                        }
                    } else if z == fz + fd / 2 {
                        Self::put(b, cx, cz, x, fy, z, WATER);
                    } else {
                        Self::put(b, cx, cz, x, fy, z, FARMLAND);
                        if rnd(hash2(x, z, s + 2120)) < 0.92 {
                            Self::put(b, cx, cz, x, fy + 1, z, WHEAT);
                        }
                    }
                }
            }
        }
        for h in &v.houses {
            self.stamp_house(b, cx, cz, h, v);
        }
    }

    fn stamp_house(&self, b: &mut [u8], cx: i32, cz: i32, h: &House, v: &Village) {
        let bx = cx * CW as i32;
        let bz = cz * CW as i32;
        if h.x0 - 2 > bx + CW as i32 || h.x0 + h.w + 2 < bx || h.z0 - 2 > bz + CW as i32 || h.z0 + h.d + 2 < bz {
            return;
        }
        let s = self.seed as u32;
        let r = |k: i32| rnd(hash2(h.x0 * 13 + k, h.z0 * 7 - k, s + 2130));
        // roof material: 0 clay tiles, 1 thatch, 2 slate
        let (wall, post, roof_mat, floor) = match h.style {
            1 => (DARK_PLANKS, PINE_LOG, if r(1) < 0.5 { 2u8 } else { 0 }, PLANKS),
            // elf cottage: white walls, dark beams, red tiles
            3 => (PLASTER, DARK_PLANKS, 0, PLANKS),
            // Santa's house: red-brown planks and logs, slate roof
            4 => (BRICKS, PINE_LOG, 2, DARK_PLANKS),
            2 => (SANDSTONE, SANDSTONE, 0, SANDSTONE),
            _ => (if r(1) < 0.75 { PLASTER } else { PLANKS }, OAK_LOG, if r(2) < 0.55 { 0 } else { 1 }, DARK_PLANKS),
        };
        let (x0, z0, w, d, y) = (h.x0, h.z0, h.w, h.d, h.y);
        let put = |b: &mut [u8], x: i32, yy: i32, z: i32, id: u8| Self::put(b, cx, cz, x, yy, z, id);
        let flat_roof = h.style == 2;
        let roof_h = if flat_roof { 1 } else { d / 2 + 2 };
        // clear the volume and build a foundation
        for z in z0 - 1..=z0 + d {
            for x in x0 - 1..=x0 + w {
                for yy in y + 1..=y + 5 + roof_h {
                    put(b, x, yy, z, AIR);
                }
                let on = x >= x0 && x < x0 + w && z >= z0 && z < z0 + d;
                if on {
                    for yy in (y - 8)..y {
                        let lx = x - bx;
                        let lz = z - bz;
                        if lx >= 0 && lz >= 0 && lx < CW as i32 && lz < CW as i32 && yy > 0 {
                            let i = idx(lx as usize, yy as usize, lz as usize);
                            if matches!(b[i], AIR | WATER | TALL_GRASS | FLOWER_RED | FLOWER_YELLOW) || yy == y - 1 {
                                b[i] = if yy == y - 1 { COBBLE } else { DIRT };
                            }
                        }
                    }
                    put(b, x, y, z, floor);
                }
            }
        }
        // walls
        for z in z0..z0 + d {
            for x in x0..x0 + w {
                let ex = x == x0 || x == x0 + w - 1;
                let ez = z == z0 || z == z0 + d - 1;
                if !(ex || ez) {
                    continue;
                }
                let corner = ex && ez;
                for yy in y + 1..=y + 4 {
                    let mut id = if corner { post } else { wall };
                    if yy == y + 4 && h.style != 2 {
                        id = post; // top beam
                    }
                    if yy == y + 1 && !corner && h.style == 0 {
                        id = COBBLE; // stone footing
                    }
                    // windows
                    let along = if ez { x - x0 } else { z - z0 };
                    let len = if ez { w } else { d };
                    if !corner && (yy == y + 2 || yy == y + 3) && along % 3 == 1 && along > 0 && along < len - 1 {
                        id = GLASS;
                    }
                    put(b, x, yy, z, id);
                }
            }
        }
        // door opening (2 high) with a lantern beside it
        let (din, dout) = h.door_cells();
        let (dx, dz) = (din[0] + (dout[0] - din[0]) / 2, din[2] + (dout[2] - din[2]) / 2);
        // a wooden door, closed; the leaf sits on the outer side of the wall
        let facing = [0u8, 2, 3, 1][h.door_side as usize & 3];
        put(b, dx, y + 1, dz, door_id(facing, false, false));
        put(b, dx, y + 2, dz, door_id(facing, false, true));
        put(b, dx, y + 3, dz, post);
        put(b, dout[0], y, dout[2], if h.style == 2 { SANDSTONE } else { PATH });
        // roof
        if flat_roof {
            for z in z0 - 1..=z0 + d {
                for x in x0 - 1..=x0 + w {
                    put(b, x, y + 5, z, SANDSTONE);
                    let rim = x == x0 - 1 || x == x0 + w || z == z0 - 1 || z == z0 + d;
                    if rim && (x + z) % 2 == 0 {
                        put(b, x, y + 6, z, SANDSTONE);
                    }
                }
            }
        } else {
            // gable roof of sloped shingle rows, ridge along X
            let mut k = 0;
            loop {
                let za = z0 - 1 + k;
                let zb = z0 + d - k;
                if za > zb {
                    break;
                }
                let yy = y + 5 + k;
                for x in x0 - 1..=x0 + w {
                    if za == zb {
                        put(b, x, yy, za, roof_id(roof_mat, 4));
                    } else {
                        put(b, x, yy, za, roof_id(roof_mat, 0));
                        put(b, x, yy, zb, roof_id(roof_mat, 2));
                    }
                    // gable end walls
                    if (x == x0 || x == x0 + w - 1) && za + 1 < zb {
                        for z in za + 1..zb {
                            put(b, x, yy, z, wall);
                        }
                    }
                }
                k += 1;
            }
            // stone chimney from the hearth up through the roof
            let chx = x0 + w - 2;
            let chz = z0 + 1;
            let top = y + 5 + roof_h;
            for yy in y + 1..top {
                if yy > y + 4 || r(3) < 0.5 {
                    put(b, chx, yy, chz, CHIMNEY);
                }
            }
            put(b, chx, top, chz, CHIMNEY_TOP);
        }
        // ---- furniture
        put(b, h.bed[0], y + 1, h.bed[2], BED_HEAD);
        put(b, h.bed[0] + 1, y + 1, h.bed[2], BED_FOOT);
        if h.residents > 1 {
            let z2 = if h.door_side == 0 { h.bed[2] - 2 } else { h.bed[2] + 2 };
            if z2 > z0 && z2 < z0 + d - 1 {
                put(b, h.bed[0], y + 1, z2, BED_HEAD);
                put(b, h.bed[0] + 1, y + 1, z2, BED_FOOT);
            }
        }
        let tx = x0 + w - 3;
        let tz = z0 + d / 2;
        if (tx, tz) != (din[0], din[2]) {
            put(b, tx, y + 1, tz, TABLE);
            put(b, tx, y + 2, tz, FLOWER_POT);
            if tx - 1 > x0 + 2 {
                put(b, tx - 1, y + 1, tz, CHAIR);
            }
        }
        put(b, x0 + w - 2, y + 1, z0 + d - 2, if r(5) < 0.5 { BARREL } else { BOOKSHELF });
        if r(6) < 0.6 {
            put(b, x0 + w - 2, y + 1, z0 + 1, BARREL);
        }
        // a chest with the family's things
        let (chx, chz) = (x0 + w - 3, z0 + d - 2);
        if r(8) < 0.45 && (chx, chz) != (tx, tz) && (chx, chz) != (din[0], din[2]) && chx > x0 {
            put(b, chx, y + 1, chz, CHEST);
        }
        if h.style == 4 {
            // Santa's workshop: chests full of good things and presents everywhere
            for (k, (px, pz)) in [(x0 + 4, z0 + 1), (x0 + 6, z0 + 1), (x0 + 8, z0 + 1)].into_iter().enumerate() {
                put(b, px, y + 1, pz, if k == 1 { GIFT } else { CHEST });
            }
            for (px, pz) in [(x0 + 3, z0 + d - 2), (x0 + w - 4, z0 + d - 2), (x0 + 5, z0 + 4), (x0 + 8, z0 + 4)] {
                if (px, pz) != (din[0], din[2]) {
                    put(b, px, y + 1, pz, GIFT);
                }
            }
        } else if h.style == 3 && r(9) < 0.7 {
            put(b, x0 + 2, y + 1, z0 + d - 2, GIFT);
        }
        // light inside
        put(b, x0 + w / 2, y + 4, z0 + d / 2, LANTERN);
        // a barrel or hay bale outside, by the door
        let side = if dout[0] != din[0] { [dout[0], 0, dout[2] + 2] } else { [dout[0] + 2, 0, dout[2]] };
        if r(7) < 0.5 {
            put(b, side[0], y + 1, side[2], if v.biome == Biome::Desert { BARREL } else { HAY });
        }
    }
}

#[cfg(test)]
mod gen_speed {
    #[test]
    fn new_biomes_generate() {
        let g = super::Generator::new(424242);
        for want in [super::Biome::Deadlands, super::Biome::Volcanic] {
            let mut found = None;
            'o: for r in 1..2000 {
                for k in 0..16 {
                    let a = k as f32 / 16.0 * std::f32::consts::TAU;
                    let (x, z) = ((a.cos() * r as f32 * 6.0) as i32, (a.sin() * r as f32 * 6.0) as i32);
                    if g.column(x, z).biome == want {
                        found = Some((x, z));
                        break 'o;
                    }
                }
            }
            let (x, z) = found.expect("biome exists");
            let t = std::time::Instant::now();
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let _ = g.generate(x.div_euclid(16) + dx, z.div_euclid(16) + dz);
                }
            }
            println!("{:?} at {},{}: 9 chunks in {:?}", want, x, z, t.elapsed());
        }
    }
}

#[cfg(test)]
mod holes {
    #[test]
    fn surface_holes() {
        let g = super::Generator::new(424242);
        let (mut open, mut total) = (0, 0);
        for cz in -12..12 {
            for cx in -12..12 {
                let b = g.generate(cx, cz);
                for lz in 0..16 {
                    for lx in 0..16 {
                        let h = g.column(cx * 16 + lx as i32, cz * 16 + lz as i32).height;
                        if h <= super::SEA + 2 {
                            continue;
                        }
                        total += 1;
                        // the surface (and 2 below) carved away = a hole into the ground
                        if (0..3).all(|d| b[super::idx(lx, (h - d) as usize, lz)] == super::AIR) {
                            open += 1;
                        }
                    }
                }
            }
        }
        println!("open surface columns: {} of {} ({:.2}%)", open, total, open as f32 * 100.0 / total as f32);
    }
}

#[cfg(test)]
mod volcano_count {
    #[test]
    fn volcanoes_are_spread_out() {
        let g = super::Generator::new(424242);
        let v = g.volcanoes_near(0, 0, 6000);
        let mut closest = f32::MAX;
        for a in &v {
            for b in &v {
                if (a.x, a.z) != (b.x, b.z) {
                    closest = closest.min((((a.x - b.x).pow(2) + (a.z - b.z).pow(2)) as f32).sqrt());
                }
            }
        }
        println!("volcanoes in 12000x12000: {}, closest pair {:.0} blocks", v.len(), closest);
        assert!(closest > 240.0);
    }
}

#[cfg(test)]
mod xmas_tests {
    use super::*;
    #[test]
    fn santa_village_comes_and_goes() {
        let mut g = Generator::new(424242);
        g.xmas = true;
        let s = g.nearest_santa(0, 0).expect("a Santa's Village near the start");
        assert!((s.x as i64).pow(2) + (s.z as i64).pow(2) >= 260 * 260);
        assert_eq!(g.column(s.x, s.z).biome, Biome::SantaLand);
        let (cx, cz) = (s.x.div_euclid(CW as i32), s.z.div_euclid(CW as i32));
        let b = g.generate(cx, cz);
        assert!(b.iter().any(|&x| x == XMAS_LEAVES), "the big tree");
        let vs = g.villages_near(s.x - 5, s.z - 5, s.x + 5, s.z + 5);
        assert!(vs.iter().any(|v| v.biome == Biome::SantaLand && v.houses.iter().any(|h| h.style == 4)));
        // after the event: no Santa land, and the chunk counts as a leftover to remove
        let mut off = Generator::new(424242);
        off.xmas = false;
        assert_ne!(off.column(s.x, s.z).biome, Biome::SantaLand);
        assert!(off.xmas_leftover(cx, cz, &b));
        assert!(!off.villages_near(s.x - 5, s.z - 5, s.x + 5, s.z + 5).iter().any(|v| v.biome == Biome::SantaLand));
        // an ordinary chunk is never a leftover
        let plain = off.generate(0, 0);
        assert!(!off.xmas_leftover(0, 0, &plain));
    }
}

#[cfg(test)]
mod biome_tests {
    use super::*;

    /// a chunk deep inside the biome
    fn find(g: &Generator, b: Biome) -> Option<(i32, i32)> {
        for r in 1..160 {
            for k in 0..(r * 8) {
                let a = k as f32 / (r * 8) as f32 * std::f32::consts::TAU;
                let (x, z) = ((a.cos() * r as f32 * 32.0) as i32, (a.sin() * r as f32 * 32.0) as i32);
                if [(0, 0), (16, 0), (-16, 0), (0, 16), (0, -16)].iter().all(|(dx, dz)| g.column(x + dx, z + dz).biome == b) {
                    return Some((x.div_euclid(CW as i32), z.div_euclid(CW as i32)));
                }
            }
        }
        None
    }

    #[test]
    fn new_biomes_have_their_blocks() {
        let g = Generator::new(424242);
        let cases: [(Biome, &[u8]); 9] = [
            (Biome::Redwood, &[REDWOOD_LOG]),
            (Biome::PlumGrove, &[PLUM_LEAVES, LEAF_LITTER]),
            (Biome::WillowSwamp, &[WILLOW_LEAVES, MUD]),
            (Biome::LotusWoods, &[PINE_LOG]),
            (Biome::GiantFlowers, &[GIANT_STEM]),
            (Biome::Shrubland, &[PATH, SAND]),
            (Biome::HotSprings, &[SINTER]),
            (Biome::AutumnMarsh, &[RUST_GRASS]),
            (Biome::TropicalBeach, &[SAND]),
        ];
        for (b, blocks) in cases {
            let (cx, cz) = find(&g, b).unwrap_or_else(|| panic!("no {:?} near the start", b));
            // look at a few chunks around it
            let mut found = vec![false; blocks.len()];
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let c = g.generate(cx + dx, cz + dz);
                    for (i, &want) in blocks.iter().enumerate() {
                        found[i] |= c.iter().any(|&x| x == want);
                    }
                }
            }
            assert!(found.iter().all(|f| *f), "{:?} is missing some of {:?}", b, blocks);
        }
    }
}

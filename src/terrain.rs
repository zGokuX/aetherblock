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
}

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
        }
    }

    pub fn column(&self, x: i32, z: i32) -> Column {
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

        // rivers: winding channels cut down to sea level (not through big mountains)
        let rv = self.river.fbm2(wx / 900.0, wz / 900.0, 3).abs();
        let rw = 0.011;
        let mut river = 0.0;
        if cont > -0.12 && rv < rw * 2.5 {
            river = smoothstep(rw * 2.5, rw * 0.6, rv) * (1.0 - smoothstep(0.15, 0.55, mamt));
            let bed = SEA as f32 - 3.0 - smoothstep(rw, 0.0, rv) * 3.0;
            h = h + (bed - h).min(0.0) * river;
        }
        let h = if h > 300.0 { 300.0 + (h - 300.0) * 0.45 } else { h };
        let height = (h as i32).clamp(6, CH as i32 - 24);

        let temp = self.temp.fbm2(xf / 1100.0, zf / 1100.0, 3) * 2.0 - (height - 90).max(0) as f32 * 0.008;
        let hum = self.hum.fbm2(xf / 900.0, zf / 900.0, 3) * 2.0;
        let weird = self.weird.fbm2(xf / 600.0, zf / 600.0, 3) * 2.0;

        let biome = if height < SEA - 4 && river < 0.5 {
            Biome::Ocean
        } else if river > 0.6 && height <= SEA + 1 {
            Biome::River
        } else if height <= SEA + 1 && cont < -0.02 && temp > -0.35 {
            Biome::Beach
        } else if height > 175 {
            Biome::SnowyPeaks
        } else if mamt > 0.35 && height > 105 {
            Biome::Mountains
        } else if weird > 0.5 {
            Biome::CrystalGlade
        } else if temp < -0.32 {
            if hum > 0.0 { Biome::Taiga } else { Biome::Tundra }
        } else if temp > 0.32 && hum < 0.05 {
            Biome::Desert
        } else if hum > 0.15 {
            Biome::Forest
        } else {
            Biome::Plains
        };
        Column { height, biome }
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
        let thick = 0.011 + if y < 40 { 0.007 } else { 0.0 };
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
        if y < 48 {
            let ch = self.cave.n3(xf / 85.0 + 31.0, yf / 34.0, zf / 85.0) + self.cave2.n3(xf / 30.0, yf / 20.0, zf / 30.0 + 7.0) * 0.25;
            let depth_bias = ((48 - y) as f32 / 30.0).min(1.0) * 0.08;
            if ch > 0.40 - depth_bias {
                return true;
            }
        }
        // mega caverns: rare, enormous halls
        if y > 12 && y < 120 && y < surface - 14 {
            let mask = self.detail.n2(xf / 520.0, zf / 520.0 + 900.0);
            if mask > 0.2 {
                let m = self.cave2.n3(xf / 140.0 - 77.0, yf / 55.0, zf / 140.0) + self.cave.n3(xf / 40.0, yf / 25.0, zf / 40.0 + 3.0) * 0.12;
                if m > 0.36 - (mask - 0.2) * 0.35 {
                    return true;
                }
            }
        }
        // ravines: deep narrow canyons following a noise line
        let rv = self.detail.n2(xf / 190.0 + 500.0, zf / 190.0);
        let rmask = self.weird.n2(xf / 400.0, zf / 400.0 - 300.0);
        if rmask > 0.18 && rv.abs() < 0.03 {
            let floor = 14 + (self.detail.n2(xf / 40.0, zf / 40.0) * 6.0) as i32;
            if y >= floor && y <= surface {
                let k = (y - floor) as f32 / ((surface - floor).max(1)) as f32;
                if rv.abs() < 0.03 * (0.25 + 0.75 * k) {
                    return true;
                }
            }
        }
        false
    }

    pub fn generate(&self, cx: i32, cz: i32) -> Vec<u8> {
        let mut b = vec![AIR; CW * CW * CH];
        const M: i32 = 2; // border for water-safety checks
        const RW: usize = CW + 2 * M as usize;
        let mut hgt = vec![0i32; RW * RW];
        let mut bio = vec![Biome::Plains; RW * RW];
        let s = self.seed as u32;
        let bx = cx * CW as i32;
        let bz = cz * CW as i32;
        for z in 0..RW {
            for x in 0..RW {
                let c = self.column(bx + x as i32 - M, bz + z as i32 - M);
                hgt[z * RW + x] = c.height;
                bio[z * RW + x] = c.biome;
            }
        }
        let rh = |lx: i32, lz: i32| hgt[((lz + M) as usize) * RW + (lx + M) as usize];
        let rb = |lx: i32, lz: i32| bio[((lz + M) as usize) * RW + (lx + M) as usize];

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
                    Biome::Tundra => (SNOW_GRASS, DIRT, 4),
                    Biome::CrystalGlade => (CRYSTAL_GRASS, DIRT, 4),
                    Biome::SnowyPeaks => (SNOW, STONE, 1),
                    Biome::Mountains => {
                        if rnd(hash2(wx / 3, wz / 3, s + 8)) < 0.12 { (GRAVEL, STONE, 2) } else { (GRASS, DIRT, 2) }
                    }
                    _ => (GRASS, DIRT, 4),
                };
                // steep slopes become bare rock cliffs
                let cliff = slope >= 4 || (slope >= 3 && h > 100);
                if cliff && top != SAND && top != GRAVEL {
                    let rock = if biome == Biome::Desert { SANDSTONE } else { STONE };
                    top = rock;
                    filler = rock;
                    fill_depth = 1;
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
                        if y == SEA && (biome == Biome::Tundra || (biome == Biome::Taiga && rnd(hash2(wx, wz, s + 9)) < 0.5)) { ICE } else { WATER }
                    } else {
                        AIR
                    };
                    b[i] = blk;
                }
                // carve caves
                let max_y = h.min(CH as i32 - 2);
                for y in 4..=max_y {
                    // keep a solid roof under oceans / next to water
                    if wet_floor != i32::MAX && y >= wet_floor - 3 {
                        break;
                    }
                    if h <= SEA + 1 && y >= h - 4 {
                        break;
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

        // ---- cave decoration: underground biomes paint the cave walls ----
        let surface_cold = |bi: Biome| matches!(bi, Biome::Tundra | Biome::SnowyPeaks | Biome::Taiga);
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
                            3 => {
                                if r < 0.1 {
                                    b[i] = CRYSTAL_SHARD;
                                }
                            }
                            0 => {
                                if r < 0.07 {
                                    b[i] = STALACTITE;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        self.ancient_structures(&mut b, cx, cz);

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
                    (Biome::Taiga, GRASS) | (Biome::Mountains, GRASS) => {
                        if r < 0.16 { TALL_GRASS } else if r < 0.17 { FLOWER_YELLOW } else { AIR }
                    }
                    (Biome::Tundra, SNOW_GRASS) => {
                        if r < 0.03 { DEAD_BUSH } else { AIR }
                    }
                    _ => AIR,
                };
                if plant != AIR {
                    b[above] = plant;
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
                    Biome::CrystalGlade => 0.6,
                    Biome::Desert => 0.12,
                    Biome::Mountains => 0.35,
                    _ => 0.0,
                };
                if rnd(hash2(gx, gz, s + 301)) >= chance || col.height <= SEA || col.height > 148 {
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
        for v in &villages {
            self.stamp_village(&mut b, cx, cz, v);
        }
        b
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
            Biome::Tundra | Biome::Mountains | Biome::Taiga | Biome::SnowyPeaks => {
                // layered pine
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
                                set(b, x + dx, ly, z + dz, PINE_LEAVES, false);
                            }
                        }
                    }
                    layer += 1;
                    ly += 1;
                }
                set(b, x, y + h, z, PINE_LEAVES, false);
                set(b, x, y + h + 1, z, PINE_LEAVES, false);
                set(b, x, y + h + 2, z, PINE_LEAVES, false);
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
            Biome::Plains | Biome::Forest => 0,
            Biome::Taiga | Biome::Tundra => 1,
            Biome::Desert => 2,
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
        out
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
        // ---- well
        let wy = v.y;
        for dz in -2..=2 {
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
        if inside(v.cx, v.cz) {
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
        // light inside
        put(b, x0 + w / 2, y + 4, z0 + d / 2, LANTERN);
        // a barrel or hay bale outside, by the door
        let side = if dout[0] != din[0] { [dout[0], 0, dout[2] + 2] } else { [dout[0] + 2, 0, dout[2]] };
        if r(7) < 0.5 {
            put(b, side[0], y + 1, side[2], if v.biome == Biome::Desert { BARREL } else { HAY });
        }
    }
}

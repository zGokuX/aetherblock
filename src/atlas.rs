// Procedurally painted pixel-art texture atlas (16x16 tiles, 16 tiles per row).
use crate::blocks::t;

pub const TILE: usize = 16;
pub const PER_ROW: usize = 16;
pub const ATLAS: usize = TILE * PER_ROW; // 256

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393)
        ^ (y as u32).wrapping_mul(668265263)
        ^ s.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

type Px = [u8; 4];
type Tile = [[Px; TILE]; TILE];

fn rgb(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32]
}
fn px(c: [f32; 3], a: u8) -> Px {
    [c[0].clamp(0., 255.) as u8, c[1].clamp(0., 255.) as u8, c[2].clamp(0., 255.) as u8, a]
}
fn mul(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}
fn lerp(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

/// noisy fill with a colour, variation amount v
fn noisy(base: u32, v: f32, seed: u32) -> Tile {
    let mut out = [[[0; 4]; TILE]; TILE];
    let c = rgb(base);
    for y in 0..TILE {
        for x in 0..TILE {
            let n = hash(x as i32, y as i32, seed);
            let n2 = hash(x as i32 / 2, y as i32 / 2, seed + 7);
            out[y][x] = px(mul(c, 1.0 - v + (n * 0.6 + n2 * 0.4) * v * 2.0), 255);
        }
    }
    out
}

fn speckle(tile: &mut Tile, col: u32, chance: f32, seed: u32, clusters: bool) {
    let c = rgb(col);
    for y in 0..TILE {
        for x in 0..TILE {
            let n = if clusters {
                hash(x as i32 / 2 + (y as i32 % 3), y as i32 / 2, seed)
            } else {
                hash(x as i32, y as i32, seed)
            };
            if n < chance {
                let k = 0.8 + hash(x as i32, y as i32, seed + 3) * 0.4;
                tile[y][x] = px(mul(c, k), 255);
            }
        }
    }
}

fn ore(base: &Tile, col: u32, seed: u32) -> Tile {
    let mut t = *base;
    let c = rgb(col);
    // a few blobs
    for i in 0..5 {
        let cx = 2 + (hash(i, 0, seed) * 11.0) as i32;
        let cy = 2 + (hash(i, 1, seed) * 11.0) as i32;
        for dy in -1..=1i32 {
            for dx in -1..=1i32 {
                if dx.abs() + dy.abs() == 2 && hash(cx + dx, cy + dy, seed + 9) < 0.6 {
                    continue;
                }
                let x = (cx + dx).clamp(0, 15) as usize;
                let y = (cy + dy).clamp(0, 15) as usize;
                let k = 0.75 + hash(x as i32, y as i32, seed + 2) * 0.5;
                t[y][x] = px(mul(c, k), 255);
            }
        }
    }
    t
}

fn leaves(base: u32, seed: u32, holes: f32) -> Tile {
    let mut t = noisy(base, 0.25, seed);
    let c = rgb(base);
    for y in 0..TILE {
        for x in 0..TILE {
            let n = hash(x as i32, y as i32, seed + 1);
            if n < holes {
                t[y][x] = [0, 0, 0, 0];
            } else if n > 0.85 {
                t[y][x] = px(mul(c, 1.3), 255);
            } else if n < holes + 0.1 {
                t[y][x] = px(mul(c, 0.65), 255);
            }
        }
    }
    t
}

fn log_side(bark: u32, dark: u32, seed: u32) -> Tile {
    let mut t = [[[0; 4]; TILE]; TILE];
    let b = rgb(bark);
    let dk = rgb(dark);
    for x in 0..TILE {
        let stripe = hash(x as i32, 0, seed);
        for y in 0..TILE {
            let n = hash(x as i32, y as i32 / 3, seed + 1);
            let k = 0.85 + n * 0.3;
            let c = if stripe < 0.3 || (n > 0.9) { dk } else { b };
            t[y][x] = px(mul(c, k), 255);
        }
    }
    t
}

fn log_top(outer: u32, inner: u32, seed: u32) -> Tile {
    let mut t = [[[0; 4]; TILE]; TILE];
    let o = rgb(outer);
    let i = rgb(inner);
    for y in 0..TILE {
        for x in 0..TILE {
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let r = (dx * dx + dy * dy).sqrt();
            let edge = x == 0 || y == 0 || x == 15 || y == 15;
            let ring = ((r * 0.9) as i32) % 2 == 0;
            let n = 0.9 + hash(x as i32, y as i32, seed) * 0.2;
            let c = if edge { o } else if ring { mul(i, 0.85) } else { i };
            t[y][x] = px(mul(c, n), 255);
        }
    }
    t
}

fn side_with_top(base: &Tile, top: u32, depth_seed: u32, var: f32) -> Tile {
    let mut t = *base;
    let c = rgb(top);
    for x in 0..TILE {
        let d = 3 + (hash(x as i32, 0, depth_seed) * 3.0) as usize;
        for y in 0..d {
            let k = 1.0 - var + hash(x as i32, y as i32, depth_seed + 1) * var * 2.0;
            t[y][x] = px(mul(c, k), 255);
        }
    }
    t
}

fn bricks(mortar: u32, brick: u32, bw: usize, bh: usize, seed: u32) -> Tile {
    let mut t = [[[0; 4]; TILE]; TILE];
    let m = rgb(mortar);
    let b = rgb(brick);
    for y in 0..TILE {
        let row = y / bh;
        let off = if row % 2 == 0 { 0 } else { bw / 2 };
        for x in 0..TILE {
            let is_m = y % bh == bh - 1 || (x + off) % bw == bw - 1;
            let n = 0.85 + hash(x as i32, y as i32, seed) * 0.3;
            let bn = 0.9 + hash(((x + off) / bw) as i32, row as i32, seed + 5) * 0.2;
            t[y][x] = if is_m { px(mul(m, n), 255) } else { px(mul(b, n * bn), 255) };
        }
    }
    t
}

fn plant(stem: u32, head: Option<u32>, seed: u32) -> Tile {
    let mut t = [[[0u8; 4]; TILE]; TILE];
    let s = rgb(stem);
    // a few blades
    for b in 0..5 {
        let mut x = 3.0 + hash(b, 0, seed) * 10.0;
        let h = 6 + (hash(b, 1, seed) * 9.0) as usize;
        let lean = (hash(b, 2, seed) - 0.5) * 0.5;
        for i in 0..h {
            let y = 15 - i;
            let xi = (x as i32).clamp(0, 15) as usize;
            t[y][xi] = px(mul(s, 0.7 + i as f32 / h as f32 * 0.5), 255);
            x += lean;
        }
    }
    if let Some(hc) = head {
        let c = rgb(hc);
        let cx = 7i32;
        let cy = 5i32;
        // stem
        for y in (cy + 1)..16 {
            t[y as usize][cx as usize] = px(mul(s, 0.9), 255);
        }
        for dy in -2..=2i32 {
            for dx in -2..=2i32 {
                if dx * dx + dy * dy <= 4 {
                    let k = if dx == 0 && dy == 0 { 1.4 } else { 0.85 + hash(dx, dy, seed) * 0.3 };
                    t[(cy + dy) as usize][(cx + dx) as usize] = px(mul(c, k), 255);
                }
            }
        }
    }
    t
}

fn crystal_tile(seed: u32) -> Tile {
    let mut t = [[[0; 4]; TILE]; TILE];
    let a = rgb(0x6ef3ff);
    let b = rgb(0xb070ff);
    for y in 0..TILE {
        for x in 0..TILE {
            let f = ((x as f32 + y as f32 * 0.6) / 22.0).fract();
            let facet = ((x as i32 - y as i32).abs() % 5) as f32 / 5.0;
            let n = hash(x as i32, y as i32, seed);
            let mut c = lerp(a, b, (f + facet * 0.5).fract());
            if n > 0.93 {
                c = [255.0, 255.0, 255.0];
            }
            let edge = x == 0 || y == 0 || x == 15 || y == 15;
            if edge {
                c = mul(c, 0.7);
            }
            t[y][x] = px(c, 230);
        }
    }
    t
}

fn tuft(base: u32, light: u32, seed: u32, needles: bool, sparkle: Option<u32>) -> Tile {
    let mut t = [[[0u8; 4]; TILE]; TILE];
    let b = rgb(base);
    let l = rgb(light);
    // many small leaves scattered inside a rough circle, darker toward the centre
    let n = if needles { 40 } else { 26 };
    for i in 0..n {
        let a = hash(i, 0, seed) * std::f32::consts::TAU;
        let r = hash(i, 1, seed).sqrt() * 6.6;
        let cx = 7.5 + a.cos() * r;
        let cy = 7.5 + a.sin() * r;
        let shade = 0.65 + hash(i, 2, seed) * 0.5 + (r / 6.6) * 0.15;
        let col = lerp(b, l, hash(i, 3, seed) * 0.7);
        if needles {
            let ang = a + 1.2;
            for k in -2..=2 {
                let x = (cx + ang.cos() * k as f32 * 0.8).round() as i32;
                let y = (cy + ang.sin() * k as f32 * 0.8).round() as i32;
                if (0..16).contains(&x) && (0..16).contains(&y) {
                    t[y as usize][x as usize] = px(mul(col, shade), 255);
                }
            }
        } else {
            let rot = hash(i, 4, seed) > 0.5;
            for dy in -1..=1i32 {
                for dx in -2..=2i32 {
                    let (ex, ey) = if rot { (dy, dx) } else { (dx, dy) };
                    if dx.abs() == 2 && dy != 0 {
                        continue;
                    }
                    let x = cx as i32 + ex;
                    let y = cy as i32 + ey;
                    if (0..16).contains(&x) && (0..16).contains(&y) {
                        let k = if dy == -1 { 1.15 } else if dy == 1 { 0.8 } else { 1.0 };
                        t[y as usize][x as usize] = px(mul(col, shade * k), 255);
                    }
                }
            }
        }
    }
    if let Some(sp) = sparkle {
        for y in 0..TILE {
            for x in 0..TILE {
                if t[y][x][3] > 0 && hash(x as i32, y as i32, seed + 9) > 0.9 {
                    t[y][x] = px(rgb(sp), 255);
                }
            }
        }
    }
    t
}

fn dripstone(up: bool, seed: u32) -> Tile {
    let mut t = [[[0u8; 4]; TILE]; TILE];
    let c = rgb(0x8f8176);
    for y in 0..TILE {
        let k = if up { 15 - y } else { y } as f32; // 0 at base
        let w = (6.5 * (1.0 - k / 16.0)).max(0.6);
        for x in 0..TILE {
            let d = (x as f32 - 7.5).abs();
            if d < w {
                let ring = if (y / 3) % 2 == 0 { 1.0 } else { 0.88 };
                let sh = 0.75 + (1.0 - d / w) * 0.35;
                t[y][x] = px(mul(c, sh * ring * (0.92 + hash(x as i32, y as i32, seed) * 0.16)), 255);
            }
        }
    }
    t
}

pub fn build() -> (Vec<u8>, Vec<u8>) {
    let mut tiles: Vec<Tile> = vec![[[[0; 4]; TILE]; TILE]; t::NUM_TILES];

    let dirt = {
        let mut d = noisy(0x7a5534, 0.18, 11);
        speckle(&mut d, 0x5e3f25, 0.12, 12, false);
        speckle(&mut d, 0x9a7650, 0.06, 13, false);
        d
    };
    let stone = {
        let mut s = noisy(0x7f7f86, 0.12, 21);
        speckle(&mut s, 0x6a6a72, 0.18, 22, true);
        speckle(&mut s, 0x9496a0, 0.06, 23, false);
        s
    };
    let grass_top = {
        let mut g = noisy(0x4f9036, 0.2, 31);
        speckle(&mut g, 0x3f7d2c, 0.16, 32, false);
        speckle(&mut g, 0x79b04c, 0.1, 33, false);
        speckle(&mut g, 0x8a9442, 0.04, 35, false); // a few dry blades
        // short blade strokes: a dark root with a light tip
        for k in 0..22 {
            let x = (hash(k, 0, 36) * 16.0) as usize % TILE;
            let y = (hash(k, 1, 36) * 15.0) as usize % (TILE - 1);
            g[y][x] = px(rgb(0x8cc05a), 255);
            g[y + 1][x] = px(rgb(0x356a26), 255);
        }
        g
    };
    tiles[t::GRASS_TOP as usize] = grass_top;
    tiles[t::GRASS_SIDE as usize] = side_with_top(&dirt, 0x4f9036, 34, 0.15);
    tiles[t::DIRT as usize] = dirt;
    tiles[t::STONE as usize] = stone;
    tiles[t::SAND as usize] = {
        let mut s = noisy(0xe3d39b, 0.08, 41);
        speckle(&mut s, 0xcbb97f, 0.12, 42, false);
        s
    };
    tiles[t::WATER as usize] = {
        let mut w = noisy(0x2f6fd0, 0.1, 51);
        for y in 0..TILE {
            for x in 0..TILE {
                let wave = ((x as f32 * 0.8 + (y as f32 * 0.5).sin() * 2.0).sin() * 0.5 + 0.5) * 0.15;
                let c = mul(rgb(0x3a7ae0), 0.9 + wave);
                w[y][x] = px(c, 200);
            }
        }
        w
    };
    tiles[t::OAK_LOG as usize] = log_side(0x6b4a2b, 0x4c331c, 61);
    tiles[t::LOG_TOP as usize] = log_top(0x5a3d22, 0xb8925a, 62);
    tiles[t::OAK_LEAVES as usize] = leaves(0x3f8f2a, 71, 0.08);
    tiles[t::SNOW as usize] = noisy(0xf2f6fb, 0.04, 81);
    tiles[t::SNOW_SIDE as usize] = side_with_top(&tiles[t::DIRT as usize], 0xf2f6fb, 82, 0.04);
    tiles[t::PLANKS as usize] = {
        let mut p = bricks(0x7a5632, 0xb68952, 16, 4, 91);
        for y in 0..TILE {
            for x in 0..TILE {
                if hash(x as i32, y as i32, 92) < 0.08 {
                    p[y][x] = px(rgb(0x9a7244), 255);
                }
            }
        }
        p
    };
    tiles[t::COBBLE as usize] = {
        let mut c = noisy(0x76767c, 0.15, 101);
        // rounded stones
        for y in 0..TILE {
            for x in 0..TILE {
                let cell_x = (x as f32 / 5.0 + hash(y as i32 / 5, 0, 102) * 0.7) as i32;
                let cell_y = (y as f32 / 5.0 + hash(x as i32 / 5, 1, 103) * 0.7) as i32;
                let k = 0.75 + hash(cell_x, cell_y, 104) * 0.45;
                let edge = (x as f32 / 5.0 + hash(y as i32 / 5, 0, 102) * 0.7).fract() < 0.18
                    || (y as f32 / 5.0 + hash(x as i32 / 5, 1, 103) * 0.7).fract() < 0.18;
                let base = rgb(0x8a8a90);
                c[y][x] = px(mul(base, if edge { 0.55 } else { k }), 255);
            }
        }
        c
    };
    tiles[t::GLASS as usize] = {
        let mut g = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                let edge = x == 0 || y == 0 || x == 15 || y == 15;
                let shine = (x + y == 5 || x + y == 6 || x + y == 9) && x > 1 && y > 1;
                g[y][x] = if edge {
                    [200, 225, 235, 255]
                } else if shine {
                    [235, 250, 255, 150]
                } else {
                    [190, 220, 235, 40]
                };
            }
        }
        g
    };
    tiles[t::COAL_ORE as usize] = ore(&stone, 0x262628, 111);
    tiles[t::IRON_ORE as usize] = ore(&stone, 0xd8a77f, 112);
    tiles[t::GOLD_ORE as usize] = ore(&stone, 0xf5d142, 113);
    tiles[t::AETHER_ORE as usize] = ore(&stone, 0x5ef0ff, 114);
    tiles[t::BEDROCK as usize] = {
        let mut b = noisy(0x3a3a3e, 0.35, 121);
        speckle(&mut b, 0x18181a, 0.3, 122, true);
        b
    };
    tiles[t::BIRCH_LOG as usize] = {
        let mut b = noisy(0xe8e4d8, 0.05, 131);
        for i in 0..7 {
            let y = (hash(i, 0, 132) * 15.0) as usize;
            let x0 = (hash(i, 1, 132) * 12.0) as usize;
            let len = 2 + (hash(i, 2, 132) * 4.0) as usize;
            for x in x0..(x0 + len).min(16) {
                b[y][x] = px(rgb(0x2e2a26), 255);
            }
        }
        b
    };
    tiles[t::BIRCH_TOP as usize] = log_top(0xdcd8cc, 0xc9b28a, 133);
    tiles[t::BIRCH_LEAVES as usize] = leaves(0x7fb84a, 141, 0.09);
    tiles[t::PINE_LEAVES as usize] = leaves(0x2c5e3a, 151, 0.06);
    tiles[t::PINE_LOG as usize] = log_side(0x4a3220, 0x33221a, 152);
    tiles[t::CACTUS_SIDE as usize] = {
        let mut c = noisy(0x4f8a35, 0.1, 161);
        for y in 0..TILE {
            for x in [0usize, 4, 8, 12] {
                c[y][x] = px(rgb(0x3a6a26), 255);
            }
            if y % 4 == 1 {
                c[y][2] = [230, 230, 200, 255];
                c[y][10] = [230, 230, 200, 255];
            }
        }
        c
    };
    tiles[t::CACTUS_TOP as usize] = {
        let mut c = noisy(0x5c9a40, 0.1, 162);
        for i in 0..TILE {
            c[0][i] = px(rgb(0x3a6a26), 255);
            c[15][i] = px(rgb(0x3a6a26), 255);
            c[i][0] = px(rgb(0x3a6a26), 255);
            c[i][15] = px(rgb(0x3a6a26), 255);
        }
        c
    };
    tiles[t::TALL_GRASS as usize] = plant(0x5fae3a, None, 171);
    tiles[t::FLOWER_RED as usize] = plant(0x4a9330, Some(0xff4a2e), 172);
    tiles[t::FLOWER_YELLOW as usize] = plant(0x4a9330, Some(0xffd23a), 173);
    tiles[t::DEAD_BUSH as usize] = plant(0x8a6a3a, None, 174);
    tiles[t::GLOW_SHROOM as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for (cx, cy, r, stem) in [(5i32, 8i32, 3i32, 7i32), (11, 10, 2, 5)] {
            for y in cy..(cy + stem).min(16) {
                m[y as usize][cx as usize] = [210, 230, 220, 255];
            }
            for dy in -r..=0 {
                for dx in -r..=r {
                    if dx * dx + dy * dy * 2 <= r * r + 1 {
                        let x = (cx + dx).clamp(0, 15) as usize;
                        let y = (cy + dy).clamp(0, 15) as usize;
                        let dot = hash(x as i32, y as i32, 175) > 0.75;
                        m[y][x] = if dot { [230, 255, 250, 255] } else { [60, 230, 200, 255] };
                    }
                }
            }
        }
        m
    };
    tiles[t::CRYSTAL_GRASS_TOP as usize] = {
        let mut g = noisy(0x7a4fc8, 0.18, 181);
        speckle(&mut g, 0x5ce6ff, 0.05, 182, false);
        speckle(&mut g, 0x9d6ee8, 0.12, 183, false);
        g
    };
    tiles[t::CRYSTAL_GRASS_SIDE as usize] = side_with_top(&tiles[t::DIRT as usize], 0x7a4fc8, 184, 0.15);
    tiles[t::CRYSTAL as usize] = crystal_tile(191);
    tiles[t::LANTERN as usize] = {
        let mut l = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                let frame = x < 2 || x > 13 || y < 2 || y > 13 || x == 7 || x == 8;
                let n = hash(x as i32, y as i32, 201);
                l[y][x] = if frame {
                    px(mul(rgb(0x3b2e24), 0.9 + n * 0.2), 255)
                } else {
                    let dx = x as f32 - 7.5;
                    let dy = y as f32 - 7.5;
                    let g = 1.0 - (dx * dx + dy * dy).sqrt() / 10.0;
                    px(lerp(rgb(0xff9a2e), rgb(0xfff0b0), g.max(0.0)), 255)
                };
            }
        }
        l
    };
    tiles[t::LANTERN_TOP as usize] = {
        let mut l = tiles[t::LANTERN as usize];
        for y in 0..TILE {
            l[y][7] = l[y][6];
            l[y][8] = l[y][9];
        }
        l
    };
    tiles[t::BRICKS as usize] = bricks(0xb0a898, 0x9c4a36, 8, 4, 211);
    tiles[t::SANDSTONE as usize] = {
        let mut s = noisy(0xd8c48a, 0.06, 221);
        for x in 0..TILE {
            s[3][x] = px(rgb(0xc0ab72), 255);
            s[11][x] = px(rgb(0xc0ab72), 255);
        }
        s
    };
    tiles[t::SANDSTONE_TOP as usize] = noisy(0xdccb92, 0.06, 222);
    tiles[t::ICE as usize] = {
        let mut i = noisy(0x9ccbf5, 0.06, 231);
        for y in 0..TILE {
            for x in 0..TILE {
                let a = if (x as i32 - y as i32 * 2).rem_euclid(11) == 0 { 255 } else { 200 };
                i[y][x][3] = a;
            }
        }
        i
    };
    tiles[t::GRAVEL as usize] = {
        let mut g = noisy(0x837b76, 0.2, 241);
        speckle(&mut g, 0x5d5753, 0.25, 242, true);
        speckle(&mut g, 0xa69e98, 0.15, 243, true);
        g
    };
    tiles[t::AETHER_LOG as usize] = {
        // dusky silver-violet bark with a few faint pale streaks
        let mut l = log_side(0x7a7280, 0x4e4858, 251);
        for y in 0..TILE {
            if hash(0, y as i32, 252) < 0.15 {
                let x = (hash(1, y as i32, 252) * 15.0) as usize;
                l[y][x] = px(rgb(0x8a8898), 255);
            }
        }
        l
    };
    tiles[t::AETHER_LOG_TOP as usize] = log_top(0x4e4858, 0x9a90a6, 253);
    tiles[t::AETHER_LEAVES as usize] = {
        // soft sage-teal foliage with a silvery sheen, not glowing
        let mut l = leaves(0x5a8a84, 261, 0.1);
        speckle(&mut l, 0x9fbdb6, 0.04, 262, false);
        speckle(&mut l, 0x3e6662, 0.08, 263, true);
        l
    };
    tiles[t::MOSSY_STONE as usize] = {
        let mut s = stone;
        speckle(&mut s, 0x4f8a3a, 0.3, 271, true);
        s
    };
    tiles[t::PARTICLE_SPARK as usize] = {
        let mut p = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                let dx = x as f32 - 7.5;
                let dy = y as f32 - 7.5;
                let a = (1.0 - (dx * dx + dy * dy).sqrt() / 8.0).max(0.0);
                p[y][x] = [255, 255, 255, (a * a * 255.0) as u8];
            }
        }
        p
    };

    tiles[t::OAK_TUFT as usize] = tuft(0x3a8a26, 0x7cc84d, 301, false, None);
    tiles[t::BIRCH_TUFT as usize] = tuft(0x6aa83a, 0xb8e070, 302, false, None);
    tiles[t::PINE_TUFT as usize] = tuft(0x22502f, 0x3f7a4a, 303, true, None);
    tiles[t::AETHER_TUFT as usize] = tuft(0x4f8a84, 0x8fb8b0, 304, false, Some(0xd8ece6));
    tiles[t::TORCH as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for y in 6..16 {
            for x in 7..9 {
                m[y][x] = px(mul(rgb(0x7a5530), 0.85 + hash(x as i32, y as i32, 311) * 0.3), 255);
            }
        }
        for y in 2..7usize {
            for x in 6..10usize {
                let dx = x as f32 - 7.5;
                let dy = y as f32 - 4.5;
                if dx * dx * 1.6 + dy * dy < 5.5 {
                    let hot = 1.0 - (dx * dx + dy * dy) / 6.0;
                    m[y][x] = px(lerp(rgb(0xff6a1a), rgb(0xfff2a0), hot.max(0.0)), 255);
                }
            }
        }
        m
    };
    tiles[t::LAVA as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                let n = hash(x as i32 / 2, y as i32 / 2, 321) * 0.6 + hash(x as i32, y as i32, 322) * 0.4;
                let c = if n > 0.72 { lerp(rgb(0xffb030), rgb(0xfff090), (n - 0.72) * 3.0) } else { lerp(rgb(0xa02008), rgb(0xff5a10), n / 0.72) };
                m[y][x] = px(c, 255);
            }
        }
        m
    };
    tiles[t::STALACTITE as usize] = dripstone(false, 331);
    tiles[t::STALAGMITE as usize] = dripstone(true, 332);
    tiles[t::MOSS as usize] = {
        let mut g = noisy(0x4d7a2e, 0.22, 341);
        speckle(&mut g, 0x6a9a3a, 0.2, 342, true);
        speckle(&mut g, 0x355a20, 0.15, 343, false);
        g
    };
    tiles[t::GLOW_VINES as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for v in 0..4 {
            let mut x = 2.0 + v as f32 * 3.7;
            let len = 10 + (hash(v, 0, 351) * 6.0) as usize;
            for y in 0..len.min(16) {
                x += (hash(v, y as i32, 352) - 0.5) * 0.9;
                let xi = (x as i32).clamp(0, 15) as usize;
                m[y][xi] = px(rgb(0x2e7a4a), 255);
                if hash(v, y as i32, 353) > 0.7 {
                    let bx = (xi + 1).min(15);
                    m[y][bx] = px(rgb(0x7affd8), 255);
                }
            }
        }
        m
    };
    tiles[t::CALCITE as usize] = {
        let mut c = noisy(0xdcdad3, 0.06, 361);
        speckle(&mut c, 0xc4c1b8, 0.15, 362, true);
        c
    };
    tiles[t::CRYSTAL_SHARD as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for (cx, h, w) in [(7.5f32, 14i32, 2.6f32), (4.0, 9, 1.8), (11.5, 10, 1.9)] {
            for y in 0..h {
                let yy = 15 - y;
                let ww = w * (1.0 - y as f32 / h as f32 * 0.8);
                for x in 0..16 {
                    let d = (x as f32 - cx).abs();
                    if d < ww {
                        let k = if (x as f32) < cx { 0.8 } else { 1.15 };
                        let c = lerp(rgb(0x9a6cff), rgb(0x9ff6ff), y as f32 / h as f32);
                        m[yy as usize][x] = px(mul(c, k), 255);
                    }
                }
            }
        }
        m
    };
    tiles[t::DEEPSLATE as usize] = {
        let mut d = noisy(0x4a4a52, 0.12, 371);
        for y in 0..TILE {
            for x in 0..TILE {
                if hash(x as i32, y as i32 / 2, 372) > 0.82 {
                    d[y][x] = px(rgb(0x37373e), 255);
                }
            }
        }
        d
    };
    tiles[t::DEEPSLATE_TOP as usize] = {
        let mut d = noisy(0x4d4d55, 0.1, 373);
        speckle(&mut d, 0x3a3a42, 0.2, 374, true);
        d
    };

    tiles[t::OBSIDIAN as usize] = {
        let mut o = noisy(0x1a1226, 0.25, 381);
        speckle(&mut o, 0x3b2a5a, 0.12, 382, true);
        speckle(&mut o, 0x6a4fa0, 0.03, 383, false);
        o
    };

    tiles[t::SKIN as usize] = {
        let mut k = noisy(0xd9a37e, 0.05, 391);
        for x in 0..TILE {
            k[15][x] = px(rgb(0xc48d6a), 255);
        }
        k
    };
    tiles[t::SLEEVE as usize] = {
        // teal adventurer tunic with a trim
        let mut c = noisy(0x2f6f86, 0.1, 392);
        for x in 0..TILE {
            c[0][x] = px(rgb(0xd8b45a), 255);
            c[1][x] = px(rgb(0xb8943a), 255);
            if x % 4 == 0 {
                for y in 2..TILE {
                    let p = c[y][x];
                    c[y][x] = [(p[0] as f32 * 0.85) as u8, (p[1] as f32 * 0.85) as u8, (p[2] as f32 * 0.85) as u8, 255];
                }
            }
        }
        c
    };

    tiles[t::DRIPSTONE as usize] = {
        let mut d = noisy(0x8a6f58, 0.1, 401);
        for y in 0..TILE {
            let band = ((y as f32 * 0.9 + hash(0, y as i32 / 3, 402) * 2.0).sin() * 0.5 + 0.5) * 0.25;
            for x in 0..TILE {
                let p = d[y][x];
                let k = 0.85 + band;
                d[y][x] = [(p[0] as f32 * k) as u8, (p[1] as f32 * k) as u8, (p[2] as f32 * k) as u8, 255];
            }
        }
        speckle(&mut d, 0xa88a6c, 0.08, 403, false);
        d
    };
    tiles[t::BASALT as usize] = {
        let mut b = noisy(0x3c3a40, 0.14, 411);
        for y in 0..TILE {
            for x in [0usize, 5, 10, 15] {
                b[y][x] = px(rgb(0x27262b), 255);
            }
        }
        b
    };
    tiles[t::BASALT_TOP as usize] = {
        let mut b = noisy(0x45434a, 0.12, 412);
        for y in 0..TILE {
            for x in 0..TILE {
                let dx = (x as f32 - 7.5).abs();
                let dy = (y as f32 - 7.5).abs();
                if (dx + dy * 0.6 - 6.0).abs() < 0.7 {
                    b[y][x] = px(rgb(0x2a292e), 255);
                }
            }
        }
        b
    };
    tiles[t::MAGMA as usize] = {
        let mut m = noisy(0x4a1d12, 0.2, 421);
        for y in 0..TILE {
            for x in 0..TILE {
                let n = hash(x as i32 / 3 + y as i32 % 2, y as i32 / 3, 422);
                let crack = ((x as i32 * 3 + y as i32 * 5 + (n * 6.0) as i32) % 7) == 0;
                if crack || n > 0.86 {
                    let hot = hash(x as i32, y as i32, 423);
                    m[y][x] = px(lerp(rgb(0xff5a10), rgb(0xffd060), hot), 255);
                }
            }
        }
        m
    };
    tiles[t::AMETHYST as usize] = {
        let mut a = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                let f = ((x as f32 * 0.7 - y as f32 * 0.4).sin() * 0.5 + 0.5) * 0.35;
                let n = hash(x as i32 / 2, y as i32 / 2, 431);
                let mut c = lerp(rgb(0x5b2f9a), rgb(0xb98cf0), f + n * 0.4);
                if hash(x as i32, y as i32, 432) > 0.94 {
                    c = rgb(0xf0e0ff);
                }
                a[y][x] = px(c, 255);
            }
        }
        a
    };
    let ancient = |seed: u32, moss: bool| {
        let mut b = bricks(0x4f4b45, 0x8d8674, 8, 5, seed);
        // cracks
        for i in 0..4 {
            let mut x = (hash(i, 0, seed + 1) * 15.0) as i32;
            let mut y = (hash(i, 1, seed + 1) * 15.0) as i32;
            for _ in 0..5 {
                if (0..16).contains(&x) && (0..16).contains(&y) {
                    b[y as usize][x as usize] = px(rgb(0x3a3732), 255);
                }
                x += if hash(x, y, seed + 2) > 0.5 { 1 } else { -1 };
                y += 1;
            }
        }
        if moss {
            speckle(&mut b, 0x4f7a32, 0.28, seed + 3, true);
            speckle(&mut b, 0x6a9a42, 0.08, seed + 4, false);
        }
        b
    };
    tiles[t::ANCIENT_BRICKS as usize] = ancient(441, false);
    tiles[t::MOSSY_BRICKS as usize] = ancient(442, true);
    tiles[t::PILLAR as usize] = {
        let mut p = noisy(0x9a9482, 0.06, 451);
        for y in 0..TILE {
            for x in [2usize, 6, 9, 13] {
                p[y][x] = px(rgb(0x6e695c), 255);
            }
            if y < 2 || y > 13 {
                for x in 0..TILE {
                    p[y][x] = px(rgb(0xb0aa96), 255);
                }
            }
        }
        // carved glyph band
        for x in 3..13usize {
            if hash(x as i32, 7, 452) > 0.45 {
                p[7][x] = px(rgb(0x3fa8b8), 255);
            }
        }
        p
    };
    tiles[t::PILLAR_TOP as usize] = {
        let mut p = noisy(0xa39d8a, 0.05, 453);
        for i in 0..TILE {
            p[0][i] = px(rgb(0x6e695c), 255);
            p[15][i] = px(rgb(0x6e695c), 255);
            p[i][0] = px(rgb(0x6e695c), 255);
            p[i][15] = px(rgb(0x6e695c), 255);
        }
        p
    };
    tiles[t::URN as usize] = {
        let mut u = noisy(0x9c5a32, 0.12, 461);
        for y in 0..TILE {
            if y % 5 == 2 {
                for x in 0..TILE {
                    u[y][x] = px(rgb(0xd8b45a), 255);
                }
            }
        }
        u
    };
    tiles[t::CHEST_SIDE as usize] = {
        let mut c = bricks(0x4a3220, 0x7a5532, 16, 4, 471);
        for y in 0..TILE {
            c[y][0] = px(rgb(0xc9a23a), 255);
            c[y][15] = px(rgb(0xc9a23a), 255);
        }
        for x in 0..TILE {
            c[0][x] = px(rgb(0xc9a23a), 255);
            c[15][x] = px(rgb(0xc9a23a), 255);
            c[6][x] = px(rgb(0x2a1c12), 255);
        }
        for y in 5..9usize {
            for x in 7..9usize {
                c[y][x] = px(rgb(0xf0d060), 255);
            }
        }
        c
    };
    tiles[t::CHEST_TOP as usize] = {
        let mut c = bricks(0x4a3220, 0x7a5532, 16, 4, 472);
        for i in 0..TILE {
            c[0][i] = px(rgb(0xc9a23a), 255);
            c[15][i] = px(rgb(0xc9a23a), 255);
            c[i][0] = px(rgb(0xc9a23a), 255);
            c[i][15] = px(rgb(0xc9a23a), 255);
        }
        c
    };
    tiles[t::GILDED as usize] = {
        let mut g = noisy(0xd9a92e, 0.1, 481);
        speckle(&mut g, 0xffe37a, 0.12, 482, false);
        speckle(&mut g, 0x9c6e18, 0.1, 483, true);
        g
    };
    tiles[t::HAIR as usize] = {
        let mut h = noisy(0x4a2f1e, 0.15, 491);
        // skin on the lower half of the sides (cheeks/neck)
        for y in 9..TILE {
            for x in 0..TILE {
                h[y][x] = px(mul(rgb(0xd9a37e), 0.95 + hash(x as i32, y as i32, 492) * 0.1), 255);
            }
        }
        h
    };
    tiles[t::FACE as usize] = {
        let mut f = noisy(0xd9a37e, 0.04, 493);
        for y in 0..4 {
            for x in 0..TILE {
                f[y][x] = px(mul(rgb(0x4a2f1e), 0.9 + hash(x as i32, y as i32, 494) * 0.2), 255);
            }
        }
        for (x, y) in [(3, 7), (4, 7), (11, 7), (12, 7)] {
            f[y][x] = [255, 255, 255, 255];
        }
        for (x, y) in [(4, 7), (11, 7)] {
            f[y][x] = px(rgb(0x2a6fb0), 255);
        }
        for x in 6..10 {
            f[11][x] = px(rgb(0x9a5a48), 255);
        }
        f
    };
    tiles[t::ROOF as usize] = {
        // overlapping clay tiles: rows of rounded shingles
        let mut r = noisy(0xa5452f, 0.08, 601);
        for y in 0..TILE {
            for x in 0..TILE {
                let row = y / 4;
                let off = if row % 2 == 0 { 0 } else { 2 };
                let lx = (x + off) % 4;
                let ly = y % 4;
                let mut k = 1.0 - ly as f32 * 0.07;
                if ly == 3 {
                    k = 0.55;
                }
                if lx == 3 {
                    k *= 0.72;
                }
                if ly == 0 && lx == 1 {
                    k = 1.15;
                }
                let base = lerp(rgb(0xb24c32), rgb(0x8c3a26), hash((x + off) as i32 / 4, row as i32, 602));
                r[y][x] = px(mul(base, k * (0.94 + hash(x as i32, y as i32, 603) * 0.12)), 255);
            }
        }
        r
    };
    tiles[t::SLATE as usize] = {
        // blue-grey slate shingles, staggered rows
        let mut r = noisy(0x4f5a6a, 0.06, 641);
        for y in 0..TILE {
            for x in 0..TILE {
                let row = y / 4;
                let off = if row % 2 == 0 { 0 } else { 3 };
                let lx = (x + off) % 6;
                let ly = y % 4;
                let mut k = 1.05 - ly as f32 * 0.06;
                if ly == 3 {
                    k = 0.58;
                }
                if lx == 5 {
                    k *= 0.75;
                }
                if ly == 0 {
                    k *= 1.08;
                }
                let base = lerp(rgb(0x55657a), rgb(0x3e4a5c), hash((x + off) as i32 / 6, row as i32, 642));
                r[y][x] = px(mul(base, k * (0.95 + hash(x as i32, y as i32, 643) * 0.1)), 255);
            }
        }
        r
    };
    tiles[t::CHIMNEY as usize] = {
        // rough fieldstone with light mortar, darkened by soot towards the top
        let mut r = noisy(0x8a8478, 0.05, 651);
        for y in 0..TILE {
            for x in 0..TILE {
                let row = y / 4;
                let off = [0usize, 3, 1, 4][row % 4];
                let lx = (x + off) % 6;
                let ly = y % 4;
                let mortar = ly == 3 || lx == 5;
                let stone = lerp(rgb(0x938c80), rgb(0x6c675f), hash((x + off) as i32 / 6, row as i32, 652));
                let c = if mortar { rgb(0xb4ad9e) } else { mul(stone, 0.92 + hash(x as i32, y as i32, 653) * 0.16 + if ly == 0 { 0.08 } else { 0.0 }) };
                let soot = (1.0 - y as f32 / TILE as f32) * 0.18;
                r[y][x] = px(mul(c, 1.0 - soot), 255);
            }
        }
        r
    };
    tiles[t::THATCH as usize] = {
        let mut th = noisy(0xc9a95a, 0.1, 611);
        for y in 0..TILE {
            for x in 0..TILE {
                let streak = hash(x as i32, y as i32 / 5, 612);
                let k = 0.8 + streak * 0.35 - if y % 5 == 4 { 0.25 } else { 0.0 };
                th[y][x] = px(mul(lerp(rgb(0xd6b765), rgb(0xa8853f), hash(x as i32, 0, 613)), k), 255);
            }
        }
        th
    };
    tiles[t::PLASTER as usize] = {
        let mut p = noisy(0xe9e0cc, 0.04, 621);
        speckle(&mut p, 0xd8cdb4, 0.12, 622, true);
        p
    };
    tiles[t::DARK_PLANKS as usize] = bricks(0x3e2a1a, 0x6a4a2c, 16, 4, 631);
    tiles[t::WOOL as usize] = {
        let mut w = noisy(0xb33a3a, 0.06, 641);
        for y in 0..TILE {
            for x in 0..TILE {
                if (x + y) % 8 == 0 || (x as i32 - y as i32).rem_euclid(8) == 0 {
                    w[y][x] = px(rgb(0xd9b25a), 255); // quilt stitching
                }
            }
        }
        w
    };
    tiles[t::SHEET as usize] = noisy(0xeeeae0, 0.03, 651);
    tiles[t::BARREL_SIDE as usize] = {
        let mut b = bricks(0x4a3220, 0x8a6038, 4, 16, 661);
        for x in 0..TILE {
            for y in [2usize, 3, 12, 13] {
                b[y][x] = px(rgb(0x55555c), 255);
            }
        }
        b
    };
    tiles[t::BARREL_TOP as usize] = {
        let mut b = noisy(0x8a6038, 0.08, 671);
        for y in 0..TILE {
            for x in 0..TILE {
                let d = ((x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2)).sqrt();
                if d > 6.8 {
                    b[y][x] = px(rgb(0x55555c), 255);
                } else if (d * 1.4) as i32 % 3 == 0 {
                    b[y][x] = px(rgb(0x6e4c2c), 255);
                }
            }
        }
        b
    };
    tiles[t::BOOKSHELF as usize] = {
        let mut b = noisy(0x6a4a2c, 0.05, 681);
        let cols = [0x8e2f2f, 0x2f5a8e, 0x3d7a3a, 0xc9a23a, 0x6a3f8e, 0x8a5a2a];
        for y in 0..TILE {
            for x in 0..TILE {
                let shelf = y == 0 || y == 7 || y == 8 || y == 15;
                if !shelf && x > 0 && x < 15 {
                    let book = (x as i32 + if y < 8 { 0 } else { 7 }) / 2;
                    let c = cols[(hash(book, (y / 8) as i32, 682) * 6.0) as usize % 6];
                    let top = if y < 8 { 1 + (hash(book, 0, 683) * 2.0) as usize } else { 9 + (hash(book, 1, 683) * 2.0) as usize };
                    if y >= top {
                        b[y][x] = px(mul(rgb(c), if x % 2 == 0 { 0.85 } else { 1.0 }), 255);
                    } else {
                        b[y][x] = px(rgb(0x2a1c12), 255);
                    }
                }
            }
        }
        b
    };
    tiles[t::POT as usize] = {
        let mut p = noisy(0xb5643c, 0.06, 691);
        for x in 0..TILE {
            p[0][x] = px(rgb(0xd07a4c), 255);
            p[1][x] = px(rgb(0xd07a4c), 255);
            p[2][x] = px(rgb(0x8a4a2c), 255);
        }
        p
    };
    tiles[t::HAY_SIDE as usize] = {
        let mut h = noisy(0xc9ad4e, 0.12, 701);
        for y in 0..TILE {
            for x in 0..TILE {
                if hash(x as i32, y as i32 / 3, 702) < 0.25 {
                    h[y][x] = px(rgb(0xa88a34), 255);
                }
                if y == 4 || y == 11 {
                    h[y][x] = px(rgb(0x7a5a2a), 255);
                }
            }
        }
        h
    };
    tiles[t::HAY_TOP as usize] = {
        let mut h = noisy(0xc9ad4e, 0.12, 711);
        speckle(&mut h, 0xa88a34, 0.3, 712, false);
        for i in 0..TILE {
            h[4][i] = px(rgb(0x7a5a2a), 255);
            h[11][i] = px(rgb(0x7a5a2a), 255);
        }
        h
    };
    tiles[t::WHEAT as usize] = {
        let mut w = [[[0u8; 4]; TILE]; TILE];
        for k in 0..5 {
            let x = 1 + k * 3;
            let top = 2 + (hash(k as i32, 0, 721) * 4.0) as usize;
            for y in top..TILE {
                w[y][x] = px(lerp(rgb(0xd9b84a), rgb(0x8aa040), (y - top) as f32 / 14.0), 255);
            }
            for y in top..(top + 5).min(TILE) {
                for dx in [x.saturating_sub(1), x + 1] {
                    if dx < TILE && (y + dx) % 2 == 0 {
                        w[y][dx] = px(rgb(0xe6c45a), 255);
                    }
                }
            }
        }
        w
    };
    tiles[t::FARMLAND as usize] = {
        let mut f = noisy(0x5a3c24, 0.1, 731);
        for y in 0..TILE {
            if y % 4 == 0 {
                for x in 0..TILE {
                    f[y][x] = px(rgb(0x3e2818), 255);
                }
            }
        }
        f
    };
    tiles[t::PATH_TOP as usize] = {
        let mut p = noisy(0x9a7a50, 0.12, 741);
        speckle(&mut p, 0x7a6040, 0.2, 742, true);
        speckle(&mut p, 0xb8a080, 0.08, 743, false);
        p
    };
    // ---- volcanic lands
    tiles[t::ASH as usize] = {
        let mut a = noisy(0x8a8682, 0.1, 701);
        speckle(&mut a, 0x6f6b68, 0.18, 702, false);
        speckle(&mut a, 0xa8a39d, 0.1, 703, false);
        speckle(&mut a, 0x3a3634, 0.03, 704, false); // cinders
        a
    };
    tiles[t::SCORIA as usize] = {
        // porous reddish-black volcanic rock
        let mut r = noisy(0x4a2f2a, 0.16, 711);
        speckle(&mut r, 0x6b3a2c, 0.16, 712, true);
        for y in 0..TILE {
            for x in 0..TILE {
                if hash(x as i32, y as i32, 713) < 0.12 {
                    r[y][x] = px(rgb(0x1e1514), 255); // pores
                }
            }
        }
        r
    };
    tiles[t::CHARRED as usize] = {
        let mut c = log_side(0x2a2420, 0x141110, 721);
        for y in 0..TILE {
            for x in 0..TILE {
                // glowing cracks in the burnt bark here and there
                if hash(x as i32, y as i32 / 2, 722) > 0.965 {
                    c[y][x] = px(rgb(0xc8501e), 255);
                }
            }
        }
        c
    };
    tiles[t::CHARRED_TOP as usize] = log_top(0x1a1614, 0x3a2e26, 723);
    tiles[t::SULFUR as usize] = {
        let mut s2 = noisy(0xd8c23a, 0.14, 731);
        speckle(&mut s2, 0xf0e070, 0.14, 732, true);
        speckle(&mut s2, 0x9a8a26, 0.1, 733, false);
        s2
    };
    // ---- dead lands
    let dead_dirt = {
        let mut d = noisy(0x6e5a48, 0.16, 741);
        speckle(&mut d, 0x55463a, 0.14, 742, false);
        d
    };
    tiles[t::DEAD_GRASS_TOP as usize] = {
        let mut g = noisy(0x6e6956, 0.16, 751);
        speckle(&mut g, 0x57523f, 0.16, 752, false);
        speckle(&mut g, 0x8a8468, 0.1, 753, false);
        for k in 0..18 {
            let x = (hash(k, 0, 754) * 16.0) as usize % TILE;
            let y = (hash(k, 1, 754) * 15.0) as usize % (TILE - 1);
            g[y][x] = px(rgb(0xb0a888), 255);
            g[y + 1][x] = px(rgb(0x5e5848), 255);
        }
        // cracks in the dry earth
        for y in 0..TILE {
            for x in 0..TILE {
                if (x + y * 3) % 11 == 0 && hash(x as i32, y as i32, 755) < 0.5 {
                    g[y][x] = px(rgb(0x4a4236), 255);
                }
            }
        }
        g
    };
    tiles[t::DEAD_GRASS_SIDE as usize] = side_with_top(&dead_dirt, 0x6e6956, 756, 0.12);
    tiles[t::DEAD_LOG as usize] = log_side(0x8c8680, 0x5e5a56, 761);
    tiles[t::DEAD_LOG_TOP as usize] = log_top(0x6a6560, 0xa8a196, 762);
    tiles[t::DEAD_LEAVES as usize] = leaves(0x7a6e58, 771, 0.42);
    tiles[t::WITHERED as usize] = plant(0x9a9070, None, 781);
    tiles[t::CRACKED_BRICKS as usize] = {
        let mut c = bricks(0x5a5852, 0x86837a, 8, 4, 791);
        // jagged cracks running across the bricks
        let mut x = 3i32;
        for y in 0..TILE {
            x = (x + if hash(y as i32, 0, 792) < 0.5 { -1 } else { 1 }).clamp(1, 14);
            c[y][x as usize] = px(rgb(0x2e2c28), 255);
        }
        let mut y = 9i32;
        for x in 6..TILE {
            y = (y + if hash(x as i32, 1, 793) < 0.5 { -1 } else { 1 }).clamp(1, 14);
            c[y as usize][x] = px(rgb(0x2e2c28), 255);
        }
        speckle(&mut c, 0x5f7a4a, 0.04, 794, true); // a bit of old moss
        c
    };
    // ---- wooden chest
    tiles[t::WCHEST_SIDE as usize] = {
        let mut c = bricks(0x6a4628, 0xa87644, 16, 5, 801);
        for y in 0..TILE {
            for x in 0..TILE {
                if x == 0 || x == 15 || y == 0 || y == 15 || y == 6 {
                    c[y][x] = px(rgb(0x4a3018), 255); // iron bands / frame
                }
                if (7..=8).contains(&x) && (5..=8).contains(&y) {
                    c[y][x] = px(rgb(0xd8b048), 255); // latch
                }
            }
        }
        c
    };
    tiles[t::WCHEST_TOP as usize] = {
        let mut c = bricks(0x6a4628, 0xb07e4a, 16, 4, 802);
        for y in 0..TILE {
            for x in 0..TILE {
                if x == 0 || x == 15 || y == 0 || y == 15 {
                    c[y][x] = px(rgb(0x4a3018), 255);
                }
            }
        }
        c
    };
    let (lo, hi, icon) = door_tiles();
    tiles[t::DOOR_LOW as usize] = lo;
    tiles[t::DOOR_TOP as usize] = hi;
    tiles[t::DOOR_ICON as usize] = icon;
    for (k, tile) in item_sprites().into_iter().enumerate() {
        tiles[item_tile(k) as usize] = tile;
    }
    // ---- farming
    tiles[t::FARMLAND_WET as usize] = {
        let mut f = noisy(0x3a2616, 0.1, 733);
        for y in 0..TILE {
            if y % 4 == 0 {
                for x in 0..TILE {
                    f[y][x] = px(rgb(0x24160c), 255);
                }
            }
        }
        f
    };
    // crops: a row of stalks, taller at each stage
    let crop = |height: usize, stalk: u32, tip: u32, seed: u32, roots: Option<u32>| {
        let mut w = [[[0u8; 4]; TILE]; TILE];
        for k in 0..5 {
            let x = 1 + k * 3;
            let top = TILE - height + (hash(k as i32, 0, seed) * 3.0) as usize;
            for y in top.min(TILE - 1)..TILE {
                w[y][x] = px(lerp(rgb(tip), rgb(stalk), (y - top) as f32 / height.max(1) as f32), 255);
            }
            // leaves sticking out sideways
            for y in (top + 1).min(TILE - 1)..TILE {
                if (y + k) % 3 == 0 {
                    for dx in [x.saturating_sub(1), (x + 1).min(TILE - 1)] {
                        w[y][dx] = px(mul(rgb(stalk), 1.1), 255);
                    }
                }
            }
            if let Some(r) = roots {
                // carrot shoulders peeking out of the soil
                for y in TILE - 2..TILE {
                    for dx in x..=(x + 1).min(TILE - 1) {
                        if k % 2 == 1 && y == TILE - 2 {
                            continue;
                        }
                        w[y][dx] = px(mul(rgb(r), 0.9 + hash(dx as i32, y as i32, seed) * 0.2), 255);
                    }
                }
            }
        }
        w
    };
    tiles[t::WHEAT_S0 as usize] = crop(4, 0x4a8a2a, 0x7ac04a, 801, None);
    tiles[t::WHEAT_S1 as usize] = crop(8, 0x4a8a2a, 0x8ac850, 802, None);
    tiles[t::WHEAT_S2 as usize] = crop(12, 0x5a9a2e, 0xb8c050, 803, None);
    tiles[t::CARROT_S0 as usize] = crop(3, 0x3a8a2a, 0x5ab83a, 811, None);
    tiles[t::CARROT_S1 as usize] = crop(6, 0x3a8a2a, 0x5ab83a, 812, None);
    tiles[t::CARROT_S2 as usize] = crop(9, 0x2e7a24, 0x4aa832, 813, None);
    tiles[t::CARROT_S3 as usize] = crop(10, 0x2e7a24, 0x4aa832, 814, Some(0xe8782a));
    tiles[t::WHITE_WOOL as usize] = {
        let mut w = noisy(0xe8e4da, 0.05, 821);
        speckle(&mut w, 0xd4cfc4, 0.25, 822, true);
        speckle(&mut w, 0xf6f4ee, 0.12, 823, true);
        w
    };
    // ---- building blocks
    tiles[t::STONE_BRICKS as usize] = bricks(0x5a5a5e, 0x8e8e92, 8, 4, 851);
    let tint = |src: &Tile, c: u32, k: f32| {
        let mut o = *src;
        let cc = rgb(c);
        for row in o.iter_mut() {
            for p in row.iter_mut() {
                let l = (p[0] as f32 + p[1] as f32 + p[2] as f32) / (3.0 * 255.0);
                let v = 0.55 + l * k;
                *p = px(mul(cc, v), p[3]);
            }
        }
        o
    };
    let planks = tiles[t::PLANKS as usize];
    for (i, c) in [0xb8403a, 0x3a6ab8, 0x4a9a4a].iter().enumerate() {
        tiles[t::PAINTED0 as usize + i] = tint(&planks, *c, 0.8);
    }
    let white = tiles[t::WHITE_WOOL as usize];
    for (i, c) in [0xc83a32, 0xe8862a, 0xf0d040, 0x5aa83a, 0x3a5ac8, 0x8a4ac0, 0x2a2a30, 0xf0a0c0].iter().enumerate() {
        tiles[t::WOOL0 as usize + i] = tint(&white, *c, 0.6);
    }
    // ---- the Aether
    tiles[t::PORTAL as usize] = {
        let mut p = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
                let r = (dx * dx + dy * dy).sqrt();
                let a = dy.atan2(dx);
                let swirl = ((a * 3.0 + r * 0.9).sin() * 0.5 + 0.5) * (1.0 - r / 12.0).max(0.0);
                let c = lerp(rgb(0x3a1a7a), rgb(0xd8b0ff), swirl);
                p[y][x] = px(c, 230);
            }
        }
        p
    };
    tiles[t::SKYSTONE as usize] = {
        let mut st = noisy(0xb8c4d0, 0.08, 861);
        speckle(&mut st, 0x9aa8b8, 0.15, 862, true);
        speckle(&mut st, 0xe0e8f0, 0.08, 863, false);
        st
    };
    tiles[t::CLOUD as usize] = {
        let mut c = noisy(0xf4f6fa, 0.03, 871);
        speckle(&mut c, 0xdde6f2, 0.2, 872, true);
        c
    };
    tiles[t::GRAVE as usize] = {
        let mut g = noisy(0x7a7a7e, 0.1, 881);
        speckle(&mut g, 0x5a6a4a, 0.08, 882, true); // moss
        g
    };
    tiles[t::SKYGRASS_TOP as usize] = {
        let mut g = noisy(0x6a9e8c, 0.1, 891);
        speckle(&mut g, 0x8cbca8, 0.1, 892, false);
        speckle(&mut g, 0x4e7e6e, 0.12, 893, true);
        g
    };
    tiles[t::SKYGRASS_SIDE as usize] = {
        let mut g = tiles[t::SKYSTONE as usize];
        for y in 0..4 {
            for x in 0..TILE {
                if y < 3 || hash(x as i32, 0, 894) > 0.4 {
                    g[y][x] = px(mul(rgb(0x6a9e8c), 0.9 + hash(x as i32, y as i32, 895) * 0.2), 255);
                }
            }
        }
        g
    };
    tiles[t::SKY_ORE as usize] = {
        let mut o = tiles[t::SKYSTONE as usize];
        speckle(&mut o, 0x5ae8ff, 0.12, 896, true);
        speckle(&mut o, 0xc8ffff, 0.04, 897, false);
        o
    };
    // ---- the underground oasis
    tiles[t::COBWEB as usize] = {
        let mut c = [[[0u8; 4]; TILE]; TILE];
        let col = [230u8, 230, 235, 200];
        // spokes from the centre and rings around it
        for k in 0..8 {
            let a = k as f32 / 8.0 * std::f32::consts::TAU + 0.2;
            for r in 0..11 {
                let x = (7.5 + a.cos() * r as f32).round() as i32;
                let y = (7.5 + a.sin() * r as f32).round() as i32;
                if (0..16).contains(&x) && (0..16).contains(&y) {
                    c[y as usize][x as usize] = col;
                }
            }
        }
        for rr in [2.5f32, 4.5, 6.5] {
            for k in 0..64 {
                let a = k as f32 / 64.0 * std::f32::consts::TAU;
                let x = (7.5 + a.cos() * rr * (1.0 + 0.1 * (a * 8.0).sin())).round() as i32;
                let y = (7.5 + a.sin() * rr * (1.0 + 0.1 * (a * 8.0).sin())).round() as i32;
                if (0..16).contains(&x) && (0..16).contains(&y) && hash(x, y, 931) > 0.2 {
                    c[y as usize][x as usize] = [215, 215, 225, 170];
                }
            }
        }
        c
    };
    tiles[t::MOSS_PINK as usize] = {
        let mut m = noisy(0xc04a9a, 0.14, 932);
        speckle(&mut m, 0xff9ad8, 0.16, 933, false);
        speckle(&mut m, 0x8a2a70, 0.12, 934, true);
        m
    };
    tiles[t::MOSS_TEAL as usize] = {
        let mut m = noisy(0x2aa89a, 0.14, 935);
        speckle(&mut m, 0x8affe8, 0.16, 936, false);
        speckle(&mut m, 0x1a6a6a, 0.12, 937, true);
        m
    };
    tiles[t::STEM as usize] = {
        let mut s = noisy(0xe8e0d0, 0.06, 938);
        for y in 0..TILE {
            for x in 0..TILE {
                if (x + (hash(0, y as i32, 939) * 3.0) as usize) % 5 == 0 {
                    s[y][x] = px(rgb(0xc8beb0), 255);
                }
            }
        }
        s
    };
    tiles[t::STEM_TOP as usize] = {
        let mut s = noisy(0xd8d0c0, 0.05, 940);
        for y in 0..TILE {
            for x in 0..TILE {
                let d = ((x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2)).sqrt();
                if (d as i32) % 3 == 0 {
                    s[y][x] = px(rgb(0xb8ae9e), 255);
                }
            }
        }
        s
    };
    for (i, (base, spot)) in [(0xd03aa8u32, 0xffc8f0u32), (0x28b8e8, 0xd0f8ff), (0xf0a028, 0xfff0b0)].iter().enumerate() {
        let mut c = noisy(*base, 0.1, 941 + i as u32);
        // pale round spots on the cap
        for k in 0..5 {
            let cx = (hash(k, i as i32, 944) * 13.0) as i32 + 1;
            let cy = (hash(i as i32, k, 945) * 13.0) as i32 + 1;
            let r = 1 + (hash(k, k, 946 + i as u32) * 2.0) as i32;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dy * dy <= r * r {
                        let (x, y) = ((cx + dx).clamp(0, 15) as usize, (cy + dy).clamp(0, 15) as usize);
                        c[y][x] = px(rgb(*spot), 255);
                    }
                }
            }
        }
        tiles[t::CAP0 as usize + i] = c;
    }
    tiles[t::BLOOM0 as usize] = plant(0x3a8a7a, Some(0xc07aff), 947);
    // Christmas: fir needles with baubles and little lights, all in one texture
    tiles[t::XMAS_LEAVES as usize] = {
        let mut m = leaves(0x245a34, 960, 0.04);
        let balls = [0xd8282c_u32, 0xf2c230, 0x2f6fe0, 0xe8e8f0, 0xd8282c, 0xb040d0];
        for (k, &c) in balls.iter().enumerate() {
            let cx = (hash(k as i32, 3, 961) * 12.0) as i32 + 2;
            let cy = (hash(k as i32, 7, 962) * 12.0) as i32 + 2;
            for dy in -1..=1i32 {
                for dx in -1..=1i32 {
                    if dx * dx + dy * dy <= 1 || (dx.abs() == 1 && dy.abs() == 1 && k % 2 == 0) {
                        let (x, y) = ((cx + dx) as usize, (cy + dy) as usize);
                        let shade = if dx < 0 && dy < 0 { 1.35 } else if dx > 0 && dy > 0 { 0.7 } else { 1.0 };
                        m[y][x] = px(mul(rgb(c), shade), 255);
                    }
                }
            }
            m[(cy - 1) as usize][(cx - 1) as usize] = px(rgb(0xffffff), 255); // shine
        }
        // tiny warm lights between the baubles
        for k in 0..7 {
            let x = (hash(k, 11, 963) * 15.0) as usize;
            let y = (hash(k, 13, 964) * 15.0) as usize;
            if m[y][x][3] > 0 {
                m[y][x] = px(rgb(0xfff1a0), 255);
            }
        }
        m
    };
    tiles[t::GIFT_SIDE as usize] = {
        let mut m = noisy(0xc02430, 0.05, 965);
        for y in 0..TILE {
            for x in 0..TILE {
                if (6..=9).contains(&x) {
                    m[y][x] = px(if x == 6 || x == 9 { rgb(0xc89a20) } else { rgb(0xf0c840) }, 255);
                }
                if (x + y) % 6 == 0 && !(6..=9).contains(&x) {
                    m[y][x] = px(rgb(0xe04050), 255);
                }
            }
        }
        m
    };
    tiles[t::GIFT_TOP as usize] = {
        let mut m = noisy(0xc02430, 0.05, 966);
        for y in 0..TILE {
            for x in 0..TILE {
                if (6..=9).contains(&x) || (6..=9).contains(&y) {
                    m[y][x] = px(rgb(0xf0c840), 255);
                }
            }
        }
        // the bow
        for (x, y) in [(4, 4), (5, 5), (11, 4), (10, 5), (4, 11), (5, 10), (11, 11), (10, 10), (3, 4), (12, 4), (3, 11), (12, 11)] {
            m[y][x] = px(rgb(0xffe070), 255);
        }
        m
    };
    // ---- fire
    // four frames of flames: tongues that rise, sway and break off
    let flame = |frame: usize| -> Tile {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        let ph = frame as f32 * 1.5708;
        for x in 0..TILE {
            let xf = x as f32;
            let wave = (xf * 1.7 + ph).sin() * 2.2 + (xf * 0.6 + 1.0 - ph * 0.5).sin() * 1.6 + (xf * 2.9 + ph * 2.0).sin() * 0.8;
            let h = (9.0 + wave + hash(x as i32, frame as i32, 971) * 3.0).clamp(4.0, 15.5);
            let edge = (xf - 7.5).abs() / 8.0;
            let h = h * (1.0 - edge * edge * 0.55);
            // the tip of a tongue that broke off and floats a little higher
            let gap = if hash(x as i32 / 3, frame as i32, 970) > 0.6 { 1.0 + hash(x as i32, frame as i32 + 9, 969) * 1.5 } else { 0.0 };
            for y in 0..TILE {
                let up = (TILE - 1 - y) as f32; // 0 at the bottom
                // sideways lean that changes with the height, so the tongues look like they curl
                let lean = ((up * 0.35 + ph).sin() * 0.8) as i32;
                let sx = (x as i32 + lean).clamp(0, 15) as usize;
                if up > h + gap || (gap > 0.0 && up > h - 1.0 && up < h - 1.0 + gap) {
                    continue;
                }
                let k = (up / h).min(1.0); // 0 base .. 1 tip
                let core = 1.0 - ((xf - 7.5).abs() / 6.0).min(1.0);
                let c = if k < 0.3 * (0.6 + core) {
                    lerp(rgb(0xfff6c0), rgb(0xffd050), k * 2.0)
                } else if k < 0.7 {
                    lerp(rgb(0xffb030), rgb(0xf06018), (k - 0.3) / 0.4)
                } else {
                    lerp(rgb(0xe84a12), rgb(0xa82008), ((k - 0.7) / 0.3).min(1.0))
                };
                let n = 0.9 + hash(x as i32, y as i32 + frame as i32 * 17, 972) * 0.2;
                m[y][sx] = px(mul(c, n), 255);
            }
        }
        // loose sparks above the flames
        for k in 0..5 {
            let x = (hash(k, 1 + frame as i32, 973) * 15.0) as usize;
            let y = (hash(k, 2 + frame as i32, 974) * 5.0) as usize;
            if m[y][x][3] == 0 {
                m[y][x] = px(rgb(0xffc040), 255);
            }
        }
        m
    };
    for f in 0..4 {
        tiles[t::FIRE as usize + f] = flame(f);
    }

    // burning: the wood goes black from the edges, embers glow in the cracks
    let smoulder = |src: &Tile, seed: u32| -> Tile {
        let mut m = *src;
        for y in 0..TILE {
            for x in 0..TILE {
                if m[y][x][3] == 0 {
                    continue;
                }
                let c = [m[y][x][0] as f32, m[y][x][1] as f32, m[y][x][2] as f32];
                let n = hash(x as i32, y as i32, seed);
                let crack = hash(x as i32 / 2, y as i32 + (x as i32 / 3), seed + 1);
                let dark = mul(lerp(c, rgb(0x1a1210), 0.82), 0.55 + n * 0.25);
                m[y][x] = if crack > 0.86 {
                    px(lerp(rgb(0xff8a20), rgb(0xffd060), n), 255)
                } else if crack > 0.8 {
                    px(rgb(0xb8300c), 255)
                } else {
                    px(dark, 255)
                };
            }
        }
        m
    };
    tiles[t::SMOLDER_LOG as usize] = smoulder(&tiles[t::OAK_LOG as usize], 975);
    tiles[t::SMOLDER_LOG_TOP as usize] = smoulder(&tiles[t::LOG_TOP as usize], 976);
    tiles[t::SMOLDER_PLANKS as usize] = smoulder(&tiles[t::PLANKS as usize], 977);
    // after the fire: black charcoal planks with the typical blocky cracks
    tiles[t::CHARRED_PLANKS as usize] = {
        let mut m = tiles[t::PLANKS as usize];
        for y in 0..TILE {
            for x in 0..TILE {
                let c = [m[y][x][0] as f32, m[y][x][1] as f32, m[y][x][2] as f32];
                let n = hash(x as i32, y as i32, 978);
                let mut d = mul(lerp(c, rgb(0x1c1816), 0.85), 0.7 + n * 0.35);
                // alligator cracks: short dark lines on a grid
                if (x + (y / 4) * 3) % 5 == 0 || y % 4 == 3 {
                    d = mul(d, 0.45);
                }
                if hash(x as i32, y as i32, 979) > 0.97 {
                    d = rgb(0x5a5450);
                }
                m[y][x] = px(d, 255);
            }
        }
        m
    };
    // scorched leaves: bare black twigs and a few curled brown leaves
    tiles[t::SCORCHED_LEAVES as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for k in 0..16 {
            // twigs: short diagonal strokes
            let (mut x, mut y) = ((hash(k, 3, 980) * 15.0) as i32, (hash(k, 5, 981) * 15.0) as i32);
            let (dx, dy) = if hash(k, 7, 982) > 0.5 { (1, 1) } else { (1, -1) };
            for _ in 0..(4 + (hash(k, 9, 983) * 5.0) as i32) {
                if (0..16).contains(&x) && (0..16).contains(&y) {
                    m[y as usize][x as usize] = px(mul(rgb(0x241e1a), 0.8 + hash(x, y, 984) * 0.4), 255);
                }
                x += dx;
                if hash(x, k, 985) > 0.4 {
                    y += dy;
                }
            }
        }
        for y in 0..TILE {
            for x in 0..TILE {
                let n = hash(x as i32, y as i32, 986);
                if m[y][x][3] == 0 && n > 0.8 {
                    m[y][x] = px(if n > 0.93 { rgb(0x4a3220) } else { rgb(0x2a2420) }, 255);
                }
            }
        }
        m
    };
    // ---------------- new biomes ----------------
    // palm trunk: rings of fibrous bark
    tiles[t::PALM_LOG as usize] = {
        let mut m = noisy(0x9a7a52, 0.12, 1001);
        for y in 0..TILE {
            for x in 0..TILE {
                if y % 4 == 3 || (y % 4 == 2 && (x + y) % 3 == 0) {
                    m[y][x] = px(mul(rgb(0x6a5236), 0.9 + hash(x as i32, y as i32, 1002) * 0.2), 255);
                } else if (x as i32 * 3 + y as i32) % 7 == 0 {
                    m[y][x] = px(rgb(0xb89a6c), 255);
                }
            }
        }
        m
    };
    // palm fronds: long leaflets with gaps
    tiles[t::PALM_LEAVES as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                let lane = (x + y / 3) % 4;
                if lane != 0 && hash(x as i32, y as i32, 1003) > 0.12 {
                    let k = 0.75 + hash(x as i32 / 2, y as i32, 1004) * 0.45;
                    m[y][x] = px(mul(rgb(if lane == 2 { 0x4f8a2e } else { 0x3c7224 }), k), 255);
                }
            }
        }
        m
    };
    // redwood: deep red-brown bark with long vertical fissures
    tiles[t::REDWOOD_LOG as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for x in 0..TILE {
            let fissure = hash(x as i32, 0, 1005) < 0.25;
            for y in 0..TILE {
                let n = hash(x as i32, y as i32 / 4, 1006);
                let c = if fissure || n > 0.92 { rgb(0x3e1c12) } else if n < 0.3 { rgb(0x7a3a24) } else { rgb(0x8e4630) };
                m[y][x] = px(mul(c, 0.88 + hash(x as i32, y as i32, 1007) * 0.24), 255);
            }
        }
        m
    };
    tiles[t::REDWOOD_TOP as usize] = log_top(0x6a2e1c, 0xb06a44, 1008);
    // willow: pale grey-green, slender hanging leaves
    tiles[t::WILLOW_LEAVES as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for x in 0..TILE {
            let strand = hash(x as i32, 1, 1009) > 0.25;
            for y in 0..TILE {
                if strand && hash(x as i32, y as i32 / 2, 1010) > 0.18 {
                    let c = if hash(x as i32, y as i32, 1011) > 0.6 { 0xc8d6b0 } else { 0x9ab488 };
                    m[y][x] = px(mul(rgb(c), 0.85 + hash(x as i32, y as i32, 1012) * 0.25), 255);
                }
            }
        }
        m
    };
    tiles[t::PLUM_LEAVES as usize] = {
        let mut m = leaves(0x3e1c44, 1013, 0.2);
        speckle(&mut m, 0x5e2650, 0.14, 1014, true);
        speckle(&mut m, 0x26102c, 0.12, 1015, false);
        for y in 0..TILE {
            for x in 0..TILE {
                if hash(x as i32, y as i32, 1013 + 1) < 0.2 {
                    m[y][x] = [0, 0, 0, 0];
                }
            }
        }
        m
    };
    // rust-orange marsh grass
    tiles[t::RUST_TOP as usize] = {
        let mut m = noisy(0xb0662e, 0.2, 1016);
        speckle(&mut m, 0xd08a40, 0.14, 1017, true);
        speckle(&mut m, 0x7a4220, 0.12, 1018, false);
        m
    };
    tiles[t::RUST_SIDE as usize] = side_with_top(&tiles[t::DIRT as usize], 0xa85e2a, 1019, 0.15);
    // dry golden grass strewn with fallen purple and pink petals
    tiles[t::LEAF_LITTER as usize] = {
        let mut m = noisy(0xb08a4a, 0.16, 1020);
        for k in 0..9 {
            let cx = (hash(k, 1, 1021) * 14.0) as i32 + 1;
            let cy = (hash(k, 2, 1022) * 14.0) as i32 + 1;
            let c = [0x7a3a8a, 0x5a2a6a, 0xa04a7a][(k % 3) as usize];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (-1, 0), (1, 1)] {
                let (x, y) = ((cx + dx).clamp(0, 15) as usize, (cy + dy).clamp(0, 15) as usize);
                if hash(x as i32, y as i32, 1023 + k as u32) > 0.25 {
                    m[y][x] = px(mul(rgb(c), 0.85 + hash(x as i32, y as i32, 1024) * 0.3), 255);
                }
            }
        }
        m
    };
    // hot spring minerals: smooth crusts with faint layers
    let crust = |base: u32, line: u32, seed: u32| -> Tile {
        let mut m = noisy(base, 0.06, seed);
        for y in 0..TILE {
            for x in 0..TILE {
                let wave = ((x as f32 * 0.7 + seed as f32).sin() * 1.2) as i32;
                if (y as i32 + wave).rem_euclid(5) == 0 && hash(x as i32, y as i32, seed + 1) > 0.3 {
                    m[y][x] = px(mul(rgb(line), 0.95 + hash(x as i32, y as i32, seed + 2) * 0.1), 255);
                }
            }
        }
        m
    };
    tiles[t::SINTER as usize] = crust(0xe8e4da, 0xd0ccc0, 1025);
    tiles[t::MINERAL_YELLOW as usize] = crust(0xe8c050, 0xd4a83a, 1026);
    tiles[t::MINERAL_ORANGE as usize] = crust(0xd87a2a, 0xc0621e, 1027);
    tiles[t::MINERAL_RED as usize] = crust(0xa83a2a, 0x8a2a20, 1028);
    // glowing blue mushroom cap with bright spots
    tiles[t::BLUE_CAP as usize] = {
        let mut m = noisy(0x2e6ad8, 0.1, 1029);
        speckle(&mut m, 0x4a8af0, 0.2, 1030, true);
        for k in 0..7 {
            let x = (hash(k, 3, 1031) * 15.0) as usize;
            let y = (hash(k, 4, 1032) * 15.0) as usize;
            m[y][x] = px(rgb(0xb8e8ff), 255);
        }
        m
    };
    tiles[t::GIANT_STEM as usize] = {
        let mut m = noisy(0x3a8a3a, 0.1, 1033);
        for x in 0..TILE {
            if x % 5 == 2 {
                for y in 0..TILE {
                    m[y][x] = px(mul(rgb(0x5aa84a), 0.9 + hash(x as i32, y as i32, 1034) * 0.2), 255);
                }
            }
        }
        m
    };
    let petal = |base: u32, vein: u32, seed: u32| -> Tile {
        let mut m = noisy(base, 0.06, seed);
        for y in 0..TILE {
            for x in 0..TILE {
                if (x == 7 || x == 8) && y > 2 && hash(x as i32, y as i32, seed + 1) > 0.3 {
                    m[y][x] = px(rgb(vein), 255);
                }
                if (x == 0 || x == 15 || y == 0 || y == 15) && hash(x as i32, y as i32, seed + 2) > 0.5 {
                    m[y][x] = px(mul(rgb(base), 0.88), 255);
                }
            }
        }
        m
    };
    tiles[t::PETAL_WHITE as usize] = petal(0xe6e8ea, 0xc8ccd2, 1035);
    tiles[t::PETAL_PINK as usize] = petal(0xe0a0c8, 0xc078a8, 1036);
    tiles[t::PETAL_YELLOW as usize] = petal(0xf0c040, 0xe08a2a, 1037);
    // a lily pad: round floating leaf with a notch, darker veins
    tiles[t::LILY as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
                let r = (dx * dx + dy * dy).sqrt();
                let ang = dy.atan2(dx);
                let notch = ang > -0.25 && ang < 0.25;
                if r < 7.6 && !(notch && r > 1.0) {
                    let vein = (((ang * 4.0 / std::f32::consts::PI).round() * std::f32::consts::PI / 4.0) - ang).abs() < 0.08 && r > 1.5;
                    let c = if vein { 0x2a6a2a } else if r > 6.6 { 0x2a7030 } else { 0x3c8a3a };
                    m[y][x] = px(mul(rgb(c), 0.9 + hash(x as i32, y as i32, 1038) * 0.2), 255);
                }
            }
        }
        m
    };
    // decor sheet: lotus petals | shell / cattail stem | cattail head | clover leaf
    tiles[t::DECOR as usize] = {
        let mut m = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                let c = if y < 8 && x < 8 {
                    // lotus petal: pink with a pale tip
                    let k = y as f32 / 7.0;
                    lerp(rgb(0xfff0f4), rgb(0xe8789a), k)
                } else if y < 8 {
                    // shell: cream with orange ribs
                    if (x + y) % 3 == 0 { rgb(0xd88a5a) } else { rgb(0xf2dcc0) }
                } else if x < 4 {
                    rgb(0x5a8a3a) // cattail stem
                } else if x < 8 {
                    if y < 10 { rgb(0x8a6a3a) } else { rgb(0x5a3418) } // cattail head
                } else {
                    // clover leaf with lighter veins
                    let (dx, dy) = (x as i32 - 12, y as i32 - 12);
                    if dx == 0 || dy == 0 || dx == dy || dx == -dy { rgb(0x6ab85a) } else { rgb(0x3a8a3a) }
                };
                m[y][x] = px(mul(c, 0.9 + hash(x as i32, y as i32, 1039) * 0.2), 255);
            }
        }
        m
    };
    // wet swamp mud
    tiles[t::MUD as usize] = {
        let mut m = noisy(0x3a2e2c, 0.14, 1040);
        speckle(&mut m, 0x4a3a34, 0.15, 1041, true);
        speckle(&mut m, 0x2a201e, 0.12, 1042, false);
        m
    };
    tiles[t::BLOOM0 as usize + 1] = plant(0x3a8a7a, Some(0x5ad0ff), 948);
    tiles[t::BLOOM0 as usize + 2] = plant(0x3a8a7a, Some(0xffd04a), 949);
    // ---- armour worn on characters
    tiles[t::ARMOR_TEX0 as usize] = {
        let mut l = noisy(0x8a5430, 0.1, 901);
        for y in 0..TILE {
            if y % 5 == 2 {
                for x in (0..TILE).step_by(2) {
                    l[y][x] = px(rgb(0xc89a60), 255); // stitches
                }
            }
        }
        l
    };
    tiles[t::ARMOR_TEX0 as usize + 1] = {
        let mut m = noisy(0xc0c4cc, 0.06, 902);
        for y in 0..TILE {
            for x in 0..TILE {
                if y == 0 || x == 0 {
                    m[y][x] = px(rgb(0xf0f2f6), 255);
                }
                if y == TILE - 1 || x == TILE - 1 {
                    m[y][x] = px(rgb(0x7a7e88), 255);
                }
                if (x == 3 || x == 12) && (y == 3 || y == 12) {
                    m[y][x] = px(rgb(0x5a5e66), 255); // rivets
                }
            }
        }
        m
    };
    tiles[t::ARMOR_TEX0 as usize + 2] = {
        let mut z = noisy(0x48c0e0, 0.08, 903);
        speckle(&mut z, 0xc8f8ff, 0.08, 904, false);
        for y in 0..TILE {
            z[y][0] = px(rgb(0x2a7a9a), 255);
            z[y][TILE - 1] = px(rgb(0x2a7a9a), 255);
        }
        z
    };
    // ---- furnace: a stone kiln with a fire mouth on every side
    let kiln = |lit: bool| {
        let mut f = bricks(0x4a4644, 0x8a8682, 8, 4, 831);
        for y in 0..TILE {
            for x in 0..TILE {
                // the mouth: an arch near the bottom
                let cx = x as f32 - 7.5;
                let inside = y >= 8 && y <= 13 && cx.abs() < 4.5 - if y == 8 { 1.5 } else { 0.0 };
                let rim = y >= 7 && y <= 14 && cx.abs() < 5.5 && !inside;
                if rim {
                    f[y][x] = px(mul(rgb(0x5e5a56), 0.9 + hash(x as i32, y as i32, 832) * 0.2), 255);
                }
                if inside {
                    let c = if lit {
                        let h = (13 - y) as f32 / 5.0;
                        let n = hash(x as i32, y as i32, 833);
                        lerp(rgb(0xffd060), rgb(0xe04010), (h + n * 0.5).min(1.0))
                    } else {
                        mul(rgb(0x1a1614), 0.8 + hash(x as i32, y as i32, 834) * 0.4)
                    };
                    f[y][x] = px(c, 255);
                }
                // grate bars
                if inside && x % 3 == 0 && y >= 12 {
                    f[y][x] = px(rgb(0x2a2624), 255);
                }
            }
        }
        if lit {
            // everything else dark so only the fire looks bright
            for y in 0..TILE {
                for x in 0..TILE {
                    let cx = x as f32 - 7.5;
                    if !(y >= 8 && y <= 13 && cx.abs() < 4.5) {
                        let c = [f[y][x][0] as f32 * 0.45, f[y][x][1] as f32 * 0.43, f[y][x][2] as f32 * 0.42];
                        f[y][x] = px(c, 255);
                    }
                }
            }
        }
        f
    };
    tiles[t::FURNACE_SIDE as usize] = kiln(false);
    tiles[t::FURNACE_LIT as usize] = kiln(true);
    tiles[t::FURNACE_TOP as usize] = {
        let mut f = noisy(0x7a7672, 0.08, 841);
        for y in 5..11 {
            for x in 5..11 {
                f[y][x] = px(if (x + y) % 2 == 0 { rgb(0x1e1a18) } else { rgb(0x3a3634) }, 255);
            }
        }
        f
    };
    tiles[t::PANTS as usize] = {
        let mut p = noisy(0x2c3550, 0.1, 495);
        for y in 13..TILE {
            for x in 0..TILE {
                p[y][x] = px(rgb(0x3a2a1e), 255);
            }
        }
        p
    };
    tiles[t::RAIN as usize] = {
        let mut r = [[[0u8; 4]; TILE]; TILE];
        for y in 0..TILE {
            r[y][7] = [200, 215, 235, 200];
            r[y][8] = [200, 215, 235, 120];
        }
        r
    };

    let mut atlas = vec![0u8; ATLAS * ATLAS * 4];
    // average colour per tile -> small 16x16 texture used for distant (anti-shimmer) sampling
    let mut avg = vec![0u8; PER_ROW * PER_ROW * 4];
    for (i, tile) in tiles.iter().enumerate() {
        let tx = (i % PER_ROW) * TILE;
        let ty = (i / PER_ROW) * TILE;
        let mut sum = [0f32; 4];
        let mut cnt = 0.0;
        for y in 0..TILE {
            for x in 0..TILE {
                let p = tile[y][x];
                let o = ((ty + y) * ATLAS + tx + x) * 4;
                atlas[o..o + 4].copy_from_slice(&p);
                if p[3] > 0 {
                    for k in 0..3 {
                        sum[k] += p[k] as f32;
                    }
                    sum[3] += p[3] as f32;
                    cnt += 1.0;
                }
            }
        }
        let o = i * 4;
        if cnt > 0.0 {
            for k in 0..4 {
                avg[o + k] = (sum[k] / cnt) as u8;
            }
            // keep cut-out tiles' alpha behaviour similar
            avg[o + 3] = (sum[3] / 256.0).max(if cnt > 128.0 { 255.0 } else { 0.0 }) as u8;
        }
    }
    (atlas, avg)
}

pub fn tile_uv(tile: u8) -> (f32, f32) {
    let s = 1.0 / PER_ROW as f32;
    ((tile as usize % PER_ROW) as f32 * s, (tile as usize / PER_ROW) as f32 * s)
}

/// average colour of a tile for particles etc.
pub fn tile_color(avg: &[u8], tile: u8) -> [f32; 3] {
    let o = tile as usize * 4;
    [avg[o] as f32 / 255.0, avg[o + 1] as f32 / 255.0, avg[o + 2] as f32 / 255.0]
}

/// pixel-art item sprites (tools, ingots, food), drawn from little maps.
/// h/H handle, m/d/e head (mid/dark/light), anything else from the per-item palette
fn item_sprites() -> Vec<[[[u8; 4]; TILE]; TILE]> {
    const PICK: [&str; 16] = [
        "................",
        "....dmmmmmmmd...",
        "..dmeeeeeeeeemd.",
        ".dmd...hH...dmd.",
        ".md....hH....dm.",
        ".m.....hH.....m.",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        "................",
    ];
    const AXE: [&str; 16] = [
        "................",
        "......hHmmd.....",
        "......hHmeemd...",
        "......hHmeeemd..",
        "......hHmeeeemd.",
        "......hHmeeemd..",
        "......hHmmmd....",
        "......hH........",
        "......hH........",
        "......hH........",
        "......hH........",
        "......hH........",
        "......hH........",
        "......hH........",
        "......hH........",
        "................",
    ];
    const SWORD: [&str; 16] = [
        ".......e........",
        "......eme.......",
        "......emd.......",
        "......emd.......",
        "......emd.......",
        "......emd.......",
        "......emd.......",
        "......emd.......",
        "......emd.......",
        "......emd.......",
        "...gggggggggg...",
        "...GGGGGGGGGG...",
        "......hHh.......",
        "......hHh.......",
        ".....GgggG......",
        "................",
    ];
    const SHOVEL: [&str; 16] = [
        "................",
        "......emmd......",
        ".....emeemd.....",
        ".....emeemd.....",
        ".....emeemd.....",
        "......emmd......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        "......hhHH......",
        "......hhHH......",
        "................",
    ];
    const STICK: [&str; 16] = [
        "................",
        "...........hH...",
        "..........hH....",
        ".........hH.....",
        "........hH......",
        ".......hH.......",
        "......hH........",
        ".....hH.........",
        "....hH..........",
        "...hH...........",
        "..hH............",
        "................",
        "................",
        "................",
        "................",
        "................",
    ];
    const LUMP: [&str; 16] = [
        "................",
        "................",
        "................",
        ".....dmmd.......",
        "....dmeemmd.....",
        "...dmeemmmmd....",
        "...mmmmmmemd....",
        "..dmmemmmmmd....",
        "..dmmmmmmmmmd...",
        "..dmmmmmemmmd...",
        "...dmmmmmmmd....",
        "....ddmmmdd.....",
        "......ddd.......",
        "................",
        "................",
        "................",
    ];
    const INGOT: [&str; 16] = [
        "................",
        "................",
        "................",
        "................",
        "................",
        ".....eeeeeee....",
        "....eemmmmmmd...",
        "...eemmmmmmmd...",
        "..eemmmmmmmd....",
        "..ddddddddd.....",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
    ];
    const FLINT: [&str; 16] = [
        "................",
        "................",
        "...emmmmmmd.....",
        "..emddddddmd....",
        "..md......dm....",
        "..md......dm....",
        "..md......dm....",
        "..dmd....dmd....",
        "...dmmmmmmd.....",
        "................",
        ".........FFF....",
        "........FFffF...",
        ".......FffffF...",
        ".......Fffff....",
        "........fff.....",
        "................",
    ];
    const SHARD: [&str; 16] = [
        "................",
        ".......e........",
        "......eme.......",
        "......emd.......",
        ".....emmd.......",
        ".....emmmd......",
        "....emmmmd...e..",
        "....emmemd..emd.",
        "...emmmmmd..emd.",
        "...emmmmmmd.emd.",
        "...dmmmmmmd.dd..",
        "....dmmmmd......",
        ".....dddd.......",
        "................",
        "................",
        "................",
    ];
    const APPLE: [&str; 16] = [
        "................",
        ".......hl.......",
        ".......hll......",
        "....mmmhmmm.....",
        "...memmmmmmm....",
        "..mmemmmmmmmd...",
        "..memmmmmmmmd...",
        "..mmmmmmmmmmd...",
        "..mmmmmmmmmmd...",
        "..dmmmmmmmmmd...",
        "...dmmmmmmmd....",
        "....ddmmmdd.....",
        "................",
        "................",
        "................",
        "................",
    ];
    const BREAD: [&str; 16] = [
        "................",
        "................",
        "................",
        "................",
        ".....eeeeee.....",
        "...eemememeee...",
        "..emmmmmmmmmmd..",
        "..mmemmemmemmd..",
        "..mmmmmmmmmmmd..",
        "..dmmmmmmmmmdd..",
        "...dddddddddd...",
        "................",
        "................",
        "................",
        "................",
        "................",
    ];
    const HOE: [&str; 16] = [
        "................",
        "....dmmmmd......",
        "...dmeeeemhH....",
        "...dmmmmmdhH....",
        "..........hH....",
        ".........hH.....",
        ".........hH.....",
        "........hH......",
        "........hH......",
        ".......hH.......",
        ".......hH.......",
        "......hH........",
        "......hH........",
        ".....hH.........",
        ".....hH.........",
        "................",
    ];
    const SEEDS: [&str; 16] = [
        "................",
        "................",
        "................",
        "......e.........",
        ".....em...e.....",
        "......d..emd....",
        "...e......d.....",
        "..emd...e.......",
        "...d...emd..e...",
        "........d..emd..",
        ".....e......d...",
        "....emd..e......",
        ".....d..emd.....",
        ".........d......",
        "................",
        "................",
    ];
    const CARROT: [&str; 16] = [
        "................",
        "..........l.l...",
        "...........ll...",
        "..........lLl...",
        ".........mmL....",
        "........emmd....",
        ".......emmmd....",
        "......emmmd.....",
        ".....emmmd......",
        "....emmmd.......",
        "....mmmd........",
        "...emmd.........",
        "...mmd..........",
        "..md............",
        "................",
        "................",
    ];
    const MEAT: [&str; 16] = [
        "................",
        "................",
        "................",
        ".....ddddd......",
        "...ddmmmmmdd....",
        "..dmmeemmmmmd...",
        "..dmeemmmmmmmd..",
        ".dmmmmmmwwmmmd..",
        ".dmmmmmwwwwmmd..",
        ".dmmmmmmwwmmd...",
        "..dmmmmmmmmmd...",
        "...ddmmmmmdd....",
        ".....ddddd......",
        "................",
        "................",
        "................",
    ];
    const DRUMSTICK: [&str; 16] = [
        "................",
        "................",
        "......ddddd.....",
        ".....dmmmmmd....",
        "....dmeemmmmd...",
        "....dmemmmmmd...",
        "....dmmmmmmmd...",
        ".....dmmmmmd....",
        "......dmmmd.....",
        ".......dmw......",
        "........ww......",
        ".........ww.....",
        "........wwww....",
        "........w..w....",
        "................",
        "................",
    ];
    const EGG: [&str; 16] = [
        "................",
        "................",
        "................",
        "......dddd......",
        ".....deemmd.....",
        "....deemmmmd....",
        "....demmmmmd....",
        "...dmmmmmmmmd...",
        "...dmmmmmmmmd...",
        "...dmmmmmmmmd...",
        "...dmmmmmmmmd...",
        "....dmmmmmmd....",
        ".....dddddd.....",
        "................",
        "................",
        "................",
    ];
    const HIDE: [&str; 16] = [
        "................",
        "................",
        "..dd........dd..",
        "..dmd......dmd..",
        "...dmmmmmmmmd...",
        "...dmmemmmmmd...",
        "..dmmmmmmmmmmd..",
        "..dmmmmmmemmmd..",
        "..dmmmmmmmmmmd..",
        "...dmmmmmmmmd...",
        "...dmmmemmmmd...",
        "..dmd......dmd..",
        "..dd........dd..",
        "................",
        "................",
        "................",
    ];
    const FEATHER: [&str; 16] = [
        "................",
        "...........ee...",
        "..........emmd..",
        ".........emmmd..",
        "........emmmd...",
        ".......emmhmd...",
        "......emmhmd....",
        ".....emmhmd.....",
        "....emmhmd......",
        "...emmhmd.......",
        "...emhmd........",
        "....hdd.........",
        "...h............",
        "..h.............",
        "................",
        "................",
    ];
    const SADDLE: [&str; 16] = [
        "................",
        "................",
        "................",
        "..dd........dd..",
        "..dmd......dmd..",
        "..dmmd....dmmd..",
        "...dmmmmmmmmd...",
        "...dmeemmmmmd...",
        "....dmmmmmmd....",
        "....dmmmmmmd....",
        ".....ddddd......",
        ".....g...g......",
        ".....g...g......",
        ".....GG..GG.....",
        "................",
        "................",
    ];
    const MAP: [&str; 16] = [
        "................",
        "..dddddddddddd..",
        "..dmmmmmmmmmmd..",
        "..dmmllmmmmmmd..",
        "..dmlllLmmmmmd..",
        "..dmmlLmmwwmmd..",
        "..dmmmmmwwwmmd..",
        "..dmmmmmmwmmmd..",
        "..dmmmmmmmmlmd..",
        "..dmmmRmmmlllmd.",
        "..dmmmmmmmmlmd..",
        "..dmmmmmmmmmmd..",
        "..dmmmmmmmmmmd..",
        "..dddddddddddd..",
        "................",
        "................",
    ];
    const COMPASS: [&str; 16] = [
        "................",
        "................",
        ".....dddddd.....",
        "....deeeeeed....",
        "...deemmmmeed...",
        "..demmmRmmmmed..",
        "..dmmmmRmmmmmd..",
        "..dmmmmRmmmmmd..",
        "..dmmmmwmmmmmd..",
        "..dmmmmwmmmmmd..",
        "..demmmwmmmmed..",
        "...deemmmmeed...",
        "....deeeeeed....",
        ".....dddddd.....",
        "................",
        "................",
    ];
    const SHEARS: [&str; 16] = [
        "................",
        "...........e....",
        "..........emd...",
        ".........emd....",
        "...e....emd.....",
        "..emd..emd......",
        "...emdemd.......",
        "....emmd........",
        "....dmmd........",
        "...hH..hH.......",
        "..hH....hH......",
        ".hH......hH.....",
        ".hH......hH.....",
        "..hH....hH......",
        "................",
        "................",
    ];
    const SILK: [&str; 16] = [
        "................",
        "................",
        "................",
        "......dddd......",
        "....ddmemmdd....",
        "...dmemmemmmd...",
        "...dmmemmmemd...",
        "..dmemmemmmemd..",
        "..dmmemmmemmmd..",
        "...dmmemmmemd...",
        "...dmmmemmmmd...",
        "....ddmmmmdd.e..",
        "......dddd..e...",
        "...........e....",
        "................",
        "................",
    ];
    const HELM: [&str; 16] = [
        "................",
        "................",
        "....dmmmmmmd....",
        "...dmeeeeemmd...",
        "..dmeemmmmmmmd..",
        "..dmemmmmmmmmd..",
        "..dmmmmmmmmmmd..",
        "..dmmd....dmmd..",
        "..dmd......dmd..",
        "..dmd......dmd..",
        "...d........d...",
        "................",
        "................",
        "................",
        "................",
        "................",
    ];
    const CHEST: [&str; 16] = [
        "................",
        "..dmmd....dmmd..",
        ".dmeemd..dmmmmd.",
        ".dmemmmddmmmmmd.",
        ".dmmmmmmmmmmmmd.",
        "..ddmmmmmmmmdd..",
        "....dmmeemmmd...",
        "....dmemmmmmd...",
        "....dmmmmmmmd...",
        "....dmmmmmmmd...",
        "....dmmmmmmmd...",
        "....ddddddddd...",
        "................",
        "................",
        "................",
        "................",
    ];
    const LEGS: [&str; 16] = [
        "................",
        "....ddddddddd...",
        "....dmeemmmmd...",
        "....dmemmmmmd...",
        "....dmmmdmmmd...",
        "....dmmd.dmmd...",
        "....dmmd.dmmd...",
        "....dmmd.dmmd...",
        "....dmed.dmmd...",
        "....dmmd.dmmd...",
        "....dmmd.dmmd...",
        "....dddd.dddd...",
        "................",
        "................",
        "................",
        "................",
    ];
    const BOOTS: [&str; 16] = [
        "................",
        "................",
        "................",
        "................",
        "...dmmd...dmmd..",
        "...dmed...dmmd..",
        "...dmmd...dmmd..",
        "...dmmd...dmmd..",
        "..dmmmd..dmmmd..",
        ".dmmemd.dmmmmd..",
        ".ddddddd.ddddd..",
        "................",
        "................",
        "................",
        "................",
        "................",
    ];
    const SHIELD: [&str; 16] = [
        "................",
        "...dddddddddd...",
        "..dmmmmhHmmmmd..",
        "..dmmmmhHmmmmd..",
        "..dmmmmhHmmmmd..",
        "..dhhhhgghhhhd..",
        "..dHHHHggHHHHd..",
        "..dmmmmhHmmmmd..",
        "..dmmmmhHmmmmd..",
        "...dmmmhHmmmd...",
        "...dmmmhHmmmd...",
        "....dmmhHmmd....",
        ".....dmhHmd.....",
        "......dddd......",
        "................",
        "................",
    ];
    const BOW: [&str; 16] = [
        "................",
        "..........hH....",
        ".........hH.w...",
        "........hH..w...",
        ".......hH...w...",
        "......hH....w...",
        ".....hH.....w...",
        "....hH......w...",
        "....hH......w...",
        ".....hH.....w...",
        "......hH....w...",
        ".......hH...w...",
        "........hH..w...",
        ".........hH.w...",
        "..........hH....",
        "................",
    ];
    const ARROW: [&str; 16] = [
        "................",
        "...........eme..",
        "...........mmm..",
        "..........hdme..",
        ".........hH.....",
        "........hH......",
        ".......hH.......",
        "......hH........",
        ".....hH.........",
        "....hH..........",
        "...hH...........",
        "..wwH...........",
        ".ww.w...........",
        ".w..............",
        "................",
        "................",
    ];
    const FISH: [&str; 16] = [
        "................",
        "................",
        "................",
        "................",
        "......dddd......",
        "....ddmmmmdd..d.",
        "...dmmeemmmmddmd",
        "..dmwmmmmmmmmmmd",
        "..dmmmmmmmmmmddm",
        "...dmmmmmmmmd..d",
        "....ddmmmmdd....",
        "......dddd......",
        "................",
        "................",
        "................",
        "................",
    ];
    const ROD: [&str; 16] = [
        "................",
        ".............hH.",
        "............hH.w",
        "...........hH..w",
        "..........hH...w",
        ".........hH....w",
        "........hH.....w",
        ".......hH......w",
        "......hH.......w",
        ".....hH........w",
        "....hH........ee",
        "...hH.........ee",
        "..hH............",
        ".hH.............",
        "................",
        "................",
    ];
    const BOAT: [&str; 16] = [
        "................",
        "................",
        "................",
        "................",
        "................",
        "...........hH...",
        "..........hH....",
        "dd.......hH...dd",
        "dmd.....hH...dmd",
        "dmmmmmmmmmmmmmmd",
        ".dmmemmmmmmemmd.",
        "..dmmmmmmmmmmd..",
        "...dddddddddd...",
        "................",
        "................",
        "................",
    ];
    const HEART: [&str; 16] = [
        "................",
        "................",
        "...dddd..dddd...",
        "..dmmmmddmmmmd..",
        ".dmeemmmmmmmmmd.",
        ".dmemmmwmmmmmmd.",
        ".dmmmmwwwmmmmmd.",
        ".dmmmmmwmmmmmmd.",
        "..dmmmmmmmmmmd..",
        "...dmmmmmmmmd...",
        "....dmmmmmmd....",
        ".....dmmmmd.....",
        "......dmmd......",
        ".......dd.......",
        "................",
        "................",
    ];
    let wood = (0xb8894e, 0x7a5430, 0xd8a868);
    let stone = (0x8c8c8c, 0x5a5a5e, 0xb4b4b8);
    let iron = (0xd8d8dc, 0x9a9aa2, 0xffffff);
    let handle = (0x8a5a2e, 0x5a3a1e);
    let draw = |map: &[&str; 16], head: (u32, u32, u32), extra: &[(char, u32)]| {
        let mut t = [[[0u8; 4]; TILE]; TILE];
        for (y, row) in map.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let c = match ch {
                    'm' => Some(head.0),
                    'd' => Some(head.1),
                    'e' => Some(head.2),
                    'h' => Some(handle.0),
                    'H' => Some(handle.1),
                    'g' => Some(0x6a4a2a),
                    'G' => Some(0x4a3018),
                    _ => extra.iter().find(|e| e.0 == ch).map(|e| e.1),
                };
                if let Some(c) = c {
                    t[y][x] = px(mul(rgb(c), 0.95 + hash(x as i32, y as i32, 881) * 0.1), 255);
                }
            }
        }
        t
    };
    vec![
        draw(&STICK, wood, &[]),
        draw(&PICK, wood, &[]),
        draw(&PICK, stone, &[]),
        draw(&PICK, iron, &[]),
        draw(&AXE, wood, &[]),
        draw(&AXE, stone, &[]),
        draw(&AXE, iron, &[]),
        draw(&SWORD, wood, &[]),
        draw(&SWORD, stone, &[]),
        draw(&SWORD, iron, &[]),
        draw(&SHOVEL, wood, &[]),
        draw(&SHOVEL, stone, &[]),
        draw(&LUMP, (0x2e2c2c, 0x151414, 0x5a5656), &[]),
        draw(&INGOT, iron, &[]),
        draw(&INGOT, (0xf0c840, 0xb08a20, 0xfff2a0), &[]),
        draw(&SHARD, (0x9a5ae0, 0x5a2a9a, 0xe0c0ff), &[]),
        draw(&APPLE, (0xd82e2a, 0x8a1814, 0xff8a7a), &[('l', 0x4a9a2a)]),
        draw(&BREAD, (0xc8883a, 0x8a5420, 0xe8b868), &[]),
        // 18..
        draw(&HOE, wood, &[]),
        draw(&HOE, stone, &[]),
        draw(&HOE, iron, &[]),
        draw(&SHOVEL, iron, &[]),
        draw(&SEEDS, (0x9a8a3a, 0x5a4a1e, 0xd8c878), &[]),
        draw(&CARROT, (0xe8782a, 0xa84a14, 0xffb070), &[('l', 0x4aa832), ('L', 0x2e7a24)]),
        draw(&MEAT, (0xd84a4a, 0x8a2424, 0xff9a8a), &[('w', 0xf4e8e0)]),
        draw(&MEAT, (0x8a4a24, 0x4a2410, 0xc07a40), &[('w', 0xd8c0a0)]),
        draw(&MEAT, (0xf08a8a, 0xa85050, 0xffc0b8), &[('w', 0xfaf0ea)]),
        draw(&MEAT, (0xb06a3a, 0x6a3a1a, 0xd89a60), &[('w', 0xe8d0b0)]),
        draw(&MEAT, (0xc84a5a, 0x7a2430, 0xf08a90), &[('w', 0xf4e8e0)]),
        draw(&MEAT, (0x7a4a2a, 0x40220e, 0xa86a3a), &[('w', 0xd8c0a0)]),
        draw(&DRUMSTICK, (0xf2c8b0, 0xb08870, 0xfff0e4), &[('w', 0xfaf6ee)]),
        draw(&DRUMSTICK, (0xc8843a, 0x8a5420, 0xe8b070), &[('w', 0xf4ecdc)]),
        draw(&EGG, (0xf2e4cc, 0xb8a888, 0xffffff), &[]),
        draw(&HIDE, (0x9a5e32, 0x5e361a, 0xc0844e), &[]),
        draw(&FEATHER, (0xf4f2ee, 0xb8b4ac, 0xffffff), &[]),
        draw(&SADDLE, (0x8a4a22, 0x4a2410, 0xb8743e), &[]),
        draw(&MAP, (0xe8dcb8, 0x8a7448, 0xf8f0d8), &[('l', 0x5a9a3a), ('L', 0x3a7a2a), ('w', 0x4a7ab8), ('R', 0xc83a2a)]),
        draw(&COMPASS, (0xe8e4dc, 0x5a5a5e, 0xa8a8b0), &[('R', 0xd83a2a), ('w', 0x3a3a48)]),
        draw(&SHEARS, iron, &[]),
        draw(&SILK, (0xf0eef0, 0xa8a4b0, 0xffffff), &[]),
        draw(&LUMP, (0xf07a20, 0x9a2a08, 0xffd060), &[]),
        // 41..52: armour (leather, iron, zephyrite)
        draw(&HELM, (0x9a5e32, 0x5e361a, 0xc0844e), &[]),
        draw(&CHEST, (0x9a5e32, 0x5e361a, 0xc0844e), &[]),
        draw(&LEGS, (0x9a5e32, 0x5e361a, 0xc0844e), &[]),
        draw(&BOOTS, (0x9a5e32, 0x5e361a, 0xc0844e), &[]),
        draw(&HELM, iron, &[]),
        draw(&CHEST, iron, &[]),
        draw(&LEGS, iron, &[]),
        draw(&BOOTS, iron, &[]),
        draw(&HELM, (0x5ad8f0, 0x2a7a9a, 0xd0ffff), &[]),
        draw(&CHEST, (0x5ad8f0, 0x2a7a9a, 0xd0ffff), &[]),
        draw(&LEGS, (0x5ad8f0, 0x2a7a9a, 0xd0ffff), &[]),
        draw(&BOOTS, (0x5ad8f0, 0x2a7a9a, 0xd0ffff), &[]),
        // 53..
        draw(&SHIELD, (0x9a6a3a, 0x5a5a62, 0xc08a50), &[]),
        draw(&BOW, wood, &[('w', 0xe8e8e8)]),
        draw(&ARROW, (0xb0b0b8, 0x6a6a72, 0xe0e0e8), &[('w', 0xf0f0f0)]),
        draw(&FISH, (0x7aa8c8, 0x3a5a7a, 0xc0e0f0), &[('w', 0x1a1a1a)]),
        draw(&FISH, (0xc8884a, 0x7a4a20, 0xe8b070), &[('w', 0x1a1a1a)]),
        draw(&ROD, wood, &[('w', 0xd8d8d8), ('e', 0xd83a2a)]),
        draw(&BOAT, wood, &[]),
        draw(&HEART, (0xe8501a, 0x7a1a08, 0xffd060), &[('w', 0xffe890)]),
        draw(&SHARD, (0x5ae8ff, 0x1a8aa8, 0xe0ffff), &[]),
        draw(&FLINT, iron, &[('f', 0x2e2e34), ('F', 0x5c5c66)]),
    ]
}

/// index into the item sprite list for an atlas tile, if it is one
pub fn sprite_index(tile: u8) -> Option<usize> {
    if (t::ITEM0..t::ITEM0 + 18).contains(&tile) {
        Some((tile - t::ITEM0) as usize)
    } else if tile >= t::ITEM1 {
        Some(18 + (tile - t::ITEM1) as usize)
    } else {
        None
    }
}

/// tile of the k-th item sprite: the first 18 sit at ITEM0, the rest from ITEM1
pub fn item_tile(k: usize) -> u8 {
    if k < 18 {
        t::ITEM0 + k as u8
    } else {
        t::ITEM1 + (k - 18) as u8
    }
}

/// opaque pixels of each item sprite (for the 3D extruded item models)
pub fn item_masks() -> &'static Vec<[[bool; TILE]; TILE]> {
    static M: std::sync::OnceLock<Vec<[[bool; TILE]; TILE]>> = std::sync::OnceLock::new();
    M.get_or_init(|| item_sprites().iter().map(|t| {
        let mut m = [[false; TILE]; TILE];
        for y in 0..TILE {
            for x in 0..TILE {
                m[y][x] = t[y][x][3] > 0;
            }
        }
        m
    }).collect())
}

/// wooden door: vertical boards in a frame; the upper half has a little four-pane window
fn door_tiles() -> ([[[u8; 4]; TILE]; TILE], [[[u8; 4]; TILE]; TILE], [[[u8; 4]; TILE]; TILE]) {
    // a 16 x 32 picture of the whole door
    let mut full = [[[0u8; 4]; TILE]; TILE * 2];
    let board = [0x8a5c34u32, 0x7e5330, 0x94643a, 0x83572f];
    for y in 0..TILE * 2 {
        for x in 0..TILE {
            let frame = x <= 1 || x >= 14 || y <= 1 || y >= 30 || y == 15 || y == 16;
            let n = hash(x as i32, y as i32, 4401) * 0.12 - 0.06;
            let mut c = if frame {
                mul(rgb(0x5a3a20), 1.0 + n)
            } else {
                let b = board[(x / 3) % 4];
                let seam = x % 3 == 2;
                mul(rgb(b), if seam { 0.78 } else { 1.0 + n })
            };
            // window in the upper half
            let win = (3..=12).contains(&x) && (4..=12).contains(&y);
            if win {
                let mullion = x == 7 || x == 8 || y == 8;
                c = if x == 3 || x == 12 || y == 4 || y == 12 || mullion {
                    mul(rgb(0x5a3a20), 1.0 + n)
                } else {
                    let g = 0.55 + 0.25 * ((x + y) % 5 == 0) as i32 as f32;
                    [0.62 * g + 0.2, 0.78 * g + 0.15, 0.9 * g + 0.1]
                };
            }
            // iron handle and hinges
            if (x == 12 && (19..=21).contains(&y)) || (x == 11 && y == 20) {
                c = rgb(0x2a2a2e);
            }
            if x <= 2 && (y == 4 || y == 5 || y == 26 || y == 27) {
                c = rgb(0x3a3a40);
            }
            full[y][x] = px(c, 255);
        }
    }
    let mut lo = [[[0u8; 4]; TILE]; TILE];
    let mut hi = [[[0u8; 4]; TILE]; TILE];
    for y in 0..TILE {
        hi[y] = full[y];
        lo[y] = full[y + TILE];
    }
    // icon: the whole door squeezed into the middle of a transparent tile
    let mut icon = [[[0u8; 4]; TILE]; TILE];
    for y in 0..TILE {
        for x in 4..12 {
            icon[y][x] = full[y * 2][(x - 4) * 2];
        }
    }
    (lo, hi, icon)
}

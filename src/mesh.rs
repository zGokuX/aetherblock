// Lighting (sky + coloured block light flood fill) and chunk meshing:
// smooth light, ambient occlusion, bushy 3D leaf tufts.
use crate::atlas::{tile_uv, PER_ROW};
use crate::blocks::*;
use crate::world::{idx, CH, CW};
use std::collections::VecDeque;
use std::sync::Arc;

const RW: usize = CW * 3; // 48
const RN: usize = RW * RW * CH;

#[inline]
fn ridx(x: usize, y: usize, z: usize) -> usize {
    (y * RW + z) * RW + x
}

pub struct MeshData {
    pub opaque_v: Vec<f32>,
    pub opaque_i: Vec<u32>,
    pub water_v: Vec<f32>,
    pub water_i: Vec<u32>,
    /// world positions of door bottoms (doors are drawn animated, not meshed)
    pub doors: Vec<[i32; 3]>,
}

/// x y z | u v | sky ao flags face | r g b
pub const VERT_FLOATS: usize = 12;

pub const F_WAVE: f32 = 1.0;
pub const F_EMISSIVE: f32 = 2.0;
pub const F_WATER_TOP: f32 = 4.0;
pub const F_FOLIAGE: f32 = 8.0;
pub const F_LAVA: f32 = 16.0;
/// flames: the shader steps through the fire tile's animation frames
pub const F_FIRE: f32 = 128.0;

struct Tables {
    opaque: [bool; 256],
    filter: [u8; 256],
    emit: [[u8; 3]; 256],
}

fn tables() -> Tables {
    let mut t = Tables { opaque: [false; 256], filter: [0; 256], emit: [[0; 3]; 256] };
    for i in 0..NUM_BLOCKS {
        let d = &BLOCKS[i];
        t.opaque[i] = d.opaque;
        t.filter[i] = d.filter;
        if d.light > 0 {
            let c = light_color(i as u8);
            for k in 0..3 {
                t.emit[i][k] = (d.light as f32 * c[k]).round().clamp(0.0, 15.0) as u8;
            }
        }
    }
    t
}

/// chunks: 3x3 neighbourhood, index (dz+1)*3 + (dx+1)
pub fn build(chunks: &[Arc<Vec<u8>>; 9], cx: i32, cz: i32) -> (MeshData, Vec<u8>) {
    let tb = tables();
    let mut reg = vec![0u8; RN];
    for (ci, c) in chunks.iter().enumerate() {
        let ox = (ci % 3) * CW;
        let oz = (ci / 3) * CW;
        for y in 0..CH {
            for z in 0..CW {
                let src = idx(0, y, z);
                let dst = ridx(ox, y, oz + z);
                reg[dst..dst + CW].copy_from_slice(&c[src..src + CW]);
            }
        }
    }

    // highest non-air layer in the region: everything above is open sky
    let mut top = 0usize;
    for y in (0..CH).rev() {
        let row = &reg[ridx(0, y, 0)..ridx(0, y, 0) + RW * RW];
        if row.iter().any(|&b| b != AIR) {
            top = y;
            break;
        }
    }
    let ytop = (top + 2).min(CH); // exclusive bound of the interesting range

    // ---- sky light ----
    let mut sky = vec![0u8; RN];
    for v in sky[ridx(0, ytop.min(CH - 1), 0)..].iter_mut() {
        *v = 15;
    }
    let mut q: VecDeque<u32> = VecDeque::with_capacity(1 << 16);
    for z in 0..RW {
        for x in 0..RW {
            let mut l: i32 = 15;
            for y in (0..ytop).rev() {
                let i = ridx(x, y, z);
                let b = reg[i] as usize;
                if tb.opaque[b] {
                    break;
                }
                l -= tb.filter[b] as i32;
                if l <= 0 {
                    break;
                }
                sky[i] = l as u8;
            }
        }
    }
    for y in 0..ytop {
        for z in 0..RW {
            for x in 0..RW {
                let i = ridx(x, y, z);
                let l = sky[i];
                if l < 2 {
                    continue;
                }
                let mut border = false;
                if x > 0 && sky[i - 1] + 1 < l { border = true; }
                if x + 1 < RW && sky[i + 1] + 1 < l { border = true; }
                if z > 0 && sky[i - RW] + 1 < l { border = true; }
                if z + 1 < RW && sky[i + RW] + 1 < l { border = true; }
                if y > 0 && sky[i - RW * RW] + 1 < l { border = true; }
                if border {
                    q.push_back(i as u32);
                }
            }
        }
    }
    flood(&mut sky, &reg, &tb, &mut q);

    // ---- coloured block light (3 channels) ----
    let mut blk: [Vec<u8>; 3] = [vec![0u8; RN], vec![0u8; RN], vec![0u8; RN]];
    for (k, ch) in blk.iter_mut().enumerate() {
        for i in 0..ridx(0, ytop.min(CH - 1), 0) {
            let e = tb.emit[reg[i] as usize][k];
            if e > 0 {
                ch[i] = e;
                q.push_back(i as u32);
            }
        }
        flood(ch, &reg, &tb, &mut q);
    }

    // ---- mesh ----
    let mut m = MeshData { opaque_v: Vec::with_capacity(80000), opaque_i: Vec::with_capacity(50000), water_v: Vec::new(), water_i: Vec::new(), doors: Vec::new() };
    let ctx = Ctx { reg: &reg, sky: &sky, blk: &blk, tb: &tb };
    let wx0 = (cx * CW as i32) as f32;
    let wz0 = (cz * CW as i32) as f32;
    for y in 0..ytop {
        for z in CW..2 * CW {
            for x in CW..2 * CW {
                let b = reg[ridx(x, y, z)];
                if b == AIR {
                    continue;
                }
                let d = def(b);
                let wp = [wx0 + (x - CW) as f32, y as f32, wz0 + (z - CW) as f32];
                match d.shape {
                    Shape::Cube => {
                        let mut exposed = false;
                        for f in 0..6 {
                            let nb = ctx.block_at(x, y, z, f);
                            if tb.opaque[nb as usize] {
                                continue;
                            }
                            if nb == b && !d.wave {
                                continue;
                            }
                            if nb != b {
                                exposed = true;
                            }
                            let tile = match f {
                                2 => d.tex[0],
                                3 => d.tex[2],
                                _ => d.tex[1],
                            };
                            let mut flags = 0.0;
                            if d.wave {
                                flags += F_WAVE + F_FOLIAGE;
                            }
                            if tile_emissive(tile) {
                                flags += F_EMISSIVE;
                            }
                            ctx.face(&mut m.opaque_v, &mut m.opaque_i, x, y, z, wp, f, tile, flags, 1.0);
                        }
                        if exposed {
                            if let Some(tt) = tuft_tile(b) {
                                ctx.tufts(&mut m.opaque_v, &mut m.opaque_i, x, y, z, wp, b, tt);
                            }
                        }
                    }
                    Shape::Liquid => {
                        let (kind, level) = liquid(b).unwrap_or((0, 8));
                        let above = if y + 1 < CH { reg[ridx(x, y + 1, z)] } else { AIR };
                        let above_same = liquid(above).map(|l| l.0 == kind).unwrap_or(false);
                        let hgt = |lv: u8, k: u8| if k == 0 { (lv as f32 / 8.0 * 0.875).max(0.12) } else { (lv as f32 / 4.0 * 0.875).max(0.2) };
                        let top_h = if above_same { 1.0 } else { hgt(level, kind) };
                        let lava = kind == 1;
                        for f in 0..6 {
                            let nb = ctx.block_at(x, y, z, f);
                            if tb.opaque[nb as usize] {
                                continue;
                            }
                            if let Some((nk, nl)) = liquid(nb) {
                                if nk == kind {
                                    // only show a step where the neighbour is lower
                                    if f == 2 || f == 3 {
                                        continue;
                                    }
                                    let nabove = ctx.block_at_off(x, y, z, N[f][0], 1, N[f][2]);
                                    let n_full = liquid(nabove).map(|l| l.0 == kind).unwrap_or(false);
                                    let nh = if n_full { 1.0 } else { hgt(nl, nk) };
                                    if nh >= top_h - 0.01 {
                                        continue;
                                    }
                                }
                            }
                            if f == 3 && def(nb).solid {
                                continue;
                            }
                            if lava {
                                ctx.face(&mut m.opaque_v, &mut m.opaque_i, x, y, z, wp, f, d.tex[1], F_EMISSIVE + F_LAVA, top_h);
                            } else {
                                let flags = if f == 2 && !above_same { F_WATER_TOP } else { 0.0 };
                                ctx.face(&mut m.water_v, &mut m.water_i, x, y, z, wp, f, d.tex[1], flags, top_h);
                            }
                        }
                    }
                    Shape::Model if is_door(b) => {
                        if !door_info(b).2 {
                            m.doors.push([wp[0] as i32, wp[1] as i32, wp[2] as i32]);
                        }
                    }
                    Shape::Model => {
                        ctx.model(&mut m.opaque_v, &mut m.opaque_i, x, y, z, wp, b, d);
                    }
                    Shape::Cross => {
                        ctx.cross(&mut m.opaque_v, &mut m.opaque_i, x, y, z, wp, b, d);
                    }
                    Shape::Air => {}
                }
            }
        }
    }

    // gameplay light of the centre chunk: sky << 4 | brightest block channel
    let mut light = vec![0u8; CW * CW * CH];
    for y in 0..CH {
        for z in 0..CW {
            for x in 0..CW {
                let i = ridx(x + CW, y, z + CW);
                let bl = blk[0][i].max(blk[1][i]).max(blk[2][i]);
                light[idx(x, y, z)] = (sky[i] << 4) | bl;
            }
        }
    }
    (m, light)
}

fn flood(l: &mut [u8], reg: &[u8], tb: &Tables, q: &mut VecDeque<u32>) {
    while let Some(i) = q.pop_front() {
        let i = i as usize;
        let lv = l[i];
        if lv <= 1 {
            continue;
        }
        let x = i % RW;
        let z = (i / RW) % RW;
        let y = i / (RW * RW);
        let mut try_n = |n: usize| {
            let b = reg[n] as usize;
            if tb.opaque[b] {
                return;
            }
            let nl = lv as i32 - 1 - tb.filter[b] as i32;
            if nl > l[n] as i32 {
                l[n] = nl as u8;
                q.push_back(n as u32);
            }
        };
        if x > 0 { try_n(i - 1); }
        if x + 1 < RW { try_n(i + 1); }
        if z > 0 { try_n(i - RW); }
        if z + 1 < RW { try_n(i + RW); }
        if y > 0 { try_n(i - RW * RW); }
        if y + 1 < CH { try_n(i + RW * RW); }
    }
}

// face order: +X, -X, +Y, -Y, +Z, -Z
const N: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
const U: [[i32; 3]; 6] = [[0, 0, 1], [0, 0, 1], [1, 0, 0], [1, 0, 0], [1, 0, 0], [1, 0, 0]];
const V: [[i32; 3]; 6] = [[0, 1, 0], [0, 1, 0], [0, 0, 1], [0, 0, 1], [0, 1, 0], [0, 1, 0]];
const FLIP: [bool; 6] = [true, false, true, false, false, true];
const SHADE: [f32; 6] = [0.86, 0.86, 1.0, 0.62, 0.76, 0.76];

struct Ctx<'a> {
    reg: &'a [u8],
    sky: &'a [u8],
    blk: &'a [Vec<u8>; 3],
    tb: &'a Tables,
}

#[derive(Clone, Copy)]
struct Sample {
    opaque: bool,
    sky: u8,
    rgb: [u8; 3],
}

fn hashf(a: i32, b: i32, c: i32) -> f32 {
    (crate::terrain::hash3(a, b, c, 777) & 0xffff) as f32 / 65535.0
}

impl<'a> Ctx<'a> {
    fn block_at(&self, x: usize, y: usize, z: usize, f: usize) -> u8 {
        let ny = y as i32 + N[f][1];
        if ny < 0 {
            return STONE;
        }
        if ny >= CH as i32 {
            return AIR;
        }
        let nx = (x as i32 + N[f][0]) as usize;
        let nz = (z as i32 + N[f][2]) as usize;
        self.reg[ridx(nx, ny as usize, nz)]
    }

    fn block_at_off(&self, x: usize, y: usize, z: usize, dx: i32, dy: i32, dz: i32) -> u8 {
        let ny = y as i32 + dy;
        if ny < 0 {
            return STONE;
        }
        if ny >= CH as i32 {
            return AIR;
        }
        self.reg[ridx((x as i32 + dx) as usize, ny as usize, (z as i32 + dz) as usize)]
    }

    #[allow(clippy::too_many_arguments)]
    fn model(&self, vb: &mut Vec<f32>, ib: &mut Vec<u32>, x: usize, y: usize, z: usize, wp: [f32; 3], id: u8, d: &BlockDef) {
        let light = self.light_at(x as i32, y as i32, z as i32);
        // a little extra light from above so models aren't too dark on their own cell
        let up = self.light_at(x as i32, y as i32 + 1, z as i32);
        let mut sky = light.0.max(up.0 * 0.9);
        let mut rgb = light.1;
        if is_structure(id) {
            // roofs and chimneys block light inside their own cell: light them from around
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let l = self.light_at(x as i32 + dx, y as i32, z as i32 + dz);
                sky = sky.max(l.0 * 0.92);
                for k in 0..3 {
                    rgb[k] = rgb[k].max(l.1[k] * 0.92);
                }
            }
        }
        for (pos, uv, f, em) in crate::models::quads(id) {
            let base = (vb.len() / VERT_FLOATS) as u32;
            let mut flags = if em { F_EMISSIVE } else { 0.0 };
            for k in 0..4 {
                let p = pos[k];
                let mut fl = flags;
                if d.wave && p[1] > 0.3 {
                    fl += F_WAVE;
                }
                vb.extend_from_slice(&[wp[0] + p[0], wp[1] + p[1], wp[2] + p[2], uv[k][0], uv[k][1], sky, SHADE[f], fl, f as f32, rgb[0], rgb[1], rgb[2]]);
            }
            flags += 0.0;
            let _ = flags;
            ib.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    #[inline]
    fn sample(&self, x: i32, y: i32, z: i32) -> Sample {
        if x < 0 || z < 0 || x >= RW as i32 || z >= RW as i32 || y < 0 {
            return Sample { opaque: true, sky: 0, rgb: [0; 3] };
        }
        if y >= CH as i32 {
            return Sample { opaque: false, sky: 15, rgb: [0; 3] };
        }
        let i = ridx(x as usize, y as usize, z as usize);
        Sample { opaque: self.tb.opaque[self.reg[i] as usize], sky: self.sky[i], rgb: [self.blk[0][i], self.blk[1][i], self.blk[2][i]] }
    }

    #[allow(clippy::too_many_arguments)]
    fn face(&self, vb: &mut Vec<f32>, ib: &mut Vec<u32>, x: usize, y: usize, z: usize, wp: [f32; 3], f: usize, tile: u8, flags: f32, height: f32) {
        let n = N[f];
        let u = U[f];
        let v = V[f];
        let base_i = (vb.len() / VERT_FLOATS) as u32;
        let (tu, tv) = tile_uv(tile);
        let ts = 1.0 / PER_ROW as f32;
        let eps = 1.0 / 4096.0;
        let px = x as i32 + n[0];
        let py = y as i32 + n[1];
        let pz = z as i32 + n[2];
        let mut aos = [0f32; 4];
        let corners = [(0, 0), (1, 0), (1, 1), (0, 1)];
        let c0 = self.sample(px, py, pz);
        for (k, &(cu, cv)) in corners.iter().enumerate() {
            let su = if cu == 0 { -1 } else { 1 };
            let sv = if cv == 0 { -1 } else { 1 };
            let c1 = self.sample(px + u[0] * su, py + u[1] * su, pz + u[2] * su);
            let c2 = self.sample(px + v[0] * sv, py + v[1] * sv, pz + v[2] * sv);
            let c3 = self.sample(px + u[0] * su + v[0] * sv, py + u[1] * su + v[1] * sv, pz + u[2] * su + v[2] * sv);
            let ao_lvl = if c1.opaque && c2.opaque { 0 } else { 3 - (c1.opaque as i32 + c2.opaque as i32 + c3.opaque as i32) };
            let ao = [0.38, 0.6, 0.8, 1.0][ao_lvl as usize];
            let mut s = c0.sky as f32;
            let mut col = [c0.rgb[0] as f32, c0.rgb[1] as f32, c0.rgb[2] as f32];
            let mut cnt = 1.0;
            let mut add = |c: &Sample| {
                s += c.sky as f32;
                for k in 0..3 {
                    col[k] += c.rgb[k] as f32;
                }
                cnt += 1.0;
            };
            if !c1.opaque { add(&c1); }
            if !c2.opaque { add(&c2); }
            if !c3.opaque && !(c1.opaque && c2.opaque) { add(&c3); }
            aos[k] = ao;
            let nf = [n[0].max(0) as f32, n[1].max(0) as f32, n[2].max(0) as f32];
            let mut pos = [wp[0], wp[1], wp[2]];
            for a in 0..3 {
                pos[a] += nf[a] + u[a] as f32 * cu as f32 + v[a] as f32 * cv as f32;
            }
            if height < 1.0 && (f == 2 || v[1] == 1 && cv == 1) {
                pos[1] = wp[1] + height;
            }
            let (uu, vv) = if f == 2 || f == 3 {
                (cu as f32, cv as f32)
            } else {
                let vy = if height < 1.0 && cv == 1 { height } else { cv as f32 };
                (cu as f32, 1.0 - vy)
            };
            let uu = tu + eps + uu * (ts - 2.0 * eps);
            let vv = tv + eps + vv * (ts - 2.0 * eps);
            vb.extend_from_slice(&[
                pos[0], pos[1], pos[2], uu, vv,
                s / cnt / 15.0, ao * SHADE[f], flags, f as f32,
                col[0] / cnt / 15.0, col[1] / cnt / 15.0, col[2] / cnt / 15.0,
            ]);
        }
        let flip_diag = aos[0] + aos[2] < aos[1] + aos[3];
        let tri: [u32; 6] = if !flip_diag { [0, 1, 2, 0, 2, 3] } else { [1, 2, 3, 1, 3, 0] };
        if FLIP[f] {
            for k in (0..6).step_by(3) {
                ib.extend_from_slice(&[base_i + tri[k], base_i + tri[k + 2], base_i + tri[k + 1]]);
            }
        } else {
            for k in 0..6 {
                ib.push(base_i + tri[k]);
            }
        }
    }

    /// emits a double-sided quad from 4 corners
    #[allow(clippy::too_many_arguments)]
    fn quad2(vb: &mut Vec<f32>, ib: &mut Vec<u32>, p: [[f32; 3]; 4], tile: u8, flip_u: bool, light: (f32, [f32; 3]), shade: f32, flags: f32, face: f32, top_wave_only: bool) {
        let (tu, tv) = tile_uv(tile);
        let ts = 1.0 / PER_ROW as f32;
        let eps = 1.0 / 4096.0;
        let uvs = [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)];
        let base = (vb.len() / VERT_FLOATS) as u32;
        for k in 0..4 {
            let (mut u, v) = uvs[k];
            if flip_u {
                u = 1.0 - u;
            }
            let mut fl = flags;
            if top_wave_only && v > 0.5 && fl >= F_WAVE && (fl as i32 & 1) == 1 {
                fl -= F_WAVE; // bottom vertices of plants stay planted
            }
            vb.extend_from_slice(&[
                p[k][0], p[k][1], p[k][2],
                tu + eps + u * (ts - 2.0 * eps), tv + eps + v * (ts - 2.0 * eps),
                light.0, shade, fl, face, light.1[0], light.1[1], light.1[2],
            ]);
        }
        ib.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        ib.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    }

    fn light_at(&self, x: i32, y: i32, z: i32) -> (f32, [f32; 3]) {
        let s = self.sample(x, y, z);
        (s.sky as f32 / 15.0, [s.rgb[0] as f32 / 15.0, s.rgb[1] as f32 / 15.0, s.rgb[2] as f32 / 15.0])
    }

    #[allow(clippy::too_many_arguments)]
    fn cross(&self, vb: &mut Vec<f32>, ib: &mut Vec<u32>, x: usize, y: usize, z: usize, wp: [f32; 3], id: u8, d: &BlockDef) {
        let light = self.light_at(x as i32, y as i32, z as i32);
        let tile = d.tex[1];
        let mut flags = if tile_emissive(tile) { F_EMISSIVE } else { 0.0 };
        if d.wave {
            flags += F_WAVE;
        }
        let h = crate::terrain::hash2(wp[0] as i32 + wp[1] as i32 * 31, wp[2] as i32, 1234);
        if id == FIRE {
            let flags = flags + F_FIRE;
            // a ring of flames just inside the block's sides plus two crossed sheets, a bit taller
            // than the block; full light so they glow in the dark
            let lit = (1.0, [1.0, 1.0, 1.0]);
            let (x0, z0, y0) = (wp[0], wp[2], wp[1]);
            // nothing to stand on: the flames lie flat on the sides of what is burning next to them
            let below = self.block_at(x, y, z, 3);
            if !def(below).solid {
                let hugs = |b: u8| def(b).solid || crate::fire::burns(b).is_some();
                let (o, lean) = (0.97, 0.12);
                let top = y0 + 1.02;
                let mut any = false;
                for f in [0usize, 1, 4, 5] {
                    if !hugs(self.block_at(x, y, z, f)) {
                        continue;
                    }
                    any = true;
                    let q = match f {
                        0 => [[x0 + o, y0, z0 + 1.0], [x0 + o, y0, z0], [x0 + o - lean, top, z0], [x0 + o - lean, top, z0 + 1.0]],
                        1 => [[x0 + 1.0 - o, y0, z0], [x0 + 1.0 - o, y0, z0 + 1.0], [x0 + 1.0 - o + lean, top, z0 + 1.0], [x0 + 1.0 - o + lean, top, z0]],
                        4 => [[x0, y0, z0 + o], [x0 + 1.0, y0, z0 + o], [x0 + 1.0, top, z0 + o - lean], [x0, top, z0 + o - lean]],
                        _ => [[x0 + 1.0, y0, z0 + 1.0 - o], [x0, y0, z0 + 1.0 - o], [x0, top, z0 + 1.0 - o + lean], [x0 + 1.0, top, z0 + 1.0 - o + lean]],
                    };
                    Self::quad2(vb, ib, q, tile, false, lit, 1.0, flags, 6.0, true);
                }
                if any {
                    let _ = light;
                    return;
                }
            }
            let top = y0 + 1.15 + ((h & 255) as f32 / 255.0) * 0.25;
            let (a, b) = (0.12, 0.88);
            let sides = [
                [[x0 + a, y0, z0], [x0 + a, y0, z0 + 1.0], [x0 + a + 0.05, top, z0 + 1.0], [x0 + a + 0.05, top, z0]],
                [[x0 + b, y0, z0 + 1.0], [x0 + b, y0, z0], [x0 + b - 0.05, top, z0], [x0 + b - 0.05, top, z0 + 1.0]],
                [[x0 + 1.0, y0, z0 + a], [x0, y0, z0 + a], [x0, top, z0 + a + 0.05], [x0 + 1.0, top, z0 + a + 0.05]],
                [[x0, y0, z0 + b], [x0 + 1.0, y0, z0 + b], [x0 + 1.0, top, z0 + b - 0.05], [x0, top, z0 + b - 0.05]],
            ];
            for (k, q) in sides.iter().enumerate() {
                Self::quad2(vb, ib, *q, tile, k % 2 == 1, lit, 1.0, flags, 6.0, true);
            }
            Self::quad2(vb, ib, [[x0 + 0.1, y0, z0 + 0.1], [x0 + 0.9, y0, z0 + 0.9], [x0 + 0.9, top, z0 + 0.9], [x0 + 0.1, top, z0 + 0.1]], tile, false, lit, 1.0, flags, 6.0, true);
            Self::quad2(vb, ib, [[x0 + 0.1, y0, z0 + 0.9], [x0 + 0.9, y0, z0 + 0.1], [x0 + 0.9, top, z0 + 0.1], [x0 + 0.1, top, z0 + 0.9]], tile, true, lit, 1.0, flags, 6.0, true);
            let _ = light;
            return;
        }
        let small = matches!(id, TORCH);
        let (jx, jz) = if small || id == STALACTITE || id == STALAGMITE {
            (0.0, 0.0)
        } else {
            (((h & 255) as f32 / 255.0 - 0.5) * 0.3, (((h >> 8) & 255) as f32 / 255.0 - 0.5) * 0.3)
        };
        let (a, b) = if small { (0.3, 0.7) } else { (0.12, 0.88) };
        let hgt = if small { 0.85 } else { 1.0 };
        let cx = wp[0] + jx;
        let cz = wp[2] + jz;
        let y0 = wp[1];
        let y1 = wp[1] + hgt;
        if id == TALL_GRASS || id == DEAD_BUSH {
            // three planes at 60 degrees: looks full from every side
            let ang0 = ((h >> 16) & 255) as f32 / 255.0 * 3.14;
            let (ccx, ccz) = (wp[0] + 0.5 + jx, wp[2] + 0.5 + jz);
            for k in 0..3 {
                let a = ang0 + k as f32 * 1.047;
                let (dx, dz) = (a.cos() * 0.52, a.sin() * 0.52);
                let hh = y1 - (k as f32) * 0.07;
                Self::quad2(vb, ib, [[ccx - dx, y0, ccz - dz], [ccx + dx, y0, ccz + dz], [ccx + dx, hh, ccz + dz], [ccx - dx, hh, ccz - dz]], tile, k == 1, light, 0.95, flags, 6.0, true);
            }
            return;
        }
        Self::quad2(vb, ib, [[cx + a, y0, wp[2] + a + jz], [cx + b, y0, wp[2] + b + jz], [cx + b, y1, wp[2] + b + jz], [cx + a, y1, wp[2] + a + jz]], tile, false, light, 0.95, flags, 6.0, true);
        Self::quad2(vb, ib, [[cx + a, y0, cz + b], [cx + b, y0, cz + a], [cx + b, y1, cz + a], [cx + a, y1, cz + b]], tile, true, light, 0.95, flags, 6.0, true);
    }

    /// Bushy leaves: quads that stick out of the block surface plus crossed planes.
    #[allow(clippy::too_many_arguments)]
    fn tufts(&self, vb: &mut Vec<f32>, ib: &mut Vec<u32>, x: usize, y: usize, z: usize, wp: [f32; 3], id: u8, tile: u8) {
        let emissive = tile_emissive(tile);
        let flags = F_WAVE + F_FOLIAGE + if emissive { F_EMISSIVE } else { 0.0 };
        let c = [wp[0] + 0.5, wp[1] + 0.5, wp[2] + 0.5];
        let (wx, wy, wz) = (wp[0] as i32, wp[1] as i32, wp[2] as i32);
        for f in 0..6 {
            let nb = self.block_at(x, y, z, f);
            if nb == id || self.tb.opaque[nb as usize] {
                continue;
            }
            let n = N[f];
            let u = U[f];
            let v = V[f];
            let light = self.light_at(x as i32 + n[0], y as i32 + n[1], z as i32 + n[2]);
            let r0 = hashf(wx * 3 + f as i32, wy, wz);
            let r1 = hashf(wx, wy * 5 + f as i32, wz);
            let off = 0.42 + r0 * 0.2;
            let size = 0.72 + r1 * 0.22;
            let ju = (r0 - 0.5) * 0.3;
            let jv = (r1 - 0.5) * 0.3;
            let center = [
                c[0] + n[0] as f32 * off + u[0] as f32 * ju + v[0] as f32 * jv,
                c[1] + n[1] as f32 * off + u[1] as f32 * ju + v[1] as f32 * jv,
                c[2] + n[2] as f32 * off + u[2] as f32 * ju + v[2] as f32 * jv,
            ];
            let mut p = [[0f32; 3]; 4];
            for (k, (su, sv)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().enumerate() {
                for a in 0..3 {
                    p[k][a] = center[a] + u[a] as f32 * su * size + v[a] as f32 * sv * size;
                }
            }
            // tilt slightly outward for a rounder silhouette
            let shade = SHADE[f] * 0.96;
            Self::quad2(vb, ib, p, tile, r0 > 0.5, light, shade, flags, f as f32, false);
        }
        // crossed inner planes, bigger than the block
        if hashf(wx, wy, wz) < 0.65 {
            let light = self.light_at(x as i32, y as i32 + 1, z as i32);
            let s = 0.85;
            let yo = 0.55;
            let a = hashf(wx + 7, wy, wz) * 1.57;
            let (ca, sa) = (a.cos() * s, a.sin() * s);
            Self::quad2(vb, ib, [[c[0] - ca, c[1] - yo, c[2] - sa], [c[0] + ca, c[1] - yo, c[2] + sa], [c[0] + ca, c[1] + yo, c[2] + sa], [c[0] - ca, c[1] + yo, c[2] - sa]], tile, false, light, 0.9, flags, 6.0, false);
            Self::quad2(vb, ib, [[c[0] - sa, c[1] - yo, c[2] + ca], [c[0] + sa, c[1] - yo, c[2] - ca], [c[0] + sa, c[1] + yo, c[2] - ca], [c[0] - sa, c[1] + yo, c[2] + ca]], tile, true, light, 0.9, flags, 6.0, false);
        }
    }
}

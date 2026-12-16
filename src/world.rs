// World storage: chunk columns, block access, raycasting, saving.
use crate::blocks::*;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;

pub const CW: usize = 16;
pub const CH: usize = 256;
pub const CHUNK_VOL: usize = CW * CW * CH;

#[inline]
pub fn idx(x: usize, y: usize, z: usize) -> usize {
    (y * CW + z) * CW + x
}

pub struct ChunkSlot {
    pub blocks: Option<Arc<Vec<u8>>>,
    /// packed light (sky << 4 | block) for this chunk, produced by the mesher
    pub light: Option<Arc<Vec<u8>>>,
    pub version: u32,
    pub meshed_version: u32,
    pub gen_pending: bool,
    pub mesh_pending: bool,
    pub modified: bool,
    pub urgent: bool,
}

impl ChunkSlot {
    pub fn new() -> Self {
        ChunkSlot {
            blocks: None,
            light: None,
            version: 1,
            meshed_version: 0,
            gen_pending: false,
            mesh_pending: false,
            modified: false,
            urgent: false,
        }
    }
}

pub struct World {
    pub chunks: HashMap<(i32, i32), ChunkSlot>,
    /// chunks the player changed (kept even when unloaded, saved to disk)
    pub saved: HashMap<(i32, i32), Arc<Vec<u8>>>,
    pub seed: u64,
}

pub fn chunk_of(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(CW as i32), z.div_euclid(CW as i32))
}

pub struct Hit {
    pub pos: [i32; 3],
    pub normal: [i32; 3],
    pub block: BlockId,
}

impl World {
    pub fn new(seed: u64) -> Self {
        World { chunks: HashMap::new(), saved: HashMap::new(), seed }
    }

    /// None when the chunk isn't loaded
    pub fn get(&self, x: i32, y: i32, z: i32) -> Option<BlockId> {
        if y < 0 {
            return Some(BEDROCK);
        }
        if y >= CH as i32 {
            return Some(AIR);
        }
        let (cx, cz) = chunk_of(x, z);
        let slot = self.chunks.get(&(cx, cz))?;
        let b = slot.blocks.as_ref()?;
        let lx = x.rem_euclid(CW as i32) as usize;
        let lz = z.rem_euclid(CW as i32) as usize;
        Some(b[idx(lx, y as usize, lz)])
    }

    pub fn block(&self, x: i32, y: i32, z: i32) -> BlockId {
        self.get(x, y, z).unwrap_or(AIR)
    }

    pub fn light(&self, x: i32, y: i32, z: i32) -> (f32, f32) {
        if y >= CH as i32 {
            return (1.0, 0.0);
        }
        if y < 0 {
            return (0.0, 0.0);
        }
        let (cx, cz) = chunk_of(x, z);
        if let Some(l) = self.chunks.get(&(cx, cz)).and_then(|s| s.light.as_ref()) {
            let lx = x.rem_euclid(CW as i32) as usize;
            let lz = z.rem_euclid(CW as i32) as usize;
            let v = l[idx(lx, y as usize, lz)];
            ((v >> 4) as f32 / 15.0, (v & 15) as f32 / 15.0)
        } else {
            (1.0, 0.0)
        }
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, id: BlockId) -> bool {
        if y < 1 || y >= CH as i32 {
            return false;
        }
        let (cx, cz) = chunk_of(x, z);
        let lx = x.rem_euclid(CW as i32) as usize;
        let lz = z.rem_euclid(CW as i32) as usize;
        {
            let Some(slot) = self.chunks.get_mut(&(cx, cz)) else { return false };
            let Some(b) = slot.blocks.as_mut() else { return false };
            Arc::make_mut(b)[idx(lx, y as usize, lz)] = id;
            slot.modified = true;
            let snapshot = b.clone();
            self.saved.insert((cx, cz), snapshot);
        }
        // light can travel 15 blocks, so neighbours may need a remesh too
        for dz in -1..=1 {
            for dx in -1..=1 {
                let near_x = (dx == -1 && lx < 15) || (dx == 1 && lx > 0) || dx == 0;
                let near_z = (dz == -1 && lz < 15) || (dz == 1 && lz > 0) || dz == 0;
                if !(near_x && near_z) {
                    continue;
                }
                if let Some(s) = self.chunks.get_mut(&(cx + dx, cz + dz)) {
                    s.version += 1;
                    s.urgent = true;
                }
            }
        }
        true
    }

    /// Amanatides & Woo voxel traversal
    pub fn raycast(&self, o: [f32; 3], d: [f32; 3], max: f32) -> Option<Hit> {
        let mut p = [o[0].floor() as i32, o[1].floor() as i32, o[2].floor() as i32];
        let mut step = [0i32; 3];
        let mut tmax = [f32::INFINITY; 3];
        let mut tdelta = [f32::INFINITY; 3];
        for i in 0..3 {
            if d[i] > 0.0 {
                step[i] = 1;
                tmax[i] = ((p[i] as f32 + 1.0) - o[i]) / d[i];
                tdelta[i] = 1.0 / d[i];
            } else if d[i] < 0.0 {
                step[i] = -1;
                tmax[i] = (o[i] - p[i] as f32) / -d[i];
                tdelta[i] = -1.0 / d[i];
            }
        }
        let mut normal = [0i32; 3];
        let mut t = 0.0;
        while t <= max {
            let b = self.block(p[0], p[1], p[2]);
            let s = def(b).shape;
            if s == crate::blocks::Shape::Cube || s == crate::blocks::Shape::Cross {
                return Some(Hit { pos: p, normal, block: b });
            }
            let axis = if tmax[0] < tmax[1] {
                if tmax[0] < tmax[2] { 0 } else { 2 }
            } else if tmax[1] < tmax[2] {
                1
            } else {
                2
            };
            t = tmax[axis];
            tmax[axis] += tdelta[axis];
            p[axis] += step[axis];
            normal = [0; 3];
            normal[axis] = -step[axis];
        }
        None
    }
}

// ---------- save / load ----------

pub struct SaveData {
    pub seed: u64,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub time: f32,
    pub hotbar: [u8; 9],
    pub flying: bool,
    pub chunks: Vec<((i32, i32), Vec<u8>)>,
}

const MAGIC: &[u8; 8] = b"AETHBLK3";

pub fn save_path() -> std::path::PathBuf {
    let mut p = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    p.push("aetherblock_world.dat");
    p
}

pub fn write_save(s: &SaveData) -> std::io::Result<()> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&s.seed.to_le_bytes());
    for v in s.pos {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&s.yaw.to_le_bytes());
    out.extend_from_slice(&s.pitch.to_le_bytes());
    out.extend_from_slice(&s.time.to_le_bytes());
    out.extend_from_slice(&s.hotbar);
    out.push(s.flying as u8);
    out.extend_from_slice(&(s.chunks.len() as u32).to_le_bytes());
    for ((cx, cz), b) in &s.chunks {
        out.extend_from_slice(&cx.to_le_bytes());
        out.extend_from_slice(&cz.to_le_bytes());
        // run-length encoding
        let mut rle = Vec::new();
        let mut i = 0;
        while i < b.len() {
            let v = b[i];
            let mut n = 1;
            while i + n < b.len() && b[i + n] == v && n < 255 {
                n += 1;
            }
            rle.push(n as u8);
            rle.push(v);
            i += n;
        }
        out.extend_from_slice(&(rle.len() as u32).to_le_bytes());
        out.extend_from_slice(&rle);
    }
    let path = save_path();
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&out)?;
    drop(f);
    std::fs::rename(tmp, path)
}

pub fn read_save() -> Option<SaveData> {
    let mut f = std::fs::File::open(save_path()).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let mut r = Reader { b: &buf, p: 0 };
    if r.take(8)? != MAGIC {
        return None;
    }
    let seed = u64::from_le_bytes(r.take(8)?.try_into().ok()?);
    let pos = [r.f32()?, r.f32()?, r.f32()?];
    let yaw = r.f32()?;
    let pitch = r.f32()?;
    let time = r.f32()?;
    let hotbar: [u8; 9] = r.take(9)?.try_into().ok()?;
    let flying = r.take(1)?[0] != 0;
    let n = r.u32()?;
    let mut chunks = Vec::new();
    for _ in 0..n {
        let cx = r.u32()? as i32;
        let cz = r.u32()? as i32;
        let len = r.u32()? as usize;
        let rle = r.take(len)?;
        let mut b = Vec::with_capacity(CHUNK_VOL);
        for pair in rle.chunks(2) {
            for _ in 0..pair[0] {
                b.push(pair[1]);
            }
        }
        if b.len() == CHUNK_VOL {
            chunks.push(((cx, cz), b));
        }
    }
    Some(SaveData { seed, pos, yaw, pitch, time, hotbar, flying, chunks })
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.p + n > self.b.len() {
            return None;
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Some(s)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn f32(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
}

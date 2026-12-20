// World storage: chunk columns, block access, raycasting, saving.
use crate::blocks::*;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;

pub const CW: usize = 16;
pub const CH: usize = 384;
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
    /// multiplayer host: every block change is recorded here and broadcast
    pub log: Vec<([i32; 3], BlockId)>,
    pub logging: bool,
}

pub fn chunk_of(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(CW as i32), z.div_euclid(CW as i32))
}

#[derive(Clone, Copy)]
pub struct Hit {
    pub pos: [i32; 3],
    pub normal: [i32; 3],
    pub block: BlockId,
}

impl World {
    /// a door is the right-hand leaf of a double door when a matching door stands on its
    /// hinge side (and that one isn't itself a right-hand leaf)
    pub fn door_mirrored(&self, p: [i32; 3]) -> bool {
        let b = self.block(p[0], p[1], p[2]);
        if !is_door(b) {
            return false;
        }
        let (f, _, top) = door_info(b);
        let (ax, az) = door_along(f);
        let same = |q: [i32; 3]| {
            let o = self.block(q[0], q[1], q[2]);
            is_door(o) && door_info(o).0 == f && door_info(o).2 == top
        };
        same([p[0] - ax, p[1], p[2] - az]) && !same([p[0] - 2 * ax, p[1], p[2] - 2 * az])
    }

    /// the other leaf of a double door
    pub fn door_partner(&self, p: [i32; 3]) -> Option<[i32; 3]> {
        let b = self.block(p[0], p[1], p[2]);
        if !is_door(b) {
            return None;
        }
        let (ax, az) = door_along(door_info(b).0);
        if self.door_mirrored(p) {
            return Some([p[0] - ax, p[1], p[2] - az]);
        }
        let q = [p[0] + ax, p[1], p[2] + az];
        if self.door_mirrored(q) {
            Some(q)
        } else {
            None
        }
    }

    /// hit / collision box of the block at `p` (block units inside the cell)
    pub fn bounds_at(&self, p: [i32; 3], b: BlockId) -> ([f32; 3], [f32; 3]) {
        if is_door(b) {
            let (f, open, _) = door_info(b);
            let m = crate::models::door_box_m(f, if open { 1.0 } else { 0.0 }, self.door_mirrored(p));
            return ([m.min[0] / 16.0, 0.0, m.min[2] / 16.0], [m.max[0] / 16.0, 1.0, m.max[2] / 16.0]);
        }
        crate::models::bounds(b)
    }

    pub fn new(seed: u64) -> Self {
        World { chunks: HashMap::new(), saved: HashMap::new(), seed, log: Vec::new(), logging: false }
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

    /// is the chunk containing this column generated and loaded?
    pub fn is_loaded(&self, x: i32, z: i32) -> bool {
        self.chunks.get(&chunk_of(x, z)).map(|c| c.blocks.is_some()).unwrap_or(false)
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
            if self.logging {
                self.log.push(([x, y, z], id));
            }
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
            if s == crate::blocks::Shape::Cube {
                return Some(Hit { pos: p, normal, block: b });
            }
            if s == crate::blocks::Shape::Cross || s == crate::blocks::Shape::Model {
                // test the real shape (torches, beds, flowers, spikes...)
                let (mn, mx) = self.bounds_at(p, b);
                let mut t0 = f32::MIN;
                let mut t1 = f32::MAX;
                let mut ax = 0;
                let mut ok = true;
                for i in 0..3 {
                    let lo = p[i] as f32 + mn[i];
                    let hi = p[i] as f32 + mx[i];
                    if d[i].abs() < 1e-8 {
                        if o[i] < lo || o[i] > hi {
                            ok = false;
                        }
                        continue;
                    }
                    let (mut a, mut c) = ((lo - o[i]) / d[i], (hi - o[i]) / d[i]);
                    if a > c {
                        std::mem::swap(&mut a, &mut c);
                    }
                    if a > t0 {
                        t0 = a;
                        ax = i;
                    }
                    t1 = t1.min(c);
                }
                if ok && t0 <= t1 && t1 >= 0.0 && t0 <= max {
                    let mut n = [0i32; 3];
                    n[ax] = if d[ax] > 0.0 { -1 } else { 1 };
                    if t0 < 0.0 {
                        n = normal;
                    }
                    return Some(Hit { pos: p, normal: n, block: b });
                }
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
    pub chunks: Vec<((i32, i32), Arc<Vec<u8>>)>,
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

/// only one save writes at a time (the autosave runs in the background)
static SAVE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn write_save(path: &std::path::Path, s: &SaveData) -> std::io::Result<()> {
    let _guard = SAVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&out)?;
    drop(f);
    std::fs::rename(tmp, path)
}

pub fn read_save(path: &std::path::Path) -> Option<SaveData> {
    let mut f = std::fs::File::open(path).ok()?;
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
        // worlds from v0.3/v0.4 were 256 blocks tall: pad with air on top
        if b.len() == CW * CW * 256 && CHUNK_VOL > b.len() {
            b.resize(CHUNK_VOL, AIR);
        }
        if b.len() == CHUNK_VOL {
            chunks.push(((cx, cz), Arc::new(b)));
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

// ---------- world list (one folder per world) ----------

#[derive(Clone, Debug)]
pub struct WorldInfo {
    pub folder: std::path::PathBuf,
    pub name: String,
    pub seed: u64,
    pub created: u64,
    pub last_played: u64,
    pub mode: String,
}

impl WorldInfo {
    pub fn save_file(&self) -> std::path::PathBuf {
        self.folder.join("world.dat")
    }
    pub fn write_info(&self) {
        let txt = format!("name={}\nseed={}\ncreated={}\nlast_played={}\nmode={}\n", self.name.replace('\n', " "), self.seed, self.created, self.last_played, self.mode);
        let _ = std::fs::write(self.folder.join("info.txt"), txt);
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn worlds_dir() -> std::path::PathBuf {
    let mut p = save_path();
    p.set_file_name("worlds");
    p
}

fn read_info(folder: &std::path::Path) -> Option<WorldInfo> {
    let txt = std::fs::read_to_string(folder.join("info.txt")).ok()?;
    let mut w = WorldInfo { folder: folder.to_path_buf(), name: String::new(), seed: 0, created: 0, last_played: 0, mode: "Creative".into() };
    for line in txt.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k {
                "name" => w.name = v.to_string(),
                "seed" => w.seed = v.parse().unwrap_or(0),
                "created" => w.created = v.parse().unwrap_or(0),
                "last_played" => w.last_played = v.parse().unwrap_or(0),
                "mode" => w.mode = v.to_string(),
                _ => {}
            }
        }
    }
    if w.name.is_empty() {
        w.name = folder.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    }
    Some(w)
}

/// all worlds, most recently played first. Imports the old single-world save once.
pub fn list_worlds() -> Vec<WorldInfo> {
    let dir = worlds_dir();
    let _ = std::fs::create_dir_all(&dir);
    let legacy = save_path();
    if legacy.exists() {
        if let Some(s) = read_save(&legacy) {
            let w = create_world("My World", s.seed);
            let _ = std::fs::rename(&legacy, w.save_file());
        } else {
            let _ = std::fs::remove_file(&legacy);
        }
    }
    let mut out: Vec<WorldInfo> = std::fs::read_dir(&dir)
        .map(|rd| rd.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).filter_map(|e| read_info(&e.path())).collect())
        .unwrap_or_default();
    out.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(b.created.cmp(&a.created)));
    out
}

pub fn create_world(name: &str, seed: u64) -> WorldInfo {
    let dir = worlds_dir();
    let mut slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if slug.trim_matches('_').is_empty() {
        slug = "world".into();
    }
    let mut folder = dir.join(&slug);
    let mut n = 2;
    while folder.exists() {
        folder = dir.join(format!("{}_{}", slug, n));
        n += 1;
    }
    let _ = std::fs::create_dir_all(&folder);
    let t = now_secs();
    let w = WorldInfo { folder, name: name.to_string(), seed, created: t, last_played: t, mode: "Creative".into() };
    w.write_info();
    w
}

pub fn delete_world(w: &WorldInfo) {
    // only ever delete folders inside the worlds directory
    if w.folder.parent() == Some(worlds_dir().as_path()) {
        let _ = std::fs::remove_dir_all(&w.folder);
    }
}

/// "YYYY-MM-DD HH:MM" (UTC) from unix seconds
pub fn format_time(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, rem / 3600, (rem % 3600) / 60)
}

/// seed from user text: numbers are used as-is, words are hashed
pub fn seed_from_text(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(n) = s.parse::<u64>() {
        return Some(n);
    }
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    Some(h % 1_000_000_000_000)
}

/// "just now", "5 minutes ago", "3 days ago"...
pub fn time_ago(secs: u64) -> String {
    let d = now_secs().saturating_sub(secs);
    let (n, unit) = if d < 60 {
        return "just now".into();
    } else if d < 3600 {
        (d / 60, "minute")
    } else if d < 86400 {
        (d / 3600, "hour")
    } else if d < 86400 * 30 {
        (d / 86400, "day")
    } else {
        return format_time(secs)[..10].to_string();
    };
    format!("{} {}{} ago", n, unit, if n == 1 { "" } else { "s" })
}

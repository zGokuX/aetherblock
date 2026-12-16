// Doors: two blocks tall, opened and closed with right-click (villagers open them too).
// They are not part of the chunk meshes: every door near the camera is drawn here each
// frame, so it can swing smoothly between closed and open.
use crate::audio::Sfx;
use crate::blocks::*;
use crate::Stage;
use glam::{Mat4, Vec3};
use std::collections::HashMap;

/// seconds for a full swing
const SWING: f32 = 0.32;

#[derive(Default)]
pub struct Doors {
    /// door bottoms found in each meshed chunk
    pub cells: HashMap<(i32, i32), Vec<[i32; 3]>>,
    /// how open each door is drawn (0 closed .. 1 open) and the state it is heading to
    pub anim: HashMap<[i32; 3], (f32, bool)>,
    /// doors opened by villagers close again after this many seconds
    pub auto_close: HashMap<[i32; 3], f32>,
}

/// facing a door gets when placed by someone looking along `dir`: the leaf ends up on the
/// side of the cell nearest to them
pub fn facing_for(dir: Vec3) -> u8 {
    if dir.x.abs() > dir.z.abs() {
        if dir.x > 0.0 {
            3
        } else {
            1
        }
    } else if dir.z > 0.0 {
        0
    } else {
        2
    }
}

/// facing for a door placed at `p`: line up with a door next to it to make a double door
pub fn facing_at(w: &crate::world::World, p: [i32; 3], dir: Vec3) -> u8 {
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let o = w.block(p[0] + dx, p[1], p[2] + dz);
        if is_door(o) && !door_info(o).2 {
            let g = door_info(o).0;
            let (ax, az) = door_along(g);
            if ax.abs() == dx.abs() && az.abs() == dz.abs() {
                return g;
            }
        }
    }
    facing_for(dir)
}

/// the bottom cell of the door that `p` belongs to
pub fn bottom_of(b: BlockId, p: [i32; 3]) -> [i32; 3] {
    if door_info(b).2 {
        [p[0], p[1] - 1, p[2]]
    } else {
        p
    }
}

impl Stage {
    /// open or close the door at `p` (either half), together with the other leaf of a
    /// double door. `open: None` flips it
    pub(crate) fn toggle_door(&mut self, p: [i32; 3], open: Option<bool>) -> bool {
        let b = self.world.block(p[0], p[1], p[2]);
        if !is_door(b) {
            return false;
        }
        let bot = bottom_of(b, p);
        let is_open = door_info(self.world.block(bot[0], bot[1], bot[2])).1;
        let want = open.unwrap_or(!is_open);
        let partner = self.world.door_partner(bot);
        let a = self.set_door(bot, want);
        let b2 = partner.map(|q| self.set_door(q, want)).unwrap_or(false);
        if a || b2 {
            // one sound for the pair, from between the two leaves
            let at = match partner {
                Some(q) if b2 => q,
                _ => bot,
            };
            self.door_sound(if a { bot } else { at }, want);
            true
        } else {
            false
        }
    }

    /// set one door leaf open or closed; false if it already was
    fn set_door(&mut self, bot: [i32; 3], want: bool) -> bool {
        let b = self.world.block(bot[0], bot[1], bot[2]);
        if !is_door(b) {
            return false;
        }
        let (f, is_open, _) = door_info(b);
        if want == is_open {
            return false;
        }
        let top = [bot[0], bot[1] + 1, bot[2]];
        let lo = door_id(f, want, false);
        let hi = door_id(f, want, true);
        if self.world.set(bot[0], bot[1], bot[2], lo) {
            self.mp_local_set(bot, lo);
        }
        if is_door(self.world.block(top[0], top[1], top[2])) && self.world.set(top[0], top[1], top[2], hi) {
            self.mp_local_set(top, hi);
        }
        // keep the animation going from where it was
        let e = self.doors.anim.entry(bot).or_insert((if is_open { 1.0 } else { 0.0 }, is_open));
        e.1 = want;
        true
    }

    fn door_sound(&mut self, p: [i32; 3], open: bool) {
        let c = Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 1.0, p[2] as f32 + 0.5);
        let d = (c - self.player.eye()).length();
        let vol = (1.0 - d / 24.0).clamp(0.0, 1.0);
        if vol > 0.02 {
            self.audio.play(if open { Sfx::DoorOpen } else { Sfx::DoorClose }, 0.85 * vol);
        }
    }

    /// villager wants through a closed door
    pub(crate) fn villager_door(&mut self, p: [i32; 3]) {
        let b = self.world.block(p[0], p[1], p[2]);
        if !is_door(b) {
            return;
        }
        let bot = bottom_of(b, p);
        if std::env::var("AETHER_DOORLOG").is_ok() {
            eprintln!("DOORLOG villager opens {:?}", bot);
        }
        if self.toggle_door(bot, Some(true)) {
            self.doors.auto_close.insert(bot, 2.5);
        } else if let Some(t) = self.doors.auto_close.get_mut(&bot) {
            *t = t.max(1.5);
        }
    }

    pub(crate) fn update_doors(&mut self, dt: f32) {
        // smooth swing; notice doors changed by someone else (multiplayer) and play their sound
        let eye = self.player.eye();
        let mut changed: Vec<([i32; 3], bool)> = Vec::new();
        let cells: Vec<[i32; 3]> = self
            .doors
            .cells
            .values()
            .flatten()
            .filter(|p| {
                let dx = p[0] as f32 + 0.5 - eye.x;
                let dz = p[2] as f32 + 0.5 - eye.z;
                dx * dx + dz * dz < 64.0 * 64.0
            })
            .copied()
            .collect();
        let mut live = std::collections::HashSet::new();
        for p in cells {
            let b = self.world.block(p[0], p[1], p[2]);
            if !is_door(b) || door_info(b).2 {
                continue;
            }
            live.insert(p);
            let open = door_info(b).1;
            let e = self.doors.anim.entry(p).or_insert((if open { 1.0 } else { 0.0 }, open));
            if e.1 != open {
                e.1 = open;
                changed.push((p, open));
            }
            let target = if open { 1.0 } else { 0.0 };
            let step = dt / SWING;
            e.0 = if e.0 < target { (e.0 + step).min(target) } else { (e.0 - step).max(target) };
        }
        self.doors.anim.retain(|k, _| live.contains(k));
        for (p, open) in changed {
            self.door_sound(p, open);
        }
        // villagers' doors close behind them
        let mut close = Vec::new();
        for (p, t) in self.doors.auto_close.iter_mut() {
            *t -= dt;
            if *t <= 0.0 {
                close.push(*p);
            }
        }
        for p in close {
            let c = Vec3::new(p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 0.5);
            let near = self.ents.list.iter().any(|e| (e.pos - c).length() < 1.6) || (self.player.pos - c).length() < 1.6;
            if near {
                self.doors.auto_close.insert(p, 0.6);
            } else {
                self.doors.auto_close.remove(&p);
                self.toggle_door(p, Some(false));
            }
        }
    }

    /// geometry of every door near the camera (block vertex format)
    pub(crate) fn door_geometry(&self, eye: Vec3, v: &mut Vec<f32>, ix: &mut Vec<u32>) {
        for (p, (a, _)) in self.doors.anim.iter() {
            let c = Vec3::new(p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 0.5);
            if (c - eye).length_squared() > 64.0 * 64.0 || v.len() > 250_000 {
                continue;
            }
            let b = self.world.block(p[0], p[1], p[2]);
            if !is_door(b) {
                continue;
            }
            let (f, _, _) = door_info(b);
            let k = a * a * (3.0 - 2.0 * a); // ease in/out
            // the right-hand leaf of a double door hinges on the other side and swings the other way
            let mirrored = self.world.door_mirrored(*p);
            let hinge = Vec3::new(if mirrored { 14.5 / 16.0 } else { 1.5 / 16.0 }, 0.0, 1.5 / 16.0);
            let swing = if mirrored { k } else { -k };
            let m = Mat4::from_translation(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32))
                * Mat4::from_translation(Vec3::new(0.5, 0.0, 0.5))
                * Mat4::from_rotation_y(-(f as f32) * std::f32::consts::FRAC_PI_2)
                * Mat4::from_translation(Vec3::new(-0.5, 0.0, -0.5))
                * Mat4::from_translation(hinge)
                * Mat4::from_rotation_y(swing * std::f32::consts::FRAC_PI_2)
                * Mat4::from_translation(-hinge);
            let l0 = self.world.light(p[0], p[1], p[2]);
            let l1 = self.world.light(p[0], p[1] + 1, p[2]);
            // mirror the picture too, so both handles meet in the middle
            let m = if mirrored { m * Mat4::from_translation(Vec3::new(1.0, 0.0, 0.0)) * Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)) } else { m };
            for half in 0..2 {
                let l = if half == 0 { l0 } else { l1 };
                let tile = if half == 0 { t::DOOR_LOW } else { t::DOOR_TOP };
                leaf_half(&m, half as f32, tile, l, mirrored, v, ix);
            }
        }
    }
}

/// one half (1 block tall) of the leaf: 16 x 16 x 3 px box in door space
fn leaf_half(m: &Mat4, y0: f32, tile: u8, light: (f32, f32), flip: bool, v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let (tu, tv) = crate::atlas::tile_uv(tile);
    let ts = 1.0 / crate::atlas::PER_ROW as f32;
    let e = 0.02 * ts;
    let th = 3.0 / 16.0;
    let (x0, x1, y1, z0, z1) = (0.0f32, 1.0f32, y0 + 1.0, 0.0f32, th);
    let bl = light.1;
    // (corners, uv rect as fractions of the tile: u0 v0 u1 v1)
    let faces: [([[f32; 3]; 4], [f32; 4]); 6] = [
        ([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], [0.0, 1.0, 1.0, 0.0]), // +Z
        ([[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]], [1.0, 1.0, 0.0, 0.0]), // -Z (mirrored)
        ([[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]], [0.85, 1.0, 1.0, 0.0]), // +X edge
        ([[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]], [0.0, 1.0, 0.15, 0.0]), // -X edge
        ([[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]], [0.0, 0.0, 1.0, 0.15]), // top
        ([[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]], [0.0, 0.85, 1.0, 1.0]), // bottom
    ];
    for (k, (cs, r)) in faces.iter().enumerate() {
        let pw: Vec<Vec3> = cs.iter().map(|c| m.transform_point3(Vec3::from(*c))).collect();
        // a mirrored transform flips the winding: keep the normal pointing outwards
        let n = (pw[1] - pw[0]).cross(pw[3] - pw[0]).normalize_or_zero() * if flip { -1.0 } else { 1.0 };
        // nearest axis for the shader's face index / shading
        let (face, shade) = if n.y > 0.7 {
            (2.0, 1.0)
        } else if n.y < -0.7 {
            (3.0, 0.6)
        } else if n.x.abs() > n.z.abs() {
            (if n.x > 0.0 { 0.0 } else { 1.0 }, 0.85)
        } else {
            (if n.z > 0.0 { 4.0 } else { 5.0 }, 0.75)
        };
        let uvs = [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])];
        let base = (v.len() / 12) as u32;
        for i in 0..4 {
            let u = tu + e + uvs[i].0 * (ts - 2.0 * e);
            let vv = tv + e + uvs[i].1 * (ts - 2.0 * e);
            v.extend_from_slice(&[pw[i].x, pw[i].y, pw[i].z, u, vv, light.0, shade, 0.0, face, bl, bl * 0.8, bl * 0.6]);
        }
        let _ = k;
        if flip {
            ix.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        } else {
            ix.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
}

// Player movement & collision.
use crate::blocks::*;
use crate::world::World;
use glam::Vec3;

pub const HALF_W: f32 = 0.3;
pub const HEIGHT: f32 = 1.8;
pub const EYE: f32 = 1.62;

pub struct Player {
    pub pos: Vec3, // feet
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub flying: bool,
    pub in_water: bool,
    pub head_in_water: bool,
    pub in_lava: bool,
    /// bumped into a wall horizontally during the last update
    pub hit_wall: bool,
    /// climb one-block steps by walking into them (else only half steps: slabs, stairs)
    pub auto_jump: bool,
    /// already overlapping a door leaf (e.g. it was closed on us): let us walk out
    inside_door: bool,
    pub head_in_lava: bool,
    pub bob: f32,
    pub fall_start: f32,
    pub land_shake: f32,
    pub step_smooth: f32,
    /// riding: (walk speed, gallop speed, jump speed) of the mount
    pub mount: Option<(f32, f32, f32)>,
    /// sitting in a boat: floats on water, slow on land
    pub boat: bool,
    /// riding: how much higher the rider sits than a standing player
    pub seat: f32,
}

#[derive(Default, Clone, Copy)]
pub struct Input {
    pub fwd: f32,
    pub right: f32,
    pub jump: bool,
    pub down: bool,
    pub sprint: bool,
}

fn solid_at(w: &World, x: i32, y: i32, z: i32) -> bool {
    match w.get(x, y, z) {
        Some(b) => def(b).solid,
        None => true, // unloaded: treat as wall
    }
}

impl Player {
    pub fn new(pos: Vec3) -> Self {
        Player {
            pos,
            vel: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            flying: false,
            in_water: false,
            head_in_water: false,
            in_lava: false,
            hit_wall: false,
            auto_jump: true,
            inside_door: false,
            head_in_lava: false,
            bob: 0.0,
            fall_start: pos.y,
            land_shake: 0.0,
            step_smooth: 0.0,
            mount: None,
            boat: false,
            seat: 0.0,
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::new(0.0, EYE + self.seat, 0.0)
    }

    pub fn look_dir(&self) -> Vec3 {
        Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }

    fn collides(&self, w: &World, p: Vec3) -> bool {
        let x0 = (p.x - HALF_W).floor() as i32;
        let x1 = (p.x + HALF_W).floor() as i32;
        let y0 = p.y.floor() as i32;
        let y1 = (p.y + HEIGHT).floor() as i32;
        let z0 = (p.z - HALF_W).floor() as i32;
        let z1 = (p.z + HALF_W).floor() as i32;
        for y in y0..=y1 {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    if let Some(b) = w.get(x, y, z) {
                        if is_slab(b) || is_wall(b) {
                            if self.hits_box(p, [x, y, z], w.bounds_at([x, y, z], b)) {
                                return true;
                            }
                            continue;
                        }
                        if is_door(b) {
                            // doors only block where the leaf actually is
                            if def(b).solid && !self.inside_door && self.hits_box(p, [x, y, z], w.bounds_at([x, y, z], b)) {
                                return true;
                            }
                            continue;
                        }
                    }
                    if solid_at(w, x, y, z) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn hits_box(&self, p: Vec3, c: [i32; 3], bx: ([f32; 3], [f32; 3])) -> bool {
        let (mn, mx) = bx;
        p.x + HALF_W > c[0] as f32 + mn[0] && p.x - HALF_W < c[0] as f32 + mx[0]
            && p.y + HEIGHT > c[1] as f32 + mn[1] && p.y < c[1] as f32 + mx[1]
            && p.z + HALF_W > c[2] as f32 + mn[2] && p.z - HALF_W < c[2] as f32 + mx[2]
    }

    /// would a door leaf in this state (closed) overlap the player?
    pub fn intersects_door(&self, c: [i32; 3], closed_id: BlockId) -> bool {
        self.hits_box(self.pos, c, crate::models::bounds(closed_id))
    }

    pub fn intersects_block(&self, b: [i32; 3]) -> bool {
        let p = self.pos;
        p.x + HALF_W > b[0] as f32 && p.x - HALF_W < b[0] as f32 + 1.0
            && p.y + HEIGHT > b[1] as f32 && p.y < b[1] as f32 + 1.0
            && p.z + HALF_W > b[2] as f32 && p.z - HALF_W < b[2] as f32 + 1.0
    }

    /// returns fall damage-ish landing intensity (for camera shake / particles)
    pub fn update(&mut self, w: &World, inp: Input, dt: f32) -> f32 {
        self.inside_door = false;
        if self.collides(w, self.pos) {
            self.inside_door = true;
            if self.collides(w, self.pos) {
                self.inside_door = false; // stuck in something else, not a door
            }
        }
        let feet = w.block(self.pos.x.floor() as i32, (self.pos.y + 0.3).floor() as i32, self.pos.z.floor() as i32);
        let head = w.block(self.pos.x.floor() as i32, (self.pos.y + EYE).floor() as i32, self.pos.z.floor() as i32);
        self.in_lava = is_lava(feet);
        self.head_in_lava = is_lava(head);
        self.in_water = liquid(feet).is_some();
        self.head_in_water = is_water(head);

        let fwd = Vec3::new(self.yaw.sin(), 0.0, -self.yaw.cos());
        let right = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
        let mut wish = fwd * inp.fwd + right * inp.right;
        if wish.length_squared() > 1.0 {
            wish = wish.normalize();
        }

        if self.boat {
            // a boat: rows over water (the hull sits a little under the surface), drags on land
            let wb = w.block(self.pos.x.floor() as i32, (self.pos.y + 0.35).floor() as i32, self.pos.z.floor() as i32);
            let below = w.block(self.pos.x.floor() as i32, (self.pos.y - 0.2).floor() as i32, self.pos.z.floor() as i32);
            let on_water = is_water(wb) || is_water(below);
            let speed = if !on_water { 1.2 } else if inp.sprint { 7.5 } else { 5.0 };
            let target = wish * speed;
            let k = 1.0 - (-(if on_water { 1.6 } else { 6.0 }) * dt).exp();
            self.vel.x += (target.x - self.vel.x) * k;
            self.vel.z += (target.z - self.vel.z) * k;
            if is_water(wb) {
                self.vel.y = (self.vel.y + 18.0 * dt).min(2.0);
            } else if is_water(below) {
                self.vel.y *= (-8.0 * dt).exp();
                self.vel.y -= 2.0 * dt;
            } else {
                self.vel.y = (self.vel.y - 26.0 * dt).max(-30.0);
            }
            self.vel.y *= (-3.0 * dt).exp();
            self.in_water = false;
            self.head_in_water = false;
        } else if self.flying {
            let speed = if inp.sprint { 28.0 } else { 11.0 };
            let mut target = wish * speed;
            target.y = if inp.jump { speed * 0.8 } else if inp.down { -speed * 0.8 } else { 0.0 };
            let k = 1.0 - (-10.0 * dt).exp();
            self.vel += (target - self.vel) * k;
        } else if self.in_water {
            let speed = if self.in_lava { 1.6 } else if inp.sprint { 5.0 } else { 3.4 };
            let target = wish * speed;
            let k = 1.0 - (-6.0 * dt).exp();
            self.vel.x += (target.x - self.vel.x) * k;
            self.vel.z += (target.z - self.vel.z) * k;
            self.vel.y -= 9.0 * dt;
            if inp.jump {
                self.vel.y += 26.0 * dt;
            }
            self.vel.y = self.vel.y.clamp(-4.0, 4.5);
            self.vel.y *= (-1.5 * dt).exp();
            // swimming against a wall at the surface: climb out onto the bank
            if inp.jump && self.hit_wall && !self.head_in_water && wish.length_squared() > 0.01 {
                self.vel.y = self.vel.y.max(8.6);
            }
        } else {
            let (walk, run, jump) = self.mount.unwrap_or((4.6, 7.2, 9.3));
            let speed = if inp.sprint { run } else { walk };
            let target = wish * speed;
            let accel = if self.on_ground { if self.mount.is_some() { 7.0 } else { 16.0 } } else { 3.5 };
            let k = 1.0 - (-accel * dt).exp();
            self.vel.x += (target.x - self.vel.x) * k;
            self.vel.z += (target.z - self.vel.z) * k;
            self.vel.y -= 30.0 * dt;
            self.vel.y = self.vel.y.max(-60.0);
            if inp.jump && self.on_ground {
                self.vel.y = jump;
                self.on_ground = false;
            }
        }

        // integrate with collision, per axis, in small steps
        let was_ground = self.on_ground;
        let vel_y_before = self.vel.y;
        // cobwebs hold you back
        let web = feet == COBWEB || head == COBWEB || w.block(self.pos.x.floor() as i32, (self.pos.y + 1.0).floor() as i32, self.pos.z.floor() as i32) == COBWEB;
        if web && !self.flying {
            self.vel *= 0.25f32.powf(dt * 10.0);
            self.vel.y = self.vel.y.max(-1.5);
        }
        let mut remaining = self.vel * dt;
        let steps = (remaining.abs().max_element() / 0.35).ceil().max(1.0) as i32;
        let step = remaining / steps as f32;
        self.on_ground = false;
        self.hit_wall = false;
        for _ in 0..steps {
            for axis in [1usize, 0, 2] {
                let d = step[axis];
                if d == 0.0 {
                    continue;
                }
                let mut np = self.pos;
                np[axis] += d;
                if self.collides(w, np) {
                    if axis != 1 {
                        self.hit_wall = true;
                    }
                    // auto step-up for 1-high ledges while walking on ground (or swimming)
                    if axis != 1 && (was_ground || self.on_ground || self.in_water) && !self.flying {
                        let mut up = np;
                        up.y = self.pos.y.floor() + 1.0 + 0.001;
                        let max_step = if self.auto_jump || self.mount.is_some() || self.in_water { 1.01 } else { 0.55 };
                        if up.y - self.pos.y <= max_step && !self.collides(w, up) && !self.collides(w, Vec3::new(self.pos.x, up.y, self.pos.z)) {
                            self.step_smooth -= up.y - self.pos.y;
                            self.pos = up;
                            continue;
                        }
                    }
                    // slide to contact
                    let mut lo = 0.0;
                    let mut hi = 1.0;
                    for _ in 0..8 {
                        let mid = (lo + hi) * 0.5;
                        let mut tp = self.pos;
                        tp[axis] += d * mid;
                        if self.collides(w, tp) { hi = mid; } else { lo = mid; }
                    }
                    self.pos[axis] += d * lo;
                    if axis == 1 && d < 0.0 {
                        self.on_ground = true;
                    }
                    self.vel[axis] = 0.0;
                    remaining[axis] = 0.0;
                } else {
                    self.pos = np;
                }
            }
        }
        let _ = remaining;

        // landing
        let mut impact = 0.0;
        if self.on_ground && !was_ground && !self.in_water {
            impact = (-vel_y_before - 8.0).max(0.0);
            self.land_shake = (impact * 0.02).min(0.25);
        }
        self.land_shake *= (-8.0 * dt).exp();
        self.step_smooth *= (-14.0 * dt).exp();

        // view bobbing
        let hs = Vec3::new(self.vel.x, 0.0, self.vel.z).length();
        if self.on_ground && hs > 0.5 {
            self.bob += dt * hs * 1.6;
        }

        if self.pos.y < -20.0 {
            self.pos.y = 360.0;
            self.vel = Vec3::ZERO;
        }
        impact
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{idx, ChunkSlot, CH, CW};
    use std::sync::Arc;

    fn world_with_pool(depth: i32) -> World {
        let mut w = World::new(1);
        for cz in -1..=1 {
            for cx in -1..=1 {
                let mut b = vec![AIR; CW * CW * CH];
                for z in 0..CW {
                    for x in 0..CW {
                        for y in 0..10 {
                            b[idx(x, y, z)] = STONE;
                        }
                    }
                }
                let mut s = ChunkSlot::new();
                s.blocks = Some(Arc::new(b));
                w.chunks.insert((cx, cz), s);
            }
        }
        for y in (10 - depth)..10 {
            w.set(8, y, 8, WATER);
        }
        w
    }

    #[test]
    fn walks_out_of_a_closed_door() {
        let mut w = world_with_pool(0);
        // closed door (leaf on the -Z side of the cell) with the player standing in the leaf
        w.set(8, 10, 8, door_id(0, false, false));
        w.set(8, 11, 8, door_id(0, false, true));
        let mut p = Player::new(Vec3::new(8.5, 10.0, 8.1));
        p.yaw = 0.0; // facing -Z, out through the door
        let inp = Input { fwd: -1.0, right: 0.0, jump: false, down: false, sprint: false };
        for _ in 0..120 {
            p.update(&w, inp, 1.0 / 60.0);
        }
        assert!(p.pos.z > 8.9, "should be able to back out of the door: {:?}", p.pos);
        // standing just inside the doorway (not in the leaf) is fine
        let mut q = Player::new(Vec3::new(8.5, 10.0, 8.6));
        q.update(&w, Input { fwd: 0.0, right: 0.0, jump: false, down: false, sprint: false }, 1.0 / 60.0);
        assert!(!q.intersects_door([8, 10, 8], door_id(0, false, false)));
        // walking into a closed door from outside is blocked
        let mut r = Player::new(Vec3::new(8.5, 10.0, 7.0));
        r.yaw = std::f32::consts::PI; // facing +Z
        for _ in 0..120 {
            r.update(&w, Input { fwd: 1.0, right: 0.0, jump: false, down: false, sprint: false }, 1.0 / 60.0);
        }
        assert!(r.pos.z < 8.0, "closed door should block: {:?}", r.pos);
    }

    #[test]
    fn auto_jump_can_be_turned_off() {
        let walk = |auto: bool| {
            let mut w = world_with_pool(0);
            for z in -10..=6 {
                for x in 6..=10 {
                    w.set(x, 10, z, STONE); // a one-block step up to a terrace in front
                }
            }
            let mut p = Player::new(Vec3::new(8.5, 10.0, 8.5));
            p.auto_jump = auto;
            p.yaw = 0.0; // facing -Z
            for _ in 0..180 {
                p.update(&w, Input { fwd: 1.0, right: 0.0, jump: false, down: false, sprint: false }, 1.0 / 60.0);
            }
            p.pos
        };
        let on = walk(true);
        assert!(on.y > 10.9 && on.z < 6.5, "auto-jump climbs the step: {:?}", on);
        let off = walk(false);
        assert!(off.y < 10.1 && off.z > 7.0, "without auto-jump the step blocks: {:?}", off);
    }

    #[test]
    fn climbs_out_of_a_narrow_pool() {
        for depth in [1, 2, 3] {
            let w = world_with_pool(depth);
            let mut p = Player::new(Vec3::new(8.5, (10 - depth) as f32, 8.5));
            p.yaw = std::f32::consts::FRAC_PI_2; // facing +X
            let inp = Input { fwd: 1.0, right: 0.0, jump: true, down: false, sprint: false };
            let mut out = false;
            for _ in 0..600 {
                p.update(&w, inp, 1.0 / 60.0);
                if p.pos.y >= 10.0 && p.pos.x > 9.0 {
                    out = true;
                    break;
                }
            }
            assert!(out, "stuck in a {}-deep pool at {:?}", depth, p.pos);
        }
    }
}

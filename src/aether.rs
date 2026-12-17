// Portals to the Aether: stand in a portal block for a moment and you are carried to the
// floating islands (a far-off region of the same world, see terrain::AETHER_X). A portal back
// is made next to where you arrive. Falling off the islands drops you back home.
use crate::blocks::*;
use crate::terrain::{in_aether, AETHER_X};
use crate::Stage;
use glam::Vec3;

#[derive(Default)]
pub struct Portal {
    /// how long we have been standing in a portal
    pub inside: f32,
    pub cooldown: f32,
    /// travelling: (where to, going up to the Aether, seconds waited)
    pub pending: Option<(Vec3, bool, f32)>,
    /// land exactly at the target (test hooks)
    pub exact: bool,
}

impl Stage {
    pub fn portal_tick(&mut self, dt: f32) {
        self.portal.cooldown = (self.portal.cooldown - dt).max(0.0);
        if let Some((to, up, waited)) = self.portal.pending {
            self.portal_arrive(to, up, waited + dt);
            return;
        }
        if !self.spawned || self.vit.dead {
            return;
        }
        let p = self.player.pos;
        let feet = self.world.block(p.x.floor() as i32, (p.y + 0.2).floor() as i32, p.z.floor() as i32);
        let head = self.world.block(p.x.floor() as i32, (p.y + 1.4).floor() as i32, p.z.floor() as i32);
        let inside = feet == PORTAL || head == PORTAL;
        if inside && self.portal.cooldown <= 0.0 && self.riding.is_none() {
            if self.portal.inside == 0.0 {
                self.audio.play(crate::audio::Sfx::Whoosh, 0.6);
            }
            self.portal.inside += dt;
            if self.portal.inside > 1.4 {
                let up = !in_aether(p.x);
                let to = Vec3::new(p.x + if up { AETHER_X as f32 } else { -(AETHER_X as f32) }, p.y, p.z);
                self.portal.pending = Some((to, up, 0.0));
                self.portal.inside = 0.0;
            }
        } else {
            if !inside {
                // stepping out resets the cooldown wait
            }
            self.portal.inside = (self.portal.inside - dt * 2.0).max(0.0);
        }
        // fell off an island: back down to the world below
        if in_aether(p.x) && p.y < 60.0 && !self.player.flying && self.portal.pending.is_none() {
            self.portal.pending = Some((Vec3::new(p.x - AETHER_X as f32, p.y, p.z), false, 0.0));
            self.say("You fell from the Aether...");
        }
    }

    /// wait until the ground at the other end exists, then put us there (and a way back)
    fn portal_arrive(&mut self, to: Vec3, up: bool, waited: f32) {
        let (x, z) = (to.x.floor() as i32, to.z.floor() as i32);
        // hold still high above while the ground loads
        self.player.pos = Vec3::new(to.x, 300.0, to.z);
        self.player.vel = Vec3::ZERO;
        self.portal.pending = Some((to, up, waited));
        let ready = (-1..=1).all(|dz| (-1..=1).all(|dx| self.world.is_loaded(x + dx * 16, z + dz * 16)));
        if !ready && waited < 20.0 {
            return;
        }
        self.portal.pending = None;
        self.portal.cooldown = 4.0;
        if std::mem::take(&mut self.portal.exact) {
            self.player.pos = to;
            self.vit.fall_peak = to.y;
            return;
        }
        // a place to stand near the target
        let free = |st: &Stage, x: i32, y: i32, z: i32| {
            let b0 = st.world.block(x, y, z);
            let b1 = st.world.block(x, y + 1, z);
            let below = st.world.block(x, y - 1, z);
            !def(b0).solid && !def(b1).solid && liquid(b0).is_none() && def(below).solid && !is_lava(below) && b0 != PORTAL
        };
        let mut spot = None;
        'search: for r in 0..28i32 {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let (sx, sz) = (x + dx, z + dz);
                    // highest standing place in this column
                    for y in (3..crate::world::CH as i32 - 3).rev() {
                        if free(self, sx, y, sz) {
                            spot = Some([sx, y, sz]);
                            break 'search;
                        }
                    }
                }
            }
        }
        let spot = match spot {
            Some(s) => s,
            None => {
                // open sky: a little cloud platform to land on
                let y = if up { 170 } else { 80 };
                for dz in -2..=2 {
                    for dx in -2..=2 {
                        self.set_block_any([x + dx, y - 1, z + dz], CLOUD);
                    }
                }
                [x, y, z]
            }
        };
        self.player.pos = Vec3::new(spot[0] as f32 + 0.5, spot[1] as f32 + 0.01, spot[2] as f32 + 0.5);
        self.player.vel = Vec3::ZERO;
        self.vit.fall_peak = self.player.pos.y;
        // the way back: a portal right beside us (unless there is one already)
        let near_portal = (-3..=3).any(|dz| (-3..=3).any(|dx| (-2..=3).any(|dy| self.world.block(spot[0] + dx, spot[1] + dy, spot[2] + dz) == PORTAL)));
        if !near_portal {
            let mut placed = false;
            for (dx, dz) in [(2, 0), (-2, 0), (0, 2), (0, -2), (2, 2), (-2, -2)] {
                let p = [spot[0] + dx, spot[1], spot[2] + dz];
                let here = self.world.block(p[0], p[1], p[2]);
                if !def(here).solid && liquid(here).is_none() {
                    if !def(self.world.block(p[0], p[1] - 1, p[2])).solid {
                        self.set_block_any([p[0], p[1] - 1, p[2]], OBSIDIAN);
                    }
                    self.set_block_any(p, PORTAL);
                    placed = true;
                    break;
                }
            }
            if !placed {
                self.set_block_any([spot[0] + 1, spot[1], spot[2]], PORTAL);
            }
        }
        self.audio.play(crate::audio::Sfx::Whoosh, 1.0);
        if up {
            self.say("Welcome to the Aether Isles");
            self.achieve(crate::quests::ach::PORTAL);
        } else {
            self.say("Back home");
        }
    }

    /// purple haze while the portal takes hold of you
    pub fn portal_overlay(&self, b: &mut crate::ui::Batch) {
        let (w, h) = self.screen_size;
        let k = if self.portal.pending.is_some() { 1.0 } else { (self.portal.inside / 1.4).min(1.0) };
        if k > 0.0 {
            b.rect(0.0, 0.0, w, h, [0.35, 0.15, 0.6, 0.75 * k]);
            if self.portal.pending.is_some() {
                crate::menu::centered(b, "Travelling...", w * 0.5, h * 0.5, crate::menu::ui_scale(self) * 1.5, [1.0, 0.9, 1.0, 1.0]);
            }
        }
    }
}

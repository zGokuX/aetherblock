// Riding horses and camels: climb on a tame, saddled animal with right click, steer it with the
// movement keys (sprint to gallop, space to jump), Shift to get off. The animal follows the
// rider's position; in multiplayer the host moves it for everyone.
use crate::character::Species;
use crate::mp::Role;
use crate::net::{self, W};
use crate::Stage;
use glam::Vec3;

/// (walk, gallop, jump speed) and how high the rider sits for each mount
pub fn mount_stats(sp: Species) -> ((f32, f32, f32), f32) {
    match sp {
        Species::Camel => ((5.0, 8.4, 9.6), 1.3),
        Species::Boat => ((4.0, 7.0, 0.0), -0.45),
        _ => ((6.2, 11.5, 11.2), 1.02),
    }
}

impl Stage {
    pub fn mount(&mut self, id: u32, sp: Species) {
        let Some(e) = self.ents.get(id) else { return };
        let pos = e.pos;
        let size = if sp == Species::Boat { 1.0 } else { e.size() / if sp == Species::Camel { 1.6 } else { 1.55 } };
        let (stats, seat) = mount_stats(sp);
        self.riding = Some((id, sp));
        self.player.pos = pos;
        self.player.vel = Vec3::ZERO;
        self.player.flying = false;
        self.player.mount = Some(stats);
        self.player.seat = seat * size;
        self.player.boat = sp == Species::Boat;
        if self.mp_role() == Some(Role::Client) {
            self.ents.set_rider(id, Some(u32::MAX));
        }
        self.say(if sp == Species::Boat { "Shift to get out" } else { "Shift to get off" });
    }

    pub fn dismount(&mut self) {
        let Some((id, _)) = self.riding.take() else { return };
        self.player.mount = None;
        self.player.seat = 0.0;
        self.player.boat = false;
        // step off to the side if there is room
        let right = Vec3::new(self.player.yaw.cos(), 0.0, self.player.yaw.sin());
        for off in [right * 1.3, -right * 1.3, Vec3::ZERO] {
            let p = self.player.pos + off + Vec3::new(0.0, 0.05, 0.0);
            let c = [p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32];
            if !crate::blocks::def(self.world.block(c[0], c[1], c[2])).solid && !crate::blocks::def(self.world.block(c[0], c[1] + 1, c[2])).solid {
                self.player.pos = p;
                break;
            }
        }
        match self.mp_role() {
            Some(Role::Client) => {
                self.ents.set_rider(id, None);
                if let Some(m) = &self.mp {
                    let mut w = W::new();
                    w.u8(net::M_ENT_ACT).u32(id).u8(5).u16(0);
                    m.conn.send(w.b);
                }
            }
            _ => self.ents.set_rider(id, None),
        }
    }

    /// keep the mount under the rider (after the creatures were updated)
    pub fn riding_tick(&mut self) {
        let Some((id, _)) = self.riding else { return };
        let alive = self.ents.get(id).map(|e| e.dying <= 0.0).unwrap_or(false);
        if !alive || self.vit.dead || self.player.flying {
            self.dismount();
            return;
        }
        let body = self.gait.body;
        let pos = self.player.pos;
        let hs = Vec3::new(self.player.vel.x, 0.0, self.player.vel.z).length();
        if let Some(e) = self.ents.list.iter_mut().find(|e| e.id == id) {
            e.pos = pos;
            e.yaw = body;
            e.spd = hs;
        }
    }
}

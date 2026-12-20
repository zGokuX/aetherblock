// Survival gameplay on the Stage: damage, healing, air, death and respawn.
use crate::audio::Sfx;
use crate::blocks::*;
use crate::survival::{self, MAX_AIR, MAX_HEALTH};
use crate::{Screen, Stage};
use glam::Vec3;

impl Stage {
    /// called every frame after the player moved (survival only)
    pub(crate) fn survival_tick(&mut self, dt: f32) {
        if !self.survival || !self.spawned {
            return;
        }
        let v = &mut self.vit;
        v.since_hurt += dt;
        v.hurt_flash = (v.hurt_flash - dt * 2.5).max(0.0);
        if v.dead {
            return;
        }
        self.player.flying = false;

        // falling: measured from the highest point of the jump/fall
        let p = &self.player;
        let mut fall_dmg = 0.0;
        if p.on_ground || p.in_water || p.in_lava {
            if self.vit.airborne && p.on_ground && !p.in_water {
                let dist = self.vit.fall_peak - p.pos.y;
                if dist > 3.5 {
                    fall_dmg = (dist - 3.0).floor();
                }
            }
            self.vit.airborne = false;
            self.vit.fall_peak = p.pos.y;
        } else {
            if !self.vit.airborne {
                self.vit.airborne = true;
                self.vit.fall_peak = p.pos.y;
            }
            self.vit.fall_peak = self.vit.fall_peak.max(p.pos.y);
        }
        if fall_dmg > 0.0 {
            self.hurt(fall_dmg, "fell from a high place");
        }

        // fire: standing in flames sets you alight for a few seconds (water puts it out)
        let pp = self.player.pos;
        let mut in_fire = false;
        for (dx, dz) in [(0.0, 0.0), (0.3, 0.0), (-0.3, 0.0), (0.0, 0.3), (0.0, -0.3)] {
            for dy in [0.1, 1.0] {
                if self.world.block((pp.x + dx).floor() as i32, (pp.y + dy).floor() as i32, (pp.z + dz).floor() as i32) == FIRE {
                    in_fire = true;
                }
            }
        }
        if in_fire || self.player.in_lava {
            self.vit.burn = 4.0;
        }
        if self.player.in_water {
            self.vit.burn = 0.0;
        }
        self.vit.burn = (self.vit.burn - dt).max(0.0);
        if self.vit.burn > 0.0 && self.cfg.particles && self.particles.len() < 6500 {
            for _ in 0..2 {
                let at = pp + Vec3::new((self.rand() - 0.5) * 0.7, self.rand() * 1.7, (self.rand() - 0.5) * 0.7);
                let v = Vec3::new((self.rand() - 0.5) * 0.4, 1.2 + self.rand(), (self.rand() - 0.5) * 0.4);
                let mut pt = crate::Particle::new(at, v, 0.35 + self.rand() * 0.3, 0.07 + self.rand() * 0.06, [3.0, 1.3 + self.rand() * 0.7, 0.25, 1.0]);
                pt.gravity = -1.0;
                pt.glow = true;
                self.particles.push(pt);
            }
        }

        // standing in lava / touching cactus, ticks twice a second
        self.vit.tick -= dt;
        if self.vit.tick <= 0.0 {
            self.vit.tick = 0.5;
            if self.player.in_lava {
                self.hurt(3.0, "tried to swim in lava");
            } else if in_fire {
                self.hurt(1.0, "burned to death");
            } else if self.vit.burn > 0.0 {
                self.hurt(0.5, "burned to death");
            }
            let pp = self.player.pos;
            let mut cactus = false;
            for (dx, dz) in [(0.35, 0.0), (-0.35, 0.0), (0.0, 0.35), (0.0, -0.35)] {
                for dy in [0.2, 1.2] {
                    if self.world.block((pp.x + dx).floor() as i32, (pp.y + dy).floor() as i32, (pp.z + dz).floor() as i32) == CACTUS {
                        cactus = true;
                    }
                }
            }
            if cactus {
                self.hurt(1.0, "was pricked to death");
            }
            // breathing
            if self.player.head_in_water {
                self.vit.air = (self.vit.air - 0.5).max(0.0);
                if self.vit.air <= 0.0 {
                    self.hurt(2.0, "drowned");
                }
            }
            if self.player.pos.y < -20.0 {
                self.hurt(4.0, "fell out of the world");
            }
        }
        if !self.player.head_in_water {
            self.vit.air = (self.vit.air + dt * 4.0).min(MAX_AIR);
        }
        // slow natural healing
        if self.vit.since_hurt > 6.0 && self.vit.health < MAX_HEALTH && !self.vit.dead {
            self.vit.health = (self.vit.health + dt * 0.5).min(MAX_HEALTH);
        }
    }

    /// take damage (survival only); `why` is used for the death message
    pub(crate) fn hurt(&mut self, amount: f32, why: &str) {
        if !self.survival || self.vit.dead {
            return;
        }
        let amount = self.armor_absorb(amount, why);
        let died = self.vit.damage(amount);
        self.audio.play(Sfx::Hurt, 0.9);
        self.hand_lag.y += 0.12;
        if died {
            self.die(why);
        }
    }

    fn die(&mut self, why: &str) {
        self.death_msg = format!("You {}", why);
        // everything you carried goes into a grave (or falls to the ground if there is no room)
        let at = self.player.pos + Vec3::new(0.0, 0.8, 0.0);
        let slots = if self.make_grave() { [None; crate::survival::SLOTS] } else { self.inv.slots };
        let armor = self.inv.armor;
        if self.grave_at.is_some() {
            self.death_msg += " - your things wait in a grave where you fell";
        }
        for s in slots.iter().flatten().chain(if self.grave_at.is_none() { armor.iter().flatten() } else { [].iter().flatten() }) {
            let n = self.items.len();
            self.spawn_drop(s.item, s.count, at);
            if let Some(it) = self.items.get_mut(n) {
                it.dur = s.dur;
                it.age = -2.0; // don't fly straight back on respawn
            }
        }
        if let Some(c) = self.inv.cursor.take() {
            self.spawn_drop(c.item, c.count, at);
        }
        self.inv = survival::Inventory::new();
        self.sync_hotbar();
        self.mine = None;
        self.lmb = false;
        self.rmb = false;
        self.screen = Screen::Dead;
        self.grab(false);
    }

    pub(crate) fn respawn(&mut self) {
        let sp = self.spawn_pt.unwrap_or(self.player.pos);
        self.player.pos = sp;
        self.player.vel = Vec3::ZERO;
        self.vit = survival::Vitals::new();
        self.vit.fall_peak = sp.y;
        self.start_playing();
    }
}

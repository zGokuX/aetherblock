// Farming: tilling soil with a hoe, planting seeds and carrots, crops that grow over time
// (faster on wet farmland next to water). The host / singleplayer grows the crops by slowly
// sweeping through the loaded chunks, so planted fields keep growing wherever they are.
use crate::blocks::*;
use crate::mp::Role;
use crate::world::{idx, CH, CW};
use crate::Stage;
use std::collections::HashMap;

/// average seconds per growth stage on wet / dry farmland (three stages to ripe)
const STAGE_WET: f32 = 45.0;
const STAGE_DRY: f32 = 110.0;

#[derive(Default)]
pub struct Farm {
    /// when each chunk was last looked at (world time)
    last: HashMap<(i32, i32), f64>,
    queue: Vec<(i32, i32)>,
    rng: u32,
}

impl Farm {
    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng % 100_000) as f32 / 100_000.0
    }
}

/// water within 4 blocks on the same level (or one below) keeps farmland wet
pub fn water_near(w: &crate::world::World, x: i32, y: i32, z: i32) -> bool {
    for dz in -4..=4 {
        for dx in -4..=4 {
            if is_water(w.block(x + dx, y, z + dz)) {
                return true;
            }
        }
    }
    false
}

impl Stage {
    /// one chunk per frame: crops grow by the time that passed since we last looked
    pub fn farm_tick(&mut self) {
        if self.mp_role() == Some(Role::Client) || !self.spawned {
            return;
        }
        if self.farm.rng == 0 {
            self.farm.rng = 0x9e37_79b9;
        }
        if self.farm.queue.is_empty() {
            self.farm.queue = self.world.chunks.iter().filter(|(_, c)| c.blocks.is_some()).map(|(k, _)| *k).collect();
            if self.farm.queue.is_empty() {
                return;
            }
        }
        let Some(key) = self.farm.queue.pop() else { return };
        let now = self.time;
        let last = self.farm.last.insert(key, now).unwrap_or(now);
        let elapsed = (now - last) as f32;
        let Some(blocks) = self.world.chunks.get(&key).and_then(|c| c.blocks.clone()) else { return };
        // find farmland and crops in this chunk
        let mut crops: Vec<[i32; 3]> = Vec::new();
        let mut soil: Vec<[i32; 3]> = Vec::new();
        for y in 1..CH - 1 {
            let row = &blocks[idx(0, y, 0)..idx(0, y + 1, 0)];
            if !row.iter().any(|&b| is_crop(b) || is_farmland(b)) {
                continue;
            }
            for z in 0..CW {
                for x in 0..CW {
                    let b = row[z * CW + x];
                    let p = [key.0 * CW as i32 + x as i32, y as i32, key.1 * CW as i32 + z as i32];
                    if is_farmland(b) {
                        soil.push(p);
                    } else if is_crop(b) {
                        crops.push(p);
                    }
                }
            }
        }
        if soil.is_empty() && crops.is_empty() {
            return;
        }
        for p in soil {
            let b = self.world.block(p[0], p[1], p[2]);
            let wet = water_near(&self.world, p[0], p[1], p[2]);
            let want = if wet { FARMLAND_WET } else { FARMLAND };
            if want != b {
                self.world.set(p[0], p[1], p[2], want);
            }
            // farmland with nothing planted slowly turns back to dirt
            let above = self.world.block(p[0], p[1] + 1, p[2]);
            if above == AIR && !wet && elapsed > 0.0 && self.farm.rand() < elapsed / 900.0 {
                self.world.set(p[0], p[1], p[2], DIRT);
            }
        }
        if elapsed <= 0.0 {
            return;
        }
        for p in crops {
            let b = self.world.block(p[0], p[1], p[2]);
            let Some((stage, ripe)) = crop_stage(b) else { continue };
            if stage >= 3 {
                continue;
            }
            let below = self.world.block(p[0], p[1] - 1, p[2]);
            if !is_farmland(below) {
                continue;
            }
            let per = if below == FARMLAND_WET { STAGE_WET } else { STAGE_DRY };
            // how many stages it grew while we weren't looking (random, by the elapsed time)
            let mut st = stage;
            let mut t = elapsed;
            while st < 3 && t > 0.0 {
                let step = -per * (1.0 - self.farm.rand()).max(1e-4).ln();
                if step > t {
                    break;
                }
                t -= step;
                st += 1;
            }
            if st != stage {
                let first = if ripe == WHEAT { WHEAT_0 } else { CARROT_0 };
                let nb = if st >= 3 { ripe } else { first + st };
                self.world.set(p[0], p[1], p[2], nb);
            }
        }
    }

    /// right click with a hoe or something to plant; true when it did something
    pub fn farm_use(&mut self, pos: [i32; 3], normal: [i32; 3], held: crate::survival::Item) -> bool {
        use crate::survival::{tool, Tool, CARROT, SEEDS};
        let b = self.world.block(pos[0], pos[1], pos[2]);
        let above = self.world.block(pos[0], pos[1] + 1, pos[2]);
        if tool(held).0 == Tool::Hoe && matches!(b, GRASS | DIRT | PATH | SNOW_GRASS | DEAD_GRASS) && (above == AIR || matches!(above, TALL_GRASS | WITHERED_GRASS)) && normal[1] >= 0 {
            if above != AIR {
                self.set_block_net(pos[0], pos[1] + 1, pos[2], AIR);
            }
            let wet = water_near(&self.world, pos[0], pos[1], pos[2]);
            self.set_block_net(pos[0], pos[1], pos[2], if wet { FARMLAND_WET } else { FARMLAND });
            self.audio.play(crate::audio::Sfx::Step(Mat::Dirt), 0.9);
            self.tool_used();
            return true;
        }
        if (held == SEEDS || held == CARROT) && is_farmland(b) && above == AIR && normal[1] > 0 {
            self.set_block_net(pos[0], pos[1] + 1, pos[2], if held == SEEDS { WHEAT_0 } else { CARROT_0 });
            self.audio.play(crate::audio::Sfx::Place(Mat::Grass), 0.8);
            if self.survival {
                self.inv.consume(self.slot);
                self.sync_hotbar();
            }
            return true;
        }
        false
    }
}

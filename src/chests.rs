// Chests: containers found in structures (filled with loot the first time someone opens
// them) or placed by players (empty). Contents are kept per position and saved with the world.
// In multiplayer the host owns every chest: clients ask for the contents and send them back.
use crate::audio::Sfx;
use crate::blocks::*;
use crate::net::{self, W};
use crate::survival::{self, Item, Stack};
use crate::terrain::Biome;
use crate::{Screen, Stage};
use glam::Vec3;
use std::collections::HashMap;

pub const SLOTS: usize = 27;

pub type Contents = Vec<Option<Stack>>;

#[derive(Default)]
pub struct Chests {
    pub map: HashMap<[i32; 3], Contents>,
    /// the chest whose window is open
    pub open: Option<[i32; 3]>,
    /// multiplayer client: waiting for the host to send this chest
    pub waiting: Option<[i32; 3]>,
    /// furnaces: (seconds of fire left, seconds the last fuel gave, smelting progress)
    pub heat: HashMap<[i32; 3], (f32, f32, f32)>,
    /// client: time until the open furnace is asked for again
    pub refresh: f32,
}

/// furnace slots inside a container
pub const F_IN: usize = 0;
pub const F_FUEL: usize = 1;
pub const F_OUT: usize = 2;

pub fn empty() -> Contents {
    vec![None; SLOTS]
}

pub fn to_text(c: &Contents) -> String {
    let mut v = Vec::new();
    for (i, s) in c.iter().enumerate() {
        if let Some(s) = s {
            v.push(format!("{}:{}:{}:{}", i, s.item, s.count, s.dur));
        }
    }
    v.insert(0, survival::ITEMS_V2.to_string());
    v.join(";")
}

pub fn from_text(t: &str) -> Contents {
    let mut c = empty();
    let v2 = t.starts_with(survival::ITEMS_V2);
    for part in t.split(';') {
        let mut f: Vec<u32> = part.split(':').filter_map(|x| x.parse().ok()).collect();
        if !v2 && f.len() == 4 {
            f[1] = survival::migrate_item(f[1] as Item) as u32;
        }
        // graves hold more than a chest
        if f.len() == 4 && (f[0] as usize) < 64 && f[0] as usize >= c.len() {
            c.resize(f[0] as usize + 1, None);
        }
        if f.len() == 4 && (f[0] as usize) < c.len() && f[2] > 0 {
            let item = f[1] as Item;
            if survival::is_block(item) || survival::sprite_tile(item).is_some() {
                c[f[0] as usize] = Some(Stack { item, count: (f[2] as u16).min(survival::stack_max(item)), dur: f[3] as u16 });
            }
        }
    }
    c
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Loot {
    Village,
    Ruins,
    Volcanic,
    Ancient,
    /// Santa's chests (Christmas event): lots of good things
    Santa,
    /// a present under the trees of Santa's Village
    Gift,
}

fn h(x: i32, y: i32, z: i32, k: u32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (z as u32).wrapping_mul(0xC2B2_AE3D) ^ k.wrapping_mul(0x27D4_EB2F);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 12;
    v = v.wrapping_mul(0x297A_2D39);
    v ^= v >> 15;
    (v & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// the treasure in a chest found in the world (always the same for the same chest)
pub fn generate(kind: Loot, p: [i32; 3], seed: u64) -> Contents {
    use survival::{max_durability, Stack, APPLE, BREAD, COAL, GOLD_INGOT, IRON_INGOT, IRON_PICK, IRON_SWORD, STICK, STONE_PICK, STONE_SWORD, WHEAT_ITEM, WOOD_AXE, WOOD_PICK, AETHER_SHARD};
    let b = |id: BlockId| id as Item;
    // (item, min, max, weight)
    let table: &[(Item, u16, u16, f32)] = match kind {
        Loot::Village => &[
            (BREAD, 1, 3, 3.0),
            (APPLE, 1, 4, 3.0),
            (WHEAT_ITEM, 2, 8, 2.5),
            (b(TORCH), 2, 8, 2.0),
            (b(PLANKS), 3, 10, 2.0),
            (STICK, 2, 6, 2.0),
            (COAL, 1, 4, 1.5),
            (IRON_INGOT, 1, 2, 0.6),
            (WOOD_PICK, 1, 1, 0.5),
            (WOOD_AXE, 1, 1, 0.5),
            (b(DOOR), 1, 1, 0.4),
            (b(FLOWER_POT), 1, 1, 0.4),
        ],
        Loot::Ruins => &[
            (IRON_INGOT, 1, 4, 3.0),
            (GOLD_INGOT, 1, 3, 2.0),
            (COAL, 2, 6, 2.0),
            (AETHER_SHARD, 1, 2, 0.8),
            (STONE_PICK, 1, 1, 1.0),
            (STONE_SWORD, 1, 1, 1.0),
            (IRON_SWORD, 1, 1, 0.4),
            (IRON_PICK, 1, 1, 0.3),
            (BREAD, 1, 2, 1.2),
            (b(LANTERN), 1, 2, 1.0),
            (b(CRACKED_BRICKS), 4, 12, 1.0),
            (b(BOOKSHELF), 1, 1, 0.6),
            (b(TORCH), 2, 6, 1.2),
        ],
        Loot::Volcanic => &[
            (b(OBSIDIAN), 2, 6, 2.5),
            (GOLD_INGOT, 2, 5, 2.5),
            (IRON_INGOT, 1, 4, 2.0),
            (COAL, 4, 10, 2.0),
            (b(MAGMA), 1, 4, 1.2),
            (b(SULFUR), 2, 6, 1.2),
            (AETHER_SHARD, 1, 3, 1.0),
            (IRON_PICK, 1, 1, 0.5),
            (IRON_SWORD, 1, 1, 0.5),
            (b(BASALT), 4, 12, 0.8),
        ],
        Loot::Ancient => &[
            (GOLD_INGOT, 2, 6, 3.0),
            (AETHER_SHARD, 1, 4, 2.0),
            (b(GILDED), 1, 2, 1.0),
            (b(CRYSTAL), 1, 3, 1.2),
            (IRON_SWORD, 1, 1, 0.8),
            (IRON_PICK, 1, 1, 0.8),
            (b(LANTERN), 1, 2, 1.0),
            (IRON_INGOT, 2, 5, 1.5),
        ],
        Loot::Santa => &[
            (survival::ZEPHYRITE, 1, 3, 1.5),
            (survival::ARMOR0 + 8, 1, 1, 0.5),
            (survival::ARMOR0 + 9, 1, 1, 0.5),
            (survival::ARMOR0 + 10, 1, 1, 0.5),
            (survival::ARMOR0 + 11, 1, 1, 0.5),
            (survival::HEART_OF_MAGMA, 1, 1, 0.6),
            (AETHER_SHARD, 4, 12, 2.0),
            (GOLD_INGOT, 4, 10, 2.0),
            (IRON_INGOT, 6, 16, 2.0),
            (IRON_PICK, 1, 1, 1.0),
            (IRON_SWORD, 1, 1, 1.0),
            (survival::BOW, 1, 1, 0.8),
            (survival::ARROW, 16, 32, 1.2),
            (survival::COOKED_CHICKEN, 4, 10, 2.0),
            (BREAD, 4, 10, 1.5),
            (b(GIFT), 1, 3, 1.0),
            (b(XMAS_LEAVES), 4, 12, 1.0),
        ],
        Loot::Gift => &[
            (AETHER_SHARD, 2, 6, 2.0),
            (GOLD_INGOT, 2, 6, 2.0),
            (IRON_INGOT, 3, 8, 2.0),
            (survival::ZEPHYRITE, 1, 1, 0.4),
            (survival::COOKED_CHICKEN, 2, 6, 2.0),
            (BREAD, 2, 6, 1.5),
            (APPLE, 2, 6, 1.5),
            (survival::ARROW, 8, 24, 1.0),
            (b(LANTERN), 1, 3, 1.0),
            (IRON_PICK, 1, 1, 0.4),
            (IRON_SWORD, 1, 1, 0.4),
        ],
    };
    let k = seed as u32 ^ 0xC4E5;
    let (lo, hi) = match kind {
        Loot::Village => (2, 5),
        Loot::Ruins => (3, 7),
        Loot::Volcanic => (3, 7),
        Loot::Ancient => (4, 8),
        Loot::Santa => (7, 12),
        Loot::Gift => (3, 5),
    };
    let n = lo + (h(p[0], p[1], p[2], k) * (hi - lo + 1) as f32) as usize;
    let total: f32 = table.iter().map(|e| e.3).sum();
    let mut c = empty();
    for i in 0..n {
        let mut pick = h(p[0], p[1], p[2], k + 10 + i as u32 * 7) * total;
        let mut e = table[0];
        for t in table {
            if pick < t.3 {
                e = *t;
                break;
            }
            pick -= t.3;
        }
        let count = e.1 + (h(p[0], p[1], p[2], k + 11 + i as u32 * 7) * (e.2 - e.1 + 1) as f32) as u16;
        let mut st = Stack::new(e.0, count.min(e.2).max(1));
        // tools found in old chests are worn
        let max = max_durability(e.0);
        if max > 0 && !matches!(kind, Loot::Santa | Loot::Gift) {
            st.dur = ((max as f32) * (0.3 + 0.6 * h(p[0], p[1], p[2], k + 12 + i as u32))) as u16;
        }
        // a random free slot
        let mut slot = (h(p[0], p[1], p[2], k + 13 + i as u32 * 5) * SLOTS as f32) as usize % SLOTS;
        for _ in 0..SLOTS {
            if c[slot].is_none() {
                break;
            }
            slot = (slot + 1) % SLOTS;
        }
        if c[slot].is_none() {
            c[slot] = Some(st);
        }
    }
    c
}

impl Stage {
    fn loot_kind(&self, p: [i32; 3], b: BlockId) -> Loot {
        if b == ANCIENT_CHEST {
            return Loot::Ancient;
        }
        if b == GIFT {
            return Loot::Gift;
        }
        match self.tgen.column(p[0], p[2]).biome {
            Biome::Deadlands => Loot::Ruins,
            Biome::Volcanic => Loot::Volcanic,
            Biome::SantaLand => Loot::Santa,
            _ => Loot::Village,
        }
    }

    /// contents of a chest, rolling its loot the first time
    pub(crate) fn chest_contents(&mut self, p: [i32; 3]) -> &mut Contents {
        if !self.chests.map.contains_key(&p) {
            let b = self.block_anywhere(p[0], p[1], p[2]);
            let c = if is_furnace(b) { empty() } else { generate(self.loot_kind(p, b), p, self.world.seed) };
            self.chests.map.insert(p, c);
        }
        self.chests.map.get_mut(&p).unwrap()
    }

    pub(crate) fn open_chest(&mut self, p: [i32; 3]) {
        let near = Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 0.5, p[2] as f32 + 0.5);
        if (near - self.player.eye()).length() > 7.0 {
            return;
        }
        self.audio.play(Sfx::DoorOpen, 0.7);
        if self.mp_role() == Some(crate::mp::Role::Client) {
            if let Some(m) = &self.mp {
                let mut w = W::new();
                w.u8(net::M_CHEST_REQ).i32(p[0]).i32(p[1]).i32(p[2]);
                m.conn.send(w.b);
            }
            self.chests.waiting = Some(p);
            return;
        }
        self.chest_contents(p);
        self.chests.open = Some(p);
        self.screen = Screen::Chest;
        self.grab(false);
    }

    pub(crate) fn close_chest(&mut self) {
        if let Some(p) = self.chests.open.take() {
            self.audio.play(Sfx::DoorClose, 0.5);
            if self.mp_role() == Some(crate::mp::Role::Client) {
                if let (Some(m), Some(c)) = (&self.mp, self.chests.map.get(&p)) {
                    let mut w = W::new();
                    w.u8(net::M_CHEST_SET).i32(p[0]).i32(p[1]).i32(p[2]).str(&to_text(c));
                    m.conn.send(w.b);
                }
            }
        }
        self.close_inventory();
    }

    /// a chest was broken: everything inside falls out
    pub(crate) fn chest_broken(&mut self, p: [i32; 3]) {
        if self.mp_role() == Some(crate::mp::Role::Client) {
            self.chests.map.remove(&p);
            return;
        }
        let c = self.chest_contents(p).clone();
        self.chests.map.remove(&p);
        let at = Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 0.5, p[2] as f32 + 0.5);
        for s in c.into_iter().flatten() {
            let n = self.items.len();
            self.spawn_drop(s.item, s.count, at);
            if let Some(it) = self.items.get_mut(n) {
                it.dur = s.dur;
            }
        }
    }

    /// click on a chest slot (`chest`) or an inventory slot in the chest window
    pub(crate) fn chest_click(&mut self, chest: Option<usize>, inv: Option<usize>, right: bool, shift: bool) {
        let Some(p) = self.chests.open else { return };
        let survival = self.survival;
        let furnace = is_furnace(self.world.block(p[0], p[1], p[2]));
        if furnace {
            if !survival {
                return;
            }
            if let Some(i) = chest {
                if shift {
                    if let Some(s) = self.chest_contents(p)[i] {
                        let left = self.inv.add_stack(s);
                        self.chest_contents(p)[i] = if left > 0 { Some(Stack { count: left, ..s }) } else { None };
                    }
                } else if i == F_OUT {
                    // the result can only be taken
                    let out = self.chest_contents(p)[i];
                    match (self.inv.cursor, out) {
                        (None, Some(_)) => {
                            let mut cur = None;
                            survival::click_slot(&mut self.chest_contents(p)[i], &mut cur, false);
                            self.inv.cursor = cur;
                        }
                        (Some(c), Some(o)) if c.item == o.item && c.count + o.count <= survival::stack_max(c.item) => {
                            self.inv.cursor = Some(Stack { count: c.count + o.count, ..c });
                            self.chest_contents(p)[i] = None;
                        }
                        _ => return,
                    }
                } else {
                    let mut cur = self.inv.cursor.take();
                    survival::click_slot(&mut self.chest_contents(p)[i], &mut cur, right);
                    self.inv.cursor = cur;
                }
            } else if let Some(i) = inv {
                if shift {
                    if let Some(s) = self.inv.slots[i].take() {
                        let to = if survival::smelt(s.item).is_some() { F_IN } else if survival::fuel(s.item) > 0.0 { F_FUEL } else { 99 };
                        if to == 99 {
                            self.inv.slots[i] = Some(s);
                            return;
                        }
                        let c = self.chest_contents(p);
                        let mut slot = c[to];
                        let mut cur = Some(s);
                        survival::click_slot(&mut slot, &mut cur, false);
                        c[to] = slot;
                        self.inv.slots[i] = cur;
                    }
                } else {
                    self.inv.click(i, right);
                }
            } else {
                return;
            }
            self.sync_hotbar();
            self.click_sound();
            self.furnace_sync(p);
            return;
        }
        if let Some(i) = chest {
            if shift || !survival {
                // take the whole stack into the inventory (creative: blocks go to the hotbar)
                let Some(s) = self.chest_contents(p)[i] else { return };
                if survival {
                    let left = self.inv.add_stack(s);
                    self.chest_contents(p)[i] = if left > 0 { Some(Stack { count: left, ..s }) } else { None };
                } else if survival::is_block(s.item) && def(s.item as BlockId).placeable {
                    let slot = self.hotbar.iter().position(|&h| h == AIR).unwrap_or(self.slot);
                    self.hotbar[slot] = s.item as BlockId;
                    self.hot_items[slot] = 0;
                    self.chest_contents(p)[i] = None;
                } else {
                    self.say("Only blocks can be taken in creative mode");
                    return;
                }
            } else {
                let mut cur = self.inv.cursor.take();
                survival::click_slot(&mut self.chest_contents(p)[i], &mut cur, right);
                self.inv.cursor = cur;
            }
        } else if let Some(i) = inv {
            if !survival {
                return;
            }
            if shift {
                if let Some(s) = self.inv.slots[i].take() {
                    let left = add_to(self.chest_contents(p), s);
                    if left > 0 {
                        self.inv.slots[i] = Some(Stack { count: left, ..s });
                    }
                }
            } else {
                self.inv.click(i, right);
            }
        } else {
            return;
        }
        self.sync_hotbar();
        self.click_sound();
    }
}

impl Stage {
    /// client: send the furnace right away (the host keeps smelting while it is open)
    pub(crate) fn furnace_sync(&mut self, p: [i32; 3]) {
        if self.mp_role() == Some(crate::mp::Role::Client) {
            if let (Some(m), Some(c)) = (&self.mp, self.chests.map.get(&p)) {
                let mut w = W::new();
                w.u8(net::M_CHEST_SET).i32(p[0]).i32(p[1]).i32(p[2]).str(&to_text(c));
                m.conn.send(w.b);
            }
        }
    }

    /// host / singleplayer: burn fuel and smelt in every loaded furnace
    pub fn furnace_tick(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        if self.mp_role() == Some(crate::mp::Role::Client) {
            // keep the open furnace window up to date
            if let Some(p) = self.chests.open {
                if is_furnace(self.world.block(p[0], p[1], p[2])) {
                    self.chests.refresh -= dt;
                    if self.chests.refresh <= 0.0 {
                        self.chests.refresh = 0.7;
                        if let Some(m) = &self.mp {
                            let mut w = W::new();
                            w.u8(net::M_CHEST_REQ).i32(p[0]).i32(p[1]).i32(p[2]);
                            m.conn.send(w.b);
                        }
                    }
                }
            }
            return;
        }
        let keys: Vec<[i32; 3]> = self.chests.map.keys().copied().filter(|p| is_furnace(self.world.block(p[0], p[1], p[2]))).collect();
        for p in keys {
            let (mut burn, mut burn_max, mut cook) = self.chests.heat.get(&p).copied().unwrap_or((0.0, 0.0, 0.0));
            let c = self.chests.map.get_mut(&p).unwrap();
            let input = c[F_IN];
            let result = input.and_then(|s| survival::smelt(s.item));
            let room = match (result, c[F_OUT]) {
                (Some(_), None) => true,
                (Some(r), Some(o)) => o.item == r && o.count < survival::stack_max(r),
                _ => false,
            };
            if burn <= 0.0 && room {
                if let Some(f) = c[F_FUEL] {
                    let t = survival::fuel(f.item);
                    if t > 0.0 {
                        burn = t;
                        burn_max = t;
                        c[F_FUEL] = if f.count > 1 { Some(Stack { count: f.count - 1, ..f }) } else { None };
                    }
                }
            }
            if burn > 0.0 {
                burn -= dt;
                if room {
                    cook += dt;
                    if cook >= survival::SMELT_TIME {
                        cook = 0.0;
                        let r = result.unwrap();
                        c[F_OUT] = Some(match c[F_OUT] {
                            Some(o) => Stack { count: o.count + 1, ..o },
                            None => Stack::new(r, 1),
                        });
                        let i = input.unwrap();
                        c[F_IN] = if i.count > 1 { Some(Stack { count: i.count - 1, ..i }) } else { None };
                    }
                } else {
                    cook = 0.0;
                }
            } else {
                burn = 0.0;
                cook = (cook - dt * 2.0).max(0.0);
            }
            self.chests.heat.insert(p, (burn, burn_max, cook));
            // the fire shows on the block
            let b = self.world.block(p[0], p[1], p[2]);
            let want = if burn > 0.0 { FURNACE_LIT } else { FURNACE };
            if b != want {
                self.world.set(p[0], p[1], p[2], want);
            }
        }
    }
}

/// put a stack into a chest (merging first); returns what did not fit
pub fn add_to(c: &mut Contents, s: Stack) -> u16 {
    let max = survival::stack_max(s.item);
    let mut left = s.count;
    for t in c.iter_mut().flatten() {
        if left == 0 {
            break;
        }
        if t.item == s.item && t.count < max {
            let k = (max - t.count).min(left);
            t.count += k;
            left -= k;
        }
    }
    for t in c.iter_mut() {
        if left == 0 {
            break;
        }
        if t.is_none() {
            *t = Some(Stack { count: left.min(max), ..s });
            left -= left.min(max);
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loot_is_stable_and_saved() {
        let a = generate(Loot::Ruins, [10, 70, -4], 42);
        let b = generate(Loot::Ruins, [10, 70, -4], 42);
        assert_eq!(a, b);
        assert!(a.iter().flatten().count() >= 3);
        let back = from_text(&to_text(&a));
        assert_eq!(a, back);
        let v = generate(Loot::Village, [3, 64, 9], 7);
        assert!(v.iter().flatten().count() >= 2);
    }
}

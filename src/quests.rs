// Goals: achievements (a list of milestones, each player collects their own and friends hear
// about it), villager favours ("bring me 10 carrots", "clear the monsters near the village")
// rewarded with Aether Shards, and waypoints on the map.
use crate::audio::Sfx;
use crate::entities::Kind;
use crate::survival::{self, Item};
use crate::Stage;
use glam::Vec3;
use std::collections::HashSet;

pub mod ach {
    pub const WOOD: u8 = 0;
    pub const IRON: u8 = 1;
    pub const ARMOR: u8 = 2;
    pub const TAME: u8 = 3;
    pub const RIDE: u8 = 4;
    pub const BOAT: u8 = 5;
    pub const FISH: u8 = 6;
    pub const TRADE: u8 = 7;
    pub const FAVOUR: u8 = 8;
    pub const MONSTER: u8 = 9;
    pub const BOW: u8 = 10;
    pub const SLEEP: u8 = 11;
    pub const WAYPOINT: u8 = 12;
    pub const GRAVE: u8 = 13;
    pub const PORTAL: u8 = 14;
    pub const ZEPHYRITE: u8 = 15;
    pub const BOSS: u8 = 16;
    pub const FULL_SET: u8 = 17;
}

/// (title, how to get it)
pub const ACHIEVEMENTS: [(&str, &str); 18] = [
    ("Getting Wood", "Chop down your first log"),
    ("Hot Stuff", "Smelt iron in a furnace"),
    ("Suit Up", "Wear a piece of armour"),
    ("Best Friends", "Tame your first horse"),
    ("Giddy Up", "Ride a horse or a camel"),
    ("Set Sail", "Row a boat"),
    ("Gone Fishing", "Catch a fish"),
    ("Fair Deal", "Trade with a villager"),
    ("Good Neighbour", "Do a favour for a villager"),
    ("Monster Hunter", "Defeat a monster"),
    ("Sharpshooter", "Hit a creature with an arrow"),
    ("Sweet Dreams", "Sleep through the night"),
    ("Wayfinder", "Mark a waypoint on your map"),
    ("Back From the Grave", "Recover your things from a grave"),
    ("Above the Clouds", "Travel to the Aether islands"),
    ("Sky Metal", "Smelt zephyrite from the Aether"),
    ("Heart of the Volcano", "Defeat the Magma Warden"),
    ("Shining Knight", "Wear a full set of armour"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FavourKind {
    Bring(Item, u16),
    Slay(u16),
}

#[derive(Clone, Copy, Debug)]
pub struct Favour {
    /// the villager who asked (their seed: stays the same across sessions)
    pub who: u32,
    pub kind: FavourKind,
    pub done: u16,
    pub reward: u16,
    /// where the village is (monsters must be slain near it)
    pub at: Vec3,
}

/// what a villager would like (one per villager, changes after it is done)
pub fn favour_for(seed: u32, round: u32) -> (FavourKind, u16) {
    let h = seed.wrapping_mul(2654435761) ^ round.wrapping_mul(0x9E37_79B9);
    let h = h ^ (h >> 13);
    const WANTS: [(Item, u16, u16); 8] = [
        (survival::CARROT, 10, 4),
        (survival::WHEAT_ITEM, 16, 3),
        (survival::COOKED_FISH, 5, 5),
        (survival::IRON_INGOT, 4, 6),
        (crate::blocks::WOOL_BLOCK as Item, 8, 4),
        (survival::STEAK, 6, 5),
        (survival::APPLE, 6, 3),
        (survival::SILK, 4, 5),
    ];
    if h % 4 == 0 {
        let n = 3 + (h >> 8) % 4;
        (FavourKind::Slay(n as u16), 3 + n as u16)
    } else {
        let (i, n, r) = WANTS[((h >> 4) % WANTS.len() as u32) as usize];
        (FavourKind::Bring(i, n), r)
    }
}

pub fn favour_text(k: FavourKind) -> String {
    match k {
        FavourKind::Bring(i, n) => format!("Bring me {} {}", n, survival::name(i)),
        FavourKind::Slay(n) => format!("Defeat {} monsters near the village", n),
    }
}

#[derive(Default)]
pub struct Goals {
    pub got: HashSet<u8>,
    /// toasts on screen: (achievement, seconds left)
    pub toasts: Vec<(u8, f32)>,
    pub favour: Option<Favour>,
    /// favours finished per villager (picks the next request)
    pub rounds: std::collections::HashMap<u32, u32>,
    pub scan_t: f32,
    pub loaded: bool,
}

fn goals_path() -> std::path::PathBuf {
    crate::world::worlds_dir().with_file_name("achievements.txt")
}

impl Stage {
    fn goals_load(&mut self) {
        if self.goals.loaded {
            return;
        }
        self.goals.loaded = true;
        let Ok(t) = std::fs::read_to_string(goals_path()) else { return };
        for line in t.lines() {
            if let Some(v) = line.strip_prefix("got=") {
                self.goals.got = v.split(',').filter_map(|x| x.parse().ok()).collect();
            } else if let Some(v) = line.strip_prefix("round=") {
                let f: Vec<u32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                if f.len() == 2 {
                    self.goals.rounds.insert(f[0], f[1]);
                }
            } else if let Some(v) = line.strip_prefix("favour=") {
                let f: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                if f.len() == 9 {
                    let kind = if f[1] == 0.0 { FavourKind::Bring(f[2] as Item, f[3] as u16) } else { FavourKind::Slay(f[3] as u16) };
                    self.goals.favour = Some(Favour { who: f[0] as u32, kind, done: f[4] as u16, reward: f[5] as u16, at: Vec3::new(f[6], f[7], f[8]) });
                }
            }
        }
    }

    pub fn goals_save(&self) {
        let mut v: Vec<u8> = self.goals.got.iter().cloned().collect();
        v.sort();
        let mut t = format!("got={}\n", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
        for (k, r) in &self.goals.rounds {
            t += &format!("round={},{}\n", k, r);
        }
        if let Some(f) = self.goals.favour {
            let (kk, i, n) = match f.kind {
                FavourKind::Bring(i, n) => (0, i, n),
                FavourKind::Slay(n) => (1, 0, n),
            };
            t += &format!("favour={},{},{},{},{},{},{},{},{}\n", f.who, kk, i, n, f.done, f.reward, f.at.x, f.at.y, f.at.z);
        }
                let _ = std::fs::write(goals_path(), t);
    }

    /// earn an achievement (once): toast, sound, and friends in the world hear about it
    pub fn achieve(&mut self, a: u8) {
        self.goals_load();
        if (a as usize) >= ACHIEVEMENTS.len() || !self.goals.got.insert(a) {
            return;
        }
        self.goals.toasts.push((a, 5.0));
        self.audio.play(Sfx::Call(crate::audio::voice::CROW), 0.0);
        self.audio.play(Sfx::Pop, 1.0);
        self.goals_save();
        self.profile.dirty = true;
        if self.mp.is_some() {
            self.mp_chat(format!("earned the achievement [{}]", ACHIEVEMENTS[a as usize].0));
        }
    }

    /// achievements earned on another computer
    pub fn goals_merge(&mut self, other: &HashSet<u8>) {
        self.goals_load();
        let n = self.goals.got.len();
        for a in other {
            if (*a as usize) < ACHIEVEMENTS.len() {
                self.goals.got.insert(*a);
            }
        }
        if self.goals.got.len() != n {
            self.goals_save();
        }
    }

    /// once a second: achievements that are about what you carry or wear
    pub fn goals_tick(&mut self, dt: f32) {
        self.goals_load();
        for t in self.goals.toasts.iter_mut() {
            t.1 -= dt;
        }
        self.goals.toasts.retain(|t| t.1 > 0.0);
        if std::env::var("AETHER_ACH").is_ok() && self.goals.toasts.is_empty() && self.time < 3.0 && self.spawned {
            self.goals.toasts.push((ach::BOSS, 5.0));
        }
        self.goals.scan_t -= dt;
        if self.goals.scan_t > 0.0 || !self.survival || !self.spawned {
            return;
        }
        self.goals.scan_t = 1.0;
        let has = |st: &Stage, i: Item| st.inv.count(i) > 0;
        if has(self, survival::IRON_INGOT) {
            self.achieve(ach::IRON);
        }
        if has(self, survival::ZEPHYRITE) {
            self.achieve(ach::ZEPHYRITE);
        }
        if [crate::blocks::OAK_LOG, crate::blocks::BIRCH_LOG, crate::blocks::PINE_LOG, crate::blocks::AETHER_LOG].iter().any(|&b| has(self, b as Item)) {
            self.achieve(ach::WOOD);
        }
        let worn = self.inv.armor.iter().filter(|a| a.is_some()).count();
        if worn > 0 {
            self.achieve(ach::ARMOR);
        }
        if worn == 4 {
            self.achieve(ach::FULL_SET);
        }
        if let Some((_, sp)) = self.riding {
            self.achieve(if sp == crate::character::Species::Boat { ach::BOAT } else { ach::RIDE });
        }
        // a favour of bringing things: count what we carry
        if let Some(f) = &mut self.goals.favour {
            if let FavourKind::Bring(i, _) = f.kind {
                f.done = self.inv.count(i).min(u16::MAX as u32) as u16;
            }
        }
    }

    /// a creature died near us (monsters count for favours and the hunter achievement)
    pub fn goals_death(&mut self, at: Vec3, kind: Kind) {
        let Kind::Animal(sp) = kind else { return };
        if !sp.hostile() || (at - self.player.pos).length() > 24.0 {
            return;
        }
        self.achieve(ach::MONSTER);
        if let Some(f) = &mut self.goals.favour {
            if let FavourKind::Slay(n) = f.kind {
                if (at - f.at).length() < 90.0 && f.done < n {
                    f.done += 1;
                    let d = f.done;
                    self.say(&format!("Favour: {}/{} monsters", d, n));
                    if d == n {
                        self.say("Favour done - go back to the villager for your reward");
                    }
                }
            }
        }
    }

    /// the "favour" row in a villager's stall: accept, hand in, or see how it goes
    pub fn favour_click(&mut self, seed: u32, at: Vec3) {
        self.goals_load();
        match self.goals.favour {
            Some(f) if f.who == seed => {
                let ready = match f.kind {
                    FavourKind::Bring(i, n) => self.inv.count(i) >= n as u32,
                    FavourKind::Slay(n) => f.done >= n,
                };
                if !ready {
                    self.say("Not done yet");
                    return;
                }
                if let FavourKind::Bring(i, n) = f.kind {
                    self.inv.take(i, n as u32);
                }
                let left = self.inv.add(survival::AETHER_SHARD, f.reward);
                if left > 0 {
                    self.spawn_drop(survival::AETHER_SHARD, left, self.player.eye());
                }
                self.sync_hotbar();
                *self.goals.rounds.entry(seed).or_insert(0) += 1;
                self.goals.favour = None;
                self.say(&format!("Thank you! (+{} Aether Shards)", f.reward));
                self.audio.play(Sfx::Pop, 1.0);
                self.achieve(ach::FAVOUR);
                self.goals_save();
            }
            Some(_) => self.say("You are already doing a favour for someone else"),
            None => {
                let round = self.goals.rounds.get(&seed).cloned().unwrap_or(0);
                let (kind, reward) = favour_for(seed, round);
                self.goals.favour = Some(Favour { who: seed, kind, done: 0, reward, at });
                self.say(&format!("Favour accepted: {}", favour_text(kind)));
                self.goals_save();
            }
        }
    }

    /// what the favour row says for a villager
    pub fn favour_row(&self, seed: u32) -> (String, bool) {
        match self.goals.favour {
            Some(f) if f.who == seed => {
                let (txt, ready) = match f.kind {
                    FavourKind::Bring(i, n) => {
                        let have = self.inv.count(i).min(n as u32);
                        (format!("{} ({}/{})", favour_text(f.kind), have, n), have >= n as u32)
                    }
                    FavourKind::Slay(n) => (format!("{} ({}/{})", favour_text(f.kind), f.done.min(n), n), f.done >= n),
                };
                if ready {
                    (format!("Hand in: {}", txt), true)
                } else {
                    (txt, false)
                }
            }
            Some(_) => ("Busy with another favour".into(), false),
            None => {
                let round = self.goals.rounds.get(&seed).cloned().unwrap_or(0);
                let (kind, reward) = favour_for(seed, round);
                (format!("Favour: {}  (+{} shards)", favour_text(kind), reward), true)
            }
        }
    }

    /// the active favour, for the corner of the screen
    pub fn favour_hud(&self) -> Option<String> {
        let f = self.goals.favour?;
        Some(match f.kind {
            FavourKind::Bring(i, n) => format!("Favour: {} {}/{}", survival::name(i), self.inv.count(i).min(n as u32), n),
            FavourKind::Slay(n) => format!("Favour: monsters {}/{}", f.done.min(n), n),
        })
    }

    // ------------------------------------------------------------------ waypoints
    pub fn add_waypoint(&mut self, name: String, pos: Vec3, share: bool) {
        self.waypoints.retain(|w| w.0 != name);
        self.waypoints.push((name.clone(), pos));
        if self.waypoints.len() > 32 {
            self.waypoints.remove(0);
        }
        if share {
            self.fx_send(crate::combat::fx::WAYPOINT, pos, Vec3::ZERO, &name);
            self.achieve(ach::WAYPOINT);
        }
    }

    pub fn waypoints_text(&self) -> String {
        self.waypoints.iter().map(|(n, p)| format!("{}|{}|{}|{}\n", n.replace('|', " "), p.x, p.y, p.z)).collect()
    }

    pub fn waypoints_from(&mut self, t: &str) {
        self.waypoints.clear();
        for line in t.lines() {
            let f: Vec<&str> = line.split('|').collect();
            if f.len() == 4 {
                if let (Ok(x), Ok(y), Ok(z)) = (f[1].parse(), f[2].parse(), f[3].parse()) {
                    self.waypoints.push((f[0].to_string(), Vec3::new(x, y, z)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survival::{Inventory, Stack};

    #[test]
    fn aether_has_islands_and_volcanoes_have_hearts() {
        let tg = crate::terrain::Generator::new(424242);
        let mut land = 0;
        for k in 0..400 {
            let (x, z) = (crate::terrain::AETHER_X + (k % 20) * 9, (k / 20) * 9);
            if tg.isle_column(x, z).is_some() {
                land += 1;
            }
        }
        assert!(land > 20 && land < 380, "islands: {}", land);
        let b = tg.generate(crate::terrain::AETHER_X / 16, 0);
        assert!(b.iter().any(|&x| x == crate::blocks::SKYGRASS || x == crate::blocks::CLOUD));
        assert!(!tg.chambers_near(0, 0, 20000).is_empty());
    }

    #[test]
    fn armour_protects_and_graves_hold_everything() {
        let mut inv = Inventory::new();
        assert_eq!(inv.protection(), 0.0);
        for k in 0..4u16 {
            let item = survival::ARMOR0 + 4 + k;
            inv.armor[k as usize] = Some(Stack { item, count: 1, dur: survival::max_durability(item) });
        }
        assert!((inv.protection() - 0.6).abs() < 1e-4);
        let back = Inventory::from_text(&inv.to_text());
        assert_eq!(back.armor_code(), inv.armor_code());
        let items: Vec<Option<Stack>> = (0..41).map(|i| Some(Stack { item: survival::ARROW, count: 1 + i as u16 % 5, dur: 0 })).collect();
        let c = crate::chests::from_text(&crate::chests::to_text(&items));
        assert_eq!(c.iter().flatten().count(), 41);
        for s in 0..50u32 {
            let (k, r) = favour_for(s, 0);
            assert!(r > 0);
            if let FavourKind::Bring(i, n) = k {
                assert!(n > 0 && survival::name(i) != "?");
            }
        }
    }
}

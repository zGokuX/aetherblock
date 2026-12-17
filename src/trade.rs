// Villager professions and trading: each villager has a job (from their seed) and a stall of
// offers. Aether Shards are the money: sell what you farm, mine or hunt, buy tools and goods.
// Trading only moves items in your own inventory, so it works the same in multiplayer.
use crate::blocks::*;
use crate::menu::{centered, panel, stack_badge, ui_scale};
use crate::survival::*;
use crate::ui::Batch;
use crate::{Screen, Stage};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    Farmer,
    Smith,
    Cartographer,
    Shepherd,
    Butcher,
}

pub fn job(seed: u32) -> Job {
    [Job::Farmer, Job::Smith, Job::Cartographer, Job::Shepherd, Job::Butcher, Job::Farmer][(seed / 7 % 6) as usize]
}

pub fn job_name(j: Job) -> &'static str {
    match j {
        Job::Farmer => "Farmer",
        Job::Smith => "Blacksmith",
        Job::Cartographer => "Cartographer",
        Job::Shepherd => "Shepherd",
        Job::Butcher => "Butcher",
    }
}

pub struct Offer {
    pub give: &'static [(Item, u16)],
    pub get: (Item, u16),
}

const S: Item = AETHER_SHARD;

pub fn offers(j: Job) -> &'static [Offer] {
    match j {
        Job::Farmer => &[
            Offer { give: &[(WHEAT_ITEM, 20)], get: (S, 1) },
            Offer { give: &[(CARROT, 12)], get: (S, 1) },
            Offer { give: &[(EGG, 8)], get: (S, 1) },
            Offer { give: &[(S, 1)], get: (BREAD, 6) },
            Offer { give: &[(S, 1)], get: (APPLE, 5) },
            Offer { give: &[(S, 1)], get: (SEEDS, 16) },
            Offer { give: &[(S, 1)], get: (CARROT, 6) },
            Offer { give: &[(S, 2)], get: (IRON_HOE, 1) },
        ],
        Job::Smith => &[
            Offer { give: &[(COAL, 10)], get: (S, 1) },
            Offer { give: &[(IRON_INGOT, 4)], get: (S, 1) },
            Offer { give: &[(S, 3)], get: (IRON_PICK, 1) },
            Offer { give: &[(S, 2)], get: (IRON_SWORD, 1) },
            Offer { give: &[(S, 2)], get: (IRON_AXE, 1) },
            Offer { give: &[(S, 1)], get: (SHEARS, 1) },
            Offer { give: &[(S, 1)], get: (FURNACE as Item, 1) },
            Offer { give: &[(S, 1)], get: (LANTERN as Item, 2) },
        ],
        Job::Cartographer => &[
            Offer { give: &[(GOLD_INGOT, 2)], get: (S, 1) },
            Offer { give: &[(FEATHER, 10)], get: (S, 1) },
            Offer { give: &[(S, 3)], get: (MAP, 1) },
            Offer { give: &[(S, 2)], get: (COMPASS, 1) },
            Offer { give: &[(S, 1)], get: (GLASS as Item, 8) },
            Offer { give: &[(S, 1)], get: (TORCH as Item, 16) },
        ],
        Job::Shepherd => &[
            Offer { give: &[(WOOL_BLOCK as Item, 8)], get: (S, 1) },
            Offer { give: &[(SILK, 6)], get: (S, 1) },
            Offer { give: &[(S, 1)], get: (SHEARS, 1) },
            Offer { give: &[(S, 1)], get: (WOOL_BLOCK as Item, 4) },
            Offer { give: &[(S, 2)], get: (BED_HEAD as Item, 1) },
            Offer { give: &[(S, 1)], get: (WHEAT_ITEM, 16) },
        ],
        Job::Butcher => &[
            Offer { give: &[(RAW_BEEF, 8)], get: (S, 1) },
            Offer { give: &[(RAW_PORK, 8)], get: (S, 1) },
            Offer { give: &[(RAW_CHICKEN, 8)], get: (S, 1) },
            Offer { give: &[(LEATHER, 6)], get: (S, 1) },
            Offer { give: &[(S, 1)], get: (STEAK, 4) },
            Offer { give: &[(S, 1)], get: (COOKED_CHICKEN, 5) },
            Offer { give: &[(S, 4)], get: (SADDLE, 1) },
            Offer { give: &[(S, 1)], get: (LEATHER, 4) },
        ],
    }
}

/// panel geometry: (x, y, width, row height, rows)
fn layout(st: &Stage, n: usize) -> (f32, f32, f32, f32) {
    let sc = ui_scale(st);
    let (w, h) = st.screen_size;
    let row = 24.0 * sc;
    let pw = 260.0 * sc;
    let ph = 40.0 * sc + row * n as f32 + 22.0 * sc;
    (w * 0.5 - pw * 0.5, h * 0.5 - ph * 0.5, pw, row)
}

impl Stage {
    fn trade_villager(&self) -> Option<(Job, String)> {
        let id = self.trade_with?;
        let e = self.ents.get(id)?;
        Some((job(e.seed), e.name.clone()))
    }

    /// the stall opens a moment after talking; it closes if the villager leaves
    pub fn trade_tick(&mut self, dt: f32) {
        // test hook: AETHER_TRADE=1 opens the nearest villager's stall once they are around
        if self.trade_with.is_none() && self.time > 1.0 && std::env::var("AETHER_TRADE").is_ok() && self.screen == Screen::Playing {
            static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !DONE.load(std::sync::atomic::Ordering::Relaxed) {
                let me = self.player.pos;
                if let Some(e) = self.ents.list.iter().filter(|e| e.kind == crate::entities::Kind::Villager).min_by(|a, b| (a.pos - me).length().partial_cmp(&(b.pos - me).length()).unwrap()) {
                    DONE.store(true, std::sync::atomic::Ordering::Relaxed);
                    self.trade_with = Some(e.id);
                    self.trade_open_t = 0.01;
                    self.player.pos = e.pos + glam::Vec3::new(1.5, 0.0, 0.0);
                    self.inv.add(AETHER_SHARD, 5);
                    self.inv.add(WHEAT_ITEM, 30);
                }
            }
        }
        let Some(id) = self.trade_with else { return };
        let Some(e) = self.ents.get(id) else {
            self.close_trade();
            return;
        };
        let test = std::env::var("AETHER_TRADE").is_ok();
        if ((e.pos - self.player.pos).length() > 7.0 && !test) || e.dying > 0.0 || e.grudge > 0.0 {
            self.close_trade();
            return;
        }
        if self.trade_open_t > 0.0 {
            self.trade_open_t -= dt;
            if self.trade_open_t <= 0.0 && self.screen == Screen::Playing {
                self.screen = Screen::Trade;
                self.grab(false);
                self.lmb = false;
                self.rmb = false;
            }
        }
    }

    pub fn close_trade(&mut self) {
        self.trade_with = None;
        self.trade_open_t = 0.0;
        if self.screen == Screen::Trade {
            self.close_inventory();
        }
    }

    pub fn trade_click(&mut self, x: f32, y: f32) {
        let Some((j, _)) = self.trade_villager() else { return };
        let list = offers(j);
        let (px, py, pw, row) = layout(self, list.len() + 1);
        let sc = ui_scale(self);
        // the favour row under the offers
        let fy = py + 34.0 * sc + list.len() as f32 * row;
        if x >= px && x < px + pw && y >= fy && y < fy + row {
            if let Some(e) = self.trade_with.and_then(|id| self.ents.get(id)) {
                let (seed, at) = (e.seed, e.pos);
                self.favour_click(seed, at);
            }
            return;
        }
        for (k, o) in list.iter().enumerate() {
            let ry = py + 34.0 * sc + k as f32 * row;
            if x >= px && x < px + pw && y >= ry && y < ry + row {
                let can = o.give.iter().all(|(i, n)| self.inv.count(*i) >= *n as u32);
                if !can {
                    self.say("You don't have what they want");
                    return;
                }
                for (i, n) in o.give {
                    self.inv.take(*i, *n as u32);
                }
                let left = self.inv.add(o.get.0, o.get.1);
                if left > 0 {
                    self.spawn_drop(o.get.0, left, self.player.eye());
                }
                self.sync_hotbar();
                self.audio.play(crate::audio::Sfx::Pop, 0.8);
                self.achieve(crate::quests::ach::TRADE);
                if let Some(id) = self.trade_with {
                    if let Some(e) = self.ents.list.iter_mut().find(|e| e.id == id) {
                        e.expr = crate::character::expr::HAPPY;
                        e.wave = 0.6;
                    }
                }
                return;
            }
        }
        if x < px || x > px + pw || y < py || y > py + 40.0 * sc + row * (list.len() + 1) as f32 + 22.0 * sc {
            self.close_trade();
        }
    }

    pub fn draw_trade(&self, ui: &mut Batch, icons: &mut Batch, top: &mut Batch) {
        let Some((j, name)) = self.trade_villager() else { return };
        let list = offers(j);
        let sc = ui_scale(self);
        let (px, py, pw, row) = layout(self, list.len() + 1);
        let ph = 40.0 * sc + row * (list.len() + 1) as f32 + 22.0 * sc;
        let (w, _) = self.screen_size;
        panel(ui, px, py, pw, ph, sc, 1.0);
        centered(ui, &format!("{} - {}", name, job_name(j)), w * 0.5, py + 10.0 * sc, sc, [1.0, 0.85, 0.5, 1.0]);
        let shards = self.inv.count(AETHER_SHARD);
        let ts = (sc * 0.75).max(1.0);
        centered(ui, &format!("You have {} Aether Shards", shards), w * 0.5, py + 22.0 * sc, ts, [0.75, 0.6, 1.0, 1.0]);
        let cell = 18.0 * sc;
        for (k, o) in list.iter().enumerate() {
            let ry = py + 34.0 * sc + k as f32 * row;
            let hover = self.mouse.0 >= px && self.mouse.0 < px + pw && self.mouse.1 >= ry && self.mouse.1 < ry + row;
            let can = o.give.iter().all(|(i, n)| self.inv.count(*i) >= *n as u32);
            ui.rect(px + 6.0 * sc, ry + 1.0 * sc, pw - 12.0 * sc, row - 2.0 * sc, if hover && can { [0.3, 0.45, 0.3, 0.9] } else if hover { [0.4, 0.2, 0.2, 0.9] } else { [0.12, 0.11, 0.2, 0.85] });
            let mut x = px + 12.0 * sc;
            let cy = ry + row * 0.5;
            for (i, n) in o.give {
                self.item_icon(icons, *i, x + cell * 0.5, cy, cell * 0.36, if can { 1.0 } else { 0.5 });
                stack_badge(top, Some(Stack { item: *i, count: *n, dur: max_durability(*i) }), x, cy - cell * 0.5, cell, sc);
                x += cell + 4.0 * sc;
            }
            ui.text_s("->", px + pw * 0.42, cy - 4.0 * ts, ts, [1.0, 1.0, 1.0, 0.9]);
            let gx = px + pw * 0.55;
            self.item_icon(icons, o.get.0, gx + cell * 0.5, cy, cell * 0.36, 1.0);
            stack_badge(top, Some(Stack { item: o.get.0, count: o.get.1, dur: max_durability(o.get.0) }), gx, cy - cell * 0.5, cell, sc);
            ui.text_s(name_short(o.get.0), gx + cell + 4.0 * sc, cy - 4.0 * ts, ts, [0.9, 0.9, 1.0, 0.9]);
        }
        if let Some(e) = self.trade_with.and_then(|id| self.ents.get(id)) {
            let (txt, ok) = self.favour_row(e.seed);
            let ry = py + 34.0 * sc + list.len() as f32 * row;
            let hover = self.mouse.0 >= px && self.mouse.0 < px + pw && self.mouse.1 >= ry && self.mouse.1 < ry + row;
            ui.rect(px + 6.0 * sc, ry + 1.0 * sc, pw - 12.0 * sc, row - 2.0 * sc, if hover && ok { [0.45, 0.35, 0.15, 0.95] } else { [0.22, 0.17, 0.1, 0.85] });
            let fit = |s: &str| -> String {
                let mut s = s.to_string();
                while Batch::text_width(&s, ts) > pw - 24.0 * sc && s.len() > 4 {
                    s.pop();
                }
                s
            };
            ui.text_s(&fit(&txt), px + 12.0 * sc, ry + row * 0.5 - 4.0 * ts, ts, if ok { [1.0, 0.9, 0.55, 1.0] } else { [0.8, 0.75, 0.65, 0.9] });
        }
        centered(ui, "Click an offer to trade   E / Esc: close", w * 0.5, py + ph + 6.0 * sc, ts, [0.9, 0.9, 1.0, 0.75]);
        if let Some(cur) = self.inv.cursor {
            self.item_icon(icons, cur.item, self.mouse.0, self.mouse.1, cell * 0.36, 1.0);
        }
    }
}

fn name_short(i: Item) -> &'static str {
    let n = name(i);
    if n.len() > 16 {
        &n[..16]
    } else {
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_offer_is_a_real_item() {
        for j in [Job::Farmer, Job::Smith, Job::Cartographer, Job::Shepherd, Job::Butcher] {
            for o in offers(j) {
                for (i, n) in o.give.iter().chain(std::iter::once(&o.get)) {
                    assert!(*n > 0);
                    assert!(is_block(*i) || sprite_tile(*i).is_some(), "{:?} {}", j, i);
                }
            }
        }
    }
}

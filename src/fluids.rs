// Simple flowing-liquid simulation (water & lava) with lava/water reactions.
use crate::blocks::*;
use crate::world::World;
use std::collections::{BTreeMap, HashSet};

pub enum Event {
    /// lava met water at this position (steam + hiss)
    Hiss([i32; 3]),
}

pub struct Fluids {
    /// due time (ms) -> positions
    queue: BTreeMap<u64, Vec<[i32; 3]>>,
    queued: HashSet<[i32; 3]>,
    now_ms: u64,
}

const WATER_DELAY: u64 = 220;
const LAVA_DELAY: u64 = 900;

fn replaceable(id: BlockId) -> bool {
    id == AIR || (is_decor(id) && !def(id).solid && !is_door(id))
}

fn g(w: &World, q: [i32; 3]) -> Option<BlockId> {
    w.get(q[0], q[1], q[2])
}

impl Fluids {
    pub fn new() -> Self {
        Fluids { queue: BTreeMap::new(), queued: HashSet::new(), now_ms: 0 }
    }

    pub fn schedule(&mut self, p: [i32; 3], delay: u64) {
        if self.queued.insert(p) {
            self.queue.entry(self.now_ms + delay).or_default().push(p);
        }
    }

    /// call after any block change at p
    pub fn notify(&mut self, w: &World, p: [i32; 3]) {
        for d in [[0, 0, 0], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            let q = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
            if let Some((k, _)) = w.get(q[0], q[1], q[2]).and_then(liquid) {
                self.schedule(q, if k == 0 { WATER_DELAY } else { LAVA_DELAY });
            }
        }
    }

    pub fn pending(&self) -> usize {
        self.queued.len()
    }

    pub fn tick(&mut self, w: &mut World, dt_ms: u64, events: &mut Vec<Event>) {
        self.now_ms += dt_ms;
        let mut budget = 600;
        while budget > 0 {
            let Some((&t, _)) = self.queue.iter().next() else { break };
            if t > self.now_ms {
                break;
            }
            let list = self.queue.remove(&t).unwrap_or_default();
            for p in list {
                self.queued.remove(&p);
                self.update(w, p, events);
                budget -= 1;
            }
        }
    }

    fn set(&mut self, w: &mut World, p: [i32; 3], id: BlockId) {
        if w.set(p[0], p[1], p[2], id) {
            self.notify(w, p);
        }
    }

    fn update(&mut self, w: &mut World, p: [i32; 3], events: &mut Vec<Event>) {
        let Some(b) = w.get(p[0], p[1], p[2]) else { return };
        let Some((kind, level)) = liquid(b) else { return };
        let src_level = if kind == 0 { 8 } else { 4 };
        let is_source = level == src_level;
        let delay = if kind == 0 { WATER_DELAY } else { LAVA_DELAY };

        // --- reactions with the other liquid ---
        for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            let q = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
            let Some(nb) = g(w, q) else { continue };
            let Some((nk, nl)) = liquid(nb) else { continue };
            if nk == kind {
                continue;
            }
            if kind == 1 {
                // this is lava touching water: lava hardens
                let out = if is_source { OBSIDIAN } else { COBBLE };
                events.push(Event::Hiss(p));
                self.set(w, p, out);
                return;
            } else {
                // water touching lava: the lava hardens
                let out = if nl == 4 { OBSIDIAN } else if d[1] == -1 { STONE } else { COBBLE };
                events.push(Event::Hiss(q));
                self.set(w, q, out);
            }
        }

        // --- flowing blocks need support ---
        if !is_source {
            let above = [p[0], p[1] + 1, p[2]];
            let fed_from_above = g(w, above).and_then(liquid).map(|l| l.0 == kind).unwrap_or(false);
            let want = if fed_from_above {
                src_level - 1
            } else {
                let mut best = 0u8;
                let mut sources = 0;
                for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
                    let q = [p[0] + d[0], p[1], p[2] + d[2]];
                    if let Some((nk, nl)) = g(w, q).and_then(liquid) {
                        if nk == kind {
                            best = best.max(nl);
                            if nl == src_level {
                                sources += 1;
                            }
                        }
                    }
                }
                // two water sources side by side create a new source (like an infinite pool)
                let below_solid = g(w, [p[0], p[1] - 1, p[2]]).map(|b| def(b).solid || liquid(b).map(|l| l.0 == kind && l.1 == src_level).unwrap_or(false)).unwrap_or(false);
                if kind == 0 && sources >= 2 && below_solid {
                    src_level
                } else {
                    best.saturating_sub(1)
                }
            };
            if want == 0 {
                self.set(w, p, AIR);
                return;
            }
            if want != level {
                self.set(w, p, liquid_block(kind, want));
                return;
            }
        }

        // --- flow down ---
        let below = [p[0], p[1] - 1, p[2]];
        if let Some(bb) = g(w, below) {
            let can = replaceable(bb) || liquid(bb).map(|l| l.0 == kind && l.1 < src_level - 1).unwrap_or(false);
            let other = liquid(bb).map(|l| l.0 != kind).unwrap_or(false);
            if other {
                self.schedule(below, 0);
            }
            if can {
                self.set(w, below, liquid_block(kind, src_level - 1));
                if !is_source {
                    return;
                }
            }
            if can || liquid(bb).map(|l| l.0 == kind).unwrap_or(false) {
                if !is_source {
                    return; // falling water doesn't spread sideways
                }
            }
        }

        // --- spread sideways ---
        let next = if is_source { src_level - 1 } else { level.saturating_sub(1) };
        if next == 0 {
            return;
        }
        for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
            let q = [p[0] + d[0], p[1], p[2] + d[2]];
            let Some(nb) = g(w, q) else { continue };
            if replaceable(nb) {
                self.set(w, q, liquid_block(kind, next));
            } else if let Some((nk, nl)) = liquid(nb) {
                if nk == kind && nl < next {
                    self.set(w, q, liquid_block(kind, next));
                } else if nk != kind {
                    self.schedule(q, 0);
                }
            }
        }
        let _ = delay;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{idx, ChunkSlot, World, CH, CW};
    use std::sync::Arc;

    fn flat_world() -> World {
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
        w
    }

    #[test]
    fn water_spreads_and_hardens_lava() {
        let mut w = flat_world();
        let mut f = Fluids::new();
        let mut ev = Vec::new();
        w.set(8, 10, 8, WATER);
        f.notify(&w, [8, 10, 8]);
        for _ in 0..100 {
            f.tick(&mut w, 100, &mut ev);
        }
        assert!(is_water(w.block(14, 10, 8)), "water should spread 6 blocks: {}", w.block(14, 10, 8));
        assert_eq!(w.block(17, 10, 8), AIR, "but not forever");
        // lava source next to the flow
        w.set(8, 10, 10, LAVA);
        f.notify(&w, [8, 10, 10]);
        for _ in 0..50 {
            f.tick(&mut w, 100, &mut ev);
        }
        assert_eq!(w.block(8, 10, 10), OBSIDIAN);
        assert!(!ev.is_empty());
        // removing the source drains the flow
        w.set(8, 10, 8, AIR);
        f.notify(&w, [8, 10, 8]);
        for _ in 0..200 {
            f.tick(&mut w, 100, &mut ev);
        }
        assert!(!is_water(w.block(12, 10, 8)), "flow should dry up: {}", w.block(12, 10, 8));
    }

    #[test]
    fn water_falls() {
        let mut w = flat_world();
        let mut f = Fluids::new();
        let mut ev = Vec::new();
        w.set(4, 20, 4, STONE);
        w.set(4, 21, 4, WATER);
        f.notify(&w, [4, 21, 4]);
        for _ in 0..300 {
            f.tick(&mut w, 100, &mut ev);
        }
        assert!(is_water(w.block(3, 10, 4)) || is_water(w.block(4, 10, 3)) || is_water(w.block(5, 10, 4)), "water should reach the ground");
    }
}

// Lag recorder: times every part of a frame. When a frame takes too long, the slowest parts are
// written to aetherblock_lag.txt (next to the game) so freezes can be tracked down.
use std::time::Instant;

pub struct Lag {
    start: Instant,
    last: Instant,
    marks: Vec<(&'static str, f32)>,
    /// the last finished update's parts, kept until the frame is drawn
    update: Vec<(&'static str, f32)>,
    pub on: bool,
    written: usize,
    /// time between the starts of the last two frames
    gap: f32,
}

impl Default for Lag {
    fn default() -> Self {
        let now = Instant::now();
        Lag { start: now, last: now, marks: Vec::new(), update: Vec::new(), on: true, written: 0, gap: 0.0 }
    }
}

/// a frame slower than this is written down (seconds)
const SLOW: f32 = 0.25;

impl Lag {
    pub fn begin(&mut self) {
        let now = Instant::now();
        self.gap = (now - self.start).as_secs_f32();
        self.start = now;
        self.last = self.start;
        self.marks.clear();
    }

    /// the part of the frame since the last mark is called `name`
    pub fn mark(&mut self, name: &'static str) {
        let now = Instant::now();
        let d = (now - self.last).as_secs_f32();
        self.last = now;
        if d > 0.002 {
            self.marks.push((name, d));
        }
    }

    pub fn end_update(&mut self) {
        self.mark("update (rest)");
        self.update = std::mem::take(&mut self.marks);
    }

    /// end of draw: if update + draw (or the gap since the last frame) was too slow, write it down
    pub fn end_frame(&mut self, extra: &str) {
        let gap = self.gap;
        self.mark("draw (rest)");
        let upd: f32 = self.update.iter().map(|m| m.1).sum();
        let drw: f32 = self.marks.iter().map(|m| m.1).sum();
        if (upd + drw > SLOW || gap > SLOW * 2.0) && self.on && self.written < 400 {
            let mut all: Vec<(&str, f32)> = self.update.iter().chain(self.marks.iter()).cloned().collect();
            all.sort_by(|a, b| b.1.total_cmp(&a.1));
            let parts: Vec<String> = all.iter().take(6).map(|(n, d)| format!("{} {:.0}ms", n, d * 1000.0)).collect();
            let line = format!(
                "{} frame {:.0}ms (update {:.0}ms, draw {:.0}ms, gap {:.0}ms) | {} | {}\n",
                crate::world::now_secs(),
                (upd + drw) * 1000.0,
                upd * 1000.0,
                drw * 1000.0,
                gap * 1000.0,
                parts.join(", "),
                extra
            );
            eprint!("LAG {}", line);
            let p = crate::world::save_path().with_file_name("aetherblock_lag.txt");
            if self.written == 0 {
                // keep only the newest session
                let _ = std::fs::write(&p, format!("AetherBlock v{} lag report\n", env!("CARGO_PKG_VERSION")));
            }
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(&p) {
                let _ = std::io::Write::write_all(&mut f, line.as_bytes());
            }
            self.written += 1;
        }
    }
}

//! Timed events. The Christmas event runs from 24 December 00:00 to 31 December 23:59 (Italian
//! time). The dates come from the AetherBlock server (so they can be moved without an update,
//! and a wrong PC clock doesn't matter); without internet the dates below are used.
//! While it runs: a Christmas tree in every village, villagers in Christmas clothes, festive and
//! gentler monsters, and Santa's Village, a land that exists only during the event.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

/// 2026-12-24 00:00 CET and 2026-12-31 23:59:59 CET
const XMAS_START: i64 = 1_798_066_800;
const XMAS_END: i64 = 1_798_757_999;

static ON: AtomicBool = AtomicBool::new(false);
static START: AtomicI64 = AtomicI64::new(XMAS_START);
static END: AtomicI64 = AtomicI64::new(XMAS_END);
/// server time minus this computer's time
static OFFSET: AtomicI64 = AtomicI64::new(0);

/// the Christmas event is on
pub fn xmas() -> bool {
    ON.load(Ordering::Relaxed)
}

fn local_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// works out whether the event is on (called every frame; cheap)
pub fn tick() {
    let on = match std::env::var("AETHER_XMAS").ok().as_deref() {
        Some("0") => false,
        Some(_) => true,
        None => {
            let now = local_now() + OFFSET.load(Ordering::Relaxed);
            now >= START.load(Ordering::Relaxed) && now <= END.load(Ordering::Relaxed)
        }
    };
    ON.store(on, Ordering::Relaxed);
}

/// asks the server for the event dates and its clock (in the background)
pub fn fetch(api: String) {
    std::thread::spawn(move || fetch_now(&api));
}

/// the same, waiting for the answer
pub fn fetch_now(api: &str) {
    {
        let Ok(r) = crate::http::request("GET", &format!("{}/config", api.trim_end_matches('/')), None, &[]) else { return };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&r.body) else { return };
        if let Some(now) = v["now"].as_i64() {
            OFFSET.store(now - local_now(), Ordering::Relaxed);
        }
        if let (Some(s), Some(e)) = (v["xmas"]["start"].as_i64(), v["xmas"]["end"].as_i64()) {
            START.store(s, Ordering::Relaxed);
            END.store(e, Ordering::Relaxed);
        }
        tick();
    }
}

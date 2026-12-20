// Menus (title, pause, settings, inventory) and in-game HUD. All text in English.

/// Christmas event: a festive "Merry Christmas!" over the title, with holly, sparkles and snow
fn merry_christmas(ui: &mut Batch, w: f32, h: f32, ty: f32, sc: f32, t: f32) {
    let hsh = |i: u32, s: u32| -> f32 {
        let mut x = i.wrapping_mul(0x9E37_79B9) ^ s.wrapping_mul(0x85EB_CA6B);
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^= x >> 12;
        (x % 10_000) as f32 / 10_000.0
    };
    // snow falling over the whole title screen
    for i in 0..90u32 {
        let speed = 0.025 + hsh(i, 1) * 0.05;
        let y = ((hsh(i, 2) + t * speed) % 1.0) * (h + 20.0) - 10.0;
        let x = (hsh(i, 3) * w + (t * 0.6 + i as f32).sin() * 14.0 * sc).rem_euclid(w);
        let s = (0.8 + hsh(i, 4) * 1.6) * sc;
        ui.rect(x, y, s, s, [1.0, 1.0, 1.0, 0.45 + hsh(i, 5) * 0.4]);
    }
    let text = "Merry Christmas!";
    let ls = sc * 2.6;
    let tw = Batch::text_width(text, ls);
    let x0 = w * 0.5 - tw * 0.5;
    let y0 = ty - 26.0 * sc;
    let colors = [[0.92, 0.16, 0.18, 1.0], [0.2, 0.75, 0.3, 1.0], [1.0, 0.82, 0.25, 1.0]];
    let mut k = 0;
    for (i, ch) in text.chars().enumerate() {
        let x = x0 + i as f32 * 6.0 * ls;
        if ch == ' ' {
            continue;
        }
        // each letter bobs on a gentle wave
        let y = y0 + (t * 2.6 - i as f32 * 0.55).sin() * 2.2 * sc;
        let s = ch.to_string();
        // a frosty white outline, a dark shadow, then the letter in red, green or gold
        ui.text(&s, x + ls * 0.9, y + ls * 0.9, ls, [0.05, 0.02, 0.05, 0.7]);
        for (dx, dy) in [(-1.0f32, 0.0f32), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            ui.text(&s, x + dx * ls * 0.45, y + dy * ls * 0.45, ls, [1.0, 1.0, 1.0, 0.95]);
        }
        let c = colors[k % 3];
        k += 1;
        ui.text(&s, x, y, ls, c);
    }
    // holly on both sides: two leaves and three red berries
    let sc0 = sc;
    let sc = sc * 1.7;
    for side in [-1.0f32, 1.0] {
        let cx = if side < 0.0 { x0 - 10.0 * sc } else { x0 + tw + 10.0 * sc };
        let cy = y0 + 9.0 * sc0;
        let leaf = [0.12, 0.55, 0.22, 1.0];
        let dark = [0.06, 0.36, 0.14, 1.0];
        for (dir, c) in [(-1.0f32, leaf), (1.0, dark)] {
            for j in 0..5 {
                let fx = cx + dir * (j as f32 * 1.6 + 1.0) * sc;
                let th = (2.2 - (j as f32 - 2.0).abs() * 0.5) * sc;
                ui.rect(fx - 0.8 * sc, cy - th, 1.8 * sc, th * 2.0, c);
            }
        }
        for (bx, by) in [(-1.2f32, -1.6f32), (1.0, -1.4), (0.0, 0.2)] {
            let r = 1.5 * sc;
            ui.rect(cx + bx * sc - r * 0.5, cy + by * sc - r * 0.5, r, r, [0.85, 0.08, 0.1, 1.0]);
            ui.rect(cx + bx * sc - r * 0.5, cy + by * sc - r * 0.5, r * 0.45, r * 0.45, [1.0, 0.6, 0.6, 1.0]);
        }
    }
    let sc = sc0;
    // twinkling golden sparkles around the words
    for i in 0..8u32 {
        let a = (t * 1.7 + hsh(i, 7) * 6.28).sin();
        if a < 0.3 {
            continue;
        }
        let sx = x0 - 8.0 * sc + hsh(i, 8) * (tw + 16.0 * sc);
        let sy = y0 - 6.0 * sc + hsh(i, 9) * 26.0 * sc;
        let s = (a - 0.3) * 3.0 * sc;
        let c = [1.0, 0.92, 0.55, (a - 0.3) * 1.4];
        ui.rect(sx - s, sy - 0.4 * sc, s * 2.0, 0.8 * sc, c);
        ui.rect(sx - 0.4 * sc, sy - s, 0.8 * sc, s * 2.0, c);
    }
}
use crate::blocks::*;
use crate::ui::Batch;
use crate::{Screen, Stage, MAX_RD};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Tab {
    Video,
    Audio,
    Controls,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum SliderId {
    RenderDist,
    Fov,
    ShadowQ,
    Sens,
    Master,
    Sfx,
    Ambient,
    Music,
    MaxFps,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum ToggleId {
    Shadows,
    Bloom,
    Rays,
    Particles,
    Bob,
    Fullscreen,
    ShowFps,
    InvertY,
    AutoJump,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Act {
    Play,
    Resume,
    OpenSettings,
    Done,
    SaveWorld,
    SaveQuit,
    Quit,
    NewWorld,
    Tab(Tab),
    CycleQuality,
    AutoDetect,
    Singleplayer,
    Multiplayer,
    PlaySelected,
    CreateNew,
    DoCreate,
    DeleteWorld,
    BackToTitle,
    BackToWorlds,
    QuitToTitle,
    JoinFriend(usize),
    AcceptInvite(usize),
    DismissInvite(usize),
    InviteFriend(usize),
    JoinCode,
    /// host: accept players straight at this computer's address (port forwarding)
    ToggleDirect,
    OpenToFriends,
    InviteMenu,
    BackToPause,
    Character,
    Kick(u32),
    Ban(u32),
    LookStep(usize, i32),
    LookRandom,
    LookDone,
    ToggleMode,
    Respawn,
    OpenFriends,
    OpenAchievements,
    FriendsBack,
    FriendAdd,
    FriendAccept(usize),
    FriendDecline(usize),
    FriendChat(usize),
    FriendRemove,
    ChatSend,
}

/// "Friends" with how many things are waiting
fn friends_label(st: &Stage) -> String {
    let n = st.social.pending();
    if n > 0 {
        format!("Friends  (+{})", n)
    } else {
        "Friends".to_string()
    }
}

/// (left panel x, right panel x, top, left width, right width, height)
pub fn friends_layout(st: &Stage) -> (f32, f32, f32, f32, f32, f32) {
    let u = ui_scale(st);
    let (w, h) = st.screen_size;
    let lw = (210.0 * u).min(w * 0.4);
    let rw = (300.0 * u).min(w * 0.55);
    let gap = 12.0 * u;
    let x0 = w * 0.5 - (lw + gap + rw) * 0.5;
    let top = h * 0.1 + 24.0 * u;
    let ph = h - top - 60.0 * u;
    (x0, x0 + lw + gap, top, lw, rw, ph)
}

pub enum Kind {
    Button(String, Act, bool),
    TextField(u8, String, String, bool),
    WorldEntry(usize, String, String, bool),
    Slider(SliderId, String, f32),
    Toggle(ToggleId, String, bool),
    Label(String, f32, [f32; 4]),
    Swatch([f32; 4]),
}

pub struct Item {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub kind: Kind,
}

static DELETE_CLICK: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    (miniquad::date::now() * 1000.0) as u64
}

pub fn ui_scale(st: &Stage) -> f32 {
    // whole steps (crisp pixel font), rounded down so every screen keeps at least 360 units of height
    (st.screen_size.1 / 360.0).min(st.screen_size.0 / 600.0).floor().clamp(1.5, 4.0)
}

fn slider_value(st: &Stage, id: SliderId) -> (f32, String) {
    let c = &st.cfg;
    match id {
        SliderId::RenderDist => (((c.render_distance - 4) as f32 / (MAX_RD - 4) as f32), format!("Render Distance: {} chunks", c.render_distance)),
        SliderId::Fov => ((c.fov - 50.0) / 60.0, format!("Field of View: {:.0}", c.fov)),
        SliderId::ShadowQ => (c.shadow_quality as f32 / 2.0, format!("Shadow Quality: {}", ["Low", "Medium", "High"][c.shadow_quality.clamp(0, 2) as usize])),
        SliderId::Sens => ((c.sensitivity - 0.1) / 2.9, format!("Mouse Sensitivity: {:.0}%", c.sensitivity * 100.0)),
        SliderId::Master => (c.master, format!("Master Volume: {:.0}%", c.master * 100.0)),
        SliderId::Sfx => (c.sfx, format!("Effects: {:.0}%", c.sfx * 100.0)),
        SliderId::Ambient => (c.ambient, format!("Ambience: {:.0}%", c.ambient * 100.0)),
        SliderId::Music => (c.music, format!("Music: {:.0}%", c.music * 100.0)),
        SliderId::MaxFps => {
            let steps = crate::settings::FPS_STEPS;
            let i = steps.iter().position(|&x| x == c.max_fps).unwrap_or(1);
            (i as f32 / (steps.len() - 1) as f32, if c.max_fps == 0 { "Max FPS: Unlimited".to_string() } else { format!("Max FPS: {}", c.max_fps) })
        }
    }
}

fn set_slider(st: &mut Stage, id: SliderId, f: f32) {
    let f = f.clamp(0.0, 1.0);
    if matches!(id, SliderId::RenderDist | SliderId::ShadowQ) {
        st.cfg.quality = 4;
    }
    let c = &mut st.cfg;
    match id {
        SliderId::RenderDist => c.render_distance = (4.0 + f * (MAX_RD - 4) as f32).round() as i32,
        SliderId::Fov => c.fov = (50.0 + f * 60.0).round(),
        SliderId::ShadowQ => c.shadow_quality = (f * 2.0).round() as i32,
        SliderId::Sens => c.sensitivity = ((0.1 + f * 2.9) * 20.0).round() / 20.0,
        SliderId::Master => c.master = (f * 20.0).round() / 20.0,
        SliderId::Sfx => c.sfx = (f * 20.0).round() / 20.0,
        SliderId::Ambient => c.ambient = (f * 20.0).round() / 20.0,
        SliderId::Music => c.music = (f * 20.0).round() / 20.0,
        SliderId::MaxFps => {
            let steps = crate::settings::FPS_STEPS;
            c.max_fps = steps[(f * (steps.len() - 1) as f32).round() as usize];
        }
    }
}

fn toggle_value(st: &Stage, id: ToggleId) -> (bool, &'static str) {
    let c = &st.cfg;
    match id {
        ToggleId::Shadows => (c.shadows, "Shadows"),
        ToggleId::Bloom => (c.bloom, "Bloom & Glow"),
        ToggleId::Rays => (c.god_rays, "Light Rays"),
        ToggleId::Particles => (c.particles, "Particles"),
        ToggleId::Bob => (c.view_bob, "View Bobbing"),
        ToggleId::Fullscreen => (c.fullscreen, "Fullscreen"),
        ToggleId::ShowFps => (c.show_fps, "Show FPS"),
        ToggleId::InvertY => (c.invert_y, "Invert Mouse Y"),
        ToggleId::AutoJump => (c.auto_jump, "Auto-Jump"),
    }
}

fn flip_toggle(st: &mut Stage, id: ToggleId) {
    if matches!(id, ToggleId::Shadows | ToggleId::Bloom | ToggleId::Rays | ToggleId::Particles) {
        st.cfg.quality = 4;
    }
    let c = &mut st.cfg;
    match id {
        ToggleId::Shadows => c.shadows = !c.shadows,
        ToggleId::Bloom => c.bloom = !c.bloom,
        ToggleId::Rays => c.god_rays = !c.god_rays,
        ToggleId::Particles => c.particles = !c.particles,
        ToggleId::Bob => c.view_bob = !c.view_bob,
        ToggleId::Fullscreen => c.fullscreen = !c.fullscreen,
        ToggleId::ShowFps => c.show_fps = !c.show_fps,
        ToggleId::InvertY => c.invert_y = !c.invert_y,
        ToggleId::AutoJump => c.auto_jump = !c.auto_jump,
    }
}

pub fn items(st: &Stage) -> Vec<Item> {
    let (w, h) = st.screen_size;
    let u = ui_scale(st);
    let bw = 150.0 * u;
    let bh = 20.0 * u;
    let gap = 6.0 * u;
    let cx = w * 0.5;
    let mut v = Vec::new();
    let btn = |v: &mut Vec<Item>, y: f32, label: &str, act: Act, enabled: bool| {
        v.push(Item { x: cx - bw * 0.5, y, w: bw, h: bh, kind: Kind::Button(label.to_string(), act, enabled) });
    };
    match st.screen {
        Screen::Title => {
            let mut y = h * 0.5;
            btn(&mut v, y, "Singleplayer", Act::Singleplayer, true);
            y += bh + gap;
            btn(&mut v, y, "Multiplayer", Act::Multiplayer, true);
            y += bh + gap;
            btn(&mut v, y, &friends_label(st), Act::OpenFriends, st.session.is_some());
            y += bh + gap;
            if st.title_char.is_none() {
                btn(&mut v, y, if st.online() { "Character" } else { "Character (offline)" }, Act::Character, st.online());
                y += bh + gap;
            }
            btn(&mut v, y, "Options", Act::OpenSettings, true);
            y += bh + gap;
            // the button under the turning character on the right
            if let Some([x, ty, cw, ch]) = st.title_char {
                let w2 = bw * 0.6;
                let on = st.online();
                v.push(Item { x: x + cw * 0.5 - w2 * 0.5, y: ty + ch + 8.0 * u, w: w2, h: bh, kind: Kind::Button("Character".into(), Act::Character, on) });
                if !on {
                    let msg = if st.session.is_none() { "Sign in to change your look" } else { "Connect to the internet to change your look" };
                    v.push(Item { x: x + cw * 0.5, y: ty + ch + 12.0 * u + bh, w: 0.0, h: 0.0, kind: Kind::Label(msg.into(), (u * 0.75).max(1.0), [1.0, 0.75, 0.6, 0.95]) });
                }
            }
            btn(&mut v, y, "Quit Game", Act::Quit, true);
        }
        Screen::Singleplayer => {
            let top = h * 0.1;
            v.push(Item { x: cx, y: top, w: 0.0, h: 0.0, kind: Kind::Label("Select World".into(), 2.5 * u, [0.6, 0.95, 1.0, 1.0]) });
            let lw = 240.0 * u;
            let eh = 26.0 * u;
            let list_top = top + 26.0 * u;
            let bottom = h - 2.0 * (bh + gap) - 22.0 * u;
            let max_rows = (((bottom - list_top) / (eh + gap)).floor() as usize).max(1);
            if st.worlds.is_empty() {
                v.push(Item { x: cx, y: list_top + 30.0 * u, w: 0.0, h: 0.0, kind: Kind::Label("No worlds yet - create your first one!".into(), u, [0.85, 0.85, 1.0, 0.9]) });
            }
            for (row, i) in (st.world_scroll..st.worlds.len()).take(max_rows).enumerate() {
                let w = &st.worlds[i];
                let line2 = format!("Last played {}  -  {}  -  Seed {}", crate::world::time_ago(w.last_played), w.mode, w.seed);
                v.push(Item { x: cx - lw * 0.5, y: list_top + row as f32 * (eh + gap), w: lw, h: eh, kind: Kind::WorldEntry(i, w.name.clone(), line2, st.sel_world == Some(i)) });
            }
            let sel = st.sel_world.is_some();
            let half = (lw - gap) * 0.5;
            let y1 = h - 2.0 * (bh + gap) - 12.0 * u;
            v.push(Item { x: cx - lw * 0.5, y: y1, w: half, h: bh, kind: Kind::Button("Play Selected World".into(), Act::PlaySelected, sel) });
            v.push(Item { x: cx + gap * 0.5, y: y1, w: half, h: bh, kind: Kind::Button("Create New World".into(), Act::CreateNew, true) });
            let y2 = y1 + bh + gap;
            let t0 = DELETE_CLICK.load(Ordering::Relaxed);
            let confirm = t0 > 0 && now_ms().saturating_sub(t0) < 3000;
            v.push(Item { x: cx - lw * 0.5, y: y2, w: half, h: bh, kind: Kind::Button(if confirm { "Click again to delete".into() } else { "Delete".into() }, Act::DeleteWorld, sel) });
            v.push(Item { x: cx + gap * 0.5, y: y2, w: half, h: bh, kind: Kind::Button("Back".into(), Act::BackToTitle, true) });
        }
        Screen::CreateWorld => {
            let top = h * 0.14;
            v.push(Item { x: cx, y: top, w: 0.0, h: 0.0, kind: Kind::Label("Create New World".into(), 2.5 * u, [0.6, 0.95, 1.0, 1.0]) });
            let fw = 250.0 * u;
            let mut y = top + 36.0 * u;
            v.push(Item { x: cx - fw * 0.5, y: y - 11.0 * u, w: 1.0, h: 0.0, kind: Kind::Label("World Name".into(), u, [0.85, 0.85, 1.0, 1.0]) });
            v.push(Item { x: cx - fw * 0.5, y, w: fw, h: bh, kind: Kind::TextField(1, "New World".into(), st.new_name.clone(), st.focus == 1) });
            y += bh + 22.0 * u;
            v.push(Item { x: cx - fw * 0.5, y: y - 11.0 * u, w: 1.0, h: 0.0, kind: Kind::Label("Seed".into(), u, [0.85, 0.85, 1.0, 1.0]) });
            v.push(Item { x: cx - fw * 0.5, y, w: fw, h: bh, kind: Kind::TextField(2, "Leave blank for a random seed".into(), st.new_seed.clone(), st.focus == 2) });
            y += bh + gap * 2.0;
            let mode = if st.new_survival { "Game Mode: Survival" } else { "Game Mode: Creative" };
            v.push(Item { x: cx - fw * 0.5, y, w: fw, h: bh, kind: Kind::Button(mode.into(), Act::ToggleMode, true) });
            y += bh + 4.0 * u;
            let hint = if st.new_survival { "Gather resources, craft tools and stay alive" } else { "Unlimited blocks, flight and no damage" };
            v.push(Item { x: cx, y, w: 0.0, h: 0.0, kind: Kind::Label(hint.into(), u, [0.7, 0.7, 0.85, 0.8]) });
            y += 18.0 * u;
            let half = (fw - gap) * 0.5;
            v.push(Item { x: cx - fw * 0.5, y, w: half, h: bh, kind: Kind::Button("Create World".into(), Act::DoCreate, true) });
            v.push(Item { x: cx + gap * 0.5, y, w: half, h: bh, kind: Kind::Button("Cancel".into(), Act::BackToWorlds, true) });
        }
        Screen::Loading => {
            let dots = ".".repeat(((now_ms() / 400) % 4) as usize);
            let (name, status) = match &st.mp {
                Some(m) if m.role == crate::mp::Role::Client => (
                    if m.world_name.is_empty() { "Multiplayer".to_string() } else { m.world_name.clone() },
                    if st.mp_status.is_empty() { format!("Loading world{}", dots) } else { format!("{}{}", st.mp_status.trim_end_matches("..."), dots) },
                ),
                _ => (st.current_world.as_ref().map(|w| w.name.clone()).unwrap_or_default(), format!("Generating terrain{}", dots)),
            };
            v.push(Item { x: cx, y: h * 0.42, w: 0.0, h: 0.0, kind: Kind::Label(name, 2.5 * u, [0.6, 0.95, 1.0, 1.0]) });
            v.push(Item { x: cx, y: h * 0.42 + 30.0 * u, w: 0.0, h: 0.0, kind: Kind::Label(status, u * 1.5, [1.0, 1.0, 1.0, 0.95]) });
            if st.mp.is_some() {
                btn(&mut v, h * 0.42 + 60.0 * u, "Cancel", Act::QuitToTitle, true);
            }
        }
        Screen::Dead => {
            let y = h * 0.5;
            v.push(Item { x: cx, y: h * 0.3, w: 0.0, h: 0.0, kind: Kind::Label("You Died!".into(), 4.0 * u, [1.0, 0.35, 0.3, 1.0]) });
            v.push(Item { x: cx, y: h * 0.3 + 40.0 * u, w: 0.0, h: 0.0, kind: Kind::Label(st.death_msg.clone(), u, [1.0, 0.9, 0.9, 0.9]) });
            btn(&mut v, y, "Respawn", Act::Respawn, true);
            if st.mp_role() == Some(crate::mp::Role::Client) {
                btn(&mut v, y + bh + gap, "Disconnect", Act::QuitToTitle, true);
            } else {
                btn(&mut v, y + bh + gap, "Save and Quit to Title", Act::SaveQuit, true);
            }
        }
        Screen::Paused => {
            let mut y = h * 0.34;
            v.push(Item { x: cx, y: y - 34.0 * u, w: 0.0, h: 0.0, kind: Kind::Label("Game Paused".into(), 2.5 * u, [0.6, 0.95, 1.0, 1.0]) });
            btn(&mut v, y, "Back to Game", Act::Resume, true);
            y += bh + gap;
            btn(&mut v, y, "Options", Act::OpenSettings, true);
            y += bh + gap;
            btn(&mut v, y, &format!("Achievements ({}/{})", st.goals.got.len(), crate::quests::ACHIEVEMENTS.len()), Act::OpenAchievements, true);
            y += bh + gap;
            if st.session.is_some() {
                btn(&mut v, y, &friends_label(st), Act::OpenFriends, true);
                y += bh + gap;
            }
            match st.mp_role() {
                Some(crate::mp::Role::Client) => {
                    btn(&mut v, y, "Disconnect", Act::QuitToTitle, true);
                }
                role => {
                    if role == Some(crate::mp::Role::Host) {
                        btn(&mut v, y, "Invite Friends", Act::InviteMenu, true);
                    } else if st.session.is_some() {
                        btn(&mut v, y, "Open to Friends", Act::OpenToFriends, true);
                    } else {
                        btn(&mut v, y, "Sign in to play online", Act::OpenToFriends, false);
                    }
                    y += bh + gap;
                    btn(&mut v, y, "Save World", Act::SaveWorld, true);
                    y += bh + gap;
                    btn(&mut v, y, "Save & Quit to Title", Act::QuitToTitle, true);
                    if let Some(m) = st.mp.as_ref() {
                        let n = m.players.len();
                        let txt = format!("Open to friends - {} player{} connected", n, if n == 1 { "" } else { "s" });
                        v.push(Item { x: cx, y: y + bh + 10.0 * u, w: 0.0, h: 0.0, kind: Kind::Label(txt, u, [0.5, 1.0, 0.7, 1.0]) });
                    }
                }
            }
        }
        Screen::Character => {
            let pw = 250.0 * u;
            let x0 = (w * 0.56).min(w - pw - 20.0 * u);
            let rh = 14.0 * u;
            let rg = 2.5 * u;
            let rows = crate::character::LOOK_LEN as f32;
            let total = 26.0 * u + rows * (rh + rg) + 8.0 * u + bh;
            let mut y = ((h - total) * 0.5).max(10.0 * u);
            v.push(Item { x: x0 + pw * 0.5, y, w: 0.0, h: 0.0, kind: Kind::Label("Character".into(), 2.5 * u, [0.6, 0.95, 1.0, 1.0]) });
            y += 26.0 * u;
            for f in crate::character::EDITOR_ORDER {
                let ly = y + (rh - 7.0 * u) * 0.5;
                v.push(Item { x: x0, y: ly, w: 1.0, h: 0.0, kind: Kind::Label(crate::character::FIELD_NAMES[f].into(), u, [0.85, 0.85, 1.0, 1.0]) });
                let bx0 = x0 + 98.0 * u;
                let bw2 = 16.0 * u;
                v.push(Item { x: bx0, y, w: bw2, h: rh, kind: Kind::Button("<".into(), Act::LookStep(f, -1), true) });
                v.push(Item { x: x0 + pw - bw2, y, w: bw2, h: rh, kind: Kind::Button(">".into(), Act::LookStep(f, 1), true) });
                let mid = (bx0 + bw2 + x0 + pw - bw2) * 0.5;
                let name = st.look.value_name(f).to_string();
                let tw = Batch::text_width(&name, u);
                let mut tx = mid;
                if let Some(c) = st.look.swatch(f) {
                    let col = [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0];
                    let sw = 9.0 * u;
                    let sx = mid - (tw + sw + 4.0 * u) * 0.5;
                    v.push(Item { x: sx, y: y + (rh - sw) * 0.5, w: sw, h: sw, kind: Kind::Swatch(col) });
                    tx = sx + sw + 4.0 * u + tw * 0.5;
                }
                v.push(Item { x: tx, y: ly, w: 0.0, h: 0.0, kind: Kind::Label(name, u, [1.0, 1.0, 1.0, 1.0]) });
                y += rh + rg;
            }
            y += 8.0 * u;
            let half = (pw - gap) * 0.5;
            v.push(Item { x: x0, y, w: half, h: bh, kind: Kind::Button("Randomize".into(), Act::LookRandom, true) });
            v.push(Item { x: x0 + half + gap, y, w: half, h: bh, kind: Kind::Button("Done".into(), Act::LookDone, true) });
        }
        Screen::Achievements => {
            let list = &crate::quests::ACHIEVEMENTS;
            let rows = list.len().div_ceil(2);
            let rh = 19.0 * u;
            let colw = 190.0 * u;
            let top = (h * 0.5 - rows as f32 * rh * 0.5).max(50.0 * u);
            v.push(Item { x: cx, y: top - 30.0 * u, w: 0.0, h: 0.0, kind: Kind::Label(format!("Achievements  {}/{}", st.goals.got.len(), list.len()), 2.0 * u, [1.0, 0.85, 0.4, 1.0]) });
            for (k, (title, desc)) in list.iter().enumerate() {
                let got = st.goals.got.contains(&(k as u8));
                let x = cx - colw - 6.0 * u + (k % 2) as f32 * (colw + 12.0 * u);
                let y = top + (k / 2) as f32 * rh;
                let mark = if got { "[x] " } else { "[ ] " };
                v.push(Item { x, y, w: 1.0, h: 0.0, kind: Kind::Label(format!("{}{}", mark, title), u, if got { [1.0, 0.9, 0.4, 1.0] } else { [0.75, 0.75, 0.85, 1.0] }) });
                v.push(Item { x: x + 16.0 * u, y: y + 9.0 * u, w: 1.0, h: 0.0, kind: Kind::Label(desc.to_string(), (u * 0.7).max(1.0), [0.8, 0.8, 0.9, if got { 0.9 } else { 0.6 }]) });
            }
            let mut y = top + rows as f32 * rh + 8.0 * u;
            if let Some(f) = st.favour_hud() {
                v.push(Item { x: cx, y, w: 0.0, h: 0.0, kind: Kind::Label(f, u, [1.0, 0.85, 0.6, 1.0]) });
                y += 14.0 * u;
            }
            btn(&mut v, y + 4.0 * u, "Back", Act::BackToPause, true);
        }
        Screen::Friends => {
            let (lx, rx, top, lw, rw, ph) = friends_layout(st);
            let rh = 18.0 * u;
            let small = (u * 0.75).max(1.0);
            v.push(Item { x: cx, y: top - 22.0 * u, w: 0.0, h: 0.0, kind: Kind::Label("Friends".into(), 2.5 * u, [0.6, 0.95, 1.0, 1.0]) });
            let pad = 8.0 * u;
            let x = lx + pad;
            let iw = lw - pad * 2.0;
            let mut y = top + pad;
            // add a friend
            v.push(Item { x, y, w: 1.0, h: 0.0, kind: Kind::Label("Add a friend".into(), small, [0.85, 0.85, 1.0, 1.0]) });
            y += 10.0 * u;
            v.push(Item { x, y, w: iw - 46.0 * u, h: rh, kind: Kind::TextField(4, "Player name".into(), st.friend_input.clone(), st.focus == 4) });
            v.push(Item { x: x + iw - 42.0 * u, y, w: 42.0 * u, h: rh, kind: Kind::Button("Add".into(), Act::FriendAdd, !st.friend_input.is_empty()) });
            y += rh + 8.0 * u;
            let bottom = top + ph - pad;
            // requests
            for (i, n) in st.social.incoming.iter().enumerate().take(3) {
                v.push(Item { x, y, w: 1.0, h: 0.0, kind: Kind::Label(n.clone(), u, [1.0, 0.9, 0.5, 1.0]) });
                v.push(Item { x, y: y + 9.0 * u, w: 1.0, h: 0.0, kind: Kind::Label("Friend request".into(), small, [1.0, 0.9, 0.6, 0.9]) });
                v.push(Item { x: x + iw - 72.0 * u, y, w: 50.0 * u, h: rh, kind: Kind::Button("Accept".into(), Act::FriendAccept(i), true) });
                v.push(Item { x: x + iw - 20.0 * u, y, w: 20.0 * u, h: rh, kind: Kind::Button("X".into(), Act::FriendDecline(i), true) });
                y += rh + 4.0 * u;
            }
            // world invites
            for (i, inv) in st.social.invites.iter().enumerate().take(3) {
                let txt = format!("Invite to {}", if inv.3.is_empty() { "their world" } else { &inv.3 });
                v.push(Item { x, y, w: 1.0, h: 0.0, kind: Kind::Label(inv.1.clone(), u, [0.6, 1.0, 0.7, 1.0]) });
                v.push(Item { x, y: y + 9.0 * u, w: 1.0, h: 0.0, kind: Kind::Label(txt, small, [0.6, 1.0, 0.75, 0.9]) });
                v.push(Item { x: x + iw - 72.0 * u, y, w: 50.0 * u, h: rh, kind: Kind::Button("Join".into(), Act::AcceptInvite(i), true) });
                v.push(Item { x: x + iw - 20.0 * u, y, w: 20.0 * u, h: rh, kind: Kind::Button("X".into(), Act::DismissInvite(i), true) });
                y += rh + 4.0 * u;
            }
            y += 4.0 * u;
            v.push(Item { x, y, w: 1.0, h: 0.0, kind: Kind::Label(format!("Your friends ({})", st.social.friends.len()), small, [0.6, 0.95, 1.0, 1.0]) });
            y += 11.0 * u;
            if st.social.friends.is_empty() {
                v.push(Item { x, y: y + 2.0 * u, w: 1.0, h: 0.0, kind: Kind::Label("No friends yet".into(), small, [0.8, 0.8, 0.9, 0.9]) });
            }
            let mut fr: Vec<(usize, &crate::mp::FriendInfo)> = st.social.friends.iter().enumerate().collect();
            fr.sort_by_key(|(_, f)| (f.unread == 0, !f.online, f.name.to_lowercase()));
            for (i, f) in fr {
                if y + rh > bottom {
                    break;
                }
                let sel = st.friend_sel.as_deref() == Some(f.name.as_str());
                let status = if !f.online { crate::ui::offline_text(f.seen) } else if let Some(w) = &f.world { if f.room.is_some() { format!("In {} - open", w) } else { f.status.clone() } } else { f.status.clone() };
                let dot = if f.online { [0.35, 1.0, 0.45, 1.0] } else { [0.45, 0.45, 0.5, 1.0] };
                v.push(Item { x, y: y + 2.0 * u, w: 5.0 * u, h: 5.0 * u, kind: Kind::Swatch(dot) });
                v.push(Item { x: x + 8.0 * u, y, w: 1.0, h: 0.0, kind: Kind::Label(f.name.clone(), u, if sel { [0.5, 0.95, 1.0, 1.0] } else if f.online { [1.0, 1.0, 1.0, 1.0] } else { [0.65, 0.65, 0.75, 0.95] }) });
                v.push(Item { x: x + 8.0 * u, y: y + 9.0 * u, w: 1.0, h: 0.0, kind: Kind::Label(status, small, [0.7, 0.75, 0.9, 0.9]) });
                let label = if f.unread > 0 { format!("Chat +{}", f.unread) } else { "Chat".to_string() };
                v.push(Item { x: x + iw - 52.0 * u, y, w: 52.0 * u, h: rh, kind: Kind::Button(label, Act::FriendChat(i), !sel) });
                if f.online && f.room.is_some() && st.mp.is_none() {
                    v.push(Item { x: x + iw - 92.0 * u, y, w: 38.0 * u, h: rh, kind: Kind::Button("Join".into(), Act::JoinFriend(i), true) });
                }
                y += rh + 4.0 * u;
            }
            // conversation
            let x = rx + pad;
            let iw = rw - pad * 2.0;
            let mut y = top + pad;
            match &st.friend_sel {
                None => {
                    v.push(Item { x: rx + rw * 0.5, y: top + ph * 0.45, w: 0.0, h: 0.0, kind: Kind::Label("Pick a friend to chat with".into(), u, [0.8, 0.8, 0.95, 0.9]) });
                }
                Some(name) => {
                    v.push(Item { x, y, w: 1.0, h: 0.0, kind: Kind::Label(format!("Chat with {}", name), u * 1.2, [1.0, 0.85, 0.5, 1.0]) });
                    v.push(Item { x: x + iw - 52.0 * u, y: y - 2.0 * u, w: 52.0 * u, h: 14.0 * u, kind: Kind::Button("Remove".into(), Act::FriendRemove, true) });
                    y += 16.0 * u;
                    let input_y = top + ph - pad - rh;
                    let line_h = 9.5 * small;
                    let max_lines = (((input_y - 6.0 * u) - y) / line_h).floor().max(1.0) as usize;
                    let chars = ((iw / (6.0 * small)) as usize).max(10);
                    let mut lines: Vec<(bool, String)> = Vec::new();
                    for (mine, text) in &st.chat_msgs {
                        for (k, l) in crate::friends::wrap(text, chars - 2).into_iter().enumerate() {
                            let _ = k;
                            lines.push((*mine, l));
                        }
                    }
                    if lines.is_empty() {
                        v.push(Item { x: rx + rw * 0.5, y: y + 20.0 * u, w: 0.0, h: 0.0, kind: Kind::Label("No messages yet - say hi!".into(), small, [0.8, 0.8, 0.95, 0.85]) });
                    }
                    let start = lines.len().saturating_sub(max_lines);
                    for (mine, l) in &lines[start..] {
                        if *mine {
                            v.push(Item { x: x + iw, y, w: -1.0, h: 0.0, kind: Kind::Label(l.clone(), small, [0.6, 0.95, 1.0, 1.0]) });
                        } else {
                            v.push(Item { x, y, w: 1.0, h: 0.0, kind: Kind::Label(l.clone(), small, [1.0, 1.0, 1.0, 1.0]) });
                        }
                        y += line_h;
                    }
                    let shown: String = {
                        let n = st.msg_input.chars().count();
                        let room = ((iw - 56.0 * u) / (6.0 * u)) as usize;
                        st.msg_input.chars().skip(n.saturating_sub(room.max(4))).collect()
                    };
                    v.push(Item { x, y: input_y, w: iw - 52.0 * u, h: rh, kind: Kind::TextField(5, "Write a message".into(), shown, st.focus == 5) });
                    v.push(Item { x: x + iw - 48.0 * u, y: input_y, w: 48.0 * u, h: rh, kind: Kind::Button("Send".into(), Act::ChatSend, !st.msg_input.trim().is_empty()) });
                }
            }
            if !st.friend_note.0.is_empty() && miniquad::date::now() - st.friend_note.1 < 5.0 {
                v.push(Item { x: cx, y: top + ph + 6.0 * u, w: 0.0, h: 0.0, kind: Kind::Label(st.friend_note.0.clone(), u, [1.0, 0.9, 0.55, 1.0]) });
            }
            btn(&mut v, top + ph + 20.0 * u, "Back", Act::FriendsBack, true);
        }
        Screen::Invite => {
            let top = h * 0.12;
            v.push(Item { x: cx, y: top, w: 0.0, h: 0.0, kind: Kind::Label("Invite Friends".into(), 2.5 * u, [0.6, 0.95, 1.0, 1.0]) });
            let lw = 240.0 * u;
            let rh = 20.0 * u;
            let mut y = top + 24.0 * u;
            // direct connections (port forwarding) next to the usual relay
            let hosting = st.mp.as_ref().map(|m| m.role == crate::mp::Role::Host).unwrap_or(false);
            let label = format!("Direct connections (port {}): {}", st.cfg.direct_port, if st.cfg.direct_host { "ON" } else { "OFF" });
            v.push(Item { x: cx - lw * 0.5, y, w: lw, h: 16.0 * u, kind: Kind::Button(label, Act::ToggleDirect, true) });
            y += 18.0 * u;
            let note = if !st.cfg.direct_host {
                "Off: friends join through the AetherBlock server (works everywhere)".to_string()
            } else if !st.direct_addr.is_empty() {
                format!("Friends can also join at {}", st.direct_addr)
            } else if hosting {
                "Starting...".to_string()
            } else {
                "Used when you open your world to friends".to_string()
            };
            v.push(Item { x: cx, y, w: 0.0, h: 0.0, kind: Kind::Label(note, (u * 0.75).max(1.0), [0.75, 0.85, 1.0, 0.9]) });
            y += 14.0 * u;
            if st.social.friends.is_empty() {
                v.push(Item { x: cx, y: y + 10.0 * u, w: 0.0, h: 0.0, kind: Kind::Label("No friends yet - add them in the launcher".into(), u, [0.85, 0.85, 1.0, 0.9]) });
                y += 30.0 * u;
            }
            // players currently in the world: kick / ban
            let mut here_list: Vec<(u32, String)> = st.mp.as_ref().map(|m| m.players.iter().map(|(id, p)| (*id, p.name.clone())).collect()).unwrap_or_default();
            here_list.sort();
            // test hook: AETHER_FAKE_HERE=n shows n made-up players in the list
            if let Some(n) = std::env::var("AETHER_FAKE_HERE").ok().and_then(|v| v.parse::<u32>().ok()) {
                here_list = (1..=n).map(|i| (i, format!("Player{:02}LongName", i))).collect();
            }
            if !here_list.is_empty() {
                v.push(Item { x: cx - lw * 0.5, y, w: 1.0, h: 0.0, kind: Kind::Label("In your world".into(), u, [0.6, 0.95, 1.0, 1.0]) });
                y += 14.0 * u;
                if here_list.len() <= 6 {
                    for (id, name) in here_list.iter() {
                        v.push(Item { x: cx - lw * 0.5, y: y + 5.0 * u, w: 1.0, h: 0.0, kind: Kind::Label(name.clone(), u * 1.1, [1.0, 1.0, 1.0, 1.0]) });
                        v.push(Item { x: cx + lw * 0.5 - 104.0 * u, y, w: 50.0 * u, h: rh, kind: Kind::Button("Kick".into(), Act::Kick(*id), true) });
                        v.push(Item { x: cx + lw * 0.5 - 50.0 * u, y, w: 50.0 * u, h: rh, kind: Kind::Button("Ban".into(), Act::Ban(*id), true) });
                        y += rh + gap;
                    }
                } else {
                    // up to 23 players: two compact columns
                    let ch = 11.0 * u;
                    let cw = (lw - 6.0 * u) * 0.5;
                    let rows = here_list.len().div_ceil(2);
                    for (i, (id, name)) in here_list.iter().enumerate() {
                        let x0 = cx - lw * 0.5 + if i < rows { 0.0 } else { cw + 6.0 * u };
                        let ry = y + (i % rows) as f32 * (ch + 1.5 * u);
                        let short: String = if name.chars().count() > 9 { name.chars().take(8).chain(std::iter::once('.')).collect() } else { name.clone() };
                        v.push(Item { x: x0, y: ry + 2.0 * u, w: 1.0, h: 0.0, kind: Kind::Label(short, u * 0.85, [1.0, 1.0, 1.0, 1.0]) });
                        v.push(Item { x: x0 + cw - 62.0 * u, y: ry, w: 32.0 * u, h: ch, kind: Kind::Button("Kick".into(), Act::Kick(*id), true) });
                        v.push(Item { x: x0 + cw - 28.0 * u, y: ry, w: 28.0 * u, h: ch, kind: Kind::Button("Ban".into(), Act::Ban(*id), true) });
                    }
                    y += rows as f32 * (ch + 1.5 * u);
                }
                y += 6.0 * u;
                v.push(Item { x: cx - lw * 0.5, y, w: 1.0, h: 0.0, kind: Kind::Label("Friends".into(), u, [0.6, 0.95, 1.0, 1.0]) });
                y += 14.0 * u;
            }
            let inside: Vec<String> = here_list.iter().map(|p| p.1.to_lowercase()).collect();
            // as many friends as fit above the Back button
            let room = ((h - 40.0 * u - y) / (rh + gap)).floor().max(0.0) as usize;
            for (i, f) in st.social.friends.iter().enumerate().take(10.min(room)) {
                let here = inside.contains(&f.name.to_lowercase());
                let status = if here { "In your world".to_string() } else if f.online { f.status.clone() } else { crate::ui::offline_text(f.seen) };
                v.push(Item { x: cx - lw * 0.5, y, w: 1.0, h: 0.0, kind: Kind::Label(f.name.clone(), u * 1.2, if f.online { [1.0, 1.0, 1.0, 1.0] } else { [0.6, 0.6, 0.7, 0.9] }) });
                v.push(Item { x: cx - lw * 0.5, y: y + 11.0 * u, w: 1.0, h: 0.0, kind: Kind::Label(status, (u * 0.75).max(1.0), [0.7, 0.75, 0.9, 0.9]) });
                v.push(Item { x: cx + lw * 0.5 - 70.0 * u, y, w: 70.0 * u, h: rh, kind: Kind::Button("Invite".into(), Act::InviteFriend(i), !here) });
                y += rh + gap;
            }
            btn(&mut v, y + 10.0 * u, "Back", Act::BackToPause, true);
        }
        Screen::Multiplayer => {
            let top = h * 0.1;
            v.push(Item { x: cx, y: top, w: 0.0, h: 0.0, kind: Kind::Label("Multiplayer".into(), 2.5 * u, [0.6, 0.95, 1.0, 1.0]) });
            let lw = 260.0 * u;
            let rh = 20.0 * u;
            let mut y = top + 26.0 * u;
            if !st.mp_error.is_empty() {
                v.push(Item { x: cx, y, w: 0.0, h: 0.0, kind: Kind::Label(st.mp_error.clone(), u, [1.0, 0.55, 0.5, 1.0]) });
                y += 16.0 * u;
            }
            match &st.session {
                None => {
                    v.push(Item { x: cx, y: y + 10.0 * u, w: 0.0, h: 0.0, kind: Kind::Label("Sign in with your Google account in the launcher".into(), u, [1.0, 1.0, 1.0, 0.95]) });
                    v.push(Item { x: cx, y: y + 24.0 * u, w: 0.0, h: 0.0, kind: Kind::Label("to play with your friends.".into(), u, [1.0, 1.0, 1.0, 0.95]) });
                    y += 50.0 * u;
                }
                Some(s) => {
                    v.push(Item { x: cx, y, w: 0.0, h: 0.0, kind: Kind::Label(format!("Signed in as {}", s.name), u, [0.5, 1.0, 0.7, 1.0]) });
                    y += 18.0 * u;
                    let mut rows = 0;
                    for (i, inv) in st.social.invites.iter().enumerate().take(4) {
                        let txt = format!("invited you to {}", if inv.3.is_empty() { "their world" } else { &inv.3 });
                        v.push(Item { x: cx - lw * 0.5, y, w: 1.0, h: 0.0, kind: Kind::Label(inv.1.clone(), u * 1.2, [1.0, 0.9, 0.5, 1.0]) });
                        v.push(Item { x: cx - lw * 0.5, y: y + 11.0 * u, w: 1.0, h: 0.0, kind: Kind::Label(txt, (u * 0.75).max(1.0), [1.0, 0.9, 0.6, 0.9]) });
                        v.push(Item { x: cx + lw * 0.5 - 88.0 * u, y, w: 60.0 * u, h: rh, kind: Kind::Button("Join".into(), Act::AcceptInvite(i), true) });
                        v.push(Item { x: cx + lw * 0.5 - 24.0 * u, y, w: 24.0 * u, h: rh, kind: Kind::Button("X".into(), Act::DismissInvite(i), true) });
                        y += rh + gap;
                        rows += 1;
                    }
                    v.push(Item { x: cx - lw * 0.5, y: y + 4.0 * u, w: 1.0, h: 0.0, kind: Kind::Label("Friends".into(), u * 1.2, [0.6, 0.95, 1.0, 1.0]) });
                    y += 18.0 * u;
                    let mut fr: Vec<(usize, &crate::mp::FriendInfo)> = st.social.friends.iter().enumerate().collect();
                    fr.sort_by_key(|(_, f)| (f.room.is_none(), !f.online, f.name.to_lowercase()));
                    if fr.is_empty() {
                        v.push(Item { x: cx, y: y + 4.0 * u, w: 0.0, h: 0.0, kind: Kind::Label("No friends yet - add them in the launcher".into(), u, [0.85, 0.85, 1.0, 0.9]) });
                        y += 20.0 * u;
                    }
                    for (i, f) in fr.into_iter().take(8 - rows.min(4)) {
                        let status = if !f.online { crate::ui::offline_text(f.seen) } else if let Some(w) = &f.world { if f.room.is_some() { format!("Playing {} - open to friends", w) } else { f.status.clone() } } else { f.status.clone() };
                        v.push(Item { x: cx - lw * 0.5, y, w: 1.0, h: 0.0, kind: Kind::Label(f.name.clone(), u * 1.2, if f.online { [1.0, 1.0, 1.0, 1.0] } else { [0.6, 0.6, 0.7, 0.9] }) });
                        v.push(Item { x: cx - lw * 0.5, y: y + 11.0 * u, w: 1.0, h: 0.0, kind: Kind::Label(status, (u * 0.75).max(1.0), [0.7, 0.75, 0.9, 0.9]) });
                        if f.online && f.room.is_some() {
                            v.push(Item { x: cx + lw * 0.5 - 60.0 * u, y, w: 60.0 * u, h: rh, kind: Kind::Button("Join".into(), Act::JoinFriend(i), true) });
                        }
                        y += rh + gap;
                    }
                    y += 6.0 * u;
                    let half = (lw - gap) * 0.5;
                    v.push(Item { x: cx - lw * 0.5, y: y - 11.0 * u + 6.0 * u, w: 1.0, h: 0.0, kind: Kind::Label("Join with a code or an IP address".into(), (u * 0.8).max(1.0), [0.85, 0.85, 1.0, 1.0]) });
                    y += 6.0 * u;
                    let fw = lw - 70.0 * u - gap;
                    v.push(Item { x: cx - lw * 0.5, y, w: fw, h: rh, kind: Kind::TextField(3, "ABC123 or 1.2.3.4".into(), st.join_code.clone(), st.focus == 3) });
                    v.push(Item { x: cx + lw * 0.5 - 70.0 * u, y, w: 70.0 * u, h: rh, kind: Kind::Button("Join".into(), Act::JoinCode, joinable(&st.join_code)) });
                    let _ = half;
                    y += rh + gap;
                }
            }
            btn(&mut v, y + 8.0 * u, "Back", Act::BackToTitle, true);
        }
        Screen::Settings(tab) => {
            let top = h * 0.12;
            v.push(Item { x: cx, y: top, w: 0.0, h: 0.0, kind: Kind::Label("Options".into(), 2.5 * u, [0.6, 0.95, 1.0, 1.0]) });
            let tw = 70.0 * u;
            let ty = top + 26.0 * u;
            for (i, (t, name)) in [(Tab::Video, "Video"), (Tab::Audio, "Audio"), (Tab::Controls, "Controls")].iter().enumerate() {
                v.push(Item { x: cx - tw * 1.5 - gap + i as f32 * (tw + gap), y: ty, w: tw, h: 16.0 * u, kind: Kind::Button(name.to_string(), Act::Tab(*t), *t != tab) });
            }
            let mut y = ty + 28.0 * u;
            let colw = 150.0 * u;
            let left = cx - colw - gap;
            let rightx = cx + gap;
            let rh = 20.0 * u;
            let slider = |v: &mut Vec<Item>, x: f32, y: f32, id: SliderId| {
                let (f, label) = slider_value(st, id);
                v.push(Item { x, y, w: colw, h: rh, kind: Kind::Slider(id, label, f) });
            };
            let toggle = |v: &mut Vec<Item>, x: f32, y: f32, id: ToggleId| {
                let (on, label) = toggle_value(st, id);
                v.push(Item { x, y, w: colw, h: rh, kind: Kind::Toggle(id, label.to_string(), on) });
            };
            match tab {
                Tab::Video => {
                    let detecting = st.autotune.is_some();
                    v.push(Item { x: left, y, w: colw, h: rh, kind: Kind::Button(if detecting { "Detecting...".into() } else { "Auto Detect".into() }, Act::AutoDetect, !detecting) });
                    let qn = crate::settings::QUALITY_NAMES[st.cfg.quality.clamp(0, 4) as usize];
                    v.push(Item { x: rightx, y, w: colw, h: rh, kind: Kind::Button(format!("Quality: {}", qn), Act::CycleQuality, true) });
                    y += rh + gap * 2.0;
                    slider(&mut v, left, y, SliderId::RenderDist);
                    slider(&mut v, rightx, y, SliderId::Fov);
                    y += rh + gap;
                    toggle(&mut v, left, y, ToggleId::Shadows);
                    slider(&mut v, rightx, y, SliderId::ShadowQ);
                    y += rh + gap;
                    toggle(&mut v, left, y, ToggleId::Bloom);
                    toggle(&mut v, rightx, y, ToggleId::Rays);
                    y += rh + gap;
                    toggle(&mut v, left, y, ToggleId::Particles);
                    toggle(&mut v, rightx, y, ToggleId::Bob);
                    y += rh + gap;
                    toggle(&mut v, left, y, ToggleId::Fullscreen);
                    toggle(&mut v, rightx, y, ToggleId::ShowFps);
                    y += rh + gap;
                    slider(&mut v, left, y, SliderId::MaxFps);
                    y += rh + gap;
                }
                Tab::Audio => {
                    slider(&mut v, left, y, SliderId::Master);
                    slider(&mut v, rightx, y, SliderId::Sfx);
                    y += rh + gap;
                    slider(&mut v, left, y, SliderId::Ambient);
                    slider(&mut v, rightx, y, SliderId::Music);
                    y += rh + gap;
                }
                Tab::Controls => {
                    slider(&mut v, left, y, SliderId::Sens);
                    toggle(&mut v, rightx, y, ToggleId::InvertY);
                    y += rh + gap;
                    toggle(&mut v, left, y, ToggleId::AutoJump);
                    y += rh + gap * 2.0;
                    let lines = [
                        ("W A S D", "Move"),
                        ("Mouse", "Look around"),
                        ("Space", "Jump / swim / fly up"),
                        ("Ctrl or R", "Sprint"),
                        ("Shift", "Fly down"),
                        ("Left Click", "Break block"),
                        ("Right Click", "Place block"),
                        ("Middle Click", "Pick block"),
                        ("1-9 / Wheel", "Select hotbar slot"),
                        ("E", "Block menu"),
                        ("Q / Ctrl+Q", "Drop one / drop stack"),
                        ("F", "Toggle flight"),
                        ("T (hold)", "Fast time"),
                        ("F3/F6/F11", "Debug / Save / Fullscreen"),
                        ("F5", "Camera: 1st / 3rd person"),
                        ("F1", "Hide the HUD"),
                        ("F2", "Screenshot"),
                        ("M", "Map"),
                        ("Shift", "Get off a horse"),
                        ("Right Click", "Trade / feed / ride / sleep"),
                        ("Esc", "Pause menu"),
                    ];
                    // two columns so the list fits inside the panel
                    let half = lines.len().div_ceil(2);
                    let ts = (u * 0.7).max(1.0);
                    for (i, (k, d)) in lines.iter().enumerate() {
                        let x0 = if i < half { left + 2.0 * u } else { rightx - 8.0 * u };
                        let ry = y + (i % half) as f32 * 9.0 * u;
                        v.push(Item { x: x0 + 44.0 * u, y: ry, w: -1.0, h: 0.0, kind: Kind::Label(k.to_string(), ts, [0.6, 0.95, 1.0, 1.0]) });
                        v.push(Item { x: x0 + 48.0 * u, y: ry, w: 1.0, h: 0.0, kind: Kind::Label(d.to_string(), ts, [1.0, 1.0, 1.0, 0.9]) });
                    }
                    y += half as f32 * 9.0 * u + gap;
                }
            }
            y += gap * 2.0;
            btn(&mut v, y.max(h * 0.5), "Done", Act::Done, true);
        }
        _ => {}
    }
    v
}

fn inside(it: &Item, x: f32, y: f32) -> bool {
    x >= it.x && x < it.x + it.w && y >= it.y && y < it.y + it.h
}

pub fn click(st: &mut Stage, x: f32, y: f32) {
    // clicking the character on the title screen opens the editor
    if st.screen == Screen::Title {
        if let Some([cx, cy, cw, ch]) = st.title_char {
            if x >= cx && x < cx + cw && y >= cy && y < cy + ch && st.online() {
                st.click_sound();
                do_act(st, Act::Character);
                return;
            }
        }
    }
    let its = items(st);
    for it in &its {
        if !inside(it, x, y) {
            continue;
        }
        match &it.kind {
            Kind::Button(_, act, enabled) => {
                if !*enabled {
                    return;
                }
                st.click_sound();
                do_act(st, *act);
                return;
            }
            Kind::Slider(id, _, _) => {
                st.click_sound();
                st.dragging = Some(*id);
                let f = (x - it.x) / it.w;
                set_slider(st, *id, f);
                return;
            }
            Kind::Toggle(id, _, _) => {
                st.click_sound();
                flip_toggle(st, *id);
                st.apply_settings();
                return;
            }
            Kind::TextField(id, ..) => {
                st.focus = *id;
                return;
            }
            Kind::WorldEntry(i, ..) => {
                st.click_sound();
                if st.sel_world == Some(*i) {
                    do_act(st, Act::PlaySelected);
                } else {
                    st.sel_world = Some(*i);
                    DELETE_CLICK.store(0, Ordering::Relaxed);
                }
                return;
            }
            Kind::Label(..) | Kind::Swatch(..) => {}
        }
    }
    if st.screen == Screen::CreateWorld || st.screen == Screen::Multiplayer {
        st.focus = 0;
    }
}


pub fn drag(st: &mut Stage) {
    let Some(id) = st.dragging else { return };
    let its = items(st);
    for it in &its {
        if let Kind::Slider(sid, _, _) = &it.kind {
            if *sid == id {
                let f = (st.mouse.0 - it.x) / it.w;
                set_slider(st, id, f);
            }
        }
    }
}

fn do_act(st: &mut Stage, a: Act) {
    match a {
        Act::Play | Act::Resume => st.start_playing(),
        Act::OpenSettings => {
            st.settings_back = st.screen;
            st.screen = Screen::Settings(Tab::Video);
        }
        Act::Done => {
            st.apply_settings();
            st.screen = st.settings_back;
        }
        Act::Tab(t) => st.screen = Screen::Settings(t),
        Act::CycleQuality => {
            let q = if st.cfg.quality >= 3 { 0 } else { st.cfg.quality + 1 };
            st.cfg.apply_preset(q);
            st.apply_settings();
        }
        Act::AutoDetect => st.start_autotune(),
        Act::SaveWorld => st.save_world_public(),
        Act::SaveQuit | Act::Quit => st.quit(),
        Act::NewWorld => {}
        Act::Singleplayer => {
            st.refresh_worlds();
            st.screen = Screen::Singleplayer;
        }
        Act::Multiplayer => {
            st.screen = Screen::Multiplayer;
            st.focus = 0;
            if st.session.is_some() {
                st.mp_refresh_social();
            }
        }
        Act::OpenFriends => st.open_friends(),
        Act::OpenAchievements => {
            st.screen = Screen::Achievements;
        }
        Act::FriendsBack => st.close_friends(),
        Act::FriendAdd => {
            let n = std::mem::take(&mut st.friend_input);
            st.friend_op("/friends/add", n);
        }
        Act::FriendAccept(i) => {
            if let Some(n) = st.social.incoming.get(i).cloned() {
                st.friend_op("/friends/accept", n);
            }
        }
        Act::FriendDecline(i) => {
            if let Some(n) = st.social.incoming.get(i).cloned() {
                st.friend_op("/friends/decline", n);
            }
        }
        Act::FriendChat(i) => {
            if let Some(n) = st.social.friends.get(i).map(|f| f.name.clone()) {
                st.friend_select(n);
            }
        }
        Act::FriendRemove => {
            if let Some(n) = st.friend_sel.take() {
                st.chat_msgs.clear();
                st.friend_op("/friends/remove", n);
            }
        }
        Act::ChatSend => st.friend_send(),
        Act::JoinFriend(i) => {
            if let Some(code) = st.social.friends.get(i).and_then(|f| f.room.clone()) {
                st.mp_join(&code);
            }
        }
        Act::AcceptInvite(i) => {
            if let Some(inv) = st.social.invites.get(i).cloned() {
                st.dismiss_invite(inv.0);
                st.mp_join(&inv.2);
            }
        }
        Act::DismissInvite(i) => {
            if let Some(inv) = st.social.invites.get(i).cloned() {
                st.social.invites.remove(i);
                st.dismiss_invite(inv.0);
            }
        }
        Act::InviteFriend(i) => {
            if let Some(f) = st.social.friends.get(i).cloned() {
                st.mp_invite(f.name);
            }
        }
        Act::JoinCode => {
            let c = st.join_code.clone();
            if joinable(&c) {
                match crate::net::check_join(&c) {
                    Ok(()) => st.mp_join(&c),
                    Err(e) => st.mp_error = e,
                }
            }
        }
        Act::ToggleDirect => {
            st.cfg.direct_host = !st.cfg.direct_host;
            st.cfg.save();
            if st.cfg.direct_host {
                st.direct_start();
            } else {
                st.direct_stop();
            }
        }
        Act::OpenToFriends => {
            st.mp_open();
            st.start_playing();
        }
        Act::InviteMenu => {
            st.screen = Screen::Invite;
            st.mp_refresh_social();
        }
        Act::BackToPause => st.screen = Screen::Paused,
        Act::Character => {
            if st.online() {
                st.screen = Screen::Character;
            }
        }
        Act::Kick(id) => st.mp_kick(id, false),
        Act::Ban(id) => st.mp_kick(id, true),
        Act::LookStep(f, d) => {
            st.look.step(f, d);
            st.look.save();
            st.mp_send_look();
            st.profile.dirty = true;
        }
        Act::LookRandom => {
            st.look = crate::character::Look::random((miniquad::date::now() * 1e6) as u64);
            st.look.save();
            st.mp_send_look();
            st.profile.dirty = true;
        }
        Act::LookDone => st.screen = Screen::Title,
        Act::PlaySelected => {
            if let Some(w) = st.sel_world.and_then(|i| st.worlds.get(i).cloned()) {
                st.enter_world(w);
            }
        }
        Act::CreateNew => {
            st.new_name = format!("World {}", st.worlds.len() + 1);
            st.new_seed.clear();
            st.focus = 1;
            st.screen = Screen::CreateWorld;
        }
        Act::DoCreate => st.create_and_enter(),
        Act::DeleteWorld => {
            let t0 = DELETE_CLICK.load(Ordering::Relaxed);
            if t0 > 0 && now_ms().saturating_sub(t0) < 3000 {
                DELETE_CLICK.store(0, Ordering::Relaxed);
                if let Some(w) = st.sel_world.and_then(|i| st.worlds.get(i).cloned()) {
                    crate::world::delete_world(&w);
                }
                st.refresh_worlds();
            } else {
                DELETE_CLICK.store(now_ms(), Ordering::Relaxed);
            }
        }
        Act::BackToTitle => st.screen = Screen::Title,
        Act::BackToWorlds => st.screen = Screen::Singleplayer,
        Act::QuitToTitle => st.quit_to_title(),
        Act::ToggleMode => st.new_survival = !st.new_survival,
        Act::Respawn => st.respawn(),
    }
}

// ------------------------------------------------------------------ drawing
pub fn panel(b: &mut Batch, x: f32, y: f32, w: f32, h: f32, u: f32, alpha: f32) {
    b.rect(x, y, w, h, [0.04, 0.035, 0.09, 0.82 * alpha]);
    let t = u.max(1.0);
    let c = [0.35, 0.8, 0.95, 0.55 * alpha];
    b.rect(x, y, w, t, c);
    b.rect(x, y + h - t, w, t, c);
    b.rect(x, y, t, h, c);
    b.rect(x + w - t, y, t, h, c);
}

pub fn centered(b: &mut Batch, s: &str, cx: f32, y: f32, scale: f32, c: [f32; 4]) {
    // never wider than the window (or than twice the distance to its nearest edge)
    let sw = Batch::screen_w();
    let room = (cx.min(sw - cx) * 2.0 - 8.0).max(40.0);
    centered_in(b, s, cx, y, scale, room, c);
}

/// centred text shrunk to fit in `max_w`
pub fn centered_in(b: &mut Batch, s: &str, cx: f32, y: f32, scale: f32, max_w: f32, c: [f32; 4]) {
    let sc = Batch::fit(s, scale, max_w);
    // keep the line on the same middle when it shrinks
    let dy = (scale - sc) * 3.5;
    b.text_s(s, cx - Batch::text_width(s, sc) * 0.5, y + dy, sc, c);
}

/// left-aligned text shrunk to fit in `max_w`
pub fn text_in(b: &mut Batch, s: &str, x: f32, y: f32, scale: f32, max_w: f32, c: [f32; 4]) {
    let sc = Batch::fit(s, scale, max_w);
    b.text_s(s, x, y + (scale - sc) * 3.5, sc, c);
}

fn draw_items(st: &Stage, b: &mut Batch) {
    let u = ui_scale(st);
    let (mx, my) = st.mouse;
    for it in items(st) {
        let hover = inside(&it, mx, my);
        match &it.kind {
            Kind::Button(label, _, enabled) => {
                let base = if !*enabled { [0.08, 0.08, 0.12, 0.7] } else if hover { [0.22, 0.42, 0.6, 0.95] } else { [0.1, 0.1, 0.2, 0.9] };
                b.rect(it.x, it.y, it.w, it.h, base);
                let bc = if hover && *enabled { [0.5, 0.95, 1.0, 1.0] } else { [0.3, 0.5, 0.7, 0.8] };
                let t = u.max(1.0);
                b.rect(it.x, it.y, it.w, t, bc);
                b.rect(it.x, it.y + it.h - t, it.w, t, bc);
                b.rect(it.x, it.y, t, it.h, bc);
                b.rect(it.x + it.w - t, it.y, t, it.h, bc);
                let tc = if *enabled { [1.0, 1.0, 1.0, 1.0] } else { [0.6, 0.6, 0.7, 0.9] };
                centered_in(b, label, it.x + it.w * 0.5, it.y + (it.h - 7.0 * u) * 0.5, u, it.w - 12.0 * u, tc);
            }
            Kind::Slider(_, label, f) => {
                b.rect(it.x, it.y, it.w, it.h, if hover { [0.14, 0.14, 0.26, 0.95] } else { [0.08, 0.08, 0.16, 0.9] });
                b.rect(it.x, it.y, it.w * f, it.h, [0.2, 0.45, 0.6, 0.8]);
                let kx = it.x + it.w * f - 2.0 * u;
                b.rect(kx, it.y - u, 4.0 * u, it.h + 2.0 * u, [0.6, 0.95, 1.0, 1.0]);
                centered_in(b, label, it.x + it.w * 0.5, it.y + (it.h - 7.0 * u) * 0.5, u, it.w - 12.0 * u, [1.0, 1.0, 1.0, 1.0]);
            }
            Kind::Toggle(_, label, on) => {
                b.rect(it.x, it.y, it.w, it.h, if hover { [0.14, 0.14, 0.26, 0.95] } else { [0.08, 0.08, 0.16, 0.9] });
                let sw = 22.0 * u;
                let sx = it.x + it.w - sw - 4.0 * u;
                let sy = it.y + 4.0 * u;
                let sh = it.h - 8.0 * u;
                b.rect(sx, sy, sw, sh, if *on { [0.2, 0.7, 0.55, 1.0] } else { [0.3, 0.2, 0.25, 1.0] });
                let kx = if *on { sx + sw - sh } else { sx };
                b.rect(kx, sy, sh, sh, [0.95, 0.95, 1.0, 1.0]);
                let room = sx - Batch::text_width("OFF", u) - 12.0 * u - it.x;
                text_in(b, label, it.x + 6.0 * u, it.y + (it.h - 7.0 * u) * 0.5, u, room, [1.0, 1.0, 1.0, 1.0]);
                let st_txt = if *on { "ON" } else { "OFF" };
                b.text_s(st_txt, sx - Batch::text_width(st_txt, u) - 5.0 * u, it.y + (it.h - 7.0 * u) * 0.5, u, if *on { [0.5, 1.0, 0.8, 1.0] } else { [1.0, 0.6, 0.6, 1.0] });
            }
            Kind::TextField(_, hint, value, focused) => {
                b.rect(it.x, it.y, it.w, it.h, if *focused { [0.06, 0.06, 0.12, 0.98] } else { [0.08, 0.08, 0.16, 0.9] });
                let t = u.max(1.0);
                let bc = if *focused { [0.5, 0.95, 1.0, 1.0] } else if hover { [0.4, 0.6, 0.8, 1.0] } else { [0.3, 0.45, 0.6, 0.8] };
                b.rect(it.x, it.y, it.w, t, bc);
                b.rect(it.x, it.y + it.h - t, it.w, t, bc);
                b.rect(it.x, it.y, t, it.h, bc);
                b.rect(it.x + it.w - t, it.y, t, it.h, bc);
                let ty = it.y + (it.h - 7.0 * u) * 0.5;
                if value.is_empty() && !*focused {
                    b.text_s(hint, it.x + 6.0 * u, ty, u, [0.6, 0.6, 0.7, 0.8]);
                } else {
                    if *focused && crate::textedit::selected() && !value.is_empty() {
                        b.rect(it.x + 5.0 * u, ty - u, Batch::text_width(value, u) + 2.0 * u, 9.0 * u, [0.2, 0.45, 0.95, 0.75]);
                    }
                    b.text_s(value, it.x + 6.0 * u, ty, u, [1.0, 1.0, 1.0, 1.0]);
                    if *focused && (now_ms() / 500) % 2 == 0 {
                        let cx = it.x + 6.0 * u + Batch::text_width(value, u) + u;
                        b.rect(cx, ty - u, u.max(1.0), 9.0 * u, [1.0, 1.0, 1.0, 1.0]);
                    }
                }
            }
            Kind::WorldEntry(_, name, line2, selected) => {
                let base = if *selected { [0.2, 0.35, 0.5, 0.95] } else if hover { [0.14, 0.14, 0.26, 0.95] } else { [0.08, 0.08, 0.16, 0.9] };
                b.rect(it.x, it.y, it.w, it.h, base);
                if *selected {
                    let t = u.max(1.0);
                    let c = [0.5, 0.95, 1.0, 1.0];
                    b.rect(it.x, it.y, it.w, t, c);
                    b.rect(it.x, it.y + it.h - t, it.w, t, c);
                    b.rect(it.x, it.y, t, it.h, c);
                    b.rect(it.x + it.w - t, it.y, t, it.h, c);
                }
                text_in(b, name, it.x + 8.0 * u, it.y + 4.0 * u, u * 1.4, it.w - 16.0 * u, [1.0, 1.0, 1.0, 1.0]);
                text_in(b, line2, it.x + 8.0 * u, it.y + 17.0 * u, (u * 0.75).max(1.0), it.w - 16.0 * u, [0.75, 0.75, 0.9, 0.9]);
            }
            Kind::Swatch(c) => {
                let t = u.max(1.0);
                b.rect(it.x - t, it.y - t, it.w + 2.0 * t, it.h + 2.0 * t, [0.0, 0.0, 0.0, 0.8]);
                b.rect(it.x, it.y, it.w, it.h, *c);
            }
            Kind::Label(s, scale, c) => {
                if it.w < 0.0 {

                    b.text_s(s, it.x - Batch::text_width(s, *scale), it.y, *scale, *c);
                } else if it.w > 0.0 {
                    let room = if st.screen == Screen::Achievements { 186.0 * u } else { Batch::screen_w() - it.x - 6.0 };
                    text_in(b, s, it.x, it.y, *scale, room, *c);
                } else {
                    centered(b, s, it.x, it.y, *scale, *c);
                }
            }
        }
    }
}

pub fn draw_ui(st: &Stage, ui: &mut Batch, icons: &mut Batch, t: f32) {
    let (w, h) = st.screen_size;
    let sc = ui_scale(st);
    if st.underwater_tint() {
        ui.rect(0.0, 0.0, w, h, [0.05, 0.25, 0.45, 0.18]);
    }
    if st.hud_hidden() {
        // F1: only short messages (like "Screenshot saved") are shown
        let (m, since) = st.msg();
        if since < 2.5 && !m.is_empty() {
            centered(ui, &m.to_uppercase(), w * 0.5, h - 24.0 * sc, sc, [1.0, 1.0, 1.0, (2.5 - since).min(1.0)]);
        }
        return;
    }
    st.draw_compass(ui);

    if st.in_menu() {
        let dim = match st.screen {
            Screen::Title => 0.3,
            Screen::Character => 0.12,
            _ => 0.55,
        };
        ui.rect(0.0, 0.0, w, h, [0.02, 0.02, 0.06, dim]);
        if st.screen == Screen::Title {
            let title = "AETHERBLOCK";
            let ts = sc * 5.0;
            let tw = Batch::text_width(title, ts);
            let glow = 0.85 + 0.15 * (t * 2.0).sin();
            let ty = h * 0.2;
            ui.text(title, w * 0.5 - tw * 0.5 + ts * 0.6, ty + ts * 0.6, ts, [0.08, 0.0, 0.2, 0.85]);
            ui.text(title, w * 0.5 - tw * 0.5, ty, ts, [0.45 * glow, 0.95 * glow, 1.0, 1.0]);
            centered(ui, "A new voxel world awaits", w * 0.5, ty + ts * 9.0, sc, [0.85, 0.75, 1.0, 1.0]);
            if crate::event::xmas() {
                merry_christmas(ui, w, h, ty, sc, t as f32);
            }
            if let Some(s) = &st.session {
                ui.text_s(&s.name, 10.0, 10.0, sc * 1.3, [0.5, 1.0, 0.7, 1.0]);
                ui.text_s("Signed in", 10.0, 10.0 + 11.0 * sc, (sc * 0.75).max(1.0), [0.8, 0.8, 0.9, 0.8]);
            }
            let ver = concat!("AetherBlock v", env!("CARGO_PKG_VERSION"));
            ui.text_s(ver, 10.0, h - 10.0 * sc - 10.0, sc, [0.7, 0.7, 0.8, 0.8]);
        } else if st.screen == Screen::Friends {
            let (lx, rx, top, lw, rw, ph) = friends_layout(st);
            panel(ui, lx, top, lw, ph, sc, 1.0);
            panel(ui, rx, top, rw, ph, sc, 1.0);
        } else if st.screen != Screen::Loading {
            let its = items(st);
            let boxes: Vec<&Item> = its.iter().filter(|i| i.w > 1.0).collect();
            if !boxes.is_empty() {
                let mnx = boxes.iter().map(|i| i.x).fold(f32::MAX, f32::min);
                let mxx = boxes.iter().map(|i| i.x + i.w).fold(f32::MIN, f32::max);
                let mxy = boxes.iter().map(|i| i.y + i.h).fold(f32::MIN, f32::max);
                let top = its.iter().map(|i| i.y).fold(f32::MAX, f32::min);
                let p = 14.0 * sc;
                panel(ui, mnx - p, top - p, mxx - mnx + p * 2.0, mxy - top + p * 2.0, sc, 1.0);
            }
        }
        draw_items(st, ui);
        return;
    }

    // ---- HUD ----
    let cx = w * 0.5;
    let cy = h * 0.5;
    if st.screen == Screen::Playing {
        let l = 7.0 * sc / 2.0;
        let th = (sc * 0.75).max(1.0);
        ui.rect(cx - l, cy - th * 0.5, l * 2.0, th, [1.0, 1.0, 1.0, 0.85]);
        ui.rect(cx - th * 0.5, cy - l, th, l * 2.0, [1.0, 1.0, 1.0, 0.85]);
        if let Some((_, k)) = st.mine {
            let bw = 24.0 * sc;
            let by = cy + 10.0 * sc;
            ui.rect(cx - bw * 0.5 - 1.0, by - 1.0, bw + 2.0, 3.0 * sc + 2.0, [0.0, 0.0, 0.0, 0.6]);
            ui.rect(cx - bw * 0.5, by, bw * k.clamp(0.0, 1.0), 3.0 * sc, [1.0, 0.9, 0.5, 0.9]);
        }
    }
    if st.survival && st.vit.hurt_flash > 0.0 {
        // red pulse from the screen edges
        let a = st.vit.hurt_flash * 0.45;
        let e = w.min(h) * 0.12;
        ui.rect(0.0, 0.0, w, h, [0.8, 0.0, 0.0, a * 0.25]);
        ui.rect(0.0, 0.0, w, e, [0.7, 0.0, 0.0, a]);
        ui.rect(0.0, h - e, w, e, [0.7, 0.0, 0.0, a]);
        ui.rect(0.0, e, e, h - 2.0 * e, [0.7, 0.0, 0.0, a]);
        ui.rect(w - e, e, e, h - 2.0 * e, [0.7, 0.0, 0.0, a]);
    }
    let (hotbar, sel) = st.hotbar();
    let slot = 20.0 * sc;
    let pad = 2.0 * sc;
    let total = slot * 9.0 + pad * 8.0;
    let x0 = w * 0.5 - total * 0.5;
    let y0 = h - slot - 8.0 * sc;
    ui.rect(x0 - pad * 2.0, y0 - pad * 2.0, total + pad * 4.0, slot + pad * 4.0, [0.05, 0.04, 0.1, 0.55]);
    for i in 0..9 {
        let x = x0 + i as f32 * (slot + pad);
        let s = i == sel;
        if s {
            ui.rect(x - pad, y0 - pad, slot + pad * 2.0, slot + pad * 2.0, [0.45, 0.95, 1.0, 0.95]);
        }
        ui.rect(x, y0, slot, slot, if s { [0.18, 0.16, 0.3, 0.95] } else { [0.12, 0.11, 0.2, 0.85] });
        if st.survival {
            if let Some(sk) = st.inv.slots[i] {
                st.item_icon(icons, sk.item, x + slot * 0.5, y0 + slot * 0.5, slot * 0.36, 1.0);
            }
        } else if st.hot_items[i] != 0 {
            st.item_icon(icons, st.hot_items[i], x + slot * 0.5, y0 + slot * 0.5, slot * 0.36, 1.0);
        } else if hotbar[i] != AIR {
            st.iso_icon(icons, hotbar[i], x + slot * 0.5, y0 + slot * 0.5, slot * 0.36, 1.0);
        }
        ui.text(&format!("{}", i + 1), x + pad, y0 + pad, (sc * 0.5).max(1.0), [1.0, 1.0, 1.0, 0.5]);
    }
    let mut chat_y = y0 - 30.0 * sc;
    if st.survival {
        draw_vitals(st, ui, x0, y0, total, sc);
        chat_y -= 14.0 * sc;
    }
    draw_chat(st, ui, chat_y);
    let (m, since) = st.msg();
    if since < 2.5 && !m.is_empty() {
        let a = (2.5 - since).min(1.0);
        let s = m.to_uppercase();
        let my = if st.survival { y0 - 26.0 * sc } else { y0 - 14.0 * sc };
        centered(ui, &s, w * 0.5, my, sc, [1.0, 1.0, 1.0, a]);
    }
    let (bn, bs) = st.banner();
    if bs < 4.0 && !bn.is_empty() && st.screen == Screen::Playing {
        let a = (bs * 2.0).min(1.0) * (4.0 - bs).min(1.0);
        let s = bn.to_uppercase();
        let s2 = sc * 2.0;
        let bw = Batch::text_width(&s, s2);
        ui.rect(w * 0.5 - bw * 0.5 - 20.0, h * 0.16 - 10.0, bw + 40.0, 7.0 * s2 + 20.0, [0.03, 0.02, 0.08, 0.45 * a]);
        ui.text_s(&s, w * 0.5 - bw * 0.5, h * 0.16, s2, [0.9, 0.85, 1.0, a]);
    }
    if st.show_debug() {
        for (i, l) in st.debug_lines().iter().enumerate() {
            ui.text_s(l, 8.0, 8.0 + i as f32 * 9.0 * sc * 0.75, sc * 0.75, [1.0, 1.0, 1.0, 0.9]);
        }
    } else if st.cfg.show_fps {
        ui.text_s(&format!("{:.0} FPS", st.fps()), 8.0, 8.0, sc * 0.75, [1.0, 1.0, 1.0, 0.55]);
    }

    match st.screen {
        Screen::Dead => {
            ui.rect(0.0, 0.0, w, h, [0.45, 0.02, 0.02, 0.45]);
            draw_items(st, ui);
        }
        Screen::Inventory if st.survival => {
            ui.rect(0.0, 0.0, w, h, [0.02, 0.02, 0.06, 0.5]);
            draw_survival_inv(st, ui, icons);
        }
        Screen::Chest => {
            ui.rect(0.0, 0.0, w, h, [0.02, 0.02, 0.06, 0.5]);
            draw_chest(st, ui, icons);
        }
        Screen::Friends => {
            ui.rect(0.0, 0.0, w, h, [0.02, 0.02, 0.06, 0.55]);
            let (lx, rx, top, lw, rw, ph) = friends_layout(st);
            panel(ui, lx, top, lw, ph, sc, 1.0);
            panel(ui, rx, top, rw, ph, sc, 1.0);
            draw_items(st, ui);
        }
        Screen::Trade => {
            ui.rect(0.0, 0.0, w, h, [0.02, 0.02, 0.06, 0.5]);
            st.draw_trade(ui, icons, &mut Batch::default());
        }
        Screen::Map => {
            ui.rect(0.0, 0.0, w, h, [0.02, 0.02, 0.06, 0.6]);
        }
        Screen::Paused | Screen::Settings(_) | Screen::Invite | Screen::Achievements => {
            ui.rect(0.0, 0.0, w, h, [0.02, 0.02, 0.06, 0.55]);
            let its = items(st);
            if let (Some(mn), Some(mx)) = (
                its.iter().filter(|i| i.w > 1.0).map(|i| (i.x, i.y)).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))),
                its.iter().filter(|i| i.w > 1.0).map(|i| (i.x + i.w, i.y + i.h)).reduce(|a, b| (a.0.max(b.0), a.1.max(b.1))),
            ) {
                let top = its.iter().map(|i| i.y).fold(f32::MAX, f32::min);
                let p = 14.0 * sc;
                // wide enough for the centred titles too
                let lw = its.iter().filter_map(|i| match &i.kind {
                    Kind::Label(s, scale, _) if i.w == 0.0 => Some(Batch::text_width(s, *scale) * 0.5 + 4.0 * sc),
                    _ => None,
                }).fold(0.0f32, f32::max);
                let (l, r) = if st.screen == Screen::Achievements { (w * 0.5 - 205.0 * sc, w * 0.5 + 205.0 * sc) } else { (mn.0.min(w * 0.5 - lw), mx.0.max(w * 0.5 + lw)) };
                panel(ui, l - p, top - p, r - l + p * 2.0, mx.1 - top + p * 2.0, sc, 1.0);
            }
            draw_items(st, ui);
        }
        Screen::Inventory => {
            ui.rect(0.0, 0.0, w, h, [0.02, 0.02, 0.06, 0.5]);
            let (x0, y0, cell, cols) = st.inventory_layout();
            let pal = Stage::palette();
            let rows = pal.len().div_ceil(cols);
            panel(ui, x0 - 16.0, y0 - 46.0, cols as f32 * cell + 32.0, rows as f32 * cell + 74.0, sc, 1.0);
            ui.text_s("BLOCKS & ITEMS", x0, y0 - 34.0, 2.0, [0.6, 0.95, 1.0, 1.0]);
            for (i, &id) in pal.iter().enumerate() {
                let x = x0 + (i % cols) as f32 * cell;
                let y = y0 + (i / cols) as f32 * cell;
                let inside = st.mouse.0 >= x && st.mouse.0 < x + cell && st.mouse.1 >= y && st.mouse.1 < y + cell;
                ui.rect(x + 3.0, y + 3.0, cell - 6.0, cell - 6.0, if inside { [0.35, 0.3, 0.55, 0.95] } else { [0.14, 0.12, 0.24, 0.9] });
                st.item_icon(icons, id, x + cell * 0.5, y + cell * 0.5, cell * 0.3, 1.0);
            }
            let hint = "Click a block or an item to put it in the selected hotbar slot - E to close";
            centered(ui, hint, w * 0.5, y0 + rows as f32 * cell + 8.0, 2.0, [0.9, 0.9, 1.0, 0.8]);
        }
        _ => {}
    }
}

/// drawn after the icons (tooltips)
pub fn draw_overlay(st: &Stage, b: &mut Batch) {
    if st.survival && matches!(st.screen, Screen::Playing | Screen::Inventory | Screen::Paused) {
        // stack counts and tool wear on the hotbar
        let sc = ui_scale(st);
        let (w, h) = st.screen_size;
        let slot = 20.0 * sc;
        let pad = 2.0 * sc;
        let total = slot * 9.0 + pad * 8.0;
        let x0 = w * 0.5 - total * 0.5;
        let y0 = h - slot - 8.0 * sc;
        for i in 0..9 {
            stack_badge(b, st.inv.slots[i], x0 + i as f32 * (slot + pad), y0, slot, sc);
        }
    }
    if st.screen == Screen::Inventory && st.survival {
        survival_overlay(st, b);
        return;
    }
    if st.screen == Screen::Chest {
        chest_overlay(st, b);
        return;
    }
    if st.screen == Screen::Trade {
        st.draw_trade(&mut Batch::default(), &mut Batch::default(), b);
        return;
    }
    if st.screen != Screen::Inventory {
        return;
    }
    let (x0, y0, cell, cols) = st.inventory_layout();
    for (i, &id) in Stage::palette().iter().enumerate() {
        let x = x0 + (i % cols) as f32 * cell;
        let y = y0 + (i / cols) as f32 * cell;
        if st.mouse.0 >= x && st.mouse.0 < x + cell && st.mouse.1 >= y && st.mouse.1 < y + cell {
            let n = crate::survival::name(id);
            let tw = Batch::text_width(n, 2.0);
            b.rect(st.mouse.0 + 10.0, st.mouse.1 + 2.0, tw + 12.0, 22.0, [0.03, 0.02, 0.08, 0.92]);
            b.text_s(n, st.mouse.0 + 16.0, st.mouse.1 + 6.0, 2.0, [1.0, 1.0, 1.0, 1.0]);
        }
    }
}

fn draw_chat(st: &Stage, ui: &mut Batch, bottom: f32) {
    let sc = ui_scale(st);
    let s = (sc * 0.85).max(1.0);
    let lh = 9.0 * s;
    let x = 8.0 * sc;
    let open = st.chat_open;
    let mut y = bottom;
    if open {
        let bw = st.screen_size.0 * 0.45;
        ui.rect(x - 3.0, y - 2.0, bw, lh + 4.0, [0.0, 0.0, 0.0, 0.6]);
        let caret = if (now_ms() / 500) % 2 == 0 { "_" } else { "" };
        if crate::textedit::selected() && !st.chat_input.is_empty() {
            ui.rect(x + Batch::text_width("> ", s) - s, y - s, Batch::text_width(&st.chat_input, s) + 2.0 * s, 9.0 * s, [0.2, 0.45, 0.95, 0.75]);
        }
        ui.text_s(&format!("> {}{}", st.chat_input, caret), x, y, s, [1.0, 1.0, 1.0, 1.0]);
        y -= lh + 6.0;
    }
    let max = if open { 14 } else { 8 };
    for line in st.chat.iter().rev().take(max) {
        let age = (st.time - line.time) as f32;
        let a = if open { 1.0 } else { (10.0 - age).clamp(0.0, 1.0) };
        if a <= 0.0 {
            break;
        }
        let tw = Batch::text_width(&line.text, s);
        ui.rect(x - 3.0, y - 2.0, tw + 6.0, lh, [0.0, 0.0, 0.0, 0.4 * a]);
        let mut c = line.color;
        c[3] *= a;
        ui.text_s(&line.text, x, y, s, c);
        y -= lh;
    }
    if !open && st.mp.is_some() && st.screen == Screen::Playing && st.chat.iter().all(|l| (st.time - l.time) > 10.0) {
        ui.text_s("Press Enter to chat", x, bottom, (sc * 0.7).max(1.0), [1.0, 1.0, 1.0, 0.3]);
    }
}

// ------------------------------------------------------------------ survival UI

/// item count and durability bar drawn over an item icon
pub fn stack_badge(b: &mut Batch, s: Option<crate::survival::Stack>, x: f32, y: f32, cell: f32, sc: f32) {
    let Some(s) = s else { return };
    if s.count > 1 {
        let t = format!("{}", s.count);
        let ts = (sc * 0.75).max(1.0);
        let tw = Batch::text_width(&t, ts);
        b.text(&t, x + cell - tw - 1.0 * sc, y + cell - 8.0 * ts, ts, [1.0, 1.0, 1.0, 1.0]);
    }
    let max = crate::survival::max_durability(s.item);
    if max > 0 && s.dur < max {
        let f = s.dur as f32 / max as f32;
        let bw = cell - 4.0 * sc;
        let bx = x + 2.0 * sc;
        let by = y + cell - 3.0 * sc;
        b.rect(bx, by, bw, 1.5 * sc, [0.0, 0.0, 0.0, 0.9]);
        b.rect(bx, by, bw * f, 1.5 * sc, [1.0 - f, 0.25 + 0.7 * f, 0.2, 1.0]);
    }
}

fn draw_vitals(st: &Stage, ui: &mut Batch, x0: f32, y0: f32, total: f32, sc: f32) {
    let v = &st.vit;
    let bw = total * 0.48;
    let bh = 5.0 * sc;
    let y = y0 - bh - 6.0 * sc;
    // health
    let f = (v.health / crate::survival::MAX_HEALTH).clamp(0.0, 1.0);
    let low = f < 0.3;
    let pulse = if low { 0.75 + 0.25 * ((st.time as f32) * 8.0).sin() } else { 1.0 };
    ui.rect(x0 - 1.0 * sc, y - 1.0 * sc, bw + 2.0 * sc, bh + 2.0 * sc, [0.0, 0.0, 0.0, 0.7]);
    ui.rect(x0, y, bw, bh, [0.25, 0.04, 0.05, 0.9]);
    ui.rect(x0, y, bw * f, bh, [0.85 * pulse, 0.12, 0.14, 1.0]);
    ui.rect(x0, y, bw * f, bh * 0.35, [1.0, 0.45, 0.45, 0.45]);
    if v.since_hurt < 0.6 {
        ui.rect(x0, y, bw, bh, [1.0, 1.0, 1.0, 0.25 * (1.0 - v.since_hurt / 0.6)]);
    }
    let ht = format!("{:.0} / {:.0}", v.health.ceil(), crate::survival::MAX_HEALTH);
    let ts = (sc * 0.6).max(1.0);
    ui.text_s(&ht, x0 + 2.0 * sc, y - 8.0 * ts - 1.0 * sc, ts, [1.0, 0.85, 0.85, 0.9]);
    // air, only when it matters
    if v.air < crate::survival::MAX_AIR - 0.01 || st.player.head_in_water {
        let fa = (v.air / crate::survival::MAX_AIR).clamp(0.0, 1.0);
        let ax = x0 + total - bw;
        ui.rect(ax - 1.0 * sc, y - 1.0 * sc, bw + 2.0 * sc, bh + 2.0 * sc, [0.0, 0.0, 0.0, 0.7]);
        ui.rect(ax, y, bw, bh, [0.04, 0.1, 0.25, 0.9]);
        ui.rect(ax + bw * (1.0 - fa), y, bw * fa, bh, [0.3, 0.65, 1.0, 1.0]);
        let t = "AIR";
        ui.text_s(t, ax + bw - Batch::text_width(t, ts) - 2.0 * sc, y - 8.0 * ts - 1.0 * sc, ts, [0.8, 0.9, 1.0, 0.9]);
    }
}

pub struct SurvLayout {
    pub cell: f32,
    pub ix: f32,
    pub iy: f32,
    pub hy: f32,
    pub rx: f32,
    pub ry: f32,
    pub rw: f32,
    pub row: f32,
    pub vis: usize,
    pub px: f32,
    pub py: f32,
    pub pw: f32,
    pub ph: f32,
}

pub fn surv_layout(st: &Stage) -> SurvLayout {
    let (w, h) = st.screen_size;
    let sc = ui_scale(st);
    let cell = 20.0 * sc;
    let inv_w = cell * 9.0;
    let rw = 128.0 * sc;
    let gap = 12.0 * sc;
    let armor_w = cell + 6.0 * sc;
    let pw = armor_w + inv_w + gap + rw + 24.0 * sc;
    let row = 15.0 * sc;
    let ph = (cell * 4.0 + 4.0 * sc + 40.0 * sc).max(row * 9.0 + 44.0 * sc);
    let px = w * 0.5 - pw * 0.5;
    let py = h * 0.5 - ph * 0.5;
    let ix = px + 12.0 * sc + armor_w;
    let iy = py + 26.0 * sc;
    let hy = iy + cell * 3.0 + 4.0 * sc;
    let rx = ix + inv_w + gap;
    let ry = iy;
    let vis = (((py + ph - 12.0 * sc) - ry) / row).floor().max(1.0) as usize;
    SurvLayout { cell, ix, iy, hy, rx, ry, rw, row, vis, px, py, pw, ph }
}

/// slot under the mouse (0..36; 0..9 is the hotbar row at the bottom)
pub fn inv_slot_at(st: &Stage, x: f32, y: f32) -> Option<usize> {
    let l = surv_layout(st);
    for i in 0..crate::survival::SLOTS {
        let (sx, sy) = slot_pos(&l, i);
        if x >= sx && x < sx + l.cell && y >= sy && y < sy + l.cell {
            return Some(i);
        }
    }
    None
}

/// worn-armour slot k (head, body, legs, feet), left of the backpack
pub fn armor_slot_pos(l: &SurvLayout, k: usize) -> (f32, f32) {
    (l.ix - l.cell - 6.0 * l.cell / 20.0, l.iy + k as f32 * l.cell)
}

pub fn armor_slot_at(st: &Stage, x: f32, y: f32) -> Option<usize> {
    let l = surv_layout(st);
    (0..4).find(|&k| {
        let (sx, sy) = armor_slot_pos(&l, k);
        x >= sx && x < sx + l.cell && y >= sy && y < sy + l.cell
    })
}

fn slot_pos(l: &SurvLayout, i: usize) -> (f32, f32) {
    if i < 9 {
        (l.ix + i as f32 * l.cell, l.hy)
    } else {
        let k = i - 9;
        (l.ix + (k % 9) as f32 * l.cell, l.iy + (k / 9) as f32 * l.cell)
    }
}

/// recipes in display order: the ones you can make first
pub fn recipe_order(st: &Stage) -> Vec<usize> {
    let r = crate::survival::RECIPES;
    let mut v: Vec<usize> = (0..r.len()).collect();
    v.sort_by_key(|&i| !r[i].can(&st.inv));
    v
}

pub fn recipe_at(st: &Stage, x: f32, y: f32) -> Option<usize> {
    let l = surv_layout(st);
    if x < l.rx || x >= l.rx + l.rw || y < l.ry {
        return None;
    }
    let k = ((y - l.ry) / l.row).floor() as usize;
    if k >= l.vis {
        return None;
    }
    let order = recipe_order(st);
    order.get(k + st.craft_scroll).copied()
}

pub fn inv_click(st: &mut Stage, x: f32, y: f32, right: bool, shift: bool) {
    if let Some(k) = armor_slot_at(st, x, y) {
        let fits = |s: &Option<crate::survival::Stack>| s.map(|s| crate::survival::armor(s.item).map(|a| a.0 as usize) == Some(k)).unwrap_or(true);
        if shift && st.inv.cursor.is_none() {
            if let Some(a) = st.inv.armor[k].take() {
                if let Some(j) = (0..crate::survival::SLOTS).rev().find(|&j| st.inv.slots[j].is_none()) {
                    st.inv.slots[j] = Some(a);
                } else {
                    st.inv.armor[k] = Some(a);
                }
            }
        } else if fits(&st.inv.cursor) {
            std::mem::swap(&mut st.inv.cursor, &mut st.inv.armor[k]);
        }
        st.click_sound();
        st.sync_hotbar();
        return;
    }
    if let Some(i) = inv_slot_at(st, x, y) {
        // shift-click a piece of armour to wear it
        if shift && st.inv.cursor.is_none() {
            if let Some(k) = st.inv.slots[i].and_then(|s| crate::survival::armor(s.item)).map(|a| a.0 as usize) {
                let old = st.inv.armor[k].take();
                st.inv.armor[k] = st.inv.slots[i].take();
                st.inv.slots[i] = old;
                st.click_sound();
                st.sync_hotbar();
                return;
            }
        }
        if shift && st.inv.cursor.is_none() {
            // quick move between hotbar and the rest
            if let Some(s) = st.inv.slots[i].take() {
                let range: Vec<usize> = if i < 9 { (9..36).collect() } else { (0..9).collect() };
                let mut left = s.count;
                for j in range.iter().copied() {
                    if let Some(t) = &mut st.inv.slots[j] {
                        if t.item == s.item && t.count < crate::survival::stack_max(s.item) {
                            let k = (crate::survival::stack_max(s.item) - t.count).min(left);
                            t.count += k;
                            left -= k;
                        }
                    }
                }
                if left > 0 {
                    if let Some(j) = range.iter().copied().find(|&j| st.inv.slots[j].is_none()) {
                        st.inv.slots[j] = Some(crate::survival::Stack { count: left, ..s });
                        left = 0;
                    }
                }
                if left > 0 {
                    st.inv.slots[i] = Some(crate::survival::Stack { count: left, ..s });
                }
            }
        } else {
            st.inv.click(i, right);
        }
        st.click_sound();
        st.sync_hotbar();
        return;
    }
    if let Some(r) = recipe_at(st, x, y) {
        let rec = &crate::survival::RECIPES[r];
        let times = if shift { 64 } else { 1 };
        let mut made = 0;
        for _ in 0..times {
            if !rec.craft(&mut st.inv) {
                break;
            }
            made += 1;
        }
        if made > 0 {
            st.audio_pop();
            st.sync_hotbar();
        }
        return;
    }
    // clicking outside the panel throws the held stack away
    let l = surv_layout(st);
    let outside = x < l.px || x > l.px + l.pw || y < l.py || y > l.py + l.ph;
    if outside {
        if let Some(c) = st.inv.cursor.take() {
            st.throw_stack(c);
        }
    }
}

fn draw_survival_inv(st: &Stage, ui: &mut Batch, icons: &mut Batch) {
    let sc = ui_scale(st);
    let l = surv_layout(st);
    panel(ui, l.px, l.py, l.pw, l.ph, sc, 1.0);
    ui.text_s("INVENTORY", l.ix, l.py + 10.0 * sc, sc, [0.6, 0.95, 1.0, 1.0]);
    ui.text_s("CRAFTING", l.rx, l.py + 10.0 * sc, sc, [1.0, 0.85, 0.5, 1.0]);
    let hover = inv_slot_at(st, st.mouse.0, st.mouse.1);
    for i in 0..crate::survival::SLOTS {
        let (x, y) = slot_pos(&l, i);
        let hl = hover == Some(i);
        let sel = i == st.slot;
        if sel {
            ui.rect(x, y, l.cell, l.cell, [0.45, 0.95, 1.0, 0.6]);
        }
        ui.rect(x + 1.0, y + 1.0, l.cell - 2.0, l.cell - 2.0, if hl { [0.35, 0.3, 0.55, 0.95] } else { [0.12, 0.11, 0.2, 0.9] });
        if let Some(s) = st.inv.slots[i] {
            st.item_icon(icons, s.item, x + l.cell * 0.5, y + l.cell * 0.5, l.cell * 0.34, 1.0);
        }
    }
    // armour
    let ah = armor_slot_at(st, st.mouse.0, st.mouse.1);
    for k in 0..4 {
        let (x, y) = armor_slot_pos(&l, k);
        ui.rect(x + 1.0, y + 1.0, l.cell - 2.0, l.cell - 2.0, if ah == Some(k) { [0.35, 0.3, 0.55, 0.95] } else { [0.16, 0.14, 0.1, 0.9] });
        match st.inv.armor[k] {
            Some(s) => st.item_icon(icons, s.item, x + l.cell * 0.5, y + l.cell * 0.5, l.cell * 0.34, 1.0),
            // a faded outline of what goes here
            None => st.item_icon(icons, crate::survival::ARMOR0 + k as u16, x + l.cell * 0.5, y + l.cell * 0.5, l.cell * 0.3, 0.18),
        }
    }
    let prot = (st.inv.protection() * 100.0).round() as i32;
    if prot > 0 {
        let ts = (sc * 0.6).max(1.0);
        let (x, y) = armor_slot_pos(&l, 4);
        ui.text_s(&format!("-{}%", prot), x, y + 2.0 * sc, ts, [0.7, 0.9, 1.0, 0.9]);
    }
    // recipes
    let order = recipe_order(st);
    let rh = recipe_at(st, st.mouse.0, st.mouse.1);
    for (k, &ri) in order.iter().skip(st.craft_scroll).take(l.vis).enumerate() {
        let r = &crate::survival::RECIPES[ri];
        let y = l.ry + k as f32 * l.row;
        let can = r.can(&st.inv);
        let bg = if rh == Some(ri) && can { [0.35, 0.3, 0.55, 0.95] } else if can { [0.16, 0.2, 0.16, 0.9] } else { [0.1, 0.09, 0.14, 0.75] };
        ui.rect(l.rx, y + 1.0, l.rw, l.row - 2.0, bg);
        let a = if can { 1.0 } else { 0.4 };
        st.item_icon(icons, r.out, l.rx + l.row * 0.5, y + l.row * 0.5, l.row * 0.3, a);
        let ts = (sc * 0.6).max(1.0);
        let name = if r.count > 1 { format!("{} x{}", crate::survival::name(r.out), r.count) } else { crate::survival::name(r.out).to_string() };
        ui.text_s(&name, l.rx + l.row + 2.0 * sc, y + 2.0 * sc, ts, [1.0, 1.0, 1.0, a]);
        // ingredient icons, smaller, on the right
        let mut ix = l.rx + l.rw - 2.0 * sc;
        for (item, n) in r.inputs.iter().rev() {
            let t = format!("{}", n);
            let tw = Batch::text_width(&t, ts);
            ix -= tw;
            let enough = st.inv.count(*item) >= *n as u32;
            ui.text_s(&t, ix, y + l.row - 8.0 * ts - 1.0 * sc, ts, if enough { [0.8, 1.0, 0.8, a] } else { [1.0, 0.5, 0.5, a] });
            ix -= l.row * 0.36;
            st.item_icon(icons, *item, ix, y + l.row * 0.62, l.row * 0.22, a);
            ix -= l.row * 0.3;
        }
    }
    if order.len() > l.vis {
        let ts = (sc * 0.6).max(1.0);
        ui.text_s("Scroll for more", l.rx, l.py + l.ph - 10.0 * sc, ts, [0.8, 0.8, 0.9, 0.6]);
    }
    let hint = "Click: pick/place  Right: half  Shift: move/craft all/wear  1-9: to hotbar  E: close";
    centered(ui, hint, st.screen_size.0 * 0.5, l.py + l.ph + 8.0 * sc, (sc * 0.75).max(1.0), [0.9, 0.9, 1.0, 0.75]);
    // the stack on the mouse goes last so it sits on top
    if let Some(c) = st.inv.cursor {
        st.item_icon(icons, c.item, st.mouse.0, st.mouse.1, l.cell * 0.34, 1.0);
    }
}

fn survival_overlay(st: &Stage, b: &mut Batch) {
    let sc = ui_scale(st);
    let l = surv_layout(st);
    for i in 0..crate::survival::SLOTS {
        let (x, y) = slot_pos(&l, i);
        stack_badge(b, st.inv.slots[i], x, y, l.cell, sc);
    }
    for k in 0..4 {
        let (x, y) = armor_slot_pos(&l, k);
        stack_badge(b, st.inv.armor[k], x, y, l.cell, sc);
    }
    if let Some(c) = st.inv.cursor {
        stack_badge(b, Some(c), st.mouse.0 - l.cell * 0.5, st.mouse.1 - l.cell * 0.5, l.cell, sc);
        return;
    }
    let tip = |b: &mut Batch, lines: &[(String, [f32; 4])]| {
        let ts = (sc * 0.75).max(1.0);
        let lh = 9.0 * ts;
        let w = lines.iter().map(|(t, _)| Batch::text_width(t, ts)).fold(0.0, f32::max);
        let x = st.mouse.0 + 12.0;
        let y = st.mouse.1 + 4.0;
        b.rect(x - 4.0, y - 3.0, w + 8.0, lh * lines.len() as f32 + 4.0, [0.03, 0.02, 0.08, 0.94]);
        for (k, (t, c)) in lines.iter().enumerate() {
            b.text_s(t, x, y + k as f32 * lh, ts, *c);
        }
    };
    if let Some(i) = inv_slot_at(st, st.mouse.0, st.mouse.1) {
        if let Some(s) = st.inv.slots[i] {
            let mut lines = vec![(crate::survival::name(s.item).to_string(), [1.0, 1.0, 1.0, 1.0])];
            let max = crate::survival::max_durability(s.item);
            if max > 0 {
                lines.push((format!("Durability {} / {}", s.dur, max), [0.75, 0.85, 1.0, 1.0]));
            }
            let f = crate::survival::food(s.item);
            if f > 0.0 {
                lines.push((format!("Right-click to eat (+{:.0} health)", f), [0.6, 1.0, 0.6, 1.0]));
            }
            tip(b, &lines);
        }
    } else if let Some(r) = recipe_at(st, st.mouse.0, st.mouse.1) {
        let rec = &crate::survival::RECIPES[r];
        let mut lines = vec![(format!("{} x{}", crate::survival::name(rec.out), rec.count), [1.0, 0.9, 0.6, 1.0])];
        for (i, n) in rec.inputs {
            let have = st.inv.count(*i);
            let c = if have >= *n as u32 { [0.7, 1.0, 0.7, 1.0] } else { [1.0, 0.5, 0.5, 1.0] };
            lines.push((format!("{} x{}  (have {})", crate::survival::name(*i), n, have), c));
        }
        tip(b, &lines);
    }
}

// ------------------------------------------------------------------ chest window

pub struct ChestLayout {
    pub cell: f32,
    pub x: f32,
    pub chest_y: f32,
    pub inv_y: f32,
    pub hot_y: f32,
    pub px: f32,
    pub py: f32,
    pub pw: f32,
    pub ph: f32,
    /// the open container is a furnace (3 slots: input, fuel, result)
    pub furnace: bool,
}

pub fn chest_layout(st: &Stage) -> ChestLayout {
    let (w, h) = st.screen_size;
    let sc = ui_scale(st);
    let cell = 20.0 * sc;
    let pw = cell * 9.0 + 24.0 * sc;
    let rows_inv = if st.survival { 4.0 } else { 1.0 };
    let ph = 26.0 * sc + cell * 3.0 + 22.0 * sc + cell * rows_inv + 4.0 * sc + 12.0 * sc;
    let px = w * 0.5 - pw * 0.5;
    let py = h * 0.5 - ph * 0.5;
    let x = px + 12.0 * sc;
    let chest_y = py + 26.0 * sc;
    let inv_y = chest_y + cell * 3.0 + 22.0 * sc;
    let hot_y = if st.survival { inv_y + cell * 3.0 + 4.0 * sc } else { inv_y };
    let furnace = st.chests.open.map(|p| crate::blocks::is_furnace(st.world.block(p[0], p[1], p[2]))).unwrap_or(false);
    ChestLayout { cell, x, chest_y, inv_y, hot_y, px, py, pw, ph, furnace }
}

fn chest_slot_pos(l: &ChestLayout, i: usize) -> (f32, f32) {
    if l.furnace {
        return match i {
            0 => (l.x + l.cell * 2.0, l.chest_y),
            1 => (l.x + l.cell * 2.0, l.chest_y + l.cell * 2.0),
            _ => (l.x + l.cell * 6.0, l.chest_y + l.cell),
        };
    }
    (l.x + (i % 9) as f32 * l.cell, l.chest_y + (i / 9) as f32 * l.cell)
}

fn chest_slot_count(l: &ChestLayout) -> usize {
    if l.furnace {
        3
    } else {
        crate::chests::SLOTS
    }
}

fn inv_slot_pos(l: &ChestLayout, i: usize) -> (f32, f32) {
    if i < 9 {
        (l.x + i as f32 * l.cell, l.hot_y)
    } else {
        let k = i - 9;
        (l.x + (k % 9) as f32 * l.cell, l.inv_y + (k / 9) as f32 * l.cell)
    }
}

/// (chest slot, inventory slot) under the mouse
fn chest_hit(st: &Stage, x: f32, y: f32) -> (Option<usize>, Option<usize>) {
    let l = chest_layout(st);
    let inside = |(sx, sy): (f32, f32)| x >= sx && x < sx + l.cell && y >= sy && y < sy + l.cell;
    for i in 0..chest_slot_count(&l) {
        if inside(chest_slot_pos(&l, i)) {
            return (Some(i), None);
        }
    }
    let n = if st.survival { crate::survival::SLOTS } else { 9 };
    for i in 0..n {
        if inside(inv_slot_pos(&l, i)) {
            return (None, Some(i));
        }
    }
    (None, None)
}

pub fn chest_click(st: &mut Stage, x: f32, y: f32, right: bool, shift: bool) {
    let (c, i) = chest_hit(st, x, y);
    if c.is_some() || i.is_some() {
        st.chest_click(c, i, right, shift);
        return;
    }
    let l = chest_layout(st);
    if x < l.px || x > l.px + l.pw || y < l.py || y > l.py + l.ph {
        if let Some(c) = st.inv.cursor.take() {
            st.throw_stack(c);
        }
    }
}

fn chest_contents_ref(st: &Stage) -> Option<&crate::chests::Contents> {
    st.chests.open.and_then(|p| st.chests.map.get(&p))
}

fn draw_chest(st: &Stage, ui: &mut Batch, icons: &mut Batch) {
    let sc = ui_scale(st);
    let l = chest_layout(st);
    panel(ui, l.px, l.py, l.pw, l.ph, sc, 1.0);
    let title = st.chests.open.map(|p| if st.world.block(p[0], p[1], p[2]) == crate::blocks::ANCIENT_CHEST { "ANCIENT CHEST" } else if l.furnace { "FURNACE" } else { "CHEST" }).unwrap_or("CHEST");
    ui.text_s(title, l.x, l.py + 10.0 * sc, sc, [1.0, 0.85, 0.5, 1.0]);
    ui.text_s(if st.survival { "INVENTORY" } else { "HOTBAR" }, l.x, l.inv_y - 12.0 * sc, sc, [0.6, 0.95, 1.0, 1.0]);
    let (hc, hi) = chest_hit(st, st.mouse.0, st.mouse.1);
    let empty = Vec::new();
    let c = chest_contents_ref(st).unwrap_or(&empty);
    let slot_bg = |ui: &mut Batch, x: f32, y: f32, hl: bool| {
        ui.rect(x + 1.0, y + 1.0, l.cell - 2.0, l.cell - 2.0, if hl { [0.35, 0.3, 0.55, 0.95] } else { [0.12, 0.11, 0.2, 0.9] });
    };
    if l.furnace {
        // fire between the ingredient and the fuel, arrow towards the result
        let (burn, burn_max, cook) = st.chests.open.and_then(|p| st.chests.heat.get(&p).copied()).unwrap_or((0.0, 0.0, 0.0));
        let lit = burn > 0.0 || st.chests.open.map(|p| st.world.block(p[0], p[1], p[2]) == crate::blocks::FURNACE_LIT).unwrap_or(false);
        let fx = l.x + l.cell * 2.0 + l.cell * 0.25;
        let fy = l.chest_y + l.cell * 1.15;
        let fw = l.cell * 0.5;
        let fh = l.cell * 0.7;
        ui.rect(fx, fy, fw, fh, [0.15, 0.12, 0.12, 0.9]);
        if lit {
            let k = if burn_max > 0.0 { (burn / burn_max).clamp(0.0, 1.0) } else { 0.6 };
            ui.rect(fx, fy + fh * (1.0 - k), fw, fh * k, [1.0, 0.55, 0.15, 1.0]);
            ui.rect(fx + fw * 0.25, fy + fh * (1.0 - k * 0.7), fw * 0.5, fh * k * 0.7, [1.0, 0.85, 0.3, 1.0]);
        }
        let ax = l.x + l.cell * 3.4;
        let ay = l.chest_y + l.cell * 1.35;
        let aw = l.cell * 2.3;
        ui.rect(ax, ay, aw, l.cell * 0.3, [0.2, 0.18, 0.26, 0.95]);
        ui.rect(ax, ay, aw * (cook / crate::survival::SMELT_TIME).clamp(0.0, 1.0), l.cell * 0.3, [0.95, 0.95, 1.0, 1.0]);
        ui.rect(ax + aw, ay - l.cell * 0.15, l.cell * 0.3, l.cell * 0.6, [0.2, 0.18, 0.26, 0.95]);
    }
    for i in 0..chest_slot_count(&l) {
        let (x, y) = chest_slot_pos(&l, i);
        slot_bg(ui, x, y, hc == Some(i));
        if let Some(Some(s)) = c.get(i) {
            st.item_icon(icons, s.item, x + l.cell * 0.5, y + l.cell * 0.5, l.cell * 0.34, 1.0);
        }
    }
    let n = if st.survival { crate::survival::SLOTS } else { 9 };
    for i in 0..n {
        let (x, y) = inv_slot_pos(&l, i);
        if i == st.slot {
            ui.rect(x, y, l.cell, l.cell, [0.45, 0.95, 1.0, 0.6]);
        }
        slot_bg(ui, x, y, hi == Some(i));
        if st.survival {
            if let Some(s) = st.inv.slots[i] {
                st.item_icon(icons, s.item, x + l.cell * 0.5, y + l.cell * 0.5, l.cell * 0.34, 1.0);
            }
        } else if st.hotbar[i] != crate::blocks::AIR {
            st.iso_icon(icons, st.hotbar[i], x + l.cell * 0.5, y + l.cell * 0.5, l.cell * 0.34, 1.0);
        }
    }
    let hint = if l.furnace { "Top: what to smelt  Bottom: fuel (coal, wood, embers)  Shift: move stack  E: close" } else if st.survival { "Click: pick/place  Right: half  Shift: move stack  E: close" } else { "Click a block to take it into your hotbar  E: close" };
    centered(ui, hint, st.screen_size.0 * 0.5, l.py + l.ph + 8.0 * sc, (sc * 0.75).max(1.0), [0.9, 0.9, 1.0, 0.75]);
    if let Some(cur) = st.inv.cursor {
        st.item_icon(icons, cur.item, st.mouse.0, st.mouse.1, l.cell * 0.34, 1.0);
    }
}

fn chest_overlay(st: &Stage, b: &mut Batch) {
    let sc = ui_scale(st);
    let l = chest_layout(st);
    let empty = Vec::new();
    let c = chest_contents_ref(st).unwrap_or(&empty);
    for i in 0..chest_slot_count(&l) {
        let (x, y) = chest_slot_pos(&l, i);
        stack_badge(b, c.get(i).copied().flatten(), x, y, l.cell, sc);
    }
    if st.survival {
        for i in 0..crate::survival::SLOTS {
            let (x, y) = inv_slot_pos(&l, i);
            stack_badge(b, st.inv.slots[i], x, y, l.cell, sc);
        }
    }
    if let Some(cur) = st.inv.cursor {
        stack_badge(b, Some(cur), st.mouse.0 - l.cell * 0.5, st.mouse.1 - l.cell * 0.5, l.cell, sc);
        return;
    }
    let (hc, hi) = chest_hit(st, st.mouse.0, st.mouse.1);
    let s = match (hc, hi) {
        (Some(i), _) => c.get(i).copied().flatten(),
        (_, Some(i)) if st.survival => st.inv.slots[i],
        _ => None,
    };
    if let Some(s) = s {
        let ts = (sc * 0.75).max(1.0);
        let mut lines = vec![crate::survival::name(s.item).to_string()];
        let max = crate::survival::max_durability(s.item);
        if max > 0 {
            lines.push(format!("Durability {} / {}", s.dur, max));
        }
        let lh = 9.0 * ts;
        let w = lines.iter().map(|t| Batch::text_width(t, ts)).fold(0.0, f32::max);
        let x = st.mouse.0 + 12.0;
        let y = st.mouse.1 + 4.0;
        b.rect(x - 4.0, y - 3.0, w + 8.0, lh * lines.len() as f32 + 4.0, [0.03, 0.02, 0.08, 0.94]);
        for (k, t) in lines.iter().enumerate() {
            b.text_s(t, x, y + k as f32 * lh, ts, [1.0, 1.0, 1.0, 1.0]);
        }
    }
}

/// the join field holds a 6-letter room code or an address for a direct connection
pub fn joinable(s: &str) -> bool {
    // anything typed: a 6-letter code goes through the AetherBlock server, the rest is an address
    // ("localhost", "1.2.3.4", "myserver.org:25570")
    !s.trim().is_empty()
}

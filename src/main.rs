#![windows_subsystem = "windows"]
// AetherBlock - an original voxel sandbox written in Rust.

mod atlas;
mod audio;
mod blocks;
mod character;
mod entities;
mod life;
mod http;
mod menu;
mod mp;
mod net;
mod models;
mod fluids;
mod fire;
mod lag;
mod mesh;
mod player;
mod render;
mod settings;
mod survival;
mod play;
mod doors;
mod chests;
mod shaders;
mod terrain;
mod ui;
mod worker;
mod world;
mod farming;
mod riding;
mod trade;
mod map;
/// a person lying on their back: feet at `feet`, head pointing at angle `phi` (atan2(x, z))
pub fn lying_base(feet: Vec3, phi: f32) -> Mat4 {
    Mat4::from_translation(feet) * Mat4::from_rotation_y(phi) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2)
}

/// seconds asleep before the morning comes
const SLEEP_TIME: f32 = 5.5;
mod friends;
mod combat;
mod quests;
mod outdoors;
mod textedit;
mod aether;
mod profile;
mod shots;
mod launcher_fix;
pub mod event;
mod headless;
mod server;

/// running as a dedicated server (`--server`): no window, no sound
pub static SERVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn is_server() -> bool {
    SERVER.load(std::sync::atomic::Ordering::Relaxed)
}

/// close the game (the server closes itself from its console)
fn app_quit() {
    if is_server() {
        std::process::exit(0);
    }
    window::order_quit();
}

use audio::{Amb, Audio, Sfx};
use blocks::*;
use glam::{Mat4, Vec2, Vec3, Vec4};
use miniquad::*;
use player::{Input, Player};
use render::*;
use settings::Settings;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use terrain::{Biome, Generator};
use ui::Batch;
use worker::{Done, Job, Workers};
use world::{chunk_of, Hit, World, CH, CW};

pub const MAX_RD: i32 = 24;
const MENU_SEED: u64 = 99;

struct GpuMesh {
    opaque: Option<(BufferId, BufferId, i32)>,
    water: Option<(BufferId, BufferId, i32)>,
}

pub struct Particle {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    max_life: f32,
    size: f32,
    color: [f32; 4],
    gravity: f32,
    glow: bool,
    collide: bool,
    blink: f32,
    round: bool,
    streak: bool,
    /// billowing smoke: 0 = no, else a look variant (1..16); grows, turns and thins out as it rises
    smoke: u8,
    /// how much bigger it gets by the end of its life (smoke)
    grow: f32,
    /// turning speed (smoke)
    spin: f32,
}

impl Particle {
    fn new(pos: Vec3, vel: Vec3, life: f32, size: f32, color: [f32; 4]) -> Self {
        Particle { pos, vel, life, max_life: life, size, color, gravity: 0.0, glow: false, collide: false, blink: 0.0, round: true, streak: false, smoke: 0, grow: 0.0, spin: 0.0 }
    }

    /// a puff of soft, billowing smoke that rises into the sky
    fn smoke(pos: Vec3, vel: Vec3, life: f32, size: f32, grow: f32, color: [f32; 4], variant: u8) -> Self {
        let mut p = Particle::new(pos, vel, life, size, color);
        p.smoke = 1 + variant % 15;
        p.grow = grow;
        p.spin = ((variant as f32 * 2.399).sin()) * 0.35;
        p.round = false;
        p
    }
}

struct DynBuf {
    vb: BufferId,
    ib: BufferId,
    vcap: usize,
    icap: usize,
}

impl DynBuf {
    fn new(ctx: &mut dyn RenderingBackend, vfloats: usize, idx: usize) -> Self {
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<f32>(vfloats));
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Stream, BufferSource::empty::<u32>(idx));
        DynBuf { vb, ib, vcap: vfloats, icap: idx }
    }
    fn upload(&self, ctx: &mut dyn RenderingBackend, v: &[f32], i: &[u32], stride: usize) -> i32 {
        if v.is_empty() || i.is_empty() {
            return 0;
        }
        let vn = v.len().min(self.vcap);
        let max_vert = (vn / stride) as u32;
        // only keep whole triangles whose vertices fit
        let mut n = i.len().min(self.icap) / 3 * 3;
        while n >= 3 && i[..n].iter().rev().take(3).any(|&x| x >= max_vert) {
            n -= 3;
        }
        if n == 0 {
            return 0;
        }
        ctx.buffer_update(self.vb, BufferSource::slice(&v[..vn]));
        ctx.buffer_update(self.ib, BufferSource::slice(&i[..n]));
        n as i32
    }
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Screen {
    Title,
    Singleplayer,
    CreateWorld,
    Multiplayer,
    Invite,
    Character,
    Loading,
    Playing,
    Paused,
    Settings(menu::Tab),
    Inventory,
    Dead,
    Chest,
    Trade,
    Map,
    Friends,
    Achievements,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum SkinKey {
    Look(character::Look),
    Animal(u8, u8),
}

/// Skins (the painted textures of villagers, animals and other players) take tens of
/// milliseconds each to paint, so they are painted by helper threads: a creature shows up a few
/// frames later instead of the whole game freezing when a crowd comes into view.
struct SkinMaker {
    tx: std::sync::mpsc::Sender<SkinKey>,
    rx: std::sync::mpsc::Receiver<(SkinKey, character::Skin)>,
    pending: std::collections::HashSet<SkinKey>,
}

impl SkinMaker {
    fn new() -> Self {
        let (tx, jobs) = std::sync::mpsc::channel::<SkinKey>();
        let (done, rx) = std::sync::mpsc::channel();
        let jobs = Arc::new(std::sync::Mutex::new(jobs));
        for _ in 0..2 {
            let jobs = jobs.clone();
            let done = done.clone();
            std::thread::spawn(move || loop {
                let key = match jobs.lock() {
                    Ok(j) => match j.recv() {
                        Ok(k) => k,
                        Err(_) => return,
                    },
                    Err(_) => return,
                };
                let sk = paint_skin(key);
                if done.send((key, sk)).is_err() {
                    return;
                }
            });
        }
        SkinMaker { tx, rx, pending: Default::default() }
    }
}

fn paint_skin(key: SkinKey) -> character::Skin {
    match key {
        SkinKey::Look(look) => character::make_skin(&look),
        SkinKey::Animal(sp, v) => character::make_animal(character::Species::from_u8(sp), v),
    }
}

/// how many skins stay loaded (each is a 1 MB texture); the least recently seen go first
const SKIN_CACHE: usize = 96;

struct Stage {
    ctx: Box<dyn RenderingBackend>,
    pipes: Pipes,
    targets: Targets,
    shadow: ShadowTarget,
    atlas_tex: TextureId,
    avg_tex: TextureId,
    font_tex: TextureId,
    tri_buf: (BufferId, BufferId),
    part_buf: DynBuf,
    glow_buf: DynBuf,
    line_buf: DynBuf,
    ui_buf: DynBuf,
    icon_buf: DynBuf,
    held_buf: DynBuf,

    pub world: World,
    tgen: Arc<Generator>,
    workers: Workers,
    pub meshes: HashMap<(i32, i32), GpuMesh>,
    spiral: Vec<(i32, i32)>,
    pub player: Player,
    keys: HashSet<KeyCode>,
    pub screen: Screen,
    pub settings_back: Screen,
    grabbed: bool,
    pub tod: f32,
    pub time: f64,
    last: f64,
    time_fast: bool,
    pub hotbar: [BlockId; 9],
    /// creative: an item (bow, rod, boat...) in a hotbar slot instead of a block (0 = none)
    pub hot_items: [survival::Item; 9],
    /// F1: the HUD (hotbar, hand, crosshair, texts) is hidden
    pub hide_hud: bool,
    /// F2 pressed: grab the next finished frame
    pub shot_pending: bool,
    /// replacing a launcher too old to update itself (blocks the game until done)
    lfix: Option<launcher_fix::Fix>,
    /// dedicated server: what happened in the world, for the console
    pub server_log: Vec<String>,
    /// dedicated server: seconds before trying to open the world again
    pub server_reopen_t: f32,
    /// how far the shield is raised in first person (0..1)
    pub guard: f32,
    pub slot: usize,
    pub survival: bool,
    pub inv: survival::Inventory,
    pub vit: survival::Vitals,
    /// block being mined and progress 0..1
    pub mine: Option<([i32; 3], f32)>,
    mine_fx_t: f32,
    pub spawn_pt: Option<Vec3>,
    pub craft_scroll: usize,
    pub new_survival: bool,
    pub death_msg: String,
    frame_start: std::time::Instant,
    minimized: bool,
    lmb_fresh: bool,
    particles: Vec<Particle>,
    pub cfg: Settings,
    show_debug: bool,
    fps: f32,
    fps_acc: (f32, u32),
    target: Option<Hit>,
    lmb: bool,
    rmb: bool,
    act_cd: f32,
    pub swing: f32,
    /// 0 first person, 1 third person behind, 2 third person in front (F5)
    pub cam_mode: u8,
    pub cam_dist: f32,
    pub frame_dt: f32,
    pub gait: character::Gait,
    pub spawned: bool,
    avg: Vec<u8>,
    last_save: f64,
    msg: (String, f64),
    rng: u64,
    pub screen_size: (f32, f32),
    pub mouse: (f32, f32),
    biome: Biome,
    biome_t: f32,
    fog_tint: Vec3,
    /// 0..1 how gloomy the view is (Withered Barrens)
    gloom: f32,
    banner: (String, f64),
    ambient_acc: f32,
    pub audio: Audio,
    step_dist: f32,
    swim_t: f32,
    was_in_water: bool,
    cave: f32,
    emitters: Vec<(Vec3, BlockId)>,
    scan_t: f32,
    lava_near: f32,
    near_water: f32,
    drip_t: f32,
    pub dragging: Option<menu::SliderId>,
    fullscreen_state: bool,
    pub fluids: fluids::Fluids,
    items: Vec<ItemEnt>,
    pub current_world: Option<world::WorldInfo>,
    pub worlds: Vec<world::WorldInfo>,
    pub sel_world: Option<usize>,
    pub new_name: String,
    pub new_seed: String,
    pub focus: u8,
    pub world_scroll: usize,
    pub session: Option<net::Session>,
    pub mp: Option<mp::Mp>,
    pub mp_tx: std::sync::mpsc::Sender<mp::MpMsg>,
    mp_rx: std::sync::mpsc::Receiver<mp::MpMsg>,
    pub mp_error: String,
    pub mp_status: String,
    pub chat: Vec<mp::ChatLine>,
    pub chat_open: bool,
    pub chat_input: String,
    presence_t: f64,
    pub social: mp::SocialData,
    social_t: f64,
    pending_edits: HashMap<(i32, i32), Vec<(usize, u8)>>,
    pub join_code: String,
    /// host with direct connections on: the address friends type in
    pub direct_addr: String,
    pub test_built: bool,
    pub look: character::Look,
    pub look_spin: f32,
    /// where the turning character stands on the title screen (x, y, w, h in pixels)
    pub title_char: Option<[f32; 4]>,
    skins: HashMap<SkinKey, (TextureId, Arc<character::Skin>)>,
    skin_used: HashMap<SkinKey, u64>,
    skin_maker: SkinMaker,
    frame_no: u64,
    pub ents: entities::Ents,
    pub farm: farming::Farm,
    pub fire: fire::Fire,
    lag: lag::Lag,
    pub social_loaded: bool,
    pub friends_back: Screen,
    pub friend_sel: Option<String>,
    pub chat_msgs: Vec<(bool, String)>,
    pub friend_input: String,
    pub msg_input: String,
    pub friend_note: (String, f64),
    /// the animal we sit on
    pub riding: Option<(u32, character::Species)>,
    /// villager whose stall opens shortly after talking
    pub trade_with: Option<u32>,
    pub gear: combat::Gear,
    pub goals: quests::Goals,
    pub waypoints: Vec<(String, Vec3)>,
    pub wp_input: Option<String>,
    pub bobber: Option<outdoors::Bobber>,
    pub grave_at: Option<[i32; 3]>,
    pub bosses_done: std::collections::HashSet<u32>,
    /// effects from other players, handled after the network messages
    pub fx_queue: Vec<(u32, u8, Vec3, Vec3, String)>,
    /// boats from the save, put back once the ground around them is loaded
    pub boats_pending: Option<String>,
    pub portal: aether::Portal,
    /// asleep in a bed: (seconds asleep, where we lie, seconds to the next snore)
    pub sleep: Option<(f32, Vec3, f32)>,
    /// the pillow and the direction the head points while lying in bed
    pub sleep_bed: Option<(Vec3, f32)>,
    /// standing in an underground oasis (checked once a second)
    pub in_oasis: bool,
    pub profile: profile::ProfileSync,
    pub oasis_t: f32,
    /// seconds until the next eerie sound in the dark caves
    pub cave_sfx_t: f32,
    pub trade_open_t: f32,
    pub monster_t: f32,
    pub map: map::MapState,
    /// per creature: (seconds until the next call, was hurt, was scared)
    pub voices: std::collections::HashMap<u32, (f32, bool, bool)>,
    ent_clean_t: f32,
    vill_cache: (f64, Vec<terrain::Village>),
    smoke_t: f32,
    avatar_buf: DynBuf,
    rain: f32,
    hand_lag: Vec2,
    equip: f32,
    last_slot_item: BlockId,
    place_anim: f32,
    pub rain_target: f32,
    pub storm: bool,
    pub weather_t: f32,
    flash: f32,
    thunder_t: f32,
    thunder_pending: Option<(f32, f32)>,
    exposure: f32,
    rain_local: f32,
    item_buf: DynBuf,
    door_buf: DynBuf,
    pub doors: doors::Doors,
    pub chests: chests::Chests,
    volc_t: f32,
    volc_cache: (f64, Vec<terrain::Volcano>),
    /// Christmas event: where the village trees stand (cached around this point)
    xmas_trees: (Vec3, Vec<[i32; 3]>),
    pub autotune: Option<AutoTune>,
}

#[derive(Clone, Copy)]
pub struct ItemEnt {
    id: survival::Item,
    count: u16,
    dur: u16,
    pos: Vec3,
    vel: Vec3,
    age: f32,
    spin: f32,
    /// thrown away by the player: only picked up again by walking onto it
    thrown: bool,
}

pub struct AutoTune {
    level: i32,
    timer: f32,
    frames: u32,
    acc: f32,
    tried_up: bool,
}

pub fn mat(m: Mat4) -> [f32; 16] {
    m.to_cols_array()
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t
}

fn lin(c: Vec3) -> Vec3 {
    Vec3::new(c.x.max(0.0).powf(2.2), c.y.max(0.0).powf(2.2), c.z.max(0.0).powf(2.2))
}

impl Stage {
    fn new() -> Stage {
        let mut ctx: Box<dyn RenderingBackend> = if is_server() { Box::new(headless::NullBackend::new()) } else { window::new_rendering_backend() };
        let cfg = Settings::load();

        let (atlas_px, avg_px) = atlas::build();
        let atlas_tex = ctx.new_texture_from_rgba8(atlas::ATLAS as u16, atlas::ATLAS as u16, &atlas_px);
        ctx.texture_set_filter(atlas_tex, FilterMode::Nearest, MipmapFilterMode::None);
        let avg_tex = ctx.new_texture_from_rgba8(atlas::PER_ROW as u16, atlas::PER_ROW as u16, &avg_px);
        let map_avg = avg_px.clone();
        ctx.texture_set_filter(avg_tex, FilterMode::Nearest, MipmapFilterMode::None);
        let font_tex = ctx.new_texture_from_rgba8(ui::FONT_W as u16, ui::FONT_H as u16, &ui::font_texture());
        ctx.texture_set_filter(font_tex, FilterMode::Nearest, MipmapFilterMode::None);

        let pipes = Pipes::new(&mut *ctx);
        let (w, h) = if is_server() { (1280.0, 720.0) } else { window::screen_size() };
        let targets = Targets::new(&mut *ctx, w as u32, h as u32);
        let shadow = ShadowTarget::new(&mut *ctx, Self::shadow_size(&cfg));

        let tri_v: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];
        let tri_i: [u32; 3] = [0, 1, 2];
        let tri_vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&tri_v));
        let tri_ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&tri_i));

        let part_buf = DynBuf::new(&mut *ctx, 9000 * 4 * 9, 9000 * 6);
        let glow_buf = DynBuf::new(&mut *ctx, 8000 * 4 * 9, 8000 * 6);
        let line_buf = DynBuf::new(&mut *ctx, 24 * 9, 24);
        let ui_buf = DynBuf::new(&mut *ctx, 16000 * 4 * 8, 16000 * 6);
        let icon_buf = DynBuf::new(&mut *ctx, 800 * 4 * 8, 800 * 6);
        let held_buf = DynBuf::new(&mut *ctx, 2400 * 12, 3600);
        let item_buf = DynBuf::new(&mut *ctx, 128 * 120 * 12, 128 * 180);
        let door_buf = DynBuf::new(&mut *ctx, 260_000, 260_000 / 8);
        let avatar_buf = DynBuf::new(&mut *ctx, 120_000 * 12, 180_000);
        let (mp_tx, mp_rx) = std::sync::mpsc::channel();

        // --- world ---
        // the title screen shows a fixed, pretty background world (never saved)
        let seed = std::env::var("AETHER_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(MENU_SEED);
        event::tick();
        let tgen = Arc::new(Generator::new(seed));
        let world = World::new(seed);
        let hotbar = HOTBAR_DEFAULT;
        let tod = 0.12;
        let (x, y, z) = tgen.spawn_point();
        let mut player = Player::new(Vec3::new(x, y, z));
        Self::apply_test_spawn(&tgen, &mut player);
        let workers = Workers::new(tgen.clone());

        let mut spiral = Vec::new();
        for dz in -(MAX_RD + 2)..=(MAX_RD + 2) {
            for dx in -(MAX_RD + 2)..=(MAX_RD + 2) {
                spiral.push((dx, dz));
            }
        }
        spiral.sort_by_key(|&(x, z)| x * x + z * z);

        let mut cfg = cfg;
        if let Ok(v) = std::env::var("AETHER_RD") {
            cfg.render_distance = v.parse().unwrap_or(10);
        }
        let audio = Audio::new();
        let now = date::now();
        let fs = cfg.fullscreen;
        let mut st = Stage {
            ctx,
            pipes,
            targets,
            shadow,
            atlas_tex,
            avg_tex,
            font_tex,
            tri_buf: (tri_vb, tri_ib),
            part_buf,
            glow_buf,
            line_buf,
            ui_buf,
            icon_buf,
            held_buf,
            world,
            tgen,
            workers,
            meshes: HashMap::new(),
            spiral,
            player,
            keys: HashSet::new(),
            screen: Screen::Title,
            title_char: None,
            settings_back: Screen::Title,
            grabbed: false,
            tod,
            time: 0.0,
            last: now,
            time_fast: false,
            hotbar,
            hot_items: [0; 9],
            hide_hud: false,
            shot_pending: false,
            lfix: if is_server() { None } else { launcher_fix::start() },
            server_log: Vec::new(),
            server_reopen_t: 0.0,
            guard: 0.0,
            survival: false,
            inv: survival::Inventory::new(),
            vit: survival::Vitals::new(),
            mine: None,
            mine_fx_t: 0.0,
            spawn_pt: None,
            craft_scroll: 0,
            new_survival: true,
            death_msg: String::new(),
            frame_start: std::time::Instant::now(),
            minimized: false,
            lmb_fresh: false,
            slot: 0,
            particles: Vec::new(),
            cfg,
            show_debug: false,
            fps: 60.0,
            fps_acc: (0.0, 0),
            target: None,
            lmb: false,
            rmb: false,
            act_cd: 0.0,
            swing: 0.0,
            cam_mode: 0,
            cam_dist: 4.0,
            frame_dt: 0.016,
            gait: Default::default(),
            spawned: false,
            avg: avg_px,
            last_save: 0.0,
            msg: (String::new(), -100.0),
            rng: seed | 1,
            screen_size: (w, h),
            mouse: (0.0, 0.0),
            biome: Biome::Plains,
            biome_t: 0.0,
            fog_tint: Vec3::ONE,
            gloom: 0.0,
            banner: (String::new(), -100.0),
            ambient_acc: 0.0,
            audio,
            step_dist: 0.0,
            swim_t: 0.0,
            was_in_water: false,
            cave: 0.0,
            emitters: Vec::new(),
            scan_t: 0.0,
            lava_near: 0.0,
            near_water: 0.0,
            drip_t: 5.0,
            dragging: None,
            fullscreen_state: false,
            fluids: fluids::Fluids::new(),
            items: Vec::new(),
            current_world: None,
            worlds: world::list_worlds(),
            sel_world: None,
            new_name: String::new(),
            new_seed: String::new(),
            focus: 0,
            world_scroll: 0,
            session: net::Session::from_args(),
            mp: None,
            mp_tx,
            mp_rx,
            mp_error: String::new(),
            mp_status: String::new(),
            chat: Vec::new(),
            chat_open: false,
            chat_input: String::new(),
            presence_t: -100.0,
            social: mp::SocialData::default(),
            social_t: -100.0,
            pending_edits: HashMap::new(),
            join_code: String::new(),
            direct_addr: String::new(),
            test_built: false,
            look: std::env::var("AETHER_LOOKSEED").ok().and_then(|v| v.parse().ok()).map(character::Look::random).or_else(character::Look::load).unwrap_or_else(|| {
                let l = character::Look::random((date::now() * 1000.0) as u64);
                l.save();
                l
            }),
            look_spin: 0.0,
            skins: HashMap::new(),
            skin_used: HashMap::new(),
            skin_maker: SkinMaker::new(),
            frame_no: 0,
            ents: entities::Ents::new(),
            farm: Default::default(),
            fire: Default::default(),
            lag: Default::default(),
            social_loaded: false,
            friends_back: Screen::Title,
            friend_sel: None,
            chat_msgs: Vec::new(),
            friend_input: String::new(),
            msg_input: String::new(),
            friend_note: (String::new(), 0.0),
            riding: None,
            trade_with: None,
            gear: Default::default(),
            goals: Default::default(),
            waypoints: Vec::new(),
            wp_input: None,
            bobber: None,
            grave_at: None,
            bosses_done: Default::default(),
            fx_queue: Vec::new(),
            boats_pending: None,
            portal: Default::default(),
            sleep: None,
            sleep_bed: None,
            in_oasis: false,
            profile: Default::default(),
            oasis_t: 0.0,
            cave_sfx_t: 20.0,
            trade_open_t: 0.0,
            monster_t: 2.0,
            map: map::MapState { avg: map_avg, zoom: 1.0, ..Default::default() },
            voices: std::collections::HashMap::new(),
            ent_clean_t: 0.0,
            vill_cache: (-100.0, Vec::new()),
            smoke_t: 0.0,
            avatar_buf,
            rain: 0.0,
            hand_lag: Vec2::ZERO,
            equip: 0.0,
            last_slot_item: AIR,
            place_anim: 0.0,
            rain_target: 0.0,
            storm: false,
            weather_t: 400.0,
            flash: 0.0,
            thunder_t: 10.0,
            thunder_pending: None,
            exposure: 1.0,
            rain_local: 0.0,
            item_buf,
            door_buf,
            doors: doors::Doors::default(),
            chests: chests::Chests::default(),
            volc_t: 0.0,
            volc_cache: (-100.0, Vec::new()),
            xmas_trees: (Vec3::splat(1e9), Vec::new()),
            autotune: None,
        };
        if fs {
            st.set_fullscreen(true);
        }
        if !st.cfg.auto_done && std::env::var("AETHER_AUTOPLAY").is_err() {
            st.start_autotune();
        }
        if let Some(s) = &st.session {
            if !crate::SERVER.load(std::sync::atomic::Ordering::Relaxed) {
                event::fetch(s.api.clone());
            }
        }
        if let Some(code) = net::Session::join_arg() {
            st.mp_join(&code);
        }
        st
    }

    fn random_seed() -> u64 {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1337);
        (t ^ (t >> 17) ^ 0xA37B_1C9E) % 1_000_000_000
    }

    fn apply_test_spawn(tgen: &Generator, player: &mut Player) {
        if let (Ok(x), Ok(z)) = (std::env::var("AETHER_X"), std::env::var("AETHER_Z")) {
            let x: f32 = x.parse().unwrap_or(0.0);
            let z: f32 = z.parse().unwrap_or(0.0);
            let c = tgen.column(x as i32, z as i32);
            player.pos = Vec3::new(x, c.height as f32 + 1.5, z);
        }
        if let Ok(v) = std::env::var("AETHER_VILLAGE") {
            if let Some((x, y, z)) = tgen.find_village() {
                player.pos = Vec3::new(x, y, z);
                if let Ok(d) = v.parse::<f32>() {
                    // stand back and look at the well
                    player.pos = Vec3::new(x, y + 1.0 + d * 0.3, z - 3.0 + d);
                    let to = Vec3::new(x, y + 6.0, z - 3.0) - player.pos;
                    player.yaw = to.x.atan2(-to.z);
                    player.pitch = (to.y / to.length()).asin();
                    player.flying = true;
                }
            }
        }
        if let Ok(want) = std::env::var("AETHER_BIOME") {
            // test hook: fly to the nearest place deep inside a biome
            let up: f32 = std::env::var("AETHER_BIOME_UP").ok().and_then(|v| v.parse().ok()).unwrap_or(6.0);
            let mut skip: i32 = std::env::var("AETHER_BIOME_SKIP").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            'search: for r in 1..120 {
                for k in 0..(r * 8) {
                    let a = k as f32 / (r * 8) as f32 * std::f32::consts::TAU;
                    let (x, z) = ((a.cos() * r as f32 * 32.0) as i32, (a.sin() * r as f32 * 32.0) as i32);
                    let ok = [(0, 0), (20, 0), (-20, 0), (0, 20), (0, -20)].iter().all(|(dx, dz)| format!("{:?}", tgen.column(x + dx, z + dz).biome) == want);
                    if ok && skip > 0 {
                        skip -= 1;
                        continue;
                    }
                    if ok {
                        let h = tgen.column(x, z).height.max(terrain::SEA);
                        player.pos = Vec3::new(x as f32 + 0.5, h as f32 + up, z as f32 + 0.5);
                        player.flying = true;
                        player.pitch = -0.2;
                        eprintln!("BIOME {} at {} {} {}", want, x, h, z);
                        break 'search;
                    }
                }
            }
        }
        if let Ok(v) = std::env::var("AETHER_SANTA") {
            // look at Santa's Village from the south (v = distance)
            if let Some(s) = tgen.nearest_santa(0, 0) {
                let d: f32 = v.parse().unwrap_or(26.0);
                player.pos = Vec3::new(s.x as f32 + 0.5, s.y as f32 + 1.5 + d.max(0.0) * 0.25, s.z as f32 + d);
                let to = Vec3::new(s.x as f32, s.y as f32 + 5.0, s.z as f32 - 8.0) - player.pos;
                player.yaw = to.x.atan2(-to.z);
                player.pitch = (to.y / to.length()).asin();
                player.flying = true;
                eprintln!("SANTA at {} {} {}", s.x, s.y, s.z);
            }
        }
        if std::env::var("AETHER_HALL").is_ok() {
            if let Some((x, y, z)) = tgen.find_hall() {
                player.pos = Vec3::new(x, y, z);
            }
        }
        if let Ok(v) = std::env::var("AETHER_CAVE") {
            let lo: i32 = v.parse().unwrap_or(14);
            if let Some((x, y, z)) = tgen.find_cave(lo, lo + 20) {
                player.pos = Vec3::new(x, y, z);
            }
        }
        if let Ok(v) = std::env::var("AETHER_VOLCANO") {
            // stand on the plain looking at the nearest volcano (v = distance in radii)
            let k: f32 = v.parse().unwrap_or(1.4);
            'found: for ring in 0..12 {
                for gz in -ring..=ring {
                    for gx in -ring..=ring {
                        if let Some(vo) = tgen.volcano_in(gx, gz) {
                            let x = vo.x as f32 + vo.r * k;
                            let z = vo.z as f32 + 10.0;
                            let h = tgen.column(x as i32, z as i32).height.max(terrain::SEA);
                            player.pos = Vec3::new(x, h as f32 + 1.5 + std::env::var("AETHER_VUP").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0), z);
                            let to = Vec3::new(vo.x as f32, h as f32 + vo.h * 0.5, vo.z as f32) - player.pos;
                            player.yaw = to.x.atan2(-to.z);
                            player.pitch = (to.y / to.length()).asin() * 0.6;
                            break 'found;
                        }
                    }
                }
            }
        }
        if let Ok(v) = std::env::var("AETHER_RUIN") {
            if let Some((x, y, z)) = tgen.find_ruin(v == "town") {
                let d: f32 = std::env::var("AETHER_RUIN_D").ok().and_then(|s| s.parse().ok()).unwrap_or(14.0);
                player.pos = Vec3::new(x as f32 + d, y as f32 + 1.5, z as f32 + d * 0.6);
                let to = Vec3::new(x as f32, y as f32 + 6.0, z as f32) - player.pos;
                player.yaw = to.x.atan2(-to.z);
                player.pitch = 0.0;
            }
        }
        if let Ok(want) = std::env::var("AETHER_FIND") {
            'outer: for r in 1..3000 {
                for k in 0..16 {
                    let a = k as f32 / 16.0 * std::f32::consts::TAU;
                    let x = (a.cos() * r as f32 * 6.0) as i32;
                    let z = (a.sin() * r as f32 * 6.0) as i32;
                    let c = tgen.column(x, z);
                    if format!("{:?}", c.biome) == want && (c.height > terrain::SEA || want == "Ocean") {
                        player.pos = Vec3::new(x as f32 + 0.5, c.height.max(terrain::SEA) as f32 + 1.5, z as f32 + 0.5);
                        break 'outer;
                    }
                }
            }
        }
    }

    fn shadow_size(cfg: &Settings) -> u32 {
        [1024, 2048, 4096][cfg.shadow_quality.clamp(0, 2) as usize]
    }

    pub fn set_fullscreen(&mut self, on: bool) {
        if self.fullscreen_state != on {
            self.fullscreen_state = on;
            if !is_server() {
                window::set_fullscreen(on);
            }
        }
    }

    pub fn apply_settings(&mut self) {
        let want = Self::shadow_size(&self.cfg);
        if want != self.shadow.size {
            let old = std::mem::replace(&mut self.shadow, ShadowTarget::new(&mut *self.ctx, want));
            old.delete(&mut *self.ctx);
        }
        let fs = self.cfg.fullscreen;
        self.set_fullscreen(fs);
        self.cfg.save();
    }

    pub fn start_autotune(&mut self) {
        self.cfg.apply_preset(2);
        self.apply_settings();
        self.autotune = Some(AutoTune { level: 2, timer: 0.0, frames: 0, acc: 0.0, tried_up: false });
        self.say("Detecting best quality...");
    }

    fn autotune_step(&mut self, dt: f32) {
        let busy = !self.spawned || self.workers.queued() > 6;
        let Some(at) = self.autotune.as_mut() else { return };
        if busy {
            at.timer = 0.0;
            at.frames = 0;
            at.acc = 0.0;
            return;
        }
        at.timer += dt;
        if at.timer < 2.0 {
            return; // warm up
        }
        at.frames += 1;
        at.acc += dt;
        if at.acc < 3.0 {
            return;
        }
        let fps = at.frames as f32 / at.acc;
        let lvl = at.level;
        let mut next: Option<i32> = None;
        match lvl {
            2 => {
                if fps < 38.0 {
                    next = Some(1);
                } else if fps >= 55.0 && !at.tried_up {
                    at.tried_up = true;
                    next = Some(3);
                }
            }
            3 => {
                if fps < 45.0 {
                    // back to High and stop
                    self.autotune = None;
                    self.finish_autotune(2);
                    return;
                }
            }
            1 => {
                if fps < 30.0 {
                    next = Some(0);
                }
            }
            _ => {}
        }
        match next {
            Some(n) => {
                at.level = n;
                at.timer = 0.0;
                at.frames = 0;
                at.acc = 0.0;
                self.cfg.apply_preset(n);
                self.apply_settings();
            }
            None => {
                self.autotune = None;
                self.finish_autotune(lvl);
            }
        }
    }

    fn finish_autotune(&mut self, lvl: i32) {
        self.cfg.apply_preset(lvl);
        self.cfg.auto_done = true;
        self.apply_settings();
        let n = settings::QUALITY_NAMES[lvl as usize];
        let msg = format!("Quality set to {} (auto)", n);
        self.say(&msg);
    }

    pub fn reset_world(&mut self, seed: u64, save: Option<world::SaveData>) {
        for (_, m) in self.meshes.drain() {
            Self::free_mesh(&mut *self.ctx, m);
        }
        self.tgen = Arc::new(Generator::new(seed));
        self.world = World::new(seed);
        self.workers = Workers::new(self.tgen.clone());
        self.fluids = fluids::Fluids::new();
        self.fire.reset();
        self.ents.clear();
        self.doors = doors::Doors::default();
        self.chests = chests::Chests::default();
        self.map_reset();
        self.riding = None;
        self.trade_with = None;
        self.player.mount = None;
        self.player.seat = 0.0;
        self.player.boat = false;
        self.gear.shots.clear();
        self.gear.draw = 0.0;
        self.bobber = None;
        self.waypoints.clear();
        self.wp_input = None;
        self.grave_at = None;
        self.bosses_done.clear();
        self.portal = Default::default();
        self.items.clear();
        self.particles.clear();
        self.hotbar = HOTBAR_DEFAULT;
        self.hot_items = [0; 9];
        self.slot = 0;
        self.survival = false;
        self.inv = survival::Inventory::new();
        self.vit = survival::Vitals::new();
        self.mine = None;
        self.spawn_pt = None;
        self.tod = 0.08;
        self.spawned = false;
        self.rng = seed | 1;
        if let Some(s) = save {
            for (k, b) in s.chunks {
                if !self.tgen.xmas && self.tgen.xmas_leftover(k.0, k.1, &b) {
                    continue;
                }
                self.world.saved.insert(k, b);
            }
            self.player = Player::new(Vec3::from(s.pos));
            self.player.yaw = s.yaw;
            self.player.pitch = s.pitch;
            self.player.flying = s.flying;
            self.hotbar = s.hotbar;
            self.hot_items = [0; 9];
            for h in self.hotbar.iter_mut() {
                if *h as usize >= NUM_BLOCKS || (*h != AIR && !def(*h).placeable) {
                    *h = AIR;
                }
            }
            self.tod = s.time;
        } else {
            let (x, y, z) = self.tgen.spawn_point();
            self.player = Player::new(Vec3::new(x, y, z));
        }
    }

    /// load (or start) a saved world and go to the loading screen
    pub fn enter_world(&mut self, mut w: world::WorldInfo) {
        let save = world::read_save(&w.save_file());
        let seed = save.as_ref().map(|s| s.seed).unwrap_or(w.seed);
        self.reset_world(seed, save);
        {
            // Santa's Village is gone (or has just appeared): don't leave anyone inside the ground
            let p = self.player.pos;
            let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
            if x < terrain::AETHER_START && self.tgen.santa_near(x, z).is_some() {
                let h = self.tgen.column(x, z).height as f32;
                if (p.y - h).abs() < 14.0 && p.y < h + 1.0 {
                    self.player.pos.y = h + 1.5;
                }
            }
        }
        self.set_mode(w.mode == "Survival");
        if self.survival {
            self.load_player_state(&w.folder.join("player.txt"));
        }
        if let Ok(txt) = std::fs::read_to_string(w.folder.join("chests.txt")) {
            for line in txt.lines() {
                let Some((pos, c)) = line.split_once('|') else { continue };
                let f: Vec<i32> = pos.split(',').filter_map(|x| x.parse().ok()).collect();
                if f.len() == 3 {
                    self.chests.map.insert([f[0], f[1], f[2]], chests::from_text(c));
                }
            }
        }
        if let Ok(t) = std::fs::read_to_string(w.folder.join("waypoints.txt")) {
            self.waypoints_from(&t);
        }
        if let Ok(t) = std::fs::read_to_string(w.folder.join("boats.txt")) {
            self.boats_pending = Some(t);
        }
        if let Ok(t) = std::fs::read_to_string(w.folder.join("bosses.txt")) {
            self.bosses_done = t.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        }
        if let Ok(b) = std::fs::read(w.folder.join("map.bin")) {
            self.map.load_bytes(&b);
        }
        w.last_played = world::now_secs();
        w.write_info();
        self.current_world = Some(w);
        self.xmas_hello();
        self.last_save = self.time;
        self.screen = Screen::Loading;
        self.grab(false);
    }

    pub fn create_and_enter(&mut self) {
        let name = if self.new_name.trim().is_empty() { "New World".to_string() } else { self.new_name.trim().to_string() };
        let seed = world::seed_from_text(&self.new_seed).unwrap_or_else(Self::random_seed);
        let mut w = world::create_world(&name, seed);
        w.mode = if self.new_survival { "Survival".to_string() } else { "Creative".to_string() };
        w.write_info();
        self.new_name.clear();
        self.new_seed.clear();
        self.focus = 0;
        self.enter_world(w);
    }

    pub fn refresh_worlds(&mut self) {
        self.worlds = world::list_worlds();
        self.sel_world = None;
        self.world_scroll = 0;
    }

    /// textured model for a look (cached, the texture is created on first use)
    fn skin_for(&mut self, look: character::Look) -> (TextureId, Arc<character::Skin>) {
        self.skin_key(SkinKey::Look(look))
    }

    /// a skin right now (painted here if needed: only for the player's own look)
    fn skin_key(&mut self, key: SkinKey) -> (TextureId, Arc<character::Skin>) {
        if let Some(s) = self.skin_ready(key) {
            return s;
        }
        let sk = paint_skin(key);
        self.skin_maker.pending.remove(&key);
        self.add_skin(key, sk)
    }

    /// a skin if it is ready, otherwise ask the helper threads to paint it (None for now)
    fn skin_ready(&mut self, key: SkinKey) -> Option<(TextureId, Arc<character::Skin>)> {
        if let Some(s) = self.skins.get(&key) {
            self.skin_used.insert(key, self.frame_no);
            return Some(s.clone());
        }
        if self.skin_maker.pending.insert(key) {
            let _ = self.skin_maker.tx.send(key);
        }
        None
    }

    fn add_skin(&mut self, key: SkinKey, sk: character::Skin) -> (TextureId, Arc<character::Skin>) {
        let tex = self.ctx.new_texture_from_rgba8(sk.w as u16, sk.h as u16, &sk.rgba);
        self.ctx.texture_set_filter(tex, FilterMode::Nearest, MipmapFilterMode::None);
        let e = (tex, Arc::new(sk));
        if let Some((old, _)) = self.skins.insert(key, e.clone()) {
            self.ctx.delete_texture(old);
        }
        self.skin_used.insert(key, self.frame_no);
        e
    }

    /// take the skins the helper threads finished (a few per frame) and forget old ones
    fn skins_tick(&mut self) {
        self.frame_no += 1;
        for _ in 0..4 {
            let Ok((key, sk)) = self.skin_maker.rx.try_recv() else { break };
            self.skin_maker.pending.remove(&key);
            self.add_skin(key, sk);
        }
        if self.skins.len() > SKIN_CACHE {
            // drop the least recently seen, but never one seen in the last couple of seconds
            let mut old: Vec<(u64, SkinKey)> = self.skins.keys().map(|k| (self.skin_used.get(k).copied().unwrap_or(0), *k)).collect();
            old.sort_by_key(|o| o.0);
            let extra = self.skins.len() - SKIN_CACHE;
            for (used, k) in old.into_iter().take(extra) {
                if used + 120 > self.frame_no {
                    break;
                }
                if let Some((t, _)) = self.skins.remove(&k) {
                    self.ctx.delete_texture(t);
                }
                self.skin_used.remove(&k);
            }
        }
    }

    pub fn reset_world_public_menu(&mut self) {
        self.reset_world(MENU_SEED, None);
        self.tod = 0.12;
        self.weather_t = 400.0;
        self.rain_target = 0.0;
        self.refresh_worlds();
    }

    pub fn quit_to_title(&mut self) {
        self.save_now();
        self.mp_close();
        self.current_world = None;
        self.reset_world(MENU_SEED, None);
        self.tod = 0.12;
        self.screen = Screen::Title;
        self.grab(false);
        self.refresh_worlds();
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn grab(&mut self, g: bool) {
        self.grabbed = g;
        if is_server() {
            return;
        }
        window::set_cursor_grab(g);
        window::show_mouse(!g);
    }

    /// "Retry" and "Quit" buttons of the launcher update screen
    fn launcher_fix_buttons(&self) -> [(f32, f32, f32, f32); 2] {
        let (w, h) = self.screen_size;
        let sc = menu::ui_scale(self);
        let (bw, bh) = (90.0 * sc, 20.0 * sc);
        let y = h * 0.5 + 30.0 * sc;
        [(w * 0.5 - bw - 5.0 * sc, y, bw, bh), (w * 0.5 + 5.0 * sc, y, bw, bh)]
    }

    /// full-screen notice while an old launcher is being replaced
    fn launcher_fix_overlay(&self, b: &mut crate::ui::Batch) {
        let Some(f) = &self.lfix else { return };
        let (w, h) = self.screen_size;
        let sc = menu::ui_scale(self);
        b.rect(0.0, 0.0, w, h, [0.02, 0.03, 0.06, 0.96]);
        let wide = w * 0.9;
        menu::centered_in(b, "LAUNCHER UPDATE", w * 0.5, h * 0.5 - 50.0 * sc, sc * 1.5, wide, [1.0, 0.85, 0.4, 1.0]);
        match &f.state {
            launcher_fix::State::Working => {
                menu::centered_in(b, "Your launcher is too old to update itself.", w * 0.5, h * 0.5 - 22.0 * sc, sc, wide, [1.0, 1.0, 1.0, 0.9]);
                let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() / 500).unwrap_or(0);
                let dots = ".".repeat(1 + secs as usize % 3);
                menu::centered_in(b, &format!("Installing the new launcher{}", dots), w * 0.5, h * 0.5 - 8.0 * sc, sc, wide, [0.7, 0.9, 1.0, 0.9]);
                menu::centered_in(b, "It will open by itself in a moment.", w * 0.5, h * 0.5 + 6.0 * sc, sc, wide, [1.0, 1.0, 1.0, 0.6]);
            }
            launcher_fix::State::Failed(e) => {
                menu::centered_in(b, "The new launcher could not be installed:", w * 0.5, h * 0.5 - 22.0 * sc, sc, wide, [1.0, 0.6, 0.5, 1.0]);
                menu::centered_in(b, e, w * 0.5, h * 0.5 - 8.0 * sc, sc, wide, [1.0, 1.0, 1.0, 0.9]);
                for (i, (x, y, bw, bh)) in self.launcher_fix_buttons().into_iter().enumerate() {
                    let hover = self.mouse.0 >= x && self.mouse.0 < x + bw && self.mouse.1 >= y && self.mouse.1 < y + bh;
                    b.rect(x, y, bw, bh, if hover { [0.3, 0.45, 0.7, 1.0] } else { [0.18, 0.25, 0.4, 1.0] });
                    menu::centered_in(b, ["RETRY", "QUIT"][i], x + bw * 0.5, y + (bh - 7.0 * sc) * 0.5, sc, bw, [1.0, 1.0, 1.0, 1.0]);
                }
            }
        }
    }

    fn launcher_fix_click(&mut self, x: f32, y: f32) {
        let failed = matches!(self.lfix.as_ref().map(|f| &f.state), Some(launcher_fix::State::Failed(_)));
        if !failed {
            return;
        }
        let [retry, quit] = self.launcher_fix_buttons();
        let inside = |(bx, by, bw, bh): (f32, f32, f32, f32)| x >= bx && x < bx + bw && y >= by && y < by + bh;
        if inside(retry) {
            if let Some(f) = &mut self.lfix {
                f.retry();
            }
        } else if inside(quit) {
            app_quit();
        }
    }

    /// dedicated server: its own player waits invisible high above the spawn, unhurt
    pub fn server_park(&mut self) {
        let (x, y, z) = self.tgen.spawn_point();
        self.player.pos = Vec3::new(x, y + 160.0, z);
        self.player.vel = Vec3::ZERO;
        self.player.flying = true;
        self.vit = survival::Vitals::new();
        self.screen = Screen::Playing;
    }

    /// dedicated server: names of the players in the world
    pub fn server_players(&self) -> Vec<String> {
        let mut v: Vec<String> = self.mp.as_ref().map(|m| m.players.values().map(|p| p.name.clone()).collect()).unwrap_or_default();
        v.sort_by_key(|n| n.to_lowercase());
        v
    }

    /// dedicated server: a player's id by name
    pub fn server_find(&self, name: &str) -> Option<u32> {
        let name = name.trim();
        self.mp.as_ref()?.players.iter().find(|(_, p)| p.name.eq_ignore_ascii_case(name)).map(|(id, _)| *id)
    }

    /// centre for drawing: in the far-off Aether everything is drawn around its own origin,
    /// so that 32-bit positions on the graphics card stay precise (no shaking)
    pub fn render_origin(eye: Vec3) -> Vec3 {
        if crate::terrain::in_aether(eye.x) {
            Vec3::new(crate::terrain::AETHER_X as f32, 0.0, 0.0)
        } else {
            Vec3::ZERO
        }
    }

    /// the HUD is hidden (F1) while playing
    pub fn hud_hidden(&self) -> bool {
        self.hide_hud && self.screen == Screen::Playing
    }

    /// F2: save the frame just drawn as a PNG; the file is written in the background
    fn take_screenshot(&mut self) {
        let (w, h) = (self.screen_size.0 as i32, self.screen_size.1 as i32);
        if w <= 0 || h <= 0 {
            return;
        }
        let px = shots::grab(w, h);
        let path = shots::file_name();
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.audio.play(Sfx::Click, 0.6);
        let ok = std::fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new("."))).is_ok();
        if ok {
            std::thread::spawn(move || {
                let _ = std::fs::write(&path, shots::png(w as u32, h as u32, &px));
            });
            self.say(&format!("Screenshot saved: screenshots/{}", name));
        } else {
            self.say("Could not save the screenshot");
        }
    }

    pub fn say(&mut self, s: &str) {
        self.msg = (s.to_string(), self.time);
    }

    pub fn click_sound(&mut self) {
        self.audio.play(Sfx::Click, 0.8);
    }

    /// keep the GPU from running flat out: menus at 30 FPS, the game at the chosen cap,
    /// a minimized window at 10 FPS
    pub fn frame_limit(&mut self) {
        let cap = if self.autotune.is_some() {
            0 // measuring the PC's speed
        } else if self.minimized {
            10
        } else if !self.in_game() {
            30 // title and world list only; inside a world the FPS setting always applies
        } else {
            self.cfg.max_fps
        };
        if cap > 0 {
            let target = std::time::Duration::from_secs_f64(1.0 / cap as f64);
            let el = self.frame_start.elapsed();
            if el < target {
                std::thread::sleep(target - el);
            }
        }
        self.frame_start = std::time::Instant::now();
    }

    /// a world is being played (not the title screen's background world)
    pub fn in_game(&self) -> bool {
        self.current_world.is_some() || self.mp_role().is_some()
    }

    /// paused in singleplayer: nothing moves
    pub fn world_frozen(&self) -> bool {
        self.mp_role().is_none() && self.current_world.is_some() && matches!(self.screen, Screen::Paused | Screen::Settings(_) | Screen::Friends | Screen::Achievements)
    }

    pub fn close_inventory(&mut self) {
        if let Some(c) = self.inv.cursor.take() {
            let left = self.inv.add(c.item, c.count);
            if left > 0 {
                let at = self.player.eye();
                self.spawn_drop(c.item, left, at);
            }
        }
        self.sync_hotbar();
        self.start_playing();
    }

    pub fn start_playing(&mut self) {
        self.screen = Screen::Playing;
        self.grab(true);
        if self.spawned {
            self.banner = (self.biome.name().to_string(), self.time);
        }
    }

    // ------------------------------------------------------------ chunks
    fn stream_chunks(&mut self) {
        let (pcx, pcz) = chunk_of(self.player.pos.x.floor() as i32, self.player.pos.z.floor() as i32);
        let rd = self.cfg.render_distance;
        let limit = self.workers.threads * 3 + 2;

        let t0 = date::now();
        while let Ok(done) = self.workers.rx.try_recv() {
            match done {
                Done::Gen { cx, cz, blocks } => {
                    let net = self.world.saved.get(&(cx, cz)).cloned();
                    if let Some(s) = self.world.chunks.get_mut(&(cx, cz)) {
                        s.blocks = Some(net.unwrap_or_else(|| Arc::new(blocks)));
                        s.gen_pending = false;
                    }
                    if self.pending_edits.contains_key(&(cx, cz)) {
                        self.apply_pending((cx, cz));
                    }
                }
                Done::Mesh { cx, cz, version, mesh, light } => {
                    let Some(s) = self.world.chunks.get_mut(&(cx, cz)) else { continue };
                    if mesh.doors.is_empty() {
                        self.doors.cells.remove(&(cx, cz));
                    } else {
                        self.doors.cells.insert((cx, cz), mesh.doors.clone());
                    }
                    s.mesh_pending = false;
                    s.meshed_version = version;
                    s.light = Some(Arc::new(light));
                    let ctx = &mut *self.ctx;
                    let up = |v: &Vec<f32>, i: &Vec<u32>, ctx: &mut dyn RenderingBackend| {
                        if i.is_empty() {
                            None
                        } else {
                            let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(v));
                            let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(i));
                            Some((vb, ib, i.len() as i32))
                        }
                    };
                    let g = GpuMesh { opaque: up(&mesh.opaque_v, &mesh.opaque_i, ctx), water: up(&mesh.water_v, &mesh.water_i, ctx) };
                    if let Some(old) = self.meshes.insert((cx, cz), g) {
                        Self::free_mesh(ctx, old);
                    }
                }
            }
            if (date::now() - t0) * 1000.0 > 6.0 {
                break;
            }
        }

        let mut gen_inflight = self.world.chunks.values().filter(|s| s.gen_pending).count();
        let mut mesh_inflight = self.world.chunks.values().filter(|s| s.mesh_pending).count();

        let urgent: Vec<(i32, i32)> = self.world.chunks.iter().filter(|(_, s)| s.urgent).map(|(k, _)| *k).collect();
        for k in urgent {
            if self.try_mesh(k, true) {
                mesh_inflight += 1;
            }
        }

        let spiral = std::mem::take(&mut self.spiral);
        for &(dx, dz) in spiral.iter() {
            let d2 = dx * dx + dz * dz;
            if d2 > (rd + 1) * (rd + 1) {
                break;
            }
            let key = (pcx + dx, pcz + dz);
            if !self.world.chunks.contains_key(&key) {
                if gen_inflight >= limit {
                    continue;
                }
                let mut slot = world::ChunkSlot::new();
                if let Some(saved) = self.world.saved.get(&key) {
                    slot.blocks = Some(saved.clone());
                    slot.modified = true;
                } else {
                    slot.gen_pending = true;
                    self.workers.push(Job::Gen { cx: key.0, cz: key.1 }, false);
                    gen_inflight += 1;
                }
                self.world.chunks.insert(key, slot);
                continue;
            }
            if d2 <= rd * rd && mesh_inflight < limit && self.try_mesh(key, false) {
                mesh_inflight += 1;
            }
        }
        self.spiral = spiral;

        let far = (rd + 3) * (rd + 3);
        let remove: Vec<(i32, i32)> = self.world.chunks.keys().filter(|(x, z)| (x - pcx) * (x - pcx) + (z - pcz) * (z - pcz) > far).cloned().collect();
        for k in remove {
            self.world.chunks.remove(&k);
            self.doors.cells.remove(&k);
            if let Some(m) = self.meshes.remove(&k) {
                Self::free_mesh(&mut *self.ctx, m);
            }
        }
        let rdm = (rd + 1) * (rd + 1);
        let drop: Vec<(i32, i32)> = self.meshes.keys().filter(|(x, z)| (x - pcx) * (x - pcx) + (z - pcz) * (z - pcz) > rdm).cloned().collect();
        for k in drop {
            self.doors.cells.remove(&k);
            if let Some(m) = self.meshes.remove(&k) {
                Self::free_mesh(&mut *self.ctx, m);
            }
            if let Some(s) = self.world.chunks.get_mut(&k) {
                s.meshed_version = 0;
            }
        }
    }

    fn try_mesh(&mut self, key: (i32, i32), urgent: bool) -> bool {
        let Some(s) = self.world.chunks.get(&key) else { return false };
        if s.mesh_pending || s.blocks.is_none() || s.meshed_version == s.version {
            return false;
        }
        let mut arr: Vec<Arc<Vec<u8>>> = Vec::with_capacity(9);
        for dz in -1..=1 {
            for dx in -1..=1 {
                match self.world.chunks.get(&(key.0 + dx, key.1 + dz)).and_then(|c| c.blocks.clone()) {
                    Some(b) => arr.push(b),
                    None => return false,
                }
            }
        }
        let chunks: Box<[Arc<Vec<u8>>; 9]> = match arr.try_into() {
            Ok(a) => Box::new(a),
            Err(_) => return false,
        };
        let s = self.world.chunks.get_mut(&key).unwrap();
        s.mesh_pending = true;
        s.urgent = false;
        let version = s.version;
        self.workers.push(Job::Mesh { cx: key.0, cz: key.1, version, chunks }, urgent);
        true
    }

    fn free_mesh(ctx: &mut dyn RenderingBackend, m: GpuMesh) {
        for (vb, ib, _) in [m.opaque, m.water].into_iter().flatten() {
            ctx.delete_buffer(vb);
            ctx.delete_buffer(ib);
        }
    }

    // ------------------------------------------------------------ effects
    fn lin_color(&self, tile: u8) -> [f32; 3] {
        let c = atlas::tile_color(&self.avg, tile);
        [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2)]
    }

    pub fn spawn_puff(&mut self, pos: Vec3, vel: Vec3, c: [f32; 4]) {
        let life = 0.4 + self.rand() * 0.5;
        let size = 0.05 + self.rand() * 0.05;
        let mut pt = Particle::new(pos, vel, life, size, c);
        pt.gravity = 6.0;
        pt.collide = true;
        self.particles.push(pt);
    }

    pub fn spawn_break_particles(&mut self, p: [i32; 3], b: BlockId) {
        if !self.cfg.particles {
            return;
        }
        let d = def(b);
        let c1 = self.lin_color(d.tex[1]);
        let c0 = self.lin_color(d.tex[0]);
        for i in 0..30 {
            let c = if i % 3 == 0 { c0 } else { c1 };
            let k = 0.75 + self.rand() * 0.45;
            let pos = Vec3::new(p[0] as f32 + 0.1 + self.rand() * 0.8, p[1] as f32 + 0.1 + self.rand() * 0.8, p[2] as f32 + 0.1 + self.rand() * 0.8);
            let center = Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 0.5, p[2] as f32 + 0.5);
            let vel = (pos - center) * 5.0 + Vec3::new(0.0, 2.5 + self.rand() * 2.0, 0.0);
            let life = 0.5 + self.rand() * 0.7;
            let size = 0.06 + self.rand() * 0.07;
            let mut pt = Particle::new(pos, vel, life, size, [c[0] * k, c[1] * k, c[2] * k, 1.0]);
            pt.gravity = 18.0;
            pt.collide = true;
            pt.round = false;
            self.particles.push(pt);
        }
        if d.light > 0 {
            let lc = light_color(b);
            for _ in 0..18 {
                let pos = Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 0.5, p[2] as f32 + 0.5);
                let dir = Vec3::new(self.rand() - 0.5, self.rand() - 0.3, self.rand() - 0.5).normalize_or_zero();
                let life = 0.6 + self.rand() * 0.7;
                let v = dir * (2.0 + self.rand() * 3.0);
                let mut pt = Particle::new(pos, v, life, 0.08, [lc[0] * 3.0, lc[1] * 3.0, lc[2] * 3.0, 1.0]);
                pt.gravity = -1.0;
                pt.glow = true;
                self.particles.push(pt);
            }
        }
    }

    fn spawn_place_puff(&mut self, p: [i32; 3]) {
        if !self.cfg.particles {
            return;
        }
        for _ in 0..10 {
            let pos = Vec3::new(p[0] as f32 + self.rand(), p[1] as f32 + 0.02, p[2] as f32 + self.rand());
            let life = 0.4 + self.rand() * 0.3;
            let v = Vec3::new((self.rand() - 0.5) * 1.5, 0.6 + self.rand(), (self.rand() - 0.5) * 1.5);
            let mut pt = Particle::new(pos, v, life, 0.12, [0.8, 0.8, 0.8, 0.45]);
            pt.gravity = -0.5;
            self.particles.push(pt);
        }
    }

    /// scan nearby blocks for torches, lava etc. (particle emitters & sound)
    fn scan_emitters(&mut self) {
        self.emitters.clear();
        let p = self.player.eye();
        let (px, py, pz) = (p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
        let mut lava = 0;
        let mut water = 0;
        let r = 12;
        for y in (py - 8).max(1)..(py + 8).min(CH as i32 - 1) {
            for z in pz - r..=pz + r {
                for x in px - r..=px + r {
                    let b = self.world.block(x, y, z);
                    match b {
                        TORCH | GLOW_SHROOM | CRYSTAL_SHARD | LANTERN => {
                            if self.emitters.len() < 80 {
                                self.emitters.push((Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5), b));
                            }
                        }
                        b if is_wall_torch(b) => {
                            if self.emitters.len() < 80 {
                                // the flame sits where the tilted model's tip is, one torch height below
                                let tip = models::wall_torch_point(b, [0.5, 0.72, 0.5]);
                                self.emitters.push((Vec3::new(x as f32 + tip[0], y as f32 + tip[1] - 0.72, z as f32 + tip[2]), TORCH));
                            }
                        }
                        b if is_lava(b) => {
                            if self.world.block(x, y + 1, z) == AIR {
                                lava += 1;
                                if self.emitters.len() < 120 && (x + z * 3 + y) % 5 == 0 {
                                    self.emitters.push((Vec3::new(x as f32 + 0.5, y as f32 + 0.9, z as f32 + 0.5), LAVA));
                                }
                            }
                        }
                        b if is_water(b) => {
                            if self.world.block(x, y + 1, z) == AIR {
                                water += 1;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        self.lava_near = (lava as f32 / 8.0).min(1.0);
        self.near_water = (water as f32 / 60.0).min(1.0);
    }

    fn emitter_particles(&mut self, dt: f32) {
        if !self.cfg.particles {
            return;
        }
        let em = std::mem::take(&mut self.emitters);
        for &(p, b) in &em {
            match b {
                TORCH => {
                    if self.rand() < dt * 14.0 {
                        let pos = p + Vec3::new((self.rand() - 0.5) * 0.08, 0.72, (self.rand() - 0.5) * 0.08);
                        let mut f = Particle::new(pos, Vec3::new(0.0, 0.6 + self.rand() * 0.4, 0.0), 0.35 + self.rand() * 0.2, 0.06, [3.0, 1.4, 0.4, 1.0]);
                        f.glow = true;
                        self.particles.push(f);
                    }
                    if self.rand() < dt * 3.0 {
                        let pos = p + Vec3::new(0.0, 0.85, 0.0);
                        let s = Particle::new(pos, Vec3::new((self.rand() - 0.5) * 0.2, 0.7, (self.rand() - 0.5) * 0.2), 1.6, 0.07, [0.15, 0.15, 0.15, 0.35]);
                        self.particles.push(s);
                    }
                }
                LAVA => {
                    if self.rand() < dt * 0.8 {
                        let v = Vec3::new((self.rand() - 0.5) * 2.0, 3.0 + self.rand() * 3.0, (self.rand() - 0.5) * 2.0);
                        let mut f = Particle::new(p, v, 1.0 + self.rand() * 0.6, 0.06, [4.0, 1.2, 0.2, 1.0]);
                        f.glow = true;
                        f.gravity = 9.0;
                        self.particles.push(f);
                    }
                }
                GLOW_SHROOM | CRYSTAL_SHARD | LANTERN => {
                    if self.rand() < dt * 0.6 {
                        let lc = light_color(b);
                        let pos = p + Vec3::new((self.rand() - 0.5) * 0.6, 0.4 + self.rand() * 0.4, (self.rand() - 0.5) * 0.6);
                        let mut f = Particle::new(pos, Vec3::new(0.0, 0.25, 0.0), 2.5 + self.rand() * 2.0, 0.035, [lc[0] * 2.5, lc[1] * 2.5, lc[2] * 2.5, 1.0]);
                        f.glow = true;
                        f.blink = self.rand() * 6.0;
                        self.particles.push(f);
                    }
                }
                _ => {}
            }
        }
        self.emitters = em;
    }

    fn ambient_particles(&mut self, dt: f32, day: f32) {
        if !self.cfg.particles {
            return;
        }
        let night = 1.0 - day;
        let (rate, kind) = if self.in_oasis {
            (70.0, 7)
        } else if self.cave > 0.6 {
            (8.0, 4)
        } else {
            match self.biome {
                Biome::CrystalGlade => (45.0, 0),
                Biome::Tundra | Biome::Mountains if self.player.pos.y > 60.0 => (100.0, 1),
                Biome::Desert => (25.0, 2),
                Biome::Plains | Biome::Forest => (35.0 * night + 6.0 * day, 3),
                Biome::Volcanic => (70.0, 5),
                Biome::Deadlands => (22.0, 6),
                _ => (0.0, 0),
            }
        };
        self.ambient_acc += rate * dt;
        let center = self.player.eye();
        while self.ambient_acc >= 1.0 && self.particles.len() < 5000 {
            self.ambient_acc -= 1.0;
            let r = 18.0;
            let pos = center + Vec3::new((self.rand() - 0.5) * 2.0 * r, (self.rand() - 0.4) * 12.0, (self.rand() - 0.5) * 2.0 * r);
            if def(self.world.block(pos.x.floor() as i32, pos.y.floor() as i32, pos.z.floor() as i32)).opaque {
                continue;
            }
            let mut p;
            match kind {
                0 => {
                    let cyan = self.rand() < 0.6;
                    let v = Vec3::new((self.rand() - 0.5) * 0.3, 0.25 + self.rand() * 0.4, (self.rand() - 0.5) * 0.3);
                    let c = if cyan { [0.6, 2.4, 3.0, 1.0] } else { [1.8, 0.8, 3.0, 1.0] };
                    p = Particle::new(pos, v, 4.0 + self.rand() * 4.0, 0.04 + self.rand() * 0.04, c);
                    p.glow = true;
                    p.blink = self.rand() * 6.0;
                }
                1 => {
                    let mut q = pos;
                    q.y = center.y + 8.0 + self.rand() * 6.0;
                    p = Particle::new(q, Vec3::new(0.6, -1.6 - self.rand() * 0.8, 0.3), 6.0 + self.rand() * 3.0, 0.035 + self.rand() * 0.035, [1.0, 1.0, 1.0, 0.85]);
                    p.collide = true;
                }
                2 => {
                    p = Particle::new(pos, Vec3::new(2.5 + self.rand() * 2.0, (self.rand() - 0.5) * 0.3, 0.8), 3.0 + self.rand() * 3.0, 0.03, [0.9, 0.75, 0.45, 0.4]);
                }
                3 => {
                    if day > 0.5 {
                        // drifting pollen in daylight
                        p = Particle::new(pos, Vec3::new(0.3, (self.rand() - 0.5) * 0.15, 0.15), 5.0, 0.018, [1.0, 1.0, 0.8, 0.6]);
                    } else {
                        let v = Vec3::new((self.rand() - 0.5) * 0.8, (self.rand() - 0.5) * 0.4, (self.rand() - 0.5) * 0.8);
                        p = Particle::new(pos, v, 3.0 + self.rand() * 4.0, 0.035, [1.8, 3.0, 0.5, 1.0]);
                        p.glow = true;
                        p.blink = self.rand() * 6.0 + 100.0;
                    }
                }
                5 => {
                    if self.rand() < 0.16 {
                        // glowing embers carried up by the heat
                        let v = Vec3::new((self.rand() - 0.5) * 0.6, 0.6 + self.rand() * 1.2, (self.rand() - 0.5) * 0.6);
                        p = Particle::new(pos - Vec3::new(0.0, 6.0, 0.0), v, 3.0 + self.rand() * 3.0, 0.03 + self.rand() * 0.02, [3.0, 1.1, 0.25, 1.0]);
                        p.glow = true;
                        p.blink = self.rand() * 6.0;
                    } else {
                        // grey ash drifting down
                        let mut q = pos;
                        q.y = center.y + 6.0 + self.rand() * 8.0;
                        let g = 0.42 + self.rand() * 0.2;
                        p = Particle::new(q, Vec3::new(0.4 + self.rand() * 0.3, -0.5 - self.rand() * 0.4, 0.2), 9.0 + self.rand() * 4.0, 0.03 + self.rand() * 0.03, [g, g * 0.97, g * 0.95, 0.75]);
                        p.collide = true;
                    }
                }
                7 => {
                    // glowing spores of every colour drifting in the oasis
                    let cols = [[3.0, 0.8, 2.4, 1.0], [0.6, 2.6, 3.0, 1.0], [3.0, 2.2, 0.6, 1.0], [1.6, 3.0, 1.2, 1.0]];
                    let c = cols[(self.rand() * 4.0) as usize % 4];
                    let v = Vec3::new((self.rand() - 0.5) * 0.4, 0.1 + self.rand() * 0.25, (self.rand() - 0.5) * 0.4);
                    p = Particle::new(pos, v, 5.0 + self.rand() * 5.0, 0.03 + self.rand() * 0.035, c);
                    p.glow = true;
                    p.blink = self.rand() * 6.0;
                }
                6 => {
                    // dry dust blown along the ground
                    let g = 0.55 + self.rand() * 0.15;
                    p = Particle::new(pos, Vec3::new(1.6 + self.rand() * 1.4, (self.rand() - 0.5) * 0.2, 0.6), 4.0 + self.rand() * 3.0, 0.025, [g, g * 0.95, g * 0.85, 0.35]);
                }
                _ => {
                    let v = Vec3::new((self.rand() - 0.5) * 0.2, (self.rand() - 0.5) * 0.1, (self.rand() - 0.5) * 0.2);
                    p = Particle::new(pos, v, 4.0 + self.rand() * 4.0, 0.02, [0.7, 0.7, 0.65, 0.35]);
                }
            }
            self.particles.push(p);
        }
    }

    fn update_particles(&mut self, dt: f32) {
        let w = &self.world;
        let t = self.time as f32;
        let mut splashes: Vec<Vec3> = Vec::new();
        self.particles.retain_mut(|p| {
            p.life -= dt;
            if p.life <= 0.0 {
                return false;
            }
            if p.streak {
                let np = p.pos + p.vel * dt;
                let b = w.block(np.x.floor() as i32, np.y.floor() as i32, np.z.floor() as i32);
                if def(b).solid || liquid(b).is_some() {
                    if splashes.len() < 60 {
                        splashes.push(Vec3::new(np.x, np.y.floor() + 1.02, np.z));
                    }
                    return false;
                }
                p.pos = np;
                return true;
            }
            p.vel.y -= p.gravity * dt;
            if p.smoke > 0 {
                // rising smoke slows down, spreads and drifts with the wind
                let k = (-dt * 0.35).exp();
                p.vel.x = p.vel.x * k + 0.55 * (1.0 - k);
                p.vel.z = p.vel.z * k + 0.15 * (1.0 - k);
                p.vel.y = p.vel.y * (-dt * 0.12).exp();
                let s = p.smoke as f32;
                p.vel.x += (t * 0.7 + s).sin() * dt * 0.25;
                p.vel.z += (t * 0.6 + s * 1.3).cos() * dt * 0.25;
            }
            if p.blink > 0.0 && p.glow {
                p.vel.x += (t * 1.3 + p.blink).sin() * dt * 0.5;
                p.vel.z += (t * 1.1 + p.blink * 1.7).cos() * dt * 0.5;
            }
            let np = p.pos + p.vel * dt;
            if p.collide && def(w.block(np.x.floor() as i32, np.y.floor() as i32, np.z.floor() as i32)).solid {
                if p.gravity > 0.0 {
                    p.vel = Vec3::new(p.vel.x * 0.3, 0.0, p.vel.z * 0.3);
                } else {
                    p.life = p.life.min(0.3);
                    p.vel = Vec3::ZERO;
                }
            } else {
                p.pos = np;
            }
            true
        });
        for sp in splashes {
            if self.particles.len() > 7000 {
                break;
            }
            let a = (sp.x * 12.9898 + sp.z * 78.233).sin() * 43758.5;
            let v = Vec3::new(a.fract() - 0.5, 1.2, (a * 1.7).fract() - 0.5);
            let mut q = Particle::new(sp, v, 0.18, 0.03, [0.75, 0.8, 0.9, 0.5]);
            q.gravity = 12.0;
            self.particles.push(q);
        }
    }

    fn act(&mut self, place: bool) {
        if place && self.held_item() == survival::FISHING_ROD {
            if self.gear.rmb_fresh {
                self.fish_use();
            }
            return;
        }
        if self.ent_interact(place) {
            return;
        }
        if place && self.held_item() == survival::FLINT_AND_STEEL {
            if self.gear.rmb_fresh {
                self.strike_flint();
            }
            return;
        }
        if place && self.held_item() == survival::BOAT {
            if self.gear.rmb_fresh {
                self.place_boat();
            }
            return;
        }
        if place {
            if let Some(hit) = self.target {
                if hit.block == GRAVE {
                    if self.gear.rmb_fresh {
                        self.open_grave(hit.pos);
                    }
                    return;
                }
            }
        }
        if place && combat::hold_item(self.held_item()) && self.target.map(|h| !is_container(h.block) && !is_door(h.block)).unwrap_or(true) {
            return;
        }
        if place {
            if let Some(hit) = self.target {
                let held = self.held_item();
                if self.farm_use(hit.pos, hit.normal, held) {
                    self.swing = 1.0;
                    return;
                }
            }
        }
        if place && self.survival {
            // eat
            let held = self.held_item();
            if survival::food(held) > 0.0 && self.vit.health < survival::MAX_HEALTH {
                self.vit.health = (self.vit.health + survival::food(held)).min(survival::MAX_HEALTH);
                self.inv.consume(self.slot);
                self.sync_hotbar();
                self.swing = 1.0;
                self.audio.play(Sfx::Pop, 0.8);
                self.say(&format!("Ate {}", survival::name(held)));
                return;
            }
        }
        let Some(hit) = self.target.take() else { return };
        if place && is_container(hit.block) && !self.keys.contains(&KeyCode::LeftShift) {
            self.open_chest(hit.pos);
            self.swing = 0.6;
            return;
        }
        if place && matches!(hit.block, BED_HEAD | BED_FOOT) && !self.keys.contains(&KeyCode::LeftShift) {
            self.target = Some(hit);
            if self.try_sleep() {
                return;
            }
        }
        if place && is_door(hit.block) && !self.keys.contains(&KeyCode::LeftShift) {
            self.toggle_door(hit.pos, None);
            self.swing = 0.6;
            return;
        }
        self.swing = 1.0;
        if !place {
            if !self.survival {
                self.break_block(hit.pos, false);
            }
            return;
        }
        let id = self.hotbar[self.slot];
        if id == AIR {
            return;
        }
        // plants and grass get replaced, everything else (furniture too) is built against
        let mut p = [hit.pos[0] + hit.normal[0], hit.pos[1] + hit.normal[1], hit.pos[2] + hit.normal[2]];
        if replaceable(hit.block) {
            p = hit.pos;
        }
        let cur = self.world.block(p[0], p[1], p[2]);
        if cur != AIR && liquid(cur).is_none() && !replaceable(cur) {
            return;
        }
        if def(id).solid && self.player.intersects_block(p) {
            return;
        }
        if is_decor(id) && !is_structure(id) {
            let below_solid = def(self.world.block(p[0], p[1] - 1, p[2])).solid;
            let any_solid = below_solid
                || [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)].iter().any(|(dx, dy, dz)| def(self.world.block(p[0] + dx, p[1] + dy, p[2] + dz)).solid);
            let ok = if id == TORCH || id == STALACTITE || id == GLOW_VINES { any_solid } else { below_solid };
            if !ok {
                return;
            }
        }
        // a door takes two cells and faces the player
        let mut id = id;
        // a torch put on the side of a block leans out from that wall
        if id == TORCH && hit.normal[1] == 0 && !replaceable(hit.block) && def(hit.block).solid {
            id = wall_torch_for([-hit.normal[0], 0, -hit.normal[2]]);
        } else if id == TORCH && !def(self.world.block(p[0], p[1] - 1, p[2])).solid {
            // nothing below: hang it on whichever wall there is
            if let Some(d) = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]].into_iter().find(|d| def(self.world.block(p[0] + d[0], p[1], p[2] + d[2])).solid) {
                id = wall_torch_for(d);
            }
        }
        // roofs slope down towards the player; ridges run across the view
        if is_roof(id) {
            let (mat, shape) = roof_info(id);
            let dir = self.player.look_dir();
            id = if shape < 4 { roof_id(mat, doors::facing_for(dir)) } else { roof_id(mat, if dir.z.abs() > dir.x.abs() { 4 } else { 5 }) };
        }
        if is_stairs(id) || is_wall(id) {
            let dir = self.player.look_dir();
            id = rotated_variant(id, doors::facing_for(dir), dir.z.abs() > dir.x.abs());
        }
        let above = [p[0], p[1] + 1, p[2]];
        if is_door(id) {
            let ac = self.world.block(above[0], above[1], above[2]);
            if (ac != AIR && !replaceable(ac)) || !def(self.world.block(p[0], p[1] - 1, p[2])).solid {
                self.say("Not enough room for a door");
                return;
            }
            id = door_id(doors::facing_at(&self.world, p, self.player.look_dir()), false, false);
        }
        // a bed takes two cells: the head and the foot at +X
        let foot = [p[0] + 1, p[1], p[2]];
        if id == BED_HEAD {
            let fc = self.world.block(foot[0], foot[1], foot[2]);
            if (fc != AIR && !replaceable(fc)) || self.player.intersects_block(foot) || !def(self.world.block(foot[0], foot[1] - 1, foot[2])).solid {
                self.say("Not enough room for a bed");
                return;
            }
        }
        if self.world.set(p[0], p[1], p[2], id) {
            self.mp_local_set(p, id);
            if (id == CHEST || id == FURNACE) && self.mp_role() != Some(mp::Role::Client) {
                self.chests.map.insert(p, chests::empty());
            }
            if is_door(id) {
                let top = door_id(door_info(id).0, false, true);
                if self.world.set(above[0], above[1], above[2], top) {
                    self.mp_local_set(above, top);
                }
            }
            if id == BED_HEAD && self.world.set(foot[0], foot[1], foot[2], BED_FOOT) {
                self.mp_local_set(foot, BED_FOOT);
                if self.survival {
                    self.spawn_pt = Some(Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 0.6, p[2] as f32 + 1.5));
                    self.say("Spawn point set");
                }
            }
            self.fluids.notify(&self.world, p);
            self.place_anim = 1.0;
            self.spawn_place_puff(p);
            self.audio.play(Sfx::Place(material(id)), 0.9);
            if self.survival {
                self.inv.consume(self.slot);
                self.sync_hotbar();
            }
        }
    }

    /// remove a block (and whatever depends on it); in survival it drops its items
    fn break_block(&mut self, pos: [i32; 3], drops: bool) {
        let block = self.world.block(pos[0], pos[1], pos[2]);
        if block == AIR || block == BEDROCK || liquid(block).is_some() {
            return;
        }
        let held = self.held_item();
        let mut gone: Vec<([i32; 3], BlockId)> = vec![(pos, block)];
        // the other half of a bed
        if block == BED_HEAD && self.world.block(pos[0] + 1, pos[1], pos[2]) == BED_FOOT {
            gone.push(([pos[0] + 1, pos[1], pos[2]], BED_FOOT));
        }
        if block == BED_FOOT && self.world.block(pos[0] - 1, pos[1], pos[2]) == BED_HEAD {
            gone.push(([pos[0] - 1, pos[1], pos[2]], BED_HEAD));
        }
        if is_door(block) {
            let other = if door_info(block).2 { [pos[0], pos[1] - 1, pos[2]] } else { [pos[0], pos[1] + 1, pos[2]] };
            let ob = self.world.block(other[0], other[1], other[2]);
            if is_door(ob) {
                gone.push((other, ob));
            }
        }
        // plants standing on it, things hanging below it
        let above = self.world.block(pos[0], pos[1] + 1, pos[2]);
        if is_decor(above) && !is_structure(above) && above != STALACTITE && above != GLOW_VINES && above != TORCH && !is_wall_torch(above) && !(is_door(block) && is_door(above)) {
            gone.push(([pos[0], pos[1] + 1, pos[2]], above));
            if is_door(above) && is_door(self.world.block(pos[0], pos[1] + 2, pos[2])) {
                gone.push(([pos[0], pos[1] + 2, pos[2]], self.world.block(pos[0], pos[1] + 2, pos[2])));
            }
        }
        // a standing torch falls with the block it stands on (old torches leaning on a wall stay)
        if above == TORCH {
            let q = [pos[0], pos[1] + 1, pos[2]];
            if ![[1, 0], [-1, 0], [0, 1], [0, -1]].iter().any(|d| def(self.world.block(q[0] + d[0], q[1], q[2] + d[1])).solid) {
                gone.push((q, TORCH));
            }
        }
        // wall torches fall off with their wall
        for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
            let q = [pos[0] - d[0], pos[1], pos[2] - d[2]];
            let nb = self.world.block(q[0], q[1], q[2]);
            if is_wall_torch(nb) && wall_torch_dir(nb) == d {
                gone.push((q, nb));
            }
        }
        let below = self.world.block(pos[0], pos[1] - 1, pos[2]);
        if below == STALACTITE || below == GLOW_VINES {
            gone.push(([pos[0], pos[1] - 1, pos[2]], below));
        }
        if std::env::var("AETHER_MINE").is_ok() {
            eprintln!("MINE break {:?} block {} held {} drops {}", pos, block, held, drops);
        }
        if is_container(block) {
            self.chest_broken(pos);
        }
        let mut first = true;
        let mut bed_dropped = false;
        for (p, b) in gone {
            if !self.world.set(p[0], p[1], p[2], AIR) {
                continue;
            }
            self.mp_local_set(p, AIR);
            if first {
                self.spawn_break_particles(p, b);
                self.audio.play(Sfx::Break(material(b)), 0.9);
                first = false;
            }
            self.fluids.notify(&self.world, p);
            if drops {
                let is_bed = b == BED_HEAD || b == BED_FOOT || is_door(b);
                if is_bed && bed_dropped {
                    continue;
                }
                bed_dropped |= is_bed;
                let r = self.rand();
                let src = if is_door(b) { DOOR } else if is_bed { BED_HEAD } else { b };
                for (item, n) in survival::drops(src, held, r) {
                    self.spawn_drop(item, n, Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 0.4, p[2] as f32 + 0.5));
                }
            }
        }
    }

    /// survival: hold the button to dig the targeted block
    fn mine_tick(&mut self, dt: f32) {
        let Some(hit) = self.target else {
            self.mine = None;
            return;
        };
        let held = self.held_item();
        let bt = survival::break_time(hit.block, held);
        if !bt.is_finite() {
            self.mine = None;
            return;
        }
        let mut prog = match self.mine {
            Some((p, k)) if p == hit.pos => k,
            _ => 0.0,
        };
        prog += dt / bt.max(0.05);
        if self.swing <= 0.05 {
            self.swing = 1.0;
        }
        self.mine_fx_t -= dt;
        if self.mine_fx_t <= 0.0 {
            self.mine_fx_t = 0.22;
            self.audio.play(Sfx::Place(material(hit.block)), 0.35);
            let c = Vec3::new(hit.pos[0] as f32 + 0.5, hit.pos[1] as f32 + 0.5, hit.pos[2] as f32 + 0.5);
            let n = Vec3::new(hit.normal[0] as f32, hit.normal[1] as f32, hit.normal[2] as f32);
            let col = self.lin_color(def(hit.block).tex[1]);
            let col = [col[0], col[1], col[2], 1.0];
            for _ in 0..3 {
                let j = Vec3::new(self.rand() - 0.5, self.rand() - 0.5, self.rand() - 0.5) * 0.7;
                let pos = c + n * 0.52 + j * (Vec3::ONE - n.abs());
                let vel = n * (1.0 + self.rand() * 1.5) + Vec3::new(0.0, 1.5, 0.0);
                if self.cfg.particles {
                    self.spawn_puff(pos, vel, col);
                }
            }
        }
        if prog >= 1.0 {
            self.break_block(hit.pos, true);
            let (tk, _) = survival::tool(held);
            if tk != survival::Tool::None && self.inv.wear(self.slot) {
                self.audio.play(Sfx::Break(Mat::Wood), 1.0);
                self.say(&format!("Your {} broke!", survival::name(held)));
            }
            self.sync_hotbar();
            self.mine = None;
            self.act_cd = 0.18;
        } else {
            self.mine = Some((hit.pos, prog));
        }
    }

    fn update_weather(&mut self, dt: f32) {
        self.weather_t -= dt;
        if let Ok(v) = std::env::var("AETHER_RAIN") {
            self.rain_target = v.parse().unwrap_or(1.0);
            self.storm = true;
            self.rain = self.rain_target;
            self.weather_t = 1e9;
        }
        if self.weather_t <= 0.0 {
            if self.rain_target > 0.0 {
                self.rain_target = 0.0;
                self.weather_t = 420.0 + self.rand() * 600.0;
            } else {
                self.rain_target = 0.6 + self.rand() * 0.4;
                self.storm = self.rand() < 0.35;
                self.weather_t = 180.0 + self.rand() * 360.0;
            }
        }
        self.rain += (self.rain_target - self.rain) * (1.0 - (-dt / 14.0).exp());
        let biome_k = match self.biome {
            Biome::Desert => 0.0,
            _ => 1.0,
        };
        let target_local = self.rain * biome_k;
        self.rain_local += (target_local - self.rain_local) * (1.0 - (-dt / 3.0).exp());

        // how much open sky is around the player's head (0 = indoors)
        let e = self.player.eye();
        let mut open = 0.0;
        for (dx, dz) in [(0, 0), (2, 0), (-2, 0), (0, 2), (0, -2)] {
            let (sk, _) = self.world.light(e.x.floor() as i32 + dx, e.y.floor() as i32, e.z.floor() as i32 + dz);
            if sk >= 0.99 {
                open += if dx == 0 && dz == 0 { 0.4 } else { 0.15 };
            }
        }
        self.exposure += (open - self.exposure) * (1.0 - (-dt * 3.0).exp());

        // lightning
        self.flash *= (-dt * 7.0).exp();
        if self.storm && self.rain > 0.6 && !self.in_menu() {
            self.thunder_t -= dt;
            if self.thunder_t <= 0.0 {
                self.thunder_t = 7.0 + self.rand() * 22.0;
                let dist = self.rand();
                self.flash = 1.0 - dist * 0.6;
                self.thunder_pending = Some((0.2 + dist * 3.0, 1.0 - dist * 0.5));
            }
        }
        if let Some((t, v)) = self.thunder_pending {
            let t = t - dt;
            if t <= 0.0 {
                self.thunder_pending = None;
                let muffle = 0.5 + 0.5 * self.exposure.min(1.0);
                self.audio.play(Sfx::Thunder, v * muffle * (1.0 - self.cave * 0.8));
            } else {
                self.thunder_pending = Some((t, v));
            }
        }

        // rain drops around the player (only where they can fall from the open sky)
        if self.cfg.particles && self.rain_local > 0.02 && self.spawned {
            let cold = matches!(self.biome, Biome::Tundra | Biome::SnowyPeaks | Biome::Taiga | Biome::SantaLand) || self.player.pos.y > 175.0;
            let n = self.rain_local * if cold { 120.0 } else { 1000.0 } * dt;
            let mut k = n.floor() as i32 + (self.rand() < n.fract()) as i32;
            let c = self.player.eye();
            while k > 0 && self.particles.len() < 7000 {
                k -= 1;
                let pos = c + Vec3::new((self.rand() - 0.5) * 30.0, 4.0 + self.rand() * 12.0, (self.rand() - 0.5) * 30.0);
                let (sk, _) = self.world.light(pos.x.floor() as i32, pos.y.floor() as i32, pos.z.floor() as i32);
                if sk < 0.99 {
                    continue;
                }
                if cold {
                    let mut p = Particle::new(pos, Vec3::new(0.8, -2.2 - self.rand(), 0.4), 8.0, 0.04, [1.0, 1.0, 1.0, 0.9]);
                    p.collide = true;
                    self.particles.push(p);
                } else {
                    let mut p = Particle::new(pos, Vec3::new(1.6, -26.0 - self.rand() * 4.0, 0.7), 1.2, 0.016, [0.62, 0.68, 0.78, 0.5]);
                    p.streak = true;
                    p.round = false;
                    self.particles.push(p);
                }
            }
        }
    }

    /// the item in the selected hotbar slot
    /// change a block here and tell the host about it (multiplayer client)
    pub fn set_block_net(&mut self, x: i32, y: i32, z: i32, id: BlockId) {
        if self.world.set(x, y, z, id) {
            self.mp_local_set([x, y, z], id);
            self.fluids.notify(&self.world, [x, y, z]);
            self.fire.notify(&self.world, [x, y, z]);
        }
    }

    /// the held tool was used once (wears it down in survival)
    pub fn tool_used(&mut self) {
        if !self.survival {
            return;
        }
        let held = self.held_item();
        if survival::tool(held).0 != survival::Tool::None && self.inv.wear(self.slot) {
            self.audio.play(Sfx::Break(Mat::Wood), 1.0);
            self.say(&format!("Your {} broke!", survival::name(held)));
        }
        self.sync_hotbar();
    }

    /// sleep through the night in a bed (singleplayer / host)
    pub fn try_sleep_pub(&mut self) -> bool {
        self.try_sleep()
    }

    fn try_sleep(&mut self) -> bool {
        if !entities::is_night(self.tod) {
            self.say("You can only sleep at night");
            return true;
        }
        if self.survival && self.ents.monsters_near(self.player.pos, 10.0) > 0 {
            self.say("You can't sleep now, there are monsters nearby");
            return true;
        }
        if self.sleep.is_some() {
            return true;
        }
        // lie down on the bed: the night fades away while you snore
        let Some(hit) = self.target else { return false };
        // the two halves of the bed: head (pillow) and foot
        let p = hit.pos;
        let want = if hit.block == BED_HEAD { BED_FOOT } else { BED_HEAD };
        let other = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().map(|(dx, dz)| [p[0] + dx, p[1], p[2] + dz]).find(|q| self.world.block(q[0], q[1], q[2]) == want).unwrap_or([p[0] + 1, p[1], p[2]]);
        let (head, foot) = if hit.block == BED_HEAD { (p, other) } else { (other, p) };
        let hc = Vec3::new(head[0] as f32 + 0.5, head[1] as f32 + 0.6, head[2] as f32 + 0.5);
        let to_foot = Vec3::new((foot[0] - head[0]) as f32, 0.0, (foot[2] - head[2]) as f32).normalize_or(Vec3::X);
        // lying on the mattress: feet towards the foot end, head on the pillow
        let feet = hc + to_foot * 1.3;
        self.sleep_bed = Some((hc, (-to_foot.x).atan2(-to_foot.z)));
        self.sleep = Some((0.0, feet, 0.6));
        // look along the bed, a little up towards the ceiling
        self.player.yaw = to_foot.x.atan2(-to_foot.z);
        self.player.pitch = 0.45;
        self.player.vel = Vec3::ZERO;
        self.say("Sleeping... (Shift to get up)");
        true
    }

    /// in bed: hold still, snore, and wake up in the morning
    fn sleep_tick(&mut self, dt: f32) {
        let Some((t, at, snore)) = self.sleep else {
            self.sleep_bed = None;
            return;
        };
        // test hook: AETHER_SLEEP keeps you in bed, barely asleep, for screenshots
        let t = if std::env::var("AETHER_SLEEP").is_ok() { 0.2 } else { t + dt };
        let mut snore = snore - dt;
        self.player.pos = at;
        self.player.vel = Vec3::ZERO;
        if snore <= 0.0 {
            snore = 2.9 + self.rand() * 0.4;
            self.audio.play(audio::Sfx::Snore(0), 0.55);
        }
        // a monster comes close or you get up
        let woken = self.survival && self.ents.monsters_near(self.player.pos, 8.0) > 0;
        if self.keys.contains(&KeyCode::LeftShift) || woken || self.vit.dead {
            self.sleep = None;
            self.player.pos = at + Vec3::new(0.0, 0.1, 0.0);
            self.say(if woken { "A monster woke you up!" } else { "You got out of bed" });
            return;
        }
        if t >= SLEEP_TIME {
            self.sleep = None;
            self.player.pos = at + Vec3::new(0.0, 0.1, 0.0);
            match self.mp_role() {
                // the host decides the time: ask it to pass the night
                Some(mp::Role::Client) => self.fx_send(combat::fx::SLEEP, at, Vec3::ZERO, ""),
                _ => self.pass_night(None),
            }
            self.vit.health = (self.vit.health + 6.0).min(survival::MAX_HEALTH);
            self.achieve(quests::ach::SLEEP);
            return;
        }
        self.sleep = Some((t, at, snore));
    }

    /// caves come alive: the oasis fills with fish and frogs, dark caves make eerie sounds
    fn underground_tick(&mut self, dt: f32) {
        if !self.spawned {
            return;
        }
        self.oasis_t -= dt;
        if self.oasis_t <= 0.0 {
            self.oasis_t = 1.0;
            let p = self.player.pos;
            let (x, y, z) = (p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
            let near = self.tgen.oases_near(x, z, 8);
            let inside = near.iter().find(|o| self.tgen.oasis_shape(o, x, y, z) < 1.08).copied();
            self.in_oasis = inside.is_some();
            // life in the lake and on the shore (the host or single player keeps it)
            if let (Some(o), false) = (inside, self.mp_role() == Some(mp::Role::Client)) {
                let lake = terrain::Generator::oasis_lake(&o);
                let near = |sp: character::Species, st: &Stage| st.ents.list.iter().filter(|e| e.kind == entities::Kind::Animal(sp) && (e.pos - p).length() < 40.0).count();
                for (sp, want) in [(character::Species::Fish, 10usize), (character::Species::Frog, 4), (character::Species::Butterfly, 5)] {
                    if near(sp, self) >= want {
                        continue;
                    }
                    for _ in 0..12 {
                        let a = self.rand() * std::f32::consts::TAU;
                        let d = self.rand() * o.rx * 0.8;
                        let (sx, sz) = (o.x + (a.cos() * d) as i32, o.z + (a.sin() * d) as i32);
                        if !self.world.is_loaded(sx, sz) {
                            continue;
                        }
                        let spot = match sp {
                            character::Species::Fish => {
                                let yy = lake - 1 - (self.rand() * 3.0) as i32;
                                if is_water(self.world.block(sx, yy, sz)) && is_water(self.world.block(sx, yy + 1, sz)) { Some(Vec3::new(sx as f32 + 0.5, yy as f32 + 0.3, sz as f32 + 0.5)) } else { None }
                            }
                            _ => (lake + 1..o.y + 4).find(|&yy| !def(self.world.block(sx, yy, sz)).solid && def(self.world.block(sx, yy - 1, sz)).solid && liquid(self.world.block(sx, yy, sz)).is_none()).map(|yy| Vec3::new(sx as f32 + 0.5, yy as f32 + if sp == character::Species::Butterfly { 1.5 } else { 0.0 }, sz as f32 + 0.5)),
                        };
                        if let Some(at) = spot {
                            let v = (self.rand() * 4.0) as u8;
                            let yaw = self.rand() * 6.28;
                            self.ents.spawn_free(entities::Kind::Animal(sp), v, at, yaw);
                            break;
                        }
                    }
                }
            }
        }
        // the oasis hums softly; the dark caves groan, rumble and drip far away
        if self.cave > 0.7 && !self.in_oasis && self.screen == Screen::Playing {
            self.cave_sfx_t -= dt;
            if self.cave_sfx_t <= 0.0 {
                self.cave_sfx_t = 18.0 + self.rand() * 40.0;
                let v = (self.rand() * 3.0) as u8 % 3;
                let deep = ((64.0 - self.player.pos.y) / 40.0).clamp(0.3, 1.0);
                self.audio.play_variant(audio::Sfx::Cave, v, 0.5 * deep);
            }
        }
    }

    /// morning comes (host / single player); `who` slept, if it was another player
    pub fn pass_night(&mut self, who: Option<String>) {
        if !entities::is_night(self.tod) {
            return;
        }
        self.tod = 0.02;
        let msg = match &who {
            Some(n) => format!("{} slept through the night. Good morning!", n),
            None => {
                self.say("Good morning!");
                format!("{} slept through the night. Good morning!", self.session.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| "The host".into()))
            }
        };
        if who.is_some() {
            self.chat_add(msg.clone(), [1.0, 0.95, 0.6, 1.0]);
        }
        if let Some(m) = &self.mp {
            let mut w = net::W::new();
            w.u32(0).u8(net::M_CHAT).str("").str(&msg);
            m.conn.send(w.b);
        }
    }

    /// no body to show (not spawned yet, or dead)
    fn player_hidden(&self) -> bool {
        !self.spawned || self.screen == Screen::Dead
    }

    pub fn held_item(&self) -> survival::Item {
        if self.survival {
            self.inv.slots[self.slot].map(|s| s.item).unwrap_or(0)
        } else {
            match self.hot_items[self.slot] {
                0 => self.hotbar[self.slot] as survival::Item,
                it => it,
            }
        }
    }

    /// mirror the survival hotbar into the plain block hotbar the renderer uses
    pub fn sync_hotbar(&mut self) {
        if !self.survival {
            return;
        }
        for i in 0..9 {
            self.hotbar[i] = match self.inv.slots[i] {
                Some(s) if survival::is_block(s.item) => s.item as BlockId,
                _ => AIR,
            };
        }
    }

    /// Q: throw what you hold (one, or the whole stack with Ctrl) - blocks, tools, food, anything
    fn drop_item(&mut self, whole: bool) {
        let (item, count, dur) = if self.survival {
            let Some(s) = self.inv.slots[self.slot] else { return };
            let n = if whole { s.count } else { 1 };
            for _ in 0..n {
                self.inv.consume(self.slot);
            }
            (s.item, n, s.dur)
        } else {
            let it = self.held_item();
            if it == 0 {
                return;
            }
            if self.hot_items[self.slot] != 0 {
                self.hot_items[self.slot] = 0;
            } else {
                self.hotbar[self.slot] = AIR;
            }
            (it, 1, survival::max_durability(it))
        };
        self.sync_hotbar();
        let dir = self.player.look_dir();
        let pos = self.player.eye() + dir * 0.4 - Vec3::new(0.0, 0.3, 0.0);
        let vel = dir * 7.5 + Vec3::new(0.0, 2.5, 0.0) + self.player.vel * 0.5;
        let spin = self.rand() * 6.0;
        // thrown things can't be picked up again for 2 seconds (age starts below zero)
        self.items.push(ItemEnt { id: item, count, dur, pos, vel, age: -0.8, spin, thrown: true });
        self.swing = 1.0;
        self.audio.play(Sfx::Whoosh, 0.35);
        self.say("Dropped");
    }

    /// throw an item stack into the world at a block position (block drops)
    pub fn spawn_drop(&mut self, item: survival::Item, count: u16, at: Vec3) {
        if item == 0 || count == 0 {
            return;
        }
        let vel = Vec3::new(self.rand() * 3.0 - 1.5, 3.0 + self.rand() * 1.5, self.rand() * 3.0 - 1.5);
        let spin = self.rand() * 6.0;
        let dur = survival::max_durability(item);
        self.items.push(ItemEnt { id: item, count, dur, pos: at, vel, age: 0.6, spin, thrown: false });
    }

    fn update_items(&mut self, dt: f32) {
        let feet = self.player.pos + Vec3::new(0.0, 0.6, 0.0);
        let mut picked: Vec<usize> = Vec::new();
        let dead = self.vit.dead;
        // merge identical stacks lying next to each other
        if self.items.len() > 1 && (self.time * 4.0) as u64 % 4 == 0 {
            let n = self.items.len();
            for i in 0..n {
                for j in (i + 1)..n {
                    let (a, b) = (&self.items[i], &self.items[j]);
                    if a.count > 0 && b.count > 0 && a.id == b.id && survival::stack_max(a.id) > 1 && a.count + b.count <= 64 && (a.pos - b.pos).length_squared() < 0.8 {
                        let c = self.items[j].count;
                        self.items[i].count += c;
                        self.items[j].count = 0;
                    }
                }
            }
            self.items.retain(|it| it.count > 0);
        }
        for (i, it) in self.items.iter_mut().enumerate() {
            it.age += dt;
            it.spin += dt * 1.6;
            let to = feet - it.pos;
            let d = to.length();
            let room = if self.survival {
                self.inv.slots.iter().any(|s| s.is_none() || s.map(|s| s.item == it.id && s.count < survival::stack_max(it.id)).unwrap_or(false))
            } else {
                (0..9).any(|k| self.hotbar[k] == AIR && self.hot_items[k] == 0)
            };
            if it.age > 1.2 && room && !dead && d < if it.thrown { 1.0 } else { 2.6 } {
                // magnet toward the player
                it.vel = it.vel * 0.85 + to.normalize_or_zero() * 9.0 * 0.15;
                if d < 0.7 {
                    picked.push(i);
                    continue;
                }
            } else {
                it.vel.y -= 22.0 * dt;
                it.vel.x *= (-2.0 * dt).exp();
                it.vel.z *= (-2.0 * dt).exp();
                if liquid(self.world.block(it.pos.x.floor() as i32, it.pos.y.floor() as i32, it.pos.z.floor() as i32)).is_some() {
                    it.vel.y = it.vel.y.max(-1.0) + 20.0 * dt; // floats
                }
            }
            let mut np = it.pos + it.vel * dt;
            let solid = |p: Vec3| def(self.world.block(p.x.floor() as i32, (p.y - 0.12).floor() as i32, p.z.floor() as i32)).solid;
            if solid(Vec3::new(np.x, it.pos.y, it.pos.z)) {
                np.x = it.pos.x;
                it.vel.x *= -0.3;
            }
            if solid(Vec3::new(np.x, it.pos.y, np.z)) {
                np.z = it.pos.z;
                it.vel.z *= -0.3;
            }
            if solid(np) {
                np.y = (np.y - 0.12).floor() + 1.12;
                if it.vel.y < 0.0 {
                    it.vel.y = 0.0;
                }
                it.vel.x *= (-6.0 * dt).exp();
                it.vel.z *= (-6.0 * dt).exp();
            }
            it.pos = np;
        }
        for &i in picked.iter().rev() {
            let it = self.items.remove(i);
            if self.survival {
                let first_free = self.inv.slots.iter().position(|s| s.is_none());
                let left = self.inv.add(it.id, it.count);
                // keep a used tool's wear
                if survival::stack_max(it.id) == 1 && left == 0 {
                    if let Some(k) = first_free {
                        if let Some(s) = &mut self.inv.slots[k] {
                            if s.item == it.id {
                                s.dur = it.dur;
                            }
                        }
                    }
                }
                if left > 0 {
                    let mut back = it;
                    back.count = left;
                    back.age = 0.0;
                    self.items.push(back);
                }
                self.audio.play(Sfx::Pop, 0.6);
                if std::env::var("AETHER_MINE").is_ok() {
                    eprintln!("MINE picked {} x{}", survival::name(it.id), it.count - left);
                }
                self.say(&format!("+{} {}", it.count - left, survival::name(it.id)));
                self.sync_hotbar();
            } else if let Some(slot) = (0..9).find(|&k| self.hotbar[k] == AIR && self.hot_items[k] == 0) {
                if survival::is_block(it.id) {
                    self.hotbar[slot] = it.id as BlockId;
                } else {
                    self.hot_items[slot] = it.id;
                }
                self.audio.play(Sfx::Pop, 0.7);
                self.say(survival::name(it.id));
            }
        }
        self.items.retain(|it| it.age < 300.0 && it.pos.y > -10.0);
    }

    /// switch between creative and survival rules
    pub fn set_mode(&mut self, survival: bool) {
        self.survival = survival;
        self.inv = survival::Inventory::new();
        self.vit = survival::Vitals::new();
        self.mine = None;
        if survival {
            self.player.flying = false;
            self.hotbar = [AIR; 9];
        }
    }

    fn load_player_state(&mut self, path: &std::path::Path) {
        let Ok(txt) = std::fs::read_to_string(path) else { return };
        for line in txt.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "health" => self.vit.health = v.parse::<f32>().unwrap_or(survival::MAX_HEALTH).clamp(1.0, survival::MAX_HEALTH),
                "inv" => self.inv = survival::Inventory::from_text(v),
                "spawn" => {
                    let f: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    if f.len() == 3 && f.iter().all(|x| x.is_finite()) {
                        self.spawn_pt = Some(Vec3::new(f[0], f[1], f[2]));
                    }
                }
                _ => {}
            }
        }
        self.sync_hotbar();
    }

    fn save_player_state(&self, path: &std::path::Path) {
        let mut t = format!("health={}\ninv={}\n", self.vit.health.max(1.0), self.inv.to_text());
        if let Some(p) = self.spawn_pt {
            t += &format!("spawn={},{},{}\n", p.x, p.y, p.z);
        }
        let _ = std::fs::write(path, t);
    }

    fn save_now(&mut self) {
        self.save_world(false);
    }

    /// save the world; `background`: the big files are written by a helper thread (autosave),
    /// so the game doesn't stop while the disk works
    fn save_world(&mut self, background: bool) {
        if !self.spawned {
            return;
        }
        let Some(mut info) = self.current_world.clone() else { return };
        let chunks: Vec<((i32, i32), Arc<Vec<u8>>)> = self.world.saved.iter().map(|(k, v)| (*k, v.clone())).collect();
        let s = world::SaveData {
            seed: self.world.seed,
            pos: self.player.pos.to_array(),
            yaw: self.player.yaw,
            pitch: self.player.pitch,
            time: self.tod,
            hotbar: self.hotbar,
            flying: self.player.flying,
            chunks,
        };
        if self.survival {
            self.save_player_state(&info.folder.join("player.txt"));
        }
        if !self.chests.map.is_empty() {
            let mut t = String::new();
            for (p, c) in &self.chests.map {
                t += &format!("{},{},{}|{}\n", p[0], p[1], p[2], chests::to_text(c));
            }
            let _ = std::fs::write(info.folder.join("chests.txt"), t);
        }
        let map_bytes = if self.map.cols.is_empty() { None } else { Some(self.map.to_bytes()) };
        let _ = std::fs::write(info.folder.join("waypoints.txt"), self.waypoints_text());
        if self.boats_pending.is_none() {
            let _ = std::fs::write(info.folder.join("boats.txt"), self.boats_text());
        }
        if !self.bosses_done.is_empty() {
            let t: Vec<String> = self.bosses_done.iter().map(|x| x.to_string()).collect();
            let _ = std::fs::write(info.folder.join("bosses.txt"), t.join(" "));
        }
        info.last_played = world::now_secs();
        if let Some(w) = &mut self.current_world {
            w.last_played = info.last_played;
        }
        let write = move || {
            if let Some(b) = map_bytes {
                let _ = std::fs::write(info.folder.join("map.bin"), b);
            }
            if world::write_save(&info.save_file(), &s).is_ok() {
                info.write_info();
            }
        };
        if background {
            std::thread::spawn(write);
        } else {
            write();
        }
        self.say("World saved");
    }

    /// returns (sun dir, horizon, zenith, daylight) in linear colour space
    fn sky_colors(&self) -> (Vec3, Vec3, Vec3, f32) {
        let a = self.tod * std::f32::consts::TAU;
        let sun = Vec3::new(a.cos(), a.sin(), 0.28).normalize();
        let day = smoothstep(-0.16, 0.28, sun.y);
        let sunset = (1.0 - sun.y.abs() * 3.2).clamp(0.0, 1.0) * if sun.y > -0.3 { 1.0 } else { 0.0 };
        let mut zen = mix3(Vec3::new(0.012, 0.018, 0.06), Vec3::new(0.24, 0.46, 0.92), day);
        let mut hor = mix3(Vec3::new(0.04, 0.05, 0.11), Vec3::new(0.68, 0.81, 0.97), day);
        hor = mix3(hor, Vec3::new(0.98, 0.55, 0.32), sunset * 0.75);
        zen = mix3(zen, Vec3::new(0.35, 0.3, 0.55), sunset * 0.3);
        hor *= self.fog_tint;
        zen *= mix3(Vec3::ONE, self.fog_tint, 0.5);
        // dead lands: a flat, overcast, colourless sky
        let gl = self.gloom;
        let pale = Vec3::new(0.5, 0.51, 0.5) * (0.15 + 0.85 * day);
        hor = mix3(hor, pale, gl * 0.8);
        zen = mix3(zen, pale * 0.8, gl * 0.85);
        let rn = self.rain_local;
        let grey = Vec3::new(0.46, 0.49, 0.53) * (0.12 + 0.88 * day);
        hor = mix3(hor, grey, rn * 0.85);
        zen = mix3(zen, grey * 0.85, rn * 0.9);
        let f = self.flash * (1.0 - self.cave);
        hor += Vec3::splat(f * 0.8);
        zen += Vec3::splat(f * 0.6);
        (sun, lin(hor), lin(zen), day)
    }

    /// main directional light: (dir, colour * intensity)
    fn main_light(&self, sun: Vec3) -> (Vec3, Vec3) {
        let si = smoothstep(-0.04, 0.25, sun.y);
        let mi = smoothstep(0.04, 0.3, -sun.y);
        if si >= mi * 0.3 && sun.y > -0.05 {
            let warm = smoothstep(0.0, 0.45, sun.y);
            let c = mix3(Vec3::new(1.0, 0.45, 0.2), Vec3::new(1.0, 0.93, 0.84), warm);
            (sun, c * si * 2.0 * (1.0 - 0.82 * self.rain_local))
        } else {
            (-sun, Vec3::new(0.5, 0.62, 1.0) * mi * 0.32 * (1.0 - 0.8 * self.rain_local))
        }
    }

    /// uploads arm + held item; returns (arm index count, item index count)
    fn build_held(&mut self, light: (f32, f32)) -> (i32, i32) {
        let id = self.held_item();
        let mut v: Vec<f32> = Vec::with_capacity(200 * 12);
        let mut ix: Vec<u32> = Vec::new();
        let (_, sk) = self.skin_for(self.look);
        character::fp_arm(&sk, light, &mut v, &mut ix);
        let na = ix.len() as i32;
        if id != 0 {
            item_geom_any(id, light, &mut v, &mut ix);
        }
        let n = self.held_buf.upload(&mut *self.ctx, &v, &ix, 12);
        (na.min(n), (n - na).max(0))
    }

    pub fn iso_icon(&self, b: &mut Batch, id: BlockId, cx: f32, cy: f32, s: f32, alpha: f32) {
        let d = def(id);
        let ts = 1.0 / atlas::PER_ROW as f32;
        let e = 0.5 / atlas::ATLAS as f32;
        let uvq = |tile: u8| {
            let (u, v) = atlas::tile_uv(tile);
            [[u + e, v + e], [u + ts - e, v + e], [u + ts - e, v + ts - e], [u + e, v + ts - e]]
        };
        if d.shape != Shape::Cube {
            let q = uvq(d.tex[1]);
            b.quad([[cx - s, cy - s], [cx + s, cy - s], [cx + s, cy + s], [cx - s, cy + s]], q, [1.0, 1.0, 1.0, alpha]);
            return;
        }
        let k = 0.866 * s;
        let q = uvq(d.tex[0]);
        b.quad([[cx, cy - s], [cx + k, cy - s * 0.5], [cx, cy], [cx - k, cy - s * 0.5]], q, [1.0, 1.0, 1.0, alpha]);
        let q = uvq(d.tex[1]);
        b.quad([[cx - k, cy - s * 0.5], [cx, cy], [cx, cy + s], [cx - k, cy + s * 0.5]], q, [0.78, 0.78, 0.78, alpha]);
        b.quad([[cx, cy], [cx + k, cy - s * 0.5], [cx + k, cy + s * 0.5], [cx, cy + s]], q, [0.6, 0.6, 0.6, alpha]);
    }

    /// icon of any item: blocks drawn isometric, other items as their flat sprite
    pub fn item_icon(&self, b: &mut Batch, item: survival::Item, cx: f32, cy: f32, s: f32, alpha: f32) {
        if survival::is_block(item) {
            self.iso_icon(b, item as BlockId, cx, cy, s, alpha);
            return;
        }
        let Some(tile) = survival::sprite_tile(item) else { return };
        let ts = 1.0 / atlas::PER_ROW as f32;
        let e = 0.5 / atlas::ATLAS as f32;
        let (u, v) = atlas::tile_uv(tile);
        let q = [[u + e, v + e], [u + ts - e, v + e], [u + ts - e, v + ts - e], [u + e, v + ts - e]];
        let s = s * 1.15;
        b.quad([[cx - s, cy - s], [cx + s, cy - s], [cx + s, cy + s], [cx - s, cy + s]], q, [1.0, 1.0, 1.0, alpha]);
    }

    pub fn audio_pop(&mut self) {
        self.audio.play(Sfx::Pop, 0.7);
    }

    /// throw a stack out of the inventory screen
    pub fn throw_stack(&mut self, c: survival::Stack) {
        let dir = self.player.look_dir();
        let pos = self.player.eye() + dir * 0.4 - Vec3::new(0.0, 0.3, 0.0);
        let vel = dir * 4.0 + Vec3::new(0.0, 2.0, 0.0);
        self.items.push(ItemEnt { id: c.item, count: c.count, dur: c.dur, pos, vel, age: -0.8, spin: 0.0, thrown: true });
    }

    /// the creative palette: every placeable block, then every item
    pub fn palette() -> Vec<survival::Item> {
        let mut v: Vec<survival::Item> = (1..NUM_BLOCKS as u8).filter(|&i| def(i).placeable && i != BEDROCK).map(|i| i as survival::Item).collect();
        v.extend((survival::FIRST_ITEM..=survival::LAST_ITEM).filter(|&i| survival::sprite_tile(i).is_some()));
        v
    }

    pub fn inventory_layout(&self) -> (f32, f32, f32, usize) {
        let (w, h) = self.screen_size;
        let n = Self::palette().len();
        let cols = if n > 140 { 16usize } else { 10 };
        let rows = n.div_ceil(cols);
        let cell = 56.0f32.min((h - 150.0) / rows as f32).min((w - 80.0) / cols as f32).max(24.0);
        let x0 = w * 0.5 - cols as f32 * cell * 0.5;
        let y0 = h * 0.5 - rows as f32 * cell * 0.5 - 20.0;
        (x0, y0, cell, cols)
    }

    fn update_audio(&mut self, dt: f32, day: f32) {
        self.audio.vol.master = self.cfg.master;
        self.audio.vol.sfx = self.cfg.sfx;
        self.audio.vol.ambient = self.cfg.ambient;
        self.audio.vol.music = self.cfg.music;
        let active = self.screen != Screen::Title || self.spawned;
        let u = self.cave;
        let sur = 1.0 - u;
        let night = 1.0 - day;
        let uw = if self.player.head_in_water { 1.0 } else { 0.0 };
        let dampen = 1.0 - uw * 0.75;
        let alt = ((self.player.pos.y - 70.0) / 40.0).clamp(0.0, 1.0);
        let (birdy, chirpy) = match self.biome {
            Biome::Plains | Biome::Forest => (1.0, 1.0),
            Biome::CrystalGlade => (0.4, 0.5),
            Biome::Desert => (0.1, 0.3),
            _ => (0.3, 0.3),
        };
        let a = if active { 1.0 } else { 0.4 };
        let windy = match self.biome {
            Biome::Tundra | Biome::Mountains | Biome::Desert => 0.3,
            _ => 0.0,
        };
        self.audio.ambient(Amb::Wind, a * dampen * sur * (0.25 + 0.5 * alt + windy));
        let rn = self.rain_local;
        self.audio.ambient(Amb::Rain, a * dampen * rn * self.exposure.min(1.0) * (1.0 - u * 0.9));
        self.audio.ambient(Amb::RainIndoor, a * rn * (1.0 - self.exposure.min(1.0)) * (1.0 - u * 0.85) * 0.9);
        self.audio.ambient(Amb::Birds, a * dampen * sur * day * birdy * 0.7 * (1.0 - rn));
        self.audio.ambient(Amb::Crickets, a * dampen * sur * night * chirpy * 0.6);
        self.audio.ambient(Amb::Cave, a * dampen * u * 0.8);
        self.audio.ambient(Amb::Ocean, a * dampen * sur * self.near_water * 0.8);
        self.audio.ambient(Amb::Glade, a * dampen * if self.biome == Biome::CrystalGlade { 0.6 } else { 0.0 });
        self.audio.ambient(Amb::Lava, a * self.lava_near * 0.8);
        self.audio.ambient(Amb::Underwater, a * uw * 0.9);
        if u > 0.6 && self.screen == Screen::Playing {
            self.drip_t -= dt;
            if self.drip_t <= 0.0 {
                self.drip_t = 3.0 + self.rand() * 9.0;
                let v = 0.25 + self.rand() * 0.4;
                self.audio.play(Sfx::Drip, v);
            }
        }
        let allow = matches!(self.screen, Screen::Playing | Screen::Inventory);
        self.audio.update(dt, allow);
    }
}

impl EventHandler for Stage {
    fn update(&mut self) {
        self.lag.begin();
        self.skins_tick();
        event::tick();
        if let Some(f) = &mut self.lfix {
            if f.poll() {
                app_quit();
            }
        }
        self.frame_limit();
        self.lag.mark("frame_limit");
        let now = date::now();
        let real_dt = ((now - self.last) as f32).clamp(0.0, 0.1);
        self.last = now;
        self.frame_dt = real_dt;
        self.fps_acc.0 += real_dt;
        self.fps_acc.1 += 1;
        if self.fps_acc.0 > 0.5 {
            self.fps = self.fps_acc.1 as f32 / self.fps_acc.0;
            self.fps_acc = (0.0, 0);
        }
        // singleplayer pause stops the world, like Minecraft (multiplayer keeps going)
        let dt = if self.world_frozen() { 0.0 } else { real_dt };
        self.time += dt as f64;

        self.stream_chunks();
        self.lag.mark("stream_chunks");

        let speed = if self.time_fast { 60.0 } else { 1.0 };
        self.tod = (self.tod + dt * speed / 1200.0).fract();

        if !self.spawned {
            let (cx, cz) = chunk_of(self.player.pos.x.floor() as i32, self.player.pos.z.floor() as i32);
            let ready = (-1..=1).all(|dz| (-1..=1).all(|dx| self.meshes.contains_key(&(cx + dx, cz + dz))));
            if ready {
                let x = self.player.pos.x.floor() as i32;
                let z = self.player.pos.z.floor() as i32;
                let mut y = self.player.pos.y.floor() as i32;
                while y < CH as i32 - 2 && (def(self.world.block(x, y, z)).solid || def(self.world.block(x, y + 1, z)).solid) {
                    y += 1;
                }
                self.player.pos.y = y as f32;
                self.spawned = true;
                if self.spawn_pt.is_none() {
                    self.spawn_pt = Some(self.player.pos);
                }
                if std::env::var("AETHER_AUTOPLAY").is_ok() {
                    self.screen = Screen::Playing;
                    let f = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);
                    self.player.yaw = f("AETHER_YAW", self.player.yaw);
                    self.player.pitch = f("AETHER_PITCH", self.player.pitch);
                    self.tod = f("AETHER_TOD", self.tod);
                    self.player.pos.y += f("AETHER_UP", 0.0);
                    if std::env::var("AETHER_FLY").is_ok() {
                        self.player.flying = true;
                    }
                    self.show_debug = std::env::var("AETHER_DEBUG").is_ok();
                    self.cam_mode = f("AETHER_CAM", 0.0) as u8 % 3;
                    if let Ok(v) = std::env::var("AETHER_SLOT") {
                        self.slot = v.parse::<usize>().unwrap_or(0).min(8);
                    }
                    if std::env::var("AETHER_SURVIVAL").is_ok() {
                        self.set_mode(true);
                        self.spawn_pt = Some(self.player.pos);
                        for (it, n) in [(OAK_LOG as u16, 5), (survival::STONE_PICK, 1), (PLANKS as u16, 7), (survival::STICK, 6), (COBBLE as u16, 40), (survival::APPLE, 3), (survival::COAL, 4), (survival::IRON_INGOT, 3), (survival::STONE_AXE, 1), (TORCH as u16, 12), (survival::WOOD_SWORD, 1), (survival::BREAD, 2)] {
                            self.inv.add(it, n);
                        }
                        if let Some(s) = &mut self.inv.slots[1] {
                            s.dur = 70;
                        }
                        self.vit.health = std::env::var("AETHER_HP").ok().and_then(|v| v.parse().ok()).unwrap_or(13.0);
                        self.vit.since_hurt = 0.3;
                        self.vit.hurt_flash = std::env::var("AETHER_FLASH").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        self.sync_hotbar();
                        if std::env::var("AETHER_MINE").is_ok() {
                            self.lmb = true;
                        }
                    }
                    if std::env::var("AETHER_DOORVIEW").is_ok() {
                        // stand in front of the nearest house door, looking at it
                        let pp = self.player.pos;
                        let vs = self.tgen.villages_near(pp.x as i32 - 64, pp.z as i32 - 64, pp.x as i32 + 64, pp.z as i32 + 64);
                        if let Some(h) = vs.first().and_then(|v| v.houses.get(std::env::var("AETHER_DOORHOUSE").ok().and_then(|x| x.parse().ok()).unwrap_or(0))) {
                            let (din, dout) = h.door_cells();
                            let dir = Vec3::new((dout[0] - din[0]) as f32, 0.0, (dout[2] - din[2]) as f32).normalize();
                            let mid = [(din[0] + dout[0]) / 2, din[1], (din[2] + dout[2]) / 2];
                            let door = Vec3::new(mid[0] as f32 + 0.5, mid[1] as f32, mid[2] as f32 + 0.5);
                            let side = Vec3::new(-dir.z, 0.0, dir.x) * std::env::var("AETHER_DOORSIDE").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.2);
                            let ev = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);
                            self.player.pos = door + dir * ev("AETHER_DOORDIST", 3.2) + side + Vec3::new(0.0, ev("AETHER_DOORUP", 0.0), 0.0);
                            let to = door + Vec3::new(0.0, ev("AETHER_DOORLOOK", 0.0), 0.0) - self.player.eye();
                            self.player.yaw = to.x.atan2(-to.z);
                            self.player.pitch = (to.y / to.length()).asin();
                            if std::env::var("AETHER_DOORUP").is_ok() {
                                self.player.flying = true;
                            }
                            if std::env::var("AETHER_DOOROPEN").is_ok() {
                                let c = mid;
                                eprintln!("DOOR at {:?} block {}", c, self.world.block(c[0], c[1], c[2]));
                                self.toggle_door(c, Some(true));
                            }
                        }
                    }
                    if std::env::var("AETHER_RIDE").is_ok() {
                        // test: a saddled horse (AETHER_RIDE=camel for a camel) to ride straight away
                        let which = std::env::var("AETHER_RIDE").unwrap_or_default();
                        let sp = match which.as_str() {
                            "camel" => character::Species::Camel,
                            "boat" => character::Species::Boat,
                            _ => character::Species::Horse,
                        };
                        if sp == character::Species::Boat {
                            // the nearest open water
                            let p = self.player.pos;
                            'find: for r in 0..40i32 {
                                for dz in -r..=r {
                                    for dx in -r..=r {
                                        let (x, z) = (p.x as i32 + dx, p.z as i32 + dz);
                                        let top = (1..200).rev().find(|&y| self.world.block(x, y, z) != AIR).unwrap_or(0);
                                        if is_water(self.world.block(x, top, z)) && is_water(self.world.block(x, top - 1, z)) {
                                            self.player.pos = Vec3::new(x as f32 + 0.5, top as f32 + 0.6, z as f32 + 0.5);
                                            break 'find;
                                        }
                                    }
                                }
                            }
                        }
                        self.ents.spawn_test(entities::Kind::Animal(sp), 0, self.player.pos, self.player.yaw);
                        if let Some(e) = self.ents.list.last_mut() {
                            e.tame = 1.0;
                            e.saddled = true;
                            e.rider = Some(0);
                            let id = e.id;
                            self.mount(id, sp);
                        }
                    }
                    if let Ok(v) = std::env::var("AETHER_GIVE") {
                        // test: AETHER_GIVE=item,count;item,count put things in the inventory (first one in hand)
                        let mut first = None;
                        for part in v.split(';') {
                            let f: Vec<u16> = part.split(',').filter_map(|x| x.parse().ok()).collect();
                            if f.len() == 2 {
                                self.inv.add(f[0], f[1]);
                                first = first.or(Some(f[0]));
                            }
                        }
                        if let (Some(it), false) = (first, self.survival) {
                            if !survival::is_block(it) {
                                self.hot_items[self.slot] = it;
                                self.hotbar[self.slot] = AIR;
                            }
                        }
                        if let Some(it) = first {
                            if let Some(k) = self.inv.slots.iter().position(|s| s.map(|s| s.item) == Some(it)) {
                                self.inv.slots.swap(k, self.slot);
                            }
                        }
                        self.sync_hotbar();
                    }
                    if let Ok(v) = std::env::var("AETHER_ZOO") {
                        // a line-up of animals in front of the camera: AETHER_ZOO=first,count
                        let f: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        let (first, count) = (f.first().copied().unwrap_or(0.0) as usize, f.get(1).copied().unwrap_or(6.0) as usize);
                        let (sp_x, dist) = (f.get(2).copied().unwrap_or(2.2), f.get(3).copied().unwrap_or(5.5));
                        self.player.flying = true;
                        self.player.yaw = 0.0;
                        self.player.pitch = -0.25;
                        let base = self.player.pos;
                        for (k, sp) in character::Species::ALL.iter().skip(first).take(count).enumerate() {
                            let x = base.x - 2.0 - (count as f32 - 1.0) * sp_x * 0.5 + k as f32 * sp_x;
                            let z = base.z - dist;
                            let g = (0..20).rev().map(|d| base.y as i32 + 6 - d).find(|y| crate::blocks::def(self.world.block(x as i32, *y - 1, z as i32)).solid && !crate::blocks::def(self.world.block(x as i32, *y, z as i32)).solid).unwrap_or(base.y as i32);
                            let ay = std::env::var("AETHER_ZOO_YAW").ok().and_then(|v| v.parse().ok()).unwrap_or(std::f32::consts::PI * 0.5 + 0.35);
                            let var = std::env::var("AETHER_ZOO_VAR").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                            self.ents.spawn_test(entities::Kind::Animal(*sp), var, Vec3::new(x, g as f32, z), ay);
                            if count == 1 {
                                let to = Vec3::new(x, g as f32 + 1.0, z) - self.player.eye();
                                self.player.yaw = to.x.atan2(-to.z);
                                self.player.pitch = (to.y / to.length()).asin();
                            }
                        }
                    }
                    if let Ok(v) = std::env::var("AETHER_DECOR") {
                        // put a decoration in front of the player to test selection
                        let id: BlockId = v.parse().unwrap_or(FLOWER_RED);
                        let e = self.player.eye();
                        let d = self.player.look_dir();
                        let mut c = e + Vec3::new(d.x, 0.0, d.z).normalize_or_zero() * 2.0;
                        c.y = self.player.pos.y;
                        let p = [c.x.floor() as i32, c.y.floor() as i32, c.z.floor() as i32];
                        self.world.set(p[0], p[1], p[2], id);
                        if id == BED_HEAD {
                            self.world.set(p[0] + 1, p[1], p[2], BED_FOOT);
                        }
                        if is_door(id) {
                            let f = doors::facing_for(d);
                            self.world.set(p[0], p[1], p[2], door_id(f, false, false));
                            self.world.set(p[0], p[1] + 1, p[2], door_id(f, false, true));
                            if std::env::var("AETHER_DOUBLE").is_ok() {
                                let (ax, az) = door_along(f);
                                self.world.set(p[0] + ax, p[1], p[2] + az, door_id(f, false, false));
                                self.world.set(p[0] + ax, p[1] + 1, p[2] + az, door_id(f, false, true));
                                eprintln!("DOUBLE partner {:?} mirrored {}", self.world.door_partner(p), self.world.door_mirrored([p[0] + ax, p[1], p[2] + az]));
                            }
                            if std::env::var("AETHER_DOOROPEN").is_ok() {
                                self.toggle_door(p, Some(true));
                            }
                        }
                        self.player.pitch = (-(e.y - c.y - 0.3) / 2.0).atan();
                        if let Ok(pv) = std::env::var("AETHER_DPITCH") {
                            self.player.pitch = pv.parse().unwrap_or(0.0);
                        }
                        if std::env::var("AETHER_DBACK").is_ok() {
                            self.player.pos -= Vec3::new(d.x, 0.0, d.z).normalize_or_zero() * 2.5;
                        }
                        if std::env::var("AETHER_DECOR_BREAK").is_ok() {
                            let tgt = self.world.raycast(e.to_array(), self.player.look_dir().to_array(), 6.0);
                            eprintln!("DECOR target {:?}", tgt.map(|h| (h.pos, h.block)));
                            if let Some(h) = tgt {
                                self.break_block(h.pos, false);
                            }
                            eprintln!("DECOR after {} {}", self.world.block(p[0], p[1], p[2]), self.world.block(p[0] + 1, p[1], p[2]));
                        }
                    }
                    if std::env::var("AETHER_EMPTY").is_ok() {
                        self.hotbar[self.slot] = AIR;
                    }
                    if std::env::var("AETHER_HOST").is_ok() {
                        // test hook: AETHER_DIRECT also accepts direct connections
                        if std::env::var("AETHER_DIRECT").is_ok() {
                            self.cfg.direct_host = true;
                        }
                        self.mp_open();
                    }
                    // test hooks: AETHER_NOHUD hides the HUD (F1), AETHER_SHOT takes a screenshot (F2)
                    self.hide_hud |= std::env::var("AETHER_NOHUD").is_ok();
                    // test hook: AETHER_DROP=n throws what you hold n times (Q)
                    for _ in 0..std::env::var("AETHER_DROP").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0) {
                        self.drop_item(false);
                    }
                    self.shot_pending |= std::env::var("AETHER_SHOT").is_ok();
                    if let Ok(s) = std::env::var("AETHER_SCREEN") {
                        self.screen = match s.as_str() {
                            "pause" => Screen::Paused,
                            "ach" => Screen::Achievements,
                            "character" => Screen::Character,
                            "video" => Screen::Settings(menu::Tab::Video),
                            "audio" => Screen::Settings(menu::Tab::Audio),
                            "controls" => Screen::Settings(menu::Tab::Controls),
                            "invite" => Screen::Invite,
                            "inv" => Screen::Inventory,
                            "chest" => {
                                let p = [self.player.pos.x as i32, self.player.pos.y as i32 + 40, self.player.pos.z as i32];
                                self.chests.map.insert(p, chests::generate(chests::Loot::Ruins, p, self.world.seed));
                                self.chests.open = Some(p);
                                Screen::Chest
                            }
                            "dead" => {
                                self.death_msg = "You fell from a high place".into();
                                Screen::Dead
                            }
                            "title" => Screen::Title,
                            "furnace" => {
                                let p = [self.player.pos.x as i32, self.player.pos.y as i32 + 40, self.player.pos.z as i32];
                                self.world.set(p[0], p[1], p[2], FURNACE_LIT);
                                let mut c = chests::empty();
                                c[0] = Some(survival::Stack::new(IRON_ORE as survival::Item, 12));
                                c[1] = Some(survival::Stack::new(survival::COAL, 5));
                                c[2] = Some(survival::Stack::new(survival::IRON_INGOT, 3));
                                self.chests.map.insert(p, c);
                                self.chests.heat.insert(p, (30.0, 64.0, 5.0));
                                self.chests.open = Some(p);
                                Screen::Chest
                            }
                            "trade" => {
                                let me = self.player.pos;
                                if let Some(e) = self.ents.list.iter().filter(|e| e.kind == entities::Kind::Villager).min_by(|a, b| (a.pos - me).length().total_cmp(&(b.pos - me).length())) {
                                    self.trade_with = Some(e.id);
                                    self.player.pos = e.pos + Vec3::new(1.5, 0.0, 0.0);
                                }
                                self.inv.add(survival::AETHER_SHARD, 5);
                                self.inv.add(survival::WHEAT_ITEM, 30);
                                Screen::Trade
                            }
                            "map" => Screen::Map,
                            _ => Screen::Playing,
                        };
                    }
                }
            }
        }

        let mp_ready = self.mp.as_ref().map(|m| m.ready).unwrap_or(true);
        if self.screen == Screen::Loading && self.spawned && mp_ready {
            self.start_playing();
            self.lag.mark("start_playing");
        }
        let playing = self.screen == Screen::Playing;
        if matches!(self.screen, Screen::Title | Screen::Singleplayer | Screen::CreateWorld) || (matches!(self.screen, Screen::Settings(_)) && self.settings_back == Screen::Title) {
            self.player.yaw += dt * 0.04;
        }
        let mut inp = Input::default();
        if playing && !self.chat_open {
            let k = |c: KeyCode| self.keys.contains(&c);
            inp.fwd = (k(KeyCode::W) || k(KeyCode::Up)) as i32 as f32 - (k(KeyCode::S) || k(KeyCode::Down)) as i32 as f32;
            inp.right = (k(KeyCode::D) || k(KeyCode::Right)) as i32 as f32 - (k(KeyCode::A) || k(KeyCode::Left)) as i32 as f32;
            inp.jump = k(KeyCode::Space);
            inp.down = k(KeyCode::LeftShift);
            inp.sprint = k(KeyCode::LeftControl) || k(KeyCode::R);
            // test hook: AETHER_MOVE=fwd,right,sprint,turn (turn = yaw radians per second)
            if let Ok(m) = std::env::var("AETHER_MOVE") {
                let a: Vec<f32> = m.split(',').filter_map(|x| x.parse().ok()).collect();
                inp.fwd = *a.first().unwrap_or(&0.0);
                inp.right = *a.get(1).unwrap_or(&0.0);
                inp.sprint = a.get(2).map(|&x| x > 0.0).unwrap_or(false);
                self.player.yaw += a.get(3).unwrap_or(&0.0) * dt;
            }
        }
        if self.spawned && (self.current_world.is_some() || self.mp.is_some() || std::env::var("AETHER_AUTOPLAY").is_ok()) {
            let before = self.player.pos;
            self.player.auto_jump = self.cfg.auto_jump;
            let impact = self.player.update(&self.world, inp, dt);
            {
                let pl = &self.player;
                let grounded = pl.on_ground || pl.flying;
                self.gait.update(pl.yaw, pl.vel, grounded, pl.in_water && !pl.on_ground && !pl.flying, pl.flying, dt);
            }
            self.survival_tick(dt);
            self.lag.mark("survival_tick");
            // footsteps
            let moved = Vec3::new(self.player.pos.x - before.x, 0.0, self.player.pos.z - before.z).length();
            if self.player.on_ground && !self.player.flying && !self.player.in_water {
                self.step_dist += moved;
                let stride = if inp.sprint { 2.6 } else { 2.1 };
                if self.step_dist > stride {
                    self.step_dist = 0.0;
                    let p = self.player.pos;
                    let below = self.world.block(p.x.floor() as i32, (p.y - 0.2).floor() as i32, p.z.floor() as i32);
                    if below != AIR {
                        self.audio.play(Sfx::Step(material(below)), 0.55);
                    }
                }
            } else {
                self.step_dist = 1.5;
            }
            // water sounds
            if self.player.in_water && !self.was_in_water && self.player.vel.y < -3.0 {
                self.audio.play(Sfx::Splash, 0.9);
                if self.cfg.particles {
                    for _ in 0..24 {
                        let a = self.rand() * std::f32::consts::TAU;
                        let pos = self.player.pos + Vec3::new(a.cos() * 0.5, 0.6, a.sin() * 0.5);
                        let v = Vec3::new(a.cos() * 2.0, 3.0 + self.rand() * 3.0, a.sin() * 2.0);
                        let mut pt = Particle::new(pos, v, 0.8, 0.05, [0.6, 0.75, 0.9, 0.7]);
                        pt.gravity = 14.0;
                        self.particles.push(pt);
                    }
                }
            }
            if self.player.in_water && moved > 0.02 {
                self.swim_t -= dt;
                if self.swim_t <= 0.0 {
                    self.swim_t = 0.9;
                    self.audio.play(Sfx::Swim, 0.4);
                }
            }
            self.was_in_water = self.player.in_water;
            if impact > 2.0 {
                self.audio.play(Sfx::Land, (impact / 10.0).clamp(0.3, 1.0));
                let p = self.player.pos;
                let below = self.world.block(p.x.floor() as i32, (p.y - 0.5).floor() as i32, p.z.floor() as i32);
                if below != AIR && self.cfg.particles {
                    let c = self.lin_color(def(below).tex[0]);
                    for _ in 0..(impact as i32 * 2).min(20) {
                        let a = self.rand() * std::f32::consts::TAU;
                        let v = Vec3::new(a.cos() * 2.5, 1.5 + self.rand(), a.sin() * 2.5);
                        let mut pt = Particle::new(p + Vec3::new(a.cos() * 0.3, 0.05, a.sin() * 0.3), v, 0.5 + self.rand() * 0.4, 0.06, [c[0], c[1], c[2], 1.0]);
                        pt.gravity = 14.0;
                        pt.collide = true;
                        pt.round = false;
                        self.particles.push(pt);
                    }
                }
            }
        }

        // targeting & block actions
        let eye = self.player.eye();
        let dir = self.player.look_dir();
        self.target = if playing { self.world.raycast(eye.to_array(), dir.to_array(), 6.0) } else { None };
        self.act_cd -= dt;
        if playing && !self.chat_open && self.survival && self.lmb && !self.rmb && self.act_cd <= 0.0 {
            // survival: hit creatures on click, otherwise keep digging
            if self.lmb_fresh && self.ent_interact(false) {
                self.act_cd = 0.4;
                self.mine = None;
            } else {
                self.mine_tick(dt);
            }
            self.lmb_fresh = false;
        } else if !self.lmb {
            self.mine = None;
        }
        if playing && !self.chat_open && self.act_cd <= 0.0 && (self.rmb || (self.lmb && !self.survival)) {
            self.act(self.rmb && !self.lmb);
            self.lag.mark("act");
            self.act_cd = 0.22;
        }
        self.swing = (self.swing - dt * 3.6).max(0.0);
        if let Ok(v) = std::env::var("AETHER_SWING") {
            self.swing = v.parse().unwrap_or(0.0);
        }
        self.place_anim = (self.place_anim - dt * 5.0).max(0.0);
        self.hand_lag *= (-dt * 9.0).exp();
        self.hand_lag = self.hand_lag.clamp(Vec2::splat(-0.25), Vec2::splat(0.25));
        let cur = self.held_item() as u8 ^ (self.held_item() >> 8) as u8;
        if cur != self.last_slot_item {
            self.last_slot_item = cur;
            self.equip = 1.0;
        }
        self.equip = (self.equip - dt * 5.0).max(0.0);

        // flowing liquids
        self.mp_update(dt);
        self.lag.mark("mp_update");
        self.profile_tick();
        self.lag.mark("profile_tick");
        if self.spawned && self.boats_pending.is_some() && self.time > 1.0 {
            let t = self.boats_pending.take().unwrap_or_default();
            self.boats_from(&t);
            self.lag.mark("boats_from");
        }
        for (o, k, p, v, t) in std::mem::take(&mut self.fx_queue) {
            self.fx_recv(o, k, p, v, t);
            self.lag.mark("fx_recv");
        }
        self.update_entities(dt);
        self.lag.mark("update_entities");
        self.monster_tick(dt);
        self.lag.mark("monster_tick");
        self.riding_tick();
        self.lag.mark("riding_tick");
        self.gear_tick(dt);
        self.lag.mark("gear_tick");
        self.portal_tick(dt);
        self.lag.mark("portal_tick");
        self.sleep_tick(real_dt);
        self.lag.mark("sleep_tick");
        self.underground_tick(real_dt);
        self.lag.mark("underground_tick");
        self.goals_tick(real_dt);
        self.lag.mark("goals_tick");
        self.trade_tick(real_dt);
        self.lag.mark("trade_tick");
        self.friends_test_hook();
        self.lag.mark("friends_test_hook");
        self.map_tick();
        self.lag.mark("map_tick");
        self.farm_tick();
        self.lag.mark("farm_tick");
        self.fire_tick(dt);
        self.lag.mark("fire_tick");
        self.furnace_tick(dt);
        self.lag.mark("furnace_tick");
        self.entity_voices(dt);
        self.lag.mark("entity_voices");
        if self.spawned {
            self.update_doors(dt);
            self.lag.mark("update_doors");
        }
        if self.spawned && self.cfg.particles {
            self.ambient_life(dt);
            self.lag.mark("ambient_life");
        }
        if self.spawned && self.mp_role() != Some(mp::Role::Client) {
            let mut ev = Vec::new();
            self.fluids.tick(&mut self.world, (dt * 1000.0) as u64, &mut ev);
            for e in ev {
                let fluids::Event::Hiss(p) = e;
                let d = (Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) - self.player.eye()).length();
                if d < 24.0 {
                    self.audio.play(Sfx::Hiss, (1.0 - d / 24.0) * 0.8);
                }
                if self.cfg.particles {
                    for _ in 0..12 {
                        let pos = Vec3::new(p[0] as f32 + self.rand(), p[1] as f32 + 0.9, p[2] as f32 + self.rand());
                        let v = Vec3::new((self.rand() - 0.5) * 0.6, 1.2 + self.rand(), (self.rand() - 0.5) * 0.6);
                        let pt = Particle::new(pos, v, 1.5 + self.rand(), 0.15, [0.85, 0.85, 0.9, 0.5]);
                        self.particles.push(pt);
                    }
                }
            }
        }
        self.autotune_step(dt);
        self.lag.mark("autotune_step");
        self.update_weather(dt);
        self.lag.mark("update_weather");
        if self.spawned {
            self.update_items(dt);
            self.lag.mark("update_items");
        }

        // biome, caves & atmosphere
        self.biome_t -= dt;
        if self.biome_t <= 0.0 {
            self.biome_t = 0.3;
            let nb = self.tgen.column(self.player.pos.x.floor() as i32, self.player.pos.z.floor() as i32).biome;
            if nb != self.biome && self.spawned && self.cave < 0.5 && !self.in_menu() {
                self.banner = (nb.name().to_string(), self.time);
            }
            self.biome = nb;
        }
        {
            let e = self.player.eye();
            let (sky, _) = self.world.light(e.x.floor() as i32, e.y.floor() as i32, e.z.floor() as i32);
            let below_surface = e.y < self.tgen.column(e.x.floor() as i32, e.z.floor() as i32).height as f32 - 3.0;
            let target = if sky < 0.35 && below_surface { 1.0 } else if below_surface { 0.5 * (1.0 - sky) } else { 0.0 };
            self.cave += (target - self.cave) * (1.0 - (-1.2 * dt).exp());
        }
        self.scan_t -= dt;
        if self.scan_t <= 0.0 && self.spawned {
            self.scan_t = 0.4;
            self.scan_emitters();
            self.lag.mark("scan_emitters");
        }
        let tint = match self.biome {
            Biome::CrystalGlade => Vec3::new(0.85, 0.75, 1.05),
            Biome::Desert => Vec3::new(1.06, 0.96, 0.82),
            Biome::Tundra | Biome::SantaLand => Vec3::new(0.95, 1.0, 1.06),
            Biome::Forest => Vec3::new(0.93, 1.0, 0.93),
            Biome::Volcanic => Vec3::new(1.12, 0.82, 0.7),
            Biome::Deadlands => Vec3::new(0.9, 0.88, 0.82),
            _ => Vec3::ONE,
        };
        self.fog_tint = mix3(self.fog_tint, tint, 1.0 - (-1.5 * dt).exp());
        let want_gloom = if self.biome == Biome::Deadlands && self.cave < 0.5 { 1.0 } else { 0.0 };
        self.gloom += (want_gloom - self.gloom) * (1.0 - (-0.6 * dt).exp());

        let day = self.sky_colors().3;
        if self.spawned {
            self.ambient_particles(dt, day);
            self.lag.mark("ambient_particles");
            self.emitter_particles(dt);
            self.lag.mark("emitter_particles");
        }
        self.update_particles(dt);
        self.lag.mark("update_particles");
        self.update_audio(dt, day);
        self.lag.mark("update_audio");

        if self.time - self.last_save > 120.0 && self.spawned && self.current_world.is_some() {
            self.last_save = self.time;
            self.save_world(true);
            self.lag.mark("save_now");
        }
        self.lag.end_update();
    }

    fn draw(&mut self) {
        let (w, h) = self.screen_size;
        if self.targets.w != w as u32 || self.targets.h != h as u32 {
            let old = std::mem::replace(&mut self.targets, Targets::new(&mut *self.ctx, w as u32, h as u32));
            old.delete(&mut *self.ctx);
        }
        let aspect = w / h.max(1.0);
        let (sun, hor, zen, day) = self.sky_colors();
        let (ldir, lcolor) = self.main_light(sun);
        let lcolor = lcolor * (1.0 - 0.3 * self.gloom); // weak, washed-out sun over the dead lands
        let t = self.time as f32;

        let mut eye = self.player.eye();
        eye.y += self.player.step_smooth;
        let bobk = if self.player.flying || !self.cfg.view_bob { 0.0 } else { 1.0 };
        let bob_y = (self.player.bob * 2.0).sin().abs() * 0.06 * bobk;
        let bob_x = (self.player.bob).sin() * 0.035 * bobk;
        eye.y += bob_y - self.player.land_shake * 0.6;
        let dir = self.player.look_dir();
        let right = Vec3::new(self.player.yaw.cos(), 0.0, self.player.yaw.sin());
        eye += right * bob_x;
        let sprint = self.keys.contains(&KeyCode::LeftControl) || self.keys.contains(&KeyCode::R);
        let moving = Vec3::new(self.player.vel.x, 0.0, self.player.vel.z).length() > 5.5;
        let fov = self.cfg.fov + if sprint && moving { 8.0 } else { 0.0 };
        let proj = Mat4::perspective_rh_gl(fov.to_radians(), aspect, 0.06, 1200.0);
        // third person (F5): camera pulled back behind (or in front of) the head, stopped by blocks
        let preview_cam = self.screen == Screen::Character;
        let eye = match (self.sleep, self.sleep_bed) {
            (Some(_), Some((pillow, _))) => pillow + Vec3::new(0.0, 0.3, 0.0),
            _ => eye,
        };
        let (eye, dir) = if self.cam_mode > 0 && !preview_cam {
            let head = if self.sleep.is_some() { eye } else { self.player.eye() + Vec3::new(0.0, self.player.step_smooth, 0.0) };
            let mut back = if self.cam_mode == 1 { -dir } else { dir };
            // test hook: AETHER_CAMSIDE=<radians> turns the outside camera around the player
            if let Some(a) = std::env::var("AETHER_CAMSIDE").ok().and_then(|v| v.parse::<f32>().ok()) {
                back = glam::Mat3::from_rotation_y(a) * back;
            }
            let want = 4.0;
            let mut dist = want;
            // a few parallel rays (the corners of the near plane) so the view never clips into a wall
            for o in [Vec3::ZERO, right * 0.18, -right * 0.18, Vec3::Y * 0.15, -Vec3::Y * 0.15] {
                let mut d = 0.0;
                while d < dist {
                    let p = head + o + back * d;
                    let b = self.world.block(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
                    if def(b).solid && def(b).shape == Shape::Cube {
                        dist = (d - 0.25).max(0.3);
                        break;
                    }
                    d += 0.05;
                }
            }
            self.cam_dist += (dist - self.cam_dist) * if dist < self.cam_dist { 1.0 } else { (self.frame_dt * 6.0).min(1.0) };
            (head + back * self.cam_dist, -back)
        } else {
            (eye, dir)
        };
        let view = Mat4::look_to_rh(eye, dir, Vec3::Y);
        // `vp` is for working out screen positions on the CPU; the GPU draws around `org`
        // (the Aether lies 60 000 blocks away: without this everything shakes there)
        let vp = proj * view;
        let org = Self::render_origin(eye);
        let orgu = [org.x, org.y, org.z, 0.0];
        let eye_r = eye - org;
        let vp_gpu = proj * Mat4::look_to_rh(eye_r, dir, Vec3::Y);

        let underwater = self.player.head_in_water;
        let in_lava = self.player.head_in_lava;
        let rd_blocks = (self.cfg.render_distance * CW as i32) as f32;
        let cave = self.cave;
        let (fog_col, fog_start, fog_end) = if underwater {
            (lin(mix3(Vec3::new(0.02, 0.06, 0.12), Vec3::new(0.08, 0.3, 0.5), day)), 0.0, 24.0)
        } else if in_lava {
            (Vec3::new(1.5, 0.35, 0.05), 0.0, 3.0)
        } else {
            let cf = Vec3::new(0.004, 0.004, 0.007);
            let rk = self.rain_local * (1.0 - cave);
            let gl = self.gloom;
            // the dead lands are wrapped in a grey haze: the fog starts close
            let fs = rd_blocks * 0.5 * (1.0 - 0.8 * rk) * (1.0 - 0.8 * gl);
            let fe = (rd_blocks - 6.0) * (1.0 - 0.5 * rk) * (1.0 - 0.45 * gl);
            (mix3(hor, cf, cave), mix3(Vec3::splat(fs), Vec3::splat(12.0), cave).x, mix3(Vec3::splat(fe), Vec3::splat(80.0), cave).x)
        };

        self.lag.mark("frame setup");
        // ---------------- shadow pass ----------------
        let shadows_on = self.cfg.shadows && lcolor.length() > 0.05;
        let srange = [40.0, 64.0, 96.0][self.cfg.shadow_quality.clamp(0, 2) as usize];
        let light_vp = {
            let center = Vec3::new(self.player.pos.x.floor(), self.player.pos.y.floor(), self.player.pos.z.floor()) - org;
            let up = if ldir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
            let lview = Mat4::look_at_rh(center + ldir * 180.0, center, up);
            let lproj = Mat4::orthographic_rh_gl(-srange, srange, -srange, srange, 1.0, 400.0);
            let m = lproj * lview;
            // snap to shadow-map texels (measured from the drawing centre, which sits on whole blocks)
            let o = m * Vec4::new(0.0, 0.0, 0.0, 1.0);
            let half = self.shadow.size as f32 * 0.5;
            let dx = (o.x * half).round() / half - o.x;
            let dy = (o.y * half).round() / half - o.y;
            Mat4::from_translation(Vec3::new(dx, dy, 0.0)) * m
        };
        if shadows_on && self.spawned {
            let (pcx, pcz) = chunk_of(self.player.pos.x.floor() as i32, self.player.pos.z.floor() as i32);
            let cr = (srange / 16.0).ceil() as i32 + 1;
            self.ctx.begin_pass(Some(self.shadow.pass), PassAction::Clear { color: Some((1.0, 1.0, 1.0, 1.0)), depth: Some(1.0), stencil: None });
            self.ctx.apply_pipeline(&self.pipes.shadow);
            self.ctx.apply_uniforms(UniformsSource::table(&ShadowU { light_vp: mat(light_vp), cam: [eye_r.x, eye_r.y, eye_r.z, t], org: orgu }));
            for (k, gm) in self.meshes.iter() {
                if (k.0 - pcx).abs() > cr || (k.1 - pcz).abs() > cr {
                    continue;
                }
                if let Some((vb, ib, n)) = gm.opaque {
                    self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![self.atlas_tex] });
                    self.ctx.draw(0, n, 1);
                }
            }
            self.ctx.end_render_pass();
        }

        self.lag.mark("shadow pass");
        // ---------------- scene pass (HDR) ----------------
        self.ctx.begin_pass(Some(self.targets.scene_pass), PassAction::Clear { color: Some((fog_col.x, fog_col.y, fog_col.z, 1.0)), depth: Some(1.0), stencil: None });

        if !underwater && !in_lava && cave < 0.98 {
            self.ctx.apply_pipeline(&self.pipes.sky);
            self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.tri_buf.0], index_buffer: self.tri_buf.1, images: vec![] });
            let (h2, z2) = (mix3(hor, fog_col, cave), mix3(zen, fog_col, cave));
            let su = SkyU { inv_vp: mat((proj * Mat4::look_to_rh(Vec3::ZERO, dir, Vec3::Y)).inverse()), cam: [eye_r.x, eye_r.y, eye_r.z, t], sun: [sun.x, sun.y, sun.z, day * (1.0 - cave)], hor: [h2.x, h2.y, h2.z, self.rain_local], zen: [z2.x, z2.y, z2.z, 1.0] };
            self.ctx.apply_uniforms(UniformsSource::table(&su));
            self.ctx.draw(0, 3, 1);
        }

        let m = vp;
        let rows = [m.row(0), m.row(1), m.row(2), m.row(3)];
        let planes = [rows[3] + rows[0], rows[3] - rows[0], rows[3] + rows[1], rows[3] - rows[1], rows[3] + rows[2], rows[3] - rows[2]];
        let visible = |cx: i32, cz: i32| -> bool {
            let mn = Vec3::new((cx * CW as i32) as f32 - 1.0, 0.0, (cz * CW as i32) as f32 - 1.0);
            let mx = mn + Vec3::new(CW as f32 + 2.0, CH as f32, CW as f32 + 2.0);
            for p in planes.iter() {
                let v = Vec3::new(if p.x >= 0.0 { mx.x } else { mn.x }, if p.y >= 0.0 { mx.y } else { mn.y }, if p.z >= 0.0 { mx.z } else { mn.z });
                if p.x * v.x + p.y * v.y + p.z * v.z + p.w < 0.0 {
                    return false;
                }
            }
            true
        };

        // light carried in hand
        let held = self.hotbar[self.slot];
        let hl = def(held).light as f32 / 15.0;
        let hc = light_color(held);
        let hand_strength = if !self.in_menu() { hl * 1.3 } else { 0.0 };
        let bu = BlockU {
            mvp: mat(vp_gpu),
            light_vp: mat(light_vp),
            cam: [eye_r.x, eye_r.y, eye_r.z, t],
            sun: [sun.x, sun.y, sun.z, day],
            ldir: [ldir.x, ldir.y, ldir.z, if shadows_on { 1.0 } else { 0.0 }],
            lcol: [lcolor.x, lcolor.y, lcolor.z, 1.0 - 0.5 * self.rain_local + self.flash * (1.0 - self.cave) * 2.0],
            fogc: [fog_col.x, fog_col.y, fog_col.z, fog_end],
            misc: [fog_start, underwater as i32 as f32, cave, 0.0],
            hand: [eye_r.x, eye_r.y - 0.3, eye_r.z, hand_strength],
            handc: [hc[0], hc[1], hc[2], 1.0],
            org: orgu,
        };
        self.ctx.apply_pipeline(&self.pipes.block);
        self.ctx.apply_uniforms(UniformsSource::table(&bu));
        let mut water_list: Vec<((i32, i32), f32)> = Vec::new();
        for (k, gm) in self.meshes.iter() {
            if !visible(k.0, k.1) {
                continue;
            }
            if let Some((vb, ib, n)) = gm.opaque {
                self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![self.atlas_tex, self.avg_tex, self.shadow.tex] });
                self.ctx.draw(0, n, 1);
            }
            if gm.water.is_some() {
                let c = Vec3::new((k.0 * 16 + 8) as f32, eye.y, (k.1 * 16 + 8) as f32);
                water_list.push((*k, (c - eye).length_squared()));
            }
        }

        // selection outline (not with the HUD hidden)
        if let Some(hit) = self.target.as_ref().filter(|_| !self.hud_hidden()) {
            let p = Vec3::new(hit.pos[0] as f32, hit.pos[1] as f32, hit.pos[2] as f32);
            let e = 0.004;
            let (bmn, bmx) = self.world.bounds_at(hit.pos, self.world.block(hit.pos[0], hit.pos[1], hit.pos[2]));
            let a = p + Vec3::from(bmn) - Vec3::splat(e);
            let b = p + Vec3::from(bmx) + Vec3::splat(e);
            let c = [[a.x, a.y, a.z], [b.x, a.y, a.z], [b.x, a.y, b.z], [a.x, a.y, b.z], [a.x, b.y, a.z], [b.x, b.y, a.z], [b.x, b.y, b.z], [a.x, b.y, b.z]];
            let edges = [(0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6), (6, 7), (7, 4), (0, 4), (1, 5), (2, 6), (3, 7)];
            let pulse = 0.5 + 0.25 * (t * 4.0).sin();
            let mut lv: Vec<f32> = Vec::with_capacity(24 * 9);
            let mut li: Vec<u32> = Vec::new();
            for (i, (x, y)) in edges.iter().enumerate() {
                for &k in [x, y] {
                    lv.extend_from_slice(&[c[k][0], c[k][1], c[k][2], 1.0, 1.0, 1.0, pulse, -10.0, 0.0]);
                }
                li.push(i as u32 * 2);
                li.push(i as u32 * 2 + 1);
            }
            let n = self.line_buf.upload(&mut *self.ctx, &lv, &li, 9);
            self.ctx.apply_pipeline(&self.pipes.line);
            self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.line_buf.vb], index_buffer: self.line_buf.ib, images: vec![] });
            self.ctx.apply_uniforms(UniformsSource::table(&ColorU { mvp: mat(vp_gpu), org: orgu }));
            self.ctx.draw(0, n, 1);
        }

        self.lag.mark("terrain");
        // doors (drawn every frame so they can swing)
        if !self.doors.anim.is_empty() {
            let mut v: Vec<f32> = Vec::new();
            let mut ix: Vec<u32> = Vec::new();
            self.door_geometry(eye, &mut v, &mut ix);
            let n = self.door_buf.upload(&mut *self.ctx, &v, &ix, 12);
            if n > 0 {
                self.ctx.apply_pipeline(&self.pipes.block);
                self.ctx.apply_uniforms(UniformsSource::table(&bu));
                self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.door_buf.vb], index_buffer: self.door_buf.ib, images: vec![self.atlas_tex, self.avg_tex, self.shadow.tex] });
                self.ctx.draw(0, n, 1);
            }
        }

        // dropped items: small spinning blocks
        if !self.items.is_empty() {
            let mut v: Vec<f32> = Vec::new();
            let mut ix: Vec<u32> = Vec::new();
            let mut tv: Vec<f32> = Vec::new();
            let mut ti: Vec<u32> = Vec::new();
            for it in self.items.iter().take(128) {
                if (it.pos - eye).length_squared() > 80.0 * 80.0 {
                    continue;
                }
                let l = self.world.light(it.pos.x.floor() as i32, it.pos.y.floor() as i32, it.pos.z.floor() as i32);
                tv.clear();
                ti.clear();
                item_geom_any(it.id, l, &mut tv, &mut ti);
                let bob = (it.age * 2.5).sin() * 0.06 + 0.12;
                let m = Mat4::from_translation(it.pos + Vec3::new(0.0, bob, 0.0)) * Mat4::from_rotation_y(it.spin) * Mat4::from_scale(Vec3::splat(0.26));
                let base = (v.len() / 12) as u32;
                for c in tv.chunks(12) {
                    let p = m.transform_point3(Vec3::new(c[0], c[1], c[2]));
                    v.extend_from_slice(&[p.x, p.y, p.z]);
                    v.extend_from_slice(&c[3..12]);
                    // world-space face index no longer matches after rotation: treat as foliage-ish normal
                    let n = v.len();
                    v[n - 4] = 6.0;
                }
                ix.extend(ti.iter().map(|i| i + base));
            }
            let n = self.item_buf.upload(&mut *self.ctx, &v, &ix, 12);
            if n > 0 {
                self.ctx.apply_pipeline(&self.pipes.block);
                self.ctx.apply_uniforms(UniformsSource::table(&bu));
                self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.item_buf.vb], index_buffer: self.item_buf.ib, images: vec![self.atlas_tex, self.avg_tex, self.shadow.tex] });
                self.ctx.draw(0, n, 1);
            }
        }

        self.lag.mark("doors+items");
        // other players (and the character preview in the editor), one texture per character
        let preview = self.screen == Screen::Character;
        let title = self.screen == Screen::Title;
        if !title {
            self.title_char = None;
        }
        let third = self.cam_mode > 0 && !preview && !self.player_hidden();
        if third || preview || title || !self.ents.list.is_empty() || !self.gear.shots.is_empty() || self.bobber.is_some() || self.mp.as_ref().map(|m| !m.players.is_empty()).unwrap_or(false) {
            let mut v: Vec<f32> = Vec::new();
            let mut ix: Vec<u32> = Vec::new();
            let mut draws: Vec<(TextureId, i32, i32)> = Vec::new();
            // the title character is drawn in front of everything (its depth squeezed near the camera)
            let mut front_draw: Option<usize> = None;
            let t = self.time as f32;
            if preview {
                let (tex, sk) = self.skin_for(self.look);
                let dh = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::NEG_Z);
                let rh = Vec3::new(-dh.z, 0.0, dh.x);
                let feet = eye + dh * 3.3 - rh * 1.05 - Vec3::Y * 1.12;
                let face = (-dh.x).atan2(dh.z);
                let ang = face + (t * 0.45).sin() * 0.7 + self.look_spin;
                let pose = character::Pose { time: t, expr: character::eye_expr(t, 3.0, 0.5, 0), ..Default::default() };
                let start = ix.len() as i32;
                character::build(&sk, &pose, Mat4::from_translation(feet) * Mat4::from_rotation_y(-ang), (1.0, 0.0), &mut v, &mut ix);
                draws.push((tex, start, ix.len() as i32 - start));
            }
            if title {
                // your character turning slowly on the right of the title screen; click it to edit
                let (tex, sk) = self.skin_for(self.look);
                let dh = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::NEG_Z);
                let rh = Vec3::new(-dh.z, 0.0, dh.x);
                let depth = 3.6;
                let half_h = depth * (fov.to_radians() * 0.5).tan();
                let side = half_h * aspect * 0.52;
                let feet = eye + dh * depth + rh * side - Vec3::Y * half_h * 0.62;
                let face = (-dh.x).atan2(dh.z);
                let ang = face + t * 0.7;
                let pose = character::Pose { time: t, expr: character::eye_expr(t, 3.0, 0.5, 0), ..Default::default() };
                let start = ix.len() as i32;
                character::build(&sk, &pose, Mat4::from_translation(feet) * Mat4::from_rotation_y(-ang), (1.0, 0.0), &mut v, &mut ix);
                front_draw = Some(draws.len());
                draws.push((tex, start, ix.len() as i32 - start));
                // its box on screen, for the click and the button under it
                let (sw, sh) = self.screen_size;
                let px = |p: Vec3| {
                    let c = vp * p.extend(1.0);
                    ((c.x / c.w * 0.5 + 0.5) * sw, (1.0 - (c.y / c.w * 0.5 + 0.5)) * sh)
                };
                let (bx, by) = px(feet);
                let (_, ty) = px(feet + Vec3::Y * 2.05);
                let hh = by - ty;
                self.title_char = Some([bx - hh * 0.28, ty, hh * 0.56, hh]);
            }
            if third {
                // ourselves, seen from outside
                let (tex, sk) = self.skin_for(self.look);
                let feet = self.player.pos + Vec3::new(0.0, self.player.step_smooth + self.player.seat, 0.0);
                let mut pose = self.gait.pose(self.player.yaw, self.player.pitch, t, 7);
                if self.riding.is_some() {
                    pose.sit = 1.0;
                    pose.amount = 0.0;
                    pose.run = 0.0;
                    pose.idle = 0;
                }
                pose.swing = self.swing;
                pose.hold = hold_kind(self.held_item());
                pose.guard = self.guard;
                pose.aim = self.gear.draw.min(1.0).sqrt();
                pose.expr = character::eye_expr(t, 7.0, 0.0, 0);
                let mut base = Mat4::from_translation(feet) * Mat4::from_rotation_y(-self.gait.body);
                if let (Some((_, at, _)), Some((_, phi))) = (self.sleep, self.sleep_bed) {
                    // lying on the bed, face up, head on the pillow
                    pose = character::Pose { time: t, expr: character::expr::SLEEP, ..Default::default() };
                    base = lying_base(at, phi);
                }
                let l = self.world.light(feet.x.floor() as i32, (feet.y + 1.0).floor() as i32, feet.z.floor() as i32);
                let start = ix.len() as i32;
                character::build(&sk, &pose, base, l, &mut v, &mut ix);
                draws.push((tex, start, ix.len() as i32 - start));
                let held = self.held_item();
                let start = ix.len() as i32;
                if held != 0 && self.sleep.is_none() {
                    held_item_3p(held, &pose, base, l, &mut v, &mut ix);
                }
                if self.survival {
                    character::armor_geom(self.inv.armor_code(), &pose, base, l, &mut v, &mut ix);
                }
                if ix.len() as i32 > start {
                    draws.push((self.atlas_tex, start, ix.len() as i32 - start));
                }
            }
            let players: Vec<(character::Look, Vec3)> = self.mp.as_ref().map(|m| m.players.values().map(|r| (r.look, r.pos)).collect()).unwrap_or_default();
            let mut ids: Vec<u32> = self.mp.as_ref().map(|m| m.players.keys().cloned().collect()).unwrap_or_default();
            ids.sort();
            let _ = players;
            for id in ids {
                let Some(look) = self.mp.as_ref().and_then(|m| m.players.get(&id)).map(|r| r.look) else { continue };
                let Some((tex, sk)) = self.skin_ready(SkinKey::Look(look)) else { continue };
                let Some(r) = self.mp.as_ref().and_then(|m| m.players.get(&id)) else { continue };
                if (r.pos - eye).length_squared() > 160.0 * 160.0 {
                    continue;
                }
                let l = self.world.light(r.pos.x.floor() as i32, (r.pos.y + 1.0).floor() as i32, r.pos.z.floor() as i32);
                let start = ix.len() as i32;
                let (pose, base) = mp::avatar_geom(r, &sk, t, l, &mut v, &mut ix);
                draws.push((tex, start, ix.len() as i32 - start));
                let start = ix.len() as i32;
                if r.st.held != 0 && r.st.flags & 128 == 0 {
                    held_item_3p(r.st.held as survival::Item, &pose, base, l, &mut v, &mut ix);
                }
                mp::avatar_armor(r, &pose, base, l, &mut v, &mut ix);
                if ix.len() as i32 > start {
                    draws.push((self.atlas_tex, start, ix.len() as i32 - start));
                }
            }
            if !preview {
                self.entity_geometry(eye, &mut v, &mut ix, &mut draws);
                let start = ix.len() as i32;
                self.xmas_tree_geom(eye, &mut v, &mut ix);
                combat::shots_geom(self, eye, &mut v, &mut ix);
                let look = self.player.look_dir();
                let right = Vec3::new(-look.z, 0.0, look.x).normalize_or_zero();
                let tip = if self.cam_mode == 0 { eye + look * 0.9 + right * 0.45 + Vec3::Y * 0.15 } else { self.player.pos + Vec3::Y * 1.6 + look * 1.2 + right * 0.4 };
                outdoors::bobber_geom(self, tip, &mut v, &mut ix);
                if ix.len() as i32 > start {
                    draws.push((self.atlas_tex, start, ix.len() as i32 - start));
                }
            }
            let n = self.avatar_buf.upload(&mut *self.ctx, &v, &ix, 12);
            if n > 0 {
                self.ctx.apply_pipeline(&self.pipes.block);
                self.ctx.apply_uniforms(UniformsSource::table(&bu));
                for (k, (tex, start, count)) in draws.into_iter().enumerate() {
                    let count = count.min(n - start);
                    if count <= 0 {
                        continue;
                    }
                    if front_draw == Some(k) {
                        let squeeze = Mat4::from_cols(Vec4::new(1.0, 0.0, 0.0, 0.0), Vec4::new(0.0, 1.0, 0.0, 0.0), Vec4::new(0.0, 0.0, 0.05, 0.0), Vec4::new(0.0, 0.0, -0.95, 1.0));
                        let mut fu = bu;
                        fu.mvp = mat(squeeze * vp_gpu);
                        self.ctx.apply_uniforms(UniformsSource::table(&fu));
                    }
                    let second = if tex == self.atlas_tex { self.avg_tex } else { tex };
                    self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.avatar_buf.vb], index_buffer: self.avatar_buf.ib, images: vec![tex, second, self.shadow.tex] });
                    self.ctx.draw(start, count, 1);
                    if front_draw == Some(k) {
                        self.ctx.apply_uniforms(UniformsSource::table(&bu));
                    }
                }
            }
        }

        self.lag.mark("players+entities");
        // particles
        {
            let cam_up = right.cross(dir).normalize_or_zero();
            let mut pv: Vec<f32> = Vec::new();
            let mut pi: Vec<u32> = Vec::new();
            let mut gv: Vec<f32> = Vec::new();
            let mut gi: Vec<u32> = Vec::new();
            let lnorm = lcolor.length();
            // back-to-front so soft edges blend correctly (particles write depth)
            let mut order: Vec<(f32, usize)> = self.particles.iter().enumerate().map(|(i, p)| ((p.pos - eye).length_squared(), i)).collect();
            order.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            for &(_, pi_) in &order {
                let p = &self.particles[pi_];
                // big puffs (volcano smoke) are seen from far away, small ones only nearby
                let far = if p.size > 1.0 || p.smoke > 0 { 420.0 } else if p.size > 0.1 && p.glow { 140.0 } else { 60.0 };
                if (p.pos - eye).length_squared() > far * far {
                    continue;
                }
                let fade = (p.life / p.max_life).min(1.0);
                let fade_in = ((p.max_life - p.life) * 4.0).min(1.0);
                let mut a = p.color[3] * fade.min(fade_in).max(0.0);
                if p.glow {
                    a = p.color[3] * (fade * 2.0).min(1.0) * fade_in;
                    if p.blink > 99.0 {
                        a *= ((t * 2.5 + p.blink).sin() * 0.5 + 0.5).powf(2.0);
                    } else if p.blink > 0.0 {
                        a *= 0.6 + 0.4 * (t * 3.0 + p.blink).sin();
                    }
                }
                let (mut r, mut g, mut b) = (p.color[0], p.color[1], p.color[2]);
                if !p.glow {
                    let (sky, blk) = self.world.light(p.pos.x.floor() as i32, p.pos.y.floor() as i32, p.pos.z.floor() as i32);
                    let l = (sky.powf(1.8) * (0.25 * day + lnorm * 0.5) + blk.powf(1.9) * 2.5).clamp(0.02, 2.0);
                    r *= l;
                    g *= l;
                    b *= l;
                }
                let s = p.size;
                if p.smoke > 0 {
                    // grows as it rises, darker and denser near the fire, paler and thinner up high
                    let age = 1.0 - (p.life / p.max_life).clamp(0.0, 1.0);
                    let ss = s * (1.0 + p.grow * age.sqrt());
                    let a = p.color[3] * ((p.max_life - p.life) * 1.5).min(1.0) * (1.0 - age).powf(1.4);
                    let pale = (0.8 + age * 0.55) / (1.0 + (r.max(g).max(b) - 0.35).max(0.0) * 1.2);
                    let (mut r, mut g, mut b) = (r * pale, g * pale, b * pale);
                    // the bottom of the smoke glows orange from the flames under it
                    let warm = p.blink * (1.0 - age / 0.12).max(0.0);
                    if warm > 0.0 {
                        r += warm * 0.22;
                        g += warm * 0.07;
                    }
                    // light from the fire beneath shouldn't turn the smoke white
                    let m = r.max(g).max(b);
                    if m > 0.55 {
                        let k = 0.55 / m;
                        r *= k;
                        g *= k;
                        b *= k;
                    }
                    let ang = p.spin * (p.max_life - p.life) + p.smoke as f32;
                    let (sa, ca) = ang.sin_cos();
                    let base = (pv.len() / 9) as u32;
                    let code = p.smoke as f32 * 4.0;
                    for (ox, oy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        let (rx, ry) = (ox * ca - oy * sa, ox * sa + oy * ca);
                        let q = p.pos + right * (rx * ss) + cam_up * (ry * ss);
                        pv.extend_from_slice(&[q.x, q.y, q.z, r, g, b, a, ox + 20.0, oy + code]);
                    }
                    pi.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                    continue;
                }
                if p.streak {
                    let d = p.vel.normalize_or_zero();
                    let side = d.cross(eye - p.pos).normalize_or_zero() * s;
                    let tail = p.pos - d * 0.85;
                    let base = (pv.len() / 9) as u32;
                    for q in [p.pos - side, p.pos + side, tail + side, tail - side] {
                        pv.extend_from_slice(&[q.x, q.y, q.z, r, g, b, a, -10.0, 0.0]);
                    }
                    pi.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                    continue;
                }
                let (vv, ii) = if p.glow { (&mut gv, &mut gi) } else { (&mut pv, &mut pi) };
                let base = (vv.len() / 9) as u32;
                let quads: &[f32] = if p.glow { &[1.6, 5.0] } else { &[1.0] };
                for (qi, &scale) in quads.iter().enumerate() {
                    let ss = s * scale;
                    let aa = if qi == 0 { a } else { a * 0.2 };
                    let b0 = base + qi as u32 * 4;
                    for (ox, oy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        let q = p.pos + right * (ox * ss) + cam_up * (oy * ss);
                        let (u, v) = if p.glow || p.round { (ox, oy) } else { (-10.0, 0.0) };
                        vv.extend_from_slice(&[q.x, q.y, q.z, r, g, b, aa, u, v]);
                    }
                    ii.extend_from_slice(&[b0, b0 + 1, b0 + 2, b0, b0 + 2, b0 + 3]);
                }
            }
            // w: the time, so the smoke churns
            let ucol = ColorU { mvp: mat(vp_gpu), org: [orgu[0], orgu[1], orgu[2], (t % 1000.0) as f32] };
            let n = self.part_buf.upload(&mut *self.ctx, &pv, &pi, 9);
            if n > 0 {
                self.ctx.apply_pipeline(&self.pipes.part);
                self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.part_buf.vb], index_buffer: self.part_buf.ib, images: vec![] });
                self.ctx.apply_uniforms(UniformsSource::table(&ucol));
                self.ctx.draw(0, n, 1);
            }
            let n = self.glow_buf.upload(&mut *self.ctx, &gv, &gi, 9);
            if n > 0 {
                self.ctx.apply_pipeline(&self.pipes.glow);
                self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.glow_buf.vb], index_buffer: self.glow_buf.ib, images: vec![] });
                self.ctx.apply_uniforms(UniformsSource::table(&ucol));
                self.ctx.draw(0, n, 1);
            }
        }

        self.lag.mark("particles");
        // water, back to front
        water_list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        if !water_list.is_empty() {
            self.ctx.apply_pipeline(&self.pipes.water);
            let wu = WaterU { mvp: bu.mvp, cam: bu.cam, sun: bu.sun, fogc: bu.fogc, misc: bu.misc, skyz: [zen.x, zen.y, zen.z, 1.0], lcol: bu.lcol, org: bu.org };
            self.ctx.apply_uniforms(UniformsSource::table(&wu));
            for (k, _) in &water_list {
                if !visible(k.0, k.1) {
                    continue;
                }
                if let Some((vb, ib, n)) = self.meshes[k].water {
                    self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![] });
                    self.ctx.draw(0, n, 1);
                }
            }
        }

        // held item (not while lying in bed)
        if !self.in_menu() && self.cam_mode == 0 && self.sleep.is_none() && !self.hud_hidden() {
            let e = self.player.eye();
            let light = self.world.light(e.x.floor() as i32, e.y.floor() as i32, e.z.floor() as i32);
            let (na, nb) = self.build_held(light);
            // hand projection with depth squeezed to the front so it's never inside walls
            let squeeze = Mat4::from_cols(Vec4::new(1.0, 0.0, 0.0, 0.0), Vec4::new(0.0, 1.0, 0.0, 0.0), Vec4::new(0.0, 0.0, 0.01, 0.0), Vec4::new(0.0, 0.0, -0.99, 1.0));
            let hproj = squeeze * Mat4::perspective_rh_gl(70f32.to_radians(), aspect, 0.01, 10.0);
            let pi = std::f32::consts::PI;
            // Minecraft-style swing curve
            let st = 1.0 - self.swing;
            let (s1, s2, s3) = if self.swing > 0.0 { ((st.sqrt() * pi).sin(), (st.sqrt() * 2.0 * pi).sin(), (st * pi).sin()) } else { (0.0, 0.0, 0.0) };
            let held_it = self.held_item();
            let empty = held_it == 0;
            let walk = if self.cfg.view_bob && !self.player.flying { 1.0 } else { 0.0 };
            let ph = self.player.bob;
            let breathe = (t * 1.7).sin() * 0.006;
            let lag = self.hand_lag;
            let pl = (self.place_anim * pi).sin();
            let base = if empty { Vec3::new(0.4, -0.34, -0.72) } else { Vec3::new(0.44, -0.42, -0.76) };
            // the shield comes up in front of you, the bow is pulled back towards the face
            let guard = self.guard;

            let draw = self.gear.draw;
            // the swing depends on what you hold: tools chop from above, swords sweep across
            let hk = hold_kind(held_it);
            let (mut kx, mut chop_y, mut chop_r, mut flat) = (1.0, 0.0, 0.0, 0.0);
            if self.swing > 0.0 {
                let p = (1.0 - self.swing).clamp(0.0, 1.0);
                if hk == character::hold::TOOL {
                    let lift = if p < 0.35 { (p / 0.35).powf(0.7) } else { 1.0 - ((p - 0.35) / 0.65).powf(0.6) };
                    let hit = if p < 0.35 { 0.0 } else { ((p - 0.35) / 0.65 * pi).sin() };
                    kx = 0.45;
                    chop_y = lift * 0.16 - hit * 0.14;
                    chop_r = lift * 0.7 - hit * 0.55;
                } else if hk == character::hold::SWORD {
                    kx = 1.7;
                    flat = s1;
                }
            }
            let anim = Vec3::new(
                -0.28 * s1 * kx + ph.sin() * 0.025 * walk - lag.x * 0.35 - guard * 0.3 - draw * 0.22,
                0.16 * s2 + chop_y - (ph.cos()).abs() * 0.03 * walk + breathe - self.equip * 0.45 - pl * 0.06 - lag.y * 0.3 + guard * 0.12 + draw * 0.1,
                -0.3 * s3 + pl * 0.08 + guard * 0.12 + draw * 0.18 + if draw >= 1.0 { (t * 40.0).sin() * 0.004 } else { 0.0 },
            );
            let hand = Mat4::from_translation(base + anim)
                * Mat4::from_rotation_y(0.32 + 0.75 * s1 * kx.min(1.3) - lag.x * 0.6 + guard * 0.5 + draw * 0.4)
                * Mat4::from_rotation_x(-1.2 + 0.55 * s3 + chop_r + lag.y * 0.5)
                * Mat4::from_rotation_z(-0.18 - 0.3 * s1 - 0.45 * flat)
                * Mat4::from_scale(Vec3::splat(0.5));
            let arm = hand;
            // the held block sits in front of the knuckles and follows the hand
            let model = if held_it == survival::SHIELD {
                // shield: big and facing forward at the bottom right, raised to cover the view when blocking
                let g = guard;
                let p = Vec3::new(0.52 - 0.3 * g, -0.4 + 0.12 * g, -0.82 + 0.15 * g) + anim * Vec3::new(1.0, 1.0, 0.3) + Vec3::new(guard * 0.3, -guard * 0.12, -guard * 0.12);
                Mat4::from_translation(p) * Mat4::from_rotation_y(-0.42 + 0.3 * g) * Mat4::from_rotation_z(-0.06) * Mat4::from_scale(Vec3::splat(0.62))
            } else if !survival::is_block(held_it) && held_it != 0 && survival::tool(held_it).0 == survival::Tool::None {
                // plain items (sticks, coal, ingots, food) rest on the knuckles
                hand * Mat4::from_translation(Vec3::new(0.0, 0.34, 0.12)) * Mat4::from_rotation_x(1.2) * Mat4::from_rotation_y(0.62) * Mat4::from_scale(Vec3::splat(0.42))
            } else if survival::is_block(held_it) || held_it == 0 {
                hand * Mat4::from_translation(Vec3::new(0.0, 0.42, 0.26))
                    * Mat4::from_rotation_x(1.2)
                    * Mat4::from_rotation_y(0.62)
                    * Mat4::from_scale(Vec3::splat(if def(self.hotbar[self.slot]).shape == Shape::Cube { 0.44 } else { 0.62 }))
            } else {
                // tools: the handle goes through the fist, so the tool follows the hand
                hand * Mat4::from_translation(Vec3::new(0.0, 0.3, 0.0))
                    * Mat4::from_rotation_x(1.2)
                    * Mat4::from_rotation_y(-0.5)
                    * Mat4::from_rotation_z(0.35)
                    * Mat4::from_translation(Vec3::new(0.0, 0.25, 0.0))
            };
            // the shield hides the arm holding it
            let arm = if held_it == survival::SHIELD { arm * Mat4::from_translation(Vec3::new(0.0, -0.4, 0.0)) } else { arm };
            // the hand is drawn in camera space: nothing to subtract
            let mut hu = BlockU { mvp: mat(hproj * arm), org: [0.0; 4], ..bu };
            hu.cam = [0.0, -100.0, 0.0, t];
            hu.fogc = [0.0, 0.0, 0.0, 1.0e6];
            hu.misc = [1.0e5, 0.0, 0.0, 1.0];
            hu.ldir = [ldir.x, ldir.y, ldir.z, 0.0];
            hu.hand = [0.0, 0.0, 0.0, 0.0];
            self.ctx.apply_pipeline(&self.pipes.held);
            self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.held_buf.vb], index_buffer: self.held_buf.ib, images: vec![self.atlas_tex, self.avg_tex, self.shadow.tex] });
            if na > 0 {
                let (stex, _) = self.skin_for(self.look);
                self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.held_buf.vb], index_buffer: self.held_buf.ib, images: vec![stex, stex, self.shadow.tex] });
                self.ctx.apply_uniforms(UniformsSource::table(&hu));
                self.ctx.draw(0, na, 1);
                self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.held_buf.vb], index_buffer: self.held_buf.ib, images: vec![self.atlas_tex, self.avg_tex, self.shadow.tex] });
            }
            if nb > 0 {
                hu.mvp = mat(hproj * model);
                self.ctx.apply_uniforms(UniformsSource::table(&hu));
                self.ctx.draw(na, nb, 1);
            }
        }
        self.ctx.end_render_pass();

        self.lag.mark("water+hand");
        // ---------------- post processing ----------------
        let (qw, qh) = ((self.targets.w / 4).max(1) as f32, (self.targets.h / 4).max(1) as f32);
        let tri = Bindings { vertex_buffers: vec![self.tri_buf.0], index_buffer: self.tri_buf.1, images: vec![] };
        let bloom_on = self.cfg.bloom;
        if bloom_on {
            self.ctx.begin_pass(Some(self.targets.bright_pass), PassAction::Nothing);
            self.ctx.apply_pipeline(&self.pipes.bright);
            self.ctx.apply_bindings(&Bindings { images: vec![self.targets.scene], ..tri.clone() });
            self.ctx.apply_uniforms(UniformsSource::table(&PostU { params: [1.0, 0.6, 1.0 / w, 1.0 / h] }));
            self.ctx.draw(0, 3, 1);
            self.ctx.end_render_pass();
            for _ in 0..2 {
                self.ctx.begin_pass(Some(self.targets.blur_pass), PassAction::Nothing);
                self.ctx.apply_pipeline(&self.pipes.blur);
                self.ctx.apply_bindings(&Bindings { images: vec![self.targets.bright], ..tri.clone() });
                self.ctx.apply_uniforms(UniformsSource::table(&PostU { params: [1.6 / qw, 0.0, 0.0, 0.0] }));
                self.ctx.draw(0, 3, 1);
                self.ctx.end_render_pass();
                self.ctx.begin_pass(Some(self.targets.bright_pass), PassAction::Nothing);
                self.ctx.apply_bindings(&Bindings { images: vec![self.targets.blur], ..tri.clone() });
                self.ctx.apply_uniforms(UniformsSource::table(&PostU { params: [0.0, 1.6 / qh, 0.0, 0.0] }));
                self.ctx.draw(0, 3, 1);
                self.ctx.end_render_pass();
            }
        }
        // god rays toward the sun (or moon)
        let mut rays_strength = 0.0;
        let mut rays_tint = lcolor;
        if self.cfg.god_rays && !underwater && cave < 0.7 {
            let lp = vp * (eye + ldir * 1000.0).extend(1.0);
            if lp.w > 0.0 {
                let sx = lp.x / lp.w * 0.5 + 0.5;
                let sy = lp.y / lp.w * 0.5 + 0.5;
                let facing = dir.dot(ldir).max(0.0);
                rays_strength = smoothstep(0.2, 0.9, facing) * (1.0 - cave) * 1.2;
                if ldir.dot(sun) < 0.0 {
                    rays_tint = Vec3::new(0.5, 0.6, 1.0) * 0.6;
                }
                if rays_strength > 0.01 {
                    self.ctx.begin_pass(Some(self.targets.rays_pass), PassAction::Nothing);
                    self.ctx.apply_pipeline(&self.pipes.rays);
                    self.ctx.apply_bindings(&Bindings { images: vec![self.targets.scene], ..tri.clone() });
                    self.ctx.apply_uniforms(UniformsSource::table(&PostU { params: [sx, sy, 1.0, aspect] }));
                    self.ctx.draw(0, 3, 1);
                    self.ctx.end_render_pass();
                }
            }
        }
        rays_tint = rays_tint.normalize_or_zero() * 1.2;

        self.ctx.begin_default_pass(PassAction::clear_color(0.0, 0.0, 0.0, 1.0));
        self.ctx.apply_pipeline(&self.pipes.comp);
        self.ctx.apply_bindings(&Bindings { images: vec![self.targets.scene, self.targets.bright, self.targets.rays], ..tri.clone() });
        let exposure = 0.95 + cave * 0.3 - self.rain_local * 0.08;
        self.ctx.apply_uniforms(UniformsSource::table(&CompU {
            params: [if bloom_on { 0.22 } else { 0.0 }, rays_strength, exposure, t],
            params2: [underwater as i32 as f32, in_lava as i32 as f32, 1.0 / w, 1.0 / h],
            tint: [rays_tint.x, rays_tint.y, rays_tint.z, self.gloom],
        }));
        self.ctx.draw(0, 3, 1);

        self.lag.mark("post fx");
        // ---------------- UI ----------------
        let mut uib = Batch::default();
        let mut icons = Batch::default();
        if let Some(m) = &self.mp {
            let sc = menu::ui_scale(self);
            for r in m.players.values() {
                let head = r.pos + Vec3::new(0.0, 2.4, 0.0);
                let c = vp * head.extend(1.0);
                if c.w <= 0.1 || (head - eye).length() > 64.0 {
                    continue;
                }
                let sx = (c.x / c.w * 0.5 + 0.5) * w;
                let sy = (1.0 - (c.y / c.w * 0.5 + 0.5)) * h;
                let s = (sc * 0.9).max(1.0);
                let tw = Batch::text_width(&r.name, s);
                uib.rect(sx - tw * 0.5 - 4.0, sy - 3.0, tw + 8.0, 7.0 * s + 6.0, [0.0, 0.0, 0.0, 0.45]);
                uib.text(&r.name, sx - tw * 0.5, sy, s, [1.0, 1.0, 1.0, 0.95]);
            }
        }
        if !self.hud_hidden() {
            let sc = menu::ui_scale(self);
            self.entity_labels(&mut uib, vp, w, h, sc);
            self.world_labels(&mut uib, vp, w, h);
        }
        menu::draw_ui(self, &mut uib, &mut icons, t);
        let uu = UiU { screen: [w, h, 0.0, 0.0] };
        let n = self.ui_buf.upload(&mut *self.ctx, &uib.v, &uib.i, 8);
        self.ctx.apply_pipeline(&self.pipes.ui);
        self.ctx.apply_uniforms(UniformsSource::table(&uu));
        if n > 0 {
            self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.ui_buf.vb], index_buffer: self.ui_buf.ib, images: vec![self.font_tex] });
            self.ctx.draw(0, n, 1);
        }
        let n = self.icon_buf.upload(&mut *self.ctx, &icons.v, &icons.i, 8);
        if n > 0 {
            self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.icon_buf.vb], index_buffer: self.icon_buf.ib, images: vec![self.atlas_tex] });
            self.ctx.draw(0, n, 1);
        }
        // the map (its own texture)
        if let Some((_, _, _, zoom)) = self.map_rect() {
            if let Some(tex) = self.map_texture(zoom) {
                let mut mb = Batch::default();
                self.map_quad(&mut mb);
                let n = self.icon_buf.upload(&mut *self.ctx, &mb.v, &mb.i, 8);
                if n > 0 {
                    self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.icon_buf.vb], index_buffer: self.icon_buf.ib, images: vec![tex] });
                    self.ctx.draw(0, n, 1);
                }
            }
        }
        // text that must be above icons (tooltips)
        let mut top = Batch::default();
        if !self.hud_hidden() {
            menu::draw_overlay(self, &mut top);
            self.hud_extras(&mut top);
        }
        self.map_overlay(&mut top);
        if self.screen == Screen::Playing {
            self.portal_overlay(&mut top);
            // falling asleep: the screen darkens
            if let Some((t, _, _)) = self.sleep {
                let (w, h) = self.screen_size;
                let k = (t / (SLEEP_TIME * 0.7)).min(1.0);
                top.rect(0.0, 0.0, w, h, [0.0, 0.0, 0.03, 0.95 * k]);
                let sc = menu::ui_scale(self);
                let z = ["Z", "Zz", "Zzz"][((t * 1.5) as usize) % 3];
                menu::centered(&mut top, z, w * 0.5, h * 0.42, sc * 2.0, [0.8, 0.85, 1.0, 0.4 + 0.5 * k]);
                menu::centered(&mut top, "Shift: get up", w * 0.5, h * 0.42 + 30.0 * sc, sc, [0.8, 0.85, 1.0, 0.6]);
            }
        }
        self.launcher_fix_overlay(&mut top);
        let n = self.ui_buf.upload(&mut *self.ctx, &top.v, &top.i, 8);
        if n > 0 {
            self.ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.ui_buf.vb], index_buffer: self.ui_buf.ib, images: vec![self.font_tex] });
            self.ctx.draw(0, n, 1);
        }

        self.ctx.end_render_pass();
        if self.shot_pending {
            self.shot_pending = false;
            self.take_screenshot();
        }
        self.lag.mark("ui");
        self.ctx.commit_frame();
        let extra = format!("fps {:.0}, chunks {}, particles {}, entities {}, fires {}", self.fps, self.world.chunks.len(), self.particles.len(), self.ents.list.len(), self.fire.active());
        self.lag.end_frame(&extra);
    }

    fn resize_event(&mut self, w: f32, h: f32) {
        self.screen_size = (w, h);
        crate::ui::Batch::set_screen_w(w);
    }

    fn raw_mouse_motion(&mut self, dx: f32, dy: f32) {
        if self.screen == Screen::Playing && self.grabbed {
            let s = 0.0022 * self.cfg.sensitivity;
            let dy = if self.cfg.invert_y { -dy } else { dy };
            self.player.yaw += dx * s;
            self.player.pitch = (self.player.pitch - dy * s).clamp(-1.55, 1.55);
            self.hand_lag += Vec2::new(dx * s, -dy * s);
        }
    }

    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if self.dragging.is_some() {
            menu::drag(self);
        }
    }

    fn mouse_wheel_event(&mut self, _x: f32, y: f32) {
        if self.screen == Screen::Map && y != 0.0 {
            self.map_scroll(y);
            return;
        }
        if self.screen == Screen::Singleplayer && y != 0.0 {
            if y < 0.0 {
                self.world_scroll = (self.world_scroll + 1).min(self.worlds.len().saturating_sub(1));
            } else {
                self.world_scroll = self.world_scroll.saturating_sub(1);
            }
            return;
        }
        if self.screen == Screen::Inventory && self.survival && y != 0.0 {
            let l = menu::surv_layout(self);
            let n = survival::RECIPES.len().saturating_sub(l.vis);
            if y < 0.0 {
                self.craft_scroll = (self.craft_scroll + 1).min(n);
            } else {
                self.craft_scroll = self.craft_scroll.saturating_sub(1);
            }
            return;
        }
        if self.screen != Screen::Playing || y == 0.0 {
            return;
        }
        if y < 0.0 {
            self.slot = (self.slot + 1) % 9;
        } else {
            self.slot = (self.slot + 8) % 9;
        }
        let it = self.held_item();
        self.say(if it == 0 { "Empty Hand" } else { survival::name(it) });
    }

    fn mouse_button_down_event(&mut self, b: MouseButton, x: f32, y: f32) {
        self.text_edit_click();
        self.mouse = (x, y);
        if self.lfix.is_some() {
            self.launcher_fix_click(x, y);
            return;
        }
        match self.screen {
            Screen::Playing => {
                if !self.grabbed {
                    self.grab(true);
                    return;
                }
                match b {
                    MouseButton::Left => {
                        self.lmb = true;
                        if self.survival {
                            self.lmb_fresh = true;
                            self.act_cd = 0.0;
                        } else {
                            self.act(false);
                            self.act_cd = 0.3;
                        }
                    }
                    MouseButton::Right => {
                        self.rmb = true;
                        self.gear.rmb_fresh = true;
                        self.act(true);
                        self.gear.rmb_fresh = false;
                        self.act_cd = 0.3;
                    }
                    MouseButton::Middle => {
                        if let Some(hit) = &self.target {
                            let id = if is_wall_torch(hit.block) { TORCH } else { hit.block };
                            if self.survival {
                                if let Some(i) = self.hotbar.iter().position(|&h| h == id) {
                                    self.slot = i;
                                }
                            } else if def(id).placeable && id != BEDROCK {
                                if let Some(i) = self.hotbar.iter().position(|&h| h == id) {
                                    self.slot = i;
                                } else {
                                    self.hotbar[self.slot] = id;
                                    self.hot_items[self.slot] = 0;
                                }
                                self.say(def(id).name);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Screen::Chest => {
                let shift = self.keys.contains(&KeyCode::LeftShift) || self.keys.contains(&KeyCode::RightShift);
                if matches!(b, MouseButton::Left | MouseButton::Right) {
                    menu::chest_click(self, x, y, b == MouseButton::Right, shift);
                }
            }
            Screen::Trade => {
                if b == MouseButton::Left {
                    self.trade_click(x, y);
                }
            }
            Screen::Map => {
                if b == MouseButton::Right {
                    self.map_right_click(x, y);
                }
            }
            Screen::Inventory if self.survival => {
                let shift = self.keys.contains(&KeyCode::LeftShift) || self.keys.contains(&KeyCode::RightShift);
                if matches!(b, MouseButton::Left | MouseButton::Right) {
                    menu::inv_click(self, x, y, b == MouseButton::Right, shift);
                }
            }
            Screen::Inventory => {
                let (x0, y0, cell, cols) = self.inventory_layout();
                let pal = Self::palette();
                for (i, &id) in pal.iter().enumerate() {
                    let cx = x0 + (i % cols) as f32 * cell;
                    let cy = y0 + (i / cols) as f32 * cell;
                    if x >= cx && x < cx + cell && y >= cy && y < cy + cell {
                        if survival::is_block(id) {
                            self.hotbar[self.slot] = id as BlockId;
                            self.hot_items[self.slot] = 0;
                        } else {
                            self.hotbar[self.slot] = AIR;
                            self.hot_items[self.slot] = id;
                        }
                        self.say(survival::name(id));
                        self.click_sound();
                    }
                }
            }
            _ => {
                if b == MouseButton::Left {
                    menu::click(self, x, y);
                }
            }
        }
    }

    fn mouse_button_up_event(&mut self, b: MouseButton, _x: f32, _y: f32) {
        match b {
            MouseButton::Left => {
                self.lmb = false;
                if self.dragging.take().is_some() {
                    self.apply_settings();
                }
            }
            MouseButton::Right => self.rmb = false,
            _ => {}
        }
    }

    fn char_event(&mut self, c: char, _m: KeyMods, _repeat: bool) {
        // (AltGr on Windows reports Ctrl+Alt: those letters are typed normally)
        if c.is_control() || ((_m.ctrl || _m.logo) && !_m.alt) {
            return;
        }
        self.text_edit_char(c);
        if self.waypoint_char(c) {
            return;
        }
        if self.chat_open {
            if self.chat_input.chars().count() < 200 {
                self.chat_input.push(c);
            }
            return;
        }
        if self.screen == Screen::Friends {
            self.friends_char(c);
            return;
        }
        if self.screen == Screen::Multiplayer && self.focus == 3 {
            // a 6-letter code, or an address for a direct connection ("1.2.3.4", "name.org:25570")
            if self.join_code.len() < 60 && (c.is_ascii_alphanumeric() || ".:-[]".contains(c)) {
                self.join_code.push(c);
            }
            return;
        }
        if self.screen != Screen::CreateWorld {
            return;
        }
        let field = match self.focus {
            1 => &mut self.new_name,
            2 => &mut self.new_seed,
            _ => return,
        };
        if field.chars().count() < 28 && (c.is_ascii_graphic() || c == ' ') {
            field.push(c);
        }
    }

    fn key_down_event(&mut self, k: KeyCode, _m: KeyMods, repeat: bool) {
        if self.lfix.is_some() {
            return;
        }
        if self.text_edit_key(k, _m) {
            return;
        }
        if self.waypoint_key(k) {
            return;
        }
        if self.chat_open {
            match k {
                KeyCode::Escape => {
                    self.chat_open = false;
                    self.chat_input.clear();
                }
                KeyCode::Backspace => {
                    self.chat_input.pop();
                }
                KeyCode::Enter | KeyCode::KpEnter => {
                    let t = std::mem::take(&mut self.chat_input);
                    self.chat_open = false;
                    self.mp_chat(t);
                }
                _ => {}
            }
            return;
        }
        if self.screen == Screen::Playing && !repeat && (k == KeyCode::Enter || k == KeyCode::KpEnter) {
            self.chat_open = true;
            self.keys.clear();
            self.lmb = false;
            self.rmb = false;
            return;
        }
        if self.screen == Screen::Friends && k != KeyCode::Escape && self.friends_key(k) {
            return;
        }
        if self.screen == Screen::Multiplayer && self.focus == 3 {
            match k {
                KeyCode::Backspace => {
                    self.join_code.pop();
                    return;
                }
                KeyCode::Enter | KeyCode::KpEnter => {
                    let c = self.join_code.clone();
                    if menu::joinable(&c) {
                        match net::check_join(&c) {
                            Ok(()) => self.mp_join(&c),
                            Err(e) => self.mp_error = e,
                        }
                    }
                    return;
                }
                _ => {}
            }
        }
        self.keys.insert(k);
        if self.screen == Screen::CreateWorld {
            match k {
                KeyCode::Backspace => {
                    match self.focus {
                        1 => { self.new_name.pop(); }
                        2 => { self.new_seed.pop(); }
                        _ => {}
                    }
                    return;
                }
                KeyCode::Tab => {
                    self.focus = if self.focus == 1 { 2 } else { 1 };
                    return;
                }
                KeyCode::Enter | KeyCode::KpEnter => {
                    self.click_sound();
                    self.create_and_enter();
                    return;
                }
                _ => {}
            }
        }
        if repeat {
            return;
        }
        match k {
            KeyCode::Escape => match self.screen {
                Screen::Playing => {
                    self.screen = Screen::Paused;
                    self.grab(false);
                    self.lmb = false;
                    self.rmb = false;
                    self.click_sound();
                }
                Screen::Inventory => self.close_inventory(),
                Screen::Chest => self.close_chest(),
                Screen::Trade => self.close_trade(),
                Screen::Map => self.close_inventory(),
                Screen::Friends => self.close_friends(),
                Screen::Achievements => {
                    self.screen = Screen::Paused;
                    self.click_sound();
                }
                Screen::Paused => {
                    self.start_playing();
                }
                Screen::Dead => {}
                Screen::Settings(_) => {
                    self.apply_settings();
                    self.screen = self.settings_back;
                }
                Screen::Singleplayer | Screen::Multiplayer | Screen::Character => self.screen = Screen::Title,
                Screen::Invite => self.screen = Screen::Paused,
                Screen::CreateWorld => self.screen = Screen::Singleplayer,
                Screen::Loading if self.mp.is_some() => self.quit_to_title(),
                Screen::Title | Screen::Loading => {}
            },
            KeyCode::E => match self.screen {
                Screen::Playing => {
                    self.screen = Screen::Inventory;
                    self.grab(false);
                    self.lmb = false;
                    self.rmb = false;
                }
                Screen::Inventory => self.close_inventory(),
                Screen::Chest => self.close_chest(),
                Screen::Trade => self.close_trade(),
                _ => {}
            },
            KeyCode::F1 => self.hide_hud = !self.hide_hud,
            KeyCode::F2 => self.shot_pending = true,
            KeyCode::F3 => self.show_debug = !self.show_debug,
            KeyCode::F5 => {
                if self.screen == Screen::Playing {
                    self.cam_mode = (self.cam_mode + 1) % 3;
                }
            }
            KeyCode::F6 => self.save_now(),
            KeyCode::LeftShift if self.riding.is_some() && self.screen == Screen::Playing => self.dismount(),
            KeyCode::M if self.screen == Screen::Playing && !self.chat_open => self.open_map(),
            KeyCode::M if self.screen == Screen::Map => self.close_inventory(),
            KeyCode::N if self.screen == Screen::Map => self.start_waypoint(),
            KeyCode::F11 => {
                self.cfg.fullscreen = !self.cfg.fullscreen;
                self.apply_settings();
            }
            KeyCode::F => {
                if self.screen == Screen::Playing && !self.survival {
                    self.player.flying = !self.player.flying;
                    self.player.vel = Vec3::ZERO;
                    self.audio.play(Sfx::Whoosh, 0.6);
                    self.say(if self.player.flying { "Flight on" } else { "Flight off" });
                }
            }
            KeyCode::T => self.time_fast = self.mp_role() != Some(mp::Role::Client) && !self.survival,
            KeyCode::Q => {
                if self.screen == Screen::Playing {
                    let ctrl = _m.ctrl;
                    self.drop_item(ctrl);
                }
            }
            KeyCode::Equal | KeyCode::KpAdd => {
                self.cfg.render_distance = (self.cfg.render_distance + 2).min(MAX_RD);
                let s = format!("Render distance {}", self.cfg.render_distance);
                self.say(&s);
                self.cfg.save();
            }
            KeyCode::Minus | KeyCode::KpSubtract => {
                self.cfg.render_distance = (self.cfg.render_distance - 2).max(4);
                let s = format!("Render distance {}", self.cfg.render_distance);
                self.say(&s);
                self.cfg.save();
            }
            _ => {}
        }
        if self.screen == Screen::Playing {
            let num = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9];
            if let Some(i) = num.iter().position(|&n| n == k) {
                self.slot = i;
                let it = self.held_item();
                self.say(if it == 0 { "Empty Hand" } else { survival::name(it) });
            }
        }
        // survival inventory: number keys move the hovered stack into that hotbar slot
        if self.screen == Screen::Inventory && self.survival {
            let num = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9];
            if let Some(i) = num.iter().position(|&n| n == k) {
                if let Some(j) = menu::inv_slot_at(self, self.mouse.0, self.mouse.1) {
                    self.inv.slots.swap(i, j);
                    self.sync_hotbar();
                }
            }
        }
    }

    fn key_up_event(&mut self, k: KeyCode, _m: KeyMods) {
        self.keys.remove(&k);
        if k == KeyCode::T {
            self.time_fast = false;
        }
    }

    fn window_restored_event(&mut self) {
        self.minimized = false;
    }

    fn window_minimized_event(&mut self) {
        self.minimized = true;
        if self.screen == Screen::Playing {
            self.screen = Screen::Paused;
            self.grab(false);
        }
        self.keys.clear();
    }

    fn quit_requested_event(&mut self) {
        self.save_now();
        self.mp_close();
        self.cfg.save();
    }
}

impl Stage {
    /// main-menu screens (no HUD, background world only)
    pub fn in_menu(&self) -> bool {
        matches!(self.screen, Screen::Title | Screen::Singleplayer | Screen::CreateWorld | Screen::Loading)
            || matches!(self.screen, Screen::Multiplayer | Screen::Character)
            || (matches!(self.screen, Screen::Settings(_)) && self.settings_back == Screen::Title)
            || (self.screen == Screen::Friends && self.friends_back == Screen::Title)
    }
    pub fn quit(&mut self) {
        self.save_now();
        self.cfg.save();
        // back to the launcher we were started from
        let args: Vec<String> = std::env::args().collect();
        if let Some(p) = args.iter().position(|a| a == "--launcher").and_then(|i| args.get(i + 1)) {
            let path = std::path::PathBuf::from(p);
            if path.exists() {
                let mut cmd = std::process::Command::new(&path);
                if let Some(dir) = path.parent() {
                    cmd.current_dir(dir);
                }
                let _ = cmd.spawn();
            }
        }
        app_quit();
    }
    pub fn save_world_public(&mut self) {
        self.save_now();
    }
    pub fn fps(&self) -> f32 {
        self.fps
    }
    pub fn debug_lines(&self) -> Vec<String> {
        let p = self.player.pos;
        let hours = ((self.tod * 24.0 + 6.0) % 24.0) as i32;
        let mins = (((self.tod * 24.0 + 6.0) % 1.0) * 60.0) as i32;
        vec![
            format!("FPS {:.0}", self.fps),
            format!("XYZ {:.1} {:.1} {:.1}", p.x, p.y, p.z),
            format!("BIOME {}", self.biome.name()),
            format!("CHUNKS {} MESHES {} QUEUE {}", self.world.chunks.len(), self.meshes.len(), self.workers.queued()),
            format!("RENDER DIST {}", self.cfg.render_distance),
            format!("TIME {:02}:{:02}", hours, mins),
            format!("PARTICLES {}", self.particles.len()),
            self.entity_debug().to_uppercase(),
            format!("FLY {}", if self.player.flying { "ON" } else { "OFF" }),
            format!("WEATHER {} {:.0}% (outside {:.0}%)", if self.rain_target > 0.0 { if self.storm { "STORM" } else { "RAIN" } } else { "CLEAR" }, self.rain_local * 100.0, self.exposure * 100.0),
        ]
    }
    pub fn show_debug(&self) -> bool {
        self.show_debug
    }
    pub fn spawned(&self) -> bool {
        self.spawned
    }
    pub fn seed(&self) -> u64 {
        self.world.seed
    }
    pub fn hotbar(&self) -> ([BlockId; 9], usize) {
        (self.hotbar, self.slot)
    }
    pub fn msg(&self) -> (&str, f32) {
        (&self.msg.0, (self.time - self.msg.1) as f32)
    }
    pub fn banner(&self) -> (&str, f32) {
        (&self.banner.0, (self.time - self.banner.1) as f32)
    }
    pub fn underwater_tint(&self) -> bool {
        self.player.head_in_water
    }
}

/// any item: blocks as small blocks, the rest as pixel sprites extruded into 3D
pub fn item_geom_any(item: survival::Item, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    if survival::is_block(item) {
        item_geom(item as BlockId, light, v, ix);
        return;
    }
    let Some(tile) = survival::sprite_tile(item) else { return };
    let Some(si) = atlas::sprite_index(tile) else {
        // a plant-like tile (wheat): crossed quads
        item_geom(WHEAT, light, v, ix);
        return;
    };
    let mask = &atlas::item_masks()[si];
    let (tu, tv) = atlas::tile_uv(tile);
    let ts = 1.0 / atlas::PER_ROW as f32;
    let px = 1.0 / 16.0;
    let th = 0.5 * px; // half thickness
    let bl = light.1;
    let mut quad = |p: [[f32; 3]; 4], u: f32, vv: f32, du: f32, dv: f32, sh: f32, face: f32| {
        let b = (v.len() / 12) as u32;
        let uvs = [(u, vv + dv), (u + du, vv + dv), (u + du, vv), (u, vv)];
        for k in 0..4 {
            v.extend_from_slice(&[p[k][0], p[k][1], p[k][2], tu + uvs[k].0 * ts, tv + uvs[k].1 * ts, light.0, sh, 0.0, face, bl, bl * 0.8, bl * 0.6]);
        }
        ix.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    // front and back faces: whole tile (transparent pixels are cut by the alpha test)
    quad([[-0.5, -0.5, th], [0.5, -0.5, th], [0.5, 0.5, th], [-0.5, 0.5, th]], 0.0, 0.0, 1.0, 1.0, 1.0, 4.0);
    quad([[0.5, -0.5, -th], [-0.5, -0.5, -th], [-0.5, 0.5, -th], [0.5, 0.5, -th]], 1.0, 0.0, -1.0, 1.0, 0.8, 5.0);
    // edges where an opaque pixel meets a transparent one
    let op = |x: i32, y: i32| x >= 0 && y >= 0 && x < 16 && y < 16 && mask[y as usize][x as usize];
    for y in 0..16i32 {
        for x in 0..16i32 {
            if !op(x, y) {
                continue;
            }
            let x0 = -0.5 + x as f32 * px;
            let x1 = x0 + px;
            let y1 = 0.5 - y as f32 * px;
            let y0 = y1 - px;
            let u = (x as f32 + 0.5) / 16.0;
            let w = (y as f32 + 0.5) / 16.0;
            let d = 0.0001;
            if !op(x - 1, y) {
                quad([[x0, y0, -th], [x0, y0, th], [x0, y1, th], [x0, y1, -th]], u, w, d, d, 0.75, 1.0);
            }
            if !op(x + 1, y) {
                quad([[x1, y0, th], [x1, y0, -th], [x1, y1, -th], [x1, y1, th]], u, w, d, d, 0.75, 0.0);
            }
            if !op(x, y - 1) {
                quad([[x0, y1, th], [x1, y1, th], [x1, y1, -th], [x0, y1, -th]], u, w, d, d, 1.0, 2.0);
            }
            if !op(x, y + 1) {
                quad([[x0, y0, -th], [x1, y0, -th], [x1, y0, th], [x0, y0, th]], u, w, d, d, 0.6, 3.0);
            }
        }
    }
}

/// grass-like plants that a placed block simply replaces
fn replaceable(b: BlockId) -> bool {
    matches!(b, AIR | TALL_GRASS | DEAD_BUSH) || (WATER_FLOW..=LAVA_FLOW + 2).contains(&b)
}

/// geometry of a block/item centred on the origin (unit size), appended to v/ix
pub fn item_geom(id: BlockId, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let d = def(id);
    let ts = 1.0 / atlas::PER_ROW as f32;
    let emiss = |t: u8| if tile_emissive(t) { 2.0 } else { 0.0 };
    let bl = light.1;
    if d.shape == Shape::Model {
        for (pos, uv, f, em) in models::quads(id) {
        let b = (v.len() / 12) as u32;
        for k in 0..4 {
            let p = pos[k];
            let sc = 1.5;
            v.extend_from_slice(&[(p[0] - 0.5) * sc, (p[1] - 0.45) * sc, (p[2] - 0.5) * sc, uv[k][0], uv[k][1], light.0, [0.85, 0.85, 1.0, 0.6, 0.75, 0.75][f], if em { 2.0 } else { 0.0 }, f as f32, bl, bl * 0.8, bl * 0.6]);
        }
        ix.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    } else if d.shape == Shape::Cross {
        let tile = d.tex[1];
        let (tu, tv) = atlas::tile_uv(tile);
        for side in 0..2 {
        let b = (v.len() / 12) as u32;
        let xs: [f32; 2] = if side == 0 { [-0.5, 0.5] } else { [0.5, -0.5] };
        let q = [(xs[0], -0.5, 0.0, 1.0), (xs[1], -0.5, 1.0, 1.0), (xs[1], 0.5, 1.0, 0.0), (xs[0], 0.5, 0.0, 0.0)];
        for (x, y, u, vv) in q {
            v.extend_from_slice(&[x, y, 0.0, tu + u * ts, tv + vv * ts, light.0, 1.0, emiss(tile), 6.0, bl, bl * 0.8, bl * 0.6]);
        }
        ix.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    } else {
        let faces: [([f32; 3], [f32; 3], [f32; 3], usize, f32, f32); 6] = [
        ([0.5, -0.5, 0.5], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 1, 0.85, 0.0),
        ([-0.5, -0.5, -0.5], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 1, 0.85, 1.0),
        ([-0.5, 0.5, 0.5], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0], 0, 1.0, 2.0),
        ([-0.5, -0.5, -0.5], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 2, 0.6, 3.0),
        ([-0.5, -0.5, 0.5], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1, 0.75, 4.0),
        ([0.5, -0.5, -0.5], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1, 0.75, 5.0),
        ];
        for (o, u, w, ti, sh, fi) in faces {
        let tile = d.tex[ti];
        let (tu, tv) = atlas::tile_uv(tile);
        let b = (v.len() / 12) as u32;
        for (cu, cv) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let p = [o[0] + u[0] * cu + w[0] * cv, o[1] + u[1] * cu + w[1] * cv, o[2] + u[2] * cu + w[2] * cv];
            let vv = if ti == 1 { 1.0 - cv } else { cv };
            v.extend_from_slice(&[p[0], p[1], p[2], tu + cu * ts * 0.999, tv + vv * ts * 0.999, light.0, sh, emiss(tile), fi, bl, bl * 0.8, bl * 0.6]);
        }
        ix.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    }
}

/// one textured box for the hand rig; `uv` is a pixel rect of the tile used on every face
#[allow(clippy::too_many_arguments)]
fn make_icon() -> conf::Icon {
    let (atlas_px, _) = atlas::build();
    let (tu, tv) = atlas::tile_uv(t::CRYSTAL);
    let ox = (tu * atlas::ATLAS as f32) as usize;
    let oy = (tv * atlas::ATLAS as f32) as usize;
    let sample = |size: usize| -> Vec<u8> {
        let mut out = vec![0u8; size * size * 4];
        for y in 0..size {
            for x in 0..size {
                let sx = ox + x * atlas::TILE / size;
                let sy = oy + y * atlas::TILE / size;
                let o = (sy * atlas::ATLAS + sx) * 4;
                let d = (y * size + x) * 4;
                out[d..d + 4].copy_from_slice(&atlas_px[o..o + 4]);
                out[d + 3] = 255;
            }
        }
        out
    };
    let mut icon = conf::Icon { small: [0; 16 * 16 * 4], medium: [0; 32 * 32 * 4], big: [0; 64 * 64 * 4] };
    icon.small.copy_from_slice(&sample(16));
    icon.medium.copy_from_slice(&sample(32));
    icon.big.copy_from_slice(&sample(64));
    icon
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let mut p = world::save_path();
        p.set_file_name("aetherblock_crash.txt");
        let _ = std::fs::write(p, format!("AetherBlock crashed:\n{}\n", info));
    }));
    let conf = conf::Conf {
        icon: Some(make_icon()),
        window_title: "AetherBlock".to_string(),
        // test hook: AETHER_WIN=WxH opens the window at another size
        window_width: std::env::var("AETHER_WIN").ok().and_then(|s| s.split('x').next()?.parse().ok()).unwrap_or(1280),
        window_height: std::env::var("AETHER_WIN").ok().and_then(|s| s.split('x').nth(1)?.parse().ok()).unwrap_or(720),
        high_dpi: false,
        window_resizable: true,
        sample_count: 1,
        platform: conf::Platform { swap_interval: Some(1), ..Default::default() },
        ..Default::default()
    };
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--server") {
        server::run(args);
        return;
    }
    miniquad::start(conf, || Box::new(Stage::new()));
}

/// which stance goes with an item in the right hand
pub fn hold_kind(item: survival::Item) -> u8 {
    use character::hold;
    if item == 0 {
        return hold::NONE;
    }
    if item == survival::SHIELD {
        return hold::SHIELD;
    }
    if item == survival::BOW {
        return hold::BOW;
    }
    if survival::is_block(item) {
        let b = item as BlockId;
        return if b == TORCH || def(b).light > 0 && def(b).shape != Shape::Cube { hold::TORCH } else { hold::BLOCK };
    }
    match survival::tool(item).0 {
        survival::Tool::Sword => hold::SWORD,
        survival::Tool::None => hold::ITEM,
        _ => hold::TOOL,
    }
}

/// an item in a character's hand, seen from outside (`hand` from character::hand_frame, block units)
pub fn held_item_3p(item: survival::Item, pose: &character::Pose, base: Mat4, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    let hand = character::hand_frame(pose, base);
    // how each kind of item sits in the fist: tilt forward, then a shift (in, along the arm,
    // back) that puts the handle through the fist
    let adj = match pose.hold {
        character::hold::TORCH => [0.0, 0.18, -0.1, -0.05], // upright, the stick in the fist
        character::hold::SWORD => [-0.1, 0.23, -0.23, -0.1], // blade up and a little forward, grip in the fist
        character::hold::TOOL => [0.25, 0.23, -0.23, -0.1], // head up in front, handle in the fist
        _ => [0.0, 0.0, 0.0, 0.0],
    };
    // undo the resting bend of shoulder and elbow so the item keeps its angle in the world
    let adj = [adj[0] - character::hold_shoulder(pose.hold) - character::hold_elbow(pose.hold), adj[1], adj[2], adj[3]];
    let hand = hand * Mat4::from_translation(Vec3::new(adj[3], adj[1], adj[2])) * Mat4::from_rotation_x(adj[0]);
    let start = v.len();
    item_geom_any(item, light, v, ix);
    let q = std::f32::consts::FRAC_PI_2;
    let m = if item == survival::SHIELD {
        // the shield is strapped to the forearm: facing out at the side, facing forward when raised
        let k = base.x_axis.truncate().length();
        let body = Mat4::from_cols(base.x_axis / k, base.y_axis / k, base.z_axis / k, hand.w_axis);
        if pose.guard > 0.5 {
            body * Mat4::from_translation(Vec3::new(-0.2, 0.12, -0.1)) * Mat4::from_scale(Vec3::splat(0.62))
        } else {
            body * Mat4::from_translation(Vec3::new(0.12, 0.2, 0.0)) * Mat4::from_rotation_y(q) * Mat4::from_scale(Vec3::splat(0.62))
        }
    } else if item == survival::BOW {
        // the bow stands upright, gripped in the middle
        // (kept upright while the arms are raised to shoot)
        hand * Mat4::from_translation(Vec3::new(-0.05, 0.05, 0.08)) * Mat4::from_rotation_x(-1.45 * pose.aim) * Mat4::from_rotation_y(q) * Mat4::from_scale(Vec3::splat(0.6))
    } else if survival::is_block(item) {
        let cube = def(item as BlockId).shape == Shape::Cube;
        hand * Mat4::from_translation(Vec3::new(0.0, if cube { -0.08 } else { 0.1 }, -0.12)) * Mat4::from_rotation_y(0.6) * Mat4::from_scale(Vec3::splat(if cube { 0.3 } else { 0.42 }))
    } else if survival::tool(item).0 != survival::Tool::None {
        // the handle goes through the fist, blade forward and up, the flat side facing out
        hand * Mat4::from_rotation_x(-0.35) * Mat4::from_scale(Vec3::splat(0.7)) * Mat4::from_translation(Vec3::new(0.0, 0.3, -0.3)) * Mat4::from_rotation_y(q)
    } else {
        hand * Mat4::from_translation(Vec3::new(0.0, -0.05, -0.1)) * Mat4::from_rotation_y(q) * Mat4::from_scale(Vec3::splat(0.45))
    };
    let mut i = start;
    while i + 12 <= v.len() {
        let p = m.transform_point3(Vec3::new(v[i], v[i + 1], v[i + 2]));
        v[i] = p.x;
        v[i + 1] = p.y;
        v[i + 2] = p.z;
        i += 12;
    }
}

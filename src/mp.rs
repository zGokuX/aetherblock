// Multiplayer glue: hosting through a relay room, joining friends, syncing the world,
// other players' avatars, chat, presence and friends/invites for the menus.
use crate::blocks::*;
use crate::net::{self, Conn, NetIn, PState, R, W};
use crate::world::{chunk_of, CHUNK_VOL, CW};
use crate::{Screen, Stage};
use glam::{Mat4, Vec3};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

#[derive(PartialEq, Clone, Copy)]
pub enum Role {
    Host,
    Client,
}

pub struct Remote {
    pub name: String,
    pub talk: f32,
    /// host-side anti-abuse budgets (refilled over time)
    set_budget: f32,
    act_budget: f32,
    say_cd: f32,
    look_cd: f32,
    moved: bool,
    /// a far jump reported once (portal, respawn...): taken when the next update agrees
    far_jump: Option<[f32; 3]>,
    pub look: crate::character::Look,
    pub st: PState,
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub anim: f32,
    pub speed: f32,
    pub swing: f32,
    /// seconds without moving or turning (looks around when idle for a while)
    pub still: f32,
    pub gait: crate::character::Gait,
}

pub struct Mp {
    pub role: Role,
    pub conn: Conn,
    pub code: String,
    pub my_id: u32,
    pub players: HashMap<u32, Remote>,
    send_t: f32,
    time_t: f32,
    /// host: chunks still to send to each client
    queues: HashMap<u32, VecDeque<(i32, i32)>>,
    pub ready: bool,
    pub world_name: String,
    /// client: seconds spent waiting for the host's world
    pub wait_t: f32,
    /// client: this world runs on a server signed in with my own account (its presence counts)
    pub own_server: bool,
}

#[derive(Clone, Default)]
pub struct FriendInfo {
    pub name: String,
    pub online: bool,
    pub status: String,
    pub room: Option<String>,
    pub world: Option<String>,
    /// messages from them not read yet
    pub unread: u32,
    /// when they were last online (None: never, or an old server)
    pub seen: Option<std::time::Instant>,
}

#[derive(Clone, Default)]
pub struct SocialData {
    pub friends: Vec<FriendInfo>,
    pub invites: Vec<(i64, String, String, String)>,
    /// friend requests waiting for an answer
    pub incoming: Vec<String>,
}

impl SocialData {
    /// things waiting for you: requests, invites, unread messages
    pub fn pending(&self) -> u32 {
        self.incoming.len() as u32 + self.invites.len() as u32 + self.friends.iter().map(|f| f.unread).sum::<u32>()
    }
}

pub enum MpMsg {
    Room(Result<String, String>),
    Social(SocialData),
    /// a friends action finished: fresh friends list and a message to show
    SocialInfo(SocialData, String),
    /// conversation with a friend: (name, [(mine, text)]) or an error
    Chat(String, Result<Vec<(bool, String)>, String>),
    Info(String),
    /// the address the internet sees for this computer (for direct connections)
    MyIp(String),
    /// the profile on the server: (look, achievements)
    Profile(Result<(Option<String>, Option<String>), String>),
    /// saving the profile failed: try again later
    ProfileFailed,
}

/// friends, requests and invites from the server
pub fn fetch_social(s: &net::Session) -> SocialData {
    let mut d = SocialData::default();
    if let Ok(r) = crate::http::api(&s.api, &s.token, "GET", "/friends", None) {
        let j = r.json();
        for f in j["friends"].as_array().cloned().unwrap_or_default() {
            d.friends.push(FriendInfo {
                name: f["name"].as_str().unwrap_or("").into(),
                online: f["online"].as_bool().unwrap_or(false),
                status: f["status"].as_str().unwrap_or("").into(),
                room: f["room"].as_str().map(|x| x.to_string()),
                world: f["world"].as_str().map(|x| x.to_string()),
                unread: f["unread"].as_u64().unwrap_or(0) as u32,
                seen: crate::ui::seen_instant(f["seen"].as_u64()),
            });
        }
        d.incoming = j["incoming"].as_array().cloned().unwrap_or_default().iter().filter_map(|v| v.as_str().map(|x| x.to_string())).collect();
    }
    if let Ok(r) = crate::http::api(&s.api, &s.token, "GET", "/invites", None) {
        for i in r.json()["invites"].as_array().cloned().unwrap_or_default() {
            d.invites.push((i["id"].as_i64().unwrap_or(0), i["from_name"].as_str().unwrap_or("").into(), i["room"].as_str().unwrap_or("").into(), i["world"].as_str().unwrap_or("").into()));
        }
    }
    d
}

/// a conversation with a friend
pub fn fetch_chat(s: &net::Session, name: &str) -> Result<Vec<(bool, String)>, String> {
    let r = crate::http::api(&s.api, &s.token, "GET", &format!("/messages?with={}", crate::http::urlencode(name)), None)?;
    if !r.ok() {
        return Err(r.error());
    }
    Ok(r.json()["messages"].as_array().cloned().unwrap_or_default().iter().map(|m| (m["mine"].as_bool().unwrap_or(false), m["text"].as_str().unwrap_or("").to_string())).collect())
}

pub struct ChatLine {
    pub text: String,
    pub time: f64,
    pub color: [f32; 4],
}

impl Stage {
    pub fn mp_role(&self) -> Option<Role> {
        self.mp.as_ref().map(|m| m.role)
    }

    pub fn chat_add(&mut self, text: String, color: [f32; 4]) {
        if crate::is_server() {
            self.server_log.push(text.clone());
        }
        self.chat.push(ChatLine { text, time: self.time, color });
        if self.chat.len() > 60 {
            self.chat.remove(0);
        }
    }

    pub fn spawn_http<F: FnOnce(&net::Session) -> MpMsg + Send + 'static>(&self, f: F) {
        let Some(s) = self.session.clone() else { return };
        let tx = self.mp_tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f(&s));
        });
    }

    /// host: create a room and connect to it
    pub fn mp_open(&mut self) {
        if self.mp.is_some() || self.session.is_none() {
            return;
        }
        let world = self.current_world.as_ref().map(|w| w.name.clone()).unwrap_or_default();
        self.say("Opening your world to friends...");
        self.spawn_http(move |s| {
            let r = crate::http::api(&s.api, &s.token, "POST", "/rooms", Some(serde_json::json!({ "world": world })));
            MpMsg::Room(match r {
                Ok(r) if r.ok() => Ok(r.json()["room"].as_str().unwrap_or("").to_string()),
                Ok(r) => Err(r.error()),
                Err(e) => Err(e),
            })
        });
    }

    pub fn mp_join(&mut self, code: &str) {
        let Some(s) = self.session.clone() else { return };
        self.mp_close();
        let code = code.trim().to_uppercase();
        self.save_world_public();
        self.current_world = None;
        // a 6-letter code goes through the relay, anything else is an address (direct connection)
        let is_code = code.len() == 6 && code.chars().all(|c| c.is_ascii_alphanumeric());
        let code = if is_code { code } else { code.to_lowercase() };
        let conn = if is_code { net::connect(&s.api, &s.token, &code) } else { net::connect_direct(&s.api, &s.token, &code) };
        self.mp = Some(Mp {
            role: Role::Client,
            conn,
            code,
            my_id: 0,
            players: HashMap::new(),
            send_t: 0.0,
            time_t: 0.0,
            queues: HashMap::new(),
            ready: false,
            world_name: String::new(),
            wait_t: 0.0,
            own_server: false,
        });
        self.mp_error.clear();
        self.mp_status = "Connecting...".into();
        self.screen = Screen::Loading;
        self.grab(false);
    }

    /// host: also accept players straight at this computer's address
    pub fn direct_start(&mut self) {
        let Some(s) = self.session.clone() else { return };
        let port = self.cfg.direct_port;
        let Some(m) = self.mp.as_mut().filter(|m| m.role == Role::Host) else { return };
        let code = m.code.clone();
        if let Ok(mut o) = net::OWNER.lock() {
            *o = s.name.clone();
        }
        match m.conn.start_hub(port, &s.api, &s.token, &code) {
            Ok(()) => {
                self.spawn_http(|s| {
                    let ip = crate::http::request("GET", &format!("{}/myip", s.api.trim_end_matches('/')), None, &[]).ok().map(|r| serde_json::from_str::<serde_json::Value>(&r.body).unwrap_or_default()["ip"].as_str().unwrap_or("").to_string()).unwrap_or_default();
                    MpMsg::MyIp(if ip.is_empty() { "your public IP".into() } else { ip })
                });
            }
            Err(e) => self.chat_add(format!("Direct connections are off: {}", e), [1.0, 0.6, 0.5, 1.0]),
        }
    }

    /// host: stop accepting direct connections (players already in are disconnected)
    pub fn direct_stop(&mut self) {
        if let Some(m) = self.mp.as_mut() {
            if m.conn.hub.take().is_some() {
                self.direct_addr.clear();
                self.chat_add("Direct connections are off".into(), [1.0, 0.9, 0.5, 1.0]);
            }
        }
    }

    pub fn mp_close(&mut self) {
        if let Some(m) = self.mp.take() {
            drop(m.conn); // closes the socket thread
            self.pending_edits.clear();
            self.world.logging = false;
        }
    }

    pub fn mp_invite(&mut self, name: String) {
        let Some(code) = self.mp.as_ref().filter(|m| m.role == Role::Host).map(|m| m.code.clone()) else { return };
        self.spawn_http(move |s| {
            let r = crate::http::api(&s.api, &s.token, "POST", "/invite", Some(serde_json::json!({ "name": name, "room": code })));
            MpMsg::Info(match r {
                Ok(r) if r.ok() => format!("Invite sent to {}", name),
                Ok(r) => r.error(),
                Err(e) => e,
            })
        });
    }

    pub fn dismiss_invite(&mut self, id: i64) {
        self.spawn_http(move |s| {
            let _ = crate::http::api(&s.api, &s.token, "POST", "/invites/dismiss", Some(serde_json::json!({ "id": id })));
            MpMsg::Info(String::new())
        });
    }

    pub fn mp_refresh_social(&mut self) {
        self.social_t = miniquad::date::now();
        self.spawn_http(|s| MpMsg::Social(fetch_social(s)));
    }

    fn presence(&mut self) {
        self.presence_t = miniquad::date::now();
        // playing on my own server: the server already tells my friends where to join
        if self.mp.as_ref().map(|m| m.own_server).unwrap_or(false) {
            return;
        }
        let (status, room, world) = match (&self.mp, &self.current_world) {
            (Some(m), _) if m.role == Role::Host && crate::is_server() => (format!("Server: {}", m.world_name), Some(m.code.clone()), Some(m.world_name.clone())),
            (Some(m), _) if m.role == Role::Host => (format!("Playing {}", m.world_name), Some(m.code.clone()), Some(m.world_name.clone())),
            (Some(m), _) => (format!("Playing in a friend's world"), None, Some(m.world_name.clone())),
            (None, Some(w)) => (format!("Playing {}", w.name), None, None),
            _ => ("In the main menu".to_string(), None, None),
        };
        self.spawn_http(move |s| {
            let _ = crate::http::api(&s.api, &s.token, "POST", "/presence", Some(serde_json::json!({ "status": status, "room": room, "world": world, "game": env!("CARGO_PKG_VERSION"), "os": if cfg!(windows) { "Windows" } else { "Linux" } })));
            MpMsg::Info(String::new())
        });
    }

    fn my_state(&self) -> PState {
        let p = &self.player;
        let mut flags = 0;
        if self.swing > 0.0 {
            flags |= 1;
        }
        if p.flying {
            flags |= 2;
        }
        if self.riding.is_some() {
            flags |= 8;
        }
        if self.player.boat {
            flags |= 64;
        }
        if self.gear.blocking {
            flags |= 16;
        }
        if self.gear.draw > 0.0 {
            flags |= 32;
        }
        // lying in bed: the yaw carries the direction of the head
        let mut yaw = p.yaw;
        if let (Some(_), Some((_, phi))) = (self.sleep, self.sleep_bed) {
            flags |= 128;
            yaw = phi;
        }
        PState { id: self.mp.as_ref().map(|m| m.my_id).unwrap_or(0), pos: p.pos.to_array(), yaw, pitch: p.pitch, held: self.held_item(), flags, armor: if self.survival { self.inv.armor_code() } else { 0 } }
    }

    /// host: remove a player from the world (optionally for good)
    pub fn mp_kick(&mut self, id: u32, ban: bool) {
        let Some(m) = &self.mp else { return };
        if m.role != Role::Host {
            return;
        }
        m.conn.send_text(serde_json::json!({ "t": "kick", "id": id, "ban": ban }).to_string());
        let name = m.players.get(&id).map(|p| p.name.clone()).unwrap_or_default();
        self.chat_add(format!("{} was {} from the world", name, if ban { "banned" } else { "kicked" }), [1.0, 0.7, 0.5, 1.0]);
    }

    /// tell everyone about a changed look (host: broadcast, client: ask the host to)
    pub fn mp_send_look(&mut self) {
        let look = self.look.to_bytes();
        if let Some(m) = &self.mp {
            let mut w = W::new();
            if m.role == Role::Host {
                w.u32(0).u8(net::M_LOOK).u32(0).bytes(&look);
            } else {
                w.u8(net::M_MYLOOK).bytes(&look);
            }
            m.conn.send(w.b);
        }
    }

    /// client: a block the local player changed
    pub fn mp_local_set(&mut self, p: [i32; 3], id: BlockId) {
        if let Some(m) = &self.mp {
            if m.role == Role::Client {
                let mut w = W::new();
                w.u8(net::M_SET).i32(p[0]).i32(p[1]).i32(p[2]).u8(id);
                m.conn.send(w.b);
            }
        }
    }

    pub fn mp_chat(&mut self, text: String) {
        let text: String = text.chars().take(200).collect();
        if text.trim().is_empty() {
            return;
        }
        let me = if crate::is_server() { "Server".to_string() } else { self.session.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| "You".into()) };
        match &self.mp {
            Some(m) if m.role == Role::Client => {
                let mut w = W::new();
                w.u8(net::M_SAY).str(&text);
                m.conn.send(w.b);
            }
            Some(m) => {
                let mut w = W::new();
                w.u32(0).u8(net::M_CHAT).str(&me).str(&text);
                m.conn.send(w.b);
                self.chat_add(format!("<{}> {}", me, text), [1.0, 1.0, 1.0, 1.0]);
            }
            None => self.chat_add(format!("<{}> {}", me, text), [1.0, 1.0, 1.0, 1.0]),
        }
    }

    /// apply a block change coming from the network (also for chunks not loaded yet)
    /// a block even where the host has no chunk loaded (a friend far away, e.g. in the Aether):
    /// the loaded world, else the saved chunk, else freshly generated terrain
    pub fn block_anywhere(&self, x: i32, y: i32, z: i32) -> BlockId {
        if let Some(b) = self.world.get(x, y, z) {
            return b;
        }
        if y < 0 || y as usize >= crate::world::CH {
            return AIR;
        }
        let (cx, cz) = chunk_of(x, z);
        let i = crate::world::idx(x.rem_euclid(CW as i32) as usize, y as usize, z.rem_euclid(CW as i32) as usize);
        if let Some(edit) = self.pending_edits.get(&(cx, cz)).and_then(|e| e.iter().rev().find(|(k, _)| *k == i)) {
            return edit.1;
        }
        if let Some(b) = self.world.saved.get(&(cx, cz)) {
            return b[i];
        }
        self.tgen.generate(cx, cz).get(i).copied().unwrap_or(AIR)
    }

    fn net_set(&mut self, x: i32, y: i32, z: i32, id: BlockId) {
        if !self.world.set(x, y, z, id) {
            let (cx, cz) = chunk_of(x, z);
            if y >= 0 && (y as usize) < crate::world::CH {
                let lx = x.rem_euclid(CW as i32) as usize;
                let lz = z.rem_euclid(CW as i32) as usize;
                if let Some(b) = self.world.saved.get_mut(&(cx, cz)) {
                    Arc::make_mut(b)[crate::world::idx(lx, y as usize, lz)] = id;
                    return;
                }
                self.pending_edits.entry((cx, cz)).or_default().push((crate::world::idx(lx, y as usize, lz), id));
            }
        }
    }

    pub fn mp_update(&mut self, dt: f32) {
        // async http results
        while let Ok(m) = self.mp_rx.try_recv() {
            match m {
                MpMsg::Room(Ok(code)) => {
                    let Some(s) = self.session.clone() else { continue };
                    let conn = net::connect(&s.api, &s.token, &code);
                    let world_name = self.current_world.as_ref().map(|w| w.name.clone()).unwrap_or_default();
                    self.mp = Some(Mp { role: Role::Host, conn, code: code.clone(), my_id: 0, players: HashMap::new(), send_t: 0.0, time_t: 0.0, queues: HashMap::new(), ready: true, world_name, wait_t: 0.0, own_server: false });
                    self.world.logging = true;
                    self.world.log.clear();
                    self.chat_add(format!("Your world is open to friends! (code {})", code), [0.5, 1.0, 0.7, 1.0]);
                    if self.cfg.direct_host {
                        self.direct_start();
                    }
                    self.presence();
                }
                MpMsg::Room(Err(e)) => self.say(&e),
                MpMsg::MyIp(ip) => {
                    if let Some(port) = self.mp.as_ref().and_then(|m| m.conn.hub.as_ref()).map(|h| h.port) {
                        let addr = if ip.contains(':') { format!("[{}]:{}", ip, port) } else if port == net::DIRECT_PORT { ip.clone() } else { format!("{}:{}", ip, port) };
                        self.direct_addr = addr.clone();
                        self.chat_add(format!("Friends can also join at {}", addr), [0.6, 0.9, 1.0, 1.0]);
                        self.chat_add(format!("(port {} must be open on your router)", port), [0.6, 0.9, 1.0, 0.8]);
                    }
                }
                MpMsg::Social(d) => self.set_social(d),
                MpMsg::SocialInfo(d, msg) => {
                    self.set_social(d);
                    if !msg.is_empty() {
                        self.friend_note = (msg, miniquad::date::now());
                    }
                }
                MpMsg::Chat(name, res) => {
                    if self.friend_sel.as_deref() == Some(name.as_str()) {
                        match res {
                            Ok(m) => {
                                self.chat_msgs = m;
                                if let Some(f) = self.social.friends.iter_mut().find(|f| f.name == name) {
                                    f.unread = 0;
                                }
                            }
                            Err(e) => self.friend_note = (e, miniquad::date::now()),
                        }
                    }
                }
                MpMsg::Info(s) => {
                    if !s.is_empty() {
                        self.say(&s);
                    }
                }
                MpMsg::Profile(r) => self.profile_loaded(r),
                MpMsg::ProfileFailed => {
                    // the connection is gone: lock the editor until the server answers again
                    self.profile.dirty = true;
                    self.profile.ready = false;
                }
            }
        }
        let wall = miniquad::date::now();
        if self.session.is_some() && wall - self.presence_t > 30.0 {
            self.presence();
        }
        // friends: quick updates while their screen is open, slower in the background
        let every = if matches!(self.screen, Screen::Friends | Screen::Multiplayer | Screen::Invite) { 4.0 } else { 20.0 };
        if self.session.is_some() && wall - self.social_t > every {
            self.mp_refresh_social();
            if self.screen == Screen::Friends {
                self.friend_chat_refresh();
            }
        }

        let Some(mut m) = self.mp.take() else { return };
        let mut closed: Option<String> = None;
        let mut msgs = Vec::new();
        while let Ok(x) = m.conn.rx.try_recv() {
            msgs.push(x);
        }
        if m.role == Role::Client && !m.ready {
            m.wait_t += dt.max(1.0 / 60.0);
            if m.wait_t > 75.0 && closed.is_none() {
                closed = Some("The host did not answer - try again".into());
            }
        }
        for x in msgs {
            match x {
                NetIn::Open => {
                    if m.role == Role::Client {
                        self.mp_status = "Connected - waiting for the world...".into();
                    }
                }
                NetIn::Closed(why) => closed = Some(why),
                NetIn::Text(v) => self.on_text(&mut m, &v),
                NetIn::Bin(b) => {
                    if m.role == Role::Host {
                        if b.len() >= 4 {
                            let from = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                            self.host_msg(&mut m, from, &b[4..]);
                        }
                    } else {
                        self.client_msg(&mut m, &b);
                    }
                }
            }
        }

        if let Some(why) = closed {
            let was_client = m.role == Role::Client;
            drop(m);
            self.world.logging = false;
            if was_client {
                self.mp_error = why.clone();
                self.reset_to_title();
                self.screen = Screen::Multiplayer;
            } else {
                self.chat_add(format!("Friends can no longer join: {}", why), [1.0, 0.6, 0.5, 1.0]);
            }
            self.presence();
            return;
        }

        // host: stream chunks to new clients, broadcast world changes
        if m.role == Role::Host {
            for (id, q) in m.queues.iter_mut() {
                let mut sent = 0;
                while sent < 6 {
                    let Some((cx, cz)) = q.pop_front() else { break };
                    let data = self.world.chunks.get(&(cx, cz)).and_then(|s| s.blocks.clone()).or_else(|| self.world.saved.get(&(cx, cz)).cloned());
                    if let Some(b) = data {
                        let mut w = W::new();
                        w.u32(*id).u8(net::M_CHUNK).i32(cx).i32(cz).bytes(&net::rle(&b));
                        m.conn.send(w.b);
                        sent += 1;
                    }
                }
                if q.is_empty() && sent > 0 || q.is_empty() {
                    // marker handled below
                }
            }
            let done: Vec<u32> = m.queues.iter().filter(|(_, q)| q.is_empty()).map(|(k, _)| *k).collect();
            for id in done {
                m.queues.remove(&id);
                let mut w = W::new();
                w.u32(id).u8(net::M_READY);
                m.conn.send(w.b);
            }
            if !self.world.log.is_empty() {
                let mut w = W::new();
                w.u32(0);
                for (p, id) in self.world.log.drain(..) {
                    w.u8(net::M_BLOCK).i32(p[0]).i32(p[1]).i32(p[2]).u8(id);
                }
                m.conn.send(w.b);
            }
        }

        // test hook: each side builds a small column once the session is running
        if m.ready && std::env::var("AETHER_BUILD").is_ok() && !self.test_built && self.spawned {
            self.test_built = true;
            let p = self.player.pos;
            let (dx, dz, id) = if m.role == Role::Client { (-1.8, 0.0, GILDED) } else { (1.0, -1.0, AMETHYST) };
            for k in 0..4 {
                let q = [(p.x + dx).floor() as i32, p.y.floor() as i32 + k, (p.z + dz).floor() as i32];
                let ok = self.world.set(q[0], q[1], q[2], id);
                if ok && m.role == Role::Client {
                    let mut w = W::new();
                    w.u8(net::M_SET).i32(q[0]).i32(q[1]).i32(q[2]).u8(id);
                    m.conn.send(w.b);
                }
            }
        }

        // regular state updates (10 per second)
        m.send_t -= dt;
        if m.send_t <= 0.0 && (m.role == Role::Host || m.ready) {
            m.send_t = 0.1;
            let mut me = self.my_state();
            if m.role == Role::Host {
                me.id = 0;
                let mut w = W::new();
                let server = crate::is_server();
                w.u32(0).u8(net::M_STATE).u16(m.players.len() as u16 + if server { 0 } else { 1 });
                if !server {
                    w.pstate(&me);
                }
                for (_, r) in m.players.iter() {
                    w.pstate(&r.st);
                }
                m.conn.send(w.b);
                m.time_t -= 0.1;
                if m.time_t <= 0.0 {
                    m.time_t = 5.0;
                    let mut w = W::new();
                    w.u32(0).u8(net::M_TIME).f32(self.tod).f32(self.rain_target).u8(self.storm as u8);
                    m.conn.send(w.b);
                }
            } else {
                let mut w = W::new();
                w.u8(net::M_MOVE).pstate(&me);
                m.conn.send(w.b);
            }
        }

        // smooth remote avatars
        for r in m.players.values_mut() {
            let target = Vec3::from(r.st.pos);
            let d = target - r.pos;
            if d.length() > 8.0 {
                r.pos = target;
            } else {
                r.pos += d * (1.0 - (-dt * 12.0).exp());
            }
            let mut dy = r.st.yaw - r.yaw;
            while dy > std::f32::consts::PI {
                dy -= std::f32::consts::TAU;
            }
            while dy < -std::f32::consts::PI {
                dy += std::f32::consts::TAU;
            }
            r.yaw += dy * (1.0 - (-dt * 12.0).exp());
            r.pitch += (r.st.pitch - r.pitch) * (1.0 - (-dt * 12.0).exp());
            // their real speed: how far the avatar moved this frame (not how far it still has to go,
            // which made everyone look like they were sprinting and scared the animals)
            let step = d * (1.0 - (-dt * 12.0).exp());
            let hs = Vec3::new(step.x, 0.0, step.z).length() / dt.max(0.001);
            r.speed += (hs.min(8.0) - r.speed) * (1.0 - (-dt * 6.0).exp());
            r.anim += dt * r.speed * 1.8;
            {
                let v = d * (1.0 - (-dt * 12.0).exp()) / dt.max(0.001);
                let grounded = v.y.abs() < 0.8 || r.st.flags & 2 != 0;
                let yaw = r.yaw;
                r.gait.update(yaw, Vec3::new(v.x, v.y, v.z), grounded, r.st.flags & 4 != 0 && r.st.flags & 2 == 0, r.st.flags & 2 != 0, dt);
            }
            if r.speed > 0.3 || dy.abs() > 0.02 || r.st.flags & 1 != 0 {
                r.still = 0.0;
            } else {
                r.still += dt;
            }
            if r.st.flags & 1 != 0 {
                r.swing = 1.0;
            }
            r.swing = (r.swing - dt * 4.0).max(0.0);
            r.talk = (r.talk - dt).max(0.0);
            r.set_budget = (r.set_budget + dt * 25.0).min(40.0);
            r.act_budget = (r.act_budget + dt * 4.0).min(6.0);
            r.say_cd = (r.say_cd - dt).max(0.0);
            r.look_cd = (r.look_cd - dt).max(0.0);
        }
        self.mp = Some(m);
    }

    fn on_text(&mut self, m: &mut Mp, v: &serde_json::Value) {
        match v["t"].as_str() {
            Some("join") if m.role == Role::Host => {
                let id = v["id"].as_u64().unwrap_or(0) as u32;
                let name = v["name"].as_str().unwrap_or("?").to_string();
                // 24 players at most, counting everyone (relay and direct connections)
                if m.players.len() >= 23 {
                    m.conn.send_text(serde_json::json!({ "t": "kick", "id": id, "ban": false, "full": true }).to_string());
                    return;
                }
                // welcome + world data
                let mut w = W::new();
                w.u32(id).u8(net::M_WELCOME).u32(id).u64(self.world.seed).f32(self.tod).f32(self.rain_target).u8(self.storm as u8).str(&m.world_name);
                // they start at the world's spawn (where the world's first player appeared), not next to the host
                let (sx, sy, sz) = self.tgen.spawn_point();
                w.f32(sx).f32(sy).f32(sz).u8(self.survival as u8);
                m.conn.send(w.b);
                let mut q: VecDeque<(i32, i32)> = self.world.saved.keys().cloned().collect();
                for (k, s) in self.world.chunks.iter() {
                    if s.modified && !self.world.saved.contains_key(k) {
                        q.push_back(*k);
                    }
                }
                m.queues.insert(id, q);
                // tell the newcomer about everyone, and everyone about the newcomer
                let host_name = self.session.as_ref().map(|s| s.name.clone()).unwrap_or_default();
                let mut w = W::new();
                w.u32(id);
                if !crate::is_server() {
                    w.u8(net::M_JOIN).u32(0).str(&host_name);
                }
                for (pid, r) in m.players.iter() {
                    w.u8(net::M_JOIN).u32(*pid).str(&r.name);
                }
                m.conn.send(w.b);
                let mut w = W::new();
                w.u32(0).u8(net::M_JOIN).u32(id).str(&name);
                m.conn.send(w.b);
                let mut w = W::new();
                w.u32(id);
                if !crate::is_server() {
                    w.u8(net::M_LOOK).u32(0).bytes(&self.look.to_bytes());
                }
                for (pid, r) in m.players.iter() {
                    w.u8(net::M_LOOK).u32(*pid).bytes(&r.look.to_bytes());
                }
                m.conn.send(w.b);
                m.players.insert(id, Remote::new(name.clone(), id, Vec3::new(sx, sy, sz)));
                self.chat_add(format!("{} joined the world", name), [1.0, 0.9, 0.5, 1.0]);
                let mut w = W::new();
                w.u32(0).u8(net::M_CHAT).str("").str(&format!("{} joined the world", name));
                m.conn.send(w.b);
            }
            Some("leave") if m.role == Role::Host => {
                let id = v["id"].as_u64().unwrap_or(0) as u32;
                m.queues.remove(&id);
                if let Some(r) = m.players.remove(&id) {
                    self.chat_add(format!("{} left the world", r.name), [1.0, 0.9, 0.5, 1.0]);
                    let mut w = W::new();
                    w.u32(0).u8(net::M_LEAVE).u32(id);
                    w.u8(net::M_CHAT).str("").str(&format!("{} left the world", r.name));
                    m.conn.send(w.b);
                }
            }
            Some("joined") => {
                m.my_id = v["id"].as_u64().unwrap_or(0) as u32;
            }
            Some("owner") => {
                m.own_server = v["server"].as_bool().unwrap_or(false) && self.session.as_ref().map(|s| s.name.eq_ignore_ascii_case(v["name"].as_str().unwrap_or(""))).unwrap_or(false);
            }
            _ => {}
        }
    }

    fn host_msg(&mut self, m: &mut Mp, from: u32, b: &[u8]) {
        let mut r = R::new(b);
        while r.more() {
            let Some(t) = r.u8() else { return };
            match t {
                net::M_MOVE => {
                    let Some(mut st) = r.pstate() else { return };
                    st.id = from;
                    if let Some(p) = m.players.get_mut(&from) {
                        let ok = st.pos.iter().all(|v| v.is_finite() && v.abs() < 3.0e7) && st.yaw.is_finite() && st.pitch.is_finite();
                        // a far jump (portal to the Aether, respawn, bed...) is taken once the next
                        // update confirms it; a single garbage position is ignored
                        let jump = (Vec3::from(st.pos) - Vec3::from(p.st.pos)).length();
                        let confirmed = jump >= 12.0 && p.far_jump.map(|f| (Vec3::from(f) - Vec3::from(st.pos)).length() < 12.0).unwrap_or(false);
                        if ok && (!p.moved || jump < 12.0 || confirmed) {
                            st.pitch = st.pitch.clamp(-1.6, 1.6);
                            p.st = st;
                            p.moved = true;
                            p.far_jump = None;
                        } else if ok {
                            p.far_jump = Some(st.pos);
                        }
                    }
                }
                net::M_SET => {
                    let (Some(x), Some(y), Some(z), Some(id)) = (r.i32(), r.i32(), r.i32(), r.u8()) else { return };
                    let budget = m.players.get_mut(&from).map(|p| {
                        p.set_budget -= 1.0;
                        p.set_budget >= 0.0
                    });
                    if budget != Some(true) {
                        continue;
                    }
                    let ok_id = (id as usize) < NUM_BLOCKS && (id == AIR || def(id).placeable || is_wall_torch(id) || is_door(id) || is_roof(id) || id == WHEAT_0 || id == CARROT_0 || is_farmland(id) || is_stairs(id) || is_wall(id) || id == GRAVE || id == PORTAL || id == FIRE);
                    let near = m.players.get(&from).map(|p| (Vec3::from(p.st.pos) - Vec3::new(x as f32, y as f32, z as f32)).length() < 12.0).unwrap_or(false);
                    if ok_id && near && self.world.block(x, y, z) != BEDROCK {
                        let old = self.world.block(x, y, z);
                        // a chest (furnace, grave, gift) broken by a guest: its contents drop here
                        // instead of vanishing, and don't haunt the next chest put in the same spot
                        if is_container(old) && old != id && !(is_furnace(old) && is_furnace(id)) {
                            self.chest_broken([x, y, z]);
                        }
                        if self.world.set(x, y, z, id) {
                            if id == AIR {
                                self.ents.events.push(crate::entities::Ev::Broke(Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5)));
                            }
                            self.fluids.notify(&self.world, [x, y, z]);
                            self.fire.notify(&self.world, [x, y, z]);
                            let pos = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                            if id == AIR && old != AIR {
                                self.spawn_break_particles([x, y, z], old);
                                self.remote_sound(crate::audio::Sfx::Break(material(old)), pos);
                            } else if id != AIR {
                                self.remote_sound(crate::audio::Sfx::Place(material(id)), pos);
                            }
                        }
                    }
                }
                net::M_ENT_ACT => {
                    let (Some(id), Some(act)) = (r.u32(), r.u8()) else { return };
                    let Some(p) = m.players.get_mut(&from) else { continue };
                    p.act_budget -= 1.0;
                    let ppos = Vec3::from(p.st.pos);
                    let near = self.ents.get(id).map(|e| (e.pos - ppos).length() < 7.0).unwrap_or(false);
                    if p.act_budget >= 0.0 && near && (act <= 1 || (10..=18).contains(&act)) {
                        self.ent_remote_act(from, id, act, ppos);
                    } else if (2..=5).contains(&act) && (near || act == 5) {
                        let item = r.u16().unwrap_or(0);
                        self.ent_remote_use(from, id, act, item);
                    }
                }
                net::M_CHEST_REQ | net::M_CHEST_SET => {
                    let (Some(x), Some(y), Some(z)) = (r.i32(), r.i32(), r.i32()) else { return };
                    let text = if t == net::M_CHEST_SET { r.str() } else { Some(String::new()) };
                    let Some(text) = text else { return };
                    let Some(p) = m.players.get_mut(&from) else { continue };
                    p.act_budget -= 1.0;
                    let near = (Vec3::from(p.st.pos) - Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5)).length() < 8.0;
                    let ok = p.act_budget >= 0.0 && near && is_container(self.block_anywhere(x, y, z));
                    if !ok {
                        continue;
                    }
                    if t == net::M_CHEST_SET {
                        self.chests.map.insert([x, y, z], crate::chests::from_text(&text));
                    } else {
                        let c = crate::chests::to_text(self.chest_contents([x, y, z]));
                        let mut w = W::new();
                        w.u32(from).u8(net::M_CHEST).i32(x).i32(y).i32(z).str(&c);
                        m.conn.send(w.b);
                    }
                }
                net::M_MYLOOK => {
                    let Some(b) = r.bytes() else { return };
                    let look = crate::character::Look::from_bytes(b);
                    let Some(p) = m.players.get_mut(&from) else { continue };
                    if p.look_cd > 0.0 {
                        continue;
                    }
                    p.look_cd = 0.3;
                    p.look = look;
                    let mut w = W::new();
                    w.u32(0).u8(net::M_LOOK).u32(from).bytes(&look.to_bytes());
                    m.conn.send(w.b);
                }
                net::M_FX => {
                    let Some((_, kind, pos, vel, text)) = read_fx(&mut r) else { return };
                    let ok = m.players.get_mut(&from).map(|p| {
                        p.act_budget -= 0.5;
                        p.act_budget >= 0.0
                    });
                    if ok == Some(true) {
                        self.fx_queue.push((from, kind, pos, vel, text));
                    }
                }
                net::M_SAY => {
                    let Some(text) = r.str() else { return };
                    let text: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
                    let allowed = m.players.get_mut(&from).map(|p| {
                        let ok = p.say_cd <= 0.0 && !text.trim().is_empty();
                        if ok {
                            p.say_cd = 0.6;
                        }
                        ok
                    });
                    if allowed != Some(true) {
                        continue;
                    }
                    let name = m.players.get(&from).map(|p| p.name.clone()).unwrap_or_default();
                    if let Some(p) = m.players.get_mut(&from) {
                        p.talk = (text.chars().count() as f32 * 0.065).clamp(0.7, 4.0);
                    }
                    let mut w = W::new();
                    w.u32(0).u8(net::M_CHAT).str(&name).str(&text);
                    m.conn.send(w.b);
                    self.chat_add(format!("<{}> {}", name, text), [1.0, 1.0, 1.0, 1.0]);
                }
                _ => return,
            }
        }
    }

    fn client_msg(&mut self, m: &mut Mp, b: &[u8]) {
        let mut r = R::new(b);
        while r.more() {
            let Some(t) = r.u8() else { return };
            match t {
                net::M_WELCOME => {
                    let (Some(id), Some(seed), Some(tod), Some(rain), Some(storm), Some(name)) = (r.u32(), r.u64(), r.f32(), r.f32(), r.u8(), r.str()) else { return };
                    let (Some(x), Some(y), Some(z)) = (r.f32(), r.f32(), r.f32()) else { return };
                    m.my_id = id;
                    m.world_name = name;
                    let surv = r.u8().unwrap_or(0) == 1;
                    self.reset_world(seed, None);
                    self.set_mode(surv);
                    self.player.pos = Vec3::new(x, y, z);
                    self.tod = tod;
                    self.rain_target = rain;
                    self.storm = storm != 0;
                    self.weather_t = 1e9;
                    self.mp_status = format!("Downloading {}...", m.world_name);
                }
                net::M_CHUNK => {
                    let (Some(cx), Some(cz), Some(data)) = (r.i32(), r.i32(), r.bytes()) else { return };
                    if let Some(mut bl) = net::unrle(data, CHUNK_VOL) {
                        // blocks this version doesn't know (the host is newer) become stone
                        for b in bl.iter_mut() {
                            if *b as usize >= NUM_BLOCKS {
                                *b = STONE;
                            }
                        }
                        let arc = Arc::new(bl);
                        self.world.saved.insert((cx, cz), arc.clone());
                        if let Some(s) = self.world.chunks.get_mut(&(cx, cz)) {
                            if s.blocks.is_some() {
                                s.blocks = Some(arc);
                                s.version += 1;
                                s.urgent = true;
                            }
                        }
                    }
                }
                net::M_READY => {
                    m.ready = true;
                    let mut w = W::new();
                    w.u8(net::M_MYLOOK).bytes(&self.look.to_bytes());
                    m.conn.send(w.b);
                    if let Ok(t) = std::env::var("AETHER_CHAT") {
                        let mut w = W::new();
                        w.u8(net::M_SAY).str(&t);
                        m.conn.send(w.b);
                    }
                    self.mp_status.clear();
                    self.presence_t = -100.0;
                }
                net::M_STATE => {
                    let Some(n) = r.u16() else { return };
                    for _ in 0..n {
                        let Some(st) = r.pstate() else { return };
                        if st.id == m.my_id {
                            continue;
                        }
                        if let Some(p) = m.players.get_mut(&st.id) {
                            p.st = st;
                        }
                    }
                }
                net::M_BLOCK => {
                    let (Some(x), Some(y), Some(z), Some(id)) = (r.i32(), r.i32(), r.i32(), r.u8()) else { return };
                    let id = if (id as usize) < NUM_BLOCKS { id } else { STONE };
                    let old = self.world.block(x, y, z);
                    if old != id {
                        self.net_set(x, y, z, id);
                        let pos = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                        if (pos - self.player.eye()).length() < 24.0 && liquid(id).is_none() && liquid(old).is_none() {
                            if id == AIR && old != AIR {
                                self.spawn_break_particles([x, y, z], old);
                                self.remote_sound(crate::audio::Sfx::Break(material(old)), pos);
                            } else if id != AIR {
                                self.remote_sound(crate::audio::Sfx::Place(material(id)), pos);
                            }
                        }
                    }
                }
                net::M_CHAT => {
                    let (Some(from), Some(text)) = (r.str(), r.str()) else { return };
                    if from.is_empty() && text == crate::combat::BOSS_DOWN {
                        self.achieve(crate::quests::ach::BOSS);
                    }
                    if from.is_empty() {
                        self.chat_add(text, [1.0, 0.9, 0.5, 1.0]);
                    } else {
                        for p in m.players.values_mut() {
                            if p.name == from {
                                p.talk = (text.chars().count() as f32 * 0.065).clamp(0.7, 4.0);
                            }
                        }
                        self.chat_add(format!("<{}> {}", from, text), [1.0, 1.0, 1.0, 1.0]);
                    }
                }
                net::M_JOIN => {
                    let (Some(id), Some(name)) = (r.u32(), r.str()) else { return };
                    if id != m.my_id {
                        m.players.insert(id, Remote::new(name, id, self.player.pos));
                    }
                }
                net::M_LEAVE => {
                    let Some(id) = r.u32() else { return };
                    m.players.remove(&id);
                }
                net::M_FX => {
                    let Some((origin, kind, pos, vel, text)) = read_fx(&mut r) else { return };
                    if origin != m.my_id {
                        self.fx_queue.push((origin, kind, pos, vel, text));
                    }
                }
                net::M_CHEST => {
                    let (Some(x), Some(y), Some(z), Some(text)) = (r.i32(), r.i32(), r.i32(), r.str()) else { return };
                    let p = [x, y, z];
                    self.chests.map.insert(p, crate::chests::from_text(&text));
                    if self.chests.waiting == Some(p) && self.world.block(x, y, z) == crate::blocks::GRAVE {
                        self.chests.waiting = None;
                        self.loot_grave(p);
                        continue;
                    }
                    if self.chests.waiting == Some(p) && matches!(self.screen, crate::Screen::Playing) {
                        self.chests.waiting = None;
                        self.chests.open = Some(p);
                        self.screen = crate::Screen::Chest;
                        self.grab(false);
                    }
                }
                net::M_ENTS => {
                    let now = self.time;
                    if self.ents.decode(&mut r, now).is_none() {
                        return;
                    }
                }
                net::M_ENT_SAY => {
                    let (Some(id), Some(text)) = (r.u32(), r.str()) else { return };
                    self.ent_said(id, &text);
                }
                net::M_LOOK => {
                    let (Some(id), Some(b)) = (r.u32(), r.bytes()) else { return };
                    if let Some(p) = m.players.get_mut(&id) {
                        p.look = crate::character::Look::from_bytes(b);
                    }
                }
                net::M_TIME => {
                    let (Some(tod), Some(rain), Some(storm)) = (r.f32(), r.f32(), r.u8()) else { return };
                    let mut d = tod - self.tod;
                    if d > 0.5 {
                        d -= 1.0;
                    }
                    if d < -0.5 {
                        d += 1.0;
                    }
                    if d.abs() > 0.002 {
                        self.tod = tod;
                    }
                    self.rain_target = rain;
                    self.storm = storm != 0;
                    self.weather_t = 1e9;
                }
                _ => return,
            }
        }
    }

    fn remote_sound(&mut self, s: crate::audio::Sfx, pos: Vec3) {
        let d = (pos - self.player.eye()).length();
        if d < 24.0 {
            self.audio.play(s, 0.9 * (1.0 - d / 24.0));
        }
    }

    /// apply edits that arrived before their chunk was generated
    pub fn apply_pending(&mut self, key: (i32, i32)) {
        if let Some(list) = self.pending_edits.remove(&key) {
            if let Some(s) = self.world.chunks.get_mut(&key) {
                if let Some(b) = s.blocks.as_mut() {
                    let bm = Arc::make_mut(b);
                    for (i, id) in list {
                        bm[i] = id;
                    }
                }
            }
        }
    }

    pub fn reset_to_title(&mut self) {
        self.mp_close();
        self.current_world = None;
        self.reset_world_public_menu();
        self.screen = Screen::Title;
        self.grab(false);
    }
}

impl Remote {
    fn new(name: String, id: u32, pos: Vec3) -> Remote {
        Remote { name, talk: 0.0, set_budget: 40.0, act_budget: 6.0, say_cd: 0.0, look_cd: 0.0, moved: false, far_jump: None, look: crate::character::Look::default_look(), st: PState { id, pos: pos.to_array(), ..Default::default() }, pos, yaw: 0.0, pitch: 0.0, anim: 0.0, speed: 0.0, swing: 0.0, still: 0.0, gait: Default::default() }
    }
}

fn read_fx(r: &mut R) -> Option<(u32, u8, Vec3, Vec3, String)> {
    let origin = r.u32()?;
    let kind = r.u8()?;
    let pos = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
    let vel = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
    let text = r.str()?;
    Some((origin, kind, pos, vel, text))
}

/// other players' characters in world space
pub fn avatar_geom(r: &Remote, skin: &crate::character::Skin, time: f32, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) -> (crate::character::Pose, Mat4) {
    let mut pose = r.gait.pose(r.yaw, r.pitch, time + r.st.id as f32 * 1.7, r.st.id);
    pose.swing = r.swing;
    pose.hold = crate::hold_kind(r.st.held as crate::survival::Item);
    pose.expr = crate::character::eye_expr(time + r.st.id as f32 * 2.3, r.st.id as f32, if r.still > 20.0 { 0.9 } else if r.still > 4.0 { 0.25 } else { 0.0 }, if r.talk > 0.0 { crate::character::talk_expr(time, r.st.id as f32) } else { 0 });
    let riding = r.st.flags & 8 != 0;
    if riding {
        pose.sit = 1.0;
        pose.amount = 0.0;
        pose.run = 0.0;
        pose.idle = 0;
    }
    pose.guard = if r.st.flags & 16 != 0 { 1.0 } else { 0.0 };
    pose.aim = if r.st.flags & 32 != 0 { 1.0 } else { 0.0 };
    let seat = if !riding { 0.0 } else if r.st.flags & 64 != 0 { -0.45 } else { 1.02 };
    let mut base = Mat4::from_translation(r.pos + Vec3::new(0.0, seat, 0.0)) * Mat4::from_rotation_y(-r.gait.body);
    if r.st.flags & 128 != 0 {
        // asleep in a bed
        pose = crate::character::Pose { time, expr: crate::character::expr::SLEEP, ..Default::default() };
        base = crate::lying_base(r.pos, r.st.yaw);
    }
    crate::character::build(skin, &pose, base, light, v, ix);
    (pose, base)
}

/// armour drawn over another player (atlas texture)
pub fn avatar_armor(r: &Remote, pose: &crate::character::Pose, base: Mat4, light: (f32, f32), v: &mut Vec<f32>, ix: &mut Vec<u32>) {
    crate::character::armor_geom(r.st.armor, pose, base, light, v, ix);
}

// Multiplayer networking: WebSocket connection to a relay room + the game protocol.
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// online account passed in by the launcher
#[derive(Clone, Debug)]
pub struct Session {
    pub api: String,
    pub token: String,
    pub name: String,
    pub expires: u64,
}

impl Session {
    pub fn from_args() -> Option<Session> {
        let args: Vec<String> = std::env::args().collect();
        let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
        let token = get("--token")?;
        let name = get("--name")?;
        let api = get("--api").or_else(|| std::env::var("AETHER_API").ok())?;
        let expires = get("--expires").and_then(|v| v.parse().ok()).unwrap_or(u64::MAX);
        if token.is_empty() || name.is_empty() {
            return None;
        }
        Some(Session { api, token, name, expires })
    }
    pub fn join_arg() -> Option<String> {
        let args: Vec<String> = std::env::args().collect();
        args.iter().position(|a| a == "--join").and_then(|i| args.get(i + 1)).cloned()
    }
}

pub enum NetIn {
    Open,
    Text(serde_json::Value),
    Bin(Vec<u8>),
    Closed(String),
}

enum Outgoing {
    Bin(Vec<u8>),
    Text(String),
}

pub struct Conn {
    tx: Sender<Outgoing>,
    pub rx: Receiver<NetIn>,
    /// for the direct-connection listener: it feeds its players into the same stream
    in_tx: Sender<NetIn>,
    /// host: players connected directly (by IP address) instead of through the relay
    pub hub: Option<Hub>,
}

impl Conn {
    /// host: data starts with the target id (0 = everyone); clients: just the data
    pub fn send(&self, data: Vec<u8>) {
        if let Some(h) = &self.hub {
            if data.len() >= 4 {
                let target = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                if target != 0 && h.has(target) {
                    h.send(target, &data[4..]);
                    return;
                }
                if target == 0 {
                    h.send_all(&data[4..]);
                }
            }
        }
        let _ = self.tx.send(Outgoing::Bin(data));
    }
    /// control message to the relay (host only: kick / ban)
    pub fn send_text(&self, text: String) {
        if let Some(h) = &self.hub {
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let id = v["id"].as_u64().unwrap_or(0) as u32;
            if v["t"] == "kick" && h.has(id) {
                if let Some(uid) = h.kick(id, v["ban"].as_bool().unwrap_or(false), v["full"].as_bool().unwrap_or(false)) {
                    // remembered by the relay too, so they can't come back either way
                    let _ = self.tx.send(Outgoing::Text(serde_json::json!({ "t": "ban", "uid": uid }).to_string()));
                }
                return;
            }
        }
        let _ = self.tx.send(Outgoing::Text(text));
    }
    /// host: start accepting players on a TCP port
    pub fn start_hub(&mut self, port: u16, api: &str, token: &str, code: &str) -> Result<(), String> {
        if self.hub.is_none() {
            self.hub = Some(Hub::start(port, api, token, code, self.in_tx.clone())?);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- direct connections
// A host can also accept players straight over TCP (port forwarding on its router), next to
// the relay. Frames: u32 length (LE), u8 kind (0 data, 1 JSON text), payload. The player proves
// who they are with the same one-minute ticket the relay uses; the host checks it with the
// server, so it never sees anyone's session.

pub const DIRECT_PORT: u16 = 25570;
/// the host's account name, told to players who connect directly
pub static OWNER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
const DIRECT_FIRST_ID: u32 = 1_000_000;
const DIRECT_MAX_PLAYERS: usize = 23;
const CLIENT_MAX_FRAME: usize = 8 * 1024;
const HOST_MAX_FRAME: usize = 4 * 1024 * 1024;

fn write_frame(s: &mut impl std::io::Write, kind: u8, data: &[u8]) -> std::io::Result<()> {
    let mut b = Vec::with_capacity(data.len() + 5);
    b.extend_from_slice(&(data.len() as u32 + 1).to_le_bytes());
    b.push(kind);
    b.extend_from_slice(data);
    s.write_all(&b)
}

fn read_frame(s: &mut impl std::io::Read, max: usize) -> std::io::Result<(u8, Vec<u8>)> {
    let mut l = [0u8; 4];
    s.read_exact(&mut l)?;
    let n = u32::from_le_bytes(l) as usize;
    if n == 0 || n > max + 1 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "bad frame"));
    }
    let mut b = vec![0u8; n];
    s.read_exact(&mut b)?;
    let kind = b[0];
    b.remove(0);
    Ok((kind, b))
}

struct DirectPeer {
    uid: String,
    out: Sender<(u8, Vec<u8>)>,
    sock: std::net::TcpStream,
}

pub struct Hub {
    peers: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u32, DirectPeer>>>,
    banned: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub port: u16,
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Ok(p) = self.peers.lock() {
            for d in p.values() {
                let _ = d.out.send((1, serde_json::json!({ "t": "error", "msg": "The host closed the world" }).to_string().into_bytes()));
                let _ = d.sock.shutdown(std::net::Shutdown::Read);
            }
        }
    }
}

impl Hub {
    fn has(&self, id: u32) -> bool {
        self.peers.lock().map(|p| p.contains_key(&id)).unwrap_or(false)
    }
    fn send(&self, id: u32, data: &[u8]) {
        if let Ok(p) = self.peers.lock() {
            if let Some(d) = p.get(&id) {
                let _ = d.out.send((0, data.to_vec()));
            }
        }
    }
    fn send_all(&self, data: &[u8]) {
        if let Ok(p) = self.peers.lock() {
            for d in p.values() {
                let _ = d.out.send((0, data.to_vec()));
            }
        }
    }
    /// removes a direct player; returns their account id when banned
    fn kick(&self, id: u32, ban: bool, full: bool) -> Option<String> {
        let p = self.peers.lock().ok()?;
        let d = p.get(&id)?;
        let msg = if full { "This world is full" } else if ban { "You were banned from this world" } else { "You were kicked from this world" };
        let _ = d.out.send((1, serde_json::json!({ "t": "error", "msg": msg }).to_string().into_bytes()));
        let _ = d.sock.shutdown(std::net::Shutdown::Read);
        if ban {
            if let Ok(mut b) = self.banned.lock() {
                b.insert(d.uid.clone());
            }
            return Some(d.uid.clone());
        }
        None
    }

    fn start(port: u16, api: &str, token: &str, code: &str, in_tx: Sender<NetIn>) -> Result<Hub, String> {
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        use std::sync::{Arc, Mutex};
        let listener = std::net::TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("Port {} is not free ({})", port, e))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let hub = Hub { peers: Arc::new(Mutex::new(Default::default())), banned: Arc::new(Mutex::new(Default::default())), stop: Arc::new(AtomicBool::new(false)), port };
        let (peers, banned, stop) = (hub.peers.clone(), hub.banned.clone(), hub.stop.clone());
        let (api, token, code) = (api.to_string(), token.to_string(), code.to_string());
        let next = Arc::new(AtomicU32::new(DIRECT_FIRST_ID));
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((sock, _)) => {
                        let (peers, banned, stop, next, in_tx) = (peers.clone(), banned.clone(), stop.clone(), next.clone(), in_tx.clone());
                        let (api, token, code) = (api.clone(), token.clone(), code.clone());
                        std::thread::spawn(move || {
                            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve_peer(sock, &api, &token, &code, peers, banned, stop, next, in_tx)));
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(100)),
                }
            }
        });
        Ok(hub)
    }
}

#[allow(clippy::too_many_arguments)]
fn serve_peer(
    mut sock: std::net::TcpStream,
    api: &str,
    token: &str,
    code: &str,
    peers: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u32, DirectPeer>>>,
    banned: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    next: std::sync::Arc<std::sync::atomic::AtomicU32>,
    in_tx: Sender<NetIn>,
) {
    let _ = sock.set_nonblocking(false);
    let _ = sock.set_nodelay(true);
    let _ = sock.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = sock.set_write_timeout(Some(Duration::from_secs(15)));
    let refuse = |s: &mut std::net::TcpStream, msg: &str| {
        let _ = write_frame(s, 1, serde_json::json!({ "t": "error", "msg": msg }).to_string().as_bytes());
    };
    // 1) which world this is, 2) the player's ticket
    let owner = OWNER.lock().map(|o| o.clone()).unwrap_or_default();
    if write_frame(&mut sock, 1, serde_json::json!({ "t": "hello", "room": code, "game": "aetherblock", "owner": owner, "server": crate::is_server() }).to_string().as_bytes()).is_err() {
        return;
    }
    let ticket = match read_frame(&mut sock, 4096) {
        Ok((1, b)) => serde_json::from_slice::<serde_json::Value>(&b).ok().and_then(|v| v["ticket"].as_str().map(|s| s.to_string())).unwrap_or_default(),
        _ => return,
    };
    let (uid, name) = match crate::http::api(api, token, "POST", &format!("/rooms/{}/redeem", code), Some(serde_json::json!({ "ticket": ticket }))) {
        Ok(r) if r.ok() => {
            let v = r.json();
            (v["uid"].as_str().unwrap_or("").to_string(), v["name"].as_str().unwrap_or("?").to_string())
        }
        Ok(r) => return refuse(&mut sock, &r.error()),
        Err(_) => return refuse(&mut sock, "The host could not check who you are - try again"),
    };
    if uid.is_empty() || banned.lock().map(|b| b.contains(&uid)).unwrap_or(false) {
        return refuse(&mut sock, "You were removed from this world");
    }
    let id = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (out_tx, out_rx) = channel::<(u8, Vec<u8>)>();
    {
        let Ok(mut p) = peers.lock() else { return };
        // one connection per account
        let dup: Vec<u32> = p.iter().filter(|(_, d)| d.uid == uid).map(|(k, _)| *k).collect();
        for k in dup {
            if let Some(d) = p.get(&k) {
                let _ = d.out.send((1, serde_json::json!({ "t": "error", "msg": "Joined from another place" }).to_string().into_bytes()));
                let _ = d.sock.shutdown(std::net::Shutdown::Read);
            }
        }
        if p.len() >= DIRECT_MAX_PLAYERS {
            drop(p);
            return refuse(&mut sock, "This world is full");
        }
        let Ok(s2) = sock.try_clone() else { return };
        p.insert(id, DirectPeer { uid: uid.clone(), out: out_tx.clone(), sock: s2 });
    }
    // writer
    if let Ok(mut w) = sock.try_clone() {
        let _ = w.set_write_timeout(Some(Duration::from_secs(30)));
        std::thread::spawn(move || {
            while let Ok((k, b)) = out_rx.recv() {
                let last = k == 1 && b.starts_with(br#"{"t":"error""#);
                if write_frame(&mut w, k, &b).is_err() || last {
                    let _ = w.shutdown(std::net::Shutdown::Both);
                    break;
                }
            }
        });
    }
    let _ = out_tx.send((1, serde_json::json!({ "t": "joined", "id": id }).to_string().into_bytes()));
    let _ = in_tx.send(NetIn::Text(serde_json::json!({ "t": "join", "id": id, "name": name })));
    // reader: everything the player sends goes to the game, tagged with their id
    let _ = sock.set_read_timeout(Some(Duration::from_secs(60)));
    let (mut tokens, mut t) = (80.0f32, Instant::now());
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        match read_frame(&mut sock, CLIENT_MAX_FRAME) {
            Ok((0, b)) => {
                tokens = (tokens + t.elapsed().as_secs_f32() * 80.0).min(80.0) - 1.0;
                t = Instant::now();
                if tokens < -80.0 {
                    break; // flooding
                }
                if tokens >= 0.0 {
                    let mut m = id.to_le_bytes().to_vec();
                    m.extend_from_slice(&b);
                    let _ = in_tx.send(NetIn::Bin(m));
                }
            }
            Ok(_) => {} // keep-alive
            Err(_) => break,
        }
    }
    let gone = peers.lock().map(|mut p| p.remove(&id).is_some()).unwrap_or(false);
    let _ = sock.shutdown(std::net::Shutdown::Both);
    if gone {
        let _ = in_tx.send(NetIn::Text(serde_json::json!({ "t": "leave", "id": id })));
    }
}

/// client: join a world straight at the host's address ("1.2.3.4", "host.example.com:25570")
pub fn connect_direct(api: &str, token: &str, addr: &str) -> Conn {
    let (api, token, addr) = (api.to_string(), token.to_string(), addr.trim().to_string());
    let (out_tx, out_rx) = channel::<Outgoing>();
    let (in_tx, in_rx) = channel::<NetIn>();
    let tx2 = in_tx.clone();
    std::thread::spawn(move || {
        let tx = in_tx.clone();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || run_direct(api, token, addr, out_rx, in_tx)));
        if r.is_err() {
            let _ = tx.send(NetIn::Closed("Connection error".into()));
        }
    });
    Conn { tx: out_tx, rx: in_rx, in_tx: tx2, hub: None }
}

/// "1.2.3.4" / "1.2.3.4:25570" / "[::1]:25570" / "name.org" -> "host:port"
pub fn direct_addr(s: &str) -> String {
    let s = s.trim();
    let has_port = if s.starts_with('[') { s.contains("]:") } else { s.matches(':').count() == 1 };
    if has_port {
        s.to_string()
    } else if s.matches(':').count() > 1 && !s.starts_with('[') {
        format!("[{}]:{}", s, DIRECT_PORT)
    } else {
        format!("{}:{}", s, DIRECT_PORT)
    }
}

fn run_direct(api: String, token: String, addr: String, out_rx: Receiver<Outgoing>, in_tx: Sender<NetIn>) {
    use std::net::ToSocketAddrs;
    let target = direct_addr(&addr);
    let addrs: Vec<_> = match target.to_socket_addrs() {
        Ok(a) => a.collect(),
        Err(_) => {
            let _ = in_tx.send(NetIn::Closed(format!("Could not find {}", addr)));
            return;
        }
    };
    let mut sock = None;
    for a in addrs {
        if let Ok(s) = std::net::TcpStream::connect_timeout(&a, Duration::from_secs(8)) {
            sock = Some(s);
            break;
        }
    }
    let Some(mut sock) = sock else {
        let _ = in_tx.send(NetIn::Closed(format!("Could not reach {} - is the port open on the host's router?", target)));
        return;
    };
    let _ = sock.set_nodelay(true);
    let _ = sock.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = sock.set_write_timeout(Some(Duration::from_secs(15)));
    let room = match read_frame(&mut sock, 4096) {
        Ok((1, b)) => {
            let v: serde_json::Value = serde_json::from_slice(&b).unwrap_or_default();
            if v["t"] == "error" {
                let _ = in_tx.send(NetIn::Closed(v["msg"].as_str().unwrap_or("Refused").to_string()));
                return;
            }
            if v["game"] != "aetherblock" {
                let _ = in_tx.send(NetIn::Closed("That address is not an AetherBlock world".into()));
                return;
            }
            let _ = in_tx.send(NetIn::Text(serde_json::json!({ "t": "owner", "name": v["owner"], "server": v["server"] })));
            v["room"].as_str().unwrap_or("").to_string()
        }
        _ => {
            let _ = in_tx.send(NetIn::Closed("That address is not an AetherBlock world".into()));
            return;
        }
    };
    let ticket = match crate::http::api(&api, &token, "POST", &format!("/rooms/{}/ticket", room), Some(serde_json::json!({}))) {
        Ok(r) if r.ok() => r.json()["ticket"].as_str().unwrap_or("").to_string(),
        Ok(r) => {
            let _ = in_tx.send(NetIn::Closed(if r.status == 401 { "Your session expired - restart from the launcher".to_string() } else { r.error() }));
            return;
        }
        Err(e) => {
            let _ = in_tx.send(NetIn::Closed(format!("Could not connect: {}", e)));
            return;
        }
    };
    if write_frame(&mut sock, 1, serde_json::json!({ "t": "auth", "ticket": ticket }).to_string().as_bytes()).is_err() {
        let _ = in_tx.send(NetIn::Closed("Connection lost".into()));
        return;
    }
    let _ = in_tx.send(NetIn::Open);
    // writer: the game's messages, and a keep-alive every 20 s
    let Ok(mut w) = sock.try_clone() else { return };
    let _ = w.set_write_timeout(Some(Duration::from_secs(30)));
    std::thread::spawn(move || {
        loop {
            match out_rx.recv_timeout(Duration::from_secs(20)) {
                Ok(Outgoing::Bin(b)) => {
                    if write_frame(&mut w, 0, &b).is_err() {
                        break;
                    }
                }
                Ok(Outgoing::Text(t)) => {
                    if write_frame(&mut w, 1, t.as_bytes()).is_err() {
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if write_frame(&mut w, 1, b"{}").is_err() {
                        break;
                    }
                }
                Err(_) => {
                    let _ = w.shutdown(std::net::Shutdown::Both);
                    break;
                }
            }
        }
    });
    let _ = sock.set_read_timeout(Some(Duration::from_secs(90)));
    loop {
        match read_frame(&mut sock, HOST_MAX_FRAME) {
            Ok((0, b)) => {
                let _ = in_tx.send(NetIn::Bin(b));
            }
            Ok((_, b)) => {
                let v: serde_json::Value = serde_json::from_slice(&b).unwrap_or_default();
                if v["t"] == "error" {
                    let _ = in_tx.send(NetIn::Closed(v["msg"].as_str().unwrap_or("Disconnected").to_string()));
                    return;
                }
                if v["t"].is_string() {
                    let _ = in_tx.send(NetIn::Text(v));
                }
            }
            Err(e) => {
                let _ = in_tx.send(NetIn::Closed(format!("Connection lost ({})", e)));
                return;
            }
        }
    }
}

pub fn connect(api: &str, token: &str, code: &str) -> Conn {
    let base = api.trim_end_matches('/').replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
    let (api, token, code) = (api.to_string(), token.to_string(), code.to_string());
    let (out_tx, out_rx) = channel::<Outgoing>();
    let (in_tx, in_rx) = channel::<NetIn>();
    let in_tx2 = in_tx.clone();
    std::thread::spawn(move || {
        // a crash in here must never leave the game waiting forever on "Connecting..."
        let tx = in_tx.clone();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || run_conn(base, api, token, code, out_rx, in_tx)));
        if let Err(e) = r {
            let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            let _ = tx.send(NetIn::Closed(format!("Connection error: {}", why.lines().next().unwrap_or("unknown"))));
        }
    });
    Conn { tx: out_tx, rx: in_rx, in_tx: in_tx2, hub: None }
}

/// open a TCP connection with a time limit, trying every address of the host
fn dial(url: &str) -> Result<std::net::TcpStream, String> {
    use std::net::ToSocketAddrs;
    let rest = url.split("://").nth(1).unwrap_or(url);
    let hostport = rest.split('/').next().unwrap_or(rest);
    let secure = url.starts_with("wss://");
    let addr = if hostport.contains(':') { hostport.to_string() } else { format!("{}:{}", hostport, if secure { 443 } else { 80 }) };
    let addrs: Vec<_> = addr.to_socket_addrs().map_err(|e| format!("Could not find the server ({})", e))?.collect();
    // IPv4 first: broken IPv6 routes are a common cause of hanging connections
    let mut sorted: Vec<_> = addrs.iter().filter(|a| a.is_ipv4()).cloned().collect();
    sorted.extend(addrs.iter().filter(|a| a.is_ipv6()).cloned());
    let mut last = String::from("no address");
    for a in sorted {
        match std::net::TcpStream::connect_timeout(&a, Duration::from_secs(8)) {
            Ok(s) => return Ok(s),
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("Could not reach the server ({})", last))
}

fn run_conn(base: String, api: String, token: String, code: String, out_rx: Receiver<Outgoing>, in_tx: Sender<NetIn>) {
    {
        use tungstenite::{stream::MaybeTlsStream, Message};
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        // 1) a one-minute ticket for this room (the session token stays in the HTTPS header)
        let ticket = match crate::http::api(&api, &token, "POST", &format!("/rooms/{}/ticket", code), Some(serde_json::json!({}))) {
            Ok(r) if r.ok() => r.json()["ticket"].as_str().unwrap_or("").to_string(),
            Ok(r) => {
                let msg = match r.status {
                    401 => "Your session expired - restart from the launcher".to_string(),
                    _ => r.error(),
                };
                let _ = in_tx.send(NetIn::Closed(msg));
                return;
            }
            Err(e) => {
                let _ = in_tx.send(NetIn::Closed(format!("Could not connect: {}", e)));
                return;
            }
        };
        // never send game traffic unencrypted to a remote server
        if base.starts_with("ws://") && !(base.contains("127.0.0.1") || base.contains("localhost")) {
            let _ = in_tx.send(NetIn::Closed("Refusing an insecure connection".into()));
            return;
        }
        // 2) the encrypted websocket
        let url = format!("{}/rooms/{}/ws?ticket={}", base, code, crate::http::urlencode(&ticket));
        let stream = match dial(&url) {
            Ok(s) => s,
            Err(e) => {
                let _ = in_tx.send(NetIn::Closed(e));
                return;
            }
        };
        // the handshake must not hang either
        let _ = stream.set_read_timeout(Some(Duration::from_secs(12)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(12)));
        let hs = tungstenite::client_tls(url.as_str(), stream).map_err(|e| match e {
            tungstenite::HandshakeError::Failure(e) => e,
            tungstenite::HandshakeError::Interrupted(_) => tungstenite::Error::Io(std::io::Error::new(std::io::ErrorKind::TimedOut, "the server took too long to answer")),
        });
        let (mut ws, _) = match hs {
            Ok(x) => x,
            Err(e) => {
                let msg = match &e {
                    tungstenite::Error::Http(r) if r.status() == 404 => "This world is no longer open".to_string(),
                    tungstenite::Error::Http(r) if r.status() == 401 => "Your session expired - restart from the launcher".to_string(),
                    _ => format!("Could not connect: {}", e),
                };
                let _ = in_tx.send(NetIn::Closed(msg));
                return;
            }
        };
        // from here on the socket never blocks: reads and writes that can't go on right now
        // simply wait for the next turn of the loop. (Read timeouts were used before, but on
        // Windows a timed-out read can fail with "overlapped I/O in progress" (os error 997)
        // and drop the whole connection.)
        let tcp = match ws.get_mut() {
            MaybeTlsStream::Plain(s) => Some(&*s),
            MaybeTlsStream::Rustls(s) => Some(s.get_ref()),
            _ => None,
        };
        if let Some(s) = tcp {
            let _ = s.set_read_timeout(None);
            let _ = s.set_write_timeout(None);
            let _ = s.set_nodelay(true);
            let _ = s.set_nonblocking(true);
        }
        let _ = in_tx.send(NetIn::Open);
        let mut last_ping = Instant::now();
        loop {
            let mut busy = false;
            // outgoing: queue everything, then push out as much as the socket takes
            loop {
                match out_rx.try_recv() {
                    Ok(d) => {
                        busy = true;
                        let m = match d {
                            Outgoing::Bin(b) => Message::Binary(b.into()),
                            Outgoing::Text(t) => Message::Text(t.into()),
                        };
                        match ws.write(m) {
                            Ok(()) => {}
                            Err(tungstenite::Error::Io(e)) if transient(&e) => {}
                            Err(e) => {
                                let _ = in_tx.send(NetIn::Closed(format!("Connection lost ({})", e)));
                                return;
                            }
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        let _ = ws.close(None);
                        let _ = ws.flush();
                        return;
                    }
                }
            }
            if last_ping.elapsed() > Duration::from_secs(20) {
                last_ping = Instant::now();
                let _ = ws.write(Message::Ping(Vec::new().into()));
            }
            match ws.flush() {
                Ok(()) => {}
                Err(tungstenite::Error::Io(e)) if transient(&e) => {}
                Err(e) => {
                    let _ = in_tx.send(NetIn::Closed(format!("Connection lost ({})", e)));
                    return;
                }
            }
            // incoming: everything that has arrived
            for _ in 0..256 {
            match ws.read() {
                Ok(Message::Binary(b)) => {
                    busy = true;
                    let _ = in_tx.send(NetIn::Bin(b.to_vec()));
                }
                Ok(Message::Text(t)) => {
                    let v: serde_json::Value = serde_json::from_str(t.as_str()).unwrap_or(serde_json::Value::Null);
                    if v["t"] == "error" {
                        let _ = in_tx.send(NetIn::Closed(v["msg"].as_str().unwrap_or("Disconnected").to_string()));
                        return;
                    }
                    busy = true;
                    let _ = in_tx.send(NetIn::Text(v));
                }
                Ok(Message::Close(f)) => {
                    let why = f.map(|f| f.reason.to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Disconnected".into());
                    let why = if why == "host left" { "The host closed the world".to_string() } else { why };
                    let _ = in_tx.send(NetIn::Closed(why));
                    return;
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if transient(&e) => break,
                Err(e) => {
                    let _ = in_tx.send(NetIn::Closed(format!("Connection lost ({})", e)));
                    return;
                }
            }
            }
            if !busy {
                std::thread::sleep(Duration::from_millis(3));
            }
        }
    }
}

/// socket errors that only mean "not now": nothing to read yet, or the send buffer is full
fn transient(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::*;
    // 997: overlapped I/O in progress, 10035: would block, 10060: timed out (Windows)
    matches!(e.kind(), WouldBlock | TimedOut | Interrupted) || matches!(e.raw_os_error(), Some(997) | Some(10035) | Some(10060))
}

// ---------------------------------------------------------------- protocol
pub const M_WELCOME: u8 = 1;
pub const M_CHUNK: u8 = 2;
pub const M_STATE: u8 = 3;
pub const M_BLOCK: u8 = 4;
pub const M_CHAT: u8 = 5;
pub const M_JOIN: u8 = 6;
pub const M_LEAVE: u8 = 7;
pub const M_TIME: u8 = 8;
pub const M_READY: u8 = 9;
pub const M_LOOK: u8 = 10;
pub const M_ENTS: u8 = 11;
pub const M_ENT_SAY: u8 = 12;
pub const M_ENT_ACT: u8 = 24;
pub const M_MYLOOK: u8 = 23;
pub const M_MOVE: u8 = 20;
pub const M_SET: u8 = 21;
pub const M_SAY: u8 = 22;
/// client -> host: open a chest; host -> client: its contents; client -> host: new contents
pub const M_CHEST_REQ: u8 = 26;
pub const M_CHEST: u8 = 27;
/// a visible effect shared by everyone: origin u32, kind u8, pos 3xf32, vel 3xf32, text
pub const M_FX: u8 = 29;
pub const M_CHEST_SET: u8 = 28;

#[derive(Clone, Copy, Debug, Default)]
pub struct PState {
    pub id: u32,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub held: u16,
    pub flags: u8, // 1 swinging, 2 flying, 4 in water, 8 riding, 16 blocking, 32 drawing a bow, 64 boating
    /// worn armour, 2 bits per piece
    pub armor: u8,
}

#[derive(Default)]
pub struct W {
    pub b: Vec<u8>,
}

impl W {
    pub fn new() -> W {
        W { b: Vec::with_capacity(256) }
    }
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.b.push(v);
        self
    }
    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.b.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.b.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn i32(&mut self, v: i32) -> &mut Self {
        self.b.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.b.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn f32(&mut self, v: f32) -> &mut Self {
        self.b.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn str(&mut self, s: &str) -> &mut Self {
        let s = &s.as_bytes()[..s.len().min(400)];
        self.u16(s.len() as u16);
        self.b.extend_from_slice(s);
        self
    }
    pub fn bytes(&mut self, d: &[u8]) -> &mut Self {
        self.u32(d.len() as u32);
        self.b.extend_from_slice(d);
        self
    }
    pub fn pstate(&mut self, p: &PState) -> &mut Self {
        self.u32(p.id).f32(p.pos[0]).f32(p.pos[1]).f32(p.pos[2]).f32(p.yaw).f32(p.pitch).u16(p.held).u8(p.flags).u8(p.armor)
    }
}

pub struct R<'a> {
    pub b: &'a [u8],
    pub p: usize,
}

impl<'a> R<'a> {
    pub fn new(b: &'a [u8]) -> R<'a> {
        R { b, p: 0 }
    }
    pub fn more(&self) -> bool {
        self.p < self.b.len()
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.p + n > self.b.len() {
            return None;
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Some(s)
    }
    pub fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    pub fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    pub fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    pub fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    pub fn f32(&mut self) -> Option<f32> {
        let v = f32::from_le_bytes(self.take(4)?.try_into().ok()?);
        if v.is_finite() { Some(v) } else { Some(0.0) }
    }
    pub fn str(&mut self) -> Option<String> {
        let n = self.u16()? as usize;
        Some(String::from_utf8_lossy(self.take(n)?).to_string())
    }
    pub fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()? as usize;
        self.take(n)
    }
    pub fn pstate(&mut self) -> Option<PState> {
        Some(PState { id: self.u32()?, pos: [self.f32()?, self.f32()?, self.f32()?], yaw: self.f32()?, pitch: self.f32()?, held: self.u16()?, flags: self.u8()?, armor: self.u8()? })
    }
}

/// run-length encode a chunk
pub fn rle(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let v = b[i];
        let mut n = 1;
        while i + n < b.len() && b[i + n] == v && n < 255 {
            n += 1;
        }
        out.push(n as u8);
        out.push(v);
        i += n;
    }
    out
}

pub fn unrle(d: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut b = Vec::with_capacity(size);
    for pair in d.chunks(2) {
        if pair.len() < 2 {
            return None;
        }
        for _ in 0..pair[0] {
            b.push(pair[1]);
        }
    }
    if b.len() == size { Some(b) } else { None }
}

/// what was typed in the join field: a 6-letter code, or an address that can really be one
/// ("localhost", "1.2.3.4", "[::1]", "myserver.org", each with an optional ":port")
pub fn check_join(s: &str) -> Result<(), String> {
    let s = s.trim();
    if s.len() == 6 && s.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Ok(());
    }
    let bad = || Err(format!("\"{}\" is not a code (6 letters) or an address like 1.2.3.4 or localhost", s));
    let (host, port) = if let Some(rest) = s.strip_prefix('[') {
        match rest.split_once(']') {
            Some((h, p)) => (h, p.strip_prefix(':')),
            None => return bad(),
        }
    } else if s.matches(':').count() == 1 {
        let (h, p) = s.split_once(':').unwrap_or((s, ""));
        (h, Some(p))
    } else {
        (s, None)
    };
    if let Some(p) = port {
        if p.parse::<u16>().map(|p| p == 0).unwrap_or(true) {
            return bad();
        }
    }
    let ok = host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok()
        || (host.contains('.')
            && !host.starts_with('.')
            && !host.ends_with('.')
            && host.split('.').all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
            && host.rsplit('.').next().map(|tld| tld.chars().any(|c| c.is_ascii_alphabetic())).unwrap_or(false));
    if ok { Ok(()) } else { bad() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn join_field() {
        for good in ["ABC123", "localhost", "LOCALHOST:25570", "127.0.0.1", "93.41.2.7:25570", "[::1]:25570", "::1", "play.example.org", "my-server.it:3000"] {
            assert!(super::check_join(good).is_ok(), "{}", good);
        }
        for bad in ["j", "abc", "serverx", "1.2.3", "a..b", "host:", "host:99999", ".org", "1.2.3.4:0"] {
            assert!(super::check_join(bad).is_err(), "{}", bad);
        }
    }
}

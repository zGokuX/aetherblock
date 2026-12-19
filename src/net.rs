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
}

impl Conn {
    pub fn send(&self, data: Vec<u8>) {
        let _ = self.tx.send(Outgoing::Bin(data));
    }
    /// control message to the relay (host only: kick / ban)
    pub fn send_text(&self, text: String) {
        let _ = self.tx.send(Outgoing::Text(text));
    }
}

pub fn connect(api: &str, token: &str, code: &str) -> Conn {
    let base = api.trim_end_matches('/').replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
    let (api, token, code) = (api.to_string(), token.to_string(), code.to_string());
    let (out_tx, out_rx) = channel::<Outgoing>();
    let (in_tx, in_rx) = channel::<NetIn>();
    std::thread::spawn(move || {
        // a crash in here must never leave the game waiting forever on "Connecting..."
        let tx = in_tx.clone();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || run_conn(base, api, token, code, out_rx, in_tx)));
        if let Err(e) = r {
            let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            let _ = tx.send(NetIn::Closed(format!("Connection error: {}", why.lines().next().unwrap_or("unknown"))));
        }
    });
    Conn { tx: out_tx, rx: in_rx }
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

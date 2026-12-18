// Tiny HTTP helper. Windows: the curl.exe that ships with Windows 10/11. Linux: a small
// built-in HTTPS client (rustls), because many distributions don't install curl by default.
use std::io::Write;
use std::process::{Command, Stdio};

pub struct Resp {
    pub status: u16,
    pub body: String,
}

impl Resp {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).unwrap_or(serde_json::Value::Null)
    }
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    /// server error message, if any
    pub fn error(&self) -> String {
        self.json()["error"].as_str().map(|s| s.to_string()).unwrap_or_else(|| format!("HTTP {}", self.status))
    }
}

/// method, url, optional body, extra headers
pub fn request(method: &str, url: &str, body: Option<&str>, headers: &[(&str, &str)]) -> Result<Resp, String> {
    #[cfg(not(windows))]
    {
        let mut out = Vec::new();
        let status = native::fetch(method, url, body.map(|b| b.as_bytes()), headers, 20, &mut out, None)?;
        Ok(Resp { status, body: String::from_utf8_lossy(&out).to_string() })
    }
    #[cfg(windows)]
    curl_request(method, url, body, headers)
}

/// download a URL to a file (fails on HTTP errors); `limit` is a test hook (bytes/s)
pub fn download(url: &str, dest: &std::path::Path, headers: &[(&str, &str)], timeout: u64) -> Result<(), String> {
    #[cfg(not(windows))]
    {
        let mut f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
        let limit = std::env::var("AETHER_DL_LIMIT").ok().and_then(|v| v.trim_end_matches(['k', 'K']).parse::<u64>().ok()).map(|k| k * 1024);
        let status = native::fetch("GET", url, None, headers, timeout, &mut f, limit)?;
        if !(200..300).contains(&status) {
            drop(f);
            let _ = std::fs::remove_file(dest);
            return Err(format!("download failed (HTTP {})", status));
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("curl");
        cmd.args(["-sSfL", "--max-time", &timeout.to_string()]);
        if let Ok(r) = std::env::var("AETHER_DL_LIMIT") {
            cmd.args(["--limit-rate", &r]); // test hook: slow download to see the progress bar
        }
        for (k, v) in headers {
            cmd.arg("-H").arg(format!("{}: {}", k, v));
        }
        cmd.arg("-o").arg(dest).arg(url);
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
        match cmd.status() {
            Ok(st) if st.success() => Ok(()),
            Ok(st) => Err(format!("download failed ({})", st)),
            Err(e) => Err(format!("curl not available: {}", e)),
        }
    }
}

#[cfg(windows)]
fn curl_request(method: &str, url: &str, body: Option<&str>, headers: &[(&str, &str)]) -> Result<Resp, String> {
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "--max-time", "20", "-X", method, "-w", "\n%{http_code}"]);
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{}: {}", k, v));
    }
    if body.is_some() {
        cmd.args(["--data-binary", "@-"]);
    }
    cmd.arg(url);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("curl not available: {}", e))?;
    if let Some(b) = body {
        if let Some(mut si) = child.stdin.take() {
            let _ = si.write_all(b.as_bytes());
        }
    } else {
        drop(child.stdin.take());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = match text.rfind('\n') {
        Some(i) => (text[..i].to_string(), text[i + 1..].trim().parse::<u16>().unwrap_or(0)),
        None => (String::new(), text.trim().parse::<u16>().unwrap_or(0)),
    };
    if code == 0 {
        let e = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if e.is_empty() { "no connection".into() } else { e });
    }
    Ok(Resp { status: code, body })
}

/// JSON call to the AetherBlock API with the session token
pub fn api(api: &str, token: &str, method: &str, path: &str, body: Option<serde_json::Value>) -> Result<Resp, String> {
    let url = format!("{}{}", api.trim_end_matches('/'), path);
    let auth = format!("Bearer {}", token);
    let b = body.map(|v| v.to_string());
    request(method, &url, b.as_deref(), &[("authorization", &auth), ("content-type", "application/json")])
}

/// application/x-www-form-urlencoded POST 
pub fn form(url: &str, fields: &[(&str, &str)]) -> Result<Resp, String> {
    let body: Vec<String> = fields.iter().map(|(k, v)| format!("{}={}", k, urlencode(v))).collect();
    request("POST", url, Some(&body.join("&")), &[("content-type", "application/x-www-form-urlencoded")])
}

pub fn urlencode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            _ => o.push_str(&format!("%{:02X}", b)),
        }
    }
    o
}

/// open a web page in the default browser
pub fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = Command::new("explorer").arg(url).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

/// put text on the clipboard (Windows)
pub fn copy_to_clipboard(text: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Ok(mut c) = Command::new("clip").stdin(Stdio::piped()).creation_flags(0x0800_0000).spawn() {
            if let Some(mut si) = c.stdin.take() {
                let _ = si.write_all(text.as_bytes());
            }
            let _ = c.wait();
        }
    }
    #[cfg(not(windows))]
    {
        // Wayland, then X11 tools, whichever is installed
        for (cmd, args) in [("wl-copy", &[][..]), ("xclip", &["-selection", "clipboard"][..]), ("xsel", &["-b", "-i"][..])] {
            if let Ok(mut c) = Command::new(cmd).args(args).stdin(Stdio::piped()).spawn() {
                if let Some(mut si) = c.stdin.take() {
                    let _ = si.write_all(text.as_bytes());
                }
                let _ = c.wait();
                return;
            }
        }
    }
}

/// a minimal HTTP/1.1 client over rustls (Linux has no curl everywhere)
#[cfg(not(windows))]
mod native {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    fn tls_config() -> Arc<rustls::ClientConfig> {
        static CFG: std::sync::OnceLock<Arc<rustls::ClientConfig>> = std::sync::OnceLock::new();
        CFG.get_or_init(|| {
            let mut roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            // extra authorities the system asks for (company networks, proxies)
            if let Ok(path) = std::env::var("SSL_CERT_FILE") {
                use rustls::pki_types::pem::PemObject;
                if let Ok(it) = rustls::pki_types::CertificateDer::pem_file_iter(&path) {
                    for c in it.flatten() {
                        let _ = roots.add(c);
                    }
                }
            }
            let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .expect("tls versions")
                .with_root_certificates(roots)
                .with_no_client_auth();
            Arc::new(cfg)
        })
        .clone()
    }

    struct Url {
        tls: bool,
        host: String,
        port: u16,
        path: String,
    }

    fn parse(url: &str) -> Result<Url, String> {
        let (tls, rest) = if let Some(r) = url.strip_prefix("https://") {
            (true, r)
        } else if let Some(r) = url.strip_prefix("http://") {
            (false, r)
        } else {
            return Err(format!("bad url: {}", url));
        };
        let (hostport, path) = match rest.find('/') {
            Some(i) => (&rest[..i], rest[i..].to_string()),
            None => (rest, "/".to_string()),
        };
        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (h.to_string(), p.parse().unwrap_or(if tls { 443 } else { 80 })),
            _ => (hostport.to_string(), if tls { 443 } else { 80 }),
        };
        Ok(Url { tls, host, port, path })
    }

    /// the proxy for HTTPS from the environment (HTTPS_PROXY), unless the host is in NO_PROXY
    fn https_proxy(host: &str) -> Option<(String, u16)> {
        let p = std::env::var("HTTPS_PROXY").or_else(|_| std::env::var("https_proxy")).ok()?;
        let no = std::env::var("NO_PROXY").or_else(|_| std::env::var("no_proxy")).unwrap_or_default();
        for n in no.split(',').map(|n| n.trim().trim_start_matches('*').trim_start_matches('.')) {
            if !n.is_empty() && (host == n || host.ends_with(&format!(".{}", n))) {
                return None;
            }
        }
        let rest = p.trim().trim_start_matches("http://").trim_end_matches('/');
        let rest = rest.rsplit('@').next().unwrap_or(rest);
        let (h, port) = rest.rsplit_once(':').unwrap_or((rest, "80"));
        Some((h.to_string(), port.parse().ok()?))
    }

    trait Stream: Read + Write {}
    impl<T: Read + Write> Stream for T {}

    /// one request; the body goes to `out`; follows redirects; returns the status
    pub fn fetch(method: &str, url: &str, body: Option<&[u8]>, headers: &[(&str, &str)], timeout: u64, out: &mut dyn Write, limit: Option<u64>) -> Result<u16, String> {
        let mut url = url.to_string();
        let mut method = method.to_string();
        let mut body = body.map(|b| b.to_vec());
        let deadline = Instant::now() + Duration::from_secs(timeout.max(1));
        for _ in 0..6 {
            let u = parse(&url)?;
            let proxy = if u.tls { https_proxy(&u.host) } else { None };
            let (ch, cp) = match &proxy {
                Some((h, p)) => (h.clone(), *p),
                None => (u.host.clone(), u.port),
            };
            let addr = (ch.as_str(), cp).to_socket_addrs().map_err(|e| format!("{}: {}", ch, e))?.next().ok_or("no address")?;
            let mut tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(10)).map_err(|e| format!("no connection ({})", e))?;
            if proxy.is_some() {
                // a tunnel through the proxy
                let _ = tcp.set_read_timeout(Some(Duration::from_secs(20)));
                write!(tcp, "CONNECT {}:{} HTTP/1.1\r\nHost: {}:{}\r\n\r\n", u.host, u.port, u.host, u.port).map_err(|e| e.to_string())?;
                let mut resp = Vec::new();
                let mut b = [0u8; 1];
                while !resp.ends_with(b"\r\n\r\n") && resp.len() < 8192 {
                    match tcp.read(&mut b) {
                        Ok(1) => resp.push(b[0]),
                        _ => return Err("proxy closed the connection".into()),
                    }
                }
                let line = String::from_utf8_lossy(&resp).lines().next().unwrap_or("").to_string();
                if !line.split_whitespace().nth(1).map(|c| c.starts_with('2')).unwrap_or(false) {
                    return Err(format!("proxy refused: {}", line));
                }
            }
            let _ = tcp.set_read_timeout(Some(Duration::from_secs(20)));
            let _ = tcp.set_write_timeout(Some(Duration::from_secs(20)));
            let mut s: Box<dyn Stream> = if u.tls {
                let name = rustls::pki_types::ServerName::try_from(u.host.clone()).map_err(|e| e.to_string())?;
                let conn = rustls::ClientConnection::new(tls_config(), name).map_err(|e| e.to_string())?;
                Box::new(rustls::StreamOwned::new(conn, tcp))
            } else {
                Box::new(tcp)
            };
            let mut req = format!("{} {} HTTP/1.1\r\nHost: {}\r\nAccept-Encoding: identity\r\nConnection: close\r\n", method, u.path, u.host);
            if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("user-agent")) {
                req += "User-Agent: AetherBlock\r\n";
            }
            if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("accept")) {
                req += "Accept: */*\r\n";
            }
            for (k, v) in headers {
                req += &format!("{}: {}\r\n", k, v);
            }
            if let Some(b) = &body {
                req += &format!("Content-Length: {}\r\n", b.len());
            }
            req += "\r\n";
            s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
            if let Some(b) = &body {
                s.write_all(b).map_err(|e| e.to_string())?;
            }
            s.flush().map_err(|e| e.to_string())?;
            // the header
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                match s.read(&mut byte) {
                    Ok(1) => head.push(byte[0]),
                    Ok(_) => return Err("connection closed".into()),
                    Err(e) => return Err(e.to_string()),
                }
                if head.len() > 64 * 1024 {
                    return Err("header too long".into());
                }
            }
            let head = String::from_utf8_lossy(&head).to_string();
            let mut lines = head.split("\r\n");
            let status: u16 = lines.next().and_then(|l| l.split_whitespace().nth(1)).and_then(|c| c.parse().ok()).ok_or("bad response")?;
            let mut chunked = false;
            let mut length: Option<u64> = None;
            let mut location = None;
            for l in lines {
                if let Some((k, v)) = l.split_once(':') {
                    match k.trim().to_ascii_lowercase().as_str() {
                        "transfer-encoding" => chunked = v.to_ascii_lowercase().contains("chunked"),
                        "content-length" => length = v.trim().parse().ok(),
                        "location" => location = Some(v.trim().to_string()),
                        _ => {}
                    }
                }
            }
            if (300..400).contains(&status) && status != 304 {
                if let Some(loc) = location {
                    url = if loc.starts_with("http") { loc } else { format!("{}://{}{}", if u.tls { "https" } else { "http" }, u.host, loc) };
                    if status == 303 || ((status == 301 || status == 302) && method != "GET") {
                        method = "GET".into();
                        body = None;
                    }
                    continue;
                }
            }
            let mut copied = 0u64;
            let start = Instant::now();
            let mut copy = |s: &mut dyn Stream, n: Option<u64>, out: &mut dyn Write| -> Result<(), String> {
                let mut buf = [0u8; 16384];
                let mut left = n;
                loop {
                    if Instant::now() > deadline {
                        return Err("timed out".into());
                    }
                    let want = left.map(|l| l.min(buf.len() as u64) as usize).unwrap_or(buf.len());
                    if want == 0 {
                        return Ok(());
                    }
                    let r = match s.read(&mut buf[..want]) {
                        Ok(0) => return if left.map(|l| l > 0).unwrap_or(false) { Err("connection closed early".into()) } else { Ok(()) },
                        Ok(r) => r,
                        // servers often close TLS without a goodbye after the last byte
                        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof && left.is_none() => return Ok(()),
                        Err(e) => return Err(e.to_string()),
                    };
                    out.write_all(&buf[..r]).map_err(|e| e.to_string())?;
                    copied += r as u64;
                    if let Some(l) = &mut left {
                        *l -= r as u64;
                    }
                    if let Some(lim) = limit {
                        let should = Duration::from_secs_f64(copied as f64 / lim as f64);
                        let el = start.elapsed();
                        if should > el {
                            std::thread::sleep(should - el);
                        }
                    }
                }
            };
            if chunked {
                loop {
                    let mut line = Vec::new();
                    while !line.ends_with(b"\r\n") {
                        match s.read(&mut byte) {
                            Ok(1) => line.push(byte[0]),
                            _ => return Err("broken chunk".into()),
                        }
                    }
                    let n = u64::from_str_radix(String::from_utf8_lossy(&line).trim().split(';').next().unwrap_or("0"), 16).map_err(|_| "bad chunk")?;
                    if n == 0 {
                        break;
                    }
                    copy(&mut *s, Some(n), out)?;
                    let mut crlf = [0u8; 2];
                    let _ = s.read_exact(&mut crlf);
                }
            } else if method == "HEAD" || status == 204 || status == 304 {
            } else {
                copy(&mut *s, length, out)?;
            }
            out.flush().map_err(|e| e.to_string())?;
            return Ok(status);
        }
        Err("too many redirects".into())
    }
}

// Tiny HTTP helper using the curl.exe that ships with Windows 10/11 (and curl on Linux),
// so we don't need a TLS stack for simple JSON calls.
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

/// method, url, optional body (sent on stdin), extra headers
pub fn request(method: &str, url: &str, body: Option<&str>, headers: &[(&str, &str)]) -> Result<Resp, String> {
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

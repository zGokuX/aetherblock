//! Old launchers (from before the launcher could update itself) are replaced by the game:
//! when the game is started by a launcher older than `MIN_LAUNCHER`, it downloads the current
//! launcher from GitHub, puts it in place of the old one (same file name, so shortcuts keep
//! working), starts it and closes. Up-to-date launchers pass `--launcher-build N`.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

/// the oldest launcher build the game accepts
pub const MIN_LAUNCHER: u32 = 13;
const REMOTE_BASE: &str = "https://raw.githubusercontent.com/zGokuX/aetherblock/main/release/";

pub enum State {
    Working,
    Failed(String),
}

pub struct Fix {
    old: PathBuf,
    rx: Option<Receiver<Result<PathBuf, String>>>,
    pub state: State,
}

/// the launcher that started us, if it is too old to update itself
fn outdated_launcher() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    if let Some(b) = arg("--launcher-build").and_then(|b| b.parse::<u32>().ok()) {
        if b >= MIN_LAUNCHER {
            return None;
        }
    }
    if std::env::var("AETHER_NO_LAUNCHER_FIX").is_ok() {
        return None;
    }
    // only for installs made by a launcher: <folder>/game/<the game>
    let exe = std::env::current_exe().ok()?;
    let game_dir = exe.parent()?;
    if game_dir.file_name()? != "game" {
        return None;
    }
    let base = game_dir.parent()?;
    if let Some(p) = arg("--launcher").map(PathBuf::from) {
        if p.is_file() {
            return Some(p);
        }
    }
    // very old launchers don't say who they are: the newest "...launcher..." program next to the game folder
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for e in std::fs::read_dir(base).ok()?.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_lowercase();
        let is_prog = if cfg!(windows) { name.ends_with(".exe") } else { !name.contains('.') };
        if !p.is_file() || !is_prog || !name.contains("launcher") {
            continue;
        }
        let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
        if best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) {
            best = Some((t, p));
        }
    }
    best.map(|(_, p)| p)
}

/// starts replacing the launcher if it is too old (None: nothing to do)
pub fn start() -> Option<Fix> {
    let old = outdated_launcher()?;
    let mut f = Fix { old, rx: None, state: State::Working };
    f.retry();
    Some(f)
}

impl Fix {
    pub fn retry(&mut self) {
        let (tx, rx) = channel();
        let old = self.old.clone();
        std::thread::spawn(move || {
            let _ = tx.send(replace(&old));
        });
        self.rx = Some(rx);
        self.state = State::Working;
    }

    /// true once the new launcher has been started (the game should close)
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        match rx.try_recv() {
            Ok(Ok(new)) => {
                let mut cmd = std::process::Command::new(&new);
                if let Some(d) = new.parent() {
                    cmd.current_dir(d);
                }
                match cmd.spawn() {
                    Ok(_) => return true,
                    Err(e) => self.state = State::Failed(format!("The new launcher is ready but did not start: {}", e)),
                }
                self.rx = None;
            }
            Ok(Err(e)) => {
                self.state = State::Failed(e);
                self.rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.state = State::Failed("The update stopped unexpectedly".to_string());
                self.rx = None;
            }
            Err(_) => {}
        }
        false
    }
}

fn is_program(p: &Path) -> bool {
    let mut b = [0u8; 4];
    use std::io::Read;
    let ok = std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut b)).is_ok();
    ok && (b[..2] == *b"MZ" || b == [0x7F, b'E', b'L', b'F'])
}

/// downloads the current launcher and puts it where the old one is
fn replace(old: &Path) -> Result<PathBuf, String> {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let r = crate::http::request("GET", &format!("{}latest.txt?t={}", REMOTE_BASE, t), None, &[]).map_err(|_| "Could not reach the update server - check your internet connection".to_string())?;
    if r.status != 200 {
        return Err(format!("The update server answered {}", r.status));
    }
    let key = if cfg!(windows) { "launcher_file=" } else { "launcher_file_linux=" };
    let file = r.body.lines().take_while(|l| l.trim() != "---").find_map(|l| l.trim().strip_prefix(key)).map(|s| s.trim().to_string()).ok_or("No launcher found on the update server")?;
    let dir = old.parent().ok_or("Bad launcher folder")?;
    let tmp = dir.join("launcher.download");
    crate::http::download(&format!("{}{}?t={}", REMOTE_BASE, file, t), &tmp, &[], 300).map_err(|e| format!("Download failed: {}", e))?;
    let size = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    if size < 100_000 || !is_program(&tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err("The downloaded launcher is damaged - try again".to_string());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    // the old file may still be in use for a moment: move it aside (allowed even while running)
    let aside = old.with_extension("old");
    let _ = std::fs::remove_file(&aside);
    let mut moved = false;
    for _ in 0..20 {
        if std::fs::rename(old, &aside).is_ok() || !old.exists() {
            moved = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    if !moved {
        let _ = std::fs::remove_file(&tmp);
        return Err("Close the old launcher, then try again".to_string());
    }
    if let Err(e) = std::fs::rename(&tmp, old) {
        let _ = std::fs::rename(&aside, old);
        return Err(format!("Could not install the new launcher: {}", e));
    }
    let _ = std::fs::remove_file(&aside);
    Ok(old.to_path_buf())
}

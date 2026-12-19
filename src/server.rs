//! Dedicated server: `AetherBlock --server --world "My World"` runs a world without a window,
//! like a Minecraft server. Players join with the server's address (or "localhost" on the same
//! computer), and friends can still join through the AetherBlock server with the Join button.
//! The world keeps running when the owner leaves. Type "help" in the console for commands.

use crate::{net, world, Screen, Stage};
use miniquad::EventHandler;
use std::io::BufRead;
use std::time::{Duration, Instant};

/// set when the console window is closed or Ctrl+C is pressed: save and stop
static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
fn catch_close() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(f: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }
    unsafe extern "system" fn on_ctrl(_: u32) -> i32 {
        STOP.store(true, std::sync::atomic::Ordering::Relaxed);
        // Windows waits a few seconds for us when the window is closed: enough to save
        std::thread::sleep(Duration::from_secs(4));
        1
    }
    unsafe {
        SetConsoleCtrlHandler(Some(on_ctrl), 1);
    }
}

#[cfg(unix)]
fn catch_close() {
    unsafe extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    extern "C" fn on_sig(_: i32) {
        STOP.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    unsafe {
        signal(2, on_sig); // SIGINT (Ctrl+C)
        signal(15, on_sig); // SIGTERM
        signal(1, on_sig); // SIGHUP (terminal closed)
    }
}

const HELP: &str = "Commands: list, say <text>, kick <name>, ban <name>, save, stop";

fn arg(args: &[String], k: &str) -> Option<String> {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned()
}

/// the launcher's folder (the game sits in <folder>/game)
fn launcher_dir() -> std::path::PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| ".".into());
    if exe_dir.file_name().map(|n| n == "game").unwrap_or(false) {
        exe_dir.parent().map(|p| p.to_path_buf()).unwrap_or(exe_dir)
    } else {
        exe_dir
    }
}

/// the account the launcher signed in with
fn session(args: &[String]) -> Result<net::Session, String> {
    let api = arg(args, "--api").or_else(|| std::env::var("AETHER_API").ok()).or_else(|| {
        let r = crate::http::request("GET", "https://raw.githubusercontent.com/zGokuX/aetherblock/main/release/server.txt", None, &[]).ok()?;
        let s = r.body.trim().to_string();
        s.starts_with("http").then_some(s)
    });
    let api = api.ok_or("Could not reach the AetherBlock server - check the internet connection")?;
    if let (Some(token), Some(name)) = (arg(args, "--token"), arg(args, "--name")) {
        return Ok(net::Session { api, token, name, expires: u64::MAX });
    }
    let txt = std::fs::read_to_string(launcher_dir().join("account.txt")).map_err(|_| "Not signed in: open the launcher and sign in with Google first".to_string())?;
    let mut l = txt.lines();
    let token = l.next().unwrap_or("").trim().to_string();
    let name = l.next().unwrap_or("").trim().to_string();
    let expires = l.next().and_then(|v| v.trim().parse().ok()).unwrap_or(u64::MAX);
    if token.is_empty() || name.is_empty() {
        return Err("Not signed in: open the launcher and sign in with Google first".into());
    }
    if expires < world::now_secs() {
        return Err("Your sign-in expired: open the launcher and sign in again".into());
    }
    Ok(net::Session { api, token, name, expires })
}

/// Windows: the game has no console of its own, so the server opens one for its log and commands
#[cfg(windows)]
fn console() {
    type H = *mut core::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AllocConsole() -> i32;
        fn FreeConsole() -> i32;
        fn SetStdHandle(which: u32, h: H) -> i32;
        fn CreateFileW(name: *const u16, access: u32, share: u32, sec: H, disp: u32, flags: u32, tmpl: H) -> H;
        fn SetConsoleTitleW(t: *const u16) -> i32;
    }
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    unsafe {
        FreeConsole();
        if AllocConsole() == 0 {
            return;
        }
        let (rw, share, open) = (0xC000_0000u32, 3u32, 3u32);
        let out = CreateFileW(w("CONOUT$").as_ptr(), rw, share, std::ptr::null_mut(), open, 0, std::ptr::null_mut());
        let inp = CreateFileW(w("CONIN$").as_ptr(), rw, share, std::ptr::null_mut(), open, 0, std::ptr::null_mut());
        SetStdHandle(0xFFFF_FFF5, out); // STD_OUTPUT_HANDLE (-11)
        SetStdHandle(0xFFFF_FFF4, out); // STD_ERROR_HANDLE (-12)
        SetStdHandle(0xFFFF_FFF6, inp); // STD_INPUT_HANDLE (-10)
        SetConsoleTitleW(w("AetherBlock Server").as_ptr());
    }
}

/// the server can't start: keep the window open so the message can be read
fn fail() -> ! {
    println!();
    println!("Press Enter to close");
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
    std::process::exit(1);
}

pub fn run(args: Vec<String>) {
    crate::SERVER.store(true, std::sync::atomic::Ordering::Relaxed);
    #[cfg(windows)]
    console();
    catch_close();
    // a crash shows up in the console (and the window stays open), not only in the crash file
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        old(info);
        println!("The server crashed: {}", info);
        fail();
    }));
    println!("Game folder: {}", launcher_dir().display());
    let say = |s: &str| println!("[{}] {}", clock(), s);
    let s = match session(&args) {
        Ok(s) => s,
        Err(e) => {
            say(&e);
            fail();
        }
    };
    let port = arg(&args, "--port").and_then(|p| p.parse::<u16>().ok()).unwrap_or(net::DIRECT_PORT);
    // the world: an existing one by name, or a new one
    let worlds = world::list_worlds();
    let info = if let Some(name) = arg(&args, "--new") {
        let seed = arg(&args, "--seed").and_then(|t| world::seed_from_text(&t)).unwrap_or_else(|| world::now_secs().wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut w = world::create_world(&name, seed);
        w.mode = if arg(&args, "--mode").map(|m| m.to_lowercase().starts_with('s')).unwrap_or(false) { "Survival".into() } else { "Creative".into() };
        w.write_info();
        w
    } else {
        let want = arg(&args, "--world").unwrap_or_default();
        let found = if want.is_empty() { worlds.first().cloned() } else { worlds.iter().find(|w| w.name.eq_ignore_ascii_case(&want)).cloned() };
        match found {
            Some(w) => w,
            None => {
                say(&format!("No world called \"{}\". Your worlds:", want));
                for w in &worlds {
                    println!("  {}", w.name);
                }
                println!("Start with --world \"name\", or make a new one with --new \"name\" [--mode survival] [--seed text]");
                fail();
            }
        }
    };
    say(&format!("AetherBlock server {} - world \"{}\" ({})", env!("CARGO_PKG_VERSION"), info.name, info.mode));
    say(&format!("Signed in as {}", s.name));

    crate::event::fetch_now(&s.api);
    let mut st = Stage::new();
    st.session = Some(s);
    st.cfg.direct_host = true;
    st.cfg.direct_port = port;
    st.cfg.render_distance = st.cfg.render_distance.min(6);
    st.enter_world(info);

    // console commands
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let tx_stop = tx.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    let tick = Duration::from_millis(33);
    let mut opened = false;
    let mut was_open = false;
    let mut saved = Instant::now();
    loop {
        let t0 = Instant::now();
        st.update();
        if !opened && st.screen == Screen::Playing {
            opened = true;
            st.server_park();
            st.mp_open();
            st.server_reopen_t = 30.0;
            say(&format!("World ready. Players on this computer join at localhost{}", if port == net::DIRECT_PORT { String::new() } else { format!(":{}", port) }));
            say(HELP);
        }
        if opened {
            st.server_park();
            if st.mp.is_some() {
                was_open = true;
                st.server_reopen_t = 30.0;
            } else {
                if was_open {
                    was_open = false;
                    st.server_reopen_t = 5.0;
                    say("Connection to the AetherBlock server lost - opening the world again...");
                }
                // (also retries when opening failed)
                st.server_reopen_t -= tick.as_secs_f32();
                if st.server_reopen_t <= 0.0 {
                    st.server_reopen_t = 30.0;
                    st.mp_open();
                }
            }
        }
        // everything said in the world, on the console
        for l in std::mem::take(&mut st.server_log) {
            say(&l);
        }
        if STOP.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = tx_stop.send("stop".into());
        }
        while let Ok(cmd) = rx.try_recv() {
            let cmd = cmd.trim();
            let (c, rest) = cmd.split_once(' ').unwrap_or((cmd, ""));
            match c.to_lowercase().as_str() {
                "" => {}
                "help" | "?" => say(HELP),
                "list" => {
                    let names = st.server_players();
                    say(&format!("{} player(s) online{}{}", names.len(), if names.is_empty() { "" } else { ": " }, names.join(", ")));
                }
                "say" => st.mp_chat(rest.to_string()),
                "kick" | "ban" => match st.server_find(rest) {
                    Some(id) => {
                        st.mp_kick(id, c.eq_ignore_ascii_case("ban"));
                        say(&format!("{} {}", if c.eq_ignore_ascii_case("ban") { "Banned" } else { "Kicked" }, rest));
                    }
                    None => say(&format!("Nobody called {} is online", rest)),
                },
                "save" => {
                    st.save_world_public();
                    say("World saved");
                }
                "stop" | "exit" | "quit" => {
                    say("Saving and stopping...");
                    st.save_world_public();
                    st.mp_close();
                    std::thread::sleep(Duration::from_millis(300));
                    std::process::exit(0);
                }
                _ => say(&format!("Unknown command. {}", HELP)),
            }
        }
        if saved.elapsed() > Duration::from_secs(300) {
            saved = Instant::now();
            st.save_world_public();
        }
        if let Some(rest) = tick.checked_sub(t0.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}

fn clock() -> String {
    let (_, _, _, h, m, s) = crate::shots::local_time();
    format!("{:02}:{:02}:{:02}", h, m, s)
}

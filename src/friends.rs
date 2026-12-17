// Friends screen: friend list with who is online, requests to accept or decline, world invites,
// adding friends by name and private messages - all without being in a world.
// The Friends buttons in the menus show how many things are waiting (+N).
use crate::mp::{fetch_chat, fetch_social, MpMsg, SocialData};
use crate::Screen;
use crate::Stage;

impl Stage {
    /// new data from the server; tell the player about new things while they are playing
    pub fn set_social(&mut self, d: SocialData) {
        if self.social_loaded && matches!(self.screen, Screen::Playing | Screen::Paused | Screen::Inventory) {
            for f in &d.friends {
                let before = self.social.friends.iter().find(|o| o.name == f.name).map(|o| o.unread).unwrap_or(0);
                if f.unread > before {
                    self.chat_add(format!("New message from {} - Esc > Friends to read it", f.name), [1.0, 0.85, 0.45, 1.0]);
                }
            }
            for n in &d.incoming {
                if !self.social.incoming.contains(n) {
                    self.chat_add(format!("{} wants to be your friend - Esc > Friends", n), [1.0, 0.85, 0.45, 1.0]);
                }
            }
        }
        self.social = d;
        self.social_loaded = true;
    }

    /// test hook: AETHER_FRIENDS=<friend name> opens the friends screen on that chat
    pub fn friends_test_hook(&mut self) {
        static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if self.screen != Screen::Title || self.session.is_none() || DONE.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        if let Ok(n) = std::env::var("AETHER_FRIENDS") {
            DONE.store(true, std::sync::atomic::Ordering::Relaxed);
            self.open_friends();
            if !n.is_empty() {
                self.friend_select(n);
                self.msg_input = "see you tonight at the volcano".into();
            }
        }
    }

    pub fn open_friends(&mut self) {
        if self.session.is_none() {
            self.say("Sign in with Google in the launcher to use friends");
            return;
        }
        if self.screen != Screen::Friends {
            self.friends_back = self.screen;
        }
        self.screen = Screen::Friends;
        self.focus = 0;
        self.grab(false);
        self.mp_refresh_social();
        self.friend_chat_refresh();
    }

    pub fn close_friends(&mut self) {
        self.focus = 0;
        self.screen = self.friends_back;
        if self.screen == Screen::Friends {
            self.screen = Screen::Title;
        }
    }

    /// add a friend by name, or answer a request
    pub fn friend_op(&mut self, path: &'static str, name: String) {
        if name.trim().is_empty() {
            return;
        }
        self.spawn_http(move |s| {
            let r = crate::http::api(&s.api, &s.token, "POST", path, Some(serde_json::json!({ "name": name.trim() })));
            let msg = match r {
                Ok(r) if r.ok() => match path {
                    "/friends/add" if r.json()["accepted"].as_bool() == Some(true) => format!("You and {} are now friends", name.trim()),
                    "/friends/add" => format!("Friend request sent to {}", name.trim()),
                    "/friends/accept" => format!("You and {} are now friends", name.trim()),
                    "/friends/decline" => "Request declined".to_string(),
                    "/friends/remove" => format!("{} removed from your friends", name.trim()),
                    _ => String::new(),
                },
                Ok(r) => r.error(),
                Err(e) => e,
            };
            MpMsg::SocialInfo(fetch_social(s), msg)
        });
    }

    pub fn friend_select(&mut self, name: String) {
        self.friend_sel = Some(name);
        self.chat_msgs.clear();
        self.msg_input.clear();
        self.focus = 5;
        self.friend_chat_refresh();
    }

    pub fn friend_chat_refresh(&mut self) {
        let Some(name) = self.friend_sel.clone() else { return };
        self.spawn_http(move |s| {
            let r = fetch_chat(s, &name);
            MpMsg::Chat(name, r)
        });
    }

    pub fn friend_send(&mut self) {
        let Some(name) = self.friend_sel.clone() else { return };
        let text: String = self.msg_input.trim().chars().take(240).collect();
        if text.is_empty() {
            return;
        }
        self.msg_input.clear();
        // show it right away
        self.chat_msgs.push((true, text.clone()));
        self.spawn_http(move |s| {
            let r = crate::http::api(&s.api, &s.token, "POST", "/messages", Some(serde_json::json!({ "name": name, "text": text })));
            match r {
                Ok(r) if r.ok() => MpMsg::Chat(name.clone(), fetch_chat(s, &name)),
                Ok(r) => MpMsg::Chat(name, Err(r.error())),
                Err(e) => MpMsg::Chat(name, Err(e)),
            }
        });
    }

    /// text typed while the friends screen is open
    pub fn friends_char(&mut self, c: char) {
        match self.focus {
            4 => {
                if self.friend_input.chars().count() < 16 && (c.is_ascii_alphanumeric() || c == '_') {
                    self.friend_input.push(c);
                }
            }
            5 => {
                if self.msg_input.chars().count() < 240 {
                    self.msg_input.push(c);
                }
            }
            _ => {}
        }
    }

    /// keys on the friends screen; true if used
    pub fn friends_key(&mut self, k: miniquad::KeyCode) -> bool {
        use miniquad::KeyCode;
        match (k, self.focus) {
            (KeyCode::Backspace, 4) => {
                self.friend_input.pop();
                true
            }
            (KeyCode::Backspace, 5) => {
                self.msg_input.pop();
                true
            }
            (KeyCode::Enter | KeyCode::KpEnter, 4) => {
                let n = std::mem::take(&mut self.friend_input);
                self.friend_op("/friends/add", n);
                true
            }
            (KeyCode::Enter | KeyCode::KpEnter, 5) => {
                self.friend_send();
                true
            }
            (KeyCode::Tab, _) => {
                self.focus = if self.focus == 4 && self.friend_sel.is_some() { 5 } else { 4 };
                true
            }
            _ => false,
        }
    }
}

/// split a message into lines of at most `max` characters (at spaces when possible)
pub fn wrap(s: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in s.split(' ') {
        let mut w = word.to_string();
        while w.chars().count() > max {
            let head: String = w.chars().take(max).collect();
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            out.push(head);
            w = w.chars().skip(max).collect();
        }
        if line.chars().count() + w.chars().count() + 1 > max && !line.is_empty() {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&w);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

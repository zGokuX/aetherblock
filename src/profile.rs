// The player's profile lives on the server with the account, so the same character look and
// achievements follow you to any computer. A copy stays on this PC for playing offline.
use crate::mp::MpMsg;
use crate::Stage;

#[derive(Default)]
pub struct ProfileSync {
    /// asked the server for the profile (once per run)
    pub asked: bool,
    /// the answer came: from now on changes are uploaded
    pub ready: bool,
    /// something changed that the server does not know yet
    pub dirty: bool,
    /// a request is on its way
    pub waiting: bool,
    /// when to ask again after a failure (seconds of game time)
    pub retry_at: f64,
}

fn look_text(l: &crate::character::Look) -> String {
    l.to_bytes().iter().map(|b| b.to_string()).collect::<Vec<_>>().join(",")
}

impl Stage {
    /// signed in and the server answers: needed to change the character
    pub fn online(&self) -> bool {
        self.session.is_some() && self.profile.ready
    }

    pub fn profile_tick(&mut self) {
        if self.session.is_none() {
            return;
        }
        // offline: keep trying every few seconds so the editor opens as soon as we are back
        if !self.profile.ready && !self.profile.waiting && self.time >= self.profile.retry_at {
            self.profile.asked = true;
            self.profile.waiting = true;
            self.profile.retry_at = self.time + 8.0;
            self.spawn_http(|s| match crate::http::api(&s.api, &s.token, "GET", "/profile", None) {
                Ok(r) if r.ok() => {
                    let j = r.json();
                    MpMsg::Profile(Ok((j["look"].as_str().map(|x| x.to_string()), j["ach"].as_str().map(|x| x.to_string()))))
                }
                Ok(r) => MpMsg::Profile(Err(r.error())),
                Err(e) => MpMsg::Profile(Err(e)),
            });
        }
        // upload once you leave the character editor (not on every click)
        if self.profile.ready && self.profile.dirty && self.screen != crate::Screen::Character {
            self.profile.dirty = false;
            self.profile_upload();
        }
    }

    /// the server answered: its profile wins, local things it does not have are sent up
    pub fn profile_loaded(&mut self, r: Result<(Option<String>, Option<String>), String>) {
        self.profile.waiting = false;
        let Ok((look, ach)) = r else {
            // offline or server trouble: keep the local profile, ask again soon
            return;
        };
        self.profile.ready = true;
        let mut upload = false;
        match look.as_deref().map(|t| t.split(',').filter_map(|x| x.trim().parse().ok()).collect::<Vec<u8>>()) {
            Some(v) if v.len() >= 11 => {
                let l = crate::character::Look::from_bytes(&v);
                if l != self.look {
                    self.look = l;
                    self.look.save();
                    self.mp_send_look();
                }
            }
            _ => upload = true, // first time with this account: keep the look made on this PC
        }
        // achievements: everything earned anywhere counts
        let server: std::collections::HashSet<u8> = ach.as_deref().unwrap_or("").split(',').filter_map(|x| x.trim().parse().ok()).collect();
        self.goals_merge(&server);
        upload |= self.goals.got.len() > server.len();
        if upload {
            self.profile_upload();
        }
    }

    pub fn profile_upload(&mut self) {
        if self.session.is_none() || !self.profile.ready {
            self.profile.dirty = true;
            return;
        }
        let look = look_text(&self.look);
        let mut a: Vec<u8> = self.goals.got.iter().cloned().collect();
        a.sort();
        let ach = a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
        self.spawn_http(move |s| {
            let r = crate::http::api(&s.api, &s.token, "POST", "/profile", Some(serde_json::json!({ "look": look, "ach": ach })));
            match r {
                Ok(r) if r.ok() => MpMsg::Info(String::new()),
                _ => MpMsg::ProfileFailed,
            }
        });
    }
}

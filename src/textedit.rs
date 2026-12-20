// Ctrl+A / Ctrl+C / Ctrl+X / Ctrl+V in every text field of the game (chat, world name and seed,
// join code / address, friends, messages, waypoint names). Fields have no cursor, so "select all"
// is the only selection: typing or Backspace then replaces / clears the whole text.
use crate::{Screen, Stage};
use miniquad::{KeyCode, KeyMods};
use std::sync::atomic::{AtomicBool, Ordering};

/// the focused field's text is selected (drawn highlighted)
pub static SELECTED: AtomicBool = AtomicBool::new(false);

pub fn selected() -> bool {
    SELECTED.load(Ordering::Relaxed)
}

fn set_selected(on: bool) {
    SELECTED.store(on, Ordering::Relaxed);
}

impl Stage {
    /// the text field that has the keyboard right now
    fn field_mut(&mut self) -> Option<&mut String> {
        if let Some(s) = &mut self.wp_input {
            return Some(s);
        }
        if self.chat_open {
            return Some(&mut self.chat_input);
        }
        match (self.screen, self.focus) {
            (Screen::Friends, 4) => Some(&mut self.friend_input),
            (Screen::Friends, 5) => Some(&mut self.msg_input),
            (Screen::Multiplayer, 3) => Some(&mut self.join_code),
            (Screen::CreateWorld, 1) => Some(&mut self.new_name),
            (Screen::CreateWorld, 2) => Some(&mut self.new_seed),
            _ => None,
        }
    }

    /// Ctrl shortcuts and the effect of a selection on Backspace; true if the key was used
    pub fn text_edit_key(&mut self, k: KeyCode, m: KeyMods) -> bool {
        if self.field_mut().is_none() {
            set_selected(false);
            return false;
        }
        let ctrl = (m.ctrl || m.logo) && !m.alt;
        if ctrl {
            match k {
                KeyCode::A => {
                    let empty = self.field_mut().map(|s| s.is_empty()).unwrap_or(true);
                    set_selected(!empty);
                    return true;
                }
                KeyCode::C | KeyCode::X => {
                    let text = self.field_mut().map(|s| s.clone()).unwrap_or_default();
                    if !text.is_empty() {
                        set_clipboard(&text);
                        if k == KeyCode::X {
                            if let Some(s) = self.field_mut() {
                                s.clear();
                            }
                            set_selected(false);
                        }
                    }
                    return true;
                }
                KeyCode::V => {
                    if let Some(text) = get_clipboard() {
                        if selected() {
                            if let Some(s) = self.field_mut() {
                                s.clear();
                            }
                            set_selected(false);
                        }
                        // goes through the same checks as typing (allowed letters, length)
                        let mods = KeyMods { shift: false, ctrl: false, alt: false, logo: false };
                        for c in text.chars() {
                            let c = if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c };
                            miniquad::EventHandler::char_event(self, c, mods, false);
                        }
                        if let Some(s) = self.field_mut() {
                            let t = s.trim_end().to_string();
                            *s = t;
                        }
                    }
                    return true;
                }
                _ => return false,
            }
        }
        if selected() {
            match k {
                KeyCode::Backspace | KeyCode::Delete => {
                    if let Some(s) = self.field_mut() {
                        s.clear();
                    }
                    set_selected(false);
                    return true;
                }
                KeyCode::LeftShift | KeyCode::RightShift | KeyCode::LeftControl | KeyCode::RightControl | KeyCode::LeftAlt | KeyCode::RightAlt => {}
                _ => set_selected(false),
            }
        }
        false
    }

    /// a typed letter replaces the selected text
    pub fn text_edit_char(&mut self, c: char) {
        if selected() && !c.is_control() {
            if let Some(s) = self.field_mut() {
                s.clear();
            }
            set_selected(false);
        }
    }

    /// clicking somewhere ends the selection
    pub fn text_edit_click(&mut self) {
        set_selected(false);
    }
}

fn set_clipboard(text: &str) {
    crate::http::copy_to_clipboard(text);
}

fn get_clipboard() -> Option<String> {
    #[cfg(windows)]
    {
        miniquad::window::clipboard_get().filter(|s| !s.is_empty())
    }
    #[cfg(not(windows))]
    {
        if let Some(s) = miniquad::window::clipboard_get().filter(|s| !s.is_empty()) {
            return Some(s);
        }
        // Wayland, then X11 tools, whichever is installed
        for (cmd, args) in [("wl-paste", &["-n"][..]), ("xclip", &["-selection", "clipboard", "-o"][..]), ("xsel", &["-b", "-o"][..])] {
            if let Ok(out) = std::process::Command::new(cmd).args(args).stderr(std::process::Stdio::null()).output() {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout).to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
        None
    }
}

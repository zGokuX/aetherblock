// Persistent game settings (plain text key=value next to the exe).

#[derive(Clone)]
pub struct Settings {
    pub render_distance: i32,
    pub fov: f32,
    pub sensitivity: f32,
    pub invert_y: bool,
    pub shadows: bool,
    pub shadow_quality: i32, // 0 low, 1 medium, 2 high
    pub bloom: bool,
    pub god_rays: bool,
    pub particles: bool,
    pub view_bob: bool,
    /// walk up one-block steps without pressing jump
    pub auto_jump: bool,
    /// hosting: also accept players straight at this computer's address (port forwarding)
    pub direct_host: bool,
    pub direct_port: u16,
    pub fullscreen: bool,
    pub show_fps: bool,
    pub vsync_hint: bool,
    pub master: f32,
    pub sfx: f32,
    pub ambient: f32,
    pub music: f32,
    /// 0 low, 1 medium, 2 high, 3 ultra, 4 custom
    pub quality: i32,
    pub auto_done: bool,
    /// frame rate cap while playing (0 = unlimited)
    pub max_fps: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            render_distance: 10,
            fov: 75.0,
            sensitivity: 1.0,
            invert_y: false,
            shadows: true,
            shadow_quality: 1,
            bloom: true,
            god_rays: true,
            particles: true,
            view_bob: true,
            auto_jump: true,
            direct_host: false,
            direct_port: crate::net::DIRECT_PORT,
            fullscreen: false,
            show_fps: true,
            vsync_hint: true,
            master: 0.8,
            sfx: 1.0,
            ambient: 0.7,
            music: 0.45,
            quality: 2,
            auto_done: false,
            max_fps: 60,
        }
    }
}

fn path() -> std::path::PathBuf {
    let mut p = crate::world::save_path();
    p.set_file_name("aetherblock_settings.txt");
    p
}

/// steps of the Max FPS slider (0 = unlimited)
pub const FPS_STEPS: [i32; 6] = [30, 60, 90, 120, 144, 0];

pub const QUALITY_NAMES: [&str; 5] = ["Low", "Medium", "High", "Ultra", "Custom"];

impl Settings {
    pub fn apply_preset(&mut self, q: i32) {
        let q = q.clamp(0, 3);
        self.quality = q;
        match q {
            0 => {
                self.render_distance = 6;
                self.shadows = false;
                self.shadow_quality = 0;
                self.bloom = false;
                self.god_rays = false;
                self.particles = true;
            }
            1 => {
                self.render_distance = 9;
                self.shadows = true;
                self.shadow_quality = 0;
                self.bloom = true;
                self.god_rays = false;
                self.particles = true;
            }
            2 => {
                self.render_distance = 12;
                self.shadows = true;
                self.shadow_quality = 1;
                self.bloom = true;
                self.god_rays = true;
                self.particles = true;
            }
            _ => {
                self.render_distance = 18;
                self.shadows = true;
                self.shadow_quality = 2;
                self.bloom = true;
                self.god_rays = true;
                self.particles = true;
            }
        }
    }

    pub fn load() -> Self {
        let mut s = Settings::default();
        let Ok(txt) = std::fs::read_to_string(path()) else { return s };
        for line in txt.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            let f = v.parse::<f32>().ok();
            let b = v == "true";
            match k.trim() {
                "render_distance" => s.render_distance = f.map(|x| x as i32).unwrap_or(s.render_distance).clamp(4, 24),
                "fov" => s.fov = f.unwrap_or(s.fov).clamp(50.0, 110.0),
                "sensitivity" => s.sensitivity = f.unwrap_or(s.sensitivity).clamp(0.1, 3.0),
                "invert_y" => s.invert_y = b,
                "shadows" => s.shadows = b,
                "shadow_quality" => s.shadow_quality = f.map(|x| x as i32).unwrap_or(1).clamp(0, 2),
                "bloom" => s.bloom = b,
                "god_rays" => s.god_rays = b,
                "particles" => s.particles = b,
                "view_bob" => s.view_bob = b,
                "auto_jump" => s.auto_jump = b,
                "direct_host" => s.direct_host = b,
                "direct_port" => s.direct_port = f.map(|x| x as u16).filter(|p| *p >= 1024).unwrap_or(crate::net::DIRECT_PORT),
                "fullscreen" => s.fullscreen = b,
                "show_fps" => s.show_fps = b,
                "master" => s.master = f.unwrap_or(s.master).clamp(0.0, 1.0),
                "sfx" => s.sfx = f.unwrap_or(s.sfx).clamp(0.0, 1.0),
                "ambient" => s.ambient = f.unwrap_or(s.ambient).clamp(0.0, 1.0),
                "music" => s.music = f.unwrap_or(s.music).clamp(0.0, 1.0),
                "quality" => s.quality = f.map(|x| x as i32).unwrap_or(2).clamp(0, 4),
                "auto_done" => s.auto_done = b,
                "max_fps" => s.max_fps = f.map(|x| x as i32).unwrap_or(60).clamp(0, 240),
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        // the dedicated server never touches the player's own options
        if crate::is_server() {
            return;
        }
        let txt = format!(
            "render_distance={}\nfov={}\nsensitivity={}\ninvert_y={}\nshadows={}\nshadow_quality={}\nbloom={}\ngod_rays={}\nparticles={}\nview_bob={}\nfullscreen={}\nshow_fps={}\nmaster={}\nsfx={}\nambient={}\nmusic={}\nquality={}\nauto_done={}\nmax_fps={}\nauto_jump={}\ndirect_host={}\ndirect_port={}\n",
            self.render_distance, self.fov, self.sensitivity, self.invert_y, self.shadows, self.shadow_quality, self.bloom, self.god_rays,
            self.particles, self.view_bob, self.fullscreen, self.show_fps, self.master, self.sfx, self.ambient, self.music, self.quality, self.auto_done, self.max_fps, self.auto_jump, self.direct_host, self.direct_port
        );
        let _ = std::fs::write(path(), txt);
    }
}

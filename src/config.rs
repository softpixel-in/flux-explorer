//! Tiny key=value config at ~/.config/flux/config.

use std::path::PathBuf;

use crate::{icon::IconMode, theme::Accent};

pub struct Config {
    pub theme: usize,
    pub accent: Accent,
    pub show_hidden: bool,
    pub icon: IconMode,
    /// Quick Access, in order.
    pub pins: Vec<PathBuf>,
}

fn path() -> PathBuf {
    crate::platform::config_dir().join("config")
}

fn default_pins() -> Vec<PathBuf> {
    let dirs = crate::fs::user_dirs();
    let mut v = vec![crate::fs::home()];
    for k in ["desktop", "documents", "downloads", "pictures", "videos", "music"] {
        if let Some(p) = dirs.get(k) {
            v.push(p.clone());
        }
    }
    v
}

impl Config {
    pub fn load() -> Self {
        let mut c = Config { theme: 0, accent: Accent::Theme, show_hidden: false, icon: IconMode::Auto, pins: vec![] };
        let mut pins_set = false;
        let text = std::fs::read_to_string(path()).unwrap_or_default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match (k.trim(), v.trim()) {
                ("theme", v) => c.theme = crate::theme::index_of(v).unwrap_or(0),
                ("accent", v) => c.accent = Accent::parse(v).unwrap_or(Accent::Theme),
                ("hidden", v) => c.show_hidden = v == "true",
                ("icon", v) => c.icon = IconMode::parse(v).unwrap_or(IconMode::Auto),
                ("pins", _) => pins_set = true,
                ("pin", v) if !v.is_empty() => c.pins.push(PathBuf::from(v)),
                _ => {}
            }
        }
        if !pins_set {
            c.pins = default_pins();
        }
        c
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut s = format!(
            "theme = {}\naccent = {}\nhidden = {}\nicon = {}\npins = set\n",
            crate::theme::THEMES[self.theme].slug,
            self.accent.name(),
            self.show_hidden,
            self.icon.name()
        );
        for pin in &self.pins {
            s.push_str(&format!("pin = {}\n", pin.display()));
        }
        let _ = std::fs::write(p, s);
    }
}

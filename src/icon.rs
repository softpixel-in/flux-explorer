//! The app icon comes in a dark and a light version. Both are embedded; the
//! chosen one is written to the user's icon theme as `flux`, so launchers and
//! window decorations pick it up.

use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconMode {
    /// Light icon with light themes, dark icon otherwise.
    Auto,
    Dark,
    Light,
}

impl IconMode {
    pub const ALL: [IconMode; 3] = [IconMode::Auto, IconMode::Dark, IconMode::Light];

    pub fn name(self) -> &'static str {
        match self {
            IconMode::Auto => "auto",
            IconMode::Dark => "dark",
            IconMode::Light => "light",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == s)
    }

    pub fn next(self) -> Self {
        match self {
            IconMode::Auto => IconMode::Dark,
            IconMode::Dark => IconMode::Light,
            IconMode::Light => IconMode::Auto,
        }
    }

    /// Whether the light icon should be used with this theme.
    pub fn light(self, light_theme: bool) -> bool {
        match self {
            IconMode::Auto => light_theme,
            IconMode::Dark => false,
            IconMode::Light => true,
        }
    }
}

macro_rules! pngs {
    ($v:literal) => {
        [
            (16, include_bytes!(concat!("../assets/icon/png/", $v, "-16.png")).as_slice()),
            (22, include_bytes!(concat!("../assets/icon/png/", $v, "-22.png")).as_slice()),
            (24, include_bytes!(concat!("../assets/icon/png/", $v, "-24.png")).as_slice()),
            (32, include_bytes!(concat!("../assets/icon/png/", $v, "-32.png")).as_slice()),
            (48, include_bytes!(concat!("../assets/icon/png/", $v, "-48.png")).as_slice()),
            (64, include_bytes!(concat!("../assets/icon/png/", $v, "-64.png")).as_slice()),
            (128, include_bytes!(concat!("../assets/icon/png/", $v, "-128.png")).as_slice()),
            (256, include_bytes!(concat!("../assets/icon/png/", $v, "-256.png")).as_slice()),
            (512, include_bytes!(concat!("../assets/icon/png/", $v, "-512.png")).as_slice()),
        ]
    };
}

const DARK_SVG: &[u8] = include_bytes!("../assets/icon/flux-dark.svg");
const LIGHT_SVG: &[u8] = include_bytes!("../assets/icon/flux-light.svg");
const DARK_PNG: [(u32, &[u8]); 9] = pngs!("dark");
const LIGHT_PNG: [(u32, &[u8]); 9] = pngs!("light");

fn hicolor() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::fs::home().join(".local/share"))
        .join("icons/hicolor")
}

/// Write the chosen icon as `flux` in the user's icon theme. Only touches files
/// that differ; returns whether anything changed.
pub fn install(light: bool) -> std::io::Result<bool> {
    let root = hicolor();
    let (svg, pngs) = if light { (LIGHT_SVG, &LIGHT_PNG) } else { (DARK_SVG, &DARK_PNG) };
    let mut files: Vec<(PathBuf, &[u8])> = vec![(root.join("scalable/apps/flux.svg"), svg)];
    files.extend(pngs.iter().map(|(s, b)| (root.join(format!("{s}x{s}/apps/flux.png")), *b)));
    let mut changed = false;
    for (path, bytes) in files {
        if std::fs::read(&path).is_ok_and(|old| old == bytes) {
            continue;
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, bytes)?;
        changed = true;
    }
    if changed {
        // Refresh the theme cache so launchers notice; harmless if the tool is missing.
        let _ = std::process::Command::new("gtk-update-icon-cache")
            .args(["-f", "-t", "-q"])
            .arg(&root)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .and_then(|mut c| c.wait());
    }
    Ok(changed)
}

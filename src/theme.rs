//! Theme palettes (after Omarchy's set). Every pane shares `bg`; the accent comes
//! from the theme unless the user overrides it; file-type colours are part of the
//! palette so names stay readable on light themes too.

use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::{Rgba, rgb};

use crate::fs::{Entry, Kind};

/// Preferred monospace fonts, first installed one wins.
const MONO_CANDIDATES: &[&str] = &[
    "GeistMono Nerd Font Mono",
    "Geist Mono",
    "JetBrainsMono Nerd Font Mono",
    "JetBrains Mono",
    "SF Mono",
    "Menlo",
    "Cascadia Mono",
    "Consolas",
    "DejaVu Sans Mono",
    "Liberation Mono",
];

static MONO: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// Pick the UI font from what's installed (call once at startup).
pub fn init_font(installed: &[String]) {
    let pick = MONO_CANDIDATES.iter().find(|c| installed.iter().any(|f| f == *c)).copied().unwrap_or("monospace");
    let _ = MONO.set(pick);
}

pub fn mono() -> &'static str {
    MONO.get().copied().unwrap_or(MONO_CANDIDATES[0])
}

pub struct Palette {
    pub slug: &'static str,
    pub name: &'static str,
    pub light: bool,
    bg: u32,
    chrome: u32,
    hover: u32,
    trail: u32,
    line: u32,
    popup: u32,
    txt: u32,
    txt2: u32,
    dim: u32,
    faint: u32,
    acc: u32,
    on_acc: u32,
    red: u32,
    green: u32,
    blue: u32,
    magenta: u32,
    cyan: u32,
    yellow: u32,
    orange: u32,
    purple: u32,
    dir: u32,
}

pub const THEMES: &[Palette] = &[
    Palette {
        slug: "matte-black", name: "Matte Black", light: false,
        bg: 0x0f0f0f, chrome: 0x141414, hover: 0x1a1a1a, trail: 0x262626, line: 0x1f1f1f, popup: 0x1a1a1a,
        txt: 0xe8e6e1, txt2: 0xb4b2ac, dim: 0x75736e, faint: 0x4a4946, acc: 0xff5a1f, on_acc: 0x0f0f0f,
        red: 0xef4444, green: 0x4cc38a, blue: 0x5b9dff, magenta: 0xe46fd0, cyan: 0x2fb7c4,
        yellow: 0xd8c27a, orange: 0xf0a84b, purple: 0x7d74ff, dir: 0x9fb4c2,
    },
    Palette {
        slug: "tokyo-night", name: "Tokyo Night", light: false,
        bg: 0x1a1b26, chrome: 0x16161e, hover: 0x202231, trail: 0x292e42, line: 0x232433, popup: 0x1f2335,
        txt: 0xc0caf5, txt2: 0xa9b1d6, dim: 0x565f89, faint: 0x3b4261, acc: 0x7aa2f7, on_acc: 0x1a1b26,
        red: 0xf7768e, green: 0x9ece6a, blue: 0x7aa2f7, magenta: 0xbb9af7, cyan: 0x7dcfff,
        yellow: 0xe0af68, orange: 0xff9e64, purple: 0x9d7cd8, dir: 0x89ddff,
    },
    Palette {
        slug: "catppuccin", name: "Catppuccin", light: false,
        bg: 0x1e1e2e, chrome: 0x181825, hover: 0x26263a, trail: 0x313244, line: 0x28283b, popup: 0x252536,
        txt: 0xcdd6f4, txt2: 0xbac2de, dim: 0x7f849c, faint: 0x585b70, acc: 0xcba6f7, on_acc: 0x1e1e2e,
        red: 0xf38ba8, green: 0xa6e3a1, blue: 0x89b4fa, magenta: 0xf5c2e7, cyan: 0x94e2d5,
        yellow: 0xf9e2af, orange: 0xfab387, purple: 0xb4befe, dir: 0x89dceb,
    },
    Palette {
        slug: "gruvbox", name: "Gruvbox", light: false,
        bg: 0x282828, chrome: 0x1d2021, hover: 0x32302f, trail: 0x3c3836, line: 0x32302f, popup: 0x32302f,
        txt: 0xebdbb2, txt2: 0xd5c4a1, dim: 0x928374, faint: 0x665c54, acc: 0xfabd2f, on_acc: 0x282828,
        red: 0xfb4934, green: 0xb8bb26, blue: 0x83a598, magenta: 0xd3869b, cyan: 0x8ec07c,
        yellow: 0xfabd2f, orange: 0xfe8019, purple: 0xd3869b, dir: 0x83a598,
    },
    Palette {
        slug: "everforest", name: "Everforest", light: false,
        bg: 0x2d353b, chrome: 0x272e33, hover: 0x343f44, trail: 0x3d484d, line: 0x343f44, popup: 0x343f44,
        txt: 0xd3c6aa, txt2: 0xc5b9a0, dim: 0x859289, faint: 0x56635f, acc: 0xa7c080, on_acc: 0x2d353b,
        red: 0xe67e80, green: 0xa7c080, blue: 0x7fbbb3, magenta: 0xd699b6, cyan: 0x83c092,
        yellow: 0xdbbc7f, orange: 0xe69875, purple: 0xd699b6, dir: 0x7fbbb3,
    },
    Palette {
        slug: "kanagawa", name: "Kanagawa", light: false,
        bg: 0x1f1f28, chrome: 0x16161d, hover: 0x2a2a37, trail: 0x363646, line: 0x2a2a37, popup: 0x2a2a37,
        txt: 0xdcd7ba, txt2: 0xc8c093, dim: 0x727169, faint: 0x54546d, acc: 0x7e9cd8, on_acc: 0x1f1f28,
        red: 0xe46876, green: 0x98bb6c, blue: 0x7e9cd8, magenta: 0x957fb8, cyan: 0x7fb4ca,
        yellow: 0xe6c384, orange: 0xffa066, purple: 0x938aa9, dir: 0x7fb4ca,
    },
    Palette {
        slug: "nord", name: "Nord", light: false,
        bg: 0x2e3440, chrome: 0x292e39, hover: 0x3b4252, trail: 0x434c5e, line: 0x3b4252, popup: 0x3b4252,
        txt: 0xeceff4, txt2: 0xd8dee9, dim: 0x7b88a1, faint: 0x4c566a, acc: 0x88c0d0, on_acc: 0x2e3440,
        red: 0xbf616a, green: 0xa3be8c, blue: 0x81a1c1, magenta: 0xb48ead, cyan: 0x8fbcbb,
        yellow: 0xebcb8b, orange: 0xd08770, purple: 0xb48ead, dir: 0x88c0d0,
    },
    Palette {
        slug: "rose-pine", name: "Rosé Pine", light: false,
        bg: 0x191724, chrome: 0x16141f, hover: 0x1f1d2e, trail: 0x26233a, line: 0x21202e, popup: 0x1f1d2e,
        txt: 0xe0def4, txt2: 0xc5c1de, dim: 0x6e6a86, faint: 0x524f67, acc: 0xebbcba, on_acc: 0x191724,
        red: 0xeb6f92, green: 0x9ccfd8, blue: 0xc4a7e7, magenta: 0xebbcba, cyan: 0x9ccfd8,
        yellow: 0xf6c177, orange: 0xf6c177, purple: 0xc4a7e7, dir: 0x9ccfd8,
    },
    Palette {
        slug: "osaka-jade", name: "Osaka Jade", light: false,
        bg: 0x111c18, chrome: 0x0d1613, hover: 0x18261f, trail: 0x23372f, line: 0x1a2a23, popup: 0x18261f,
        txt: 0xc1c497, txt2: 0xa9ad88, dim: 0x5f7a6a, faint: 0x3c5048, acc: 0x2dd5b7, on_acc: 0x111c18,
        red: 0xff5345, green: 0x63b07a, blue: 0x509475, magenta: 0xd2689c, cyan: 0x2dd5b7,
        yellow: 0xe5c736, orange: 0xdb9f6c, purple: 0xa58bd2, dir: 0x75bbb3,
    },
    Palette {
        slug: "ristretto", name: "Ristretto", light: false,
        bg: 0x2c2525, chrome: 0x211c1c, hover: 0x352e2e, trail: 0x403838, line: 0x352e2e, popup: 0x352e2e,
        txt: 0xfff1f3, txt2: 0xe6d9db, dim: 0x948a8b, faint: 0x5b5353, acc: 0xf9cc6c, on_acc: 0x2c2525,
        red: 0xfd6883, green: 0xadda78, blue: 0x85dacc, magenta: 0xa8a9eb, cyan: 0x85dacc,
        yellow: 0xf9cc6c, orange: 0xf38d70, purple: 0xa8a9eb, dir: 0x85dacc,
    },
    Palette {
        slug: "catppuccin-latte", name: "Catppuccin Latte", light: true,
        bg: 0xeff1f5, chrome: 0xe6e9ef, hover: 0xe6e9ef, trail: 0xdce0e8, line: 0xdce0e8, popup: 0xe6e9ef,
        txt: 0x4c4f69, txt2: 0x5c5f77, dim: 0x8c8fa1, faint: 0xacb0be, acc: 0x8839ef, on_acc: 0xffffff,
        red: 0xd20f39, green: 0x40a02b, blue: 0x1e66f5, magenta: 0xea76cb, cyan: 0x179299,
        yellow: 0xdf8e1d, orange: 0xfe640b, purple: 0x7287fd, dir: 0x04a5e5,
    },
    Palette {
        slug: "flexoki-light", name: "Flexoki Light", light: true,
        bg: 0xfffcf0, chrome: 0xf2f0e5, hover: 0xf2f0e5, trail: 0xe6e4d9, line: 0xe6e4d9, popup: 0xf2f0e5,
        txt: 0x100f0f, txt2: 0x403e3c, dim: 0x6f6e69, faint: 0xb7b5ac, acc: 0x205ea6, on_acc: 0xfffcf0,
        red: 0xaf3029, green: 0x66800b, blue: 0x205ea6, magenta: 0xa02f6f, cyan: 0x24837b,
        yellow: 0xad8301, orange: 0xbc5215, purple: 0x5e409d, dir: 0x24837b,
    },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn set(ix: usize) {
    CURRENT.store(ix.min(THEMES.len() - 1), Ordering::Relaxed);
}

pub fn index() -> usize {
    CURRENT.load(Ordering::Relaxed)
}

pub fn index_of(slug: &str) -> Option<usize> {
    THEMES.iter().position(|t| t.slug == slug)
}

pub fn cur() -> &'static Palette {
    &THEMES[index()]
}

macro_rules! getters {
    ($($f:ident),*) => { $(pub fn $f() -> Rgba { rgb(cur().$f) })* };
}
getters!(bg, chrome, hover, trail, line, popup, txt, txt2, dim, faint);

pub fn danger() -> Rgba {
    rgb(cur().red)
}

impl Palette {
    /// A few colours that identify the theme, for the picker.
    pub fn swatches(&self) -> [Rgba; 5] {
        [rgb(self.bg), rgb(self.acc), rgb(self.green), rgb(self.blue), rgb(self.magenta)]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Accent {
    /// Whatever the current theme uses.
    Theme,
    Orange,
    Blue,
    Green,
    Violet,
    Pink,
    Yellow,
    Mono,
}

impl Accent {
    const ALL: [Accent; 8] = [
        Accent::Theme,
        Accent::Orange,
        Accent::Blue,
        Accent::Green,
        Accent::Violet,
        Accent::Pink,
        Accent::Yellow,
        Accent::Mono,
    ];

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|a| *a == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            Accent::Theme => "theme",
            Accent::Orange => "orange",
            Accent::Blue => "blue",
            Accent::Green => "green",
            Accent::Violet => "violet",
            Accent::Pink => "pink",
            Accent::Yellow => "yellow",
            Accent::Mono => "mono",
        }
    }

    /// (accent, text drawn on the accent)
    pub fn colors(self) -> (Rgba, Rgba) {
        let p = cur();
        let (a, on) = match self {
            Accent::Theme => (p.acc, p.on_acc),
            Accent::Orange => (0xff5a1f, 0x0f0f0f),
            Accent::Blue => (0x3b82f6, 0xffffff),
            Accent::Green => (0x22c55e, 0x0f0f0f),
            Accent::Violet => (0x8b5cf6, 0xffffff),
            Accent::Pink => (0xec4899, 0xffffff),
            Accent::Yellow => (0xfacc15, 0x0f0f0f),
            Accent::Mono => (p.txt, p.bg),
        };
        (rgb(a), rgb(on))
    }
}

/// Name colour by file type.
pub fn entry_color(e: &Entry) -> Rgba {
    let p = cur();
    let c = if e.is_dir {
        p.dir
    } else if e.mode & 0o111 != 0 && e.kind == Kind::Other {
        p.green
    } else {
        match e.kind {
            Kind::Image => p.magenta,
            Kind::Video => p.purple,
            Kind::Audio => p.cyan,
            Kind::Document => p.blue,
            Kind::Code => p.green,
            Kind::Archive => p.orange,
            Kind::Folder | Kind::Other => {
                if e.hidden {
                    p.yellow
                } else {
                    p.txt
                }
            }
        }
    };
    rgb(c)
}

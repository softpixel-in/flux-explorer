//! macOS: ~/.Trash, /Volumes, diskutil, Terminal.app, AppleScript clipboard.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

pub use super::unix::*;
use super::run;
use crate::fs::{Drive, home};

/// The system tar on macOS is bsdtar (libarchive).
pub const TAR: &str = "tar";

pub fn config_dir() -> PathBuf {
    home().join("Library/Application Support/flux")
}

pub fn user_dirs() -> HashMap<&'static str, PathBuf> {
    let home = home();
    [
        ("desktop", "Desktop"),
        ("documents", "Documents"),
        ("downloads", "Downloads"),
        ("pictures", "Pictures"),
        ("music", "Music"),
        ("videos", "Movies"),
    ]
    .into_iter()
    .map(|(k, d)| (k, home.join(d)))
    .filter(|(_, p)| p.is_dir())
    .collect()
}

// ------------------------------------------------------------------ trash

pub const TRASH_BROWSABLE: bool = true;

pub fn trash_dir() -> PathBuf {
    home().join(".Trash")
}

pub fn open_trash() -> Result<(), String> {
    Ok(())
}

pub fn forget_trashed(_p: &Path) {}

pub fn empty_trash() -> Result<usize, String> {
    let n = fs::read_dir(trash_dir()).map(|rd| rd.count()).unwrap_or(0);
    // Finder owns the trash (and its permissions); ask it.
    run(std::process::Command::new("osascript").args(["-e", "tell application \"Finder\" to empty trash"]))?;
    Ok(n)
}

// ------------------------------------------------------------------ terminal

pub fn open_terminal(dir: &Path) -> Result<(), String> {
    let app = std::env::var("FLUX_TERMINAL").unwrap_or_else(|_| "Terminal".into());
    std::process::Command::new("open").args(["-a", &app]).arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ drives

pub fn drive_signature() -> String {
    let mut names: Vec<String> =
        fs::read_dir("/Volumes").map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names.join(",")
}

/// The startup disk, then everything mounted under /Volumes (USB sticks, disk images, network).
pub fn drives() -> Vec<Drive> {
    let mut out = vec![];
    let root = PathBuf::from("/");
    out.push(Drive {
        dev: "/".into(),
        disk: "/".into(),
        name: "Macintosh HD".into(),
        free: disk_usage(&root).map(|(_, f)| f),
        size: disk_usage(&root).map(|(t, _)| t).unwrap_or(0),
        mount: Some(root),
        removable: false,
    });
    let Ok(rd) = fs::read_dir("/Volumes") else { return out };
    for e in rd.flatten() {
        let path = e.path();
        // The startup disk appears here as a symlink to /.
        if fs::read_link(&path).is_ok_and(|t| t == Path::new("/")) {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let usage = disk_usage(&path);
        let dev = path.to_string_lossy().into_owned();
        out.push(Drive {
            disk: dev.clone(),
            dev,
            name,
            free: usage.map(|(_, f)| f),
            size: usage.map(|(t, _)| t).unwrap_or(0),
            mount: Some(path),
            removable: true,
        });
    }
    out
}

pub fn mount(_dev: &str) -> Result<PathBuf, String> {
    Err("macOS mounts drives automatically".into())
}

pub fn unmount(dev: &str) -> Result<(), String> {
    run(std::process::Command::new("diskutil").args(["unmount", dev])).map(|_| ())
}

pub fn eject(dev: &str, _disk: &str, _mounted: bool) -> Result<(), String> {
    run(std::process::Command::new("diskutil").args(["eject", dev])).map(|_| ())
}

// ------------------------------------------------------------------ share

/// Copy the files themselves to the clipboard (paste into Mail, Messages, a browser…).
pub fn share_to_clipboard(paths: &[PathBuf]) -> Result<(), String> {
    let files: Vec<String> =
        paths.iter().map(|p| format!("POSIX file \"{}\"", p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\""))).collect();
    let script = format!("set the clipboard to {{{}}}", files.join(", "));
    run(std::process::Command::new("osascript").args(["-e", &script])).map(|_| ())
}

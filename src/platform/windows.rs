//! Windows: drive letters, Recycle Bin, Windows Terminal, PowerShell clipboard.

use std::{
    collections::HashMap,
    fs, io,
    os::windows::{ffi::OsStrExt, fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
};

use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};

use super::run;
use crate::fs::{Drive, home};

/// Windows 10+ ships libarchive's bsdtar as tar.exe (zip included).
pub const TAR: &str = "tar";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_CDROM: u32 = 5;
const ERROR_NOT_SAME_DEVICE: i32 = 17;

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

/// A console program without flashing a console window.
pub fn command(program: &str) -> std::process::Command {
    let mut c = std::process::Command::new(program);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

pub fn root() -> PathBuf {
    PathBuf::from(std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\")
}

pub fn disk_usage(path: &Path) -> Option<(u64, u64)> {
    let w = wide(path.as_os_str());
    let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
    let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut total, &mut free) };
    (ok != 0).then_some((total, avail))
}

/// Owners are ACLs on Windows; not worth showing.
pub fn owner_name(_path: &Path) -> String {
    String::new()
}

/// Unix-style bits synthesised from attributes, so the UI can treat all systems alike.
pub fn mode(meta: &fs::Metadata, path: &Path) -> u32 {
    let ro = meta.file_attributes() & FILE_ATTRIBUTE_READONLY != 0;
    let exe = path
        .extension()
        .map(|e| matches!(e.to_string_lossy().to_lowercase().as_str(), "exe" | "bat" | "cmd" | "com" | "ps1" | "msi"))
        .unwrap_or(false);
    let base = if meta.is_dir() || exe { 0o755 } else { 0o644 };
    if ro { base & !0o222 } else { base }
}

pub fn is_hidden(name: &str, meta: &fs::Metadata) -> bool {
    name.starts_with('.') || meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
}

pub fn symlink(target: &Path, dst: &Path) -> io::Result<()> {
    if target.is_dir() { std::os::windows::fs::symlink_dir(target, dst) } else { std::os::windows::fs::symlink_file(target, dst) }
}

/// Same drive (letter or share), so a move is a rename.
pub fn same_device(a: &Path, b: &Path) -> bool {
    let root = |p: &Path| p.components().next().map(|c| c.as_os_str().to_ascii_lowercase());
    root(a).is_some() && root(a) == root(b)
}

pub fn is_cross_device(e: &io::Error) -> bool {
    e.raw_os_error() == Some(ERROR_NOT_SAME_DEVICE)
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home().join("AppData/Roaming")).join("flux")
}

pub fn user_dirs() -> HashMap<&'static str, PathBuf> {
    let home = home();
    [
        ("desktop", "Desktop"),
        ("documents", "Documents"),
        ("downloads", "Downloads"),
        ("pictures", "Pictures"),
        ("music", "Music"),
        ("videos", "Videos"),
    ]
    .into_iter()
    .map(|(k, d)| (k, home.join(d)))
    .filter(|(_, p)| p.is_dir())
    .collect()
}

// ------------------------------------------------------------------ trash

/// The Recycle Bin is a shell folder, not a directory Flux can list.
pub const TRASH_BROWSABLE: bool = false;

pub fn trash_dir() -> PathBuf {
    PathBuf::from("shell:RecycleBinFolder")
}

pub fn open_trash() -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg("shell:RecycleBinFolder").spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn forget_trashed(_p: &Path) {}

pub fn empty_trash() -> Result<usize, String> {
    run(command("powershell").args(["-NoProfile", "-Command", "Clear-RecycleBin -Force -ErrorAction SilentlyContinue"]))?;
    Ok(0)
}

// ------------------------------------------------------------------ terminal

pub fn open_terminal(dir: &Path) -> Result<(), String> {
    // Windows Terminal if present, else a classic console.
    if std::process::Command::new("wt.exe").arg("-d").arg(dir).spawn().is_ok() {
        return Ok(());
    }
    std::process::Command::new("cmd").args(["/c", "start", "cmd", "/K"]).current_dir(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ drives

pub fn drive_signature() -> String {
    format!("{:x}", unsafe { GetLogicalDrives() })
}

pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    let mut out = vec![];
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = format!("{letter}:\\");
        let w = wide(std::ffi::OsStr::new(&root));
        let kind = unsafe { GetDriveTypeW(w.as_ptr()) };
        let mut label = [0u16; 261];
        let has_label =
            unsafe { GetVolumeInformationW(w.as_ptr(), label.as_mut_ptr(), label.len() as u32, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0) } != 0;
        // An empty card reader / DVD drive has no volume: skip it.
        if !has_label && (kind == DRIVE_REMOVABLE || kind == DRIVE_CDROM) {
            continue;
        }
        let label = String::from_utf16_lossy(&label[..label.iter().position(|&c| c == 0).unwrap_or(0)]);
        let usage = disk_usage(Path::new(&root));
        let name = if label.is_empty() { format!("Local Disk ({letter}:)") } else { format!("{label} ({letter}:)") };
        out.push(Drive {
            dev: format!("{letter}:"),
            disk: format!("{letter}:"),
            name,
            mount: Some(PathBuf::from(&root)),
            size: usage.map(|(t, _)| t).unwrap_or(0),
            free: usage.map(|(_, f)| f),
            removable: kind == DRIVE_REMOVABLE,
        });
    }
    out
}

pub fn mount(_dev: &str) -> Result<PathBuf, String> {
    Err("Windows mounts drives automatically".into())
}

/// "Safely remove" through the shell, like Explorer's Eject.
fn shell_eject(dev: &str) -> Result<(), String> {
    let script = format!("(New-Object -ComObject Shell.Application).Namespace(17).ParseName('{dev}').InvokeVerb('Eject')");
    run(command("powershell").args(["-NoProfile", "-Command", &script])).map(|_| ())
}

pub fn unmount(dev: &str) -> Result<(), String> {
    shell_eject(dev)
}

pub fn eject(dev: &str, _disk: &str, _mounted: bool) -> Result<(), String> {
    shell_eject(dev)
}

// ------------------------------------------------------------------ share

/// Copy the files to the clipboard as a file drop list (paste into Explorer, mail, chat, browsers).
pub fn share_to_clipboard(paths: &[PathBuf]) -> Result<(), String> {
    let list: Vec<String> = paths.iter().map(|p| format!("'{}'", p.to_string_lossy().replace('\'', "''"))).collect();
    let script = format!("Set-Clipboard -LiteralPath {}", list.join(","));
    run(command("powershell").args(["-NoProfile", "-Command", &script])).map(|_| ())
}

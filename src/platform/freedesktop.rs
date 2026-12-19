//! Linux and the BSDs: XDG folders, freedesktop trash, udisks drives, Wayland clipboard.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

pub use super::unix::*;
use super::run;
use crate::fs::{Drive, home, human_size};

/// libarchive's tar: reads and writes zip, 7z, tar.* and more.
pub const TAR: &str = "bsdtar";

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("flux")
}

/// XDG user directories from ~/.config/user-dirs.dirs, with English fallbacks.
pub fn user_dirs() -> HashMap<&'static str, PathBuf> {
    let home = home();
    let mut map: HashMap<&'static str, PathBuf> = HashMap::new();
    let keys = [
        ("XDG_DESKTOP_DIR", "desktop", "Desktop"),
        ("XDG_DOCUMENTS_DIR", "documents", "Documents"),
        ("XDG_DOWNLOAD_DIR", "downloads", "Downloads"),
        ("XDG_PICTURES_DIR", "pictures", "Pictures"),
        ("XDG_MUSIC_DIR", "music", "Music"),
        ("XDG_VIDEOS_DIR", "videos", "Videos"),
    ];
    let cfg = fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    for (var, key, fallback) in keys {
        let from_cfg = cfg.lines().find_map(|l| {
            let v = l.trim().strip_prefix(var)?.strip_prefix('=')?;
            let v = v.trim_matches('"').replace("$HOME", &home.to_string_lossy());
            Some(PathBuf::from(v))
        });
        let p = from_cfg.unwrap_or_else(|| home.join(fallback));
        if p.is_dir() && p != home {
            map.insert(key, p);
        }
    }
    map
}

// ------------------------------------------------------------------ trash

pub const TRASH_BROWSABLE: bool = true;

pub fn trash_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("Trash/files")
}

pub fn open_trash() -> Result<(), String> {
    Ok(())
}

/// After deleting something inside the trash, drop its .trashinfo record.
pub fn forget_trashed(p: &Path) {
    let files = trash_dir();
    if p.parent() != Some(files.as_path()) {
        return;
    }
    if let (Some(info), Some(name)) = (files.parent().map(|t| t.join("info")), p.file_name()) {
        let mut f = name.to_os_string();
        f.push(".trashinfo");
        let _ = fs::remove_file(info.join(f));
    }
}

pub fn empty_trash() -> Result<usize, String> {
    let files = trash_dir();
    let items: Vec<PathBuf> = fs::read_dir(&files).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    let n = crate::fs::delete_forever(&items)?;
    if let Some(info) = files.parent().map(|t| t.join("info")) {
        if let Ok(rd) = fs::read_dir(info) {
            for e in rd.flatten() {
                let _ = fs::remove_file(e.path());
            }
        }
    }
    Ok(n)
}

// ------------------------------------------------------------------ terminal

pub fn open_terminal(dir: &Path) -> Result<(), String> {
    let candidates = std::env::var("TERMINAL").ok().into_iter().chain(
        ["kitty", "foot", "alacritty", "wezterm", "ghostty", "konsole", "gnome-terminal", "xterm"].into_iter().map(String::from),
    );
    for term in candidates {
        let found = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(&term).is_file())).unwrap_or(false);
        if !found {
            continue;
        }
        return std::process::Command::new("setsid")
            .arg("-f")
            .arg(&term)
            .current_dir(dir)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string());
    }
    Err("no terminal found (set $TERMINAL)".into())
}

// ------------------------------------------------------------------ drives

/// Cheap fingerprint of block devices + mounts, polled to notice plug / unplug.
pub fn drive_signature() -> String {
    let mut s = fs::read_to_string("/proc/mounts").unwrap_or_default();
    if let Ok(rd) = fs::read_dir("/sys/class/block") {
        let mut names: Vec<String> = rd.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        s.push_str(&names.join(","));
    }
    s
}

pub fn drives() -> Vec<Drive> {
    use gpui::private::serde_json::Value;
    let Ok(out) = run(std::process::Command::new("lsblk").args(["-J", "-b", "-o", "NAME,PATH,LABEL,SIZE,MOUNTPOINTS,RM,HOTPLUG,TYPE,FSTYPE,MODEL"]))
    else {
        return vec![];
    };
    let Ok(json) = gpui::private::serde_json::from_str::<Value>(&out) else { return vec![] };
    let mut out = vec![];
    fn walk(v: &Value, disk: &str, disk_model: &str, disk_removable: bool, out: &mut Vec<Drive>) {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let b = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
        let typ = s("type");
        let path = s("path");
        let (disk, model, removable) = if typ == "disk" {
            (path.clone(), s("model").trim().to_string(), b("rm") || b("hotplug"))
        } else {
            (disk.to_string(), disk_model.to_string(), disk_removable || b("rm") || b("hotplug"))
        };
        let fstype = s("fstype");
        let skip_type = typ == "loop" || s("name").starts_with("zram") || typ == "rom";
        if !skip_type && !fstype.is_empty() && fstype != "swap" && !fstype.ends_with("_member") && fstype != "crypto_LUKS" {
            let mounts: Vec<String> = v
                .get("mountpoints")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
                .unwrap_or_default();
            let best = ["/", "/home"]
                .iter()
                .find(|m| mounts.iter().any(|x| x == *m))
                .map(|m| m.to_string())
                .or_else(|| mounts.iter().find(|m| m.starts_with("/run/media/") || m.starts_with("/media/") || m.starts_with("/mnt/")).cloned());
            let is_boot = mounts.iter().any(|m| m.starts_with("/boot") || m == "/efi");
            let keep = match &best {
                Some(_) => true,
                None => removable && !is_boot && mounts.is_empty(),
            };
            if keep {
                let label = s("label");
                let size = v.get("size").and_then(Value::as_u64).unwrap_or(0);
                let name = match best.as_deref() {
                    Some("/") => "System".to_string(),
                    Some("/home") => "Home partition".to_string(),
                    _ if !label.is_empty() => label,
                    _ if !model.is_empty() => model.clone(),
                    _ => format!("{} drive", human_size(size)),
                };
                let mount = best.map(PathBuf::from);
                let free = mount.as_deref().and_then(disk_usage).map(|(_, f)| f);
                out.push(Drive { dev: path.clone(), disk: disk.clone(), name, mount, size, removable, free });
            }
        }
        if let Some(children) = v.get("children").and_then(Value::as_array) {
            for c in children {
                walk(c, &disk, &model, removable, out);
            }
        }
    }
    for d in json.get("blockdevices").and_then(Value::as_array).into_iter().flatten() {
        walk(d, "", "", false, &mut out);
    }
    out
}

/// Mount via udisks (no root needed for removable media). Returns the mount point.
pub fn mount(dev: &str) -> Result<PathBuf, String> {
    let out = run(std::process::Command::new("udisksctl").args(["mount", "--no-user-interaction", "-b", dev]))?;
    // "Mounted /dev/sdb1 at /run/media/user/LABEL"
    out.split(" at ").nth(1).map(|p| PathBuf::from(p.trim().trim_end_matches('.'))).ok_or_else(|| out.trim().to_string())
}

pub fn unmount(dev: &str) -> Result<(), String> {
    run(std::process::Command::new("udisksctl").args(["unmount", "--no-user-interaction", "-b", dev])).map(|_| ())
}

pub fn eject(dev: &str, disk: &str, mounted: bool) -> Result<(), String> {
    if mounted {
        unmount(dev)?;
    }
    run(std::process::Command::new("udisksctl").args(["power-off", "--no-user-interaction", "-b", disk])).map(|_| ())
}

// ------------------------------------------------------------------ share

/// Put the files on the clipboard as `text/uri-list`, which browsers, chat apps
/// and mail clients accept as attachments on ctrl+v. Wayland, with an X11 fallback.
pub fn share_to_clipboard(paths: &[PathBuf]) -> Result<(), String> {
    use std::io::Write;
    let list: String = paths.iter().map(|p| super::file_uri(p) + "\r\n").collect();
    let tools: [(&str, &[&str]); 2] =
        [("wl-copy", &["--type", "text/uri-list"]), ("xclip", &["-selection", "clipboard", "-t", "text/uri-list"])];
    for (tool, args) in tools {
        let Ok(mut child) = std::process::Command::new(tool)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        else {
            continue;
        };
        child.stdin.take().unwrap().write_all(list.as_bytes()).map_err(|e| e.to_string())?;
        child.wait().map_err(|e| e.to_string())?;
        return Ok(());
    }
    Err("share needs wl-copy (wl-clipboard) or xclip".into())
}

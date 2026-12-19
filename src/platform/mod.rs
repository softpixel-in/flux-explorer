//! Everything that differs between operating systems lives here; the rest of
//! Flux calls these functions and stays the same everywhere.
//!
//! Each OS module provides the same set of items:
//!   disk_usage, owner_name, mode, is_hidden, symlink, is_cross_device, same_device,
//!   command, TAR, open_terminal, user_dirs, config_dir, root,
//!   trash_dir, TRASH_BROWSABLE, open_trash, forget_trashed, empty_trash,
//!   drive_signature, drives, mount, unmount, eject, share_to_clipboard

#[cfg(unix)]
mod unix;

#[cfg(all(unix, not(target_os = "macos")))]
mod freedesktop;
#[cfg(all(unix, not(target_os = "macos")))]
pub use freedesktop::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

/// `file://` URI for a path (percent-encoded).
#[allow(dead_code)]
pub fn file_uri(p: &std::path::Path) -> String {
    let mut s = String::from("file://");
    for b in p.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => s.push(b as char),
            _ => s.push_str(&format!("%{b:02X}")),
        }
    }
    s
}

/// Run a command and return stdout, or the last line of stderr as the error.
pub fn run(cmd: &mut std::process::Command) -> Result<String, String> {
    let out = cmd
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("{}: {e}", cmd.get_program().to_string_lossy()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().last().unwrap_or("failed").trim().to_string())
    }
}

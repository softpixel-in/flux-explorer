use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::platform;
// OS-specific pieces, re-exported so callers keep using `fs::…`.
pub use crate::platform::{
    disk_usage, drive_signature, drives, eject, mount, open_terminal, owner_name, share_to_clipboard, trash_dir, unmount,
    user_dirs,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Folder,
    Image,
    Video,
    Audio,
    Document,
    Code,
    Archive,
    Other,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Folder => "Folder",
            Kind::Image => "Image",
            Kind::Video => "Video",
            Kind::Audio => "Audio",
            Kind::Document => "Document",
            Kind::Code => "Code",
            Kind::Archive => "Archive",
            Kind::Other => "File",
        }
    }

    fn from_ext(ext: &str) -> Kind {
        match ext {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "tiff" | "avif"
            | "heic" | "psd" | "xcf" | "kra" => Kind::Image,
            "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "flv" | "wmv" => Kind::Video,
            "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" => Kind::Audio,
            "pdf" | "doc" | "docx" | "odt" | "txt" | "md" | "rtf" | "epub" | "xls" | "xlsx"
            | "ods" | "ppt" | "pptx" | "odp" | "csv" => Kind::Document,
            "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "h" | "cpp" | "hpp" | "go"
            | "java" | "kt" | "swift" | "rb" | "lua" | "sh" | "zsh" | "fish" | "toml" | "json"
            | "yaml" | "yml" | "html" | "css" | "scss" | "xml" | "sql" | "nix" | "conf"
            | "ini" | "lock" | "zig" | "dart" | "vue" | "svelte" => Kind::Code,
            "zip" | "tar" | "gz" | "xz" | "bz2" | "zst" | "7z" | "rar" | "deb" | "rpm" | "iso"
            | "appimage" | "apk" | "jar" | "tgz" => Kind::Archive,
            _ => Kind::Other,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub hidden: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub mode: u32,
    /// Number of direct children, folders only.
    pub children: Option<usize>,
}

impl Entry {
    pub fn ext(&self) -> String {
        self.path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    }

}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Modified,
    Size,
    Kind,
}

impl SortKey {
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Name => "Name",
            SortKey::Modified => "Modified",
            SortKey::Size => "Size",
            SortKey::Kind => "Kind",
        }
    }

    pub fn next(self) -> SortKey {
        match self {
            SortKey::Name => SortKey::Modified,
            SortKey::Modified => SortKey::Size,
            SortKey::Size => SortKey::Kind,
            SortKey::Kind => SortKey::Name,
        }
    }
}

pub fn read_dir(path: &Path, count_children: bool) -> std::io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for item in fs::read_dir(path)? {
        let Ok(item) = item else { continue };
        let path = item.path();
        let name = item.file_name().to_string_lossy().into_owned();
        let Ok(lmeta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let is_symlink = lmeta.file_type().is_symlink();
        // Follow symlinks for type/size, fall back to the link itself if broken.
        let meta = if is_symlink {
            fs::metadata(&path).unwrap_or(lmeta)
        } else {
            lmeta
        };
        let is_dir = meta.is_dir();
        let kind = if is_dir {
            Kind::Folder
        } else {
            Kind::from_ext(
                &path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default(),
            )
        };
        let children = if is_dir && count_children {
            fs::read_dir(&path).ok().map(|d| d.count())
        } else {
            None
        };
        let mode = platform::mode(&meta, &path);
        out.push(Entry {
            hidden: platform::is_hidden(&name, &meta),
            name,
            path,
            kind,
            is_dir,
            is_symlink,
            size: if is_dir { 0 } else { meta.len() },
            modified: meta.modified().ok(),
            mode,
            children,
        });
    }
    Ok(out)
}

pub fn sort(entries: &mut [Entry], key: SortKey, descending: bool, folders_first: bool) {
    entries.sort_by(|a, b| {
        if folders_first && a.is_dir != b.is_dir {
            return b.is_dir.cmp(&a.is_dir);
        }
        let ord = match key {
            SortKey::Name => natural_cmp(&a.name, &b.name),
            SortKey::Modified => b.modified.cmp(&a.modified),
            SortKey::Size => b.size.cmp(&a.size).then(b.children.cmp(&a.children)),
            SortKey::Kind => a
                .kind
                .label()
                .cmp(b.kind.label())
                .then(a.ext().cmp(&b.ext()))
                .then_with(|| natural_cmp(&a.name, &b.name)),
        };
        if descending { ord.reverse() } else { ord }
    });
}

/// Case-insensitive compare that orders "file2" before "file10" and ignores a leading dot.
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let a = a.trim_start_matches('.').to_lowercase();
    let b = b.trim_start_matches('.').to_lowercase();
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().copied().filter(|c| c.is_ascii_digit()) {
                    na.push(c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().copied().filter(|c| c.is_ascii_digit()) {
                    nb.push(c);
                    bi.next();
                }
                let ord = na
                    .trim_start_matches('0')
                    .len()
                    .cmp(&nb.trim_start_matches('0').len())
                    .then_with(|| na.trim_start_matches('0').cmp(nb.trim_start_matches('0')));
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                ai.next();
                bi.next();
            }
        }
    }
}

pub fn human_size(bytes: u64) -> String {
    let (v, u) = split_size(bytes);
    format!("{v} {u}")
}

/// Splits a byte count into a display number and unit, e.g. ("2.41", "MB").
pub fn split_size(bytes: u64) -> (String, &'static str) {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return (bytes.to_string(), "B");
    }
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    let s = if v >= 100.0 {
        format!("{v:.0}")
    } else if v >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    };
    (s, UNITS[i])
}

pub fn full_time(t: Option<SystemTime>) -> String {
    let Some(t) = t else { return "—".into() };
    let dt: chrono::DateTime<chrono::Local> = t.into();
    dt.format("%b %-d, %Y · %H:%M").to_string()
}

pub fn mode_string(mode: u32, is_dir: bool) -> String {
    let mut s = String::with_capacity(10);
    s.push(if is_dir { 'd' } else { '-' });
    for shift in [6, 3, 0] {
        let bits = (mode >> shift) & 0o7;
        s.push(if bits & 4 != 0 { 'r' } else { '-' });
        s.push(if bits & 2 != 0 { 'w' } else { '-' });
        s.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    s
}

pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(platform::root)
}

pub fn display_path(p: &Path) -> String {
    let home = home();
    match p.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}

/// Compact size for the right edge of a row: "4.4M", "220K", "412B".
pub fn short_size(bytes: u64) -> String {
    const U: [&str; 6] = ["B", "K", "M", "G", "T", "P"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes}B")
    } else if v < 10.0 {
        format!("{v:.1}{}", U[i])
    } else {
        format!("{v:.0}{}", U[i])
    }
}

pub fn mime_label(e: &Entry) -> String {
    let ext = e.ext();
    let m = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "json" => "application/json",
        "html" => "text/html",
        "md" => "text/markdown",
        "txt" | "log" => "text/plain",
        "sh" => "text/x-shellscript",
        "rs" => "text/rust",
        _ if e.is_dir => "inode/directory",
        _ => "",
    };
    if m.is_empty() { e.kind.label().to_lowercase() } else { m.to_string() }
}

pub fn is_image(e: &Entry) -> bool {
    matches!(e.ext().as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg")
}

pub fn image_dims(path: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(path).ok()
}

/// First lines of a text file, or None if it looks binary.
pub fn text_head(path: &Path, max_lines: usize) -> Option<Vec<String>> {
    use std::io::Read;
    let mut buf = vec![0u8; 32 * 1024];
    let n = fs::File::open(path).ok()?.read(&mut buf).ok()?;
    buf.truncate(n);
    if buf.contains(&0) {
        return None;
    }
    let text = String::from_utf8_lossy(&buf);
    let replaced = text.chars().filter(|c| *c == '\u{fffd}').count();
    if replaced > n / 20 + 1 {
        return None;
    }
    Some(text.lines().take(max_lines).map(|l| l.replace('\t', "    ")).collect())
}

/// `dir/name`, or `dir/name (2)` etc. if that already exists.
pub fn unique_dest(dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let first = dir.join(name);
    if fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|c| fs::symlink_metadata(c).is_err())
        .unwrap()
}

pub fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    let ft = meta.file_type();
    if ft.is_symlink() {
        platform::symlink(&fs::read_link(src)?, dst)
    } else if ft.is_dir() {
        if dst.starts_with(src) {
            return Err(io::Error::other("can't copy a folder into itself"));
        }
        fs::create_dir(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy_recursive(&e.path(), &dst.join(e.file_name()))?;
        }
        fs::set_permissions(dst, meta.permissions())
    } else {
        fs::copy(src, dst).map(|_| ())
    }
}

pub fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    if dst.starts_with(src) {
        return Err(io::Error::other("can't move a folder into itself"));
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        // Different filesystem / drive: fall back to copy + delete.
        Err(e) if platform::is_cross_device(&e) => {
            copy_recursive(src, dst)?;
            if fs::symlink_metadata(src)?.is_dir() {
                fs::remove_dir_all(src)
            } else {
                fs::remove_file(src)
            }
        }
        Err(e) => Err(e),
    }
}

// ------------------------------------------------------------------ archives

const ARCHIVE_SUFFIXES: [&str; 14] = [
    ".tar.gz", ".tar.xz", ".tar.zst", ".tar.bz2", ".tgz", ".txz", ".tar", ".zip", ".7z", ".rar",
    ".iso", ".gz", ".xz", ".zst",
];

pub fn is_archive(e: &Entry) -> bool {
    !e.is_dir && archive_suffix(&e.name).is_some()
}

fn archive_suffix(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    ARCHIVE_SUFFIXES.into_iter().find(|s| lower.ends_with(s) && lower.len() > s.len())
}

/// Extract next to the archive. A single top-level item lands directly in `dir`;
/// anything else goes into a folder named after the archive. Returns what to select.
pub fn extract(src: &Path, dir: &Path) -> Result<PathBuf, String> {
    let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = match archive_suffix(&name) {
        Some(s) => name[..name.len() - s.len()].to_string(),
        None => name.clone(),
    };
    // Hidden staging folder, so it doesn't take the name the result should get.
    let staging = unique_dest(dir, std::ffi::OsStr::new(&format!(".flux-extract-{}", std::process::id())));
    fs::create_dir(&staging).map_err(|e| e.to_string())?;
    if let Err(e) = platform::run(platform::command(platform::TAR).arg("-xf").arg(src).arg("-C").arg(&staging)) {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("extract failed: {e}"));
    }
    let items: Vec<_> = fs::read_dir(&staging).map_err(|e| e.to_string())?.filter_map(Result::ok).collect();
    if items.len() == 1 {
        let only = items[0].path();
        let dest = unique_dest(dir, &items[0].file_name());
        if fs::rename(&only, &dest).is_ok() {
            let _ = fs::remove_dir(&staging);
            return Ok(dest);
        }
    }
    let dest = unique_dest(dir, std::ffi::OsStr::new(&stem));
    fs::rename(&staging, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Compress `srcs` (all inside `dir`) into `<name>.zip` / `.tar.gz` in `dir`.
pub fn compress(srcs: &[PathBuf], dir: &Path, ext: &str) -> Result<PathBuf, String> {
    let base = if srcs.len() == 1 {
        srcs[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or("Archive".into())
    } else {
        dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or("Archive".into())
    };
    let dest = unique_dest(dir, std::ffi::OsStr::new(&format!("{base}{ext}")));
    let mut cmd = platform::command(platform::TAR);
    cmd.arg("-a").arg("-cf").arg(&dest).arg("-C").arg(dir).arg("--");
    for s in srcs {
        if let Some(n) = s.file_name() {
            cmd.arg(n);
        }
    }
    platform::run(&mut cmd).map(|_| dest.clone()).map_err(|e| {
        let _ = fs::remove_file(&dest);
        format!("compress failed: {e}")
    })
}

// ------------------------------------------------------------------ drives

#[derive(Clone, Debug, PartialEq)]
pub struct Drive {
    pub dev: String,
    /// Whole disk, for power-off on eject.
    pub disk: String,
    pub name: String,
    pub mount: Option<PathBuf>,
    pub size: u64,
    pub removable: bool,
    pub free: Option<u64>,
}

fn remove_any(p: &Path) -> std::io::Result<()> {
    if p.symlink_metadata()?.is_dir() {
        std::fs::remove_dir_all(p)
    } else {
        std::fs::remove_file(p)
    }
}

/// Delete for good. Items inside the trash also lose their trash record.
pub fn delete_forever(paths: &[PathBuf]) -> Result<usize, String> {
    let mut n = 0;
    for p in paths {
        remove_any(p).map_err(|e| format!("{}: {e}", p.display()))?;
        platform::forget_trashed(p);
        n += 1;
    }
    Ok(n)
}

pub fn empty_trash() -> Result<usize, String> {
    platform::empty_trash()
}

// ---------------------------------------------------------------- file-type filters

/// A file-type filter from an app's Open / Save dialog ("Images", "PDF files"…).
#[derive(Clone, Debug)]
pub struct FileFilter {
    pub name: String,
    /// Lowercase glob patterns; `*` matches everything.
    pub globs: Vec<String>,
}

impl FileFilter {
    /// `name \x1f rule \x1e rule…`, each rule `g:<glob>` or `m:<mime type>`.
    pub fn encode(name: &str, rules: &[(u32, String)]) -> String {
        let rules: Vec<String> = rules.iter().map(|(kind, p)| format!("{}:{p}", if *kind == 1 { 'm' } else { 'g' })).collect();
        format!("{name}\x1f{}", rules.join("\x1e"))
    }

    pub fn decode(s: &str) -> Option<Self> {
        let (name, rules) = s.split_once('\x1f')?;
        let mut globs = vec![];
        for r in rules.split('\x1e').filter(|r| !r.is_empty()) {
            match r.split_once(':') {
                Some(("m", mime)) => globs.extend(globs_for_mime(mime)),
                Some((_, glob)) => globs.push(glob.to_lowercase()),
                None => {}
            }
        }
        // An unknown mime type shouldn't hide everything.
        if globs.is_empty() {
            globs.push("*".into());
        }
        globs.sort();
        globs.dedup();
        Some(Self { name: name.to_string(), globs })
    }

    pub fn matches_all(&self) -> bool {
        self.globs.iter().any(|g| g == "*" || g == "*.*")
    }

    pub fn matches(&self, file_name: &str) -> bool {
        let n = file_name.to_lowercase();
        self.globs.iter().any(|g| glob_match(g.as_bytes(), n.as_bytes()))
    }
}

/// (mime, lowercase glob) pairs from the shared MIME database.
fn mime_db() -> &'static [(String, String)] {
    static DB: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    DB.get_or_init(|| {
        let mut dirs = vec![home().join(".local/share")];
        let sys = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        dirs.extend(sys.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
        let mut v = vec![];
        for d in dirs {
            let Ok(text) = std::fs::read_to_string(d.join("mime/globs2")) else { continue };
            for line in text.lines().filter(|l| !l.starts_with('#')) {
                // weight:mime:glob[:flags]
                let mut parts = line.splitn(4, ':');
                let (_, Some(mime), Some(glob)) = (parts.next(), parts.next(), parts.next()) else { continue };
                v.push((mime.to_string(), glob.to_lowercase()));
            }
        }
        v
    })
}

fn globs_for_mime(mime: &str) -> Vec<String> {
    let mime = mime.trim().to_lowercase();
    if matches!(mime.as_str(), "*" | "*/*" | "application/octet-stream") {
        return vec!["*".into()];
    }
    let prefix = mime.strip_suffix("/*").map(|p| format!("{p}/"));
    let matches = |m: &str| match &prefix {
        Some(p) => m.starts_with(p.as_str()),
        None => m == mime,
    };
    let from_db: Vec<String> = mime_db().iter().filter(|(m, _)| matches(m)).map(|(_, g)| g.clone()).collect();
    if !from_db.is_empty() {
        return from_db;
    }
    // No (or a partial) shared-mime-info database, e.g. Windows / macOS: built-in table.
    BUILTIN_MIME
        .iter()
        .filter(|(m, _)| matches(m))
        .flat_map(|(_, exts)| exts.split(' ').map(|e| format!("*.{e}")))
        .collect()
}

/// Common types, for systems without the shared MIME database.
const BUILTIN_MIME: &[(&str, &str)] = &[
    ("image/png", "png"),
    ("image/jpeg", "jpg jpeg jpe jfif"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/bmp", "bmp"),
    ("image/svg+xml", "svg svgz"),
    ("image/tiff", "tif tiff"),
    ("image/heic", "heic heif"),
    ("image/avif", "avif"),
    ("image/x-icon", "ico"),
    ("video/mp4", "mp4 m4v"),
    ("video/x-matroska", "mkv"),
    ("video/webm", "webm"),
    ("video/quicktime", "mov"),
    ("video/x-msvideo", "avi"),
    ("audio/mpeg", "mp3"),
    ("audio/flac", "flac"),
    ("audio/ogg", "ogg oga opus"),
    ("audio/wav", "wav"),
    ("audio/aac", "aac m4a"),
    ("application/pdf", "pdf"),
    ("application/zip", "zip"),
    ("application/json", "json"),
    ("application/msword", "doc"),
    ("application/vnd.openxmlformats-officedocument.wordprocessingml.document", "docx"),
    ("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "xlsx"),
    ("application/vnd.openxmlformats-officedocument.presentationml.presentation", "pptx"),
    ("text/plain", "txt text log"),
    ("text/markdown", "md markdown"),
    ("text/html", "html htm"),
    ("text/csv", "csv"),
];

/// Shell-style glob: `*`, `?`, `[abc]`, `[a-z]`, `[!x]`.
pub fn glob_match(p: &[u8], s: &[u8]) -> bool {
    let (mut pi, mut si) = (0, 0);
    let (mut star_p, mut star_s) = (None, 0);
    while si < s.len() {
        if pi < p.len() {
            match p[pi] {
                b'*' => {
                    star_p = Some(pi);
                    star_s = si;
                    pi += 1;
                    continue;
                }
                b'?' => {
                    pi += 1;
                    si += 1;
                    continue;
                }
                b'[' => {
                    if let Some((ok, len)) = class_match(&p[pi..], s[si]) {
                        if ok {
                            pi += len;
                            si += 1;
                            continue;
                        }
                    } else if s[si] == b'[' {
                        pi += 1;
                        si += 1;
                        continue;
                    }
                }
                c if c == s[si] => {
                    pi += 1;
                    si += 1;
                    continue;
                }
                _ => {}
            }
        }
        match star_p {
            Some(sp) => {
                pi = sp + 1;
                star_s += 1;
                si = star_s;
            }
            None => return false,
        }
    }
    p[pi..].iter().all(|&c| c == b'*')
}

/// `[...]` at the start of `p`: (matched, pattern length), or None if unterminated.
fn class_match(p: &[u8], c: u8) -> Option<(bool, usize)> {
    let mut i = 1;
    let negate = matches!(p.get(1), Some(b'!' | b'^'));
    if negate {
        i += 1;
    }
    let mut hit = false;
    let mut first = true;
    while i < p.len() {
        if p[i] == b']' && !first {
            return Some((hit != negate, i + 1));
        }
        if i + 2 < p.len() && p[i + 1] == b'-' && p[i + 2] != b']' {
            hit |= (p[i]..=p[i + 2]).contains(&c);
            i += 3;
        } else {
            hit |= p[i] == c;
            i += 1;
        }
        first = false;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(glob_match(b"*.png", b"cat.png"));
        assert!(!glob_match(b"*.png", b"cat.png.txt"));
        assert!(glob_match(b"*.[pj]ng", b"a.jng"));
        assert!(glob_match(b"*.tar.*", b"x.tar.gz"));
        assert!(glob_match(b"read?e", b"readme"));
        assert!(glob_match(b"*", b"anything"));
        assert!(!glob_match(b"[!a]*", b"apple"));
    }

    #[test]
    fn builtin_mime_table() {
        let images: Vec<String> = BUILTIN_MIME.iter().filter(|(m, _)| m.starts_with("image/")).map(|(_, e)| e.to_string()).collect();
        assert!(images.iter().any(|e| e.contains("jpg")) && images.iter().any(|e| e.contains("webp")));
    }

    #[test]
    fn filters() {
        let f = FileFilter::decode(&FileFilter::encode("Images", &[(1, "image/*".into())])).unwrap();
        assert!(f.matches("Photo.JPG") && f.matches("a.webp") && !f.matches("a.pdf"));
        let f = FileFilter::decode(&FileFilter::encode("PDF", &[(0, "*.pdf".into()), (1, "application/pdf".into())])).unwrap();
        assert!(f.matches("doc.PDF") && !f.matches("doc.txt"));
        let f = FileFilter::decode(&FileFilter::encode("Weird", &[(1, "x-unknown/nope".into())])).unwrap();
        assert!(f.matches_all());
    }
}

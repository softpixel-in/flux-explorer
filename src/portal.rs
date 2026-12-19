//! xdg-desktop-portal FileChooser backend: apps' Open / Save dialogs open a
//! Flux picker window (`flux --pick`) and get back what was chosen.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

pub const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.flux";

const SUCCESS: u32 = 0;
const CANCELLED: u32 = 1;
const FAILED: u32 = 2;

type Options = HashMap<String, OwnedValue>;
type Reply = (u32, HashMap<String, OwnedValue>);

pub fn run() -> zbus::Result<()> {
    let _conn = zbus::blocking::connection::Builder::session()?
        .serve_at("/org/freedesktop/portal/desktop", FileChooser)?
        .name(BUS_NAME)?
        .build()?;
    loop {
        std::thread::park();
    }
}

struct FileChooser;

#[zbus::interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl FileChooser {
    async fn open_file(&self, _handle: OwnedObjectPath, _app_id: String, _parent_window: String, title: String, options: Options) -> Reply {
        let mut args = vec![];
        if flag(&options, "multiple") {
            args.push("--multiple".to_string());
        }
        if flag(&options, "directory") {
            args.push("--directory".to_string());
        }
        args.extend(filter_args(&options));
        let start = bytes_path(&options, "current_folder");
        reply(pick(title, args, start).await)
    }

    async fn save_file(&self, _handle: OwnedObjectPath, _app_id: String, _parent_window: String, title: String, options: Options) -> Reply {
        let current_file = bytes_path(&options, "current_file");
        let name = string(&options, "current_name")
            .or_else(|| current_file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "untitled".into());
        let start = bytes_path(&options, "current_folder").or_else(|| current_file.as_ref().and_then(|f| f.parent()).map(Path::to_path_buf));
        let mut args = vec!["--save".into(), name];
        args.extend(filter_args(&options));
        reply(pick(title, args, start).await)
    }

    /// Several files at once: pick a folder, the names are kept.
    async fn save_files(&self, _handle: OwnedObjectPath, _app_id: String, _parent_window: String, title: String, options: Options) -> Reply {
        let names: Vec<PathBuf> = match options.get("files").map(|v| &**v) {
            Some(Value::Array(a)) => a.iter().filter_map(value_bytes).map(PathBuf::from).collect(),
            _ => vec![],
        };
        let start = bytes_path(&options, "current_folder");
        match pick(title, vec!["--directory".into()], start).await {
            Ok(Some(dirs)) => match dirs.first() {
                Some(dir) => {
                    let out = names.iter().filter_map(|n| n.file_name()).map(|n| dir.join(n)).collect();
                    reply(Ok(Some(out)))
                }
                None => (CANCELLED, HashMap::new()),
            },
            other => reply(other),
        }
    }
}

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Run a picker window and wait for it. `Ok(None)` means cancelled.
async fn pick(title: String, mut args: Vec<String>, start: Option<PathBuf>) -> Result<Option<Vec<PathBuf>>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = std::env::temp_dir().join(format!("flux-pick-{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_file(&out);
    args.splice(0..0, ["--pick".to_string(), "--out".into(), out.display().to_string()]);
    if !title.is_empty() {
        args.extend(["--title".into(), title]);
    }
    if let Some(dir) = start.filter(|d| d.is_dir()) {
        args.push(dir.display().to_string());
    }
    let status = blocking::unblock(move || Command::new(exe).args(&args).status()).await.map_err(|e| e.to_string())?;
    let chosen = std::fs::read_to_string(&out).ok();
    let _ = std::fs::remove_file(&out);
    match chosen {
        Some(text) if status.success() => {
            let paths: Vec<PathBuf> = text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
            Ok(if paths.is_empty() { None } else { Some(paths) })
        }
        _ => Ok(None),
    }
}

fn reply(r: Result<Option<Vec<PathBuf>>, String>) -> Reply {
    match r {
        Ok(Some(paths)) => {
            let uris: Vec<String> = paths.iter().map(|p| crate::platform::file_uri(p)).collect();
            let mut results = HashMap::new();
            if let Ok(v) = OwnedValue::try_from(Value::from(uris)) {
                results.insert("uris".to_string(), v);
            }
            (SUCCESS, results)
        }
        Ok(None) => (CANCELLED, HashMap::new()),
        Err(e) => {
            eprintln!("flux portal: {e}");
            (FAILED, HashMap::new())
        }
    }
}

/// `filters: a(sa(us))` and `current_filter: (sa(us))` → `--filter …` / `--filter-current N`.
fn filter_args(o: &Options) -> Vec<String> {
    fn parse(v: &Value) -> Option<(String, Vec<(u32, String)>)> {
        let Value::Structure(st) = v else { return None };
        let [Value::Str(name), Value::Array(rules)] = st.fields() else { return None };
        let rules = rules
            .iter()
            .filter_map(|r| match r {
                Value::Structure(r) => match r.fields() {
                    [Value::U32(kind), Value::Str(pat)] => Some((*kind, pat.as_str().to_string())),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        Some((name.as_str().to_string(), rules))
    }
    let mut filters: Vec<(String, Vec<(u32, String)>)> = match o.get("filters").map(|v| &**v) {
        Some(Value::Array(a)) => a.iter().filter_map(parse).collect(),
        _ => vec![],
    };
    let current = o.get("current_filter").and_then(|v| parse(v));
    let mut current_ix = None;
    if let Some(cur) = current {
        current_ix = Some(match filters.iter().position(|f| f.0 == cur.0) {
            Some(i) => i,
            None => {
                filters.insert(0, cur);
                0
            }
        });
    }
    let mut args = vec![];
    for (name, rules) in &filters {
        args.push("--filter".to_string());
        args.push(crate::fs::FileFilter::encode(name, rules));
    }
    if let Some(i) = current_ix {
        args.extend(["--filter-current".to_string(), i.to_string()]);
    }
    args
}

fn flag(o: &Options, key: &str) -> bool {
    matches!(o.get(key).map(|v| &**v), Some(Value::Bool(true)))
}

fn string(o: &Options, key: &str) -> Option<String> {
    match o.get(key).map(|v| &**v) {
        Some(Value::Str(s)) => Some(s.as_str().to_string()).filter(|s| !s.is_empty()),
        _ => None,
    }
}

/// Paths arrive as NUL-terminated byte arrays (`ay`).
fn value_bytes(v: &Value) -> Option<String> {
    let v = match v {
        Value::Value(inner) => inner,
        v => v,
    };
    let Value::Array(a) = v else { return None };
    let mut bytes: Vec<u8> = a.iter().filter_map(|x| if let Value::U8(b) = x { Some(*b) } else { None }).collect();
    if let Some(nul) = bytes.iter().position(|&b| b == 0) {
        bytes.truncate(nul);
    }
    (!bytes.is_empty()).then(|| String::from_utf8_lossy(&bytes).into_owned())
}

fn bytes_path(o: &Options, key: &str) -> Option<PathBuf> {
    o.get(key).and_then(|v| value_bytes(v)).map(PathBuf::from)
}


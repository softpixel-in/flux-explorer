use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

use gpui::{Rgba, 
    ClipboardItem, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ObjectFit, ParentElement, Pixels, Point, Render, ScrollStrategy,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, UniformListScrollHandle, Window,
    App, AppContext, ExternalPaths, Modifiers, div, img, point, prelude::FluentBuilder, px, uniform_list,
};

use crate::{
    icon::IconMode,
    textfield::{FieldKey, TextField},
    config::Config,
    fs::{self, Drive, Entry, SortKey},
    theme::{self, Accent},
};

const ROW_H: f32 = 25.0;
const GRAND_W: f32 = 190.0;
const PARENT_W: f32 = 240.0;
const CUR_W: f32 = 300.0;
const SIDEBAR_W: f32 = 200.0;
const MENU_W: f32 = 250.0;
const MENU_ROW_H: f32 = 26.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Open,
    OpenTab,
    Terminal,
    Extract,
    Zip,
    TarGz,
    Copy,
    Cut,
    Share,
    Paste,
    Rename,
    CopyPath,
    Pin,
    Unpin,
    NewFolder,
    Trash,
    DeleteForever,
    EmptyTrash,
    ToggleHidden,
    Theme,
    Mount,
    Unmount,
    Eject,
}

struct MenuItem {
    label: String,
    key: &'static str,
    action: Action,
    danger: bool,
    sep: bool,
}

#[derive(Clone)]
enum MenuTarget {
    /// The selection / marks in the current column.
    Selection,
    /// The current folder itself (right-click on empty space).
    Here,
    Path(PathBuf),
    Drive(Drive),
}

struct Menu {
    items: Vec<MenuItem>,
    sel: usize,
    pos: Point<Pixels>,
    target: MenuTarget,
}

/// What to do once a background job finishes.
enum After {
    Nothing,
    Select(PathBuf),
    Cd(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Col {
    Grand,
    Parent,
    Cur,
    Preview,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InputKind {
    Filter,
    Rename,
    NewFolder,
    SaveName,
}

/// File-picker mode (`flux --pick`), used by the desktop portal for Open / Save dialogs.
pub struct PickOpts {
    pub title: String,
    pub multiple: bool,
    pub directory: bool,
    /// Save dialog: the suggested file name.
    pub save: Option<String>,
    /// Chosen paths are written here, one per line.
    pub out: PathBuf,
    /// File-type filters offered by the app; `filter` is the active one (None = all files).
    pub filters: Vec<fs::FileFilter>,
    pub filter: Option<usize>,
}

impl PickOpts {
    fn active_filter(&self) -> Option<&fs::FileFilter> {
        self.filter.and_then(|i| self.filters.get(i))
    }

    /// Filters, then "All files" unless one of them already shows everything.
    fn cycle_filter(&mut self) {
        let n = self.filters.len();
        if n == 0 {
            return;
        }
        let has_all = self.filters.iter().any(|f| f.matches_all());
        self.filter = match self.filter {
            Some(i) if i + 1 < n => Some(i + 1),
            Some(_) if !has_all => None,
            _ => Some(0),
        };
    }
}

struct Input {
    kind: InputKind,
    field: TextField,
}

impl Input {
    fn new(kind: InputKind, text: impl Into<String>) -> Self {
        let text = text.into();
        let field = match kind {
            // Names: select the stem so typing replaces it and keeps the extension.
            InputKind::Rename | InputKind::SaveName => TextField::file_name(&text),
            _ => TextField::new(text),
        };
        Self { kind, field }
    }

    fn text(&self) -> &str {
        &self.field.text
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Copy,
    Cut,
}

enum Preview {
    None,
    Dir(Vec<Entry>),
    Image(Option<(u32, u32)>),
    Text(Vec<String>),
    Info,
}

struct Tab {
    cwd: PathBuf,
    /// The shortcut guide (? / F1) instead of a folder.
    keys: bool,
}

/// A destructive action waiting for y.
/// Files being dragged inside Flux.
#[derive(Clone)]
struct DraggedFiles {
    paths: Vec<PathBuf>,
}

/// The little label that follows the pointer while dragging.
struct DragPreview {
    label: String,
    bg: Rgba,
    fg: Rgba,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.))
            .py(px(5.))
            .rounded(px(5.))
            .bg(self.bg)
            .text_color(self.fg)
            .font_family(theme::mono())
            .text_size(px(12.))
            .shadow_md()
            .child(self.label.clone())
    }
}

/// Where dropped files go.
#[derive(Clone)]
enum DropTarget {
    Dir(PathBuf),
    Trash,
}

/// A running copy or move, drawn as a progress bar in the status bar.
struct Transfer {
    progress: Arc<fs::Progress>,
    copy: bool,
    count: usize,
    started: Instant,
}

enum Confirm {
    Delete(Vec<PathBuf>),
    EmptyTrash,
}

pub struct Explorer {
    focus: FocusHandle,
    tabs: Vec<Tab>,
    active: usize,
    grand: Vec<Entry>,
    grand_hl: Option<usize>,
    parent: Vec<Entry>,
    parent_hl: Option<usize>,
    cur: Vec<Entry>,
    sel: usize,
    preview: Preview,
    read_error: Option<String>,
    /// Last selected child per folder, so going back lands where you were.
    cursor: HashMap<PathBuf, PathBuf>,
    marks: HashSet<PathBuf>,
    clipboard: Option<(Vec<PathBuf>, Op)>,
    filter: String,
    input: Option<Input>,
    pending_g: bool,
    help_scroll: gpui::ScrollHandle,
    confirm: Option<Confirm>,
    pick: Option<PickOpts>,
    icon: IconMode,
    /// Save dialog: Enter pressed once on an existing name.
    replace_armed: Option<PathBuf>,
    message: Option<(String, bool)>,
    busy: bool,
    transfer: Option<Transfer>,
    show_hidden: bool,
    sort: SortKey,
    descending: bool,
    accent: Accent,
    scroll_grand: UniformListScrollHandle,
    scroll_parent: UniformListScrollHandle,
    scroll_cur: UniformListScrollHandle,
    scroll_preview: UniformListScrollHandle,
    pins: Vec<PathBuf>,
    drives: Vec<Drive>,
    drive_sig: String,
    drives_scanned: bool,
    menu: Option<Menu>,
    picker: Option<Picker>,
    /// Keyboard focus in the sidebar: index into pins, trash, drives.
    side: Option<usize>,
}

/// Theme picker: moving the selection previews live, Esc restores the original.
struct Picker {
    sel: usize,
    original: usize,
    original_accent: Accent,
}

impl Explorer {
    pub fn new(start: PathBuf, pick: Option<PickOpts>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let cfg = Config::load();
        theme::set(cfg.theme);
        let mut this = Self {
            focus,
            tabs: vec![Tab { cwd: start, keys: false }],
            active: 0,
            grand: vec![],
            grand_hl: None,
            parent: vec![],
            parent_hl: None,
            cur: vec![],
            sel: 0,
            preview: Preview::None,
            read_error: None,
            cursor: HashMap::new(),
            marks: HashSet::new(),
            clipboard: None,
            filter: String::new(),
            input: None,
            pending_g: false,
            help_scroll: gpui::ScrollHandle::new(),
            confirm: None,
            pick,
            icon: cfg.icon,
            replace_armed: None,
            message: None,
            busy: false,
            transfer: None,
            show_hidden: cfg.show_hidden,
            sort: SortKey::Name,
            descending: false,
            accent: cfg.accent,
            scroll_grand: UniformListScrollHandle::new(),
            scroll_parent: UniformListScrollHandle::new(),
            scroll_cur: UniformListScrollHandle::new(),
            side: None,
            scroll_preview: UniformListScrollHandle::new(),
            pins: cfg.pins,
            drives: vec![],
            drive_sig: String::new(),
            drives_scanned: false,
            menu: None,
            picker: None,
        };
        this.load();
        this.apply_icon(cx);
        // Save dialogs start in the name field.
        if let Some(name) = this.pick.as_ref().and_then(|p| p.save.clone()) {
            this.input = Some(Input::new(InputKind::SaveName, name));
        }
        this.watch_drives(cx);
        this
    }

    fn cwd(&self) -> &Path {
        &self.tabs[self.active].cwd
    }

    fn selected(&self) -> Option<&Entry> {
        self.cur.get(self.sel)
    }

    fn save_config(&self) {
        Config { theme: theme::index(), accent: self.accent, show_hidden: self.show_hidden, icon: self.icon, pins: self.pins.clone() }
            .save();
    }

    fn remember(&mut self) {
        if let Some(p) = self.selected().map(|e| e.path.clone()) {
            let cwd = self.cwd().to_path_buf();
            self.cursor.insert(cwd, p);
        }
    }

    // ------------------------------------------------------------ loading

    fn listing(&self, dir: &Path, counts: bool) -> std::io::Result<Vec<Entry>> {
        let mut v = fs::read_dir(dir, counts)?;
        if !self.show_hidden {
            v.retain(|e| !e.hidden);
        }
        if let Some(f) = self.pick.as_ref().and_then(|p| p.active_filter()) {
            v.retain(|e| e.is_dir || f.matches(&e.name));
        }
        fs::sort(&mut v, self.sort, self.descending, true);
        Ok(v)
    }

    /// Re-read all columns for the active tab.
    fn load(&mut self) {
        let cwd = self.cwd().to_path_buf();
        match self.listing(&cwd, true) {
            Ok(mut v) => {
                if !self.filter.is_empty() {
                    let q = self.filter.to_lowercase();
                    v.retain(|e| e.name.to_lowercase().contains(&q));
                }
                self.cur = v;
                self.read_error = None;
            }
            Err(e) => {
                self.cur = vec![];
                self.read_error = Some(match e.kind() {
                    std::io::ErrorKind::PermissionDenied => "permission denied".into(),
                    std::io::ErrorKind::NotFound => "folder no longer exists".into(),
                    _ => e.to_string(),
                });
            }
        }

        let parent_dir = cwd.parent().map(Path::to_path_buf);
        (self.parent, self.parent_hl) = match &parent_dir {
            Some(p) => {
                let v = self.listing(p, false).unwrap_or_default();
                let hl = v.iter().position(|e| e.path == cwd);
                (v, hl)
            }
            None => (vec![], None),
        };
        (self.grand, self.grand_hl) = match parent_dir.as_deref().and_then(Path::parent) {
            Some(g) => {
                let v = self.listing(g, false).unwrap_or_default();
                let hl = v.iter().position(|e| Some(e.path.as_path()) == parent_dir.as_deref());
                (v, hl)
            }
            None => (vec![], None),
        };

        let remembered = self.cursor.get(&cwd).cloned();
        self.sel = remembered
            .and_then(|p| self.cur.iter().position(|e| e.path == p))
            .unwrap_or(0);
        self.refresh_preview();

        if let Some(i) = self.parent_hl {
            self.scroll_parent.scroll_to_item(i, ScrollStrategy::Center);
        }
        if let Some(i) = self.grand_hl {
            self.scroll_grand.scroll_to_item(i, ScrollStrategy::Center);
        }
        self.scroll_cur.scroll_to_item(self.sel, ScrollStrategy::Center);
    }

    fn refresh_preview(&mut self) {
        let Some(e) = self.selected().cloned() else {
            self.preview = Preview::None;
            return;
        };
        self.preview = if e.is_dir {
            Preview::Dir(self.listing(&e.path, false).unwrap_or_default())
        } else if fs::is_image(&e) {
            Preview::Image(fs::image_dims(&e.path))
        } else if e.size < 8 * 1024 * 1024 {
            fs::text_head(&e.path, 200).map(Preview::Text).unwrap_or(Preview::Info)
        } else {
            Preview::Info
        };
        self.scroll_preview.scroll_to_item(0, ScrollStrategy::Top);
    }

    // ------------------------------------------------------------ navigation

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.cur.is_empty() {
            return;
        }
        let ix = ix.min(self.cur.len() - 1);
        if ix != self.sel {
            self.sel = ix;
            self.remember();
            self.refresh_preview();
        }
        self.scroll_cur.scroll_to_item(ix, ScrollStrategy::Top);
        cx.notify();
    }

    fn move_by(&mut self, d: isize, cx: &mut Context<Self>) {
        if self.cur.is_empty() {
            return;
        }
        let ix = (self.sel as isize + d).clamp(0, self.cur.len() as isize - 1) as usize;
        self.select(ix, cx);
    }

    fn cd(&mut self, dir: PathBuf, select: Option<PathBuf>, cx: &mut Context<Self>) {
        // Windows' Recycle Bin can't be listed; hand it to Explorer.
        if !crate::platform::TRASH_BROWSABLE && dir == fs::trash_dir() {
            if let Err(e) = crate::platform::open_trash() {
                self.flash(e, true, cx);
            }
            return;
        }
        self.remember();
        if let Some(s) = select {
            self.cursor.insert(dir.clone(), s);
        }
        self.filter.clear();
        self.tabs[self.active].cwd = dir;
        self.load();
        cx.notify();
    }

    fn up(&mut self, cx: &mut Context<Self>) {
        let cwd = self.cwd().to_path_buf();
        if let Some(p) = cwd.parent() {
            self.cd(p.to_path_buf(), Some(cwd.clone()), cx);
        }
    }

    fn open(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.selected().cloned() else { return };
        if !e.is_dir && self.pick.as_ref().is_some_and(|p| p.save.is_none() && !p.directory) {
            return self.pick_enter(cx);
        }
        if e.is_dir {
            self.cd(e.path, None, cx);
        } else if let Err(err) = open::that_detached(&e.path) {
            self.flash(format!("can't open: {err}"), true, cx);
        }
    }

    fn goto(&mut self, key: &str, cx: &mut Context<Self>) {
        let dirs = fs::user_dirs();
        let target = match key {
            "h" => Some(fs::home()),
            "d" => dirs.get("downloads").cloned(),
            "D" => dirs.get("documents").cloned(),
            "p" => dirs.get("pictures").cloned(),
            "v" => dirs.get("videos").cloned(),
            "m" => dirs.get("music").cloned(),
            "c" => Some(fs::home().join(".config")),
            "t" => Some(fs::trash_dir()),
            "r" => Some(crate::platform::root()),
            "g" => {
                self.select(0, cx);
                return;
            }
            _ => None,
        };
        match target.filter(|p| p.is_dir()) {
            Some(p) => self.cd(p, None, cx),
            None => cx.notify(),
        }
    }

    fn switch_tab(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.tabs.len() && i != self.active {
            self.remember();
            self.active = i;
            self.filter.clear();
            self.load();
        }
        cx.notify();
    }

    fn new_tab(&mut self, cx: &mut Context<Self>) {
        if self.tabs.len() >= 9 {
            return;
        }
        let cwd = self.cwd().to_path_buf();
        self.tabs.push(Tab { cwd, keys: false });
        let i = self.tabs.len() - 1;
        self.switch_tab(i, cx);
    }

    fn close_tab(&mut self, cx: &mut Context<Self>) {
        if self.tabs.len() == 1 {
            if self.tabs[0].keys {
                self.tabs[0].keys = false;
                cx.notify();
            }
            return;
        }
        self.tabs.remove(self.active);
        self.active = self.active.min(self.tabs.len() - 1);
        self.filter.clear();
        self.load();
        cx.notify();
    }

    // ------------------------------------------------------------ file operations

    fn flash(&mut self, msg: impl Into<String>, error: bool, cx: &mut Context<Self>) {
        self.message = Some((msg.into(), error));
        cx.notify();
    }

    fn targets(&self) -> Vec<PathBuf> {
        if self.marks.is_empty() {
            self.selected().map(|e| vec![e.path.clone()]).unwrap_or_default()
        } else {
            let mut v: Vec<PathBuf> = self.marks.iter().cloned().collect();
            v.sort();
            v
        }
    }

    fn toggle_mark(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.selected().map(|e| e.path.clone()) {
            if !self.marks.remove(&p) {
                self.marks.insert(p);
            }
            self.move_by(1, cx);
            cx.notify();
        }
    }

    fn yank(&mut self, op: Op, cx: &mut Context<Self>) {
        let t = self.targets();
        if t.is_empty() {
            return;
        }
        let n = t.len();
        self.clipboard = Some((t, op));
        self.marks.clear();
        let verb = if op == Op::Copy { "copying" } else { "moving" };
        self.flash(format!("{verb} {n} · open the destination and press p"), false, cx);
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let Some((srcs, op)) = self.clipboard.clone() else {
            self.flash("nothing to paste", true, cx);
            return;
        };
        let dir = self.cwd().to_path_buf();
        self.start_transfer(srcs, dir, op == Op::Copy, op == Op::Cut, cx);
    }

    /// Copy or move in the background with a progress bar; Esc cancels.
    fn start_transfer(&mut self, srcs: Vec<PathBuf>, dir: PathBuf, copy: bool, from_clipboard: bool, cx: &mut Context<Self>) {
        if self.busy || srcs.is_empty() {
            return;
        }
        self.busy = true;
        self.message = None;
        let progress = Arc::new(fs::Progress::default());
        self.transfer = Some(Transfer { progress: progress.clone(), copy, count: srcs.len(), started: Instant::now() });
        cx.notify();
        let ex = cx.background_executor().clone();
        // Redraw the bar while the job runs.
        let tick = ex.clone();
        cx.spawn(async move |this, cx| {
            loop {
                tick.timer(Duration::from_millis(120)).await;
                let running = this.update(cx, |this, cx| {
                    cx.notify();
                    this.transfer.is_some()
                });
                if !matches!(running, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let target = dir.clone();
            let (done, err) = ex.spawn(async move { fs::transfer(&srcs, &target, copy, &progress) }).await;
            this.update(cx, |this, cx| {
                this.busy = false;
                this.transfer = None;
                if from_clipboard && !copy && err.is_none() {
                    this.clipboard = None;
                }
                if let Some(p) = done.last() {
                    if p.parent() == Some(this.cwd()) {
                        let cwd = this.cwd().to_path_buf();
                        this.cursor.insert(cwd, p.clone());
                    }
                }
                this.marks.clear();
                this.rescan_drives();
                this.load();
                let n = done.len();
                let what = if n == 1 { "1 item".to_string() } else { format!("{n} items") };
                let verb = if copy { "copied" } else { "moved" };
                let into = fs::display_path(&dir);
                match err {
                    Some(e) if e == "cancelled" => this.flash(format!("cancelled · {verb} {what} before stopping"), false, cx),
                    Some(e) => this.flash(e, true, cx),
                    None if n == 0 => this.flash("already there", false, cx),
                    None => this.flash(format!("{verb} {what} to {into}"), false, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    fn cancel_transfer(&mut self) -> bool {
        match &self.transfer {
            Some(t) => {
                t.progress.cancel.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    /// Files dropped on a folder, a pin, a drive, a tab or the trash. Same drive
    /// moves, another drive copies; Ctrl forces a copy, Shift a move. Files from
    /// other apps are copied unless Shift is held.
    fn drop_files(&mut self, paths: Vec<PathBuf>, target: DropTarget, external: bool, m: Modifiers, cx: &mut Context<Self>) {
        let paths: Vec<PathBuf> = paths.into_iter().filter(|p| p.exists() || p.is_symlink()).collect();
        if paths.is_empty() {
            return;
        }
        match target {
            DropTarget::Trash => {
                if external {
                    return self.flash("drop files from other apps into a folder", true, cx);
                }
                self.marks = paths.into_iter().collect();
                self.trash(cx);
            }
            DropTarget::Dir(dir) => {
                // A click that wobbled into a tiny drag: nothing to do.
                if paths.iter().any(|p| *p == dir) {
                    return;
                }
                if paths.iter().any(|p| dir.starts_with(p)) {
                    return self.flash("can't drop a folder into itself", true, cx);
                }
                let copy = if m.control || m.alt {
                    true
                } else if m.shift {
                    false
                } else if external {
                    true
                } else {
                    !crate::platform::same_device(&paths[0], &dir)
                };
                if !copy && paths.iter().all(|p| p.parent() == Some(dir.as_path())) {
                    return;
                }
                self.start_transfer(paths, dir, copy, false, cx);
            }
        }
    }

    /// Make `el` accept dropped files (from Flux or from other apps), lit up while hovered.
    fn drop_zone<E: InteractiveElement>(&self, el: E, target: DropTarget, strong: bool, cx: &mut Context<Self>) -> E {
        let (acc, _) = self.accent.colors();
        let lit = if strong { Rgba { a: 0.30, ..acc } } else { theme::hover() };
        let t2 = target.clone();
        el.drag_over::<DraggedFiles>(move |s, _, _, _| s.bg(lit))
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(lit))
            .on_drop(cx.listener(move |this, d: &DraggedFiles, w, cx| {
                this.drop_files(d.paths.clone(), target.clone(), false, w.modifiers(), cx)
            }))
            .on_drop(cx.listener(move |this, d: &ExternalPaths, w, cx| {
                this.drop_files(d.paths().to_vec(), t2.clone(), true, w.modifiers(), cx)
            }))
    }

    /// Folder shown by a column, for drops on its empty space.
    fn column_dir(&self, col: Col) -> Option<PathBuf> {
        let cwd = self.cwd();
        match col {
            Col::Cur => Some(cwd.to_path_buf()),
            Col::Parent => cwd.parent().map(Path::to_path_buf),
            Col::Grand => cwd.parent().and_then(Path::parent).map(Path::to_path_buf),
            Col::Preview => self.selected().filter(|e| e.is_dir).map(|e| e.path.clone()),
        }
    }

    /// What dragging row `ix` of `col` carries: the marked items if it is one of them.
    fn drag_paths(&self, col: Col, ix: usize) -> Vec<PathBuf> {
        let Some(e) = self.entries(col).get(ix) else { return vec![] };
        if col == Col::Cur && self.marks.contains(&e.path) {
            let mut v: Vec<PathBuf> = self.marks.iter().cloned().collect();
            v.sort();
            v
        } else {
            vec![e.path.clone()]
        }
    }

    fn trash(&mut self, cx: &mut Context<Self>) {
        if self.cwd().starts_with(fs::trash_dir()) {
            // Already in the trash: the only way further is gone for good.
            return self.ask_delete(cx);
        }
        let t = self.targets();
        if t.is_empty() || self.busy {
            return;
        }
        // Land on the nearest row that survives.
        let next = self
            .cur
            .iter()
            .skip(self.sel)
            .find(|e| !t.contains(&e.path))
            .or_else(|| self.cur.iter().take(self.sel).rev().find(|e| !t.contains(&e.path)))
            .map(|e| e.path.clone());
        self.busy = true;
        let n = t.len();
        let ex = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let r = ex.spawn(async move { trash::delete_all(&t) }).await;
            this.update(cx, |this, cx| {
                this.busy = false;
                this.marks.clear();
                if let Some(p) = next {
                    let cwd = this.cwd().to_path_buf();
                    this.cursor.insert(cwd, p);
                }
                this.load();
                match r {
                    Ok(()) => this.flash(format!("moved {n} to trash"), false, cx),
                    Err(e) => this.flash(format!("trash failed: {e}"), true, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    fn commit_input(&mut self, cx: &mut Context<Self>) {
        let Some(input) = self.input.take() else { return };
        let name = input.text().trim().to_string();
        match input.kind {
            InputKind::Filter => {}
            InputKind::Rename => {
                let Some(e) = self.selected().cloned() else { return };
                if name.is_empty() || name == e.name {
                    return;
                }
                if name.contains('/') {
                    return self.flash("name can't contain /", true, cx);
                }
                let dest = self.cwd().join(&name);
                if dest.symlink_metadata().is_ok() {
                    return self.flash(format!("{name} already exists"), true, cx);
                }
                match std::fs::rename(&e.path, &dest) {
                    Ok(()) => {
                        let cwd = self.cwd().to_path_buf();
                        self.cursor.insert(cwd, dest);
                        self.load();
                        self.flash(format!("renamed to {name}"), false, cx);
                    }
                    Err(err) => self.flash(format!("rename failed: {err}"), true, cx),
                }
            }
            InputKind::SaveName => {
                if name.is_empty() || name.contains('/') {
                    return self.flash("enter a file name (no /)", true, cx);
                }
                self.replace_armed = None;
                if let Some(p) = &mut self.pick {
                    p.save = Some(name);
                }
                // Enter in the name field saves, like any save dialog.
                return self.pick_enter(cx);
            }
            InputKind::NewFolder => {
                if name.is_empty() || name.contains('/') {
                    return;
                }
                let dest = self.cwd().join(&name);
                match std::fs::create_dir(&dest) {
                    Ok(()) => {
                        let cwd = self.cwd().to_path_buf();
                        self.cursor.insert(cwd, dest);
                        self.load();
                        self.flash(format!("created {name}/"), false, cx);
                    }
                    Err(err) => self.flash(format!("mkdir failed: {err}"), true, cx),
                }
            }
        }
        cx.notify();
    }

    // ------------------------------------------------------------ keys

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let m = ks.modifiers;
        let key = ks.key.as_str();
        // Printable character with shift applied ("G", "?", "~").
        let ch = ks.key_char.as_deref().filter(|_| !m.control && !m.alt && !m.platform);

        if self.picker.is_some() {
            self.picker_key(key, ch, cx);
            return;
        }
        if self.menu.is_some() {
            self.menu_key(key, ch, cx);
            return;
        }
        if self.confirm.is_some() {
            let c = self.confirm.take().unwrap();
            if ch == Some("y") || ch == Some("Y") {
                self.run_confirm(c, cx);
            } else {
                self.flash("cancelled", false, cx);
            }
            return;
        }
        if key == "escape" && self.input.is_none() && self.cancel_transfer() {
            self.flash("cancelling…", false, cx);
            return;
        }
        // The guide: ? / F1 from anywhere (except while typing) opens the Keys tab.
        let is_help_key = key == "f1" || ch == Some("?") || key == "?" || (key == "/" && m.shift);
        if self.on_keys_tab() {
            self.keys_tab_key(key, ch, m, is_help_key, window, cx);
            return;
        }
        if is_help_key && self.input.is_none() {
            self.open_keys(cx);
            return;
        }
        if self.side.is_some() && self.input.is_none() {
            self.side_key(key, ch, m, cx);
            return;
        }

        if let Some(input) = &mut self.input {
            let kind = input.kind;
            match key {
                "escape" => {
                    self.input = None;
                    if kind == InputKind::Filter {
                        self.filter.clear();
                        self.load();
                    }
                }
                "enter" => self.commit_input(cx),
                "up" => self.move_by(-1, cx),
                "down" => self.move_by(1, cx),
                _ => {
                    let paste = (m.control && key == "v").then(|| cx.read_from_clipboard().and_then(|c| c.text())).flatten();
                    let ch = ks.key_char.as_deref().filter(|_| !m.control && !m.platform);
                    if let FieldKey::Copy(t) = input.field.key(key, ch, m, paste) {
                        cx.write_to_clipboard(ClipboardItem::new_string(t));
                    }
                }
            }
            if let Some(i) = &self.input {
                if i.kind == InputKind::Filter && i.text() != self.filter {
                    self.filter = i.text().to_string();
                    self.load();
                }
            }
            cx.notify();
            return;
        }

        self.message = None;

        if self.pending_g {
            self.pending_g = false;
            if let Some(c) = ch {
                self.goto(c, cx);
            }
            cx.notify();
            return;
        }

        if m.control {
            match key {
                "d" => self.move_by(15, cx),
                "u" => self.move_by(-15, cx),
                "r" => {
                    self.load();
                    cx.notify();
                }
                "w" => self.close_tab(cx),
                "q" if self.pick.is_some() => cx.quit(),
                "q" => window.remove_window(),
                "h" => self.toggle_hidden(cx),
                "a" => self.select_all(cx),
                "b" => self.focus_sidebar(cx),
                _ => {}
            }
            return;
        }
        if m.alt {
            return;
        }

        match key {
            "down" => return self.move_by(1, cx),
            "up" => return self.move_by(-1, cx),
            "left" | "backspace" => return self.up(cx),
            "enter" if self.pick.is_some() => return self.pick_enter(cx),
            "right" | "enter" => return self.open(cx),
            "home" => return self.select(0, cx),
            "end" => return self.select(usize::MAX, cx),
            "pagedown" => return self.move_by(15, cx),
            "pageup" => return self.move_by(-15, cx),
            "space" => return self.toggle_mark(cx),
            "delete" if m.shift => return self.ask_delete(cx),
            "delete" => return self.trash(cx),
            "tab" => {
                let n = self.tabs.len();
                let i = if m.shift { (self.active + n - 1) % n } else { (self.active + 1) % n };
                return self.switch_tab(i, cx);
            }
            "f5" => {
                self.load();
                return cx.notify();
            }
            "escape" => {
                if !self.filter.is_empty() {
                    self.filter.clear();
                    self.load();
                } else if !self.marks.is_empty() {
                    self.marks.clear();
                } else if self.pick.is_some() {
                    return cx.quit();
                } else {
                    self.clipboard = None;
                }
                return cx.notify();
            }
            _ => {}
        }

        let Some(c) = ch else { return };
        match c {
            "j" => self.move_by(1, cx),
            "k" => self.move_by(-1, cx),
            "h" => self.up(cx),
            "l" | "o" => self.open(cx),
            "G" => self.select(usize::MAX, cx),
            "g" => {
                self.pending_g = true;
                cx.notify();
            }
            "y" => self.yank(Op::Copy, cx),
            "d" => self.yank(Op::Cut, cx),
            "p" => self.paste(cx),
            "x" => self.trash(cx),
            "X" => self.ask_delete(cx),
            "i" => self.open_menu_at_selection(cx),
            "C" => self.open_picker(cx),
            "P" => {
                let p = match self.selected() {
                    Some(e) if e.is_dir => e.path.clone(),
                    _ => self.cwd().to_path_buf(),
                };
                self.toggle_pin(p, cx);
            }
            "f" if self.pick.as_ref().is_some_and(|p| !p.filters.is_empty()) => self.cycle_pick_filter(cx),
            "r" if self.pick.as_ref().is_some_and(|p| p.save.is_some()) => {
                let name = self.pick.as_ref().and_then(|p| p.save.clone()).unwrap_or_default();
                self.input = Some(Input::new(InputKind::SaveName, name));
                cx.notify();
            }
            "r" => {
                if let Some(e) = self.selected() {
                    self.input = Some(Input::new(InputKind::Rename, e.name.clone()));
                    cx.notify();
                }
            }
            "n" => {
                self.input = Some(Input::new(InputKind::NewFolder, String::new()));
                cx.notify();
            }
            "/" => {
                self.input = Some(Input::new(InputKind::Filter, self.filter.clone()));
                cx.notify();
            }
            "." => self.toggle_hidden(cx),
            "s" => {
                self.sort = self.sort.next();
                self.load();
                cx.notify();
            }
            "S" => {
                self.descending = !self.descending;
                self.load();
                cx.notify();
            }
            "a" => {
                self.accent = self.accent.next();
                self.save_config();
                self.flash(format!("accent: {}", self.accent.name()), false, cx);
            }
            "t" => self.new_tab(cx),
            "q" => self.close_tab(cx),
            "~" | "H" => self.cd(fs::home(), None, cx),
            "v" => self.select_all(cx),
            "b" => self.focus_sidebar(cx),
            "m" => self.yank(Op::Cut, cx),
            d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() && d != "0" => {
                self.switch_tab(d.parse::<usize>().unwrap() - 1, cx)
            }
            _ => {}
        }
    }

    fn toggle_hidden(&mut self, cx: &mut Context<Self>) {
        self.show_hidden = !self.show_hidden;
        self.save_config();
        self.remember();
        self.load();
        cx.notify();
    }

    // ------------------------------------------------------------ render

    fn entries(&self, col: Col) -> &[Entry] {
        match col {
            Col::Grand => &self.grand,
            Col::Parent => &self.parent,
            Col::Cur => &self.cur,
            Col::Preview => match &self.preview {
                Preview::Dir(v) => v,
                _ => &[],
            },
        }
    }

    fn on_row_click(&mut self, col: Col, ix: usize, double: bool, cx: &mut Context<Self>) {
        let Some(e) = self.entries(col).get(ix).cloned() else { return };
        self.side = None;
        let cwd = self.cwd().to_path_buf();
        match col {
            Col::Cur => {
                self.select(ix, cx);
                // Save dialog: clicking a file takes its name (to replace it).
                if !e.is_dir {
                    if let Some(p) = self.pick.as_mut().filter(|p| p.save.is_some()) {
                        p.save = Some(e.name.clone());
                        self.replace_armed = None;
                        if double {
                            return self.pick_enter(cx);
                        }
                    }
                }
                if double {
                    self.open(cx);
                }
            }
            Col::Parent => {
                if let Some(p) = cwd.parent() {
                    self.cd(p.to_path_buf(), Some(e.path), cx);
                }
            }
            Col::Grand => {
                if let Some(g) = cwd.parent().and_then(Path::parent) {
                    self.cd(g.to_path_buf(), Some(e.path), cx);
                }
            }
            Col::Preview => {
                if let Some(dir) = self.selected().map(|s| s.path.clone()) {
                    self.cd(dir, Some(e.path), cx);
                }
            }
        }
    }

    fn row(&self, col: Col, ix: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let e = &self.entries(col)[ix];
        let (acc, on_acc) = self.accent.colors();
        let trail = match col {
            Col::Grand => self.grand_hl == Some(ix),
            Col::Parent => self.parent_hl == Some(ix),
            _ => false,
        };
        let at_cursor = col == Col::Cur && ix == self.sel;
        // While the sidebar has focus the cursor row goes quiet.
        let selected = at_cursor && self.side.is_none();
        let trail = trail || (at_cursor && self.side.is_some());
        let marked = self.marks.contains(&e.path);
        let is_cut = matches!(&self.clipboard, Some((v, Op::Cut)) if v.contains(&e.path));

        let mut name_color = theme::entry_color(e);
        if trail {
            name_color = theme::txt();
        }
        if marked {
            name_color = acc;
        }
        if is_cut {
            name_color = theme::faint();
        }
        let size = if e.is_dir {
            e.children.map(|c| c.to_string()).unwrap_or_default()
        } else {
            fs::short_size(e.size)
        };
        let (fg, size_fg) = if selected { (on_acc, on_acc) } else { (name_color, theme::dim()) };
        let dragged = DraggedFiles { paths: self.drag_paths(col, ix) };
        let drag_label = match dragged.paths.len() {
            1 => e.name.clone(),
            n => format!("{n} items"),
        };
        let folder = e.is_dir.then(|| e.path.clone());

        let row = div()
            .id(SharedString::from(format!("{}-{ix}", col_id(col))))
            .h(px(ROW_H))
            .w_full()
            .flex()
            .items_center()
            .gap_3()
            .px(px(12.))
            .cursor_pointer()
            .map(|d| {
                if selected {
                    d.bg(acc)
                } else if trail {
                    d.bg(theme::trail())
                } else {
                    d.hover(|s| s.bg(theme::hover()))
                }
            })
            .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                this.on_row_click(col, ix, ev.click_count() >= 2, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let target = if col == Col::Cur {
                        if !this.marks.contains(&this.cur[ix].path) {
                            this.marks.clear();
                        }
                        this.select(ix, cx);
                        MenuTarget::Selection
                    } else {
                        match this.entries(col).get(ix) {
                            Some(e) => MenuTarget::Path(e.path.clone()),
                            None => return,
                        }
                    };
                    this.open_menu(target, ev.position, cx);
                }),
            )
            .when(marked, |d| d.child(div().flex_none().text_color(fg).child("✱")))
            .child(div().flex_1().min_w_0().truncate().text_color(fg).child(e.name.clone()))
            .when(e.is_symlink, |d| d.child(div().flex_none().text_color(if selected { on_acc } else { theme::faint() }).child("→")))
            .when(col != Col::Grand, |d| d.child(div().flex_none().text_color(size_fg).child(size)))
            .on_drag(dragged, move |_, _, _, cx: &mut App| {
                let label = drag_label.clone();
                cx.new(|_| DragPreview { label, bg: acc, fg: on_acc })
            });
        match folder {
            Some(dir) => self.drop_zone(row, DropTarget::Dir(dir), true, cx).into_any_element(),
            None => row.into_any_element(),
        }
    }

    fn column(&self, col: Col, width: Option<f32>, cx: &mut Context<Self>) -> impl IntoElement {
        let n = self.entries(col).len();
        let scroll = match col {
            Col::Grand => self.scroll_grand.clone(),
            Col::Parent => self.scroll_parent.clone(),
            Col::Cur => self.scroll_cur.clone(),
            Col::Preview => self.scroll_preview.clone(),
        };
        let empty_msg: Option<String> = match col {
            Col::Cur if n == 0 => Some(match &self.read_error {
                Some(err) => err.clone(),
                None if !self.filter.is_empty() => format!("no match for “{}”", self.filter),
                None => "empty".into(),
            }),
            Col::Preview if n == 0 => Some("empty".into()),
            _ => None,
        };
        let col_dir = self.column_dir(col);
        let el = div()
            .id(SharedString::from(format!("col-{}", col_id(col))))
            .h_full()
            .pt(px(8.))
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| this.open_menu(MenuTarget::Here, ev.position, cx)),
            )
            .map(|d| match width {
                Some(w) => d.w(px(w)).flex_none().border_r_1().border_color(theme::line()),
                None => d.flex_1().min_w_0(),
            })
            .when_some(empty_msg, |d, msg| d.child(div().px(px(12.)).py(px(4.)).text_color(theme::faint()).child(msg)))
            .when(n > 0, |d| {
                d.child(
                    uniform_list(
                        col_id(col),
                        n,
                        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                            range.map(|ix| this.row(col, ix, cx)).collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(scroll)
                    .flex_1(),
                )
            });
        match col_dir {
            Some(dir) => self.drop_zone(el, DropTarget::Dir(dir), false, cx),
            None => el,
        }
    }

    fn preview_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(e) = self.selected().cloned() else {
            return div().flex_1().into_any_element();
        };
        if matches!(self.preview, Preview::Dir(_)) {
            return self.column(Col::Preview, None, cx).into_any_element();
        }

        let mut meta: Vec<(&str, String)> = vec![];
        if let Preview::Image(Some((w, h))) = &self.preview {
            meta.push(("Dimensions", format!("{w} × {h}")));
        }
        meta.push(("Size", fs::human_size(e.size)));
        meta.push(("Modified", fs::full_time(e.modified)));
        meta.push(("Perms", format!("{} {}", fs::mode_string(e.mode, e.is_dir), fs::owner_name(&e.path))));
        meta.push(("Mime", fs::mime_label(&e)));

        let table = div().flex().flex_col().gap(px(6.)).children(meta.into_iter().map(|(k, v)| {
            div()
                .flex()
                .child(div().w(px(100.)).flex_none().text_color(theme::dim()).child(k))
                .child(div().min_w_0().truncate().text_color(theme::txt2()).child(v))
        }));

        let visual = match &self.preview {
            Preview::Image(_) => div()
                .w_full()
                .h(px(260.))
                .flex_none()
                .rounded(px(6.))
                .overflow_hidden()
                .bg(theme::hover())
                .child(img(e.path.clone()).size_full().object_fit(ObjectFit::Cover)),
            Preview::Text(lines) => div()
                .flex_none()
                .w_full()
                .rounded(px(6.))
                .bg(theme::chrome())
                .border_1()
                .border_color(theme::line())
                .p(px(12.))
                .text_size(px(12.))
                .flex()
                .flex_col()
                .when(lines.is_empty(), |d| d.child(div().text_color(theme::faint()).child("empty file")))
                .children(lines.iter().take(60).enumerate().map(|(i, l)| {
                    div()
                        .flex()
                        .h(px(18.))
                        .child(div().w(px(34.)).flex_none().text_color(theme::faint()).child((i + 1).to_string()))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(theme::txt2())
                                .child(if l.is_empty() { " ".to_string() } else { l.clone() }),
                        )
                })),
            _ => div()
                .flex_none()
                .w_full()
                .h(px(120.))
                .rounded(px(6.))
                .bg(theme::chrome())
                .border_1()
                .border_color(theme::line())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(22.))
                .text_color(theme::entry_color(&e))
                .child(match e.ext() {
                    x if x.is_empty() => e.kind.label().to_lowercase(),
                    x => format!(".{x}"),
                }),
        };

        div()
            .id("preview")
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(18.))
            .overflow_y_scroll()
            .child(visual)
            .child(table)
            .into_any_element()
    }

    fn tab_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (acc, _) = self.accent.colors();
        div()
            .h(px(36.))
            .flex_none()
            .flex()
            .bg(theme::chrome())
            .border_b_1()
            .border_color(theme::line())
            .children(self.tabs.iter().enumerate().map(|(i, t)| {
                let active = i == self.active;
                let tab = div()
                    .id(("tab", i))
                    .h_full()
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .border_t_2()
                    .cursor_pointer()
                    .map(|d| {
                        if active {
                            d.bg(theme::bg()).border_color(acc).text_color(theme::txt())
                        } else {
                            d.border_color(gpui::transparent_black())
                                .text_color(theme::dim())
                                .hover(|s| s.text_color(theme::txt2()))
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.switch_tab(i, cx)))
                    .child(div().text_color(if active { theme::txt2() } else { theme::faint() }).child((i + 1).to_string()))
                    .child(if t.keys { "Keys".to_string() } else { tab_label(&t.cwd) });
                if t.keys { tab } else { self.drop_zone(tab, DropTarget::Dir(t.cwd.clone()), true, cx) }
            }))
            .child(
                div()
                    .id("new-tab")
                    .h_full()
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .text_color(theme::faint())
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::txt2()))
                    .on_click(cx.listener(|this, _, _, cx| this.new_tab(cx)))
                    .child("+"),
            )
    }

    fn path_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cwd = self.cwd().to_path_buf();
        let home = fs::home();
        let mut segs: Vec<(String, PathBuf)> = vec![];
        let mut p = cwd.as_path();
        loop {
            if p == home {
                segs.push(("~".into(), p.to_path_buf()));
                break;
            }
            match p.parent() {
                Some(parent) => {
                    segs.push((p.file_name().unwrap_or_default().to_string_lossy().into_owned(), p.to_path_buf()));
                    p = parent;
                }
                None => {
                    segs.push(("/".into(), p.to_path_buf()));
                    break;
                }
            }
        }
        segs.reverse();
        let sel = self.selected().map(|e| e.name.clone());

        let mut row = div()
            .h(px(34.))
            .flex_none()
            .flex()
            .items_center()
            .px(px(14.))
            .border_b_1()
            .border_color(theme::line())
            .text_color(theme::txt2());
        for (i, (name, path)) in segs.into_iter().enumerate() {
            let is_root = name == "/";
            if i > 0 && !(i == 1 && row_is_root(&cwd, &home)) {
                row = row.child(div().px(px(7.)).text_color(theme::faint()).child("/"));
            }
            row = row.child(
                div()
                    .id(("crumb", i))
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::txt()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let cwd = this.cwd().to_path_buf();
                        let child = cwd.ancestors().find(|a| a.parent() == Some(path.as_path())).map(Path::to_path_buf);
                        this.cd(path.clone(), child, cx);
                    }))
                    .child(if is_root { "/".to_string() } else { name }),
            );
        }
        if let Some(s) = sel {
            row = row
                .child(div().px(px(7.)).text_color(theme::faint()).child("/"))
                .child(div().min_w_0().truncate().text_color(theme::txt()).child(s));
        }
        row
    }

    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (acc, on_acc) = self.accent.colors();
        let mode = match &self.input {
            Some(i) => match i.kind {
                InputKind::Filter => "FILTER",
                InputKind::Rename => "RENAME",
                InputKind::NewFolder => "MKDIR",
                InputKind::SaveName => "SAVE AS",
            },
            None if self.confirm.is_some() => "CONFIRM",
            None if self.transfer.as_ref().is_some_and(|t| t.copy) => "COPYING",
            None if self.transfer.is_some() => "MOVING",
            None if self.on_keys_tab() => "KEYS",
            None if self.pending_g => "GOTO",
            None if self.pick.as_ref().is_some_and(|p| p.save.is_some()) => "SAVE",
            None if self.pick.as_ref().is_some_and(|p| p.directory) => "PICK FOLDER",
            None if self.pick.is_some() => "PICK",
            None if self.side.is_some() => "QUICK ACCESS",
            None => "NORMAL",
        };
        let free = fs::disk_usage(self.cwd()).map(|(_, f)| format!("{} free", fs::short_size(f)));
        let pos = if self.cur.is_empty() { "0/0".to_string() } else { format!("{}/{}", self.sel + 1, self.cur.len()) };

        div()
            .h(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .bg(theme::chrome())
            .border_t_1()
            .border_color(theme::line())
            .text_size(px(12.))
            .child(
                div()
                    .h_full()
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .map(|d| if self.confirm.is_some() { d.bg(theme::danger()).text_color(theme::bg()) } else { d.bg(acc).text_color(on_acc) })
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(mode),
            )
            .map(|d| match &self.input {
                Some(i) => {
                    let prompt = match i.kind {
                        InputKind::Filter => "/",
                        InputKind::Rename => "rename: ",
                        InputKind::NewFolder => "new folder: ",
                        InputKind::SaveName => "",
                    };
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .child(div().flex_none().text_color(theme::dim()).child(prompt))
                            .map(|d| {
                                if i.kind == InputKind::SaveName {
                                    // The name is edited in the field at the bottom.
                                    d
                                } else {
                                    d.child(i.field.render(theme::txt(), acc, on_acc, acc))
                                }
                            }),
                    )
                }
                None => d
                    .when(!self.marks.is_empty(), |d| {
                        d.child(div().px(px(12.)).text_color(theme::txt2()).child(format!("{} marked", self.marks.len())))
                    })
                    .when_some(self.clipboard.as_ref(), |d, (v, op)| {
                        d.child(div().px(px(12.)).text_color(theme::dim()).child(format!(
                            "{} {}",
                            v.len(),
                            if *op == Op::Copy { "yanked" } else { "cut" }
                        )))
                    })
                    .child(div().px(px(12.)).text_color(theme::dim()).child(pos))
                    .when(!self.filter.is_empty(), |d| d.child(div().px(px(4.)).text_color(acc).child(format!("/{}", self.filter))))
                    .map(|d| match &self.transfer {
                        Some(t) => d.child(self.transfer_view(t)),
                        None => d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .px(px(12.))
                                .truncate()
                                .when_some(self.message.as_ref(), |d, (m, err)| {
                                    d.text_color(if *err { theme::danger() } else { theme::txt2() }).child(m.clone())
                                }),
                        ),
                    }),
            })
            .child(
                div()
                    .px(px(12.))
                    .flex()
                    .gap(px(18.))
                    .text_color(theme::dim())
                    .when(self.show_hidden, |d| d.child("hidden"))
                    .child(format!("sort: {} {}", self.sort.label().to_lowercase(), if self.descending { "↓" } else { "↑" }))
                    .when_some(free, |d, f| d.child(f))
                    .child(
                        div()
                            .id("help-hint")
                            .cursor_pointer()
                            .text_color(theme::faint())
                            .hover(|s| s.text_color(theme::txt()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.on_keys_tab() {
                                    this.close_tab(cx);
                                } else {
                                    this.open_keys(cx);
                                }
                            }))
                            .child("? keys"),
                    ),
            )
    }

    /// "3/12 · photo.jpg  [=====     ]  1.2G / 3.4G · 85M/s · 26s left · esc cancel"
    fn transfer_view(&self, t: &Transfer) -> impl IntoElement {
        let (acc, _) = self.accent.colors();
        let p = &t.progress;
        let (done, total) = (p.done.load(Ordering::Relaxed), p.total.load(Ordering::Relaxed));
        let items = p.items.load(Ordering::Relaxed) as usize;
        let frac = if total > 0 { done as f32 / total as f32 } else { items as f32 / t.count.max(1) as f32 }.clamp(0., 1.);
        let current = p.current.lock().map(|c| c.clone()).unwrap_or_default();
        let secs = t.started.elapsed().as_secs_f64();
        let mut stats = vec![];
        if total > 0 {
            stats.push(format!("{} / {}", fs::short_size(done), fs::short_size(total)));
            if secs > 0.6 && done > 0 {
                let rate = done as f64 / secs;
                stats.push(format!("{}/s", fs::short_size(rate as u64)));
                let left = ((total - done.min(total)) as f64 / rate).ceil() as u64;
                stats.push(if left >= 60 { format!("{}m {}s left", left / 60, left % 60) } else { format!("{left}s left") });
            }
        }
        if p.cancel.load(Ordering::Relaxed) {
            stats.push("cancelling…".into());
        } else {
            stats.push("esc cancel".into());
        }
        let label = format!(
            "{}/{}{}",
            (items + 1).min(t.count),
            t.count,
            if current.is_empty() { String::new() } else { format!(" · {current}") }
        );
        const BAR: f32 = 180.;
        div()
            .flex_1()
            .min_w_0()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(div().flex_1().min_w_0().truncate().text_color(theme::txt2()).child(label))
            .child(
                div()
                    .flex_none()
                    .w(px(BAR))
                    .h(px(6.))
                    .rounded(px(3.))
                    .bg(theme::line())
                    .child(div().h_full().rounded(px(3.)).bg(acc).w(px(BAR * frac))),
            )
            // Fixed width so the bar stays put as speed and time left appear.
            .child(div().flex_none().w(px(330.)).truncate().text_color(theme::dim()).child(stats.join(" · ")))
    }

    fn which_key(&self) -> Option<impl IntoElement> {
        let (acc, _) = self.accent.colors();
        let items: Vec<(&str, &str)> = if self.pending_g {
            vec![
                ("g", "top"),
                ("h", "home"),
                ("d", "downloads"),
                ("D", "documents"),
                ("p", "pictures"),
                ("v", "videos"),
                ("m", "music"),
                ("c", "~/.config"),
                ("t", "trash"),
                ("r", "/ root"),
            ]
        } else {
            return None;
        };
        let half = items.len().div_ceil(2);
        let col = |slice: &[(&str, &str)]| {
            div().flex().flex_col().gap(px(4.)).children(slice.iter().map(|(k, l)| {
                div()
                    .flex()
                    .gap(px(12.))
                    .child(div().w(px(10.)).text_color(acc).child(k.to_string()))
                    .child(div().text_color(theme::txt2()).child(l.to_string()))
            }))
        };
        Some(
            div()
                .absolute()
                .right(px(18.))
                .bottom(px(42.))
                .p(px(14.))
                .flex()
                .gap(px(26.))
                .rounded(px(6.))
                .bg(theme::popup())
                .border_1()
                .border_color(theme::trail())
                .text_size(px(12.))
                .child(col(&items[..half]))
                .child(col(&items[half..])),
        )
    }
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match &self.pick {
            Some(p) => format!("{} · {} — Flux", p.title, fs::display_path(self.cwd())),
            None => format!("{} — Flux", fs::display_path(self.cwd())),
        };
        window.set_window_title(&title);
        let wide = f32::from(window.viewport_size().width) >= 1250.0;
        // Home is the root of the trail: inside ~ the columns never climb above it.
        let home = fs::home();
        let cwd = self.cwd().to_path_buf();
        let parent = cwd.parent().map(Path::to_path_buf);
        let has_parent = parent.is_some() && cwd != home;
        let has_grand = wide
            && has_parent
            && parent.as_deref() != Some(home.as_path())
            && parent.as_deref().and_then(Path::parent).is_some();
        let viewport = window.viewport_size();
        div()
            .id("root")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme::bg())
            .font_family(theme::mono())
            .text_size(px(13.))
            .text_color(theme::txt())
            .child(self.tab_strip(cx))
            .when(self.on_keys_tab(), |d| d.child(self.keys_view(viewport)))
            .when(!self.on_keys_tab(), |d| d.child(self.path_bar(cx)))
            .when(!self.on_keys_tab(), |d| d.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(cx))
                    .when(has_grand, |d| d.child(self.column(Col::Grand, Some(GRAND_W), cx)))
                    .when(has_parent, |d| d.child(self.column(Col::Parent, Some(PARENT_W), cx)))
                    .child(self.column(Col::Cur, Some(CUR_W), cx))
                    .child(self.preview_pane(cx)),
            ))
            .when(self.pick.is_some() && !self.on_keys_tab(), |d| d.child(self.pick_bar(cx)))
            .child(self.status_bar(cx))
            .children(self.which_key())
            .children(self.render_menu(viewport, cx))
            .children(self.render_picker(viewport, cx))
    }
}

/// The path bar starts at "/" (not "~"), so no separator right after it.
fn row_is_root(cwd: &Path, home: &Path) -> bool {
    !cwd.starts_with(home)
}

fn col_id(col: Col) -> &'static str {
    match col {
        Col::Grand => "grand",
        Col::Parent => "parent",
        Col::Cur => "cur",
        Col::Preview => "pv",
    }
}

/// "~", "Pictures/wallpapers": the last two path components.
fn tab_label(p: &Path) -> String {
    let d = fs::display_path(p);
    if d == "~" || d == "/" {
        return d;
    }
    let parts: Vec<&str> = d.trim_start_matches("~/").split('/').filter(|s| !s.is_empty()).collect();
    match parts.len() {
        0 => d,
        1 => parts[0].to_string(),
        n => format!("{}/{}", parts[n - 2], parts[n - 1]),
    }
}

// ---------------------------------------------------------------- drives, pins, menu

impl Explorer {
    fn watch_drives(&mut self, cx: &mut Context<Self>) {
        let ex = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            loop {
                let sig = ex.spawn(async { fs::drive_signature() }).await;
                let changed = match this.update(cx, |t, _| t.drive_sig != sig) {
                    Ok(c) => c,
                    Err(_) => break,
                };
                if changed {
                    let drives = ex.spawn(async { fs::drives() }).await;
                    if this.update(cx, |t, cx| t.set_drives(drives, sig, cx)).is_err() {
                        break;
                    }
                }
                ex.timer(std::time::Duration::from_millis(1500)).await;
            }
        })
        .detach();
    }

    /// Force the watcher to re-read drives on its next tick.
    fn rescan_drives(&mut self) {
        self.drive_sig.clear();
    }

    fn set_drives(&mut self, new: Vec<Drive>, sig: String, cx: &mut Context<Self>) {
        let old = std::mem::take(&mut self.drives);
        if self.drives_scanned {
            for d in &new {
                if old.iter().any(|o| o.dev == d.dev) {
                    continue;
                }
                if d.removable && d.mount.is_none() {
                    let (dev, name) = (d.dev.clone(), d.name.clone());
                    self.run_job(format!("{name} connected · mounting…"), cx, move || {
                        fs::mount(&dev).map(|p| (format!("{name} mounted at {}", p.display()), After::Nothing))
                    });
                } else {
                    self.flash(format!("{} connected", d.name), false, cx);
                }
            }
            for o in &old {
                if new.iter().any(|d| d.dev == o.dev && d.mount == o.mount) {
                    continue;
                }
                if let Some(m) = &o.mount {
                    if m != Path::new("/") && self.cwd().starts_with(m) {
                        self.cd(fs::home(), None, cx);
                    }
                    if !new.iter().any(|d| d.dev == o.dev) {
                        self.flash(format!("{} removed", o.name), false, cx);
                    }
                }
            }
        }
        self.drives = new;
        self.drive_sig = sig;
        self.drives_scanned = true;
        cx.notify();
    }

    fn run_job(
        &mut self,
        start: String,
        cx: &mut Context<Self>,
        job: impl FnOnce() -> Result<(String, After), String> + Send + 'static,
    ) {
        self.flash(start, false, cx);
        let ex = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let r = ex.spawn(async move { job() }).await;
            this.update(cx, |this, cx| {
                this.rescan_drives();
                match r {
                    Ok((msg, after)) => {
                        match after {
                            After::Nothing => this.load(),
                            After::Select(p) => {
                                if let Some(parent) = p.parent().map(Path::to_path_buf) {
                                    this.cursor.insert(parent, p);
                                }
                                this.load();
                            }
                            After::Cd(p) => this.cd(p, None, cx),
                        }
                        this.flash(msg, false, cx);
                    }
                    Err(e) => {
                        this.load();
                        this.flash(e, true, cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn toggle_pin(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let name = pin_label(&path);
        if let Some(i) = self.pins.iter().position(|p| *p == path) {
            self.pins.remove(i);
            self.flash(format!("unpinned {name}"), false, cx);
        } else if path.is_dir() {
            self.pins.push(path);
            self.flash(format!("pinned {name} to quick access"), false, cx);
        } else {
            return self.flash("only folders can be pinned", true, cx);
        }
        self.save_config();
    }

    fn open_drive(&mut self, d: &Drive, cx: &mut Context<Self>) {
        match &d.mount {
            Some(m) => self.cd(m.clone(), None, cx),
            None => {
                let (dev, name) = (d.dev.clone(), d.name.clone());
                self.run_job(format!("mounting {name}…"), cx, move || {
                    fs::mount(&dev).map(|p| (format!("mounted {name}"), After::Cd(p)))
                });
            }
        }
    }

    // -------------------------------------------------------- menu

    fn menu_items(&self, target: &MenuTarget) -> Vec<MenuItem> {
        let item = |label: &str, key: &'static str, action: Action| MenuItem {
            label: label.to_string(),
            key,
            action,
            danger: false,
            sep: false,
        };
        let mut v: Vec<MenuItem> = vec![];
        let sep = |v: &mut Vec<MenuItem>| {
            if let Some(last) = v.last_mut() {
                last.sep = true;
            }
        };
        match target {
            MenuTarget::Selection => {
                let targets = self.targets();
                let Some(first) = self.selected().cloned() else {
                    return self.menu_items(&MenuTarget::Here);
                };
                let n = targets.len();
                let archives = self.cur.iter().filter(|e| targets.contains(&e.path) && fs::is_archive(e)).count();
                if n > 1 {
                    // Several items (marks / ctrl+a): only what makes sense for a group.
                    v.push(item(&format!("Copy {n} items"), "y", Action::Copy));
                    v.push(item(&format!("Move {n} items"), "m", Action::Cut));
                    v.push(item("Share", "s", Action::Share));
                    sep(&mut v);
                    v.push(item("Compress to .zip", "z", Action::Zip));
                    v.push(item("Compress to .tar.gz", "Z", Action::TarGz));
                    if archives > 0 {
                        v.push(item(&format!("Extract {archives} archive(s) here"), "e", Action::Extract));
                    }
                    v.push(item("Copy paths", "c", Action::CopyPath));
                    sep(&mut v);
                    v.push(MenuItem { danger: true, ..item(&format!("Delete {n} items"), "x", Action::Trash) });
                    v.push(MenuItem { danger: true, ..item(&format!("Delete {n} permanently"), "X", Action::DeleteForever) });
                    return v;
                }
                v.push(item("Open", "⏎", Action::Open));
                if first.is_dir {
                    v.push(item("Open in new tab", "", Action::OpenTab));
                }
                v.push(item("Open in terminal", "T", Action::Terminal));
                sep(&mut v);
                v.push(item("Copy", "y", Action::Copy));
                v.push(item("Move", "m", Action::Cut));
                v.push(item("Share", "s", Action::Share));
                if self.clipboard.is_some() && first.is_dir {
                    v.push(item("Paste into folder", "p", Action::Paste));
                }
                v.push(item("Rename", "r", Action::Rename));
                sep(&mut v);
                if archives > 0 {
                    v.push(item("Extract here", "e", Action::Extract));
                }
                v.push(item("Compress to .zip", "z", Action::Zip));
                v.push(item("Compress to .tar.gz", "Z", Action::TarGz));
                sep(&mut v);
                v.push(item("Copy path", "c", Action::CopyPath));
                if first.is_dir {
                    if self.pins.contains(&first.path) {
                        v.push(item("Unpin from quick access", "P", Action::Unpin));
                    } else {
                        v.push(item("Pin to quick access", "P", Action::Pin));
                    }
                }
                sep(&mut v);
                if !self.cwd().starts_with(fs::trash_dir()) {
                    v.push(MenuItem { danger: true, ..item("Delete", "x", Action::Trash) });
                }
                v.push(MenuItem { danger: true, ..item("Delete permanently", "X", Action::DeleteForever) });
            }
            MenuTarget::Here => {
                v.push(item("Open in terminal here", "T", Action::Terminal));
                v.push(item("New folder", "n", Action::NewFolder));
                if self.clipboard.is_some() {
                    v.push(item("Paste here", "p", Action::Paste));
                }
                sep(&mut v);
                v.push(item("Copy path", "c", Action::CopyPath));
                let here = self.cwd().to_path_buf();
                if self.pins.contains(&here) {
                    v.push(item("Unpin this folder", "P", Action::Unpin));
                } else {
                    v.push(item("Pin this folder", "P", Action::Pin));
                }
                v.push(item(if self.show_hidden { "Hide hidden files" } else { "Show hidden files" }, ".", Action::ToggleHidden));
                v.push(item("Theme…", "C", Action::Theme));
                if self.cwd().starts_with(fs::trash_dir()) {
                    sep(&mut v);
                    v.push(MenuItem { danger: true, ..item("Empty trash", "E", Action::EmptyTrash) });
                }
            }
            MenuTarget::Path(p) if *p == fs::trash_dir() => {
                v.push(item("Open", "⏎", Action::Open));
                sep(&mut v);
                v.push(MenuItem { danger: true, ..item("Empty trash", "E", Action::EmptyTrash) });
            }
            MenuTarget::Path(p) => {
                let is_dir = p.is_dir();
                v.push(item("Open", "⏎", Action::Open));
                if is_dir {
                    v.push(item("Open in new tab", "", Action::OpenTab));
                }
                v.push(item("Open in terminal", "T", Action::Terminal));
                v.push(item("Copy path", "c", Action::CopyPath));
                if is_dir || self.pins.contains(p) {
                    sep(&mut v);
                    if self.pins.contains(p) {
                        v.push(item("Unpin from quick access", "P", Action::Unpin));
                    } else {
                        v.push(item("Pin to quick access", "P", Action::Pin));
                    }
                }
            }
            MenuTarget::Drive(d) => {
                if d.mount.is_some() {
                    v.push(item("Open", "⏎", Action::Open));
                    v.push(item("Open in new tab", "", Action::OpenTab));
                    v.push(item("Open in terminal", "T", Action::Terminal));
                    v.push(item("Copy path", "c", Action::CopyPath));
                    if d.removable {
                        sep(&mut v);
                        v.push(item("Unmount", "u", Action::Unmount));
                        v.push(item("Eject", "E", Action::Eject));
                    }
                } else {
                    v.push(item("Mount and open", "⏎", Action::Mount));
                    if d.removable {
                        v.push(item("Eject", "E", Action::Eject));
                    }
                }
            }
        }
        v
    }

    fn open_menu(&mut self, target: MenuTarget, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let items = self.menu_items(&target);
        if items.is_empty() {
            return;
        }
        self.pending_g = false;
        self.menu = Some(Menu { items, sel: 0, pos, target });
        cx.notify();
    }

    /// `i`: open the menu just under the selected row.
    fn open_menu_at_selection(&mut self, cx: &mut Context<Self>) {
        let (bounds, offset) = {
            let st = self.scroll_cur.0.borrow();
            (st.base_handle.bounds(), st.base_handle.offset())
        };
        let pos = if self.cur.is_empty() {
            point(bounds.origin.x + px(24.), bounds.origin.y + px(8.))
        } else {
            point(
                bounds.origin.x + px(36.),
                bounds.origin.y + offset.y + px((self.sel + 1) as f32 * ROW_H + 2.),
            )
        };
        let target = if self.cur.is_empty() { MenuTarget::Here } else { MenuTarget::Selection };
        self.open_menu(target, pos, cx);
    }

    fn menu_key(&mut self, key: &str, ch: Option<&str>, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.menu else { return };
        let n = menu.items.len();
        match key {
            "escape" => self.menu = None,
            "down" | "tab" => menu.sel = (menu.sel + 1) % n,
            "up" => menu.sel = (menu.sel + n - 1) % n,
            "enter" | "right" => {
                let a = menu.items[menu.sel].action;
                return self.run_menu_action(a, cx);
            }
            _ => match ch {
                Some("j") => menu.sel = (menu.sel + 1) % n,
                Some("k") => menu.sel = (menu.sel + n - 1) % n,
                Some("i") | Some("q") | Some("h") => self.menu = None,
                Some("l") => {
                    let a = menu.items[menu.sel].action;
                    return self.run_menu_action(a, cx);
                }
                Some(c) => {
                    if let Some(a) = menu.items.iter().find(|i| i.key == c).map(|i| i.action) {
                        return self.run_menu_action(a, cx);
                    }
                }
                None => {}
            },
        }
        cx.notify();
    }

    fn run_menu_action(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.take() else { return };
        let target = menu.target;
        if matches!(action, Action::Open | Action::OpenTab | Action::Mount) {
            self.side = None;
        }
        let cwd = self.cwd().to_path_buf();
        // The single path this action is about, for the non-selection targets.
        let path_of = |t: &MenuTarget, me: &Self| -> Option<PathBuf> {
            match t {
                MenuTarget::Selection => me.selected().map(|e| e.path.clone()),
                MenuTarget::Here => Some(cwd.clone()),
                MenuTarget::Path(p) => Some(p.clone()),
                MenuTarget::Drive(d) => d.mount.clone(),
            }
        };
        match action {
            Action::Open => match &target {
                MenuTarget::Selection => self.open(cx),
                MenuTarget::Drive(d) => self.open_drive(&d.clone(), cx),
                _ => {
                    if let Some(p) = path_of(&target, self) {
                        if p.is_dir() {
                            self.cd(p, None, cx);
                        } else if let Some(parent) = p.parent() {
                            let _ = open::that_detached(&p);
                            self.cd(parent.to_path_buf(), Some(p.clone()), cx);
                        }
                    }
                }
            },
            Action::Mount => {
                if let MenuTarget::Drive(d) = &target {
                    self.open_drive(&d.clone(), cx);
                }
            }
            Action::OpenTab => {
                if let Some(p) = path_of(&target, self).filter(|p| p.is_dir()) {
                    if self.tabs.len() < 9 {
                        self.remember();
                        self.tabs.push(Tab { cwd: p, keys: false });
                        self.active = self.tabs.len() - 1;
                        self.filter.clear();
                        self.load();
                    }
                }
            }
            Action::Terminal => {
                let dir = path_of(&target, self)
                    .map(|p| if p.is_dir() { p } else { p.parent().map(Path::to_path_buf).unwrap_or(p) })
                    .unwrap_or(cwd);
                if let Err(e) = fs::open_terminal(&dir) {
                    self.flash(e, true, cx);
                }
            }
            Action::Extract => {
                let archives: Vec<PathBuf> = self
                    .cur
                    .iter()
                    .filter(|e| self.targets().contains(&e.path) && fs::is_archive(e))
                    .map(|e| e.path.clone())
                    .collect();
                let dir = cwd.clone();
                self.marks.clear();
                self.run_job(format!("extracting {} archive(s)…", archives.len()), cx, move || {
                    let mut last = None;
                    for a in &archives {
                        last = Some(fs::extract(a, &dir)?);
                    }
                    let msg = match &last {
                        Some(p) => format!("extracted to {}", p.file_name().unwrap_or_default().to_string_lossy()),
                        None => "nothing to extract".into(),
                    };
                    Ok((msg, last.map(After::Select).unwrap_or(After::Nothing)))
                });
            }
            Action::Zip | Action::TarGz => {
                let ext = if action == Action::Zip { ".zip" } else { ".tar.gz" };
                let srcs = self.targets();
                let dir = cwd.clone();
                self.marks.clear();
                self.run_job(format!("compressing {} item(s)…", srcs.len()), cx, move || {
                    let out = fs::compress(&srcs, &dir, ext)?;
                    Ok((format!("created {}", out.file_name().unwrap_or_default().to_string_lossy()), After::Select(out)))
                });
            }
            Action::Copy => self.yank(Op::Copy, cx),
            Action::Cut => self.yank(Op::Cut, cx),
            Action::Share => {
                let paths: Vec<PathBuf> = match &target {
                    MenuTarget::Selection => self.targets(),
                    t => path_of(t, self).into_iter().collect(),
                };
                match fs::share_to_clipboard(&paths) {
                    Ok(()) => {
                        self.marks.clear();
                        self.flash(
                            format!("{} file(s) on the clipboard · ctrl+v in a browser, chat or mail app to attach", paths.len()),
                            false,
                            cx,
                        );
                    }
                    Err(e) => self.flash(e, true, cx),
                }
            }
            Action::Paste => {
                // "Paste into folder" on a selected folder pastes inside it.
                let into = match &target {
                    MenuTarget::Selection => self.selected().filter(|e| e.is_dir).map(|e| e.path.clone()),
                    _ => None,
                };
                match into {
                    Some(dir) => {
                        self.cd(dir, None, cx);
                        self.paste(cx);
                    }
                    None => self.paste(cx),
                }
            }
            Action::Rename => {
                if let Some(e) = self.selected() {
                    self.input = Some(Input::new(InputKind::Rename, e.name.clone()));
                }
            }
            Action::NewFolder => self.input = Some(Input::new(InputKind::NewFolder, String::new())),
            Action::Trash => self.trash(cx),
            Action::DeleteForever => self.ask_delete(cx),
            Action::EmptyTrash => {
                self.side = None;
                self.confirm = Some(Confirm::EmptyTrash);
                self.flash("empty the trash? deleted forever · y / n", true, cx);
            }
            Action::ToggleHidden => self.toggle_hidden(cx),
            Action::Theme => self.open_picker(cx),
            Action::CopyPath => {
                let paths: Vec<PathBuf> = match &target {
                    MenuTarget::Selection => self.targets(),
                    t => path_of(t, self).into_iter().collect(),
                };
                let text = paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.flash(format!("copied {} path(s)", paths.len()), false, cx);
            }
            Action::Pin | Action::Unpin => {
                if let Some(p) = path_of(&target, self) {
                    self.toggle_pin(p, cx);
                }
            }
            Action::Unmount | Action::Eject => {
                if let MenuTarget::Drive(d) = target {
                    if let Some(m) = &d.mount {
                        if self.cwd().starts_with(m) {
                            self.cd(fs::home(), None, cx);
                        }
                    }
                    let eject = action == Action::Eject;
                    let name = d.name.clone();
                    self.run_job(format!("{} {name}…", if eject { "ejecting" } else { "unmounting" }), cx, move || {
                        if eject {
                            fs::eject(&d.dev, &d.disk, d.mount.is_some())?;
                            Ok((format!("{name} can be removed safely"), After::Nothing))
                        } else {
                            fs::unmount(&d.dev)?;
                            Ok((format!("unmounted {name}"), After::Nothing))
                        }
                    });
                }
            }
        }
        cx.notify();
    }

    fn render_menu(&self, viewport: gpui::Size<Pixels>, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let menu = self.menu.as_ref()?;
        let (acc, on_acc) = self.accent.colors();
        let seps = menu.items.iter().filter(|i| i.sep).count() as f32;
        let h = menu.items.len() as f32 * MENU_ROW_H + seps * 9. + 12.;
        let vw = f32::from(viewport.width);
        let vh = f32::from(viewport.height);
        let mut x = f32::from(menu.pos.x);
        let mut y = f32::from(menu.pos.y);
        if x + MENU_W > vw - 8. {
            x = (vw - MENU_W - 8.).max(8.);
        }
        if y + h > vh - 8. {
            y = (y - h).max(8.);
        }
        Some(
            div()
                .id("menu")
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(MENU_W))
                .py(px(6.))
                .rounded(px(6.))
                .bg(theme::popup())
                .border_1()
                .border_color(theme::trail())
                .shadow(vec![gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.5),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                }])
                .text_size(px(12.))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.menu = None;
                    cx.notify();
                }))
                .children(menu.items.iter().enumerate().map(|(i, it)| {
                    let active = i == menu.sel;
                    let action = it.action;
                    let fg = if active { on_acc } else if it.danger { theme::danger() } else { theme::txt() };
                    div()
                        .when(it.sep, |d| d.pb(px(4.)).mb(px(4.)).border_b_1().border_color(theme::line()))
                        .child(
                            div()
                                .id(("menu-item", i))
                                .h(px(MENU_ROW_H))
                                .mx(px(6.))
                                .px(px(10.))
                                .rounded(px(4.))
                                .flex()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .when(active, |d| d.bg(if it.danger { theme::danger() } else { acc }))
                                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                    if *hovered {
                                        if let Some(m) = &mut this.menu {
                                            m.sel = i;
                                            cx.notify();
                                        }
                                    }
                                }))
                                .on_click(cx.listener(move |this, _, _, cx| this.run_menu_action(action, cx)))
                                .child(div().text_color(fg).child(it.label.clone()))
                                .child(div().text_color(if active { on_acc } else { theme::faint() }).child(it.key)),
                        )
                })),
        )
    }

    // -------------------------------------------------------- sidebar

    /// ctrl+a / v: mark everything in the current folder (again to clear).
    fn select_all(&mut self, cx: &mut Context<Self>) {
        if !self.cur.is_empty() && self.marks.len() == self.cur.len() {
            self.marks.clear();
            self.flash("selection cleared", false, cx);
        } else {
            self.marks = self.cur.iter().map(|e| e.path.clone()).collect();
            let n = self.marks.len();
            self.flash(format!("{n} selected · i for actions · esc to clear"), false, cx);
        }
    }

    fn side_len(&self) -> usize {
        self.pins.len() + 1 + self.drives.len()
    }

    /// The sidebar row at `i`: a pin, the trash, or a drive.
    fn side_target(&self, i: usize) -> Option<MenuTarget> {
        let np = self.pins.len();
        if i < np {
            Some(MenuTarget::Path(self.pins[i].clone()))
        } else if i == np {
            Some(MenuTarget::Path(fs::trash_dir()))
        } else {
            self.drives.get(i - np - 1).cloned().map(MenuTarget::Drive)
        }
    }

    /// b / ctrl+b: move keyboard focus to quick access, starting at the current folder.
    fn focus_sidebar(&mut self, cx: &mut Context<Self>) {
        let cwd = self.cwd().to_path_buf();
        let np = self.pins.len();
        let at = self
            .pins
            .iter()
            .position(|p| *p == cwd)
            .or_else(|| (cwd == fs::trash_dir()).then_some(np))
            .or_else(|| self.drives.iter().position(|d| d.mount.as_deref() == Some(cwd.as_path())).map(|i| np + 1 + i))
            .unwrap_or(0);
        self.side = Some(at);
        cx.notify();
    }

    fn side_open(&mut self, i: usize, cx: &mut Context<Self>) {
        self.side = None;
        match self.side_target(i) {
            Some(MenuTarget::Drive(d)) => self.open_drive(&d, cx),
            Some(MenuTarget::Path(p)) => {
                if p == fs::trash_dir() {
                    if crate::platform::TRASH_BROWSABLE {
                        let _ = std::fs::create_dir_all(&p);
                    }
                }
                if p.is_dir() || p == fs::trash_dir() {
                    self.cd(p, None, cx);
                } else {
                    self.flash(format!("{} no longer exists", p.display()), true, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    fn side_key(&mut self, key: &str, ch: Option<&str>, m: gpui::Modifiers, cx: &mut Context<Self>) {
        let Some(i) = self.side else { return };
        let n = self.side_len();
        let i = i.min(n - 1);
        self.message = None;
        match (key, ch) {
            ("escape", _) | ("right", _) | (_, Some("b")) | (_, Some("q")) => self.side = None,
            ("b", _) if m.control => self.side = None,
            ("down", _) | ("tab", _) | (_, Some("j")) => self.side = Some((i + 1) % n),
            ("up", _) | (_, Some("k")) => self.side = Some((i + n - 1) % n),
            ("home", _) | (_, Some("g")) => self.side = Some(0),
            ("end", _) | (_, Some("G")) => self.side = Some(n - 1),
            ("enter", _) | (_, Some("l")) | (_, Some("o")) => return self.side_open(i, cx),
            (_, Some("i")) => {
                if let Some(t) = self.side_target(i) {
                    // Just under the row: sidebar rows sit below a 30px header,
                    // drives below a second header after the trash row.
                    let top = self.scroll_cur.0.borrow().base_handle.bounds().origin.y - px(8.);
                    let extra = if i > self.pins.len() { 40.0 } else { 0.0 };
                    let y = top + px(30.0 + extra + (i + 1) as f32 * ROW_H + 2.0);
                    self.open_menu(t, point(px(24.), y), cx);
                    return;
                }
            }
            (_, Some("P")) | (_, Some("x")) | ("delete", _) => {
                if let Some(p) = self.pins.get(i).cloned() {
                    self.toggle_pin(p, cx);
                    let n = self.side_len();
                    self.side = Some(i.min(n - 1));
                }
            }
            (_, Some("K")) if i > 0 && i < self.pins.len() => {
                self.pins.swap(i, i - 1);
                self.side = Some(i - 1);
                self.save_config();
            }
            (_, Some("J")) if i + 1 < self.pins.len() => {
                self.pins.swap(i, i + 1);
                self.side = Some(i + 1);
                self.save_config();
            }
            _ => {}
        }
        cx.notify();
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cwd = self.cwd().to_path_buf();
        let header = |t: &'static str| {
            div().h(px(30.)).px(px(12.)).flex().items_end().pb(px(6.)).text_size(px(11.)).text_color(theme::faint()).child(t)
        };
        let (acc, on_acc) = self.accent.colors();
        let side = self.side;
        let np = self.pins.len();
        let row = move |id: SharedString, active: bool, ix: usize| {
            let focused = side == Some(ix);
            div()
                .id(id)
                .h(px(ROW_H))
                .px(px(12.))
                .flex()
                .items_center()
                .gap_3()
                .cursor_pointer()
                .map(|d| {
                    if focused {
                        d.bg(acc)
                    } else if active {
                        d.bg(theme::trail())
                    } else {
                        d.hover(|s| s.bg(theme::hover()))
                    }
                })
        };
        let fg = move |ix: usize, c: Rgba| if side == Some(ix) { on_acc } else { c };

        let pins = self.pins.iter().enumerate().map(|(i, p)| {
            let active = cwd == *p;
            let exists = p.is_dir();
            let path = p.clone();
            let path2 = p.clone();
            row(SharedString::from(format!("pin-{i}")), active, i)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.side = None;
                    if path.is_dir() {
                        this.cd(path.clone(), None, cx);
                    } else {
                        this.flash(format!("{} no longer exists", path.display()), true, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.open_menu(MenuTarget::Path(path2.clone()), ev.position, cx);
                    }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(fg(i, if !exists { theme::faint() } else if active { theme::txt() } else { theme::txt2() }))
                        .child(pin_label(p)),
                )
        });
        let pins: Vec<_> = pins.collect();
        let pins: Vec<_> = pins
            .into_iter()
            .zip(self.pins.iter())
            .map(|(el, p)| self.drop_zone(el, DropTarget::Dir(p.clone()), true, cx))
            .collect();

        let trash = fs::trash_dir();
        let trash_active = cwd == trash;
        let trash_row = row("pin-trash".into(), trash_active, np)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.side = None;
                let t = fs::trash_dir();
                if crate::platform::TRASH_BROWSABLE {
                    let _ = std::fs::create_dir_all(&t);
                }
                this.cd(t, None, cx);
            }))
            .child(div().flex_1().text_color(fg(np, theme::danger())).child("Trash"));
        let trash_row = self.drop_zone(trash_row, DropTarget::Trash, true, cx);

        let drives = self.drives.iter().enumerate().map(|(i, d)| {
            let active = d.mount.as_deref() == Some(cwd.as_path());
            let d1 = d.clone();
            let d2 = d.clone();
            let d3 = d.clone();
            let mounted = d.mount.is_some();
            let ix = np + 1 + i;
            row(SharedString::from(format!("drive-{i}")), active, ix)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.side = None;
                    this.open_drive(&d1, cx)
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.open_menu(MenuTarget::Drive(d2.clone()), ev.position, cx);
                    }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(fg(ix, if !mounted { theme::dim() } else if active { theme::txt() } else { theme::txt2() }))
                        .child(d.name.clone()),
                )
                .child(div().flex_none().text_color(fg(ix, theme::faint())).child(match d.free {
                    Some(f) => fs::short_size(f),
                    None => "mount".into(),
                }))
                .when(d.removable, |el| {
                    el.child(
                        div()
                            .id(("eject", i))
                            .flex_none()
                            .px(px(4.))
                            .rounded(px(3.))
                            .text_color(theme::dim())
                            .hover(|s| s.text_color(theme::txt()).bg(theme::line()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.menu = Some(Menu { items: vec![], sel: 0, pos: point(px(0.), px(0.)), target: MenuTarget::Drive(d3.clone()) });
                                this.run_menu_action(Action::Eject, cx);
                            }))
                            .child("⏏"),
                    )
                })
        });

        let drives: Vec<_> = drives.collect();
        let drives: Vec<_> = drives
            .into_iter()
            .zip(self.drives.iter())
            .map(|(el, d)| match &d.mount {
                Some(m) => self.drop_zone(el, DropTarget::Dir(m.clone()), true, cx).into_any_element(),
                None => el.into_any_element(),
            })
            .collect();
        div()
            .id("sidebar")
            .w(px(SIDEBAR_W))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(theme::line())
            .overflow_y_scroll()
            .child(header("QUICK ACCESS"))
            .children(pins)
            .child(trash_row)
            .child(div().h(px(10.)))
            .child(header("DRIVES"))
            .when(self.drives.is_empty(), |d| d.child(div().px(px(12.)).text_color(theme::faint()).child("scanning…")))
            .children(drives)
    }
}

fn pin_label(p: &Path) -> String {
    if p == fs::home() {
        return "Home".into();
    }
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

// ---------------------------------------------------------------- theme picker

impl Explorer {
    fn open_picker(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        self.picker = Some(Picker { sel: theme::index(), original: theme::index(), original_accent: self.accent });
        cx.notify();
    }

    fn picker_preview(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.picker {
            p.sel = ix;
            theme::set(ix);
            // A theme brings its own accent; a manual accent would fight it.
            self.accent = Accent::Theme;
            cx.notify();
        }
    }

    fn picker_close(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(p) = self.picker.take() else { return };
        if keep {
            theme::set(p.sel);
            self.accent = Accent::Theme;
            self.save_config();
            self.apply_icon(cx);
            self.flash(format!("theme: {}", theme::THEMES[p.sel].name), false, cx);
        } else {
            theme::set(p.original);
            self.accent = p.original_accent;
        }
        cx.notify();
    }

    /// Put the icon matching the setting (and theme, for auto) into the icon theme.
    fn apply_icon(&self, cx: &mut Context<Self>) {
        // Only freedesktop systems have a user icon theme; Windows / macOS use the bundled icon.
        if !cfg!(all(unix, not(target_os = "macos"))) {
            return;
        }
        let light = self.icon.light(theme::cur().light);
        cx.background_executor()
            .spawn(async move {
                let _ = crate::icon::install(light);
            })
            .detach();
    }

    fn set_icon_mode(&mut self, mode: IconMode, cx: &mut Context<Self>) {
        self.icon = mode;
        self.save_config();
        self.apply_icon(cx);
        let which = if mode == IconMode::Auto {
            format!("auto (now {})", if mode.light(theme::cur().light) { "light" } else { "dark" })
        } else {
            mode.name().to_string()
        };
        self.flash(format!("app icon: {which}"), false, cx);
    }

    fn picker_key(&mut self, key: &str, ch: Option<&str>, cx: &mut Context<Self>) {
        let Some(p) = &self.picker else { return };
        let n = theme::THEMES.len();
        let sel = p.sel;
        match (key, ch) {
            ("escape", _) | (_, Some("q")) | (_, Some("C")) => self.picker_close(false, cx),
            ("enter", _) | (_, Some("l")) => self.picker_close(true, cx),
            ("down", _) | ("tab", _) | (_, Some("j")) => self.picker_preview((sel + 1) % n, cx),
            ("up", _) | (_, Some("k")) => self.picker_preview((sel + n - 1) % n, cx),
            (_, Some("i")) => self.set_icon_mode(self.icon.next(), cx),
            _ => {}
        }
    }

    fn render_picker(&self, viewport: gpui::Size<Pixels>, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let p = self.picker.as_ref()?;
        let (acc, on_acc) = self.accent.colors();
        let w = 330.0;
        let h = theme::THEMES.len() as f32 * 30.0 + 110.0;
        let x = (f32::from(viewport.width) - w) / 2.0;
        let y = ((f32::from(viewport.height) - h) / 2.0).max(16.0);
        Some(
            div()
                .id("picker")
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .p(px(8.))
                .rounded(px(8.))
                .bg(theme::popup())
                .border_1()
                .border_color(theme::trail())
                .shadow(vec![gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.45),
                    offset: point(px(0.), px(12.)),
                    blur_radius: px(32.),
                    spread_radius: px(0.),
                }])
                .text_size(px(12.))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| this.picker_close(false, cx)))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .px(px(10.))
                        .pt(px(4.))
                        .pb(px(10.))
                        .text_size(px(11.))
                        .text_color(theme::faint())
                        .child("THEME")
                        .child("j k preview · ⏎ keep · esc cancel"),
                )
                .children(theme::THEMES.iter().enumerate().map(|(i, t)| {
                    let active = i == p.sel;
                    div()
                        .id(("theme", i))
                        .h(px(30.))
                        .px(px(10.))
                        .rounded(px(5.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .cursor_pointer()
                        .when(active, |d| d.bg(acc))
                        .when(!active, |d| d.hover(|s| s.bg(theme::hover())))
                        .on_hover(cx.listener(move |this, h: &bool, _, cx| {
                            if *h && this.picker.as_ref().is_some_and(|p| p.sel != i) {
                                this.picker_preview(i, cx);
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.picker_preview(i, cx);
                            this.picker_close(true, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .rounded(px(4.))
                                .overflow_hidden()
                                .border_1()
                                .border_color(theme::line())
                                .children(t.swatches().into_iter().map(|c| div().w(px(12.)).h(px(16.)).bg(c))),
                        )
                        .child(div().flex_1().text_color(if active { on_acc } else { theme::txt() }).child(t.name))
                        .when(t.light, |d| d.child(div().text_color(if active { on_acc } else { theme::faint() }).child("light")))
                }))
                .child(
                    // App icon: auto follows light / dark themes.
                    div()
                        .mt(px(8.))
                        .pt(px(10.))
                        .px(px(10.))
                        .pb(px(4.))
                        .border_t_1()
                        .border_color(theme::line())
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(div().flex_1().text_size(px(11.)).text_color(theme::faint()).child("APP ICON  i"))
                        .children(IconMode::ALL.into_iter().map(|m| {
                            let on = self.icon == m;
                            div()
                                .id(m.name())
                                .px(px(10.))
                                .py(px(3.))
                                .rounded(px(4.))
                                .cursor_pointer()
                                .map(|d| if on { d.bg(acc).text_color(on_acc) } else { d.bg(theme::hover()).text_color(theme::txt2()).hover(|s| s.bg(theme::line())) })
                                .on_click(cx.listener(move |this, _, _, cx| this.set_icon_mode(m, cx)))
                                .child(m.name())
                        })),
                )
                .child(div().h(px(4.))),
        )
    }
}

// ---------------------------------------------------------------- guide (? / F1)

const GUIDE: &[(&str, &[(&str, &str)])] = &[
    (
        "MOVE AROUND",
        &[
            ("j k  ↓ ↑", "down / up"),
            ("l  ⏎  →", "open folder or file"),
            ("h  ⌫  ←", "go to parent folder"),
            ("gg  G", "first / last item"),
            ("^d  ^u", "half page down / up"),
            ("H  ~", "home folder"),
            ("g …", "go to: h home · d downloads"),
            ("", "D documents · p pictures"),
            ("", "v videos · m music · t trash"),
        ],
    ),
    (
        "SELECT",
        &[
            ("space", "mark / unmark item"),
            ("^a  v", "select all (again: none)"),
            ("esc", "clear selection"),
            ("/", "filter by name"),
        ],
    ),
    (
        "FILES",
        &[
            ("i", "actions menu (right-click)"),
            ("y", "copy"),
            ("m  d", "move"),
            ("p", "paste here"),
            ("r", "rename"),
            ("n", "new folder"),
            ("x  del", "delete (to trash)"),
            ("X  ⇧del", "delete permanently"),
            ("drag", "onto a folder, pin, tab or trash"),
            ("", "same drive moves, other copies"),
            ("^ / ⇧", "while dropping: copy / move"),
            ("esc", "cancel a running copy"),
        ],
    ),
    (
        "QUICK ACCESS",
        &[
            ("b  ^b", "focus the sidebar"),
            ("j k", "move through pins & drives"),
            ("⏎", "open"),
            ("i", "menu (unpin, eject…)"),
            ("J K", "reorder pin"),
            ("x", "unpin"),
            ("P", "pin current folder"),
            ("esc", "back to files"),
        ],
    ),
    (
        "VIEW",
        &[
            (".  ^h", "show / hide hidden files"),
            ("s  S", "sort by · reverse"),
            ("C", "theme picker"),
            ("a", "accent colour"),
            ("^r  F5", "reload"),
        ],
    ),
    (
        "TABS & APP",
        &[
            ("t", "new tab"),
            ("1–9  tab", "switch tab"),
            ("q  ^w", "close tab"),
            ("^q", "quit"),
            ("?  F1", "this Keys tab (q closes)"),
        ],
    ),
];

impl Explorer {
    fn on_keys_tab(&self) -> bool {
        self.tabs[self.active].keys
    }

    /// ? / F1: switch to the Keys tab, opening it if needed.
    fn open_keys(&mut self, cx: &mut Context<Self>) {
        self.pending_g = false;
        self.side = None;
        self.menu = None;
        match self.tabs.iter().position(|t| t.keys) {
            Some(i) => self.switch_tab(i, cx),
            None => {
                self.remember();
                let cwd = self.cwd().to_path_buf();
                self.tabs.push(Tab { cwd, keys: true });
                self.active = self.tabs.len() - 1;
                self.help_scroll.set_offset(point(px(0.), px(0.)));
            }
        }
        cx.notify();
    }

    fn keys_tab_key(&mut self, key: &str, ch: Option<&str>, m: gpui::Modifiers, help: bool, window: &mut Window, cx: &mut Context<Self>) {
        let h = self.help_scroll.clone();
        let max = h.max_offset().height;
        let at = -h.offset().y;
        let page = (h.bounds().size.height - px(60.)).max(px(40.));
        let to = |y: Pixels| h.set_offset(point(px(0.), -y.clamp(px(0.), max)));
        if m.control {
            match key {
                "d" => to(at + page),
                "u" => to(at - page),
                "w" => return self.close_tab(cx),
                "q" => return window.remove_window(),
                _ => {}
            }
            return cx.notify();
        }
        if help || key == "escape" || ch == Some("q") {
            return self.close_tab(cx);
        }
        match key {
            "down" => to(at + px(40.)),
            "up" => to(at - px(40.)),
            "pagedown" | "space" => to(at + page),
            "pageup" => to(at - page),
            "home" => to(px(0.)),
            "end" => to(max),
            "tab" => {
                let n = self.tabs.len();
                let i = if m.shift { (self.active + n - 1) % n } else { (self.active + 1) % n };
                return self.switch_tab(i, cx);
            }
            _ => match ch {
                Some("j") => to(at + px(40.)),
                Some("k") => to(at - px(40.)),
                Some("g") => to(px(0.)),
                Some("G") => to(max),
                Some("t") => return self.new_tab(cx),
                Some(d) if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() && d != "0" => {
                    return self.switch_tab(d.parse::<usize>().unwrap() - 1, cx);
                }
                _ => {}
            },
        }
        cx.notify();
    }

    fn ask_delete(&mut self, cx: &mut Context<Self>) {
        let t = self.targets();
        if t.is_empty() || self.busy {
            return;
        }
        let what = match t.as_slice() {
            [one] => format!("“{}”", one.file_name().unwrap_or_default().to_string_lossy()),
            many => format!("{} items", many.len()),
        };
        self.side = None;
        self.confirm = Some(Confirm::Delete(t));
        self.flash(format!("delete {what} forever? can't be undone · y / n"), true, cx);
    }

    fn run_confirm(&mut self, c: Confirm, cx: &mut Context<Self>) {
        self.marks.clear();
        match c {
            Confirm::Delete(paths) => {
                // Land on the nearest row that survives.
                if let Some(next) = self
                    .cur
                    .iter()
                    .skip(self.sel)
                    .find(|e| !paths.contains(&e.path))
                    .or_else(|| self.cur.iter().take(self.sel).rev().find(|e| !paths.contains(&e.path)))
                    .map(|e| e.path.clone())
                {
                    let cwd = self.cwd().to_path_buf();
                    self.cursor.insert(cwd, next);
                }
                self.run_job(format!("deleting {} item(s)…", paths.len()), cx, move || {
                    let n = fs::delete_forever(&paths)?;
                    Ok((format!("deleted {n} permanently"), After::Nothing))
                });
            }
            Confirm::EmptyTrash => {
                self.run_job("emptying trash…".into(), cx, move || {
                    let n = fs::empty_trash()?;
                    Ok((format!("trash emptied · {n} item(s) deleted"), After::Nothing))
                });
            }
        }
    }

    fn keys_view(&self, viewport: gpui::Size<Pixels>) -> impl IntoElement {
        let (acc, _) = self.accent.colors();
        let section = |title: &'static str, rows: &'static [(&'static str, &'static str)]| {
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(div().pb(px(4.)).text_size(px(11.)).text_color(theme::faint()).child(title))
                .children(rows.iter().map(|(k, l)| {
                    div()
                        .flex()
                        .gap(px(12.))
                        .child(div().w(px(84.)).flex_none().text_color(acc).child(*k))
                        .child(div().flex_1().min_w_0().truncate().text_color(theme::txt2()).child(*l))
                }))
        };
        // As many columns as fit, sections split to keep them even.
        let inner = (f32::from(viewport.width) - 80.0).min(1100.0);
        let groups: &[&[usize]] = if inner >= 3.0 * 300.0 + 72.0 {
            &[&[0, 1], &[2, 3], &[4, 5]]
        } else if inner >= 2.0 * 280.0 + 36.0 {
            &[&[0, 1, 4], &[2, 3, 5]]
        } else {
            &[&[0, 1, 2, 3, 4, 5]]
        };
        let columns = groups.iter().map(|g| {
            div().flex_1().min_w_0().flex().flex_col().gap(px(26.)).children(g.iter().map(|&i| section(GUIDE[i].0, GUIDE[i].1)))
        });
        div()
            .id("keys-tab")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.help_scroll)
            .text_size(px(12.))
            .child(
                div()
                    .mx_auto()
                    .w(px(inner))
                    .py(px(30.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .justify_between()
                            .items_end()
                            .pb(px(26.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .child(div().text_size(px(15.)).text_color(theme::txt()).child("Flux keys"))
                                    .child(div().text_color(theme::dim()).child("Everything works from the keyboard. Right-click works too. ^ means Ctrl.")),
                            )
                            .child(div().text_color(theme::faint()).child("j k scroll · q close")),
                    )
                    .child(div().flex().gap(px(36.)).children(columns)),
            )
    }
}

// ---------------------------------------------------------------- picker mode

impl Explorer {
    /// Enter in picker mode: choose the file(s) / folder, or save here.
    fn pick_enter(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &self.pick else { return };
        let cwd = self.cwd().to_path_buf();
        let sel = self.selected().cloned();
        if let Some(name) = p.save.clone() {
            let dest = cwd.join(&name);
            if dest.is_dir() {
                return self.flash(format!("“{name}” is a folder · r to change the name"), true, cx);
            }
            if dest.exists() && self.replace_armed.as_ref() != Some(&dest) {
                self.replace_armed = Some(dest);
                return self.flash(format!("“{name}” already exists · ⏎ again to replace"), true, cx);
            }
            return self.pick_finish(vec![dest], cx);
        }
        if p.directory {
            let dir = match sel {
                Some(e) if e.is_dir => e.path,
                _ => cwd,
            };
            return self.pick_finish(vec![dir], cx);
        }
        if p.multiple && !self.marks.is_empty() {
            let mut files: Vec<PathBuf> = self.marks.iter().filter(|m| !m.is_dir()).cloned().collect();
            if files.is_empty() {
                return self.flash("only folders are marked · mark files with space", true, cx);
            }
            files.sort();
            return self.pick_finish(files, cx);
        }
        match sel {
            Some(e) if e.is_dir => self.cd(e.path, None, cx),
            Some(e) => self.pick_finish(vec![e.path], cx),
            None => {}
        }
    }

    fn cycle_pick_filter(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.pick {
            p.cycle_filter();
            let name = p.active_filter().map(|f| f.name.clone()).unwrap_or_else(|| "All files".into());
            self.remember();
            self.load();
            self.flash(format!("showing: {name}"), false, cx);
        }
    }

    fn pick_finish(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let Some(p) = &self.pick else { return };
        let text: String = paths.iter().map(|p| format!("{}\n", p.display())).collect();
        match std::fs::write(&p.out, text) {
            Ok(()) => cx.quit(),
            Err(e) => self.flash(format!("can't write result: {e}"), true, cx),
        }
    }

    fn pick_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.pick.as_ref().unwrap();
        let (acc, on_acc) = self.accent.colors();
        let save = p.save.is_some();
        let label = if save {
            "Save"
        } else if p.directory {
            "Choose folder"
        } else if p.multiple && !self.marks.is_empty() {
            "Choose marked"
        } else {
            "Choose"
        };
        let editing = self.input.as_ref().is_some_and(|i| i.kind == InputKind::SaveName);
        let hint = if save && editing {
            "⏎ save · ↑↓ files · esc browse folders"
        } else if save {
            "r edit name · → open folder · ⏎ save here · esc cancel"
        } else if p.directory {
            "→ open folder · ⏎ choose · esc cancel"
        } else if p.multiple {
            "space mark · ⏎ choose · esc cancel"
        } else {
            "⏎ choose · esc cancel"
        };
        let button = |id: &'static str, text: &'static str, primary: bool| {
            div()
                .id(id)
                .px(px(18.))
                .py(px(6.))
                .rounded(px(5.))
                .cursor_pointer()
                .map(|d| if primary { d.bg(acc).text_color(on_acc) } else { d.bg(theme::hover()).text_color(theme::txt2()).hover(|s| s.bg(theme::line())) })
                .child(text)
        };
        div()
            .h(px(48.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(14.))
            .px(px(16.))
            .bg(theme::chrome())
            .border_t_1()
            .border_color(theme::line())
            .text_size(px(12.))
            .child(div().flex_none().text_color(theme::txt()).child(if save { "Name".to_string() } else { p.title.clone() }))
            .when_some(p.save.clone(), |d, name| {
                d.child(
                    div()
                        .id("save-name")
                        .flex_none()
                        .min_w(px(260.))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(5.))
                        .bg(theme::bg())
                        .border_1()
                        .border_color(theme::trail())
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.input = Some(Input::new(InputKind::SaveName, name.clone()));
                            cx.notify();
                        }))
                        .map(|d| match self.input.as_ref().filter(|i| i.kind == InputKind::SaveName) {
                            Some(i) => d.border_color(acc).child(i.field.render(theme::txt(), acc, on_acc, acc)),
                            None => d.child(div().text_color(theme::txt()).child(p.save.clone().unwrap_or_default())),
                        }),
                )
            })
            .child(div().flex_1().min_w_0().truncate().text_color(theme::faint()).child(hint))
            .when(!p.filters.is_empty(), |d| {
                let name = p.active_filter().map(|f| f.name.clone()).unwrap_or_else(|| "All files".into());
                d.child(
                    div()
                        .id("pick-filter")
                        .flex_none()
                        .max_w(px(260.))
                        .flex()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(theme::trail())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::hover()))
                        .on_click(cx.listener(|this, _, _, cx| this.cycle_pick_filter(cx)))
                        .child(div().flex_none().text_color(theme::faint()).child("type"))
                        .child(div().min_w_0().truncate().text_color(theme::txt()).child(name))
                        .child(div().flex_none().text_color(theme::dim()).child("f ▾")),
                )
            })
            .child(button("pick-cancel", "Cancel", false).on_click(cx.listener(|_, _, _, cx| cx.quit())))
            .child(button("pick-ok", label, true).on_click(cx.listener(|this, _, _, cx| this.pick_enter(cx))))
    }
}

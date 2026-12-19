// Release builds on Windows are GUI apps: no console window behind Flux.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
mod fs;
mod icon;
mod platform;
#[cfg(target_os = "linux")]
mod portal;
mod textfield;
mod theme;

use std::path::PathBuf;

use gpui::{App, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};

const USAGE: &str = "usage:
  flux [DIR]                    open the file explorer
  flux --pick --out FILE [--multiple] [--directory] [--save NAME] [--title TEXT]
       [--filter 'NAME<US>g:*.png<RS>m:image/*' ...] [--filter-current N] [DIR]
                                file-picker window; chosen paths go to FILE, one per line
  flux --portal                 run the xdg-desktop-portal FileChooser backend
  flux --version";

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut dir: Option<PathBuf> = None;
    let mut pick = false;
    let (mut multiple, mut directory) = (false, false);
    let (mut save, mut out, mut title) = (None, None, None);
    let mut filters: Vec<fs::FileFilter> = vec![];
    let mut filter_current: Option<usize> = None;
    while let Some(a) = args.next() {
        match a.to_str() {
            #[cfg(target_os = "linux")]
            Some("--portal") => {
                if let Err(e) = portal::run() {
                    eprintln!("flux portal: {e}");
                    std::process::exit(1);
                }
                return;
            }
            Some("--pick") => pick = true,
            Some("--multiple") => multiple = true,
            Some("--directory") => directory = true,
            Some("--save") => save = args.next().map(|s| s.to_string_lossy().into_owned()),
            Some("--out") => out = args.next().map(PathBuf::from),
            Some("--title") => title = args.next().map(|s| s.to_string_lossy().into_owned()),
            Some("--filter") => filters.extend(args.next().and_then(|s| fs::FileFilter::decode(&s.to_string_lossy()))),
            Some("--filter-current") => filter_current = args.next().and_then(|s| s.to_str()?.parse().ok()),
            Some("-V" | "--version") => {
                println!("flux {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            // Old macOS versions pass a process serial number to apps opened from Finder.
            Some(s) if s.starts_with("-psn_") => {}
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return;
            }
            _ => dir = Some(PathBuf::from(a)),
        }
    }
    let start = dir.and_then(|p| p.canonicalize().ok()).filter(|p| p.is_dir()).unwrap_or_else(fs::home);

    let pick = if pick {
        let Some(out) = out else {
            eprintln!("--pick needs --out FILE\n{USAGE}");
            std::process::exit(2);
        };
        let title = title.unwrap_or_else(|| {
            if save.is_some() {
                "Save file".into()
            } else if directory {
                "Choose folder".into()
            } else if multiple {
                "Open files".into()
            } else {
                "Open file".into()
            }
        });
        // Start on the app's chosen filter, else the first one.
        let filter = if filters.is_empty() { None } else { Some(filter_current.unwrap_or(0).min(filters.len() - 1)) };
        Some(app::PickOpts { title, multiple, directory, save, out, filters, filter })
    } else {
        None
    };

    Application::new().run(move |cx: &mut App| {
        theme::init_font(&cx.text_system().all_font_names());
        let picking = pick.is_some();
        let (mut w, mut h): (f32, f32) = if picking { (1100., 680.) } else { (1280., 800.) };
        // Never open larger than the screen (small laptops, high scaling): macOS and
        // some compositors squeeze an oversized window and the drawing goes wrong.
        if let Some(d) = cx.primary_display() {
            let screen = d.bounds().size;
            w = w.min(f32::from(screen.width) * 0.92);
            h = h.min(f32::from(screen.height) * 0.88);
        }
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        let title = match &pick {
            Some(p) => format!("{} — Flux", p.title),
            None => "Flux".into(),
        };
        let mut pick = pick;
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions { title: Some(title.into()), ..Default::default() }),
                // A separate class so the window manager can float picker dialogs.
                app_id: Some(if picking { "flux-picker" } else { "flux" }.into()),
                window_min_size: Some(size(px(w.min(900.)), px(h.min(500.)))),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| app::Explorer::new(start.clone(), pick.take(), window, cx)),
        )
        .unwrap();
        cx.activate(true);
        // Closing the picker window counts as cancel.
        if picking {
            cx.on_window_closed(|cx| cx.quit()).detach();
        }
    });
}

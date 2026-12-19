<p align="center">
  <img src="docs/social-preview.png" alt="Flux: a keyboard-first file explorer with Miller columns" width="100%">
</p>

<p align="center">
  <a href="https://github.com/softpixel-in/flux-explorer/actions/workflows/build.yml"><img src="https://github.com/softpixel-in/flux-explorer/actions/workflows/build.yml/badge.svg" alt="build"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-ff5a1f" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS-262626" alt="Linux, Windows, macOS">
  <img src="https://img.shields.io/badge/Rust-2024-262626?logo=rust&logoColor=white" alt="Rust 2024">
  <img src="https://img.shields.io/badge/UI-GPUI-262626" alt="GPUI">
</p>

<p align="center">
  <b>Flux</b> is a fast, keyboard-first file explorer built around Miller columns.<br>
  Parent, current and preview side by side; vim keys everywhere; a right-click menu on <code>i</code>.
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#keys">Keys</a> ·
  <a href="#install">Install</a> ·
  <a href="#linux-system-file-picker">File picker</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#platforms">Platforms</a>
</p>

<br>

<p align="center">
  <img src="docs/screenshots/hero.png" alt="Flux browsing a wallpapers folder with an image preview" width="100%">
</p>

## Features

- **Miller columns.** Grandparent, parent and current folder next to a live preview, so you always see where you are and what is next. Your home folder is the root of the trail.
- **Previews.** Images with dimensions, text and code with line numbers, folder contents, and file details (size, date, permissions, owner, type).
- **Keyboard first.** `h j k l`, `gg` / `G`, half-page jumps with `Ctrl+d` / `Ctrl+u`, `g` jumps to common folders, `/` filters as you type. Every key is listed in the built-in Keys tab (`?`).
- **Actions menu.** Press `i` or right-click: open in terminal, extract, compress to `.zip` / `.tar.gz`, copy, move, share, rename, copy path, pin, delete to trash or permanently.
- **Drag and drop.** Drag files (or everything marked) onto a folder, a Quick Access pin, a drive, a tab or the trash, or drop files in from other apps. Like other file managers, the same drive moves and another drive copies; hold `Ctrl` to copy or `Shift` to move.
- **Progress you can cancel.** Copies and moves run in the background with a progress bar, speed and time left in the status bar; `Esc` cancels without leaving half-written files.
- **Quick Access and drives.** Pin folders to the sidebar, reorder them from the keyboard, and see drives appear and mount as soon as they are plugged in, with one-key eject.
- **Themes.** Twelve palettes, including two light ones, with live preview and per-theme file colours. Accent colours and a light or dark app icon to match.
- **Tabs.** Up to nine tabs, switched with `1`-`9` or `Tab`.
- **System file picker (Linux).** Flux can replace the Open / Save dialog of other apps through xdg-desktop-portal, with file-type filters and a real name field.

### Previews

<img src="docs/screenshots/code.png" alt="Source file preview with line numbers" width="100%">

### Actions menu on `i`

Select everything with `Ctrl+A`, press `i`, and act on all of it at once.

<img src="docs/screenshots/menu.png" alt="Actions menu for four selected items" width="100%">

### Themes

Press `C` for the theme panel. Moving through it recolours the whole app as you go; `Enter` keeps, `Esc` puts the old one back. The panel also switches the app icon between auto, dark and light.

<img src="docs/screenshots/themes.png" alt="Tokyo Night, Catppuccin, Gruvbox and Flexoki Light themes" width="100%">

<details>
<summary>Theme panel</summary>
<br>
<img src="docs/screenshots/themes-panel.png" alt="Theme panel with live preview" width="100%">
</details>

Included: Matte Black, Tokyo Night, Catppuccin, Gruvbox, Everforest, Kanagawa, Nord, Rose Pine, Osaka Jade, Ristretto, Catppuccin Latte, Flexoki Light.

### Keys tab

<img src="docs/screenshots/keys.png" alt="Keys tab listing every shortcut" width="100%">

## Keys

| Move | | Files | | View and app | |
|---|---|---|---|---|---|
| `j` `k` | down / up | `i` | actions menu | `/` | filter by name |
| `l` `Enter` | open | `y` | copy | `.` | hidden files |
| `h` | parent folder | `m` | move | `s` `S` | sort, reverse |
| `gg` `G` | first / last | `p` | paste | `C` | themes |
| `H` `~` | home | `r` | rename | `t` | new tab |
| `g` + key | go to folder | `n` | new folder | `1`-`9` | switch tab |
| `b` | Quick Access | `x` | delete to trash | `?` `F1` | Keys tab |
| `Space` | mark | `X` | delete permanently | `Ctrl+Q` | quit |
| `Ctrl+A` | select all | `P` | pin folder | `Esc` | clear |

## Install

Download the package for your system from the [latest release](https://github.com/softpixel-in/flux-explorer/releases/latest).

| System | Download | Install |
|---|---|---|
| Linux x86_64 | `flux-<version>-linux-x86_64.tar.gz` | Extract, then run `./install.sh` (installs to `~/.local`, no sudo; `--system` for `/usr/local`, `--file-picker` to register the file picker, `--uninstall` to remove) |
| Windows 10 / 11 | `Flux-<version>-windows-x64-setup.exe` | Run the installer. Per-user by default; optional desktop shortcut and "Open in Flux" folder menu. A portable `.zip` is also provided. |
| macOS 11+ | `Flux-<version>-macos-universal.dmg` | Open it and drag Flux to Applications. Runs natively on Apple Silicon and Intel. |

**macOS, first launch.** Flux is not notarized by Apple (that needs a paid developer account), so the first launch shows "Apple could not verify Flux is free of malware". Click **Done**, open **System Settings > Privacy & Security**, scroll to the message about Flux and click **Open Anyway**, then confirm. This is needed once. Or run `xattr -dr com.apple.quarantine /Applications/Flux.app` in Terminal.

**Windows.** SmartScreen may warn once because the installer is not code-signed yet: **More info**, then **Run anyway**.

Development builds of every commit are attached to each [build run](https://github.com/softpixel-in/flux-explorer/actions/workflows/build.yml) under Artifacts.

### Build from source

```sh
git clone https://github.com/softpixel-in/flux-explorer.git
cd flux-explorer
cargo build --release
./target/release/flux            # or: flux ~/Downloads
```

Packaging scripts live in [`packaging/`](packaging).

<details>
<summary>Linux build and runtime dependencies</summary>

<br>

Build (Debian / Ubuntu names):

```sh
sudo apt install pkg-config clang libfontconfig1-dev libfreetype-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libvulkan-dev libx11-xcb-dev libxcb1-dev
```

Runtime, all optional:

| Tool | Used for |
|---|---|
| `bsdtar` (libarchive) | extract and compress |
| `udisksctl` (udisks2) | mounting and ejecting drives |
| `wl-copy` or `xclip` | Share |

</details>

Rust 2024 edition (stable). The UI font is Geist Mono when installed, otherwise the first available of JetBrains Mono, SF Mono, Menlo, Cascadia Mono, Consolas, DejaVu Sans Mono.

## Linux system file picker

Flux ships an xdg-desktop-portal FileChooser backend, so the Open and Save dialogs of browsers, Electron apps and GTK apps can open Flux instead.

<img src="docs/screenshots/picker.png" alt="Flux as a Save dialog with a name field and a PDF filter" width="100%">

<details>
<summary>Set it up</summary>

<br>

1. D-Bus service, `~/.local/share/dbus-1/services/org.freedesktop.impl.portal.desktop.flux.service`:

   ```ini
   [D-BUS Service]
   Name=org.freedesktop.impl.portal.desktop.flux
   Exec=/path/to/flux --portal
   ```

2. Portal file, `~/.local/share/xdg-desktop-portal/portals/flux.portal`:

   ```ini
   [portal]
   DBusName=org.freedesktop.impl.portal.desktop.flux
   Interfaces=org.freedesktop.impl.portal.FileChooser;
   ```

3. Prefer it, in `~/.config/xdg-desktop-portal/<desktop>-portals.conf`:

   ```ini
   [preferred]
   org.freedesktop.impl.portal.FileChooser=flux
   ```

4. `systemctl --user restart xdg-desktop-portal`

Firefox-based browsers also need `widget.use-xdg-desktop-portal.file-picker = 1`; GTK apps need `GTK_USE_PORTAL=1` (GTK 3) or `GDK_DEBUG=portals` (GTK 4).

In the picker: `Enter` chooses, `Space` marks several files, `f` switches the file type, `Esc` cancels. Save dialogs open in the name field with the name selected up to the extension.

</details>

## Configuration

Settings are saved automatically to a plain text file:

| System | Location |
|---|---|
| Linux | `~/.config/flux/config` |
| macOS | `~/Library/Application Support/flux/config` |
| Windows | `%APPDATA%\flux\config` |

```ini
theme = matte-black      # tokyo-night, catppuccin, gruvbox, everforest, kanagawa, nord,
                         # rose-pine, osaka-jade, ristretto, catppuccin-latte, flexoki-light
accent = theme           # or orange, blue, green, violet, pink, yellow, mono
hidden = false           # show hidden files
icon = auto              # app icon: auto (follows light/dark themes), dark, light
pins = set
pin = /home/you/Projects # Quick Access, in order
```

## Platforms

| System | Status | Notes |
|---|---|---|
| Linux (Wayland, X11) | Daily use | udisks drives, freedesktop trash, portal file picker |
| Windows 10 / 11 | Builds in CI | Drive letters, Recycle Bin via Explorer, Windows Terminal |
| macOS | Builds in CI | `/Volumes`, `~/.Trash`, Terminal.app |

Everything that differs between systems lives in [`src/platform`](src/platform), one file per system.

<details>
<summary>Project layout</summary>

<br>

```
src/
  main.rs        command line, window setup
  app.rs         the explorer view: columns, keys, menus, tabs, picker mode
  fs.rs          listing, sorting, copy / move, archives, file-type filters
  platform/      drives, trash, terminal, clipboard per OS
  portal.rs      xdg-desktop-portal FileChooser backend (Linux)
  theme.rs       palettes and accents
  textfield.rs   single-line text editing
  icon.rs        light / dark app icon switching
assets/icon/     app icons for every platform (generated)
packaging/       Linux installer, macOS app bundle, Windows installer
scripts/         make_icons.py
```

</details>

## App icon

One design, drawn in each platform's idiom: a flat tile for Linux, a Fluent glyph for Windows, a squircle with depth for macOS. Generated by [`scripts/make_icons.py`](scripts/make_icons.py); see [`assets/icon`](assets/icon).

<p>
  <img src="assets/icon/flux-dark.svg" width="72" alt="Linux, dark">
  <img src="assets/icon/flux-light.svg" width="72" alt="Linux, light">
  <img src="assets/icon/windows/flux.svg" width="72" alt="Windows">
  <img src="assets/icon/macos/flux-default.svg" width="72" alt="macOS">
</p>

## License

MIT, see [LICENSE](LICENSE). Code in `vendor/` keeps its own license.

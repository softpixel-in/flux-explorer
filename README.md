# Flux

A keyboard-first file explorer with Miller columns, built in Rust with [GPUI](https://www.gpui.rs/).

- Columns: parent → current → preview (images, text with line numbers, folder contents)
- Vim keys throughout; press `?` or `F1` for the full key guide
- Context menu on `i` / right-click: open in terminal, extract, compress, copy, move, share, delete
- Quick Access pins and drives that appear when plugged in
- 12 themes plus accent colours (`C` opens the theme panel)
- Linux: works as the system file picker for apps' Open / Save dialogs (xdg-desktop-portal)

## Platforms

| | Status |
|---|---|
| Linux (Wayland / X11) | Daily use |
| Windows 10/11 | Builds in CI, untested |
| macOS | Builds in CI, untested |

## Build

```
cargo build --release
./target/release/flux [DIR]
```

Linux needs the usual GPUI build dependencies (fontconfig, freetype, xkbcommon, wayland, vulkan headers) and, at runtime, `bsdtar` for archives and `udisksctl` for drives.

## Icons

App icons for every platform are generated from one design by `scripts/make_icons.py`; see `assets/icon/README.md`.

## License

MIT, see [LICENSE](LICENSE). Vendored code in `vendor/` keeps its own license.

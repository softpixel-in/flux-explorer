#!/bin/sh
# Install Flux from this folder.
#
#   ./install.sh                  for your user, into ~/.local (no sudo)
#   sudo ./install.sh --system    for everyone, into /usr/local
#   ./install.sh --file-picker    also register Flux as an xdg-desktop-portal file picker
#   ./install.sh --uninstall      remove it again (add --system if installed that way)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
prefix="$HOME/.local"
picker=0
uninstall=0
for a in "$@"; do
  case $a in
    --system) prefix=/usr/local ;;
    --file-picker) picker=1 ;;
    --uninstall) uninstall=1 ;;
    -h|--help) sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

bin="$prefix/bin/flux"
apps="$prefix/share/applications"
icons="$prefix/share/icons/hicolor"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
service="$data/dbus-1/services/org.freedesktop.impl.portal.desktop.flux.service"
portal="$data/xdg-desktop-portal/portals/flux.portal"

refresh() {
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$apps" 2>/dev/null || true
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$icons" 2>/dev/null || true
}

if [ "$uninstall" = 1 ]; then
  rm -f "$bin" "$apps/flux.desktop" "$service" "$portal"
  find "$icons" -path '*/apps/flux.*' -delete 2>/dev/null || true
  refresh
  echo "Flux removed from $prefix. Settings stay in ~/.config/flux."
  exit 0
fi

install -Dm755 "$here/flux" "$bin"
mkdir -p "$apps"
# Absolute Exec path: desktop sessions often lack ~/.local/bin on PATH.
sed "s#@BIN@#$bin#" "$here/flux.desktop" > "$apps/flux.desktop"
for f in "$here"/icons/*.png; do
  n=$(basename "$f" .png)
  install -Dm644 "$f" "$icons/${n}x${n}/apps/flux.png"
done
install -Dm644 "$here/icons/flux.svg" "$icons/scalable/apps/flux.svg"
refresh
echo "Flux installed: $bin"

if [ "$picker" = 1 ]; then
  mkdir -p "$(dirname "$service")" "$(dirname "$portal")"
  printf '[D-BUS Service]\nName=org.freedesktop.impl.portal.desktop.flux\nExec=%s --portal\n' "$bin" > "$service"
  desk=$(printf '%s' "${XDG_CURRENT_DESKTOP:-}" | cut -d: -f1)
  printf '[portal]\nDBusName=org.freedesktop.impl.portal.desktop.flux\nInterfaces=org.freedesktop.impl.portal.FileChooser;\nUseIn=%s\n' "${desk:-*}" > "$portal"
  conf="\${XDG_CONFIG_HOME:-~/.config}/xdg-desktop-portal/$(printf '%s' "${desk:-<desktop>}" | tr 'A-Z' 'a-z')-portals.conf"
  echo
  echo "File picker registered. To use it, add this under [preferred] in $conf:"
  echo "  org.freedesktop.impl.portal.FileChooser=flux"
  echo "then run: systemctl --user restart xdg-desktop-portal"
fi

case ":$PATH:" in
  *":$prefix/bin:"*) ;;
  *) echo "Note: $prefix/bin is not on your PATH; the app menu entry works regardless." ;;
esac

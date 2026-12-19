#!/bin/sh
# packaging/linux/package.sh VERSION BINARY  ->  dist/flux-VERSION-linux-x86_64.tar.gz
set -eu
ver=$1; binary=$2
root=$(cd "$(dirname "$0")/../.." && pwd)
name="flux-$ver-linux-$(uname -m)"
out="$root/dist/$name"
rm -rf "$out"; mkdir -p "$out/icons"
install -m755 "$binary" "$out/flux"
install -m755 "$root/packaging/linux/install.sh" "$out/install.sh"
cp "$root/packaging/linux/flux.desktop" "$root/LICENSE" "$root/README.md" "$out/"
for s in 16 22 24 32 48 64 128 256 512; do cp "$root/assets/icon/png/dark-$s.png" "$out/icons/$s.png"; done
cp "$root/assets/icon/flux-dark.svg" "$out/icons/flux.svg"
tar -C "$root/dist" -czf "$root/dist/$name.tar.gz" "$name"
rm -rf "$out"
echo "$root/dist/$name.tar.gz"

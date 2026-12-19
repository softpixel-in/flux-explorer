#!/bin/sh
# packaging/macos/package.sh VERSION BINARY  ->  dist/Flux-VERSION-macos-universal.dmg (+ .zip of Flux.app)
set -eu
ver=$1; binary=$2
root=$(cd "$(dirname "$0")/../.." && pwd)
dist="$root/dist"; stage="$dist/dmg"
app="$stage/Flux.app"
rm -rf "$stage"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m755 "$binary" "$app/Contents/MacOS/flux"
cp "$root/assets/icon/macos/flux.icns" "$app/Contents/Resources/flux.icns"
sed "s/@VERSION@/$ver/g" "$root/packaging/macos/Info.plist" > "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"
plutil -lint "$app/Contents/Info.plist"
# Ad-hoc signature: required for Apple Silicon. Not notarized.
codesign --force --deep --sign - "$app"
codesign --verify --verbose "$app"
ln -s /Applications "$stage/Applications"
cp "$root/packaging/macos/first-launch.txt" "$stage/If Flux will not open.txt"
name="Flux-$ver-macos-universal"
rm -f "$dist/$name.dmg" "$dist/$name.zip"
hdiutil create -volname "Flux $ver" -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$dist/$name.dmg"
(cd "$stage" && ditto -c -k --keepParent Flux.app "$dist/$name.zip")
rm -rf "$stage"
echo "$dist/$name.dmg"

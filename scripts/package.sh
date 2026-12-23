#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F '"' '/^version = /{print $2; exit}' Cargo.toml)
if [[ ${GITHUB_REF_TYPE:-} == tag && ${GITHUB_REF_NAME:-} != "v$version" ]]; then
  echo "Expected tag v$version" >&2
  exit 1
fi
mkdir -p dist
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
contents="$work/ide.app/Contents"
icons="$work/ide.iconset"
mkdir -p "$contents/MacOS" "$contents/Resources" "$icons"
install -m 644 assets/fonts/OFL.txt "$contents/Resources/OpenMono-LICENSE.txt"
install -m 755 target/release/ide "$contents/MacOS/ide"
xcrun clang -Wall -Wextra -Werror -Os scripts/swap.c -o "$contents/MacOS/ide-update"
codesign --force --sign - "$contents/MacOS/ide-update"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    suffix=""
    if [[ $scale == 2 ]]; then suffix="@2x"; fi
    pixels=$((size * scale))
    sips -z "$pixels" "$pixels" assets/ide.png --out "$icons/icon_${size}x${size}${suffix}.png" >/dev/null
  done
done
iconutil -c icns "$icons" -o "$contents/Resources/ide.icns"
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>ide</string>
  <key>CFBundleIdentifier</key><string>com.github.mohammadhprp.ide</string>
  <key>CFBundleExecutable</key><string>ide</string>
  <key>CFBundleIconFile</key><string>ide.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$work/ide.app"
codesign --verify --strict "$work/ide.app"
ditto -c -k --keepParent "$work/ide.app" dist/ide.zip
# Build the drag-to-install image from exactly the signed app in the updater ZIP.
mkdir "$work/image"
ditto "$work/ide.app" "$work/image/ide.app"
ln -s /Applications "$work/image/Applications"
hdiutil create -ov -volname ide -fs HFS+ -format UDZO -srcfolder "$work/image" dist/ide.dmg
hdiutil verify dist/ide.dmg
mount="$work/mount"
mkdir "$mount"
hdiutil attach -readonly -nobrowse -mountpoint "$mount" dist/ide.dmg
trap 'hdiutil detach "$mount" || true; rm -rf "$work"' EXIT
test -x "$mount/ide.app/Contents/MacOS/ide"
test "$(readlink "$mount/Applications")" = /Applications
codesign --verify --deep --strict "$mount/ide.app"
hdiutil detach "$mount"
trap 'rm -rf "$work"' EXIT

cd dist
shasum -a 256 ide.dmg > ide.dmg.sha256
shasum -a 256 -c ide.dmg.sha256
unzip -tq ide.zip
shasum -a 256 ide.zip > ide.zip.sha256
shasum -a 256 -c ide.zip.sha256

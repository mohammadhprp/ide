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
contents="$work/Idea.app/Contents"
icons="$work/Idea.iconset"
mkdir -p "$contents/MacOS" "$contents/Resources" "$icons"
install -m 755 target/release/idea "$contents/MacOS/Idea"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    suffix=""
    if [[ $scale == 2 ]]; then suffix="@2x"; fi
    pixels=$((size * scale))
    sips -z "$pixels" "$pixels" assets/Idea.png --out "$icons/icon_${size}x${size}${suffix}.png" >/dev/null
  done
done
iconutil -c icns "$icons" -o "$contents/Resources/Idea.icns"
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Idea</string>
  <key>CFBundleIdentifier</key><string>com.github.mohammadhprp.idea</string>
  <key>CFBundleExecutable</key><string>Idea</string>
  <key>CFBundleIconFile</key><string>Idea.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$work/Idea.app"
codesign --verify --strict "$work/Idea.app"
ditto -c -k --keepParent "$work/Idea.app" dist/Idea.zip
cd dist
unzip -tq Idea.zip
shasum -a 256 Idea.zip > Idea.zip.sha256
shasum -a 256 -c Idea.zip.sha256

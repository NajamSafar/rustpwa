#!/usr/bin/env bash
# Usage: make-apps.sh <binary> <outdir>
# Makes Outlook.app, Calendar.app, Teams.app that each launch spa-wrap with an app name,
# ad-hoc signs them, and zips them.
set -euo pipefail
BIN="$1"; OUT="$2"

make_app() {
  local title="$1" app="$2" id="$3"
  local dir="$OUT/$title.app/Contents"
  mkdir -p "$dir/MacOS"
  cp "$BIN" "$dir/MacOS/spa-wrap"
  cat > "$dir/MacOS/launch" <<SH
#!/bin/sh
exec "\$(dirname "\$0")/spa-wrap" $app
SH
  chmod +x "$dir/MacOS/launch" "$dir/MacOS/spa-wrap"
  cat > "$dir/Info.plist" <<PL
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>$title</string>
  <key>CFBundleDisplayName</key><string>$title</string>
  <key>CFBundleIdentifier</key><string>dev.spa-wrap.$id</string>
  <key>CFBundleExecutable</key><string>launch</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.3.1</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PL
  codesign --force --deep --sign - "$OUT/$title.app"
}

make_app "Outlook"  outlook  outlook
make_app "Calendar (Outlook)" calendar calendar
make_app "Teams"    teams    teams

( cd "$OUT" && ditto -c -k --keepParent "Outlook.app" Outlook.zip \
  && ditto -c -k --keepParent "Calendar (Outlook).app" Calendar.zip \
  && ditto -c -k --keepParent "Teams.app" Teams.zip )

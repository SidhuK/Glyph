#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/lib.sh"

BINARY="${1:?usage: assemble.sh BINARY LICENSES}"
LICENSES="${2:?usage: assemble.sh BINARY LICENSES}"
VERSION="$(app_version)"
ICONS="$ROOT/src-tauri/icons"

[ -n "$VERSION" ] || fail "glyph-app has no version"
[ -s "$BINARY" ] || fail "$BINARY is missing"
[ -s "$LICENSES" ] || fail "$LICENSES is missing"

mkdir -p "$OUT"
[ ! -e "$APP" ] || rm -r "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

sed "s/@VERSION@/$VERSION/g" "$NATIVE/crates/glyph-app/macos/Info.plist" > "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"
install -m 755 "$BINARY" "$APP/Contents/MacOS/glyph"
install -m 644 "$ICONS/icon.icns" "$ICONS/Assets.car" "$APP/Contents/Resources/"
install -m 644 "$LICENSES" "$APP/Contents/Resources/ThirdPartyLicenses.txt"
install -m 644 "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE.txt"

if grep -q '@[A-Z]*@' "$APP/Contents/Info.plist"; then
	fail "Info.plist still has a placeholder"
fi
echo "$APP"

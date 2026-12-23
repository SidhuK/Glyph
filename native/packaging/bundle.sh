#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/lib.sh"

[ "$(uname)" = Darwin ] || fail "the app can only be bundled on macOS"
VERSION="$(app_version)"
IDENTITY="${APPLE_SIGNING_IDENTITY:--}"
DMG="$OUT/Glyph_${VERSION}_aarch64.dmg"
ARCHIVE="$OUT/Glyph_aarch64.app.tar.gz"

export MACOSX_DEPLOYMENT_TARGET=12.0
TARGET_DIR="${CARGO_TARGET_DIR:-$NATIVE/target}"
(cd "$NATIVE" && cargo build --release --locked -p glyph-app --target "$TARGET")
mkdir -p "$OUT"
node "$PACKAGING/licenses.mjs" "$TARGET" > "$OUT/ThirdPartyLicenses.txt"
"$PACKAGING/assemble.sh" "$TARGET_DIR/$TARGET/release/glyph" "$OUT/ThirdPartyLicenses.txt"
plutil -lint "$APP/Contents/Info.plist"

SIGNING=(--force --options runtime --sign "$IDENTITY")
[ "$IDENTITY" = - ] || SIGNING+=(--timestamp)
codesign "${SIGNING[@]}" "$APP"
codesign --verify --strict --verbose=2 "$APP"

notarize() {
	xcrun notarytool submit "$1" --wait \
		--apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID"
}

if [ -n "${APPLE_ID:-}" ]; then
	[ "$IDENTITY" != - ] || fail "notarizing needs APPLE_SIGNING_IDENTITY"
	ditto -c -k --keepParent "$APP" "$OUT/Glyph.zip"
	notarize "$OUT/Glyph.zip"
	rm "$OUT/Glyph.zip"
	xcrun stapler staple "$APP"
fi

COPYFILE_DISABLE=1 tar -czf "$ARCHIVE" -C "$OUT" Glyph.app

STAGE="$(mktemp -d)"
trap 'rm -r "$STAGE"' EXIT
ditto "$APP" "$STAGE/Glyph.app"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname Glyph -srcfolder "$STAGE" -format UDZO -ov "$DMG"
if [ "$IDENTITY" != - ]; then
	codesign --force --timestamp --sign "$IDENTITY" "$DMG"
fi
if [ -n "${APPLE_ID:-}" ]; then
	notarize "$DMG"
	xcrun stapler staple "$DMG"
fi

if [ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
	(cd "$ROOT" && PATH="$ROOT/node_modules/.bin:$PATH" node scripts/tauri.mjs signer sign "$ARCHIVE")
	node "$PACKAGING/manifest.mjs" "$VERSION" "$ARCHIVE.sig" > "$OUT/latest.json"
fi
ls -l "$OUT"

#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/lib.sh"

IMAGE="${1:?usage: disk_image.sh IMAGE}"
ICONS="$ROOT/src-tauri/icons"
SPARE_MEGABYTES=20

[ -d "$APP" ] || fail "$APP is missing"

WORK="$(mktemp -d)"
DEVICE=""

let_go() {
	[ -n "$DEVICE" ] || return 0
	for _ in 1 2 3 4 5; do
		if hdiutil detach "$DEVICE" > /dev/null; then
			DEVICE=""
			return 0
		fi
		sleep 2
	done
	hdiutil detach -force "$DEVICE" > /dev/null
	DEVICE=""
}

clean_up() {
	let_go || echo "warning: $DEVICE is still attached" >&2
	rm -r "$WORK"
}
trap clean_up EXIT

STAGE="$WORK/stage"
mkdir -p "$STAGE/.background"
ditto "$APP" "$STAGE/Glyph.app"
ln -s /Applications "$STAGE/Applications"
cp "$ICONS/dmg-background.png" "$STAGE/.background/dmg-background.png"
cp "$ICONS/icon.icns" "$STAGE/.VolumeIcon.icns"

SIZE="$(($(du -sm "$STAGE" | cut -f1) + SPARE_MEGABYTES))"
hdiutil create -volname Glyph -srcfolder "$STAGE" -fs HFS+ -format UDRW -size "${SIZE}m" \
	-ov "$WORK/Glyph.dmg"

ATTACHED="$(hdiutil attach -readwrite -noverify -noautoopen "$WORK/Glyph.dmg")"
DEVICE="$(sed -n 's|^\(/dev/disk[0-9]*\).*|\1|p' <<< "$ATTACHED" | head -1)"
VOLUME="$(sed -n 's|.*\(/Volumes/.*\)|\1|p' <<< "$ATTACHED" | head -1)"
[ -n "$DEVICE" ] && [ -n "$VOLUME" ] || fail "the disk image was not attached"

if ! xcrun SetFile -a C "$VOLUME"; then
	echo "warning: the disk image has no icon of its own" >&2
fi
if ! osascript "$PACKAGING/disk_image.applescript" "$(basename "$VOLUME")"; then
	echo "warning: Finder did not arrange the disk image, so it opens without its picture" >&2
fi

sync
let_go
hdiutil convert "$WORK/Glyph.dmg" -format UDZO -imagekey zlib-level=9 -ov -o "$IMAGE"

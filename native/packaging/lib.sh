PACKAGING="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
NATIVE="$(cd "$PACKAGING/.." && pwd)"
ROOT="$(cd "$NATIVE/.." && pwd)"
TARGET=aarch64-apple-darwin
OUT="${GLYPH_BUNDLE_DIR:-$NATIVE/target/bundle}"
APP="$OUT/Glyph.app"

fail() {
	echo "error: $*" >&2
	exit 1
}

app_version() {
	sed -n 's/^version = "\(.*\)"$/\1/p' "$NATIVE/crates/glyph-app/Cargo.toml" | head -1
}

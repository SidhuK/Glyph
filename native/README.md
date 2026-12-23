# Glyph, native

The native macOS version of Glyph, drawn with [GPUI](https://www.gpui.rs) instead of a web view. It reads and writes the same notes, settings, index and licence as the Tauri app in `src/` and `src-tauri/`, so both can be used on the same Mac, one at a time.

| Folder | Holds |
| --- | --- |
| [`crates/glyph-core`](crates/glyph-core/README.md) | Files, index, Git, AI, licence, updates. No interface |
| [`crates/glyph-app`](crates/glyph-app/README.md) | The app: windows, views, editor, commands |
| `canvas-page` | The web page that draws canvases. Its built form is in `glyph-app/assets/canvas` |
| [`packaging`](packaging/README.md) | Scripts that make, sign and notarize `Glyph.app` |
| `vendor/markraft` | The Markdown editor engine, with our changes |

Texts come from `src/i18n/locales` and commands from `src/shared/appCommandManifest.json`, which the Tauri app uses too.

## Build and run

You need a Mac with Xcode's command line tools and [rustup](https://rustup.rs), which installs the compiler named in `rust-toolchain.toml`. Run cargo in this folder.

```bash
cargo run -p glyph-app                        # opens the last space
cargo run -p glyph-app -- --space ~/Notes     # opens a folder
cargo run -p glyph-app -- --home /tmp/home    # keeps settings and index away from yours
cargo run -p glyph-app -- --gallery           # shows every control
```

A debug build keeps its settings under `com.karatsidhu.glyph.dev`, a release build under `com.karatsidhu.glyph`.

The app also builds and runs on Linux with X11 or Wayland, for development. Canvases, printing, updates, spelling and shortcuts in other apps only work on a Mac, and say so elsewhere.

## Test

```bash
cargo fmt -p glyph-core -p glyph-app --check
cargo clippy -p glyph-core -p glyph-app --all-targets --no-deps -- -D warnings
cargo test -p glyph-core -p glyph-app
```

Do not format `vendor/`. `pr-checks.yml` runs the same commands on a Mac.

## Release

1. Raise `version` in `crates/glyph-app/Cargo.toml` above the last release. Installed apps only take a higher number.
2. Run the `Native Build` workflow with "signed" on, or `packaging/bundle.sh` on a Mac with the signing variables. See [packaging](packaging/README.md).
3. Try the app from the disk image.
4. Upload the disk image, the `.tar.gz`, its `.sig` and `latest.json` to the GitHub release `vVERSION`.
5. Copy `latest.json` to `stable/` or `alpha/` on the `update-manifests` branch. Installed apps, native or Tauri, read it there. A stable release goes to both folders.

`tauri-release.yml` still builds and publishes the Tauri app by itself. It does not know about the native app yet, so steps 4 and 5 are done by hand.

The native app needs macOS 12 and Apple silicon. The updater of the Tauri app does not check the macOS version.

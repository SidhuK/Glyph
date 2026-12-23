# Packaging

`bundle.sh` runs on a Mac and writes to `native/target/bundle`:

- `Glyph.app` and `Glyph_VERSION_aarch64.dmg`
- `Glyph_aarch64.app.tar.gz`, the file the updater downloads, with its signature and `latest.json`

The version comes from `crates/glyph-app/Cargo.toml`. The app needs macOS 12, like GPUI, and an Apple silicon Mac, like earlier releases.

```bash
native/packaging/bundle.sh
```

Without any settings the app is signed for this Mac only, which is enough to try it. These variables, the same as for the Tauri release, turn on the rest:

| Variable | Effect |
| --- | --- |
| `APPLE_SIGNING_IDENTITY` | Signs with a Developer ID certificate from the keychain |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Notarizes the app and the disk image |
| `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Signs the update and writes `latest.json`. Needs `vp install` first |
| `GLYPH_OFFICIAL_BUILD`, `GLYPH_GUMROAD_*`, `GLYPH_SUPPORT_URL` | An official build that asks for a licence |

`latest.json` expects the files on the GitHub release `vVERSION`. Nothing here uploads or publishes.

`licenses.mjs` writes the notices of every package in the app and stops when a package has a licence that is not on its list.

`disk_image.sh` makes the disk image with the picture and icon places of the Tauri release. Finder arranges it, so the script needs a logged-in desktop, which GitHub's Mac runners have. Without one it warns and still makes a plain image that installs.

On GitHub, run the `Native Build` workflow by hand to get the same files as a download.

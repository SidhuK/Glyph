# glyph-core

Everything in Glyph that is not UI: files, notes, index, databases, tasks, Git, licence, AI, settings, updates. It depends on neither GPUI nor Tauri, and it reads and writes the same files as the Tauri app.

## Start

```rust
let core = Core::new(CoreConfig::for_app(AppInfo { name, version, identifier })?)?;
glyph_core::diagnostics::init_tracing();
glyph_core::diagnostics::init(&core)?;
let mut events = core.subscribe();
```

- `Core` is an `Arc`: clone it freely and use it from any thread. It owns a two-thread Tokio runtime.
- Make one `Core` per process. The index folder is process-wide, so a second `Core` with another config folder would share the first one's index.
- The identifier picks the folders: `com.karatsidhu.glyph`, or `com.karatsidhu.glyph.dev` for a development build.
- `CoreConfig::in_dir` keeps every file inside one folder, for tests and demos.

## Rules for callers

- `glyph_core::api` re-exports every command and its types. Pure helpers stay in their modules, listed below.
- Commands are free functions that start with `core: &Core`, and with `window: &str` when they act on the space open in that window. The main window is `windows::MAIN_WINDOW_LABEL`, and quick windows use its label too. External notes get their own labels.
- **A plain `fn` in `api` blocks** on files, SQLite, Git or a process. Call it on a background thread, or `core.run_blocking(move || …).await`.
- **An `async fn` works on any executor**, GPUI's included. There are three: `ai_models_list`, `license_activate`, `update_download_ready`.
- These start work and return early, then report through events: `ai_chat_start`, `git_sync_run`. `space_open` also starts the file watcher.
- Pass the whole list to a batch function. Do not call a single-path one in a loop.
- Errors are `String` unless the signature names a type. Show them for anything the user started.
- Text comes back as an enum, an i18n key such as `"shell:…"`, or through the `ui_text::UiText` trait, which the app implements over its own i18n.

## Events

`core.subscribe()` returns a `Stream` of `CoreEventEnvelope { target, event }`. Skip an event when `!target.reaches(window)`.

| `CoreEvent` | Sent to | After |
| --- | --- | --- |
| `SpaceChanged(SpaceChange)` | the window, and `main` when the window shares its space session | any write, rename, delete or import, and outside changes seen by the watcher. Archive, tag refactor and lane rename send it to all windows |
| `SpaceSession` | all | `space_open`, `space_create`, `space_close` |
| `SpaceRegistryUpdated` | all | `registered_space_set_current`, `registered_space_remove` |
| `IndexProgress` | all | during `index_rebuild` and `index_sync` |
| `GitSyncStatus` | the window that asked, while it is still on that space | each sync phase, and `git_sync_config_update` |
| `SettingsUpdated(SettingsChange)` | all | every settings write, with `space_path` and `keys` |
| `AiChunk`, `AiTool`, `AiDone`, `AiError` | all, by `job_id` | `ai_chat_start` |
| `AiProfilesUpdated` | all | `ai_profile_upsert`, `ai_active_profile_set`; reread key status yourself after `ai_secret_set` |
| `OpenCollection { id }` | `main` | `quick_search_open_in_main` |
| `DeeplinkAction`, `DeeplinkError` | `main` | `deeplink::handle_url`, `deeplink_open`, `quick_search_open_in_main` |

Queue `SpaceChanged` in `space_changes::SpaceChangeQueue`, wait `SPACE_CHANGE_BATCH` (50 ms), then `take` a `SpaceRefresh`: it says which lists, notes and folders are stale. Follow its renames and deletes with `space_follow_path_changes`.

## Timers the UI owns

| Job | Constant or value |
| --- | --- |
| Save open tabs | 250 ms after a change, and flush on close and quit |
| Automatic Git sync | `git_sync::schedule::auto_sync_interval(&status)`; run once at open, then on the interval; save editors first |
| Check for updates | at launch, then `updater::UPDATE_CHECK_INTERVAL` (3 h); main window only, not in development builds, and only when the setting is on |
| Undo a finished task | `tasks::held::{COMPLETION_HOLD, COMPLETION_COLLAPSE, UNDO_NOTICE}` |
| "Still thinking" | redraw `ai_chat::SLOW_REPLY_MS` after sending |

## Where things are

`api.rs` lists every command by area. The rules that are easy to miss:

| Module | Holds |
| --- | --- |
| `space`, `initial_space` | Opening and closing a space, the file watcher, the space at startup |
| `space_fs` | Reading, writing, moving and importing files, links and their rewriting, attachments. `space_write_text` takes the modified time you read and answers `conflict:` when the file changed since |
| `file_tree`, `file_tree_appearance`, `pinned_files` | Tree entries, names, icons, pins. `file_tree_rename`, `file_tree_move` and `file_tree_delete` keep links, icons and pins right |
| `note_mutation`, `open_edits` | The one way to write a note: atomic, indexed, with an event. Work that changes many notes saves the open editors first |
| `notes`, `note_properties`, `note_text` | Properties, archive, status and priority, headings, previews, differences |
| `index` | The SQLite index, search, tags, links, tasks. It is derived and can be rebuilt at any time |
| `folio`, `home`, `activity`, `dates`, `period_notes`, `daily_note_rollover`, `templates` | Lists of notes, the home page, the calendar |
| `databases`, `tasks` | Collections, and tasks across notes |
| `tag_refactor`, `tag_appearance` | Renaming, merging and deleting tags, and their icons |
| `connections` | The graph. The layout is heavy, so run it in the background |
| `palette`, `quick_search`, `quick_note`, `deeplink` | Search and its results, notes from outside the main window, `glyph://` links |
| `workspace` | Tabs, splits and history, without IO, and the saved session |
| `git_sync` | Sync, history, and `schedule::auto_sync_interval` |
| `ai_rig`, `ai_chat` | Providers, keys, tools and history in the first, the rules of a conversation in the second. `ai_codex`, `ai_claude_code`, `ai_cursor`, `ai_grok`, `ai_opencode` and `ai_pi` run installed agents |
| `settings`, `shortcuts`, `themes`, `custom_theme` | Settings with their defaults and limits, shortcuts, themes. Unknown keys in `settings.json` are kept |
| `document_export`, `pdf_notes` | Word files, pages to print, PDF annotations |
| `license`, `updater`, `community_invite`, `diagnostics` | Licence and trial, updates, the invitation, logs |
| `interface_state`, `window_geometry` | What the app remembers that is not a setting |
| `net` | The check that a web address does not lead into the local network. Every address from a note goes through it |

Run `ExportDocument::read` on a thread with a stack of at least 8 MB, because notes can be deeply nested.

## Files on disk

The app and the Tauri version share all of these except the last one, so a user can go back.

| File | In |
| --- | --- |
| `settings.json` | The app's data folder |
| `license.json`, `main_window_geometry.json`, `ai.json`, `index/` | The app's config folder. On macOS both are `~/Library/Application Support/IDENTIFIER` |
| `.glyph/` | Each space: collections, pins, icons, folded lists, Git sync, AI profiles, keys and history |
| `interface-state.json` | The app's config folder. Only this version uses it |

A stored document has a `version`, except those that the Tauri app writes without one. A damaged file with keys or a licence is set aside under a new name and reported, never overwritten.

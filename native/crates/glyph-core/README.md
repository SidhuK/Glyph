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
- Commands are free functions that start with `core: &Core`, and with `window: &str` when they act on the space open in that window. Labels are in `windows`: `main`, `settings`, `quick-note`, `quick-search`. External notes get their own labels.
- **A plain `fn` in `api` blocks** on files, SQLite, Git or a process. Call it on a background thread, or `core.run_blocking(move || …).await`.
- **An `async fn` works on any executor**, GPUI's included. There are four: `ai_models_list`, `license_activate`, `update_check`, `update_download_ready`.
- These start work and return early, then report through events: `ai_chat_start`, `git_sync_run`. `space_open` also starts the file watcher.
- Pass the whole list to a batch function. Do not call a single-path one in a loop.
- Errors are `String` unless the signature names a type. Show them for anything the user started.
- Text comes back as an enum, an i18n key such as `"shell:…"`, or through the `ui_text::UiText` trait, which the app implements over its own i18n.

## Events

`core.subscribe()` returns a `Stream` of `CoreEventEnvelope { target, event }`. Skip an event when `!target.reaches(window)`. `try_next()` polls without waiting.

| `CoreEvent` | Sent to | After |
| --- | --- | --- |
| `SpaceChanged(SpaceChange)` | the window, and `main` when the window shares its space session | any write, rename, delete or import, and outside changes seen by the watcher. Archive, tag refactor and lane rename send it to all windows |
| `SpaceSession { window, root }` | all | `space_open`, `space_create`, `space_close` |
| `SpaceRegistryUpdated` | all | `registered_space_set_current`, `registered_space_remove` |
| `IndexProgress` | all | during `index_rebuild` and `index_sync` |
| `GitSyncStatus` | the window that asked, while it is still on that space | each sync phase, and `git_sync_config_update` |
| `SettingsUpdated(SettingsChange)` | all | every settings write, with `space_path` and `keys` |
| `AiChunk`, `AiTool`, `AiDone`, `AiError` | all, by `job_id` | `ai_chat_start` |
| `AiProfilesUpdated` | all | `ai_profile_upsert`, `ai_active_profile_set`; reread key status yourself after `ai_secret_set` |
| `OpenCollection { id }` | `main` | `quick_search_open_in_main` |
| `DeeplinkAction`, `DeeplinkError` | `main` | `deeplink::handle_url`, `deeplink_open`, `quick_search_open_in_main` |
| `UpdateReady(AvailableUpdate)` | all | `update_download_ready` found and verified an update |

Queue `SpaceChanged` in `space_changes::SpaceChangeQueue`, wait `SPACE_CHANGE_BATCH` (50 ms), then `take` a `SpaceRefresh`: it says which lists, notes and folders are stale. Follow its renames and deletes with `space_follow_path_changes`.

## Timers the UI owns

| Job | Constant or value |
| --- | --- |
| Save a note after typing | `note_session::NOTE_AUTOSAVE_DELAY` (900 ms), and flush on switch, close and quit |
| Reload a note changed on disk | `note_session::DISK_RELOAD_DELAY` (180 ms) |
| Save open tabs | 250 ms after a change, and flush on close and quit |
| Automatic Git sync | `git_sync::schedule::auto_sync_interval(&status)`; run once at open, then on the interval; save editors first |
| Check for updates | at launch, then `updater::UPDATE_CHECK_INTERVAL` (3 h); main window only, not in development builds, and only when the setting is on |
| Undo a finished task | `tasks::held::{COMPLETION_HOLD, COMPLETION_COLLAPSE, UNDO_NOTICE}` |
| "Still thinking" | redraw `ai_chat::SLOW_REPLY_MS` after sending |

## Areas

### Spaces and startup
- Commands: `initial_space_resolve` (settings, last space, file tree), `space_enter` (the same for a chosen folder, which becomes the current space), `space_open`, `space_create`, `space_close`, `space_get_current`, `space_get_current_info`, `registered_spaces_list`, `registered_space_set_current`, `registered_space_remove`.
- Window sizes: `window_geometry_load`, `window_geometry_save`. Panel widths, recent icons, last database views, the places of floating windows and the unsaved quick note: `interface_state_load`, `interface_state_update`.

### Files
- Lists: `space_list_dir`, `space_list_markdown_files`, `space_list_non_markdown_files`, `space_dir_children_summary`, `space_existing_files`.
- Tree actions: `note_create`, `note_create_at`, `note_create_with_text`, `canvas_create`, `folder_create`, `file_tree_rename`, `file_tree_move`, `file_tree_delete`. The last three also update appearances. Lower level: `space_create_dir`, `space_rename_path` (rewrites links), `space_delete_path` (moves to the Trash), `space_duplicate_path`.
- Text: `space_read_text`, `space_write_text` (pass the modified time you read; a mismatch is a `conflict:` error), `space_open_or_create_text`, `space_read_text_previews_batch`.
- Other files: `space_read_pdf`, `space_write_pdf`, `space_read_image`, `space_save_pasted_image`, `space_import_images`, `space_import_paths`, `space_reveal_path`, `space_resolve_abs_path`, `space_relativize_path`.
- Appearance and pins: `file_tree_appearance_list`, `file_tree_appearance_set`, `pinned_files_list`, `pinned_files_toggle`, `recent_files_list`, `recent_file_add`.
- Attachments: `space_scan_attachments`, `space_trash_unused_attachments`, `attachment_filters` (`AttachmentFilters`, `format_bytes`), `attachment_storage::attachment_target_dir`.
- Helpers: `file_tree::{entries, kinds, names}`, `rel_path`.

### Notes
- Editing: `note_session::NoteSession` holds text, saved text, conflicts and outside changes. `begin_save` gives a `NoteSave`, run `note_save` in the background, give the result to `finish_save`. On `AfterSave::Conflict` ask, then call `overwrite_disk`, `take_disk_version` or `keep_editing`.
- Links: `wiki_link_open` (creates a missing note), `markdown_link_open`, `space_resolve_wikilink`, `space_resolve_markdown_link`, `space_missing_wikilinks_batch`, `space_read_wiki_embeds_batch`, `space_resolve_image_sources_batch`, `suggest_wiki_links`, `suggest_markdown_links`, `suggest_wiki_link_headings`.
- Properties: `note_frontmatter_parse_properties`, `note_frontmatter_render_properties`, `note_properties` (tags, `STATUS`, `PRIORITY`, tones, icons).
- Relations: `backlinks`, `unlinked_mentions`, `space_link_unlinked_mentions`, `note_relationships`, `note_local_connections`.
- Archive: `notes_set_archived`, `notes_archived_paths`. Folded lists: `list_collapse_state_get`, `list_collapse_state_set`.
- Text: `note_text::{preview, preview_lines, headings, diff, diff_words, extract, wiki_link, markdown_paste, images}`, `note_thumbnails`.
- Period notes and templates: `period_note_ensure_with_settings`, `templates_list`, `templates::render_template`, `daily_note_rollover_candidates`, `daily_note_rollover_move`.
- Quick note: `quick_note_append`, `quick_note_create`, `quick_note::quick_note_path`.
- Notes outside a space: `open_external_markdown_path` or `register_external_markdown` return the window to open; then `external_markdown_read`, `external_markdown_write`, `forget_external_markdown_window` when it closes.

### Search, palette and links from outside
- `search_parse_and_run`, `search_advanced`, `tags_list`, `people_list`, `index_sync`, `index_rebuild`.
- `palette`: `parse_palette_query`, `palette_results`, `palette_actions`, `step_palette_selection`, `move_results`. Quick search uses the same functions, then `quick_search_open_in_main`.
- `glyph://` links: `deeplink::handle_url` for links from the system, `deeplink_open` for links in notes, `deeplink_take_pending` once `main` is ready, `deeplink::build_note_deeplink`, `deeplink::inbox::DeeplinkInbox` to drop repeats.

### Tabs and splits
- `workspace::WorkspaceTabs`: open, close, pin, reorder, split, history, dirty state. It does no IO.
- `restorable_workspace_session`, `workspace_session_load`, `workspace_session_save`, with `WorkspaceTabs::{session, restore}`.

### Databases
- `databases_list`, `databases_get`, `databases_create`, `databases_update`, `databases_change`, `databases_delete`, `databases_set_pinned`, `databases_query_rows`, `databases_create_row`, `databases_update_cell`, `databases_lane_values`, `databases_rename_lane`, `databases_preview_context`, `databases_status_colors_get`, `databases_status_color_set`.
- Helpers: `databases::{columns, board, board_order, board_values, views, presets, source, filter_options, icons}`.

### Tasks
- `tasks_for_view`, `tasks_in_notes`, `task_add`, `tasks_apply_changes`, `task_summaries_for_paths`, `task_view_state`, `task_view_state_save`.
- Helpers: `tasks::{views, board, filters, sort, quick_add, natural_date, date_picker, held, display}`.

### Calendar, home and lists
- `index_calendar_activity`, `index_calendar_notes_for_date`, `all_docs_activity`, `all_docs_list`, `all_docs_count`, `folio_notes_page`, `folio_files`, `folio_note_count`.
- Helpers: `activity`, `home`, `folio`, `dates::{display, localized, relative, month_grid, periods}`.

### Tags
- `tag_refactor_plan`, `tag_refactor_apply`, `tag_refactor::presentation`, `tag_appearance_list`, `tag_appearance_set`.

### Connections and canvas
- `space_connections` reads the links. `connections::space_connections_layout` places them: it is heavy, so run it in the background too. Then `space_connections_graph` or `local_connections_graph` gives positions, neighbours, search and shortest paths.
- `canvas`: `AgentCanvas`, note cards and their labels.

### Git
- `git_sync_status_read`, `git_sync_config_read`, `git_sync_config_update`, `git_sync_run`, `git_history_list`, `git_history_diff`, `git_history_note_text`, `git_sync_answer_auto_sync_prompt`.
- Build a run with `GitSyncRunRequest::new(mode, &settings, message)`. Show it with `git_sync::presentation`; ask once with `git_sync::auto_sync_prompt`.

### AI
- Profiles and keys: `ai_profiles_list`, `ai_profile_upsert`, `ai_active_profile_get`, `ai_active_profile_set`, `ai_secret_set`, `ai_secret_clear`, `ai_secret_status`, `ai_models_list` (async).
- Chat: `ai_chat::Conversation::send` gives a `ChatSend`. Run `ai_chat_start` in the background and pass the job to `started`; if that returns `false`, call `ai_chat_cancel`. Give it every event with `apply`. `stop`, `clear` and `restore` return a job to cancel.
- Context: `ai_context_index`, `ai_context_build`, `ai_chat::{AttachedContext, SelectedPassage}`. History: `ai_chat_history_list`, `ai_chat_history_get`.

### Settings
- Read: `settings_load_for_window` or `settings_load(core, &scope)` return `AppSettings`.
- Write: `setting_write(core, &app_settings::X, &value)`, `space_setting_write` for settings a space can override, and `editable_setting_write` by id for settings lists. Keys that Glyph does not know are kept.
- `settings::search_settings`, `settings::editable_settings`, `shortcut_binding_set`, `shortcut_binding_reset`, `settings::find_shortcut_conflict`, `people_mentions_as_tags_set` (reindexes).
- Themes: `themes::{built_in, custom, colors, headings}`, `custom_theme_read`, `custom_theme_write`.
- Shortcuts: `shortcuts::{command_definitions, shortcut_from_key_press, format_shortcut, validate_configurable_shortcut}`.

### Licence, updates, export and logs
- `license_bootstrap_status`, `license_activate` (async), `license_clear_local`, `license::trial::TrialRemaining`, `community_invite_state`, `community_invite_claim`, `community_action_record`.
- `update_check` only looks. `update_download_ready` downloads and verifies. `update_install` replaces the `.app` and returns its path; the app then quits and opens it. macOS only.
- `ExportDocument::read(markdown, note_path)` reads a note for export. `picture_sources()` lists the pictures it needs, and the caller resolves them into `Pictures`. `docx_bytes` then writes a Word file and `print_html` a page to print. A picture that is left out is shown by its name or source. Read deep notes on a thread with a stack of at least 8 MB.
- `document_write_docx` saves finished `.docx` bytes. `document_read_images_batch` reads the images for an export.
- `diagnostics_sync_logging`, `diagnostics_export_logs` (macOS only), `diagnostics_clear_logs`.

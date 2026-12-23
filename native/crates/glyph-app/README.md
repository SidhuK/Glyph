# glyph-app

The GPUI version of Glyph: design system, window shell, commands and the area folders that hold each feature. Run cargo from `native/`.

```bash
cargo run -p glyph-app -- --space ~/Notes
cargo run -p glyph-app -- --gallery
cargo test -p glyph-app
```

## How it fits together

`main.rs` parses the arguments and calls `platform::launch`, which starts GPUI and calls `app::start`. `app::start` creates the one `Core`, loads the settings, and calls `app::init`, which runs in this order: fonts, gpui-component, language, `Theme`, commands, `ui`, the core and its events, settings, `shell`, `licensing`, `updates`, saves, quit, and finally `areas::init`, which calls `init(cx)` of each area.

| Folder | Holds |
| --- | --- |
| `theme/` | Tokens, palettes, sizes, corner styles, motion, custom themes, live switching |
| `ui/` | Buttons, fields, menus, dialogs, pickers and other shared parts |
| `i18n/` | Translations, plurals, dates |
| `commands/` | Command ids, shortcuts, menu bar, handlers |
| `app/` | The core and its events, settings, saves before quit, window position, interface state |
| `shell/` | Main window, columns, header, navigation, area registry, welcome screen |
| `sidebar/` | Navigation rows, New note row, view strip, licence card, file tree, Pinned, Tags and Recents |
| `files/` | The folders on screen, and creating, renaming, moving, importing, archiving and deleting files |
| `tags/` | Loaded tags, their icons, and renaming, merging and deleting them |
| `palette/` | Command palette and search |
| `community/` | Community invitation and its tiles |
| `settings/` | The settings dialog and every pane in it. See [Settings dialog](#settings-dialog) |
| `licensing/` | Licence state, activation and the lock screen |
| `updates/` | Update checks, and installing a downloaded update |
| `git/` | Git sync of an open space: automatic runs, manual runs, prompts and results |
| `platform/` | Everything that talks to the system. See [Windows and the system](#windows-and-the-system) |
| `windows/` | Quick note, quick search, notes in their own window, links and opened files. See [Windows and the system](#windows-and-the-system) |
| `harness/` | Command line flags and the debug command socket |
| `gallery/` | The window that shows every shared part |
| `editor/` | The Markdown editor, its file view, note info panel and note preview. See [Editor](#editor) |
| `databases/` | Collections: the pane, table and board. See [Collections](#collections) |
| `tasks/` | Today, Upcoming, All and Done, the board, quick add and filters. See [Tasks](#tasks) |
| `calendar/` | The calendar under the sidebar and in the palette |
| `notes/` | Lists of notes with their covers, dates and status colours, shared by the pages below. See [Lists of notes](#lists-of-notes) |
| `home/ folio/ activity/` | All notes with its year of activity, the note list column, and the Inbox and Archive pages |
| `ai/` | The assistant: side panel, Agent page, composer, chat and history |
| `connections/` | The graph of a space and of one note. See [Connections](#connections) |
| `preview/` | The side peek and the card over a note link. See [Previews](#previews) |
| `pdf/` | The PDF reader. See [PDF files](#pdf-files) |
| `canvas/` | Excalidraw canvases in a web view. See [Canvases](#canvases) |
| `export/` | Word files and printing. See [Word files and printing](#word-files-and-printing) |

## Add an area

An area only edits files in its own folder. Its `init(cx)` registers what it offers, and the shell picks it up. `harness/sample_areas.rs` fills every slot and is the shortest working example.

```rust
pub fn init(cx: &mut App) {
    register_section(Section::Databases, cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| DatabasesView::new(context, window, cx))
    });
    register_badge(Section::Databases, cx, |context, cx| database_count(context, cx));
    commands::register_when(
        Command::NewDatabase,
        cx,
        |window, cx| shell_in(window, cx).is_some_and(|shell| shell.read(cx).context().is_some()),
        |window, cx| create_database(window, cx),
    );
}
```

| Slot | Function in `shell` |
| --- | --- |
| Main area for a sidebar section | `register_section(Section, …)` |
| Main area for a file | `register_file_view(\|path\| path.ends_with(".md"), …)`. The first match wins |
| Sidebar body for Files, Pinned, Tags or Recents | `register_sidebar_view(SidebarView, …)` |
| The `…` menu beside those tabs | `register_sidebar_menu(SidebarView, …)`. The button only shows when a menu is registered |
| Count beside a navigation row | `register_badge(Section, …)` |
| Column between the sidebar and main area | `register_list(shown, build)`. There is one, and `shown` says at which locations it appears |
| Right-hand panel and its header button | `register_panel(Panel { id, icon, label, command, shown_at }, …)` |
| Extra header button | `register_header_item(order, …)`. Return `None` to hide it |
| Calendar under the sidebar rows | `register_sidebar_calendar(…)` |
| Calendar palette | `register_calendar_palette(…)`. The palette lists it once this is registered |
| Note preview in search | `register_note_preview(…)`. Until then search shows plain text |
| Ask AI from the palette | `register_ask_ai(…)`. The entry only shows when this is registered |
| Note in its own window | `register_note_window(…)`. It adds “Open in new window” to the file menu |

Two views for the same section, sidebar view or list stop the app at start-up. Views are built once for each window and slot, and dropped when the space closes.

`ShellContext` is passed to each builder:

- `core`, `window` and `space` are what core calls need. Run every core call with `context.run(cx, |core, window| …)`, which returns a `Task` that runs off the UI thread. Do not call `Core::run_blocking`, because tests with a fake clock cannot wait for it.
- `navigation` holds the panes, tabs and history (`glyph_core::workspace::WorkspaceTabs`). Call `context.open(Location::File(path), cx)` or `Location::Section(section)`. Read with `navigation.read(cx).tabs()` and `current()`, and edit with `change(cx, |tabs| …)`. Subscribe to `NavigationEvent`.
- `changes` tells views to reload. See below.
- `saves` holds what must be written before the window closes. See below.
- `layout` holds column widths, the sidebar state and the open panel. It emits `LayoutEvent::Changed` when something worth saving changes.
- `sidebar` says which view is shown. Subscribe to `SidebarEvent::Reveal(folder)` to scroll to a folder. Call `set_browsed(Some(section))` when a list keeps a row highlighted while a file is open.
- `settings(cx)` gives the current `AppSettings`.

Commands that need an open space use `register_for_space(command, cx, |context, window, cx| …)`, or `register_for_space_when` to add a condition. They are greyed out without a space.

### Work with files and tags

Use the methods on `ShellContext` instead of calling the core, because they also show errors, follow open tabs and update the tree:

- `create_note(dir, …)`, `create_canvas`, `create_folder`, `create_from_template`, `duplicate_file`, `import_paths`
- `rename_path`, `move_path`, `delete_path` (asks first), `delete_now`, `set_archived`, `set_note_status`, `toggle_pin`
- `file_menu(path, &FileMenuPlace, cx)` and `folder_menu(dir, cx)` give the same menus as the tree
- `refactor_tag(action, tag, window, cx)` and `tag_menu(tag, cx)`
- `context.files.read(cx)` answers `is_pinned`, `is_archived`, `appearance(path)`, `task_progress(path)` and `folder_count(dir)`. `context.tags.read(cx).tags()` lists the tags
- `context.appearance` hosts the icon and colour picker

A new note is named where it is listed: `files.renaming()` says which path is being named, and `files.end_rename(cx)` ends it. The tree draws the field with `InlineRename`. The folio note list must do the same, because the tree is not on screen in that mode.

### Jump to a place in a note

Search opens a note with `navigation.request_jump(SearchJump { … })` and emits `NavigationEvent::JumpRequested(path)`. The editor calls `navigation.take_jump(path)` when it is built and on that event, then scrolls to the match. `take_database_request()` does the same for a database that should be opened, with `NavigationEvent::DatabaseRequested`.

### Follow changes in the space

```rust
cx.subscribe(&context.changes, |view, _, event, cx| match event {
    SpaceEvent::Changed(refresh) if refresh.is_stale(&view.path) => view.load(cx),
    SpaceEvent::Changed(_) => {}
    SpaceEvent::Indexed => view.load(cx),
})
```

Changes from this app, the file watcher and other processes arrive in one batch every 50 ms. `Indexed` comes once, when the index caught up after the space was opened. By then `navigation` has followed renames and closed the tabs of deleted files, and `NavigationEvent::Renamed { from, to }` was sent. The view of an open file is kept through a rename, so it must change its own path. Listen to `app::core_events(cx)` for every other `CoreEvent`.

### Save before closing

```rust
let editor = cx.weak_entity();
let saves = context.saves.register(move |cx| {
    editor
        .update(cx, |editor, cx| editor.save_now(cx))
        .unwrap_or_else(|_| Task::ready(Ok(())))
});
```

Keep the returned `SaveRegistration` in the view. Quit, closing the window, and opening or closing a space wait for all of them, and stop with an error message if one fails. A file view is dropped when its last tab closes, so an editor must also save in `cx.on_release`. Call `navigation.set_dirty(…)` for the mark on the tab.

Start a list column with `ListHeader::new(title, &context)`. It lines up with the main header and leaves room for the traffic lights when the sidebar is hidden.

The title bar is transparent, so headers move the window: add `.drags_window()` to the bar, and `.keeps_window_still()` to anything inside it that takes clicks. `Button`, `IconButton` and `DropdownMenu` already do this.

## Collections

`databases/` is the Collections section. The word "database" is used in code and files, "collection" in the interface.

| Folder | Contents |
| --- | --- |
| `state/` | `Collections`, the one entity all views read. It loads rows in pages, queues changes to a collection, and saves cells |
| `chrome/` | Top bar, title, view tabs, search and toolbar |
| `creator/` | New collection |
| `display/` | The Display panel: grouping, ordering, filters, source, columns and card fields |
| `table/` | Table with virtual rows, cells and inline editors |
| `board/` | Board with virtual lanes. A card's height is known before it is drawn |

- Views do not write. They call `Collections`, which shows the change at once, writes on a background thread in order, and puts the old value back with an error when the write fails.
- `Collections::change` takes a function that edits the definition. It is applied to the newest file on disk, so a change made in another window or by sync is kept.
- A cell edit goes through `databases_update_cell`. Only the lines of that property change in the note.
- Changes from the editor, disk or sync arrive as `SpaceEvent::Changed`. A collection reloads only when one of its notes changed, and waits while it is hidden.
- `navigation.request_database(DatabaseRequest::Open(id) | Create, cx)` opens a collection or the creator from anywhere.
- A collection cannot be embedded in a note, in this app or the old one, so there is no view for the editor to use.
- In tests, `tests::open("table" | "board", cx)` opens a space with one collection. Cells, headers, lanes, cards and tabs are named `cell-PATH-COLUMN`, `head-COLUMN`, `lane-LANE`, `card-LANE-PATH` and `view-ID` for `cx.debug_bounds`.

## Tasks

`tasks/state/` holds the one entity all task views read. `list/`, `board/`, `row/`, `filters/` and `quick_add/` draw it.

- A change saves the open editors first, then goes through `tasks_apply_changes` on a background thread, in order. Only the characters of that task change in the note.
- Before writing, the core finds the task again in the newest index with `find_same_task`. It refuses the change with an error when the task is gone or the file is newer than its index.
- An open note without edits reloads after the change. Edits typed meanwhile are joined line by line. When both sides changed the same line, the editor asks which one to keep.
- `app::day(cx)` gives today's date and notifies at midnight, and `app::minute(cx)` does so every minute. Views with relative dates observe them.
- In tests, rows are named `task-START` and their check marks `task-status-START`, where `START` is the task's position in its note.

## Lists of notes

- `NoteList` reads pages of a `NoteQuery` in the background, keeps the rows on screen while it reloads, and drops answers that arrive too late.
- `Covers` loads pictures from the space, from web addresses and from `data:` addresses, and `Extras` loads tags and statuses for the visible rows only. Call `Extras::want` once per frame with the whole visible range, because it replaces the last one.
- `context.browse(FolioScope, cx)` shows all notes, a folder, a tag or a person in the folio column and in home. `Location` stays what it was, so an open note is not closed.
- Folio mode is on by default. The column is shown at the locations listed in `folio/`, and an empty pane then shows home.
- Home computes the place of every card before it draws. `home/layout.rs` does that, and `home/flight.rs` moves cards and folders between two layouts. Folders are drawn as SVG in `home/folder_art.rs`.
- `home/year/` paints the days of a year as one element, so it costs the same for any number of notes.

### Covers from the web

A cover is fetched when its card is on screen, at most six at a time, and is kept in memory with the others. `web_picture.rs` does the download for covers and for pictures in notes. It checks every address and every redirect with `glyph_core::net`, so nothing on this computer or its network can be reached, and it stops after 20 seconds, 32 MB or five redirects. An answer that is not an image is dropped. Tests use `Reach::Anywhere`, which exists only in test builds.

## Connections

`glyph_core::connections` places the notes, off the UI thread, with the same steps and the same seed as the old app. It follows graphology's ForceAtlas2, Louvain and noverlap; their licence is in that folder.

- `graph/` is the drawing surface that both views share. `paint.rs` draws only what is in view, `titles.rs` chooses the labels for the zoom level, and `camera.rs`, `pointer.rs` and `focus.rs` handle moving, dragging and hovering.
- `space/` is the page for the whole space: search, display options, clusters, the path between two notes, and the peek card.
- `local.rs` is the dialog for one note.

`tracing` reports the time of each layout at debug level.

## Previews

`preview/side_peek.rs` shows a note beside the open one, and `preview/link_card.rs` shows a card over a link. `context.peek_or_open(path, cx)` chooses between a peek and a tab as the user's setting says. Files that are not notes, canvases or PDFs open in the system's app, as in the old app.

## PDF files

- `engine/` owns one PDF on its own thread. It draws pages with `hayro` and reads their letters. A page that makes the renderer panic becomes an error on that page.
- `reader/` is the view. It draws only pages near the viewport, first from a small picture and then sharp.
- `notes.rs` holds the highlights, comments and text notes with undo and redo.
- `glyph_core::pdf_notes` reads and writes them as normal PDF annotations. It appends to the file and never rewrites what was there.

Saving goes through `space_write_pdf` with the etag of the bytes that were read, so a file that changed on disk is never overwritten. Encrypted, signed and damaged files are read-only and say why.

## Canvases

A canvas is drawn by Excalidraw in a `WKWebView`, which GPUI shows as a `NativeView`. Other systems show a line of text instead. The code in `canvas/editor/` is still compiled for tests everywhere, with a page that is played by the test.

- `document.rs`, `saving.rs` and `reading.rs` load, watch and save the file. They ask the page for the drawing 500 ms after the last change and write it with the time of the version that was read. A newer file on disk wins, as in the old app. Quitting and closing a tab wait for the save.
- `messages.rs` lists every message between app and page. `native/canvas-page/messages.json` has a sample of each, and both sides are tested against it.
- `surface/webkit.rs` holds the web view. It serves the embedded page from `glyph-canvas://page/`, refuses every other navigation, and keeps nothing between runs.
- App shortcuts come first, then the page's own keys, then the rest of the app's bindings.

### Change the canvas page

The page lives in `native/canvas-page/` and uses the packages in the repository's `package.json`. Its built form is committed in `assets/canvas`, so building the app needs no Node. After a change, run these in the root of the repository:

```bash
vp install
vp check native/canvas-page
vp build --config native/canvas-page/vite.config.ts
node native/canvas-page/check/run.mjs
```

The last command opens the built page in Chromium with Playwright and draws, saves, exports, drops notes, changes theme and language, and tries to reach the network. Add a folder at the end to get pictures.

Scripts and styles are stored compressed, and `licenses.md` lists the licences of what is inside. The page has no network access: `POLICY` in `vite.config.ts` allows only its own files. `KEPT_LOCALES` and `FONT_FAMILIES` choose what ships. Excalidraw's Chinese, Japanese and Korean handwriting font (13 MB) is left out, so that text uses a system font; add `"Xiaolai"` to `FONT_FAMILIES` to ship it.

## Word files and printing

`export/` handles `ExportNoteDocx` and `PrintNote`. Both export the text on the screen, saved or not. `glyph-core/src/document_export/` turns the Markdown into a Word file or a page to print, without a web view.

- `pictures.rs` and `drawings.rs` prepare the pictures. Word gets only PNG, JPEG and GIF, so SVG, formulas and diagrams are painted. A printed page keeps them as vectors.
- Pictures from the web are not downloaded. They become links.
- `print/webkit.rs` prints the page through a hidden `WKWebView` with JavaScript off. The page's own policy allows only inlined pictures. Other systems show a message.

## Commands

`src/shared/appCommandManifest.json` generates the `Command` enum at build time (127 entries), with labels, default shortcuts and contexts. The menu bar and key bindings come from the same list.

- `commands::register(command, cx, handler)` handles a command in any window.
- `commands::register_when(command, cx, enabled, handler)` also greys out the menu item when `enabled` is false.
- `commands::register_in_any_window(command, cx, enabled, handler)` is for commands that also run while a quick note, quick search or note window is in front. All other commands bring the main window forward first and run there.
- `commands::register_in_view(&[Command::Bold], cx)` marks commands that a focused view handles itself, with `.on_action(cx.listener(|view, action: &RunCommand, window, cx| …))`. Call `cx.propagate()` for commands the view does not handle.
- `window.dispatch_action(Box::new(command.action()), cx)` runs one from a button.
- `commands::set_shortcuts(overrides, cx)` applies the user's shortcuts live. `shortcut_for(command, cx)` gives the current one.
- `commands::update_menu_state(cx, …)` updates check marks and recent spaces in the menu bar.
- `commands::unhandled_commands(cx)` lists commands that nobody registered.

Key contexts: `SPACE_CONTEXT` is set while a space is open. A note editor sets `EDITOR_CONTEXT`. A custom text surface sets `GlyphEditable`, so that plain-key shortcuts leave its typing alone.

## Theme

```rust
let theme = cx.theme();
div()
    .bg(theme.colors.bg_secondary)
    .text_color(theme.colors.text_primary)
    .text_size(theme.scale.text.sm)
    .line_height(theme.scale.leading(theme.scale.text.sm, 1.5))
    .rounded(theme.radius.md)
```

Import `theme::ActiveTheme` for `cx.theme()`.

- `theme.colors` has the same names as the CSS variables, in snake case.
- `theme.scale` follows the UI font size and the display boost. Use `scale.px(v)` where the CSS uses a scaled size, `rems` for rem sizes and `px` for fixed ones. `leading` rounds down as WebKit does.
- `TagTone`, `Status`, `Priority`, `TextColor`, `HighlightColor`, `CodeColors` and `HeadingPalette` give the other palettes.
- `Theme::update_settings(cx, |settings| …)` changes mode, themes, fonts, sizes, corners, frame style or custom themes in every open window.
- `CustomTheme::parse(&json)` reads the format in `src/lib/customThemes.ts`.
- `ui::animate` moves a value to a target with a duration and curve from `theme::motion`.

## Text

```rust
t!("sidebar.expand")
t!("editor:rollover.nestedCount", count = total)
t!("editor:linkSuggest.create", name = name)
```

The JSON in `src/i18n/locales` is embedded at build time. `editor:` names the JSON file, and a key without one is looked up in `shell.json`. `count` picks the plural form, and a missing key falls back to English. A test fails when a literal key is not in the English files. `app::change_language` switches live. `i18n::format_date` gives the same dates as the old app.

## Shared parts

Look in the gallery first, then in `gallery/` for how each is called.

- Tooltips: `.hinted("Label")`, or `.hint(Hint::command(Command::ToggleSidebar))` on buttons to add its shortcut.
- Menus: build one `Menu`, then use `DropdownMenu::new(id, trigger, …)` or `show_context_menu(menu, position, window, cx)`. Context menus are native on macOS and drawn by GPUI elsewhere.
- A dropdown trigger must implement `Selectable`. It must not have its own `on_click`.
- Dialogs: `DialogSpec` for any content, `ConfirmDialog` for yes or no, `TextPrompt` for one line of text. `open_sheet(&view, …)` with a `SheetFrame` shows a view that draws its own frame, such as the palette.
- Hover: `.hover_fill(HoverFill::new(color, radius))` fades a background in and out. Add it before the other children, because it is drawn as the first one. Use it in place of `.hover(|style| style.bg(…))`.
- Keyboard focus: `.focus_ring(cx)` on controls with a solid background, `.inner_focus_ring(cx)` on all others. GPUI draws a shadow behind the whole element, so an outer ring would fill a see-through one.
- Community tiles: `CommunityTiles::new(TileLayout::Card, cx)` is the layout for the About page.
- Errors from something the user did: `report_error(title, &error, window, cx)`.
- Long lists: `virtual_rows(id, count, &scroll, render)`.
- Resizing: put a `ResizeHandle` between two panes, and `.on_pane_resize(…)` on their container. `Split` does both.

## Editor

`NoteEditor` is the whole Markdown editor as one GPUI view. The `.md` file view, the search preview and embeds use it, and a side peek, a quick note, an external Markdown window or a task detail can use it the same way.

```rust
let host = Arc::new(DiskHost::new(path));
let options = EditorOptions {
    surface: Surface::Embedded,
    ..EditorOptions::default()
};
let note = cx.new(|cx| NoteEditor::new(host, options, window, cx));
let session = note.read(cx).session().downgrade();
let saves = context.saves.register(move |cx| {
    session
        .update(cx, |session, cx| session.flush(cx))
        .unwrap_or_else(|_| Task::ready(Ok(())))
});
```

A `DocumentHost` says where the text lives. Its methods run off the UI thread, except `id` and `space`.

| Host | Use |
| --- | --- |
| `CoreHost::new(NoteSpace)` | A note in an open space. Writes go through the core, so the index and other views follow |
| `DiskHost::new(path)` | A Markdown file outside a space. It has no links, tags or people. A read-only file is never written |
| `TextHost { path, text, space }` | Text that is only shown. Writing fails |

`write` gets the version that was read. It returns `Conflict` instead of writing when the file is no longer that version. `keep_copy` writes the text beside the note, and is used when the last edits cannot be saved while the editor closes.

| Option | Meaning |
| --- | --- |
| `surface` | `Pane` has the format bar, table of contents and page margins. `Embedded` has small margins and scrolls. `Inline` is as tall as its text. `Window` is a note in its own window, and `Draft` the quick note |
| `mode` | The mode the note opens in: `Edit`, `Preview` or `Raw`. `set_mode` changes it |
| `read_only` | Refuses edits in every mode |
| `placeholder` | Text of an empty note |
| `highlight` | Marks matches of a query |

- `NoteEvent` reports `ModeChanged`, `Saved`, `Conflict`, `OpenNote(path)` for a clicked note link, and `Search(query)` for a clicked tag or person. The owner decides what the last two do.
- `NoteSession` holds the text. It loads, saves 900 ms after the last edit, follows changes on disk, and writes the last edits when it is dropped. `is_dirty`, `text`, `save` and `flush` are the useful calls. `flush` returns an error when the note could not be saved.
- `run(command, …)` runs an editor command. `go_to_task(byte, …)` and `scroll_to_anchor(heading, …)` move to a place. `open_note(&context, cx)` finds the editor that is on screen.
- `note_preview(context, &NotePreview { … }, window, cx)` is a ready read-only preview.
- `PropertiesPanel::new(space, front_matter, cx)` edits a front matter block alone and emits `PropertiesEvent::Changed(block)`. Only the edited property is rewritten.

Saving keeps every byte that was not edited. `text/tests` types into each line of a set of awkward notes and compares the bytes, so add a note there when a new syntax is supported.

`present/` decides how lines, marks and blocks look, `widgets/` draws controls over them, `edits/` holds the document edits, and `session/` and `host/` load and save. The text engine is `vendor/markraft`.

The editor has no spell checker outside macOS. There, `platform/spelling.rs` asks AppKit.

## AI assistant

The panel and the Agent page show the same chat. Everything is hidden while AI is off in the settings.

- `ai::assistant` is one `Assistant` for each space. It owns the chat, the providers, the models and the history, and runs the core calls. The rules for a chat, such as what a failed answer looks like and which notes it cites, are in `glyph_core::ai_chat`.
- `ai/view/` draws one place that shows the chat. Finished answers are read-only notes (`editor::fixed_note` with `Surface::Chat`), so links, images and code follow the editor's rules. A growing answer is plain text.
- `ai/composer/` is the input. Attached notes and folders are chips in the text, and `draft.rs` turns them back into a question.
- `editor` hands over a `Passage` for "Ask AI about selection". Replacing it fails with a message when the text has changed since.
- Tools of the assistant write through the core, so open notes and lists follow the usual change events, and unsaved edits stay.

The tests talk to a small server on 127.0.0.1 in `ai/tests/server.rs`. Never test with a real provider. The moving orbs follow thinking-orbs, and its MIT licence is in `ai/orb/LICENSE.txt`.

## Settings and state

`app::settings(cx)` gives the loaded `AppSettings`. Write one with `glyph_core::api::setting_write` on the background executor. The `SettingsUpdated` event then reloads them, and `app/preferences.rs` maps them to `Theme`, the language, shortcuts and `ShellSettings`. Add a mapping there when a setting changes the look, and observe `ShellSettings` or `LoadedSettings` for the rest.

`app::update_interface_state(cx, |state| …)` changes the state file for things that are not settings, such as panel widths and recent icons.

`shell::open_space(path, window, cx)` opens a folder, or brings forward the window that already shows it. `shell::choose_space(SpaceEntry::Open, window, cx)` asks for the folder first.

## Settings dialog

`settings::init` registers the commands that open a tab. `settings/panes/` has one file or folder for each tab, `settings/parts/` the shared look, and `settings/search.rs` the search.

A pane builds rows from its `Pane`:

- `toggle(id, …)` and `choice(id, …)` read and write a setting of `glyph_core::settings::editable`, which the palette uses too. `app_toggle` is for a setting that is not in that list.
- `row(id, …)` is a row with any control. The id is the one from the settings search, so search and jumping to the row work without more code.
- `save` and `save_in_space` run a write off the UI thread and show its error in the dialog.

`settings/tests.rs` opens every search entry and fails when its row is missing. List a row there only when it is hidden until another choice is made.

## Windows and the system

There is one main window, as in the old app. Closing it hides it, and `windows::show_main_window` brings it back.

- `windows::open_window(WindowRole, options, cx, build)` opens every other window and keeps one per role. `hide`, `reveal` and `close_window` go with it. `on_close_refused` says what to do when a window cannot save.
- `windows::in_main_window(cx, …)` runs something in the main window and brings it forward, or opens it again.
- `saves_in(window, cx)` registers what a window must write. Quit waits for the saves of all windows, and stops with a message when one fails.
- `windows/quick_note/` keeps unsaved text in `quick_note_draft` of the interface state, so it is there after a restart. A `DraftHost` stores the text while the editor edits it.
- `windows/note_window/` shows a note of the open space or any Markdown file. A note of the space is saved in that space even after another one was opened.
- `windows/opened.rs` takes files and `glyph://` links from the command line and from macOS. `links.rs` keeps them until the licence is known. `glyph_core::deeplink` checks them.
- `windows/shortcuts.rs` registers the two system-wide shortcuts. Only macOS can do that. Elsewhere, and when a shortcut is taken, `ShortcutRefusal` has the reason that the settings show.

AppKit code is in `platform/`, with a safe function for each use. `native_window.rs` hides, shows and places windows, with X11 calls on Linux and a stand-in in tests. `termination.rs` lets macOS wait for our saves before it quits.

`macos/Info.plist` is the template for the app bundle. Replace `@VERSION@` with the version. A test checks its app id, file types and link scheme.

## Licence, updates and Git

- `License::status(cx)` is the loaded licence, and `License` is a global to observe. While it is locked, the shell shows only the lock screen, and commands other than links do nothing.
- `Updater::check(cx)` looks for an update and downloads it. `ready_version(cx)` is set when one can be installed. Development builds and community builds never check. Only macOS can install.
- `context.git` is the `GitSync` of the space. `sync_now` saves the open notes first. `status()` follows each phase.
- `editor/history/` is the version history of a note. Restoring saves the open notes before it writes, so Undo brings those edits back.

To see the trial and lock screen, build with `GLYPH_OFFICIAL_BUILD=1` and edit `license.json` in a test home.

## Tests

`app::testing::TestApp::start(cx)` gives a GPUI test the whole app on a temporary home folder. `.space(&[("a/b.md", "Text")])` makes a space in it. `shell::tests` has `open_shell` and `open_files`, which other areas can use to get a window with an open space.

- Motion is off in tests, so animations are at their end at once.
- The index of every test lives in one shared temporary folder, because its place can be set only once for each process. Indexing runs on its own threads: poll for the result as `palette/tests.rs` does.
- Rows, tabs and panes have names for `cx.debug_bounds`: `tree-row:PATH`, `tab:LABEL` and `pane:ID`.

## Flags

| Flag | Effect |
| --- | --- |
| `--space PATH` | Open this folder |
| `--home DIR` | Use this folder in place of the user's home for settings, index and cache |
| `--gallery` | Open the gallery in place of the main window |
| `--sample-areas` | Fill every slot with sample views. Debug builds only |
| `--command-socket PATH` | Listen for requests on a Unix socket. Debug builds only |

Any other argument is a Markdown file or `glyph://` link to open.

The socket takes one request per line and answers `ok`, a result or `error …`:

```
toggle-sidebar          run a command by its id
unhandled               list commands without a handler
open Daily/note.md      open a file
theme nord-dark         switch theme, and light or dark with it
corners sharp           default, sharp or round
frame framed            framed or frameless
language de             switch language
address glyph://…       open a link or file, as macOS would ask
reopen                  what a click on the Dock icon does
quit                    save everything and quit
```

`ok` for a command means that it was sent. A command that is not enabled at that moment does nothing.

## Compare with the old app

The port's scratch folder has two scripts, in `tools/` beside `old-app.sh`. They are not part of the repository.

```bash
SPACE=/path/to/space tools/new-app.sh 92 --sample-areas
tools/glyph-command.py 92 open-all-docs
```

`new-app.sh DISPLAY [flags]` starts Xvfb, a window manager and the debug build on that display. It reads `SPACE`, `BIN`, `SOCKET` and `SIZE` from the environment, and `SPACE=` with no value shows the welcome screen.

## Check for macOS from Linux

```bash
cargo check -p glyph-app --lib --no-default-features --target aarch64-apple-darwin
```

`desktop` is the feature that brings in `gpui_platform`, whose Metal shaders need a Mac. Without it, everything but start-up is checked. To check `platform/launch.rs` too, run it once with the feature, put an empty `stitched_shaders.metal` in the `out` folder it names, and run it again. The C code in Oniguruma needs a compiler that accepts `-arch arm64`; set `CC_aarch64_apple_darwin` to one.

## Generated assets

`build.rs` embeds `assets/`, the locales and the command manifest, and creates `IconName` from `assets/icons`. The paths to the old `src/` folder are in `build/sources.rs`; change them there when those files move.

The scripts in `tools/` made the contents of `assets/`. They read the old app's `src/` and `node_modules`:

| Script | Makes |
| --- | --- |
| `export-themes.cjs` | `themes/builtin.json`, by loading the real CSS in Chromium |
| `export-icons.cjs` | `icons/` and `icon-catalog.json` |
| `export-fonts.py` | `fonts/` |
| `export-dates.cjs` | `date-formats.json` |
| `export-relative-times.cjs` | `relative-times.json` |

`assets/canvas` is built from `native/canvas-page`. See [Canvases](#canvases).

Add an icon by running `export-icons.cjs`, or by placing `NameIcon.svg` in `assets/icons` with `currentColor` strokes.

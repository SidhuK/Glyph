# AGENTS.md

Glyph is a macOS-only Tauri app: React/TypeScript frontend in `src/` (`@` maps to `src`), Rust backend in `src-tauri/`. Write code and suggestions for macOS only.

## Commands

Run these only when the user asks. Otherwise say what wasn't checked, and flag risky changes such as note saving or the index:

```bash
vp check                       # Oxfmt, Oxlint, and TypeScript checks
vp fmt                         # Auto-format with Oxfmt
vp test                        # Vitest (jsdom, setup in src/test/setup.ts)
cd src-tauri && cargo check    # Typecheck Rust
cd src-tauri && cargo clippy   # Lint Rust
```

On the user's Mac, ask once per visual task before running `vp dev` or `vp run tauri dev`, or driving the app with computer-use, browser or simulator tools. If the user agrees, take before/after screenshots of each affected state. Without a yes, don't run or drive the app.

In Amp orbs, verify UI changes in the real app on a virtual Linux display: `amp orb services ensure` starts `.agents/visual-service`, and the orb notes describe the capture and input scripts. Take one final screenshot per affected state, and record video only when motion or interaction is under review. After two failed clicks or captures, stop guessing coordinates and diagnose the problem instead.

Before pushing to main, and only when the user asks you to push:

```bash
vp check && vp test && vp build && cd src-tauri && cargo check && cargo test
```

PRs that change the UI get before/after screenshots in a comment from `.github/workflows/visual-changes.yml`. Add a screen in `.github/visual-changes/screens.mjs`, and sample notes in `.github/visual-changes/space/`.

PR screenshots and recordings go on the `pr-assets` branch, never in `main` or a feature branch. It has no shared history with `main` and is never merged. Add files from a separate worktree (`git worktree add ../glyph-pr-assets pr-assets`) under a folder named after the PR's branch, push, and link them from the PR description as `https://raw.githubusercontent.com/SidhuK/Glyph/pr-assets/<folder>/<file>`.

## Ask first

- **Sub-agents:** for wide searches or audits, use up to 3 Sonnet agents to explore and 1 Opus agent to check, without asking. Use none for small tasks. Ask before using other models or more agents, unless the user already named them.
- **Persisted-format cutovers:** ask before a hard cutover that changes settings, durable documents or the index schema. Otherwise cut over hard with no backward-compatibility shims, and don't suggest compatibility layers unless core functionality is broken.
- **Suppressions:** `oxlint-disable`, `@ts-ignore` and `@ts-expect-error` need explicit human approval.
- **New test files:** only when asked. Updating existing tests that your change breaks is fine.

## Rust and Tauri invariants

- Keep the backend compiling on Linux so orb previews build: put macOS-only APIs (AppKit, `title_bar_style`, `RunEvent::Opened` and similar) behind `#[cfg(target_os = "macos")]`.
- New Tauri command: implement it under `src-tauri/src/`, register it in `lib.rs`, and add its types to `TauriCommands` in `src/lib/tauri.ts`.
- Wrap blocking work (filesystem walks, SQLite, git subprocesses) in `tauri::async_runtime::spawn_blocking`. Never block the async runtime.
- Resolve the space per window with `space_state.root_for_window(&window)`. There is no single global active space.
- Build space paths with `paths::join_under()` to prevent traversal.
- Write files with `io_atomic::write_atomic()`.
- Check user-supplied URLs with the SSRF checks in `net.rs`.
- Any code path that writes a note must reindex it and emit a typed `space:fs_changed` event. The SQLite index is derived and must never go stale after a write.
- Persisted JSON documents carry a `version` field, set from each store's own version constant.
- Use serde for serialization and tracing for logs.

## Cross-cutting rules

- Never call `invoke()` in a loop over paths or notes. Use a batch command or add one.
- A new setting needs a default value, load-time normalization of legacy or invalid values, a `settings:updated` emit, Rust runtime sync when native code reads it, and a `settingsSearch.ts` entry.
- All user-facing strings go through i18next. Add new keys to every locale in `src/i18n/locales/`, except where the text matches English (it falls back). Native menu labels go through `set_menu_labels`.

## Frontend rules

- No new `useEffect`. Existing ones can stay. Use derived values during render, event handlers for user actions, and `key` for resets. See https://react.dev/learn/you-might-not-need-an-effect.
- IPC, filesystem and other async work goes in React Query queries and mutations, not hand-rolled `isSaving`-style booleans. Shared UI state goes in Context, not prop drilling.
- Large lists, tables, boards and timelines use the existing TanStack Virtual patterns.
- Don't use `setTimeout` to sequence state, wait for rendering or paper over races. Debounce, retry, focus or transient-UI timers need cleanup and a named delay constant. No raw `setInterval` in components; use React Query polling.
- No `any`; use `unknown` and narrow. No `as` assertions except `as const`; prefer narrowing, `satisfies` or explicit annotations.
- Use refs for DOM handles, imperative APIs, timers and measurement, not as hidden mutable state.
- Surface failed user-initiated actions as errors. No silent fallbacks.

## Change discipline

- Never add code comments. Use names, small functions and types so the code explains itself. If a comment would explain a workaround or a surprise in our own code, fix the code instead. If it would guard a constraint (`do not remove`, `keep in sync with X`), encode that constraint as a type, runtime check or test. The one exception is a short note on something we can't change, such as a macOS or upstream library bug, with a link to it.
- Prefer fixes that delete or narrow existing code. Add files, commands, shortcuts or abstractions only when the existing code can't support the fix, never as a wrapper around code that should have been narrowed.
- Keep files around 200 lines. Split into a subfolder when one grows well past that, and extract hooks or subcomponents when a TSX file mixes rendering, state, effects and commands.

# What differs from upstream

The crates in this folder are Markraft at the commit in `UPSTREAM_COMMIT`, with
the changes below. To see them exactly, compare each crate with the same folder
under `crates/` upstream. `markraft-math` and every `Cargo.toml` are
untouched.

To update: check out the new upstream commit, copy the crates over these, bring
the changes below back one group at a time, run the tests of every crate and
then those of `glyph-app`, and write the new commit to `UPSTREAM_COMMIT`.

**Fix** marks a fault of upstream's that could be offered back to it.
**Glyph** marks what only this app wants, because the old app did it so or its
notes hold it.

## markraft-core

- **Glyph.** The arrows and Backspace step over the tags of a colour span, which
  are never shown (`kind/chains.rs`, `kind/conceal.rs`). `move_grapheme` takes
  the document types for it. `DocTypes` has a `text_color`.
- **Glyph.** `DocumentKind::is_markup_source` lets the host read source copied
  from a code editor as text (`kind/mod.rs`).
- **Fix, speed.** A line's text is kept apart from its ancestors
  (`LineContent` in `projection/mod.rs`), and `Line::same_but_counted` says that
  only the number of blocks above it changed. A block added at the top of a long
  note no longer shapes every line below again.
- **Fix, speed.** `mapped_matches` in `kind/reading.rs` counts characters on from
  the hit before, not from the start of the text for every hit.

## markraft-commonmark

What a note may hold:

- **Glyph.** A task box keeps any status, `[/]` or `[>]` (`TASK_STATUS_ATTR`).
- **Glyph.** Named text and highlight colours: `TEXT_COLOR`, `COLOR_ATTR`,
  `Formatter::set_color`, and the exact tags the old app wrote (`color_tags` in
  `preset.rs`).
- **Glyph.** `^a^`, `~a~` and `:smile:` are plain text, as in the old editor
  (`parse/mod.rs`, `styles.rs`, `escape.rs`, `derive.rs`).
- **Glyph.** A paragraph that is one `<img>` tag is that picture (`lone_image`).
- **Glyph.** `[!note] ` typed in a quote is turned into a callout by the app, and
  a `<details>` block is drawn by it, so both are out of the preset
  (`extensions.rs`, `html/preview.rs`).
- **Glyph.** `HtmlRules::overriding` puts a host's rule before the preset's.

What an edit keeps:

- **Fix.** A code fence keeps what follows its language, ```` ```js title="a" ````
  (`info` in `schema.rs`, `split_info`). It was dropped when the block was
  written again.
- **Fix.** `aligned.rs`: an edit in a block that cannot be patched in place is
  carried into the block's own lines, so only the lines it changed are spelled
  anew. Without it a table in a list, or a list indented with tabs, was written
  again whole.
- **Fix.** `source.rs`: a list keeps its own numbers when an item's text changes
  (`keeps_ordinals`); a check that fails is tried again over more blocks before
  the edit is refused (`WIDE`, `FAR`); boxes with any status and rows with fewer
  cells than the header are patched; spaces typed at a line's end stay.
- **Fix.** `source.rs`: a document whose edit was accepted can always be written
  (`SourceDocument::written`), and a block whose end lies before its start,
  as comrak reports for a paragraph right above a table, no longer panics.
- **Fix.** `parse/inline.rs`: a link definition in a list item indented with a
  tab, and the cells of table rows indented further than their header, are read
  from the right columns. They were shown as nothing, and lost by an edit there.
- **Fix.** `parse/mod.rs`: a definition that ends a list which another list
  follows is read once. It was read twice, and typing near it was refused. The
  same goes for a line of an item's indented code block that looks like one.
- **Fix.** `source.rs`: a table row whose last cell ends in `\|` no longer
  panics when it is edited.
- **Fix.** `source.rs`: text typed into a table whose header is empty gets a
  space on both sides, `| a |`. It was written `|a |`.
- **Fix.** `aligned.rs`: a line that starts with a wide space, such as the one
  Japanese paragraphs begin with, no longer panics when it is written again.
- **Fix.** `parse/inline.rs`, `rules/commonmark.rs`: a definition before an ATX
  heading, and a divider that ends a list, are read as what the file holds.
- **Fix.** `extensions.rs`: the second half of a list cut in two goes on counting.
- **Fix, speed.** Definitions are read only where an edit changed something
  (`definitions_changed` in `textblock.rs`), and only blocks holding a `]` look
  them up.
- **Fix, speed.** `extensions.rs`: a paste that replaces nothing and holds text is
  known to change characters without reading all of it once for every block in it
  (`edits_characters`).

`tests/glyph.rs` holds the tests of these; the expected documents in the other
test files name the two new attributes and leave out what was taken from the
preset.

## markraft-gpui

- **Glyph.** `present.rs`: a `Presenter` the host sets decides how each line
  looks — sizes, indents, folding, labels, chips, fills — and draws widgets over
  the text. Every other file asks it where it would otherwise use its own
  look, and does as upstream where there is none. This is most of the diff.
- **Glyph.** `style.rs`: fonts, sizes, colours and paddings that were constants
  are fields with the old constants as defaults.
- **Glyph.** `images.rs`: `set_image_loader` hands every picture's address to the
  host, so that the app's own checks decide what is read or fetched.
- **Glyph.** `lib.rs`: a read-only state, `set_transaction_guard`, `paste_plain`,
  and what a host needs to place things beside the text (`placed_text`,
  `bounds_of`, `position_at`, scrolling, `wiki_link_under` in `wiki.rs`).
  `extension.rs`: `as_extension`, and `EditorCx::app`.
- **Fix.** `images.rs`: a picture's size is read before it is decoded, and one of
  more than 128 million pixels is refused, because gpui would allocate whatever
  the file asks for. A picture larger than a texture can be, or than any window
  shows, is kept smaller while it still counts as its own size
  (`Picture::reduced`), and an SVG file counts as the size it names rather than
  the doubled one gpui draws.
- **Fix.** `surface/atoms.rs`, `surface/runs.rs`: a picture's label and a
  formula's error use `EditorStyle::chrome_font` instead of the system's face.
- **Fix.** `lib.rs`: a caret in view stays in view when a drawing above it loads.
- **Fix, speed.** `surface/lines.rs`: after an edit, lines out of view are checked
  in later frames (`unchecked`), and a page is only read for pictures when it
  names one (`may_picture`). They wait until no key has been typed for a quarter
  of a second (`Unmeasured`, `measure_later` in `layout.rs`).
- **Glyph.** `lib.rs`: `sync_presenter` is public, so that the host reads the
  headings of the newest text in the frame that draws the key.
- **Fix, speed.** `surface/atoms.rs`, `surface/runs.rs`,
  `surface/layout_line.rs`: the spans, the widenings and the rows of a line are
  in order, and are walked or searched as such. Each was looked through from the
  start for every piece of the line, which took minutes for a line of a megabyte.
  `surface/paint.rs` paints only the fills in view.
- **Fix.** `surface/paint.rs`: a chip beside a picture sits on the line's text.
  It was drawn in the middle of the picture's height.

## markraft-media

- **Glyph.** `MAX_IMAGE_BYTES` is 128 MB rather than 16, because the old app
  showed a picture of any size. `markraft-gpui` exports it.

## markraft-syntax, markraft-vim

- **Glyph.** Four more tones: numbers, types, annotations and variables.
- **Glyph.** `:s` says whether its line asked for either case, so the app can
  follow the search's setting (`ignore_case: Option<bool>`).

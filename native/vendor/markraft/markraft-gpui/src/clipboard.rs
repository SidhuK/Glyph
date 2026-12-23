//! The system clipboard, in three flavours.
//!
//! A copy writes the selected [`Slice`] three times: as HTML, which is what a
//! word processor takes; as the document kind's own markup, which is the item's
//! text and what every plain-text reader sees; and as JSON in the item's
//! metadata, which is what another Markraft window reads back so that a round
//! trip is exact. The JSON holds what the kind says a copy carries
//! ([`Codecs::copied`]), which for a kind that spells its marks in the text is
//! the selection with the spelling it needs to keep them. A paste prefers that
//! JSON, then the HTML flavour another application left, then the text read as
//! markup. A plain paste reads the text as [`Codecs::from_text`] does.
//!
//! Only the JSON is this crate's own: it needs the schema and nothing else. The
//! other two flavours come from the host's [`Codecs`], so the view never learns
//! which document kind it is editing.

use gpui::{App, ClipboardItem, Global};
use markraft_core::kind::DocTypes;
use markraft_core::{EditorState, Fragment, Schema, Selection, Slice, kind::Codecs};

/// Inside formula delimiters, clipboard text is TeX rather than a Markdown
/// fragment. Keep its line breaks in this textblock instead of creating lists
/// or splitting a display formula into paragraphs.
pub(crate) fn math_source_paste(
    state: &EditorState,
    types: &DocTypes,
    text: &str,
) -> Option<markraft_core::TransactionSpec> {
    types.math?;
    let projection = markraft_core::projection::projection_of(state);
    let selection = state.selection();
    let index = projection.line_at(selection.from(state.doc()))?;
    let line = projection.line(index)?;
    let source = projection.line_text(index)?;
    let range = selection.from(state.doc())..selection.to(state.doc());
    if !crate::math_spans::formula_spans(line, source, types)
        .iter()
        .any(|span| span.selection_within(line, range.clone()))
    {
        return None;
    }
    let schema = state.schema();
    let mut nodes = Vec::new();
    for (index, part) in text.replace("\r\n", "\n").split('\n').enumerate() {
        if index > 0 {
            nodes.push(
                schema
                    .create(
                        types.hard_break?,
                        Default::default(),
                        Default::default(),
                        Fragment::empty(),
                    )
                    .ok()?,
            );
        }
        if !part.is_empty() {
            nodes.push(schema.text(part));
        }
    }
    markraft_core::commands::replace_selection(Slice::from_fragment(Fragment::from_nodes(nodes)))(
        state,
    )
}

/// A selection from the start of a list item's text into a later item of the
/// same list, as whole items in their list: pasted, it is
/// the list it was, where the open slice the selection spells would make its
/// first item a paragraph. `None` for every other selection.
pub(crate) fn whole_items(state: &EditorState, types: &DocTypes) -> Option<Slice> {
    let doc = state.doc();
    let schema = state.schema();
    let selection = state.selection();
    if !matches!(selection, Selection::Text { .. }) {
        return None;
    }
    let (from, to) = (selection.from(doc), selection.to(doc));
    let start = doc.resolve(from).ok()?;
    let text = (1..=start.depth())
        .rev()
        .find(|&depth| start.node(depth).is_textblock(schema))?;
    // Inline containers the caret sits in open no text of their own.
    let hidden = start.depth() - text;
    if text < 2 || start.pos().checked_sub(hidden) != Some(start.start(text)) {
        return None;
    }
    let item = text - 1;
    let list = item - 1;
    if !types.is_item(start.node(item).type_id())
        || !types.is_list(start.node(list).type_id())
        || start.index(item) != 0
        || to <= start.after(item)
        || to >= start.end(list)
    {
        return None;
    }
    let items = doc.slice(start.before(item), to).ok()?;
    Some(Slice::new(
        Fragment::from_node(start.node(list).copy(items.content().clone())),
        0,
        items.open_end() + 1,
    ))
}

#[derive(Clone, Copy)]
pub(crate) enum PasteMode {
    Formatted,
    Plain,
    Markdown,
}

/// The representation requested explicitly by an editor's Copy As menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyFormat {
    PlainText,
    Markdown,
    HtmlCode,
    RichText,
}

/// Prepare every representation before touching the clipboard. In particular,
/// HTML source is only text; a rich copy also carries semantic HTML and an
/// exact fragment for a paste back into the editor.
pub(crate) struct PreparedCopy {
    text: String,
    metadata: Option<String>,
    html: Option<String>,
}

pub(crate) fn prepare_copy(
    schema: &Schema,
    codecs: Option<&dyn Codecs>,
    types: &DocTypes,
    slice: &Slice,
    format: CopyFormat,
) -> Option<PreparedCopy> {
    if slice.is_empty() {
        return None;
    }
    let mut result = PreparedCopy {
        text: String::new(),
        metadata: None,
        html: None,
    };
    result.text = match format {
        CopyFormat::PlainText => codecs.map_or_else(
            || markraft_core::kind::conceal::slice_text(schema, types.syntax, slice),
            |codecs| codecs.to_text(slice),
        ),
        CopyFormat::Markdown => {
            let codecs = codecs?;
            codecs.to_markup(&codecs.copied(slice))?
        }
        CopyFormat::HtmlCode => {
            let codecs = codecs?;
            codecs.to_html(&codecs.copied(slice))?
        }
        CopyFormat::RichText => {
            let codecs = codecs?;
            result.html = Some(codecs.to_html(&codecs.copied(slice))?);
            result.metadata = Some(metadata(schema, codecs, slice));
            codecs.to_text(slice)
        }
    };
    Some(result)
}

pub(crate) fn write_prepared(copy: PreparedCopy, cx: &mut App) {
    cx.write_to_clipboard(match copy.metadata {
        Some(metadata) => ClipboardItem::new_string_with_metadata(copy.text, metadata),
        None => ClipboardItem::new_string(copy.text),
    });
    if cx.has_global::<SystemPasteboard>()
        && let Some(html) = copy.html
    {
        platform::write_html(&html);
    }
}

const METADATA_PREFIX: &str = "markraft-fragment-v1:";

/// The string flavour of `slice`: the kind's markup, or its plain text when the
/// kind has no markup of its own.
pub(crate) fn markup(codecs: &dyn Codecs, slice: &Slice) -> String {
    codecs
        .to_markup(slice)
        .unwrap_or_else(|| codecs.to_text(slice))
}

/// Marks an app whose clipboard is the system pasteboard, so copies carry an HTML
/// flavour and pastes read one. It is only for the running app: AppKit's pasteboard
/// is not thread-safe, `#[gpui::test]`s run on many threads at once, and a test
/// must neither read nor overwrite what the person running it has copied.
struct SystemPasteboard;

impl Global for SystemPasteboard {}

/// Let copies and pastes in `cx` use the system pasteboard's HTML flavour. Call it
/// once from the app's startup; without it the clipboard carries text and metadata.
pub fn use_system_pasteboard(cx: &mut App) {
    cx.set_global(SystemPasteboard);
}

/// Put a whole `document` on the clipboard as a copy the host makes outside the
/// editor, such as a note as rich text: `text` for other apps' plain flavour,
/// `html` as the rich one, and the document itself as the metadata an editor
/// pastes from, so a paste back into one restores the note rather than reading
/// the presentation HTML. Without [`use_system_pasteboard`] there is no HTML.
pub fn write_rich_text(
    schema: &Schema,
    codecs: &dyn Codecs,
    document: &markraft_core::Node,
    text: String,
    html: &str,
    cx: &mut App,
) {
    let slice = Slice::new(document.content().clone(), 0, 0);
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
        text,
        metadata(schema, codecs, &slice),
    ));
    if cx.has_global::<SystemPasteboard>() {
        platform::write_html(html);
    }
}

pub(crate) const SMART_PREFIX: &str = "markraft:smart-paste:";

pub(crate) fn smart_item(item: &ClipboardItem, cx: &App) -> bool {
    item.metadata()
        .is_some_and(|metadata| metadata.starts_with(SMART_PREFIX))
        || (cx.has_global::<SystemPasteboard>() && platform::is_smart(item.text().as_deref()))
}

pub(crate) fn write(
    schema: &Schema,
    codecs: &dyn Codecs,
    slice: &Slice,
    smart: bool,
    cx: &mut App,
) {
    let metadata = format!(
        "{}{}",
        if smart { SMART_PREFIX } else { "" },
        metadata(schema, codecs, slice)
    );
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
        markup(codecs, slice),
        metadata,
    ));
    if smart && cx.has_global::<SystemPasteboard>() {
        platform::write_smart();
    }
    // The rich flavour goes on the same item, after it has been written.
    if cx.has_global::<SystemPasteboard>()
        && let Some(html) = codecs.to_html(slice)
    {
        platform::write_html(&html);
    }
}

/// The metadata flavour of `slice`: what the kind says a copy of it carries.
fn metadata(schema: &Schema, codecs: &dyn Codecs, slice: &Slice) -> String {
    format!("{METADATA_PREFIX}{}", codecs.copied(slice).to_json(schema))
}

/// The slice a metadata flavour holds.
fn from_metadata(schema: &Schema, metadata: &str) -> Option<Slice> {
    let metadata = metadata.strip_prefix(SMART_PREFIX).unwrap_or(metadata);
    let json = metadata.strip_prefix(METADATA_PREFIX)?;
    let value = serde_json::from_str(json).ok()?;
    Slice::from_json(schema, &value).ok()
}

/// The slice `item` holds, read according to `mode`.
///
/// `None` means there is nothing this editor can paste as structure; the caller
/// falls back to inserting the item's text literally.
pub(crate) fn read_fragment(
    schema: &Schema,
    codecs: &dyn Codecs,
    item: &ClipboardItem,
    mode: PasteMode,
    cx: &App,
) -> Option<Slice> {
    let text = item.text();
    if matches!(mode, PasteMode::Markdown) {
        return text.and_then(|text| codecs.from_markup(&text));
    }
    if let Some(slice) = item
        .metadata()
        .and_then(|metadata| from_metadata(schema, metadata))
    {
        return Some(slice);
    }
    if cx.has_global::<SystemPasteboard>()
        && let Some(html) = platform::read_html(text.as_deref())
        && let Some(slice) = codecs.from_html(&html)
        && !text
            .as_deref()
            .is_some_and(|text| codecs.is_markup_source(text, &slice))
    {
        return Some(slice);
    }
    text.and_then(|text| codecs.from_markup(&text))
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeHTML, NSPasteboardTypeString};
    use objc2_foundation::{NSArray, NSString};

    /// The HTML flavour on the pasteboard, when it belongs to the item being
    /// pasted: the pasteboard's plain text is the item's `text`. An item a host
    /// built rather than read from the pasteboard is not read through HTML
    /// someone else put there.
    pub(super) fn read_html(text: Option<&str>) -> Option<String> {
        let pasteboard = NSPasteboard::generalPasteboard();
        // AppKit's immutable type names are process-global; no owner is retained.
        let plain = pasteboard
            .stringForType(unsafe { NSPasteboardTypeString })
            .map(|value| value.to_string());
        if plain.as_deref() != text {
            return None;
        }
        pasteboard
            .stringForType(unsafe { NSPasteboardTypeHTML })
            .map(|value| value.to_string())
    }

    // AppKit's interoperable marker is also emitted by WebKit. It has no payload.
    const SMART_TYPE: &str = "NeXT smart paste pasteboard type";

    pub(super) fn write_smart() {
        let pasteboard = NSPasteboard::generalPasteboard();
        let kind = NSString::from_str(SMART_TYPE);
        unsafe {
            pasteboard.addTypes_owner(&NSArray::from_slice(&[kind.as_ref()]), None);
        }
        pasteboard.setString_forType(&NSString::from_str(""), &kind);
    }

    pub(super) fn is_smart(text: Option<&str>) -> bool {
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard
            .stringForType(unsafe { NSPasteboardTypeString })
            .map(|value| value.to_string())
            .as_deref()
            == text
            && pasteboard
                .availableTypeFromArray(&NSArray::from_slice(&[
                    NSString::from_str(SMART_TYPE).as_ref()
                ]))
                .is_some()
    }

    pub(super) fn write_html(html: &str) {
        let pasteboard = NSPasteboard::generalPasteboard();
        // AppKit's HTML importer otherwise guesses a legacy encoding for the
        // UTF-8 bytes on the pasteboard, corrupting non-ASCII text in other apps.
        let html = format!("<meta charset=\"utf-8\">{html}");
        // Add the HTML representation to GPUI's existing text + metadata item.
        // A nil owner is valid because the data is supplied synchronously below.
        unsafe {
            pasteboard.addTypes_owner(&NSArray::from_slice(&[NSPasteboardTypeHTML]), None);
            pasteboard.setString_forType(&NSString::from_str(&html), NSPasteboardTypeHTML);
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    pub(super) fn read_html(_: Option<&str>) -> Option<String> {
        None
    }

    pub(super) fn write_html(_: &str) {}
    pub(super) fn write_smart() {}
    pub(super) fn is_smart(_: Option<&str>) -> bool {
        false
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use markraft_commonmark::{CommonMarkCodecs, commonmark_schema};

    #[test]
    fn explicit_html_source_and_rich_text_have_distinct_clipboard_flavours() {
        let schema = commonmark_schema();
        let codecs = CommonMarkCodecs::new(schema.clone(), Default::default());
        let types =
            DocTypes::from_schema_names(&schema, &markraft_commonmark::commonmark_doc_type_names());
        let slice = codecs.from_markup("**你好** &amp; `λ`").unwrap();
        let source =
            prepare_copy(&schema, Some(&codecs), &types, &slice, CopyFormat::HtmlCode).unwrap();
        let rich =
            prepare_copy(&schema, Some(&codecs), &types, &slice, CopyFormat::RichText).unwrap();
        assert_eq!(
            source.text,
            "<p><strong>你好</strong> &amp; <code>λ</code></p>"
        );
        assert!(source.html.is_none());
        assert!(source.metadata.is_none());
        assert_eq!(rich.text, "你好 & λ");
        assert_eq!(rich.html.as_deref(), Some(source.text.as_str()));
        assert_eq!(
            from_metadata(&schema, rich.metadata.as_deref().unwrap()),
            Some(codecs.copied(&slice)),
        );
    }

    fn math_paste_at(source: &str, range: std::ops::Range<usize>) -> Option<String> {
        let state = crate::typeahead::tests::state_of(source);
        let types = DocTypes::from_schema_names(
            state.schema(),
            &markraft_commonmark::commonmark_doc_type_names(),
        );
        let projection = markraft_core::projection::projection_of(&state);
        let line = &projection.lines()[0];
        let selected = state
            .update([
                markraft_core::TransactionSpec::new().selection(Selection::text(
                    line.offset_to_pos(range.start).unwrap(),
                    line.offset_to_pos(range.end).unwrap(),
                )),
            ])
            .unwrap();
        let edit = math_source_paste(selected.state(), &types, "α\n+ β")?;
        let applied = selected.state().update([edit]).unwrap();
        Some(
            markraft_core::projection::projection_of(applied.state())
                .plain_text()
                .to_owned(),
        )
    }

    #[test]
    fn formula_paste_accepts_body_edges_and_preserves_literal_line_breaks() {
        assert_eq!(math_paste_at("$$x$$", 2..3).as_deref(), Some("$$α\n+ β$$"));
        assert_eq!(
            math_paste_at("$$\n\n$$", 3..3).as_deref(),
            Some("$$\nα\n+ β\n$$")
        );
        assert_eq!(math_paste_at("$`x`$", 2..3).as_deref(), Some("$`α\n+ β`$"));
    }

    #[test]
    fn formula_paste_does_not_replace_delimiters_or_reinterpret_other_source() {
        for (source, range) in [
            ("$$x$$", 1..3),
            ("$$x$$", 2..4),
            ("$`x`$", 1..3),
            ("$`x`$", 2..4),
            ("$$", 1..1),
            ("`$$x$$`", 3..3),
            ("```tex\n$$x$$\n```", 3..3),
            ("costs $5 and $10", 7..7),
            ("$x$ and $y$", 1..9),
        ] {
            assert!(math_paste_at(source, range).is_none(), "{source}");
        }
    }

    #[gpui::test]
    fn a_rich_text_copy_pastes_back_as_the_document(cx: &mut gpui::TestAppContext) {
        let schema = commonmark_schema();
        let codecs = CommonMarkCodecs::new(schema.clone(), Default::default());
        let document = markraft_commonmark::from_markdown(&schema, "Area $x^2$ **ok**").unwrap();
        cx.update(|cx| {
            write_rich_text(
                &schema,
                &codecs,
                &document,
                "Area x^2 ok".into(),
                "<p>Area <img src=\"data:image/png;base64,AAAA\"> ok</p>",
                cx,
            );
            let item = cx.read_from_clipboard().expect("an item");
            assert_eq!(item.text().as_deref(), Some("Area x^2 ok"));
            let pasted =
                read_fragment(&schema, &codecs, &item, PasteMode::Formatted, cx).expect("a slice");
            assert_eq!(markup(&codecs, &pasted), "Area $x^2$ **ok**");
        });
    }

    #[test]
    fn a_slice_survives_the_metadata_round_trip() {
        let schema = commonmark_schema();
        let codecs = CommonMarkCodecs::new(schema.clone(), Default::default());
        let slice = codecs
            .from_markup("**bold** and `code`")
            .expect("a fragment");
        let json = slice.to_json(&schema);
        let back = Slice::from_json(&schema, &json).expect("the same slice");
        assert_eq!(back, slice);
        assert_eq!(markup(&codecs, &slice), "**bold** and `code`");
    }

    /// Copying the inside of a styled span and pasting it in the same kind
    /// keeps the style: the copy carries the delimiters the selection left out.
    #[test]
    fn a_copied_span_pastes_with_its_style() {
        use markraft_core::commands::{replace_selection, run_command};
        let state = crate::typeahead::tests::state_of("x **bold** y\n\nz");
        let schema = state.schema().clone();
        let codecs = CommonMarkCodecs::new(schema.clone(), Default::default());
        // `bold`, without the `**` either side.
        let (from, to) = (1 + 4, 1 + 8);
        let slice = state.doc().slice(from, to).expect("a slice");
        assert_eq!(
            markup(&codecs, &slice),
            "bold",
            "Markdown is the text verbatim"
        );
        let pasted = from_metadata(&schema, &metadata(&schema, &codecs, &slice)).expect("JSON");
        let end = state.doc().content_size() - 1;
        let at_end = state
            .update([markraft_core::TransactionSpec::new()
                .selection(markraft_core::Selection::cursor(end))])
            .unwrap()
            .state()
            .clone();
        let after = run_command(&at_end, &replace_selection(pasted))
            .expect("the paste runs")
            .expect("the paste applies")
            .state()
            .clone();
        assert_eq!(
            markraft_commonmark::to_markdown(&schema, after.doc()),
            "x **bold** y\n\nz**bold**"
        );
        // A span copied whole, delimiters and all, is carried as it is.
        let whole = state.doc().slice(1 + 2, 1 + 10).expect("a slice");
        assert_eq!(codecs.copied(&whole), whole);
    }

    /// Items copied from the start of one into another come as the list they
    /// were in, and paste as that list; a selection that starts inside an
    /// item's text, or stays in one item, copies as it always has.
    #[test]
    fn items_copied_from_an_items_start_paste_as_a_list() {
        use markraft_core::commands::{replace_selection, run_command};
        let state = crate::typeahead::tests::state_of("x\n\n- a\n- bc\n- d");
        let schema = state.schema().clone();
        let types = crate::typeahead::tests::types_of(&state);
        let codecs = CommonMarkCodecs::new(schema.clone(), Default::default());
        let select = |from: usize, to: usize| {
            state
                .update(
                    [markraft_core::TransactionSpec::new().selection(Selection::text(from, to))],
                )
                .unwrap()
                .state()
                .clone()
        };
        let text = markraft_core::projection::projection_of(&state);
        let (a, b) = (text.lines()[1].from(), text.lines()[2].from());
        let selected = select(a, b + 1);
        let slice = whole_items(&selected, &types).expect("whole items");
        assert_eq!(markup(&codecs, &slice), "- a\n- b");
        let at_x = crate::typeahead::tests::at(&state, 2);
        let pasted = run_command(&at_x, &replace_selection(slice))
            .expect("the paste runs")
            .expect("the paste applies")
            .state()
            .clone();
        // Pasted after `x`, the items join the list that follows, as two
        // neighbouring lists of one kind read in Markdown.
        assert_eq!(
            markraft_commonmark::to_markdown(&schema, pasted.doc()),
            "x\n\n- a\n- b\n- a\n- bc\n- d"
        );
        assert_eq!(
            whole_items(&select(a + 1, b + 1), &types),
            None,
            "inside the text"
        );
        assert_eq!(whole_items(&select(a, a + 1), &types), None, "one item");
    }

    /// A plain paste keeps every character literal.
    #[test]
    fn plain_text_stays_the_characters_it_is() {
        let codecs = CommonMarkCodecs::new(commonmark_schema(), Default::default());
        let slice = codecs.from_text("*a* _b_\n# c");
        assert_eq!(codecs.to_text(&slice), "*a* _b_\n# c");
        assert_eq!(
            codecs.to_markup(&slice).as_deref(),
            Some("\\*a\\* \\_b\\_\n\n\\# c")
        );
    }

    #[test]
    fn the_rich_flavour_is_html_another_application_can_read() {
        let schema = commonmark_schema();
        let codecs = CommonMarkCodecs::new(schema.clone(), Default::default());
        let slice = codecs
            .from_markup("**bold** and `code`")
            .expect("a fragment");
        let html = codecs.to_html(&slice).expect("an HTML flavour");
        assert_eq!(html, "<p><strong>bold</strong> and <code>code</code></p>");
        // And it is what the paste path reads when there is no metadata.
        assert_eq!(codecs.from_html(&html).as_ref(), Some(&slice));
    }

    #[gpui::test]
    fn smart_marker_preserves_rich_clipboard_roundtrip(cx: &mut gpui::TestAppContext) {
        let schema = commonmark_schema();
        let codecs = CommonMarkCodecs::new(schema.clone(), Default::default());
        let document = markraft_commonmark::from_markdown(&schema, "**word**").unwrap();
        let slice = Slice::new(document.content().clone(), 0, 0);
        cx.update(|cx| {
            write(&schema, &codecs, &slice, true, cx);
            let item = cx.read_from_clipboard().unwrap();
            assert!(smart_item(&item, cx));
            let pasted = read_fragment(&schema, &codecs, &item, PasteMode::Formatted, cx).unwrap();
            assert_eq!(markup(&codecs, &pasted), "**word**");
            write(&schema, &codecs, &slice, false, cx);
            assert!(!smart_item(&cx.read_from_clipboard().unwrap(), cx));
        });
    }
}

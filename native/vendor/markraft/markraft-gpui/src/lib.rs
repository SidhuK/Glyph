//! Native editing adapter. The core owns document semantics; the host owns persistence.
//!
//! The view holds an [`EditorState`] built from the host's schema and
//! extensions. Every edit is a [`TransactionSpec`] or a
//! [`markraft_core::commands::Command`] from the catalogue; nothing here
//! touches the tree. Everything drawn comes from the state's
//! [`markraft_core::projection::Projection`].

#![cfg_attr(coverage_nightly, feature(coverage_attribute))]
mod accessibility;
mod animation;
mod callout;
mod caret;
mod clipboard;
mod completion;
mod context;
mod emoji;
#[cfg(test)]
mod equation_integration;
mod extension;
mod find;
mod footnotes;
mod format_state;
mod images;
pub mod ime;
mod layout;
mod links;
mod math;
mod math_edit;
mod math_spans;
mod maths;
mod messages;
mod present;
mod replace;
mod scrollbar;
mod search;
mod shaping;
mod shown;
mod single_line;
mod smart_clipboard;
mod style;
mod surface;
mod syntax;
mod typeahead;
mod wiki;
mod word_boundary;
pub use callout::{Tone as CalloutTone, callout_heading, callout_tone};
pub use clipboard::{CopyFormat, use_system_pasteboard, write_rich_text};
pub use context::{
    ContextAction, ContextFontRun, ContextRequest, ContextTarget, ContextText, ContextTextMap,
    ContextTextPresentation, EditCapabilities, TextTransformation,
};
pub use emoji::{EmojiInsertion, EmojiShortcodes, emoji_menu};
pub use extension::{
    ActionHandler, CaretShape, EXTENSION_ORIGIN_PREFIX, EditorCx, Extension, ExtensionHandle,
    ExtensionPayload, InputPolicy, Overlay, Update,
};
pub use find::{FindStatus, ReplaceLines, ReplaceOutcome};
pub use markraft_core::commands::ColumnAlignment;
pub use markraft_core::kind::{CalloutAttrs, DocTypes, DocumentKind, Formatting, PlainKind};
use markraft_core::kind::{chains, conceal, reorder};
pub use markraft_media::MAX_IMAGE_BYTES;
pub use messages::{EditorMessage, EditorMessages};
pub use present::{
    Chip, Label, LineLook, PlacedCell, PlacedLine, Presenter, Scene, SharedPresenter, Span,
    SpanFill, SpanLook, TextLook, Widget,
};
pub use scrollbar::Scrollbar;
pub use search::FindQuery;
pub use style::EditorStyle;
pub use syntax::{canonical_language, code_languages};
pub use typeahead::{Typeahead, TypeaheadItem, TypeaheadProvider};

use extension::AnchoredOverlay;
use gpui::{prelude::*, *};
use markraft_core::commands::{Command, Direction};
use markraft_core::projection::{Projection, projection_of};
use markraft_core::protocol::event;
use markraft_core::{
    Attrs, EditorState, EditorStateConfig, MarkSet, MarkTypeId, Node, NodeTypeId, Schema,
    Selection, Transaction, TransactionSpec, history::HistoryConfig,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};
use surface::{EditorSurface, FrameLayout, LayoutLine, ShapeInput};

/// How long a pause splits one typing session from the next, in milliseconds.
const TYPING_GROUP_DELAY: u64 = 750;

/// What an editor calls itself until its host gives it a name of its own.
const DEFAULT_ARIA_LABEL: &str = EditorMessage::TextEditor.english();

// All bindings are scoped so embedding hosts retain their own shortcuts.
actions!(
    markraft,
    [
        Backspace,
        Delete,
        Enter,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        Home,
        End,
        SelectHome,
        SelectEnd,
        SelectAll,
        Copy,
        Cut,
        Paste,
        PastePlain,
        PasteMarkdown,
        Indent,
        Outdent,
        MoveBlockUp,
        MoveBlockDown,
        Undo,
        Redo,
        Bold,
        Italic,
        Code,
        Strikethrough,
        Paragraph,
        Heading,
        Heading2,
        Heading3,
        Heading4,
        Heading5,
        Heading6,
        Quote,
        CodeBlock,
        Ordered,
        Bullet,
        Task,
        ToggleTask,
        ChooseCodeLanguage,
        CopyCodeBlock,
        CharacterPalette,
        LineBreak,
        WordLeft,
        WordRight,
        SelectWordLeft,
        SelectWordRight,
        DeleteWordBackward,
        DeleteWordForward,
        DocumentStart,
        DocumentEnd,
        SelectDocumentStart,
        SelectDocumentEnd,
        DeleteToLineStart,
        DeleteToLineEnd,
        ParagraphStart,
        ParagraphEnd,
        DeleteToParagraphEnd,
        CancelComposition
    ]
);

/// Links come from imported Markdown too, so only web and mail URLs are opened.
/// A bare host such as "example.com" is treated as HTTPS.
fn openable_url(url: &str) -> Option<String> {
    let scheme = url
        .split_once(':')
        .map(|(scheme, _)| scheme.to_ascii_lowercase());
    match scheme.as_deref() {
        Some("http" | "https" | "mailto") => Some(url.to_owned()),
        Some(scheme)
            if scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) =>
        {
            // "host:port/path" has digits after the colon; anything else is a foreign scheme.
            let rest = &url[scheme.len() + 1..];
            rest.starts_with(|c: char| c.is_ascii_digit())
                .then(|| format!("https://{url}"))
        }
        _ => Some(format!("https://{url}")),
    }
}

fn is_web_url(text: &str) -> bool {
    ["http://", "https://"]
        .iter()
        .any(|scheme| text.len() > scheme.len() && text.starts_with(scheme))
        && !text.contains(char::is_whitespace)
}

/// What a paste puts in a table cell. A GFM row is one line, so the cell takes
/// the inline content of each block pasted, one after another with `between`
/// — a space where it is `None` — rather than the blocks themselves, which
/// would open cells and rows of their own.
fn cell_content(
    schema: &Schema,
    slice: &markraft_core::Slice,
    between: Option<&Node>,
) -> markraft_core::Slice {
    fn runs(schema: &Schema, node: &Node, out: &mut Vec<Vec<Node>>, inline: &mut bool) {
        if node.is_inline(schema) {
            if !*inline {
                out.push(Vec::new());
                *inline = true;
            }
            out.last_mut().expect("pushed").push(node.clone());
        } else if node.is_textblock(schema) {
            out.push(node.children().cloned().collect());
            *inline = false;
        } else {
            *inline = false;
            for child in node.children() {
                runs(schema, child, out, inline);
            }
            *inline = false;
        }
    }
    let mut found = Vec::new();
    let mut inline = false;
    for node in slice.content().iter() {
        runs(schema, node, &mut found, &mut inline);
    }
    let mut nodes = Vec::new();
    for run in found.into_iter().filter(|run| !run.is_empty()) {
        if !nodes.is_empty() {
            nodes.push(between.cloned().unwrap_or_else(|| schema.text(" ")));
        }
        nodes.extend(run);
    }
    markraft_core::Slice::from_fragment(markraft_core::Fragment::from_nodes(nodes))
}

pub fn bind_keys(cx: &mut App) {
    macro_rules! bind { ($($key:literal => $action:ident),* $(,)?) => {
        cx.bind_keys([$(KeyBinding::new($key, $action, Some("Markraft"))),*]);
    }; }
    bind! {
        "backspace" => Backspace, "delete" => Delete, "enter" => Enter,
        "shift-enter" => LineBreak,
        "left" => Left, "right" => Right, "up" => Up, "down" => Down,
        "shift-left" => SelectLeft, "shift-right" => SelectRight,
        "shift-up" => SelectUp, "shift-down" => SelectDown,
        "cmd-left" => Home, "cmd-right" => End,
        "cmd-shift-left" => SelectHome, "cmd-shift-right" => SelectEnd,
        "home" => Home, "end" => End, "cmd-a" => SelectAll,
        "cmd-c" => Copy, "cmd-x" => Cut, "cmd-v" => Paste,
        "cmd-shift-v" => PastePlain, "cmd-alt-shift-v" => PasteMarkdown,
        "tab" => Indent, "shift-tab" => Outdent,
        "alt-up" => MoveBlockUp, "alt-down" => MoveBlockDown,
        "cmd-z" => Undo, "cmd-shift-z" => Redo, "cmd-b" => Bold,
        "cmd-i" => Italic, "cmd-e" => Code,
        "cmd-shift-s" => Strikethrough, "cmd-0" => Paragraph,
        "cmd-1" => Heading, "cmd-2" => Heading2,
        "cmd-3" => Heading3, "cmd-4" => Heading4,
        "cmd-5" => Heading5, "cmd-6" => Heading6,
        "cmd-shift-b" => Quote, "cmd-alt-c" => CodeBlock,
        "cmd-enter" => ToggleTask,
        "cmd-alt-l" => ChooseCodeLanguage, "cmd-alt-shift-c" => CopyCodeBlock,
        "ctrl-cmd-space" => CharacterPalette,
        "alt-left" => WordLeft, "alt-right" => WordRight,
        "alt-shift-left" => SelectWordLeft, "alt-shift-right" => SelectWordRight,
        "alt-backspace" => DeleteWordBackward, "alt-delete" => DeleteWordForward,
        "cmd-up" => DocumentStart, "cmd-down" => DocumentEnd,
        "cmd-shift-up" => SelectDocumentStart, "cmd-shift-down" => SelectDocumentEnd,
        "escape" => CancelComposition,
        "cmd-backspace" => DeleteToLineStart, "cmd-delete" => DeleteToLineEnd,
    }
    cx.bind_keys(emacs_key_bindings());
    cx.bind_keys(list_key_bindings());
    // Last, so that at the same context depth an extension's bindings win while its
    // identifier is in the editor's key context.
    typeahead::bind_keys(cx);
}

/// The Emacs keys every macOS text view takes. Not while an extension reads
/// keys as commands — a vim Normal mode — where they would edit under its
/// caret; see [`Extension::key_context`].
fn emacs_key_bindings() -> Vec<KeyBinding> {
    const CONTEXT: Option<&str> = Some("Markraft && !modal");
    vec![
        KeyBinding::new("ctrl-a", ParagraphStart, CONTEXT),
        KeyBinding::new("ctrl-e", ParagraphEnd, CONTEXT),
        KeyBinding::new("ctrl-k", DeleteToParagraphEnd, CONTEXT),
        KeyBinding::new("ctrl-d", Delete, CONTEXT),
        KeyBinding::new("ctrl-h", Backspace, CONTEXT),
        KeyBinding::new("ctrl-f", Right, CONTEXT),
        KeyBinding::new("ctrl-b", Left, CONTEXT),
        KeyBinding::new("ctrl-n", Down, CONTEXT),
        KeyBinding::new("ctrl-p", Up, CONTEXT),
    ]
}

// GPUI folds Shift into non-letter keys on macOS: Cmd+Shift+7/8/9
// arrive as Cmd+&/*/(. Bind the normalized symbols rather than raw digits.
fn list_key_bindings() -> [KeyBinding; 3] {
    [
        KeyBinding::new("cmd-&", Ordered, Some("Markraft")),
        KeyBinding::new("cmd-*", Bullet, Some("Markraft")),
        KeyBinding::new("cmd-(", Task, Some("Markraft")),
    ]
}

#[derive(Clone, Debug)]
pub enum EditorEvent {
    /// A pointer requested editing commands after the selection settled.
    ContextMenuRequested(ContextRequest),
    /// The host owns writing pasted files and images to its document location.
    FilesPasted(ClipboardItem),
    Changed {
        revision: u64,
        /// Committed typing, including an input-method candidate, rather than
        /// a paste, history action, host replacement, or document reload.
        text_input: bool,
    },
    /// A link was clicked without ⌘; the caret is now inside it.
    LinkClicked,
    /// The code header was clicked; the host can show a language picker without
    /// moving the editor's selection. `pos` is directly before the code block.
    CodeLanguageRequested {
        pos: usize,
    },
    CodeCopied,
    /// A wiki link was clicked. `target` is what the source spelled before any
    /// `|`, which only the host can turn into a document to open. `embed` says the
    /// link was written `![[…]]`, so it names a file to open rather than a page.
    WikiLinkClicked {
        target: String,
        embed: bool,
    },
    /// An extension asked the host to do something only the host can do. Hosts that
    /// register no extension never see it.
    Extension {
        id: &'static str,
        payload: ExtensionPayload,
    },
}

/// The table the caret sits in, as a host's table controls need it.
///
/// Every field is geometry or position from the frame the editor last painted,
/// so this is only meaningful after a paint — as
/// [`EditorView::code_language_bounds`] is.
#[derive(Clone, Copy, Debug)]
pub struct TableInfo {
    /// Window bounds of the whole grid, for anchoring a toolbar to the table.
    pub bounds: Bounds<Pixels>,
    /// Window bounds of the cell the caret is in, for anchoring to the column.
    pub cell_bounds: Bounds<Pixels>,
    /// The caret's row. Row 0 is the header row.
    pub row: usize,
    /// The caret's column.
    pub column: usize,
    pub rows: usize,
    pub columns: usize,
    /// The alignment of the caret's own column.
    pub alignment: ColumnAlignment,
}

/// An edit of the table the caret is in — or, with [`TableOp::Insert`], a new
/// table — as [`EditorView::table`] runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableOp {
    /// A new `rows` × `columns` table after the caret's block, or in place of
    /// an empty one.
    Insert {
        /// How many rows, the header among them.
        rows: usize,
        /// How many columns.
        columns: usize,
    },
    /// A row above the caret's.
    AddRowBefore,
    /// A row below the caret's.
    AddRowAfter,
    /// A column before the caret's.
    AddColumnBefore,
    /// A column after the caret's.
    AddColumnAfter,
    /// The caret's row; the last row takes the table with it.
    DeleteRow,
    /// The caret's column; the last column takes the table with it.
    DeleteColumn,
    /// The whole table.
    DeleteTable,
    /// The caret's column aligned this way.
    SetAlignment(ColumnAlignment),
}

/// How to build an [`EditorView`]: the host's document kind and its extensions.
///
/// The view is schema-agnostic. Everything that names a concrete document kind
/// comes in here: the compiled [`Schema`], the [`DocTypes`] that say which of
/// its types play the roles the view draws and binds keys to, and the
/// [`DocumentKind`] that supplies the behaviour behind those roles — the
/// clipboard codecs, the spelling, and how the kind toggles, links, splits and
/// breaks where it does so differently from the view.
pub struct Setup {
    /// The document kind's compiled schema.
    pub schema: Schema,
    /// Which of the schema's types play the roles the view knows about. The
    /// default leaves every role unset, which is what a plain-text editor wants.
    pub types: DocTypes,
    /// The host's state extensions — input rules, corrections and fields. The
    /// view adds history, composition and the projection itself.
    pub extensions: markraft_core::Extension,
    /// The document kind's own behaviour. [`PlainKind`] — the default — leaves
    /// everything to the view.
    pub kind: Arc<dyn DocumentKind>,
    /// The document to open with. The schema's smallest valid document
    /// otherwise.
    pub doc: Option<Node>,
}

impl Setup {
    pub fn new(schema: Schema) -> Setup {
        Setup {
            schema,
            types: DocTypes::none(),
            extensions: markraft_core::Extension::none(),
            kind: Arc::new(PlainKind),
            doc: None,
        }
    }
    pub fn types(mut self, types: DocTypes) -> Setup {
        self.types = types;
        self
    }
    pub fn extensions(mut self, extensions: markraft_core::Extension) -> Setup {
        self.extensions = extensions;
        self
    }
    pub fn kind(mut self, kind: Arc<dyn DocumentKind>) -> Setup {
        self.kind = kind;
        self
    }
    pub fn doc(mut self, doc: Node) -> Setup {
        self.doc = Some(doc);
        self
    }
}

/// Why an edit did not reach the document. The editor only keeps the cases apart;
/// the host words each one, because only it knows what the document is stored in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditRejection {
    /// Nothing can be edited here for as long as this holds, so repeating the
    /// message per keystroke says nothing new.
    ReadOnly(String),
    /// This change cannot be kept where it lands, though others still can.
    Protected(String),
    /// The transaction itself could not be built.
    Invalid(String),
    /// An edit did not produce a transaction to apply.
    NoTransaction,
    /// The document kind has no way to write this edit here — a style its
    /// syntax cannot spell at that spot. Nothing changed.
    Refused(String),
}

impl EditRejection {
    /// The sentence the host attached, whichever case it belongs to.
    pub fn message(&self) -> &str {
        match self {
            Self::ReadOnly(message)
            | Self::Protected(message)
            | Self::Invalid(message)
            | Self::Refused(message) => message,
            Self::NoTransaction => "No transaction was produced.",
        }
    }
}

impl std::fmt::Display for EditRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

type DocumentGuard = Box<dyn Fn(&Node) -> Result<(), EditRejection>>;
type TransactionGuard = Box<dyn Fn(&[Transaction]) -> Result<(), EditRejection>>;

/// Whether a wiki link target names something the host can open. Only the host can
/// say, and it is asked once per link per layout, so it answers from what it already
/// knows rather than by looking at the disk.
pub type WikiResolver = Box<dyn Fn(&str) -> bool>;

/// The scheme of an image source that names a host-owned asset, not a file or a URL.
pub const ASSET_SCHEME: &str = "markraft-asset:";

/// Loads the bytes behind a host-owned [`ASSET_SCHEME`] reference. It receives the
/// whole source, runs on a background thread, and may block. It never depends on
/// whether remote images are fetched.
pub type AssetLoader = Arc<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

/// Fetches the bytes behind a remote image URL. It runs on a background
/// thread, once per image source while that source stays in the document, and may
/// block. An error is shown as an image that could not be loaded; what went wrong
/// is the host's to log.
pub type RemoteImageFetcher = Arc<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

/// Build all transactions before publishing any state. Unlike a transaction
/// filter, this boundary also covers no-filter edits, undo and appender output.
#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
fn apply_guarded(
    state: &mut EditorState,
    specs: impl IntoIterator<Item = TransactionSpec>,
    guard: Option<&DocumentGuard>,
) -> Result<Vec<Transaction>, EditRejection> {
    apply_guarded_transactions(state, specs, guard, None)
}

#[cfg(test)]
fn apply_guarded_transactions(
    state: &mut EditorState,
    specs: impl IntoIterator<Item = TransactionSpec>,
    guard: Option<&DocumentGuard>,
    transaction_guard: Option<&TransactionGuard>,
) -> Result<Vec<Transaction>, EditRejection> {
    apply_guarded_transactions_with_groups(state, specs, guard, transaction_guard, None)
}

fn apply_guarded_transactions_with_groups(
    state: &mut EditorState,
    specs: impl IntoIterator<Item = TransactionSpec>,
    guard: Option<&DocumentGuard>,
    transaction_guard: Option<&TransactionGuard>,
    isolated_depth: Option<usize>,
) -> Result<Vec<Transaction>, EditRejection> {
    let started = std::time::Instant::now();
    let invalid = |error: markraft_core::StateError| EditRejection::Invalid(error.to_string());
    let mut prepared = state.clone();
    let mut transactions = Vec::new();
    let depth = isolated_depth.unwrap_or(0);
    if depth > 0 {
        let close = prepared
            .update([TransactionSpec::new()
                .effects((0..depth).map(|_| markraft_core::history::end_undo_group().of(())))
                .add_to_history(false)
                .no_filter()])
            .map_err(invalid)?;
        prepared = close.state().clone();
        transactions.push(close);
    }
    let specs = specs.into_iter().map(|spec| {
        if isolated_depth.is_some() {
            spec.annotate(
                markraft_core::protocol::isolate_history()
                    .of(markraft_core::protocol::IsolateHistory::Both),
            )
        } else {
            spec
        }
    });
    let edits = prepared.update_with_appended(specs).map_err(invalid)?;
    if let Some(last) = edits.last() {
        prepared = last.state().clone();
    }
    transactions.extend(edits);
    if depth > 0 {
        let reopen = prepared
            .update([TransactionSpec::new()
                .effects((0..depth).map(|_| markraft_core::history::begin_undo_group().of(())))
                .add_to_history(false)
                .no_filter()])
            .map_err(invalid)?;
        // Resolve the reopened history before invoking a source guard with effects.
        let _ = reopen.state();
        transactions.push(reopen);
    }
    let last = transactions.last().ok_or(EditRejection::NoTransaction)?;
    // Resolve every state field before a source guard commits its baseline.
    // After successful guards, publishing the prepared state cannot fail.
    let next = last.state().clone();
    let built = started.elapsed();
    let checking = std::time::Instant::now();
    let result = if last.new_doc() != state.doc() {
        guard
            .map_or(Ok(()), |guard| guard(last.new_doc()))
            .and_then(|()| transaction_guard.map_or(Ok(()), |guard| guard(&transactions)))
    } else {
        Ok(())
    };
    log::debug!(
        "editor transaction: build_us={} guard_us={} count={} accepted={}",
        built.as_micros(),
        checking.elapsed().as_micros(),
        transactions.len(),
        result.is_ok(),
    );
    result?;
    *state = next;
    Ok(transactions)
}

/// Where a vertical move goes; see [`EditorView::vertical_target`].
pub(crate) enum VerticalMove {
    /// A block-edge rule takes over: the edit that leaves a code block, a
    /// final table or a selected divider for a new block, or that carries the
    /// caret to the document's edge.
    Run(TransactionSpec),
    /// The neighbouring visual row, at `x` — the column the next vertical
    /// move keeps.
    To {
        /// The document position under the column on the target row.
        position: usize,
        /// The column the caret came from.
        x: Pixels,
        /// Whether the position sits at the end of a wrapped row rather than
        /// the start of the next.
        upstream: bool,
    },
    /// Nowhere to go: no layout yet, or an edge with no edit to make there.
    Stay,
}

/// The first press owns the word target for an OS multi-click sequence, even
/// when placing its caret reveals source and changes the following frame.
struct PointerWordGesture {
    document: Node,
    epoch: u64,
    modifiers: gpui::Modifiers,
    word: Option<Selection>,
}

pub struct EditorView {
    document_guard: Option<DocumentGuard>,
    transaction_guard: Option<TransactionGuard>,
    edit_error: Option<EditRejection>,
    file_paste: bool,
    smart_insert_delete: bool,
    state: EditorState,
    analysis: markraft_core::kind::analysis::DocumentAnalysis,
    /// The find query and its hits. See [`find`].
    find: markraft_core::StateField<find::Find>,
    /// Host-provided spelling/grammar ranges for the current document only.
    text_diagnostics: Vec<std::ops::Range<usize>>,
    /// Present only while a right-click selection and its extensions settle.
    context_target_bookmark: Option<context::ContextTargetBookmark>,
    pub(crate) types: DocTypes,
    /// The host's document kind; see [`Setup::kind`].
    kind: Arc<dyn DocumentKind>,
    /// [`DocumentKind::codecs`], asked once: absent for an editor that only
    /// holds text.
    pub(crate) codecs: Option<Arc<dyn markraft_core::kind::Codecs>>,
    /// [`DocumentKind::spelling`], asked once.
    pub(crate) spelling: Option<Arc<dyn markraft_core::kind::SourceSpelling>>,
    /// The host's extensions, kept so the state can be rebuilt on a replacement.
    host_extensions: markraft_core::Extension,
    pub(crate) extensions: Vec<extension::Registration>,
    /// The selection the extensions were last told about.
    pub(crate) extension_selection: Selection,
    /// The style, the images and the two host callbacks shaping reads, and the
    /// rows it last produced from them.
    shaping: shaping::Shaping,
    pub(crate) placeholder: SharedString,
    /// What Tab inserts in a verbatim block; see [`EditorView::set_indent_text`].
    indent_text: SharedString,
    /// What the editor calls itself to assistive technology. A host that lends one
    /// editor to several surfaces renames it as it hands it over.
    pub(crate) aria_label: SharedString,
    custom_aria_label: bool,
    pub(crate) single_line: bool,
    pub(crate) focus: FocusHandle,
    /// What the last paint produced; see [`FrameLayout`].
    pub(crate) frame: FrameLayout,
    pub(crate) scroll: ScrollHandle,
    /// The text system the last frame laid out with, which a key that moves
    /// over lines no frame laid out lays them out with; see [`layout`].
    text_system: RefCell<Option<Rc<gpui::WindowTextSystem>>>,
    /// How far down the note the host needs its height exact; see
    /// [`EditorView::set_exact_height`].
    exact_height: Option<Pixels>,
    /// Whether the last measuring pass left lines whose height is only an
    /// estimate, so the frame asks for another to measure more of them.
    pub(crate) unmeasured: std::cell::Cell<surface::Unmeasured>,
    /// The wait for a pause before the lines out of view are checked.
    pub(crate) checking: Option<gpui::Task<()>>,
    /// The caret's own view state: break side, kept column, pending reveal.
    pub(crate) caret: caret::CaretView,
    selecting: bool,
    pointer_word_gesture: Option<PointerWordGesture>,
    /// The selection a word gesture made, while it is still the selection.
    /// Smart deletion and smart copy apply to a word picked as one, not to a
    /// range that happens to end on word boundaries.
    word_selection: Option<Selection>,
    context_epoch: u64,
    context_edit: bool,
    published_revision: u64,
    undo_group_depth: usize,
    pub(crate) accessible_text: Rc<RefCell<accessibility::AccessibleText>>,
    focus_subscriptions: Option<[Subscription; 3]>,
    pub(crate) caret_blink: caret::CaretBlink,
    /// Whether the editor holds the window's focus, regardless of window activation.
    pub(crate) focused: bool,
    caret_focused: bool,
    caret_blink_task: Option<gpui::Task<()>>,
    /// The layer that blinks an idle caret; see [`caret::Handoff`].
    native_caret: caret::NativeCaret,
    /// The animated picture playing under the pointer; see [`animation`].
    pub(crate) player: animation::Player,
    animation_task: Option<gpui::Task<()>>,
    /// See [`EditorView::set_animate_images`].
    animate_images: bool,
    /// Where the pointer rests over the editor, while it does.
    pointer: Option<gpui::Point<Pixels>>,
    /// The view scrolled under a resting pointer: the next paint asks again
    /// which picture is under it.
    pub(crate) rehover: std::cell::Cell<bool>,
    /// Whether releasing the view drops its frames from the window's atlas.
    release_hooked: bool,
    /// Whether the document only reads: nothing edits it, no caret is drawn
    /// and no source is revealed.
    read_only: bool,
}

impl EventEmitter<EditorEvent> for EditorView {}
impl Focusable for EditorView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The extensions every view configures, whatever the host adds.
fn base_extensions() -> markraft_core::Extension {
    markraft_core::Extension::all([
        markraft_core::history::history(HistoryConfig {
            new_group_delay: TYPING_GROUP_DELAY,
            ..HistoryConfig::default()
        }),
        markraft_core::composition::composition(),
        markraft_core::projection::projection(),
    ])
}

fn build_state(
    schema: &Schema,
    host: &markraft_core::Extension,
    doc: Option<Node>,
    types: &DocTypes,
) -> (EditorState, markraft_core::StateField<find::Find>) {
    let (search, field) = find::extension(types.clone());
    let extensions = markraft_core::Extension::all([base_extensions(), search, host.clone()]);
    let config = EditorStateConfig::new(schema.clone()).extensions(extensions.clone());
    let config = match doc {
        Some(doc) => config.doc(doc),
        None => config,
    };
    let state = EditorState::create(config).unwrap_or_else(|_| {
        // A document the schema rejects is a host bug; an empty one keeps the
        // view usable rather than taking the process down.
        EditorState::create(EditorStateConfig::new(schema.clone()).extensions(extensions))
            .expect("the schema describes a valid empty document")
    });
    (state, field)
}

impl EditorView {
    pub fn new(setup: Setup, cx: &mut Context<Self>) -> Self {
        let Setup {
            schema,
            types,
            extensions,
            kind,
            doc,
        } = setup;
        let (state, find) = build_state(&schema, &extensions, doc, &types);
        let projection = projection_of(&state);
        let shaping = shaping::Shaping::default();
        let analysis = markraft_core::kind::analysis::DocumentAnalysis::new(
            projection.clone(),
            &types,
            Default::default(),
        );
        Self {
            document_guard: None,
            transaction_guard: None,
            edit_error: None,
            file_paste: false,
            smart_insert_delete: false,
            find,
            text_diagnostics: Vec::new(),
            context_target_bookmark: None,
            types,
            codecs: kind.codecs(),
            spelling: kind.spelling(),
            kind,
            extension_selection: state.selection().clone(),
            state,
            analysis,
            host_extensions: extensions,
            extensions: Vec::new(),
            placeholder: SharedString::default(),
            indent_text: "\t".into(),
            aria_label: DEFAULT_ARIA_LABEL.into(),
            custom_aria_label: false,
            single_line: false,
            focus: cx.focus_handle(),
            frame: FrameLayout::default(),
            scroll: ScrollHandle::new(),
            text_system: RefCell::default(),
            exact_height: None,
            unmeasured: std::cell::Cell::default(),
            checking: None,
            caret: caret::CaretView::default(),
            selecting: false,
            pointer_word_gesture: None,
            word_selection: None,
            published_revision: 0,
            context_epoch: 0,
            context_edit: false,
            undo_group_depth: 0,
            accessible_text: Rc::default(),
            focus_subscriptions: None,
            caret_blink: caret::CaretBlink::default(),
            focused: false,
            caret_focused: false,
            caret_blink_task: None,
            native_caret: caret::NativeCaret::default(),
            player: animation::Player::default(),
            animation_task: None,
            animate_images: true,
            pointer: None,
            rehover: std::cell::Cell::new(false),
            release_hooked: false,
            read_only: false,
            shaping,
        }
    }

    /// A literal, single-line input for host-owned query and settings fields.
    /// Enter is left to the host; native composition and selection stay enabled.
    ///
    /// It runs on its own `doc > paragraph > text` schema, so nothing it is told
    /// to do can produce a second block or a mark.
    pub fn single_line(cx: &mut Context<Self>) -> Self {
        let mut view = EditorView::new(Setup::new(single_line::schema().clone()), cx);
        view.single_line = true;
        view
    }

    pub fn with_style(mut self, style: EditorStyle) -> Self {
        self.shaping.set_style(style);
        self
    }
    /// Resolve relative image URLs against the directory containing the document.
    pub fn with_image_base(mut self, directory: Option<std::path::PathBuf>) -> Self {
        self.shaping.set_image_base(directory);
        self
    }

    /// Configure the preview root for slash-prefixed image URLs. Relative paths
    /// still use the document directory, and explicit `file://` URLs stay absolute.
    /// An unsupported root disables these previews instead of guessing a location.
    pub fn with_image_root(mut self, root: Result<Option<std::path::PathBuf>, String>) -> Self {
        self.shaping.set_image_root(root);
        self
    }

    /// Update an image preview root without changing document content or history.
    pub fn set_image_root(
        &mut self,
        root: Result<Option<std::path::PathBuf>, String>,
        cx: &mut Context<Self>,
    ) {
        self.shaping.set_image_root(root);
        cx.notify();
    }

    /// Say which wiki link targets can be opened, so that a link leading nowhere is
    /// not drawn as one that leads somewhere. Without this every link is drawn as
    /// followable, which is what an editor with no notion of pages should do.
    pub fn set_wiki_resolver(
        &mut self,
        resolves: impl Fn(&str) -> bool + 'static,
        cx: &mut Context<Self>,
    ) {
        self.shaping.set_wiki(Box::new(resolves));
        cx.notify();
    }

    /// Validate a complete candidate before changing state, including undo and IME.
    pub fn with_document_guard(
        mut self,
        guard: impl Fn(&Node) -> Result<(), EditRejection> + 'static,
    ) -> Self {
        self.document_guard = Some(Box::new(guard));
        self
    }

    /// Validate the completed transaction chain before publishing its state.
    /// The guard may advance a source baseline on success: all document guards
    /// and state construction finish first, and no fallible step follows it.
    pub fn with_transaction_guard(
        mut self,
        guard: impl Fn(&[Transaction]) -> Result<(), EditRejection> + 'static,
    ) -> Self {
        self.transaction_guard = Some(Box::new(guard));
        self
    }

    /// Replace the guard [`EditorView::with_transaction_guard`] set, for a host
    /// that swaps the document together with what its edits are checked against.
    pub fn set_transaction_guard(
        &mut self,
        guard: impl Fn(&[Transaction]) -> Result<(), EditRejection> + 'static,
    ) {
        self.transaction_guard = Some(Box::new(guard));
    }

    pub fn take_edit_error(&mut self) -> Option<EditRejection> {
        self.edit_error.take()
    }

    pub fn with_smart_insert_delete(mut self, enabled: bool) -> Self {
        self.smart_insert_delete = enabled;
        self
    }

    /// Enable the platform's word-aware clipboard spacing behavior.
    pub fn set_smart_insert_delete(&mut self, enabled: bool) {
        self.smart_insert_delete = enabled;
    }

    pub fn with_file_paste(mut self, enabled: bool) -> Self {
        self.file_paste = enabled;
        self
    }

    pub fn set_image_base(
        &mut self,
        directory: Option<std::path::PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.shaping.set_image_base(directory);
        cx.notify();
    }

    /// Fetch remote images with `fetcher`, or, with `None`, show every one as a
    /// remote image this editor does not load. A standalone image being fetched is
    /// drawn as a placeholder the size of a picture, and replaced when it arrives.
    pub fn set_remote_images(
        &mut self,
        fetcher: Option<RemoteImageFetcher>,
        cx: &mut Context<Self>,
    ) {
        self.shaping.set_remote_images(fetcher);
        cx.notify();
    }

    /// Load every image the document names with `loader`, files and URLs
    /// included, or go back to reading them here.
    pub fn set_image_loader(&mut self, loader: Option<AssetLoader>, cx: &mut Context<Self>) {
        self.shaping.set_image_loader(loader);
        cx.notify();
    }

    /// Ask the host again for the images it could not load.
    pub fn retry_images(&mut self, cx: &mut Context<Self>) {
        if self.shaping.retry_images() {
            cx.notify();
        }
    }

    /// Load host-owned asset references with `loader`, or, with `None`, show every
    /// one as a missing image.
    pub fn set_asset_loader(&mut self, loader: Option<AssetLoader>, cx: &mut Context<Self>) {
        self.shaping.set_asset_loader(loader);
        cx.notify();
    }

    /// Whether an animated picture plays while the pointer rests on it. On by
    /// default; off, every one shows only its first frame.
    pub fn set_animate_images(&mut self, on: bool, cx: &mut Context<Self>) {
        self.animate_images = on;
        if !on {
            self.hover_picture(None, cx);
        }
    }

    /// Play the animated picture the last frame drew under `point`, stopping
    /// whichever played before. `None` stops it: the pointer left, or the
    /// picture is no longer drawn.
    pub(crate) fn hover_picture(
        &mut self,
        point: Option<gpui::Point<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let target = point
            .filter(|_| self.animate_images && !cx.reduce_motion())
            .and_then(|point| self.frame.picture_at(point))
            .filter(|picture| picture.is_animated());
        let unchanged = match (&target, self.player.playing()) {
            (Some(target), Some(playing)) => Arc::ptr_eq(target, playing),
            (None, None) => true,
            _ => false,
        };
        if unchanged {
            return;
        }
        // Dropping the task cancels its pending timer.
        self.animation_task = None;
        self.player.stop();
        if let Some(picture) = target
            && let Some(first) = self.player.play(&picture)
        {
            self.animation_task = Some(cx.spawn(async move |this, cx| {
                // Frames are due at fixed times from the start, so the time
                // spent stepping and painting does not add up over a loop.
                let mut due = std::time::Instant::now() + first;
                loop {
                    let wait = due.saturating_duration_since(std::time::Instant::now());
                    cx.background_executor().timer(wait).await;
                    let tick = this.update(cx, |this, cx| {
                        if cx.reduce_motion() {
                            this.player.stop();
                            cx.notify();
                            return None;
                        }
                        let tick = this.player.advance();
                        // A stall leaves the frame on screen as it is.
                        if tick.is_none_or(|tick| tick.changed) {
                            cx.notify();
                        }
                        tick
                    });
                    let Ok(Some(tick)) = tick else {
                        break;
                    };
                    let now = std::time::Instant::now();
                    due = if !tick.changed {
                        now + tick.delay
                    } else if due + tick.delay < now {
                        // Too late to keep time; start counting again.
                        now + tick.delay
                    } else {
                        due + tick.delay
                    };
                }
            }));
        }
        cx.notify();
    }

    /// Start a background fetch for each remote image and host-owned asset the
    /// last layout asked for.
    pub(crate) fn fetch_remote_images(&mut self, cx: &mut Context<Self>) {
        fn current(shaping: &shaping::Shaping, asset: bool) -> Option<&RemoteImageFetcher> {
            if asset {
                shaping.asset_loader()
            } else {
                shaping.remote_images()
            }
        }
        for source in self.shaping.images().take_requests() {
            let asset = self.shaping.images().is_hosted(&source);
            let Some(fetcher) = current(&self.shaping, asset).cloned() else {
                continue;
            };
            let requested_by = fetcher.clone();
            cx.spawn(async move |this, cx| {
                let fetching = source.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { images::fetch(&fetcher, &fetching, asset) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if !current(&this.shaping, asset)
                        .is_some_and(|current| Arc::ptr_eq(current, &requested_by))
                    {
                        return;
                    }
                    if this.shaping.finish_remote_image(&source, result) {
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    /// Typeset a bounded batch off the UI thread. Results stay keyed by source,
    /// style and scale, so a late completion cannot replace newer input.
    pub(crate) fn render_math(&mut self, cx: &mut Context<Self>) {
        let requests = self.shaping.maths().take_requests();
        if requests.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let results = cx
                .background_executor()
                .spawn(async move {
                    requests
                        .into_iter()
                        .map(|request| {
                            let result = math::render_math(&request);
                            (request, result)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let caret_visible = this.shows_caret();
                this.shaping
                    .finish_math(&this.types, this.analysis.equations(), results);
                // Async metrics can move the last visible caret below the
                // viewport even though the reader did not move it.
                if caret_visible {
                    this.caret.ask_reveal();
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Refresh changed image files without modifying document state or history.
    pub fn refresh_images(&mut self, cx: &mut Context<Self>) {
        if self.shaping.refresh_images() {
            cx.notify();
        }
    }
    pub fn with_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }
    /// Name this editor for assistive technology, in place of the generic default.
    pub fn with_aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self.custom_aria_label = true;
        self
    }
    pub fn set_aria_label(&mut self, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.aria_label = label.into();
        self.custom_aria_label = true;
        cx.notify();
    }

    /// Set presentation messages without replacing the document or its undo state.
    pub fn with_messages(mut self, messages: EditorMessages) -> Self {
        if !self.custom_aria_label {
            self.aria_label = messages.text(EditorMessage::TextEditor).into();
        }
        self.accessible_text
            .borrow_mut()
            .set_messages(messages.clone());
        self.shaping.set_messages(messages);
        self
    }

    pub fn set_messages(&mut self, messages: EditorMessages, cx: &mut Context<Self>) {
        if !self.custom_aria_label {
            self.aria_label = messages.text(EditorMessage::TextEditor).into();
        }
        self.accessible_text
            .borrow_mut()
            .set_messages(messages.clone());
        self.shaping.set_messages(messages);
        self.frame.clear();
        cx.notify();
    }
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }
    /// What Tab inserts at a caret in a verbatim block — a tab, the default,
    /// or the spaces a host's indentation preference asks for.
    pub fn set_indent_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.indent_text = text.into();
        cx.notify();
    }
    /// Take what prepaint produced, in one assignment.
    pub(crate) fn set_frame(&mut self, frame: FrameLayout) {
        self.frame = frame;
    }

    /// Give back the layout of an editor the host is not showing: the rows
    /// kept for the next frame, the last frame's rows and the text built for
    /// assistive apps. Nothing a reader sees changes; the next frame that
    /// draws this editor lays the document out again.
    pub fn release_layout(&mut self) {
        // Nothing draws a released editor, so nothing would see it play.
        self.animation_task = None;
        self.player.stop();
        self.shaping.release();
        self.frame.release_rows();
        self.accessible_text.borrow_mut().release();
    }

    pub fn set_style(&mut self, style: EditorStyle, cx: &mut Context<Self>) {
        self.shaping.set_style(style);
        self.caret.ask_reveal();
        cx.notify();
    }

    /// The editor's state: document, selection and every extension field.
    pub fn state(&self) -> &EditorState {
        &self.state
    }

    /// The host's presenter, which decides how lines are laid out and what is
    /// drawn around them.
    pub fn presenter(&self) -> Option<SharedPresenter> {
        self.shaping.presenter().cloned()
    }

    /// Hand the drawing of blocks to `presenter`.
    pub fn set_presenter(&mut self, presenter: Option<SharedPresenter>, cx: &mut Context<Self>) {
        self.shaping.set_presenter(presenter);
        cx.notify();
    }

    /// Whether the caret stands inside the viewport: where the last frame drew
    /// it, moved by what the scroll was set to since.
    fn shows_caret(&self) -> bool {
        self.row_at(self.head()).is_some_and(|(row, offset)| {
            let mut caret = row.caret(offset, self.caret.upstream());
            if let Some((_, drawn_at)) = self.frame.placed() {
                caret.y += self.scroll.offset().y - drawn_at;
            }
            self.scroll.bounds().contains(&caret)
        })
    }

    /// Shape every line again: the presenter changed its mind about text that
    /// did not change. A caret the reader could see stays in view.
    pub fn refresh_presentation(&mut self, cx: &mut Context<Self>) {
        if self.shows_caret() {
            self.caret.ask_reveal();
        }
        self.shaping.refresh_presentation();
        cx.notify();
    }

    /// Whether the document only reads.
    pub fn read_only(&self) -> bool {
        self.read_only
    }

    /// Make the document one that only reads, or one that can be edited.
    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        if self.read_only != read_only {
            self.read_only = read_only;
            self.shaping.refresh_presentation();
            cx.notify();
        }
    }

    /// The lines the last frame drew, in window coordinates.
    pub fn placed_text(&self) -> Vec<PlacedLine> {
        present::placed(self.frame.rows(), self.frame.content_bounds())
    }

    /// The window rectangle of the text between two positions on the first
    /// line it touches, when that line was drawn, and the line's own box where
    /// a drawing stands in for the text.
    pub fn bounds_of(&self, range: std::ops::Range<usize>) -> Option<Bounds<Pixels>> {
        let row = self
            .frame
            .rows()
            .iter()
            .find(|row| row.contains(range.start))?;
        let from = row.pos_to_offset(range.start);
        let to = row.pos_to_offset(range.end.max(range.start));
        if from == to {
            let caret = row.caret(from, false);
            return Some(Bounds::new(caret, size(px(0.), row.line_height)));
        }
        row.rectangles(from..to, false)
            .into_iter()
            .reduce(|all, next| all.union(&next))
            .or_else(|| {
                let lines = self.placed_text().into_iter();
                let mut around = lines.filter(|line| (line.from..=line.to).contains(&range.start));
                around.next().map(|line| line.text)
            })
    }

    /// The document position nearest a point in the window.
    pub fn position_at(&self, point: Point<Pixels>) -> usize {
        self.hit(point)
    }

    /// How far down the document the view is scrolled.
    pub fn scroll_offset(&self) -> Pixels {
        -self.scroll.offset().y
    }

    /// The height of the part of the document the view shows.
    pub fn visible_height(&self) -> Pixels {
        self.scroll.bounds().size.height
    }

    /// The window rectangle the view shows the document in.
    pub fn viewport(&self) -> Bounds<Pixels> {
        self.scroll.bounds()
    }

    /// Scroll the view to `offset` pixels down the document.
    pub fn set_scroll_offset(&mut self, offset: Pixels, cx: &mut Context<Self>) {
        self.scroll.set_offset(point(px(0.), -offset.max(px(0.))));
        cx.notify();
    }

    /// Where the line at `index` starts, measured down the document.
    pub fn line_top(&self, index: usize) -> Pixels {
        self.style().padding
            + self.style().top_overlay
            + self.style().lead_in
            + self.shaping.lines().top(index)
    }

    /// Hand the presenter the document as it stands now, as laying the lines
    /// out does, for a host that reads the presenter before the view is drawn.
    pub fn sync_presenter(&self) {
        let Some(presenter) = self.shaping.presenter() else {
            return;
        };
        let input = self.shape_input();
        presenter.sync(&Scene {
            doc: input.doc,
            projection: self.projection_arc(),
            types: input.types,
            selection: input.selection.clone(),
        });
    }

    /// Where finding stands: the query, which hit is current, and how many
    /// there are. Cursor-based find decorates all hits; ordinary find selects
    /// the current hit and decorates the others.
    pub fn find_status(&self) -> FindStatus {
        match self.state.field(&self.find) {
            Some(found) => FindStatus {
                query: found.query().text.clone(),
                current: found.current(),
                total: found.total(),
            },
            None => FindStatus {
                query: String::new(),
                current: None,
                total: 0,
            },
        }
    }

    /// The selection as the reader sees it, when it stays on one line. What
    /// ⌘F puts in the field.
    pub fn find_selection_query(&self) -> Option<String> {
        let doc = self.state.doc();
        let selection = self.state.selection();
        shown::ShownText::build(
            self.analysis.projection(),
            &self.types,
            &conceal::Reveal::nothing(),
        )
        .text_inside(selection.from(doc)..selection.to(doc))
    }

    /// The query the hits were found for, with its options.
    pub fn find_query(&self) -> FindQuery {
        self.state
            .field(&self.find)
            .map(|found| found.query().clone())
            .unwrap_or_default()
    }

    /// Whether the query is a regular expression that does not compile, which
    /// finds nothing.
    pub fn find_query_invalid(&self) -> bool {
        self.state
            .field(&self.find)
            .is_some_and(|found| found.invalid())
    }

    /// Find `query` and select the first hit at or after the caret. An empty
    /// query clears the hits and leaves the caret where it is.
    pub fn set_find_query(&mut self, query: impl Into<FindQuery>, cx: &mut Context<Self>) {
        self.run_find(find::Command::Query(query.into()), cx);
    }

    /// Replace the current hit with `replacement`, typed as if over it, then
    /// select the next hit. A regular expression's `$1` and `${name}` take what
    /// its groups matched. `false` when there is no current hit or it cannot
    /// be replaced.
    pub fn replace_current_find(&mut self, replacement: &str, cx: &mut Context<Self>) -> bool {
        let Some(found) = self.state.field(&self.find).cloned() else {
            return false;
        };
        let Some(current) = found.current_range() else {
            return false;
        };
        let outcome = self
            .replace_hits(
                found.query(),
                replacement,
                |hit| hit.document.0 == current,
                cx,
            )
            .unwrap_or_default();
        if outcome.replaced == 0 {
            return false;
        }
        self.run_find(find::Command::Query(found.query().clone()), cx);
        true
    }

    /// Replace every hit with `replacement` as one undoable edit.
    pub fn replace_all_find(
        &mut self,
        replacement: &str,
        cx: &mut Context<Self>,
    ) -> ReplaceOutcome {
        let Some(found) = self.state.field(&self.find).cloned() else {
            return ReplaceOutcome::default();
        };
        let outcome = self
            .replace_hits(found.query(), replacement, |_| true, cx)
            .unwrap_or_default();
        if outcome.replaced > 0 {
            self.run_find(find::Command::Query(found.query().clone()), cx);
        }
        outcome
    }

    /// Replace hits of `query` line by line, as one undoable edit, whatever
    /// the find bar looks for: in the caret's line or in every line, and the
    /// first hit of a line or every hit. A line is a textblock. `None` when
    /// `query` is a regular expression that does not compile.
    pub fn replace_in_lines(
        &mut self,
        query: &FindQuery,
        replacement: &str,
        lines: ReplaceLines,
        every: bool,
        cx: &mut Context<Self>,
    ) -> Option<ReplaceOutcome> {
        let projection = self.projection();
        let line_of = |pos: usize| {
            projection
                .line_at(pos)
                .or_else(|| projection.line_at(pos.checked_sub(1)?))
        };
        let only = match lines {
            ReplaceLines::All => None,
            ReplaceLines::Caret => {
                let head = self.state.selection().head(self.state.doc());
                // A caret between two blocks is in no line, and nothing is replaced.
                Some(line_of(head)?)
            }
        };
        let mut last = None;
        let outcome = self.replace_hits(
            query,
            replacement,
            |hit| {
                let line = line_of(hit.document.0.start);
                if only.is_some_and(|only| line != Some(only)) || (!every && line == last) {
                    return false;
                }
                last = line;
                true
            },
            cx,
        )?;
        // The hits the find bar marks were found in the text before the edit.
        if outcome.replaced > 0
            && let Some(found) = self.state.field(&self.find).cloned()
        {
            self.run_find(find::Command::Query(found.query().clone()), cx);
        }
        Some(outcome)
    }

    /// Replace the hits of `query` that `keep` accepts, found afresh in the
    /// reading text the replacement is planned against. `keep` sees them in
    /// document order. `None` when the pattern does not compile.
    fn replace_hits(
        &mut self,
        query: &FindQuery,
        replacement: &str,
        mut keep: impl FnMut(&markraft_core::kind::reading::ReadingMatch) -> bool,
        cx: &mut Context<Self>,
    ) -> Option<ReplaceOutcome> {
        let shown = shown::ShownText::build(
            self.analysis.projection(),
            &self.types,
            &conceal::Reveal::nothing(),
        );
        let found = search::search(&shown, query).ok()?;
        let hits: Vec<_> = found
            .into_iter()
            .filter(|found| keep(&found.hit))
            .map(|found| {
                let text = found.expand(replacement, query.regex);
                (found.hit, text)
            })
            .collect();
        let skipped_all = ReplaceOutcome {
            replaced: 0,
            skipped: hits.len(),
        };
        // The find follows every change to the note by searching it again,
        // and a replacement is worked out as a change per hit. It is worked
        // out on a state that searches for nothing; the edit it gives is for
        // the same document.
        let Ok(quiet) = self.state.update([TransactionSpec::new()
            .effect(find::effect(find::Command::Query(FindQuery::default())))
            .add_to_history(false)])
        else {
            return Some(skipped_all);
        };
        let Some(replacement) = replace::replace(quiet.state(), &self.types, &shown, &hits) else {
            return Some(skipped_all);
        };
        if !self.dispatch_isolated([replacement.spec], cx) {
            return Some(skipped_all);
        }
        Some(ReplaceOutcome {
            replaced: replacement.replaced,
            skipped: replacement.skipped,
        })
    }

    /// Select the next hit, wrapping to the first.
    pub fn find_next(&mut self, cx: &mut Context<Self>) {
        self.run_find(find::Command::Next, cx);
    }

    /// Select the previous hit, wrapping to the last.
    pub fn find_previous(&mut self, cx: &mut Context<Self>) {
        self.run_find(find::Command::Previous, cx);
    }

    /// Save the current selection and query for an incremental search session.
    /// Calling this again during a preview preserves the original snapshot.
    pub fn begin_find_preview(&mut self, cx: &mut Context<Self>) {
        self.run_find(find::Command::BeginPreview, cx);
    }

    /// Preview the first hit strictly after the saved caret, wrapping. An empty
    /// query or no matches restores the saved selection. Requires an open preview.
    pub fn preview_find_query(&mut self, query: impl Into<FindQuery>, cx: &mut Context<Self>) {
        self.run_find(find::Command::Preview(query.into()), cx);
    }

    /// Keep the preview's query and caret without taking another search step.
    pub fn accept_find_preview(&mut self, cx: &mut Context<Self>) {
        self.run_find(find::Command::AcceptPreview, cx);
    }

    /// Restore the selection and search state from before the preview, mapped
    /// through document edits that occurred while the preview was open.
    pub fn cancel_find_preview(&mut self, cx: &mut Context<Self>) {
        self.run_find(find::Command::CancelPreview, cx);
    }

    pub fn has_find_preview(&self) -> bool {
        self.state
            .field(&self.find)
            .is_some_and(|find| find.has_preview())
    }

    /// Place the caret at the next/previous hit start strictly beyond the
    /// current caret, wrapping. A selected range uses its start as the origin,
    /// including a hit left selected by ordinary find. No matches leave the
    /// selection unchanged.
    pub fn find_from_cursor(
        &mut self,
        query: impl Into<FindQuery>,
        forward: bool,
        cx: &mut Context<Self>,
    ) {
        let query = query.into();
        self.run_find(find::Command::FromCursor { query, forward }, cx);
    }

    /// Select the first place the note reads `text`, in any letter case, and
    /// bring it into view. The find state is left as it is. `false` when the
    /// note does not read it.
    pub fn select_first_reading(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let shown = shown::ShownText::build(
            self.analysis.projection(),
            &self.types,
            &conceal::Reveal::nothing(),
        );
        let Some(hit) = search::search(&shown, &FindQuery::plain(text))
            .ok()
            .and_then(|found| found.into_iter().next())
            .map(|found| found.hit.document.0)
        else {
            return false;
        };
        let spec = TransactionSpec::new()
            .selection(Selection::text(hit.start, hit.end))
            .add_to_history(false)
            .scroll_into_view();
        self.edit(cx, false, vec![spec]).is_some()
    }

    fn run_find(&mut self, command: find::Command, cx: &mut Context<Self>) {
        let previous = self.state.field(&self.find).cloned().unwrap_or_default();
        let next = find::apply(&previous, &self.state, &self.types, &command);
        let mut spec = TransactionSpec::new()
            .effect(find::effect(command.clone()))
            .add_to_history(false);
        if let Some(selection) = find::selection_for(&previous, &next, &command) {
            spec = spec.selection(selection);
        }
        let _ = self.edit(cx, false, vec![spec]);
    }
    pub fn doc(&self) -> &Node {
        self.state.doc()
    }
    /// The persistent document, excluding the input method’s uncommitted candidate.
    pub fn committed_document(&self) -> &Node {
        markraft_core::composition::committed_document(&self.state)
    }
    pub fn schema(&self) -> &Schema {
        self.state.schema()
    }
    /// The document's flattened, line-oriented view.
    pub fn projection(&self) -> Arc<Projection> {
        self.analysis.projection().clone()
    }
    /// The same projection, as the handle the laid-out rows are keyed by: a
    /// document that has not changed hands back the very same `Arc`.
    pub(crate) fn projection_arc(&self) -> &Arc<Projection> {
        self.analysis.projection()
    }
    /// The whole document as text, lines joined by `'\n'`.
    pub fn text(&self) -> &str {
        self.analysis.projection().plain_text()
    }
    /// Whether standalone display formulas receive automatic document numbers.
    pub fn auto_number_equations(&self) -> bool {
        self.analysis.options().auto_number_equations
    }

    /// Number standalone display formulas in document order without changing source.
    /// Manual tags and references remain available when automatic numbering is off.
    pub fn set_auto_number_equations(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let options = markraft_core::kind::analysis::AnalysisOptions {
            auto_number_equations: enabled,
        };
        if self
            .analysis
            .sync(self.analysis.projection().clone(), &self.types, options)
        {
            self.shaping.equations_changed(&self.types);
            self.caret.ask_reveal();
            cx.notify();
        }
    }

    /// Document semantics for the current editing state, independent of layout.
    /// For saving or export, analyze `committed_document` instead while an IME
    /// composition is active.
    pub fn analysis(&self) -> &markraft_core::kind::analysis::DocumentAnalysis {
        &self.analysis
    }

    /// Synchronize derived data only after the entire state has been accepted.
    fn sync_document_analysis(&mut self) {
        let projection = projection_of(&self.state);
        self.analysis
            .sync(projection, &self.types, self.analysis.options());
        self.checking = None;
    }

    /// The style rows are shaped and drawn with.
    pub fn style(&self) -> &crate::style::EditorStyle {
        self.shaping.style()
    }
    /// Everything shaping reads besides the document, the projection and the
    /// width, and the rows it last produced from them.
    pub(crate) fn shaping(&self) -> &shaping::Shaping {
        &self.shaping
    }
    pub(crate) fn shape_input(&self) -> ShapeInput<'_> {
        let doc = self.state.doc();
        let selection = self.state.selection();
        ShapeInput {
            presenter: self.shaping.presenter().map(|presenter| &**presenter),
            doc,
            types: &self.types,
            projection: self.analysis.projection(),
            style: self.shaping.style(),
            single_line: self.single_line,
            images: self.shaping.images(),
            messages: self.shaping.messages(),
            maths: Some(self.shaping.maths()),
            equations: Some(self.analysis.equations()),
            scale_factor: self.shaping.scale_factor(),
            wiki: self.shaping.wiki(),
            spelling: self.spelling.as_deref(),
            selection: if self.read_only {
                usize::MAX..usize::MAX
            } else {
                selection.from(doc)..selection.to(doc)
            },
            composition: markraft_core::composition::composition_range(&self.state)
                .map(|range| range.from..range.to),
        }
    }
    /// The laid-out row holding `pos`, and the `char` offset into it.
    ///
    /// Found by asking the rows, not by taking a line index from the projection
    /// and indexing `layout` with it: the layout is one frame's work and the
    /// projection is the live document, and a lookup that assumes they agree
    /// silently answers for the wrong row when they do not.
    pub(crate) fn row_at(&self, pos: usize) -> Option<(&LayoutLine, usize)> {
        let row = self.frame.rows().iter().find(|row| row.contains(pos))?;
        Some((row, row.pos_to_offset(pos)))
    }

    /// The caret, or the moving end of a range.
    pub fn head(&self) -> usize {
        self.state.selection().head(self.state.doc())
    }

    /// Where arrows and line edges measure from: the head, except for a
    /// selected node. Its head lies just past it, which no row holds when the
    /// node is a leaf block — a divider's row is the single position before it
    /// — so the node's start stands in and the motion leaves from its row.
    fn motion_head(&self) -> usize {
        let doc = self.state.doc();
        match self.state.selection() {
            Selection::Node { .. } => self.state.selection().from(doc),
            selection => selection.head(doc),
        }
    }
    pub fn is_composing(&self) -> bool {
        markraft_core::composition::is_composing(&self.state)
    }

    /// Height at the most recently laid-out width, including editor padding.
    /// `None` before the first paint.
    ///
    /// Lines no frame has shaped yet count at an estimate; see
    /// [`EditorView::set_exact_height`] for a host that sizes itself by this.
    pub fn content_height(&self) -> Option<Pixels> {
        self.frame.placed()?;
        Some(
            (if self.single_line {
                px(0.)
            } else {
                self.style().trailing
            }) + self.style().padding * 2.
                + self.style().top_overlay
                + self.style().bottom_overlay
                + self.style().lead_in
                + self.style().lead_out
                + self.shaping.lines().total(),
        )
    }

    /// Measure the note exactly from its top down to `limit`, for a host that
    /// sizes its window by [`EditorView::content_height`] up to that height.
    /// Past what is on screen a line's height is otherwise an estimate until
    /// it is shaped, and a window sized by one would change size as the note
    /// is read.
    pub fn set_exact_height(&mut self, limit: Option<Pixels>, cx: &mut Context<Self>) {
        if self.exact_height != limit {
            self.exact_height = limit;
            cx.notify();
        }
    }

    /// Marks shared by all selected text, or the marks new text would get.
    pub fn active_marks(&self) -> MarkSet {
        format_state::active_marks(&self.state, self.types.syntax)
    }
    /// The type and attributes every selected block shares; mixed formats give `None`.
    pub fn active_block_type(&self) -> Option<(NodeTypeId, Attrs)> {
        format_state::active_block_type(&self.state, self.analysis.projection())
    }

    /// Replace the document, discarding the undo history with it.
    pub fn replace_doc(&mut self, doc: Node, cx: &mut Context<Self>) {
        let doc = if self.single_line {
            single_line::document(
                &doc,
                &self.state.schema().clone(),
                self.types.syntax,
                self.codecs.as_deref(),
            )
        } else {
            doc
        };
        self.frame.clear();
        let (state, find) = build_state(
            &self.state.schema().clone(),
            &self.host_extensions,
            Some(doc),
            &self.types,
        );
        self.find = find;
        self.state = state;
        self.text_diagnostics.clear();
        self.word_selection = None;
        self.context_epoch = self.context_epoch.wrapping_add(1);
        self.sync_document_analysis();
        self.extension_selection = self.state.selection().clone();
        self.undo_group_depth = 0;
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.reset_caret_blink(cx);
        self.publish(false, cx);
        self.run_extensions(
            extension::Update {
                committed: true,
                replaced: true,
                ..extension::Update::default()
            },
            cx,
        );
    }

    /// Replace a single-line editor's value.
    pub fn set_value(&mut self, value: &str, cx: &mut Context<Self>) {
        let doc = single_line::document_from_text(&single_line::text(value, self.single_line));
        self.replace_doc(doc, cx);
    }

    /// Apply `specs` as one transaction, together with whatever the configured
    /// appenders add. `None` when the edit could not be built.
    pub(crate) fn apply(
        &mut self,
        specs: impl IntoIterator<Item = TransactionSpec>,
    ) -> Option<Vec<Transaction>> {
        self.apply_with_isolation(specs, None)
    }

    fn apply_with_isolation(
        &mut self,
        specs: impl IntoIterator<Item = TransactionSpec>,
        isolated_depth: Option<usize>,
    ) -> Option<Vec<Transaction>> {
        let read_only = self.read_only.then(|| -> TransactionGuard {
            Box::new(|transactions: &[Transaction]| {
                if transactions.iter().any(Transaction::doc_changed) {
                    Err(EditRejection::ReadOnly(String::new()))
                } else {
                    Ok(())
                }
            })
        });
        let transactions = match apply_guarded_transactions_with_groups(
            &mut self.state,
            specs,
            self.document_guard.as_ref(),
            read_only.as_ref().or(self.transaction_guard.as_ref()),
            isolated_depth,
        ) {
            Ok(transactions) => transactions,
            Err(error) => {
                self.edit_error = Some(error);
                return None;
            }
        };
        self.context_target_bookmark = self
            .context_target_bookmark
            .take()
            .and_then(|bookmark| bookmark.map(&transactions));
        if self.word_selection.as_ref() != Some(self.state.selection()) {
            self.word_selection = None;
        }
        if transactions.iter().any(|transaction| {
            let before = transaction.start_state();
            let after = transaction.state();
            transaction.doc_changed()
                || before.selection() != after.selection()
                || before.stored_marks() != after.stored_marks()
                || markraft_core::composition::composition_range(before)
                    != markraft_core::composition::composition_range(after)
        }) {
            self.context_epoch = self.context_epoch.wrapping_add(1);
        }
        // An edit moves the marks beside it and takes only the ones it touched;
        // the host's next check restores those that are still wrong.
        for transaction in transactions.iter().filter(|tr| tr.doc_changed()) {
            self.text_diagnostics.retain_mut(|range| {
                let mapped = transaction.changes().map_range(range.start, range.end);
                *range = mapped.from..mapped.to;
                !mapped.deleted && mapped.from < mapped.to
            });
        }
        self.sync_document_analysis();
        Some(transactions)
    }

    /// The editing funnel: apply, publish and tell the extensions.
    ///
    /// `discarding` marks an edit that takes back uncommitted text — cancelling a
    /// composition — so extensions are not told the document changed for good.
    fn edit(
        &mut self,
        cx: &mut Context<Self>,
        discarding: bool,
        specs: Vec<TransactionSpec>,
    ) -> Option<bool> {
        self.edit_with_isolation(
            cx,
            discarding,
            specs,
            self.context_edit.then_some(self.undo_group_depth),
        )
    }

    fn edit_with_isolation(
        &mut self,
        cx: &mut Context<Self>,
        discarding: bool,
        specs: Vec<TransactionSpec>,
        isolated_depth: Option<usize>,
    ) -> Option<bool> {
        let composing = self.is_composing();
        let transactions = self.apply_with_isolation(specs, isolated_depth)?;
        let changed = transactions.iter().any(Transaction::doc_changed);
        self.caret.moved_by_edit();
        if changed || composing != self.is_composing() {
            let text_input = !discarding
                && !self.context_edit
                && !self.is_composing()
                && (transactions
                    .iter()
                    .find(|transaction| transaction.user_event_name().is_some())
                    .is_some_and(|transaction| {
                        transaction.is_user_event(markraft_core::protocol::event::INPUT_TYPE)
                    })
                    || (composing
                        && !changed
                        && transactions
                            .iter()
                            .all(|transaction| transaction.user_event_name().is_none())));
            self.publish(text_input, cx);
        }
        self.reset_caret_blink(cx);
        cx.notify();
        let composing_now = self.is_composing();
        self.run_extensions(
            extension::Update {
                committed: !discarding && !composing_now && (changed || composing),
                transactions,
                ..extension::Update::default()
            },
            cx,
        );
        Some(changed)
    }

    /// Run a catalogue command. `false` when it does not apply.
    pub fn run_command(&mut self, command: &Command, cx: &mut Context<Self>) -> bool {
        match command(&self.state) {
            Some(spec) => self.edit(cx, false, vec![spec]).is_some(),
            None => false,
        }
    }

    /// Apply specs the host built itself.
    pub fn dispatch(
        &mut self,
        specs: impl IntoIterator<Item = TransactionSpec>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.edit(cx, false, specs.into_iter().collect())
            .unwrap_or(false)
    }

    /// Apply a host edit as a separate undo event, even inside an explicit group.
    /// The current group resumes after the edit as a fresh segment. All boundary
    /// and editing states are prepared before guards run; refusal changes nothing.
    pub fn dispatch_isolated(
        &mut self,
        specs: impl IntoIterator<Item = TransactionSpec>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.edit_with_isolation(
            cx,
            false,
            specs.into_iter().collect(),
            Some(self.undo_group_depth),
        )
        .unwrap_or(false)
    }

    /// The view's side of [`EditorCx::begin_undo_group`].
    pub fn begin_undo_group(&mut self) {
        let _ = self.apply([TransactionSpec::new()
            .effect(markraft_core::history::begin_undo_group().of(()))
            .add_to_history(false)]);
        self.undo_group_depth += 1;
    }

    pub fn end_undo_group(&mut self) {
        while self.undo_group_depth > 0 {
            self.undo_group_depth -= 1;
            let _ = self.apply([TransactionSpec::new()
                .effect(markraft_core::history::end_undo_group().of(()))
                .add_to_history(false)]);
        }
    }

    /// Restore the content and selection from before the input method started.
    pub fn cancel_composition(&mut self, cx: &mut Context<Self>) {
        if let Some(spec) = markraft_core::composition::cancel_composition(&self.state) {
            self.edit(cx, true, vec![spec]);
        }
    }

    /// Select everything, as ⌘A does. A host that fills a field with a value meant to
    /// be typed over calls this, so the first keystroke replaces it.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let command = chains::select_all(&self.types);
        self.run_command(&command, cx);
    }

    pub fn toggle_mark(&mut self, ty: MarkTypeId, attrs: Attrs, cx: &mut Context<Self>) {
        let command = self.mark_command(ty, attrs);
        self.run_formatting(&command, cx);
    }

    /// The host's way of toggling `ty`, or the model's where it has none.
    fn mark_command(&self, ty: MarkTypeId, attrs: Attrs) -> Formatting {
        self.kind.toggle_mark(ty, attrs.clone()).unwrap_or_else(|| {
            let command = markraft_core::commands::toggle_mark(ty, attrs);
            Arc::new(move |state| Ok(command(state)))
        })
    }

    /// The host's way of linking the selection to `url`, or unlinking it, or
    /// the view's own where it has none.
    fn link_command(&self, ty: MarkTypeId, url: Option<&str>) -> Formatting {
        self.kind.set_link(ty, url).unwrap_or_else(|| {
            let url = url.map(str::to_owned);
            Arc::new(move |state| Ok(links::set_link(state, ty, url.as_deref())))
        })
    }

    /// Run a document kind's formatting edit. A refusal changes nothing and is
    /// kept for the host, as [`EditorView::take_edit_error`] reports it; `false`
    /// only when the edit does not apply here at all.
    pub fn run_formatting(&mut self, command: &Formatting, cx: &mut Context<Self>) -> bool {
        match command(&self.state) {
            Ok(Some(spec)) => self.edit(cx, false, vec![spec]).is_some(),
            Ok(None) => false,
            Err(message) => {
                self.edit_error = Some(EditRejection::Refused(message));
                cx.notify();
                true
            }
        }
    }

    pub fn set_block_type(&mut self, ty: NodeTypeId, attrs: Attrs, cx: &mut Context<Self>) {
        let command = markraft_core::commands::set_block_type(ty, attrs);
        self.run_command(&command, cx);
    }

    /// The link containing the caret, or the one shared by the whole selection.
    pub fn active_link(&self) -> Option<String> {
        links::active_link(&self.state, self.types.link?)
    }

    /// Link the selection to `url`, or unlink it with `None`.
    pub fn set_link(&mut self, url: Option<&str>, cx: &mut Context<Self>) {
        if self.single_line {
            return;
        }
        let Some(ty) = self.types.link else { return };
        let command = self.link_command(ty, url);
        self.run_formatting(&command, cx);
    }

    /// The URL of the link drawn under `point`.
    fn link_under(&self, point: Point<Pixels>) -> Option<String> {
        let ty = self.types.link?;
        let pos = self.hit(point);
        let (range, mark) = links::link_at(self.state.doc(), ty, pos)?;
        let (row, offset) = self.row_at(range.start)?;
        row.rectangles(offset..row.pos_to_offset(range.end), false)
            .iter()
            .any(|bounds| bounds.contains(&point))
            .then(|| {
                mark.attrs
                    .get("href")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_owned()
            })
    }

    fn equation_reference_under(&self, point: Point<Pixels>) -> Option<usize> {
        self.frame
            .rows()
            .iter()
            .find_map(|row| row.equation_target_at(point))
    }

    /// Where the definition of the footnote reference drawn under `point`
    /// starts.
    fn footnote_definition_under(&self, point: Point<Pixels>) -> Option<usize> {
        let ty = self.types.footnote_reference?;
        let pos = self.hit(point);
        let doc = self.state.doc();
        let (range, _) = links::link_at(doc, ty, pos)?;
        let (row, offset) = self.row_at(range.start)?;
        let drawn = row
            .rectangles(offset..row.pos_to_offset(range.end), false)
            .iter()
            .any(|bounds| bounds.contains(&point));
        let label = footnotes::reference_at(doc, &self.types, pos).filter(|_| drawn)?;
        footnotes::definition(self.state.schema(), doc, &self.types, &label)
    }

    /// Put the caret at `pos` and bring it into view.
    fn go_to(&mut self, pos: usize, cx: &mut Context<Self>) {
        self.edit(
            cx,
            false,
            vec![
                TransactionSpec::new()
                    .selection(Selection::cursor(pos))
                    .user_event(event::SELECT_POINTER)
                    .scroll_into_view(),
            ],
        );
        self.reset_caret_blink(cx);
        cx.notify();
    }

    /// Open `url` in the browser if it is a web or mail address.
    pub fn open_link(url: &str, cx: &mut App) {
        if let Some(url) = openable_url(url) {
            cx.open_url(&url);
        }
    }

    /// The language of the code block starting at `pos`.
    pub fn code_language(&self, pos: usize) -> Option<String> {
        let node = self.state.doc().node_at(pos)?;
        (Some(node.type_id()) == self.types.code_block).then(|| {
            node.attrs()
                .get("language")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_owned()
        })
    }

    /// Window bounds of the language tag of the code block starting at `pos`,
    /// for anchoring the host's language picker to it.
    pub fn code_language_bounds(&self, pos: usize) -> Option<Bounds<Pixels>> {
        self.frame
            .rows()
            .iter()
            .find(|row| row.code_pos == Some(pos))?
            .code_language_bounds()
    }

    /// Set the language of the code block starting at `pos`.
    pub fn set_code_language_at(&mut self, pos: usize, language: &str, cx: &mut Context<Self>) {
        if self.single_line || self.code_language(pos).is_none() {
            return;
        }
        let Some(node) = self.state.doc().node_at(pos) else {
            return;
        };
        let updated = node.with_attrs(node.attrs().with("language", language));
        let slice =
            markraft_core::Slice::from_fragment(markraft_core::Fragment::from_node(updated));
        let change = markraft_core::Change::replace(pos, pos + node.node_size(), slice);
        // The node keeps its size, so the caret keeps its position.
        if let Some(spec) =
            markraft_core::commands::changes_spec(&self.state, vec![change], "format.block")
        {
            let spec = spec.selection(self.state.selection().clone());
            self.edit(cx, false, vec![spec]);
        }
    }

    /// Where the caret's table is, or `None` outside one. Valid after a paint.
    pub fn table_at_caret(&self) -> Option<TableInfo> {
        let head = self.head();
        let line = self.frame.rows().iter().find(|line| line.contains(head))?;
        let cell = line.table?;
        let bounds = self
            .frame
            .rows()
            .iter()
            .filter(|line| line.table.is_some_and(|other| other.table == cell.table))
            .filter_map(LayoutLine::cell_bounds)
            .reduce(|all, bounds| all.union(&bounds))?;
        // A grid wider than the note is scrolled inside it, so the toolbar
        // anchors to the part of it the reader can actually see.
        let bounds = bounds.intersect(&self.frame.content_bounds());
        Some(TableInfo {
            bounds,
            cell_bounds: line.cell_bounds()?,
            row: cell.row,
            column: cell.column,
            rows: cell.rows,
            columns: cell.columns,
            alignment: cell.alignment,
        })
    }

    /// One edit of the table the caret is in, or a new table where there is
    /// none: what every table control resolves to. `false` where it does not
    /// apply — outside a table for every shape but [`TableOp::Insert`], and
    /// in a single-line editor always.
    pub fn table(&mut self, op: TableOp, cx: &mut Context<Self>) -> bool {
        if let Some(command) = self.table_operation(op) {
            self.run_command(&command, cx)
        } else {
            false
        }
    }

    fn table_operation(&self, op: TableOp) -> Option<Command> {
        use markraft_core::commands as c;
        if self.single_line {
            return None;
        }
        let types = self.types.table_types()?;
        Some(match op {
            TableOp::Insert { rows, columns } => c::insert_table(types, rows, columns),
            TableOp::AddRowBefore => c::add_row_before(types),
            TableOp::AddRowAfter => c::add_row_after(types),
            TableOp::AddColumnBefore => c::add_column_before(types),
            TableOp::AddColumnAfter => c::add_column_after(types),
            TableOp::DeleteRow => c::delete_row(types),
            TableOp::DeleteColumn => c::delete_column(types),
            TableOp::DeleteTable => c::delete_table(types),
            TableOp::SetAlignment(alignment) => c::set_column_alignment(types, alignment),
        })
    }

    /// Window bounds of the first line of the selection, or of the link touching the
    /// caret, for anchoring host popovers. Valid after the editor has painted.
    pub fn anchor_bounds(&self) -> Option<Bounds<Pixels>> {
        let doc = self.state.doc();
        let (start, end) = (
            self.state.selection().from(doc),
            self.state.selection().to(doc),
        );
        let row = surface::selection_anchor_row(self.frame.rows(), start, end)?;
        let offset = row.pos_to_offset(start);
        let range = if start != end {
            offset..row.pos_to_offset(end)
        } else if let Some((span, _)) = self
            .types
            .link
            .and_then(|ty| links::link_at(doc, ty, start))
        {
            row.pos_to_offset(span.start)..row.pos_to_offset(span.end)
        } else {
            offset..offset
        };
        if range.is_empty() {
            let caret = row.caret(range.start, self.caret.upstream());
            return Some(Bounds::new(caret, size(px(0.), row.line_height)));
        }
        let rectangles = row.rectangles(range, false);
        let first = *rectangles.first()?;
        // Only the first visual row: a popover belongs above where the text begins.
        Some(
            rectangles
                .iter()
                .filter(|rect| rect.origin.y == first.origin.y)
                .fold(first, |all, rect| all.union(rect)),
        )
    }

    fn publish(&mut self, text_input: bool, cx: &mut Context<Self>) {
        self.published_revision += 1;
        cx.emit(EditorEvent::Changed {
            revision: self.published_revision,
            text_input,
        });
        cx.notify();
    }

    fn sync_caret_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.focused = self.focus.is_focused(window);
        let focused = window.is_window_active() && self.focused;
        if self.caret_focused != focused {
            self.caret_focused = focused;
            self.reset_caret_blink(cx);
            cx.notify();
        }
    }

    /// The pointer took hold of a scrollbar's thumb, or let go of it.
    pub(crate) fn hold_scrollbar(&mut self, held: bool, cx: &mut Context<Self>) {
        if held {
            // The pointer is on the thumb now, not on the picture it came across.
            self.pointer = None;
            self.hover_picture(None, cx);
        }
    }

    /// Scroll the grid `table` sideways to `offset`, as far as it goes.
    pub(crate) fn scroll_table(&mut self, table: usize, offset: Pixels, cx: &mut Context<Self>) {
        let Some(grid) = self.frame.tables_mut().get_mut(&table) else {
            return;
        };
        let offset = offset.clamp(px(0.), grid.overflow);
        if offset != grid.offset {
            grid.offset = offset;
            cx.notify();
        }
    }

    pub(crate) fn reset_caret_blink(&mut self, cx: &mut Context<Self>) {
        // Dropping the previous task cancels its pending timer. Only the focused
        // editor with a collapsed, committed selection owns a ticking task.
        self.caret_blink_task = None;
        self.native_caret.hide();
        let doc = self.state.doc();
        if !self.caret_blink.reset(
            self.caret_focused,
            self.is_composing(),
            self.state.selection().is_empty(doc),
            self.extension_caret() != CaretShape::Bar || cx.reduce_motion(),
        ) {
            return;
        }
        self.caret_blink_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(caret::BLINK_INTERVAL).await;
                let tick = this.update(cx, |this, cx| {
                    let tick = this.caret_blink.tick();
                    if tick != caret::Tick::Stop {
                        cx.notify();
                    }
                    tick
                });
                if !matches!(tick, Ok(caret::Tick::Blink)) {
                    break;
                }
            }
        }));
    }

    /// The paint after the hand-off tick: a native layer blinks the bar at
    /// `bar`, or, when there is no bar to hand over or no layer to take it,
    /// GPUI shows the caret steady.
    pub(crate) fn hand_off_caret(
        &mut self,
        bar: Option<(Bounds<Pixels>, Hsla)>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if bar.is_some_and(|(bounds, color)| self.native_caret.show(window, bounds, color)) {
            self.caret_blink.handed_over();
        } else {
            self.caret_blink.settle();
            cx.notify();
        }
    }

    /// A frame was painted while a native layer blinks the caret. Something
    /// changed, so GPUI blinks it again, where the frame puts it and under
    /// whatever the frame drew over it.
    pub(crate) fn take_back_caret(&mut self, cx: &mut Context<Self>) {
        self.reset_caret_blink(cx);
        cx.notify();
    }

    /// Move the selection, as a pointer or an arrow key does.
    fn select(&mut self, head: usize, extend: bool, cx: &mut Context<Self>) {
        let doc = self.state.doc();
        let anchor = if extend {
            self.state.selection().anchor(doc)
        } else {
            head
        };
        let selection = if extend {
            Selection::text(anchor, head)
        } else {
            Selection::near(self.state.schema(), doc, head, 1)
        };
        let mut specs = vec![
            TransactionSpec::new()
                .selection(selection)
                .user_event(event::SELECT_POINTER)
                .scroll_into_view(),
        ];
        if self.is_composing() {
            specs.push(markraft_core::composition::finish_composition().sequential());
        }
        self.edit(cx, false, specs);
    }

    /// The document position under `point`.
    pub(crate) fn hit(&self, point: Point<Pixels>) -> usize {
        let Some(last) = self.frame.rows().last() else {
            return 0;
        };
        // Below the last row laid out is the document's end only where that
        // row is the document's last line.
        let at_end = last.index + 1 >= self.analysis.projection().line_count();
        if at_end && point.y >= last.origin.y + last.height {
            return last.offset_to_pos(last.char_len);
        }
        let (row, local) = self.row_under(point);
        if row.in_callout_header(point.y) {
            return row.offset_to_pos(0);
        }
        row.hit_position(row.char_at(local), self.analysis.projection())
    }

    /// The laid-out line `point` falls on, and the point relative to its origin.
    fn row_under(&self, point: Point<Pixels>) -> (&LayoutLine, Point<Pixels>) {
        let row = self
            .frame
            .rows()
            .iter()
            .find(|row| point.y < row.origin.y + row.height)
            .unwrap_or(&self.frame.rows()[0]);
        // A grid's cells share one band of y, and only the last of a row
        // carries the row's height, so the search above lands on that one
        // whatever column the point was in. The grid picks the column.
        let row = match row.table.map(|cell| cell.table) {
            Some(table) => surface::cell_under(self.frame.rows(), table, point).unwrap_or(row),
            None => row,
        };
        let local = gpui::point(point.x - row.origin.x, point.y - row.origin.y);
        (row, local)
    }

    /// A click inside source shown as text — an inline HTML tag — puts the caret
    /// where it was clicked, as it would in any other text. The click lands on
    /// the atom's edge, which spells the source out, and the caret then moves
    /// into the spelling. Where the spelling is not what was shown, the caret
    /// stays at the edge.
    fn caret_into_source(&mut self, point: Point<Pixels>, cx: &mut Context<Self>) {
        self.lay_out_at(point);
        let Some(last) = self.frame.rows().last() else {
            return;
        };
        if point.y >= last.origin.y + last.height {
            return;
        }
        let (row, local) = self.row_under(point);
        let Some((offset, source, before)) = row.source_text_at(local) else {
            return;
        };
        let pos = row.offset_to_pos(offset);
        let doc = self.state.doc();
        let Ok(resolved) = doc.resolve(pos) else {
            return;
        };
        let start = resolved.parent_offset();
        let spelled = resolved.parent().text_between(
            self.state.schema(),
            start,
            (start + source.chars().count()).min(resolved.parent().content_size()),
            None,
            None,
        );
        if spelled == source {
            self.select(pos + before, false, cx);
        }
    }

    fn select_point(&mut self, point: Point<Pixels>, extend: bool, cx: &mut Context<Self>) {
        self.lay_out_at(point);
        let (position, upstream) = self.hit_upstream(point);
        self.caret.landed(upstream);
        self.select(position, extend, cx);
    }

    /// The position under `target`, and whether the caret there belongs to the visual row
    /// above the one the point fell in.
    fn hit_upstream(&self, target: Point<Pixels>) -> (usize, bool) {
        let pos = self.hit(target);
        let upstream = self
            .row_at(pos)
            .map(|(row, offset)| {
                let visual = row.visual_for_offset(offset, false);
                row.origin.y + row.visual_top(visual) > target.y
            })
            .unwrap_or(false);
        (pos, upstream)
    }

    /// Every visual row's vertical centre, across the whole laid-out document,
    /// each one listed once however many lines sit on it.
    fn visual_row_centers(&self, x: Pixels) -> Vec<Pixels> {
        surface::merge_row_centers(
            self.frame
                .rows()
                .iter()
                .flat_map(|row| {
                    (0..row.navigable_rows()).filter_map(move |i| {
                        let y = row.origin.y + row.visual_top(i) + row.visual_height(i) * 0.5;
                        // Other columns may have different wrapping or taller
                        // objects. Only the cell reached at the kept column
                        // contributes stops to this vertical movement.
                        if let Some(cell) = row.table
                            && surface::cell_under(self.frame.rows(), cell.table, point(x, y))
                                .is_some_and(|under| under.index != row.index)
                        {
                            return None;
                        }
                        Some(y)
                    })
                })
                .collect(),
        )
    }

    /// The caret `delta` visual rows away and the column to keep there. `None` before the
    /// first paint, when there is no layout to walk.
    pub(crate) fn visual_row_target(&self, delta: isize) -> Option<(usize, Pixels, bool)> {
        let head = self.motion_head();
        let (row, offset) = self.row_at(head)?;
        let caret = row.caret(offset, self.caret.upstream());
        let x = self.caret.preferred_x().unwrap_or(caret.x);
        let centers = self.visual_row_centers(x);
        if centers.is_empty() {
            return None;
        }
        let visual = row.visual_for_offset(offset, self.caret.upstream());
        let center = row.origin.y + row.visual_top(visual) + row.visual_height(visual) * 0.5;
        let current = centers
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                (**a - center)
                    .abs()
                    .partial_cmp(&(**b - center).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(index, _)| index)
            .unwrap_or(centers.len() - 1);
        let next = (current as isize + delta).clamp(0, centers.len() as isize - 1) as usize;
        let target = point(x, centers[next]);
        let (position, upstream) = self.hit_upstream(target);
        Some((position, x, upstream))
    }

    /// Whether `position` shows on the same visual row as the caret.
    fn same_visual_row(&self, position: usize, upstream: bool) -> bool {
        let caret_y = |pos: usize, upstream: bool| {
            self.row_at(pos).map(|(row, offset)| {
                row.origin.y + row.visual_top(row.visual_for_offset(offset, upstream))
            })
        };
        caret_y(position, upstream) == caret_y(self.motion_head(), self.caret.upstream())
    }

    /// The start or end of the caret's visual row. A wrapped block has several.
    pub(crate) fn line_edge_target(&self, end: bool) -> Option<(usize, bool)> {
        let head = self.motion_head();
        let (row, offset) = self.row_at(head)?;
        let visual = row.visual_for_offset(offset, self.caret.upstream());
        Some(self.hit_upstream(point(
            if end {
                row.origin.x + row.width
            } else {
                row.origin.x
            },
            row.origin.y + row.visual_top(visual) + row.visual_height(visual) * 0.5,
        )))
    }

    /// Where a vertical move of `delta` rows from the caret goes: the one
    /// decision ↑ and ↓ and a modal extension's j and k share, so the block
    /// edges behave the same under either.
    ///
    /// The rules, in order, for a move down with nothing selected: at the end
    /// of a verbatim block that ends the document it leaves the block for a
    /// new one ([`exit_code`](markraft_core::commands::exit_code)); on a
    /// table's last visual row with nothing after the table it leaves the
    /// table ([`exit_table_below`](markraft_core::commands::exit_table_below));
    /// on a selected divider with nothing after it, likewise
    /// ([`chains::exit_leaf_below`]). With no row above
    /// the first or below the last, the caret goes to the start or the end of
    /// the document, as in every macOS text view, and a shifted arrow takes
    /// the selection there ([`chains::move_document_edge`]). Otherwise the
    /// move lands on the neighbouring row at the column the caret keeps.
    /// Before the first paint nothing moves.
    pub(crate) fn vertical_target(&self, delta: isize, extend: bool) -> VerticalMove {
        // Before the first paint there are no rows to move between, and no
        // edge to have reached.
        if self.frame.rows().is_empty() {
            return VerticalMove::Stay;
        }
        let head = self.head();
        let cursor = self.state.selection().is_cursor();
        let last_line = self.analysis.projection().line_count().saturating_sub(1);
        if delta > 0
            && !extend
            && cursor
            && self.analysis.projection().line_at(head) == Some(last_line)
            && self
                .analysis
                .projection()
                .line(last_line)
                .is_some_and(|line| line.to() == head && self.types.is_verbatim_block(line))
            && let Some(spec) = markraft_core::commands::exit_code()(&self.state)
        {
            return VerticalMove::Run(spec);
        }
        let target = self.visual_row_target(delta);
        let stuck =
            target.is_none_or(|(position, _, upstream)| self.same_visual_row(position, upstream));
        if delta > 0
            && !extend
            && cursor
            && stuck
            && let Some(types) = self.types.table_types()
            && let Some(spec) = markraft_core::commands::exit_table_below(types)(&self.state)
        {
            return VerticalMove::Run(spec);
        }
        if delta > 0
            && !extend
            && stuck
            && matches!(self.state.selection(), Selection::Node { .. })
            && let Some(spec) = chains::exit_leaf_below()(&self.state)
        {
            return VerticalMove::Run(spec);
        }
        if stuck {
            return match chains::move_document_edge(delta > 0, extend)(&self.state) {
                Some(spec) => VerticalMove::Run(spec),
                None => VerticalMove::Stay,
            };
        }
        match target {
            Some((position, x, upstream)) => VerticalMove::To {
                position,
                x,
                upstream,
            },
            None => VerticalMove::Stay,
        }
    }

    fn vertical(&mut self, delta: isize, extend: bool, cx: &mut Context<Self>) {
        self.lay_out_near(self.motion_head(), delta.unsigned_abs() + 1);
        match self.vertical_target(delta, extend) {
            VerticalMove::Run(spec) => {
                self.edit(cx, false, vec![spec]);
            }
            VerticalMove::To {
                position,
                x,
                upstream,
            } => {
                self.caret.landed(upstream);
                self.select(position, extend, cx);
                self.caret.moved_vertically(x);
            }
            VerticalMove::Stay => {}
        }
    }

    /// ⌘⌫ and ⌘⌦: delete to the start or the end of the caret's visual row, as
    /// every macOS text view does. On a textblock's first row — or its last,
    /// going forward — the deletion reaches the textblock's own edge, so a
    /// style's hidden opening or closing markup goes with the text it styled.
    /// At the edge already, or over a selection, the key does what Backspace or
    /// Delete does.
    fn delete_to_line_edge(&mut self, end: bool, cx: &mut Context<Self>) {
        self.lay_out_near(self.head(), 0);
        let fallback = || {
            if end {
                chains::delete_forward(&self.types)
            } else {
                chains::backspace(&self.types)
            }
        };
        let head = self.head();
        let range = self
            .state
            .selection()
            .is_cursor()
            .then(|| self.line_edge_range(head, end))
            .flatten();
        let command = match range {
            Some((from, to)) if from < to => chains::delete_within_textblock(from, to),
            _ => fallback(),
        };
        if !self.run_command(&command, cx) {
            cx.propagate();
        }
    }

    /// From `head` to the edge of its visual row that `end` names, ordered.
    fn line_edge_range(&self, head: usize, end: bool) -> Option<(usize, usize)> {
        let (row, offset) = self.row_at(head)?;
        let visual = row.visual_for_offset(offset, self.caret.upstream());
        let first = visual == 0;
        let last = visual + 1 == row.visual_rows();
        let edge = match end {
            false if first => row.from,
            true if last => row.to(),
            _ => self.line_edge_target(end)?.0,
        };
        Some((head.min(edge), head.max(edge)))
    }

    fn line_edge(&mut self, end: bool, extend: bool, cx: &mut Context<Self>) {
        self.lay_out_near(self.motion_head(), 0);
        if let Some((position, upstream)) = self.line_edge_target(end) {
            self.caret.forget_column();
            self.caret.landed(upstream);
            self.select(position, extend, cx);
        }
    }

    /// The selected content, as a slice.
    pub fn selection_slice(&self) -> markraft_core::Slice {
        clipboard::whole_items(&self.state, &self.types).unwrap_or_else(|| {
            self.state
                .selection()
                .content_with_schema(self.state.doc(), self.state.schema())
        })
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let slice = self.selection_slice();
        if slice.is_empty() {
            return;
        }
        let schema = self.state.schema().clone();
        let smart = self.smart_copy_eligible();
        match self.codecs.clone().filter(|_| !self.single_line) {
            Some(codecs) => clipboard::write(&schema, codecs.as_ref(), &slice, smart, cx),
            // Without codecs there is only one flavour to write, and a
            // single-line editor holds nothing but text anyway.
            None => {
                let text = conceal::slice_text(&schema, self.types.syntax, &slice);
                cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
                    text,
                    (if smart { clipboard::SMART_PREFIX } else { "" }).to_string(),
                ));
            }
        }
    }

    fn cut(&mut self, cx: &mut Context<Self>) {
        self.copy(cx);
        if let Some(spec) = self.smart_delete_spec() {
            self.edit(cx, false, vec![spec]);
        } else {
            self.run_command(&markraft_core::commands::delete_selection(), cx);
        }
    }

    /// Paste the clipboard's text as the characters it is, as Paste and Match
    /// Style does.
    pub fn paste_plain(&mut self, cx: &mut Context<Self>) {
        self.paste(clipboard::PasteMode::Plain, cx);
    }

    fn paste(&mut self, mode: clipboard::PasteMode, cx: &mut Context<Self>) {
        let item = cx
            .read_from_clipboard()
            .unwrap_or_else(|| ClipboardItem::new_string(String::new()));
        if self.file_paste
            && !matches!(mode, clipboard::PasteMode::Plain)
            && item.entries().iter().any(|entry| {
                matches!(
                    entry,
                    ClipboardEntry::Image(_) | ClipboardEntry::ExternalPaths(_)
                )
            })
        {
            cx.emit(EditorEvent::FilesPasted(item));
            return;
        }
        let clipboard_text = item.text();
        let text = clipboard_text.as_deref().unwrap_or_default();
        let literal = self.single_line
            || self.codecs.is_none()
            || matches!(mode, clipboard::PasteMode::Plain)
            || self.types.in_verbatim_block_at(&self.state);
        if literal && clipboard_text.is_none() {
            return;
        }
        let schema = self.state.schema().clone();
        let verbatim = self.types.in_verbatim_block_at(&self.state);
        let in_cell = self
            .types
            .table_types()
            .and_then(|types| markraft_core::commands::cell_at(types, &self.state))
            .is_some();
        let cell_break = self.types.raw_inline.and_then(|raw| {
            schema
                .create(
                    raw,
                    markraft_core::attrs! { "source" => "<br/>" },
                    MarkSet::empty(),
                    markraft_core::Fragment::empty(),
                )
                .ok()
        });
        let spec = if let Some(spec) = clipboard_text
            .as_ref()
            .filter(|_| !self.single_line)
            .and_then(|text| clipboard::math_source_paste(&self.state, &self.types, text))
        {
            Some(spec)
        } else if let Some(codecs) = self
            .codecs
            .clone()
            .filter(|_| in_cell && !self.single_line && clipboard_text.is_some())
            .filter(|_| !is_web_url(text.trim()) || self.types.link.is_none())
            && let Some(cell_break) = cell_break
        {
            // A GFM row is one line: each line pasted goes into the cell as its
            // inline content, with a `<br/>` between them — one for each line
            // ending, a blank line's included.
            let text = text.strip_suffix('\n').unwrap_or(text);
            let lines = text.split('\n').map(|line| {
                let line = line.trim_end_matches('\r');
                let slice = match mode {
                    clipboard::PasteMode::Plain => Some(codecs.from_text(line)),
                    _ => codecs.from_markup(line),
                };
                slice.map(|slice| cell_content(&schema, &slice, None))
            });
            let mut nodes = Vec::new();
            for (index, line) in lines.enumerate() {
                if index > 0 {
                    nodes.push(cell_break.clone());
                }
                if let Some(line) = line {
                    nodes.extend(line.content().iter().cloned());
                }
            }
            let slice =
                markraft_core::Slice::from_fragment(markraft_core::Fragment::from_nodes(nodes));
            if matches!(mode, clipboard::PasteMode::Plain) {
                markraft_core::commands::replace_selection_as(
                    slice,
                    markraft_core::ReplacementStyle::Receiving,
                    event::INPUT_PASTE,
                )(&self.state)
            } else {
                markraft_core::commands::replace_selection(slice)(&self.state)
            }
        } else if let Some(codecs) = self
            .codecs
            .clone()
            .filter(|_| matches!(mode, clipboard::PasteMode::Plain))
            .filter(|_| !self.single_line && !verbatim)
        {
            // The kind reads plain text as the characters it is.
            markraft_core::commands::replace_selection_as(
                codecs.from_text(text),
                markraft_core::ReplacementStyle::Receiving,
                event::INPUT_PASTE,
            )(&self.state)
        } else if literal {
            let text = single_line::text(text, self.single_line);
            chains::insert_plain(&self.types, &text)(&self.state)
        } else if is_web_url(text.trim())
            && self.types.link.is_some()
            && (!self.state.selection().is_empty(self.state.doc()) || self.active_link().is_none())
        {
            let command = self.link_command(self.types.link.expect("checked"), Some(text.trim()));
            match command(&self.state) {
                Ok(spec) => spec,
                Err(message) => {
                    self.edit_error = Some(EditRejection::Refused(message));
                    cx.notify();
                    return;
                }
            }
        } else if let Some(slice) = self
            .codecs
            .clone()
            .and_then(|codecs| clipboard::read_fragment(&schema, codecs.as_ref(), &item, mode, cx))
        {
            // Only an item with no text reaches here in a cell: its blocks go in
            // one after another, a `<br/>` between them.
            let slice = if in_cell {
                cell_content(&schema, &slice, cell_break.as_ref())
            } else {
                slice
            };
            markraft_core::commands::replace_selection(slice)(&self.state)
        } else {
            None
        };
        if let Some(spec) = spec {
            // A literal paste runs the typing command; whatever built the
            // spec, the action is a paste.
            let specs =
                self.smart_paste_specs(spec.replace_user_event(event::INPUT_PASTE), &item, cx);
            self.edit(cx, false, specs);
        }
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let previous_word_gesture = self.pointer_word_gesture.take();
        if event.modifiers.control {
            self.context_mouse_down(event, window, cx);
            return;
        }
        window.focus(&self.focus, cx);
        self.selecting = true;
        self.caret.forget_column();
        if event.modifiers.platform
            && let Some(url) = self.link_under(event.position)
        {
            self.selecting = false;
            Self::open_link(&url, cx);
            return;
        }
        if event.modifiers.platform
            && let Some(target) = self.equation_reference_under(event.position)
        {
            self.selecting = false;
            self.go_to(target, cx);
            return;
        }
        // ⌘-click on a footnote reference goes to its definition, as it follows
        // a link; the definition's label goes back to the first reference.
        if event.modifiers.platform
            && let Some(target) = self.footnote_definition_under(event.position)
        {
            self.selecting = false;
            self.go_to(target, cx);
            return;
        }
        let position = self.hit(event.position);
        if let Some((row, _)) = self.row_at(position)
            && row
                .footnote_marker()
                .is_some_and(|bounds| bounds.contains(&event.position))
            && let Some(label) =
                footnotes::definition_label_at(self.state.doc(), &self.types, row.from)
            && let Some(target) = footnotes::first_reference(self.state.doc(), &self.types, &label)
        {
            self.selecting = false;
            self.go_to(target, cx);
            return;
        }
        // A focused code block's language tag is chrome over the block's text:
        // a click on it opens the picker rather than placing the caret.
        if let Some(pos) = self.frame.rows().iter().find_map(|row| {
            row.code_language_bounds()
                .filter(|bounds| bounds.contains(&event.position))
                .and(row.code_pos)
        }) {
            self.selecting = false;
            self.run_control(
                accessibility::ControlAction::CodeLanguage(pos),
                true,
                window,
                cx,
            );
            return;
        }
        // Task markers are presentation outside the text coordinate space.
        if let Some((row, _)) = self.row_at(position)
            && row
                .task_marker()
                .is_some_and(|(_, bounds)| bounds.contains(&event.position))
        {
            let target = row.from;
            self.selecting = false;
            self.run_control(
                accessibility::ControlAction::ToggleTask(target),
                true,
                window,
                cx,
            );
            return;
        }
        // Resolve the clicked word against the frame the pointer actually saw.
        // Moving the caret can reveal source delimiters and change that layout.
        self.lay_out_at(event.position);
        let pointer_word = if event.click_count == 2 {
            previous_word_gesture
                .filter(|gesture| {
                    gesture.document.ptr_eq(self.state.doc())
                        && gesture.epoch == self.context_epoch
                        && gesture.modifiers == event.modifiers
                })
                .map(|gesture| gesture.word)
                .unwrap_or_else(|| self.pointer_word_at(event.position))
        } else if event.click_count == 1 {
            self.pointer_word_at(event.position)
        } else {
            None
        };
        let pointer_document = self.state.doc().clone();
        self.select_point(event.position, event.modifiers.shift, cx);
        if event.click_count == 1 && !event.modifiers.shift {
            self.caret_into_source(event.position, cx);
        }
        if event.click_count == 1
            && !event.modifiers.shift
            && !self.single_line
            && self.link_under(event.position).is_some()
        {
            cx.emit(EditorEvent::LinkClicked);
        }
        // A wiki link is an atom rather than a mark, so it carries no link mark
        // for `link_under` to find; the same click follows it.
        if event.click_count == 1
            && !event.modifiers.shift
            && !self.single_line
            && let Some(pos) = self.wiki_link_under(event.position)
            && let Some(node) = self.wiki_link_at(pos)
        {
            cx.emit(EditorEvent::WikiLinkClicked {
                target: wiki::wiki_link_target(&node),
                embed: wiki::wiki_link_embed(&node),
            });
        }
        let head = self.head();
        if event.click_count >= 3 {
            if let Some((index, _)) = self.analysis.projection().pos_to_line_offset(head)
                && let Some(line) = self.analysis.projection().line(index)
            {
                self.select_range(line.from(), line.to(), cx);
            }
        } else if event.click_count == 2 && pointer_document.ptr_eq(self.state.doc()) {
            if let Some(selection) = &pointer_word {
                self.edit(
                    cx,
                    false,
                    vec![
                        TransactionSpec::new()
                            .selection(selection.clone())
                            .user_event(event::SELECT_POINTER),
                    ],
                );
            } else {
                // Keep the existing whitespace and outside-text behavior;
                // actual characters use pointer-word rather than caret semantics.
                let from = self
                    .analysis
                    .projection()
                    .prev_word_boundary(head)
                    .unwrap_or(head);
                let to = self
                    .analysis
                    .projection()
                    .next_word_boundary(from)
                    .unwrap_or(head);
                self.select_range(from, to, cx);
            }
            self.word_selection = Some(self.state.selection().clone());
        }
        if event.click_count == 1 && pointer_document.ptr_eq(self.state.doc()) {
            // Store after this press settles its own caret/source selection.
            // Later edits, selection changes, marks, or composition invalidate
            // the target through the same epoch used by contextual snapshots.
            self.pointer_word_gesture = Some(PointerWordGesture {
                document: pointer_document,
                epoch: self.context_epoch,
                modifiers: event.modifiers,
                word: pointer_word,
            });
        }
        self.reset_caret_blink(cx);
        cx.notify();
    }

    fn select_range(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        self.edit(
            cx,
            false,
            vec![
                TransactionSpec::new()
                    .selection(Selection::text(from, to))
                    .user_event(event::SELECT_POINTER),
            ],
        );
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.selecting {
            self.select_point(event.position, true, cx);
        }
        if !self.release_hooked {
            // The atlas keeps an uploaded frame until it is dropped from it,
            // and a view released while playing never paints to drop its own.
            self.release_hooked = true;
            cx.on_release_in(window, |this, window, _| {
                this.player.stop();
                for frame in this.player.take_retired() {
                    let _ = window.drop_image(frame);
                }
            })
            .detach();
        }
        self.pointer = Some(event.position);
        self.hover_picture(Some(event.position), cx);
    }
    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    /// The one answer gpui asks the input handler for, and uses twice: it gates inserted
    /// text, and `ElementInputHandler` also returns it for
    /// `prefers_ime_for_printable_keys`, which is what decides whether a printable key
    /// goes to an active input method before key-binding matching.
    ///
    /// A live composition always accepts: the input method owns the marked text, so an
    /// extension that refuses mid-composition is ignored until it ends rather than
    /// stranding the candidate.
    pub(crate) fn accepts_text_input(&self) -> bool {
        self.is_composing() || self.extension_input_policy() == InputPolicy::Accept
    }
}

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.focus_subscriptions.is_none() {
            self.focus_subscriptions = Some([
                cx.on_focus(&self.focus, window, |this, window, cx| {
                    this.sync_caret_focus(window, cx);
                    this.run_extensions(extension::Update::default(), cx);
                }),
                cx.on_blur(&self.focus, window, |this, window, cx| {
                    this.selecting = false;
                    this.pointer_word_gesture = None;
                    this.sync_caret_focus(window, cx);
                    // The input method owns commit/unmark ordering. A host that
                    // dismisses an editor can explicitly cancel composition.
                    this.run_extensions(extension::Update::default(), cx);
                }),
                cx.observe_window_activation(window, |this, window, cx| {
                    this.sync_caret_focus(window, cx);
                }),
            ]);
        }
        self.sync_caret_focus(window, cx);
        self.prune_extensions();
        let key_context = self.extension_key_context();
        let overlay = self.extension_overlay(window, cx);
        let accessible_text = self.accessible_text.clone();
        let mut root = div()
            .id("markraft-editor")
            .role(if self.single_line {
                Role::TextInput
            } else {
                Role::MultilineTextInput
            })
            .aria_label(self.aria_label.clone())
            .aria_placeholder(self.placeholder.clone())
            .a11y_synthetic_children(move |builder| accessible_text.borrow_mut().write(builder))
            .size_full()
            .key_context(key_context)
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::context_mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !*hovered {
                    this.pointer = None;
                    this.hover_picture(None, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up));
        root = self.bind_accessibility_actions(root, cx);
        // Extension listeners run from window dispatch, so they may update the editor.
        // One listener per action: a listener consumes its action, so with one each the
        // first extension's would starve the others that listen for the same action.
        let mut listeners: Vec<(Box<dyn Action>, Vec<_>)> = Vec::new();
        for (id, handler) in self.extension_actions() {
            let entry = (id, handler.run);
            match listeners
                .iter_mut()
                .find(|(action, _)| action.partial_eq(&*handler.action))
            {
                Some((_, runs)) => runs.push(entry),
                None => listeners.push((handler.action, vec![entry])),
            }
        }
        for (action, runs) in listeners {
            root = root.on_boxed_action(
                &*action,
                cx.listener(move |this, _: &dyn Action, _, cx| {
                    for (id, run) in &runs {
                        this.run_extension_action(id, run, cx);
                    }
                }),
            );
        }
        root = self.bind_editing_actions(root, cx);
        let root = root
            .when(self.single_line, |this| {
                this.overflow_x_hidden().overflow_y_hidden()
            })
            .when(!self.single_line, |this| this.overflow_y_scroll())
            .track_scroll(&self.scroll)
            .on_scroll(cx.listener(|this, event: &gpui::ScrollEvent, _, _| {
                // Scrolling moves the pictures, not the pointer.
                this.pointer = Some(event.position);
                this.rehover.set(true);
            }))
            .p(self.style().padding)
            .pt(self.style().padding + self.style().top_overlay + self.style().lead_in)
            .pb(self.style().padding + self.style().bottom_overlay + self.style().lead_out)
            .bg(self.style().background)
            .text_color(self.style().text)
            .child(EditorSurface {
                editor: cx.entity(),
            });
        let editor = cx.entity();
        div()
            .size_full()
            .relative()
            .child(root)
            .when(!self.single_line, |this| {
                this.child(
                    Scrollbar::new("scrollbar", &self.scroll, self.style().scrollbar)
                        .inset(self.style().top_overlay, self.style().bottom_overlay)
                        .on_hold(
                            cx.listener(|this, held: &bool, _, cx| this.hold_scrollbar(*held, cx)),
                        ),
                )
            })
            // Deferred so it draws over the note and is positioned after the surface has
            // published this frame's rows.
            .when_some(overlay, |this, overlay: Overlay| {
                this.child(deferred(AnchoredOverlay {
                    editor,
                    anchor: overlay.anchor,
                    gap: overlay.gap,
                    child: overlay.element,
                }))
            })
    }
}

impl EditorView {
    /// The editor's own key bindings, each a chain of catalogue commands.
    fn bind_editing_actions(
        &self,
        mut root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        macro_rules! run {
            ($action:ty, $build:expr) => {
                root = root.on_action(cx.listener(|this, _: &$action, _, cx| {
                    let command: Command = $build(&this.types);
                    if !this.run_command(&command, cx) {
                        cx.propagate();
                    }
                }));
            };
        }
        macro_rules! rich {
            ($action:ty, $build:expr) => {
                root = root.on_action(cx.listener(|this, _: &$action, _, cx| {
                    if this.single_line {
                        cx.propagate();
                        return;
                    }
                    let command: Command = $build(&this.types);
                    if !this.run_command(&command, cx) {
                        cx.propagate();
                    }
                }));
            };
        }
        root = root
            .on_action(cx.listener(|this, _: &Backspace, _, cx| {
                if let Some(spec) = this.smart_delete_spec() {
                    this.edit(cx, false, vec![spec]);
                } else if !this.run_command(&chains::backspace(&this.types), cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                if let Some(spec) = this.smart_delete_spec() {
                    this.edit(cx, false, vec![spec]);
                } else if !this.run_command(&chains::delete_forward(&this.types), cx) {
                    cx.propagate();
                }
            }));
        run!(ParagraphStart, |_: &DocTypes| chains::textblock_edge(false));
        run!(ParagraphEnd, |_: &DocTypes| chains::textblock_edge(true));
        run!(DeleteToParagraphEnd, chains::delete_to_textblock_end);
        root =
            root.on_action(cx.listener(|this, _: &DeleteToLineStart, _, cx| {
                this.delete_to_line_edge(false, cx)
            }))
            .on_action(
                cx.listener(|this, _: &DeleteToLineEnd, _, cx| this.delete_to_line_edge(true, cx)),
            );
        root = root.on_action(cx.listener(|this, _: &Enter, _, cx| {
            if this.single_line {
                cx.propagate();
                return;
            }
            let command = chains::enter_with(&this.types, this.kind.as_ref());
            if !this.run_command(&command, cx) {
                cx.propagate();
            }
        }));
        root = root.on_action(cx.listener(|this, _: &LineBreak, _, cx| {
            if this.single_line {
                cx.propagate();
                return;
            }
            let command = chains::line_break(&this.types, this.kind.as_ref());
            if !this.run_command(&command, cx) {
                cx.propagate();
            }
        }));
        root = root.on_action(cx.listener(|this, _: &Indent, _, cx| {
            if this.single_line {
                cx.propagate();
                return;
            }
            let command = chains::indent(&this.types, &this.indent_text);
            if !this.run_command(&command, cx) {
                cx.propagate();
            }
        }));
        root = root.on_action(cx.listener(|this, _: &Outdent, _, cx| {
            if this.single_line {
                cx.propagate();
                return;
            }
            let command = chains::outdent(&this.types, &this.indent_text);
            if !this.run_command(&command, cx) {
                cx.propagate();
            }
        }));
        run!(Left, |types: &DocTypes| chains::move_grapheme(
            types,
            Direction::Backward,
            false
        ));
        run!(Right, |types: &DocTypes| chains::move_grapheme(
            types,
            Direction::Forward,
            false
        ));
        run!(SelectLeft, |types: &DocTypes| chains::move_grapheme(
            types,
            Direction::Backward,
            true
        ));
        run!(SelectRight, |types: &DocTypes| chains::move_grapheme(
            types,
            Direction::Forward,
            true
        ));
        run!(WordLeft, |types: &DocTypes| chains::move_word(
            types,
            Direction::Backward,
            false
        ));
        run!(WordRight, |types: &DocTypes| chains::move_word(
            types,
            Direction::Forward,
            false
        ));
        run!(SelectWordLeft, |types: &DocTypes| chains::move_word(
            types,
            Direction::Backward,
            true
        ));
        run!(SelectWordRight, |types: &DocTypes| chains::move_word(
            types,
            Direction::Forward,
            true
        ));
        run!(DeleteWordBackward, |types: &DocTypes| chains::delete_word(
            types,
            Direction::Backward
        ));
        run!(DeleteWordForward, |types: &DocTypes| chains::delete_word(
            types,
            Direction::Forward
        ));
        run!(DocumentStart, |_: &DocTypes| chains::move_document_edge(
            false, false
        ));
        run!(DocumentEnd, |_: &DocTypes| chains::move_document_edge(
            true, false
        ));
        run!(SelectDocumentStart, |_: &DocTypes| {
            chains::move_document_edge(false, true)
        });
        run!(SelectDocumentEnd, |_: &DocTypes| {
            chains::move_document_edge(true, true)
        });
        run!(Undo, |_: &DocTypes| chains::history(true));
        run!(Redo, |_: &DocTypes| chains::history(false));
        run!(SelectAll, chains::select_all);
        macro_rules! mark {
            ($action:ty, $role:ident) => {
                root = root.on_action(cx.listener(|this, _: &$action, _, cx| {
                    let command = this
                        .types
                        .$role
                        .filter(|_| !this.single_line)
                        .map(|ty| this.mark_command(ty, Attrs::empty()));
                    match command {
                        Some(command) if this.run_formatting(&command, cx) => {}
                        _ => cx.propagate(),
                    }
                }));
            };
        }
        mark!(Bold, strong);
        mark!(Italic, em);
        mark!(Code, code);
        mark!(Strikethrough, strikethrough);
        rich!(Paragraph, |types: &DocTypes| block(
            types,
            types.paragraph,
            Attrs::empty()
        ));
        rich!(Heading, |types: &DocTypes| block(
            types,
            types.heading,
            Attrs::from_pairs([("level", 1i64)])
        ));
        rich!(Heading2, |types: &DocTypes| block(
            types,
            types.heading,
            Attrs::from_pairs([("level", 2i64)])
        ));
        rich!(Heading3, |types: &DocTypes| block(
            types,
            types.heading,
            Attrs::from_pairs([("level", 3i64)])
        ));
        rich!(Heading4, |types: &DocTypes| block(
            types,
            types.heading,
            Attrs::from_pairs([("level", 4i64)])
        ));
        rich!(Heading5, |types: &DocTypes| block(
            types,
            types.heading,
            Attrs::from_pairs([("level", 5i64)])
        ));
        rich!(Heading6, |types: &DocTypes| block(
            types,
            types.heading,
            Attrs::from_pairs([("level", 6i64)])
        ));
        rich!(CodeBlock, |types: &DocTypes| match types.code_block {
            Some(ty) => chains::code_block(types, ty, Attrs::empty()),
            None => markraft_core::commands::command(|_| None),
        });
        rich!(Quote, chains::toggle_quote);
        rich!(MoveBlockUp, |types: &DocTypes| reorder::move_blocks(
            types,
            Direction::Backward
        ));
        rich!(MoveBlockDown, |types: &DocTypes| reorder::move_blocks(
            types,
            Direction::Forward
        ));
        rich!(Ordered, |types: &DocTypes| list(
            types,
            types.ordered_list,
            types.list_item
        ));
        rich!(Bullet, |types: &DocTypes| list(
            types,
            types.bullet_list,
            types.list_item
        ));
        rich!(Task, |types: &DocTypes| list(
            types,
            types.bullet_list,
            types.task_item
        ));
        root = root.on_action(cx.listener(|this, _: &ToggleTask, _, cx| {
            if this.single_line {
                cx.propagate();
                return;
            }
            let command = markraft_core::commands::chain(vec![
                math_edit::finish(&this.types),
                chains::toggle_task(&this.types),
            ]);
            if !this.run_command(&command, cx) {
                cx.propagate();
            }
        }));
        root = root
            .on_action(cx.listener(|this, _: &ChooseCodeLanguage, window, cx| {
                if let Some(pos) = this.active_code_pos() {
                    this.run_control(
                        accessibility::ControlAction::CodeLanguage(pos),
                        true,
                        window,
                        cx,
                    );
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &CopyCodeBlock, window, cx| {
                if let Some(pos) = this.active_code_pos() {
                    this.run_control(
                        accessibility::ControlAction::CopyCode(pos),
                        true,
                        window,
                        cx,
                    );
                } else {
                    cx.propagate();
                }
            }));
        root = root
            .on_action(cx.listener(|this, _: &Up, _, cx| this.vertical(-1, false, cx)))
            .on_action(cx.listener(|this, _: &Down, _, cx| this.vertical(1, false, cx)))
            .on_action(cx.listener(|this, _: &SelectUp, _, cx| this.vertical(-1, true, cx)))
            .on_action(cx.listener(|this, _: &SelectDown, _, cx| this.vertical(1, true, cx)))
            .on_action(cx.listener(|this, _: &Home, _, cx| this.line_edge(false, false, cx)))
            .on_action(cx.listener(|this, _: &End, _, cx| this.line_edge(true, false, cx)))
            .on_action(cx.listener(|this, _: &SelectHome, _, cx| this.line_edge(false, true, cx)))
            .on_action(cx.listener(|this, _: &SelectEnd, _, cx| this.line_edge(true, true, cx)))
            .on_action(cx.listener(|this, _: &CancelComposition, _, cx| {
                if this.is_composing() {
                    this.cancel_composition(cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy(cx)))
            .on_action(cx.listener(|this, _: &Cut, _, cx| {
                this.cut(cx);
            }))
            .on_action(
                cx.listener(|this, _: &Paste, _, cx| {
                    this.paste(clipboard::PasteMode::Formatted, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &PastePlain, _, cx| {
                this.paste(clipboard::PasteMode::Plain, cx)
            }))
            .on_action(cx.listener(|this, _: &PasteMarkdown, _, cx| {
                this.paste(clipboard::PasteMode::Markdown, cx)
            }))
            .on_action(
                cx.listener(|_, _: &CharacterPalette, window, _| window.show_character_palette()),
            );
        root
    }
}

/// Toggle a block type that the schema may not declare.
fn block(types: &DocTypes, ty: Option<NodeTypeId>, attrs: Attrs) -> Command {
    match ty {
        Some(ty) => chains::toggle_block(types, ty, attrs),
        None => markraft_core::commands::command(|_| None),
    }
}

/// Toggle a list whose type or item type the schema may not declare.
///
/// A new list takes the schema's default attributes: the view has no list
/// preference of its own, so a host that wants another marker binds the
/// action itself and calls [`chains::toggle_list`] with its attributes.
fn list(types: &DocTypes, ty: Option<NodeTypeId>, item: Option<NodeTypeId>) -> Command {
    match (ty, item) {
        (Some(ty), Some(item)) => chains::toggle_list(types, ty, Attrs::empty(), item),
        _ => markraft_core::commands::command(|_| None),
    }
}

#[cfg(test)]
mod pointer_word_tests;

#[cfg(test)]
mod reading_selection_tests;

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod link_tests {
    use super::openable_url;

    #[test]
    fn only_web_and_mail_links_open() {
        assert_eq!(
            openable_url("https://a.example/x").as_deref(),
            Some("https://a.example/x")
        );
        assert_eq!(
            openable_url("mailto:a@b.example").as_deref(),
            Some("mailto:a@b.example")
        );
        assert_eq!(
            openable_url("a.example/x").as_deref(),
            Some("https://a.example/x")
        );
        assert_eq!(
            openable_url("localhost:8080/x").as_deref(),
            Some("https://localhost:8080/x")
        );
        assert_eq!(openable_url("file:///etc/passwd"), None);
        assert_eq!(openable_url("javascript:alert(1)"), None);
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod key_binding_tests {
    use super::list_key_bindings;
    use gpui::{Keystroke, Modifiers};

    #[test]
    fn list_shortcuts_match_macos_shifted_digit_events() {
        let bindings = list_key_bindings();
        for (index, key) in ["&", "*", "("].into_iter().enumerate() {
            // macOS GPUI clears Shift after translating the key to its symbol.
            let typed = Keystroke {
                modifiers: Modifiers::command(),
                key: key.into(),
                key_char: None,
            };
            for (binding_index, binding) in bindings.iter().enumerate() {
                assert_eq!(
                    binding.match_keystrokes(std::slice::from_ref(&typed)),
                    (index == binding_index).then_some(false)
                );
            }
        }
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod document_guard_tests {
    use super::{DocumentGuard, EditRejection, apply_guarded, build_state, clipboard, ime};
    use crate::typeahead::tests::{at, state_of, types_of};
    use markraft_commonmark::{CommonMarkCodecs, commonmark_schema, from_markdown};
    use markraft_core::kind::DocTypes;
    use markraft_core::{
        Attrs, EditorState, Selection, TransactionAppenderFn, TransactionSpec, commands,
        composition::{
            cancel_composition, committed_document, composition_range, is_composing,
            update_composition,
        },
        history::{redo, redo_depth, undo, undo_depth},
        protocol::{appended, origin},
        transaction_appender,
    };
    use std::sync::Arc;

    fn read_only() -> DocumentGuard {
        Box::new(|_| {
            Err(EditRejection::ReadOnly(
                "This document is read-only.".into(),
            ))
        })
    }

    fn assert_unchanged(before: &EditorState, after: &EditorState) {
        assert_eq!(before.doc(), after.doc());
        assert_eq!(before.selection(), after.selection());
        assert_eq!(undo_depth(before), undo_depth(after));
        assert_eq!(redo_depth(before), redo_depth(after));
        assert_eq!(composition_range(before), composition_range(after));
        assert_eq!(committed_document(before), committed_document(after));
    }

    #[test]
    fn read_only_rejects_commands_no_filter_and_extension_edits_atomically() {
        let initial = at(&state_of("original"), 4);
        let spec = commands::insert_text("changed")(&initial).unwrap();
        let attempts = [
            spec.clone(),
            spec.clone().no_filter(),
            spec.annotate(origin().of("extension:test".into()))
                .no_filter(),
        ];
        for spec in attempts {
            let mut state = initial.clone();
            assert!(apply_guarded(&mut state, [spec], Some(&read_only())).is_err());
            assert_unchanged(&initial, &state);
            assert_eq!(undo_depth(&state), 0);
        }
    }

    #[test]
    fn mark_only_commands_cannot_bypass_read_only() {
        let mut state = state_of("original");
        apply_guarded(
            &mut state,
            [TransactionSpec::new().selection(Selection::text(1, 5))],
            None,
        )
        .unwrap();
        let before = state.clone();
        let strong = state.schema().mark_id("strong").unwrap();
        let spec = commands::toggle_mark(strong, Attrs::empty())(&state).unwrap();
        assert!(apply_guarded(&mut state, [spec.no_filter()], Some(&read_only())).is_err());
        assert_unchanged(&before, &state);
    }

    #[test]
    fn rejecting_undo_or_redo_does_not_consume_history() {
        let original = state_of("base");
        let mut state = original.clone();
        let typed = commands::insert_text("new")(&state).unwrap();
        apply_guarded(&mut state, [typed], None).unwrap();
        let edited = state.clone();
        let undo_spec = undo(&state).unwrap();
        assert!(apply_guarded(&mut state, [undo_spec.clone()], Some(&read_only())).is_err());
        assert_unchanged(&edited, &state);
        apply_guarded(&mut state, [undo_spec], None).unwrap();
        assert_eq!(state.doc(), original.doc());
        let undone = state.clone();
        let redo_spec = redo(&state).unwrap();
        assert!(apply_guarded(&mut state, [redo_spec.clone()], Some(&read_only())).is_err());
        assert_unchanged(&undone, &state);
        apply_guarded(&mut state, [redo_spec], None).unwrap();
        assert_eq!(state.doc(), edited.doc());
    }

    #[test]
    fn rejected_first_ime_candidate_leaves_no_composition_or_history() {
        let mut state = at(&state_of("before 😀"), 4);
        let before = state.clone();
        let candidate = update_composition(&state, "中", 1).unwrap();
        assert!(apply_guarded(&mut state, [candidate], Some(&read_only())).is_err());
        assert_unchanged(&before, &state);
        assert!(!is_composing(&state));
        assert!(cancel_composition(&state).is_none());
    }

    #[test]
    fn rejected_ime_refinement_and_commit_preserve_the_live_candidate() {
        let mut state = at(&state_of("before"), 4);
        let original = state.clone();
        let candidate = update_composition(&state, "中", 1).unwrap();
        apply_guarded(&mut state, [candidate], None).unwrap();
        let preview = state.clone();
        let refinement = update_composition(&state, "中文", 2).unwrap();
        assert!(apply_guarded(&mut state, [refinement], Some(&read_only())).is_err());
        assert_unchanged(&preview, &state);
        let commit = ime::commit_specs(&state, &types_of(&state), None, "中文");
        assert!(apply_guarded(&mut state, commit, Some(&read_only())).is_err());
        assert_unchanged(&preview, &state);
        assert!(is_composing(&state));
        let cancel = cancel_composition(&state).unwrap();
        apply_guarded(&mut state, [cancel], None).unwrap();
        assert_unchanged(&original, &state);
    }

    #[test]
    fn appender_output_is_validated_before_any_transaction_is_published() {
        let schema = commonmark_schema();
        let doc = from_markdown(&schema, "base").unwrap();
        let appender: TransactionAppenderFn = Arc::new(|transaction| {
            if !transaction.doc_changed() || transaction.annotation(appended()).is_some() {
                return None;
            }
            commands::insert_text("!")(transaction.state())
        });
        let (mut state, _) = build_state(
            &schema,
            &transaction_appender().of(appender),
            Some(doc),
            &DocTypes::none(),
        );
        let before = state.clone();
        let guard_schema = schema.clone();
        let forbid_exclamation: DocumentGuard = Box::new(move |doc| {
            if guard_schema.describe(doc).contains('!') {
                Err(EditRejection::Protected(
                    "Unsupported appender output.".into(),
                ))
            } else {
                Ok(())
            }
        });
        let edit = commands::insert_text("safe")(&state).unwrap();
        assert!(apply_guarded(&mut state, [edit.clone()], Some(&forbid_exclamation)).is_err());
        assert_unchanged(&before, &state);
        let transactions = apply_guarded(&mut state, [edit], None).unwrap();
        assert_eq!(transactions.len(), 2);
        assert!(schema.describe(state.doc()).contains('!'));
        assert_eq!(undo_depth(&state), 1);
        let undo_spec = undo(&state).unwrap();
        // This appender reacts to every document change, so inspect the inverse
        // directly rather than asking it to append to an undo once again.
        let undone = state.update([undo_spec]).unwrap();
        assert_eq!(undone.new_doc(), before.doc());
    }

    #[test]
    fn transaction_guard_sees_the_whole_chain_and_commits_source_with_state() {
        use markraft_commonmark::{SourceDocument, SourceTrack};
        use std::sync::atomic::{AtomicUsize, Ordering};
        let schema = commonmark_schema();
        let source = SourceDocument::parse(&schema, "base").unwrap();
        let track = Arc::new(SourceTrack::new(source.clone()));
        let calls = Arc::new(AtomicUsize::new(0));
        let appender: TransactionAppenderFn = Arc::new(|transaction| {
            if !transaction.doc_changed() || transaction.annotation(appended()).is_some() {
                return None;
            }
            commands::insert_text("!")(transaction.state())
        });
        let (mut state, _) = build_state(
            &schema,
            &transaction_appender().of(appender),
            Some(source.document().clone()),
            &DocTypes::none(),
        );
        let before = state.clone();
        let guard_track = track.clone();
        let guard_calls = calls.clone();
        let guard_schema = schema.clone();
        let guard: super::TransactionGuard = Box::new(move |transactions| {
            assert_eq!(transactions.len(), 2);
            guard_calls.fetch_add(1, Ordering::Relaxed);
            guard_track
                .apply_transactions(&guard_schema, transactions)
                .map_err(|error| EditRejection::Protected(error.to_string()))
        });
        let edit = commands::insert_text("new")(&state).unwrap();
        // A snapshot rejection must run before a source guard with side effects.
        assert!(
            super::apply_guarded_transactions(
                &mut state,
                [edit.clone()],
                Some(&read_only()),
                Some(&guard)
            )
            .is_err()
        );
        assert_unchanged(&before, &state);
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        let transactions =
            super::apply_guarded_transactions(&mut state, [edit], None, Some(&guard)).unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(state.doc(), transactions.last().unwrap().new_doc());
        assert_eq!(track.save(&schema, state.doc()).unwrap(), "new!base");
    }

    #[test]
    fn isolated_host_edits_split_and_resume_explicit_groups() {
        let mut state = at(&state_of("base"), 1);
        for _ in 0..2 {
            apply_guarded(
                &mut state,
                [TransactionSpec::new()
                    .effect(markraft_core::history::begin_undo_group().of(()))
                    .add_to_history(false)],
                None,
            )
            .unwrap();
        }
        let original = state.doc().clone();
        let typed = commands::insert_text("first")(&state).unwrap();
        apply_guarded(&mut state, [typed], None).unwrap();
        let before_host = state.doc().clone();
        let host = commands::insert_text("host")(&state).unwrap();
        super::apply_guarded_transactions_with_groups(&mut state, [host], None, None, Some(2))
            .unwrap();
        let after_host = state.doc().clone();
        for text in ["later", "more"] {
            let typed = commands::insert_text(text)(&state).unwrap();
            apply_guarded(&mut state, [typed], None).unwrap();
        }
        assert_eq!(undo_depth(&state), 3);
        for expected in [after_host, before_host, original] {
            let spec = undo(&state).unwrap();
            apply_guarded(&mut state, [spec], None).unwrap();
            assert_eq!(state.doc(), &expected);
        }
    }

    #[test]
    fn rejected_isolated_edits_keep_the_original_group_and_source() {
        use markraft_commonmark::{SourceDocument, SourceTrack};
        let schema = commonmark_schema();
        let source = SourceDocument::parse(&schema, "base").unwrap();
        let track = Arc::new(SourceTrack::new(source.clone()));
        let (mut state, _) = build_state(
            &schema,
            &markraft_core::Extension::none(),
            Some(source.document().clone()),
            &DocTypes::none(),
        );
        let schema_for_guard = schema.clone();
        let track_for_guard = track.clone();
        let guard: super::TransactionGuard = Box::new(move |transactions| {
            if schema_for_guard
                .describe(transactions.last().unwrap().new_doc())
                .contains("blocked")
            {
                return Err(EditRejection::Protected("Rejected host edit".into()));
            }
            track_for_guard
                .apply_transactions(&schema_for_guard, transactions)
                .map_err(|error| EditRejection::Protected(error.to_string()))
        });
        apply_guarded(
            &mut state,
            [TransactionSpec::new()
                .effect(markraft_core::history::begin_undo_group().of(()))
                .add_to_history(false)],
            None,
        )
        .unwrap();
        let first = commands::insert_text("first")(&state).unwrap();
        super::apply_guarded_transactions(&mut state, [first], None, Some(&guard)).unwrap();
        let before = state.clone();
        let before_source = track.snapshot().render(&schema, state.doc()).unwrap();
        let blocked = commands::insert_text("blocked")(&state).unwrap();
        assert!(
            super::apply_guarded_transactions_with_groups(
                &mut state,
                [blocked],
                None,
                Some(&guard),
                Some(1)
            )
            .is_err()
        );
        assert_unchanged(&before, &state);
        assert_eq!(
            track.snapshot().render(&schema, state.doc()).unwrap(),
            before_source
        );
        let last = commands::insert_text("last")(&state).unwrap();
        super::apply_guarded_transactions(&mut state, [last], None, Some(&guard)).unwrap();
        assert_eq!(undo_depth(&state), 1);
        let undo = undo(&state).unwrap();
        super::apply_guarded_transactions(&mut state, [undo], None, Some(&guard)).unwrap();
        assert_eq!(state.doc(), source.document());
        assert_eq!(
            track.snapshot().render(&schema, state.doc()).unwrap(),
            "base"
        );
    }

    #[test]
    fn transaction_guard_rejection_keeps_state_and_history() {
        let mut state = at(&state_of("original"), 4);
        let before = state.clone();
        let guard: super::TransactionGuard =
            Box::new(|_| Err(EditRejection::Protected("Cannot save.".into())));
        let edit = commands::insert_text("new")(&state).unwrap();
        assert!(super::apply_guarded_transactions(&mut state, [edit], None, Some(&guard)).is_err());
        assert_unchanged(&before, &state);
    }

    #[test]
    fn a_rejection_reaches_the_host_as_the_case_it_was_refused_for() {
        let initial = at(&state_of("original"), 4);
        let mut state = initial.clone();
        // A guard's own case is carried through untouched, so the host can tell a
        // file that takes no edit at all from one change it cannot keep.
        let spec = commands::insert_text("changed")(&state).unwrap();
        assert_eq!(
            apply_guarded(&mut state, [spec.clone()], Some(&read_only())).unwrap_err(),
            EditRejection::ReadOnly("This document is read-only.".into())
        );
        assert_unchanged(&initial, &state);
        let protected: DocumentGuard =
            Box::new(|_| Err(EditRejection::Protected("Protected source.".into())));
        assert_eq!(
            apply_guarded(&mut state, [spec], Some(&protected)).unwrap_err(),
            EditRejection::Protected("Protected source.".into())
        );
        assert_unchanged(&initial, &state);
    }

    #[test]
    fn read_only_preserves_selection_and_copy_content() {
        let mut state = state_of("copy **this**");
        let before = state.doc().clone();
        let selection = Selection::text(1, state.doc().content_size() - 1);
        apply_guarded(
            &mut state,
            [TransactionSpec::new().selection(selection)],
            Some(&read_only()),
        )
        .unwrap();
        let slice = state
            .selection()
            .content_with_schema(state.doc(), state.schema());
        let codecs = CommonMarkCodecs::new(state.schema().clone(), Default::default());
        assert_eq!(clipboard::markup(&codecs, &slice), "copy **this**");
        assert_eq!(state.doc(), &before);
        assert_eq!(undo_depth(&state), 0);
    }
}

use std::sync::Arc;

use gpui::{App, ClipboardItem, Context, Window};
use markraft_core::{
    AttrValue, Attrs, EditorState, MarkTypeId, NodeTypeId, TransactionSpec,
    commands::{self as core_commands, Command as Edit},
    kind::chains,
};
use markraft_gpui::EditorView;

use super::NoteEditor;
use crate::{
    commands::Command,
    editor::{
        EditorMode,
        edits::{Blocks, insert_blocks},
        text::markdown,
    },
    t,
    ui::{Toast, ToastKind, report_error},
};

const STARTER_DIAGRAM: &str = "flowchart TD\n  A[Start] --> B[End]";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Text(Option<&'static str>),
    Highlight(Option<&'static str>),
}

impl NoteEditor {
    pub fn is_shown(&self) -> bool {
        self.view.is_some()
    }

    pub fn is_measured(&self, cx: &App) -> bool {
        let view = self.view.as_ref();
        view.is_some_and(|view| view.read(cx).content_height().is_some())
    }

    pub fn can_edit(&self) -> bool {
        !self.options.read_only && self.mode != EditorMode::Preview && self.view.is_some()
    }

    pub fn can_format(&self, _: &App) -> bool {
        self.can_edit() && self.mode == EditorMode::Edit
    }

    pub fn shows_tools(&self, cx: &App) -> bool {
        self.can_format(cx) && !self.settings.zen && self.options.surface.has_ribbon()
    }

    pub fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::SaveNote => self.session.update(cx, |session, cx| session.save(cx)),
            Command::CopyNoteMarkdown => self.copy_as_markdown(window, cx),
            Command::SwitchToEdit => self.set_mode(EditorMode::Edit, window, cx),
            Command::SwitchToPreview => self.set_mode(EditorMode::Preview, window, cx),
            Command::SwitchToRaw => self.set_mode(EditorMode::Raw, window, cx),
            Command::CollapseAllHeadings => self.fold_all_headings(true, cx),
            Command::ExpandAllHeadings => self.fold_all_headings(false, cx),
            Command::ToggleHeadingOrListCollapse => self.toggle_fold_at_caret(window, cx),
            command if self.can_format(cx) => self.format(command, window, cx),
            _ => {}
        }
    }

    fn format(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        let types = markdown::types();
        match command {
            Command::Bold => self.toggle_mark(types.strong, cx),
            Command::Italic => self.toggle_mark(types.em, cx),
            Command::Underline => self.toggle_mark(types.underline, cx),
            Command::Strikethrough => self.toggle_mark(types.strikethrough, cx),
            Command::Heading1 => self.toggle_heading(1, cx),
            Command::Heading2 => self.toggle_heading(2, cx),
            Command::Heading3 => self.toggle_heading(3, cx),
            Command::BulletList => self.toggle_list(types.bullet_list, types.list_item, cx),
            Command::NumberedList => self.toggle_list(types.ordered_list, types.list_item, cx),
            Command::TodoList => self.toggle_list(types.bullet_list, types.task_item, cx),
            Command::Quote => self.edit(&chains::toggle_quote(types), cx),
            Command::CodeBlock => {
                if let Some(code) = types.code_block {
                    self.edit(&chains::code_block(types, code, Attrs::empty()), cx);
                }
            }
            Command::MermaidChart => self.insert(Blocks::code("mermaid", STARTER_DIAGRAM), cx),
            Command::Table => {
                if let Some(table) = types.table_types() {
                    self.edit(&core_commands::insert_table(table, 3, 3), cx);
                }
            }
            Command::Divider => self.insert(Blocks::divider(), cx),
            Command::DetailsBlock => self.insert(Blocks::details("Toggle title"), cx),
            Command::CalloutInfo => self.insert(Blocks::callout("info"), cx),
            Command::CalloutTip => self.insert(Blocks::callout("tip"), cx),
            Command::CalloutSuccess => self.insert(Blocks::callout("success"), cx),
            Command::CalloutWarning => self.insert(Blocks::callout("warning"), cx),
            Command::CalloutError => self.insert(Blocks::callout("error"), cx),
            Command::LinkClear => self.edit_view(cx, |view, cx| view.set_link(None, cx)),
            Command::LinkSet => self.ask_for_link(window, cx),
            Command::ExtractSelectionToNote => self.ask_to_extract(window, cx),
            Command::InsertImage => self.pick_pictures(window, cx),
            Command::PasteWithoutFormatting => {
                self.edit_view(cx, |view, cx| view.paste_plain(cx));
                self.focus_text(window, cx);
            }
            command => {
                if let Some(paint) = paint_of(command) {
                    self.paint(paint, window, cx);
                }
            }
        }
    }

    pub(in crate::editor) fn edit_view<R: Default>(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut EditorView, &mut Context<EditorView>) -> R,
    ) -> R {
        match &self.view {
            Some(view) => view.update(cx, |view, cx| {
                let scroll = view.scroll_offset();
                let result = edit(view, cx);
                view.set_scroll_offset(scroll, cx);
                result
            }),
            None => R::default(),
        }
    }

    pub fn edit(&mut self, command: &Edit, cx: &mut Context<Self>) {
        self.edit_view(cx, |view, cx| view.run_command(command, cx));
    }

    pub fn apply(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&EditorState) -> Option<TransactionSpec>,
    ) -> bool {
        self.edit_view(cx, |view, cx| {
            edit(view.state()).is_some_and(|spec| view.dispatch([spec], cx))
        })
    }

    pub fn insert(&mut self, blocks: Option<Blocks>, cx: &mut Context<Self>) {
        let Some(blocks) = blocks else {
            return;
        };
        self.edit_view(cx, |view, cx| {
            view.begin_undo_group();
            view.run_command(&core_commands::delete_selection(), cx);
            let spec = insert_blocks(view.state(), blocks);
            if let Some(spec) = spec {
                view.dispatch([spec], cx);
            }
            view.end_undo_group();
        });
    }

    fn toggle_mark(&mut self, mark: Option<MarkTypeId>, cx: &mut Context<Self>) {
        if let Some(mark) = mark {
            self.edit_view(cx, |view, cx| view.toggle_mark(mark, Attrs::empty(), cx));
        }
    }

    pub fn toggle_code(&mut self, cx: &mut Context<Self>) {
        self.toggle_mark(markdown::types().code, cx);
    }

    pub fn toggle_heading(&mut self, level: i64, cx: &mut Context<Self>) {
        let types = markdown::types();
        if let Some(heading) = types.heading {
            let attrs = Attrs::empty().with("level", AttrValue::Int(level));
            self.edit(&chains::toggle_block(types, heading, attrs), cx);
        }
    }

    pub fn set_paragraph(&mut self, cx: &mut Context<Self>) {
        if let Some(paragraph) = markdown::types().paragraph {
            let set = core_commands::set_block_type(paragraph, Attrs::empty());
            self.edit(&set, cx);
        }
    }

    fn toggle_list(
        &mut self,
        list: Option<NodeTypeId>,
        item: Option<NodeTypeId>,
        cx: &mut Context<Self>,
    ) {
        if let (Some(list), Some(item)) = (list, item) {
            let toggle = chains::toggle_list(markdown::types(), list, Attrs::empty(), item);
            self.edit(&toggle, cx);
        }
    }

    pub fn paint(&mut self, paint: Paint, window: &mut Window, cx: &mut Context<Self>) {
        let types = markdown::types();
        let (mark, color) = match paint {
            Paint::Text(color) => (types.text_color, color),
            Paint::Highlight(color) => (types.highlight, color),
        };
        let Some(mark) = mark else {
            return;
        };
        let set = markdown::formatter().set_color(mark, color);
        let formatting: markraft_core::kind::Formatting =
            Arc::new(move |state| set(state).map_err(|refusal| refusal.to_string()));
        self.edit_view(cx, |view, cx| view.run_formatting(&formatting, cx));
        self.report_refusal(window, cx);
    }

    fn copy_as_markdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.session.read(cx).text() {
            Ok(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                Toast::new(ToastKind::Success, t!("editor:note.copiedAsMarkdown")).show(window, cx);
            }
            Err(error) => report_error(t!("editor:note.copyFailed"), &error, window, cx),
        }
    }
}

fn paint_of(command: Command) -> Option<Paint> {
    Some(match command {
        Command::ColorGray => Paint::Text(Some("gray")),
        Command::ColorBrown => Paint::Text(Some("brown")),
        Command::ColorOrange => Paint::Text(Some("orange")),
        Command::ColorYellow => Paint::Text(Some("yellow")),
        Command::ColorGreen => Paint::Text(Some("green")),
        Command::ColorBlue => Paint::Text(Some("blue")),
        Command::ColorPurple => Paint::Text(Some("purple")),
        Command::ColorRed => Paint::Text(Some("red")),
        Command::ColorClear => Paint::Text(None),
        Command::HighlightYellow => Paint::Highlight(Some("yellow")),
        Command::HighlightBlue => Paint::Highlight(Some("blue")),
        Command::HighlightGreen => Paint::Highlight(Some("green")),
        Command::HighlightRed => Paint::Highlight(Some("red")),
        Command::HighlightClear => Paint::Highlight(None),
        _ => return None,
    })
}

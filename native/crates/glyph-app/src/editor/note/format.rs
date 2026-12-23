use gpui::App;
use markraft_core::AttrValue;

use super::NoteEditor;
use crate::{
    editor::text::markdown,
    theme::{HighlightColor, TextColor},
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Format {
    pub heading: Option<i64>,
    pub paragraph: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
    pub bullets: bool,
    pub numbers: bool,
    pub tasks: bool,
    pub quote: bool,
    pub code_block: bool,
    pub color: Option<TextColor>,
    pub highlight: Option<HighlightColor>,
}

impl NoteEditor {
    pub fn active_format(&self, cx: &App) -> Format {
        let Some(view) = self.view.as_ref().filter(|_| self.entered) else {
            return Format::default();
        };
        let view = view.read(cx);
        let types = markdown::types();
        let marks = view.active_marks();
        let has = |mark: Option<_>| mark.is_some_and(|mark| marks.contains_type(mark));
        let color = |mark: Option<_>| {
            let mark = marks.get(mark?)?;
            let color = mark.attrs.get("color").and_then(AttrValue::as_str)?;
            Some(color.to_owned())
        };
        let mut format = Format {
            bold: has(types.strong),
            italic: has(types.em),
            underline: has(types.underline),
            strike: has(types.strikethrough),
            code: has(types.code),
            link: has(types.link) || view.active_link().is_some(),
            color: color(types.text_color).and_then(|id| TextColor::from_id(&id)),
            highlight: color(types.highlight).and_then(|id| HighlightColor::from_id(&id)),
            ..Format::default()
        };
        let Ok(head) = view.doc().resolve(view.head()) else {
            return format;
        };
        for depth in 1..=head.depth() {
            let node = head.node(depth);
            let kind = Some(node.type_id());
            format.paragraph |= kind == types.paragraph;
            format.quote |= kind == types.blockquote;
            format.code_block |= kind == types.code_block;
            format.numbers |= kind == types.ordered_list;
            format.tasks |= kind == types.task_item;
            format.bullets |= kind == types.list_item
                && Some(head.node(depth - 1).type_id()) == types.bullet_list;
            if kind == types.heading {
                format.heading = node.attrs().get("level").and_then(AttrValue::as_int);
            }
        }
        format
    }
}

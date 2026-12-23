use glyph_core::rel_path::{basename, split_editable_file_name};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, Entity, FontWeight, IntoElement,
    MouseButton, Pixels, Role, SharedString, Subscription, Window, div, prelude::*, px, relative,
};

use super::{PaneArea, PaneSnapshot, crumbs::opens_crumb_menu, trail::Part};
use crate::{
    t,
    theme::{ActiveTheme as _, motion::BASE},
    ui::{
        FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, InlineRename, InlineRenameEvent,
        WindowDrag as _,
    },
};

const NOTE_EXTENSION: &str = ".md";
const TITLE_HEIGHT: f32 = 28.;

pub(super) struct TitleEdit {
    path: SharedString,
    field: Entity<InlineRename>,
    _events: Subscription,
}

fn renamed(file_name: &str, typed: &str, untitled: &str) -> Option<String> {
    let (current, extension) = split_editable_file_name(file_name);
    let typed = typed.trim();
    let stem = match (typed.is_empty(), current.is_empty()) {
        (false, _) => typed,
        (true, false) => current,
        (true, true) => untitled,
    };
    let extension = if extension.is_empty() {
        NOTE_EXTENSION
    } else {
        extension
    };
    let next = format!("{stem}{extension}");
    (next != file_name).then_some(next)
}

impl PaneArea {
    pub(super) fn render_title(
        &mut self,
        pane: &PaneSnapshot,
        part: &Part,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let frame = div()
            .flex()
            .h(px(TITLE_HEIGHT))
            .min_w_0()
            .items_center()
            .px(px(7.))
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(1.2))
            .text_color(colors.text_primary);
        let editing = self.title.as_ref().filter(|edit| edit.path == part.path);
        if let Some(edit) = editing {
            return frame
                .id("note-title-field")
                .keeps_window_still()
                .w(width)
                .child(edit.field.clone())
                .into_any_element();
        }
        let renamed_from = pane
            .tabs
            .iter()
            .find(|tab| Some(tab.id) == pane.active)
            .and_then(|tab| tab.renamed_from.clone());
        let label = div().min_w_0().truncate().child(part.label.clone());
        let label = match renamed_from {
            Some(from) => label
                .with_animation(
                    SharedString::from(format!("title-{from}-{}", part.path)),
                    Animation::new(BASE),
                    |label, progress| label.opacity(progress),
                )
                .into_any_element(),
            None => label.into_any_element(),
        };
        let path = part.path.clone();
        let name = basename(&part.path).to_owned();
        frame
            .id("note-title")
            .keeps_window_still()
            .max_w(width)
            .cursor_text()
            .role(Role::Button)
            .tab_index(0)
            .inner_focus_ring(cx)
            .hover_fill(HoverFill::new(colors.bg_hover, cx.theme().radius.md))
            .child(label)
            .on_click(cx.listener(move |area, _, window, cx| {
                area.edit_title(path.clone(), window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                opens_crumb_menu(&self.context, part.clone()),
            )
            .hinted(t!("tabs.renameNamed", name = name))
            .into_any_element()
    }

    pub(in crate::shell) fn edit_title(
        &mut self,
        path: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let stem = split_editable_file_name(basename(&path)).0.to_owned();
        let field = cx.new(|cx| InlineRename::new(stem, t!("tabs.untitled"), window, cx));
        let events = cx.subscribe_in(&field, window, |area, _, event, window, cx| match event {
            InlineRenameEvent::Commit(value) => area.commit_title(value, window, cx),
            InlineRenameEvent::Cancel => area.close_title(cx),
        });
        self.title = Some(TitleEdit {
            path,
            field,
            _events: events,
        });
        cx.notify();
    }

    fn close_title(&mut self, cx: &mut Context<Self>) {
        self.title = None;
        cx.notify();
    }

    fn commit_title(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = &self.title else {
            return;
        };
        let path = edit.path.clone();
        let Some(name) = renamed(basename(&path), typed, &t!("tabs.untitled")) else {
            return self.close_title(cx);
        };
        let area = cx.weak_entity();
        self.context
            .rename_path(&path, &name, window, cx, move |_, _, _, cx| {
                if let Err(error) = area.update(cx, |area, cx| area.close_title(cx)) {
                    tracing::debug!(%error, "the space closed during a rename");
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_keep_their_extension_and_never_end_up_empty() {
        let next = |file: &str, typed: &str| renamed(file, typed, "Untitled");
        assert_eq!(next("Plan.md", " Goals ").as_deref(), Some("Goals.md"));
        assert_eq!(next("Plan.md", ""), None);
        assert_eq!(next("Plan.md", "Plan"), None);
        assert_eq!(next("Plan.markdown", "A").as_deref(), Some("A.markdown"));
    }
}

use std::time::Duration;

use gpui::{
    App, Bounds, ClipboardItem, Entity, IntoElement, Pixels, RenderOnce, SharedString, Window, div,
    point, prelude::*, px, size,
};
use markraft_gpui::{EditorView, PlacedLine, Widget};

use super::{Frame, OverlayButton};
use crate::{
    assets::IconName,
    editor::{
        languages::{LANGUAGES, known_language, language_name},
        note::NoteEditor,
        present::{BlockKind, code_language},
        previews::PreviewKind,
    },
    t,
    theme::ActiveTheme as _,
    ui::{Hinted as _, HoverFill, HoverFilled as _, Menu, MenuItem, show_context_menu},
};

const CONTROL_HEIGHT: Pixels = px(18.);
const FEEDBACK: Duration = Duration::from_millis(1500);
const EDGE: Pixels = px(10.);
const MENU_GAP: Pixels = px(4.);

fn language_button(
    before: usize,
    language: &str,
    menu_at: gpui::Point<Pixels>,
    frame: &Frame<'_>,
) -> impl IntoElement + use<> {
    let theme = &frame.facts.theme;
    let colors = theme.colors;
    let hover = colors.bg_inset.blend(colors.bg_hover);
    let label = match known_language(language) {
        Some(id) => language_name(id),
        None => language.to_owned().into(),
    };
    let menu = language_menu(language, before, frame.view);
    div()
        .id(("code-language", before))
        .flex()
        .items_center()
        .h(CONTROL_HEIGHT)
        .px(px(5.))
        .rounded(theme.radius.sm)
        .bg(colors.bg_inset)
        .font_family(theme.fonts.ui.clone())
        .text_size(theme.scale.text.xs2)
        .text_color(colors.text_tertiary)
        .hover_fill(HoverFill::new(hover, theme.radius.sm))
        .hover(move |style| style.text_color(colors.text_primary))
        .cursor_pointer()
        .block_mouse_except_scroll()
        .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
            window.prevent_default();
        })
        .on_click(move |_, window, cx| show_context_menu(menu(), menu_at, window, cx))
        .child(label)
        .hinted(t!("editor:codeBlock.setLanguage"))
}

fn language_menu(
    language: &str,
    before: usize,
    view: &Entity<EditorView>,
) -> impl Fn() -> Menu + use<> {
    let current = known_language(language);
    let custom = current.is_none().then(|| language.to_owned());
    let view = view.clone();
    move || {
        let row = |id: String, label: SharedString, checked: bool| {
            let view = view.clone();
            MenuItem::new(label, move |window, cx| {
                view.update(cx, |view, cx| view.set_code_language_at(before, &id, cx));
                let focus = gpui::Focusable::focus_handle(view.read(cx), cx);
                window.focus(&focus, cx);
            })
            .checked(checked)
        };
        let own = custom
            .clone()
            .map(|language| row(language.clone(), language.into(), true));
        let known = LANGUAGES
            .into_iter()
            .map(|id| row(id.to_owned(), language_name(id), current == Some(id)));
        Menu::new().items(own.into_iter().chain(known))
    }
}

#[derive(IntoElement)]
struct CopyCode {
    before: usize,
    text: SharedString,
}

impl RenderOnce for CopyCode {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let copied = window.use_keyed_state(("code-copied", self.before), cx, |_, _| false);
        let shown = *copied.read(cx);
        let (icon, label) = if shown {
            (IconName::Tick02Icon, t!("editor:codeBlock.copied"))
        } else {
            (IconName::Copy01Icon, t!("editor:codeBlock.copy"))
        };
        let ink = shown.then_some(cx.theme().colors.status_success_fg);
        OverlayButton::new(("code-copy", self.before), icon, label)
            .ink(ink)
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(self.text.to_string()));
                copied.update(cx, |copied, cx| {
                    *copied = true;
                    cx.notify();
                    cx.spawn(async move |copied, cx| {
                        cx.background_executor().timer(FEEDBACK).await;
                        copied
                            .update(cx, |copied, cx| {
                                *copied = false;
                                cx.notify();
                            })
                            .ok();
                    })
                    .detach();
                });
            })
    }
}

fn run_preview(note: &Entity<NoteEditor>, before: usize) -> OverlayButton {
    let note = note.clone();
    OverlayButton::new(
        ("code-preview", before),
        IconName::PlayIcon,
        t!("editor:codeBlock.runPreview"),
    )
    .on_click(move |_, window, cx| {
        note.update(cx, |note, cx| note.run_code_preview(before, window, cx));
    })
}

fn placed(at: gpui::Point<Pixels>, width: Pixels, element: impl IntoElement) -> Widget {
    Widget {
        bounds: Bounds::new(at, size(width, CONTROL_HEIGHT)),
        element: element.into_any_element(),
    }
}

fn block_controls(frame: &Frame<'_>, line: &PlacedLine) -> Option<Vec<Widget>> {
    let facts = frame.facts;
    let own = *facts.flow(line.index)?.own();
    let writable = facts.is_editing();
    if own.kind != BlockKind::Code
        || facts.preview(line.index).is_some()
        || (writable && !facts.touches_line(line.index))
    {
        return None;
    }
    let before = line.from.checked_sub(1)?;
    let language = code_language(facts.line(line.index)?).unwrap_or_default();
    let top = line.bounds.top() + own.top.unwrap_or_default() + px(4.);
    let left = frame.column.left() + own.left + EDGE;
    let right = frame.column.right() - own.right - EDGE;
    let copy = CopyCode {
        before,
        text: facts.line_text(line.index).to_owned().into(),
    };
    let preview =
        (writable && PreviewKind::of(language).is_some()).then(|| run_preview(frame.note, before));
    let buttons = div()
        .size_full()
        .flex()
        .justify_end()
        .gap(px(4.))
        .children(preview)
        .child(copy);
    let half = ((right - left) / 2.).max(px(0.));
    let mut widgets = vec![placed(point(right - half, top), half, buttons)];
    if writable {
        let menu_at = point(left, top + CONTROL_HEIGHT + MENU_GAP);
        let row = div()
            .size_full()
            .flex()
            .child(language_button(before, language, menu_at, frame));
        widgets.push(placed(point(left, top), half, row));
    }
    Some(widgets)
}

pub fn controls(frame: &Frame<'_>) -> Vec<Widget> {
    let blocks = frame.lines.iter();
    blocks
        .filter_map(|line| block_controls(frame, line))
        .flatten()
        .collect()
}

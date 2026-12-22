use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, KeyDownEvent, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::input::InputState;

use super::FindBar;
use crate::{
    assets::IconName,
    editor::NoteEditor,
    t,
    theme::{
        ActiveTheme as _, Theme,
        color::{fade, mix},
    },
    ui::{Button, ButtonSize, ButtonVariant, FloatingSurface, Hinted as _, Icon, bare_input},
};

const WIDTH: f32 = 430.;
const TOP: f32 = 8.;
const ROOM: f32 = 48.;
const REPLACE_ROOM: f32 = 30.;
const FIELD_HEIGHT: f32 = 26.;

fn count(current: Option<usize>, total: usize, query: &str) -> SharedString {
    if query.is_empty() {
        SharedString::default()
    } else {
        let current = current.map_or(usize::from(total > 0), |index| index + 1);
        format!("{current} / {total}").into()
    }
}

fn step(
    id: &'static str,
    glyph: &'static str,
    label: SharedString,
    disabled: bool,
    theme: &Theme,
    press: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let colors = theme.colors;
    let button = div()
        .id(id)
        .flex()
        .flex_none()
        .size(theme.scale.icon.xl2)
        .items_center()
        .justify_center()
        .text_size(theme.scale.text.base)
        .font_weight(FontWeight::MEDIUM)
        .text_color(colors.text_secondary)
        .child(glyph);
    if disabled {
        return button.opacity(0.5).into_any_element();
    }
    button
        .hover(|button| button.text_color(colors.text_primary))
        .on_click(press)
        .hinted(label)
        .into_any_element()
}

fn field(input: &Entity<InputState>, theme: &Theme) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .h(px(FIELD_HEIGHT))
        .px(px(2.))
        .text_size(theme.scale.text.sm)
        .child(bare_input(input))
}

impl NoteEditor {
    pub(in crate::editor) fn find_room(&self) -> gpui::Pixels {
        match &self.find {
            Some(bar) if bar.replacing => px(ROOM + REPLACE_ROOM),
            Some(_) => px(ROOM),
            None => px(0.),
        }
    }

    pub(in crate::editor) fn find_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let bar = self.find.as_ref()?;
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let status = self.view.as_ref()?.read(cx).find_status();
        let room = window.viewport_size().width - px(20.);
        let surface = FloatingSurface::new()
            .w(px(WIDTH).min(room))
            .flex()
            .flex_col()
            .gap(px(4.))
            .pl(px(9.))
            .pr(px(6.))
            .py(px(5.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(fade(colors.border_default, 82.))
            .bg(mix(colors.bg_primary, 94., colors.bg_secondary))
            .shadow(theme.overlay_shadow())
            .child(self.query_row(bar, status.current, status.total, &theme, cx))
            .when(bar.replacing, |surface| {
                surface.child(self.replace_row(bar, status.total == 0, &theme, cx))
            });
        Some(
            div()
                .absolute()
                .top(px(TOP))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .capture_key_down(cx.listener(|note, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                cx.stop_propagation();
                                note.close_find(window, cx);
                            }
                        }))
                        .child(surface),
                )
                .into_any_element(),
        )
    }

    fn query_row(
        &self,
        bar: &FindBar,
        current: Option<usize>,
        total: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let query = bar.query.read(cx).value();
        let count = count(current, total, &query);
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                Icon::new(IconName::Search)
                    .size(theme.scale.icon.sm)
                    .color(theme.colors.text_tertiary),
            )
            .child(field(&bar.query, theme))
            .child(
                div()
                    .flex_none()
                    .min_w(px(48.))
                    .text_right()
                    .text_size(theme.scale.text.xs)
                    .text_color(theme.colors.text_tertiary)
                    .child(count),
            )
            .child(step(
                "previous-match",
                "↑",
                t!("editor:find.previous"),
                total == 0,
                theme,
                cx.listener(|note, _, _, cx| note.step_match(false, cx)),
            ))
            .child(step(
                "next-match",
                "↓",
                t!("editor:find.next"),
                total == 0,
                theme,
                cx.listener(|note, _, _, cx| note.step_match(true, cx)),
            ))
            .child(step(
                "close-find",
                "×",
                t!("editor:find.close"),
                false,
                theme,
                cx.listener(|note, _, window, cx| note.close_find(window, cx)),
            ))
    }

    fn replace_row(
        &self,
        bar: &FindBar,
        disabled: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let button = |id: &'static str, label: SharedString| {
            Button::new(id, label)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::ExtraSmall)
                .disabled(disabled)
        };
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                Icon::new(IconName::PencilEdit02Icon)
                    .size(theme.scale.icon.sm)
                    .color(theme.colors.text_tertiary),
            )
            .child(field(&bar.replacement, theme))
            .child(button("replace-match", t!("editor:find.replace")).on_click(
                cx.listener(|note, _, window, cx| note.replace_matches(false, window, cx)),
            ))
            .child(
                button("replace-matches", t!("editor:find.replaceAll")).on_click(
                    cx.listener(|note, _, window, cx| note.replace_matches(true, window, cx)),
                ),
            )
    }
}

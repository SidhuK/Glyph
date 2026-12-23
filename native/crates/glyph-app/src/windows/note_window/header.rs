use gpui::{Context, FontWeight, IntoElement, div, prelude::*, px, relative};

use super::NoteWindow;
use crate::{
    assets::IconName,
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{Icon, Pressable, WindowDrag as _},
};

const HEIGHT: f32 = 48.;
const BUTTON: f32 = 32.;
const TRAFFIC_LIGHTS: f32 = 82.;

fn badge(text: gpui::SharedString, cx: &gpui::App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let ink = theme.colors.status_warning_fg;
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded_full()
        .border_1()
        .border_color(fade(ink, 28.))
        .bg(fade(ink, 10.))
        .text_color(mix(ink, 88., theme.colors.text_primary))
        .text_size(theme.scale.text.xs2)
        .line_height(relative(1.4))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

pub(super) fn header(note: &NoteWindow, cx: &mut Context<NoteWindow>) -> impl IntoElement + use<> {
    let is_inside = note.is_inside();
    let folder = note.target.folder();
    let path = note.target.path.clone();
    let window = cx.entity();
    let theme = cx.theme();
    let (colors, text) = (theme.colors, theme.scale.text);
    let border = fade(colors.border_default, 62.);
    let surface = fade(colors.bg_primary, 78.);
    let reveal = (!folder.is_empty()).then(|| {
        Pressable::new("reveal")
            .gap(px(5.))
            .min_w_0()
            .pl(px(2.))
            .pr(px(4.))
            .h(theme.scale.px(BUTTON))
            .rounded(theme.radius.sm)
            .text_color(colors.text_tertiary)
            .text_size(text.xs)
            .line_height(relative(1.35))
            .hover_fill(fade(colors.bg_hover, 70.))
            .hover_ink(colors.text_primary)
            .hint(t!("fileTree.showInFinder"))
            .child(Icon::new(IconName::Archive04Icon).size(theme.scale.icon.xs))
            .child(div().truncate().child(folder))
            .on_click(move |_, _, cx| cx.reveal_path(&path))
    });
    let outside = (!is_inside).then(|| badge(t!("windows.outsideSpace"), cx));
    let read_only = note
        .target
        .is_read_only
        .then(|| badge(t!("windows.readOnly"), cx));
    let open = is_inside.then(|| {
        Pressable::new("open-in-glyph")
            .selector("open-in-glyph")
            .h(theme.scale.px(BUTTON))
            .px(px(10.))
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(border)
            .bg(surface)
            .text_color(colors.text_secondary)
            .text_size(text.xs)
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(1.))
            .hover_fill(fade(colors.bg_hover, 84.))
            .hover_ink(colors.text_primary)
            .hint(t!("windows.openInGlyphHint"))
            .child(t!("commandPalette.footer.openInGlyph"))
            .on_click(move |_, view, cx| {
                window.update(cx, |note, cx| note.open_in_glyph(view, cx));
            })
    });
    div()
        .id("note-window-header")
        .drags_window()
        .flex()
        .flex_none()
        .min_h(px(HEIGHT))
        .pt(px(10.))
        .pb(px(2.))
        .items_center()
        .gap(px(12.))
        .pl(px(TRAFFIC_LIGHTS))
        .pr(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pr(px(8.))
                .child(
                    div()
                        .truncate()
                        .text_size(text.md)
                        .line_height(relative(1.3))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(note.target.title()),
                )
                .child(
                    div()
                        .flex()
                        .min_w_0()
                        .items_center()
                        .gap(px(8.))
                        .mt(px(2.))
                        .children(reveal)
                        .children(outside)
                        .children(read_only),
                ),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .children(open)
                .child(
                    div()
                        .keeps_window_still()
                        .p(px(2.))
                        .rounded_full()
                        .border_1()
                        .border_color(border)
                        .bg(surface)
                        .child(note.modes.clone()),
                ),
        )
}

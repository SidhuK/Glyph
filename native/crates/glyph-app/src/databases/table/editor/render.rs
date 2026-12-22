use gpui::{
    Anchor, AnyElement, Context, FontWeight, IntoElement, KeyDownEvent, MouseButton,
    MouseMoveEvent, Render, SharedString, Window, anchored, deferred, div, prelude::*, px,
    relative,
};

use super::{CellEditor, Mode};
use crate::{
    assets::IconName,
    databases::tag_name::tag_name,
    t,
    theme::{ActiveTheme as _, ring},
    ui::{FloatingSurface, Hinted as _, Icon, bare_input},
};

const FIELD_HEIGHT: f32 = 28.;
const FIELD_TOP: f32 = 4.;
const FIELD_PADDING: f32 = 10.;
const WIDEST: f32 = 480.;
const LINKS_WIDTH: f32 = 280.;
const PANEL_WIDTH: (f32, f32) = (180., 320.);
const PANEL_HEIGHT: f32 = 220.;
const LINKS_HEIGHT: f32 = 260.;
const TOKEN: &str = "cell-token";
const TOKEN_INPUT_HEIGHT: f32 = 22.;

fn below(content: impl IntoElement, on_right: bool) -> AnyElement {
    let anchor = match on_right {
        true => Anchor::TopRight,
        false => Anchor::TopLeft,
    };
    div()
        .absolute()
        .top(relative(1.))
        .mt(px(4.))
        .map(|place| match on_right {
            true => place.right_0(),
            false => place.left_0(),
        })
        .child(
            deferred(
                anchored()
                    .anchor(anchor)
                    .snap_to_window_with_margin(px(8.))
                    .child(div().occlude().child(content)),
            )
            .with_priority(1),
        )
        .into_any_element()
}

impl CellEditor {
    fn render_token(&self, index: usize, text: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let label = match self.mode {
            Mode::Tags => tag_name(text).to_owned(),
            _ => text.to_owned(),
        };
        let hint = t!("collections.cell.removeValue", value = label.clone());
        div()
            .id(index)
            .group(TOKEN)
            .flex()
            .min_w_0()
            .max_w_full()
            .items_center()
            .gap(px(3.))
            .h(px(20.))
            .px(px(6.))
            .rounded(theme.radius.sm)
            .bg(colors.bg_hover)
            .hover(move |style| style.bg(colors.bg_active))
            .text_size(theme.scale.text.xs2)
            .text_color(colors.text_primary)
            .child(div().min_w_0().truncate().child(label))
            .child(
                div()
                    .flex_none()
                    .opacity(0.)
                    .group_hover(TOKEN, |style| style.opacity(1.))
                    .child(Icon::new(IconName::Cancel01Icon).size(px(10.))),
            )
            .hinted(hint)
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(cx.listener(move |editor, _, _, cx| {
                cx.stop_propagation();
                editor.remove(index, cx);
            }))
            .into_any_element()
    }

    fn render_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.value.value_list.iter().enumerate();
        let tokens: Vec<_> = match self.mode.holds_tokens() {
            true => tokens
                .map(|(index, text)| self.render_token(index, text, cx))
                .collect(),
            false => Vec::new(),
        };
        let theme = cx.theme();
        let colors = theme.colors;
        let mut mirror = self.input.read(cx).value().to_string();
        mirror.push_str("000");
        let has_tokens = self.mode.holds_tokens();
        let height = match tokens.is_empty() {
            true => FIELD_HEIGHT,
            false => TOKEN_INPUT_HEIGHT,
        };
        let input = div()
            .relative()
            .h(px(height))
            .min_w_full()
            .rounded(theme.radius.lg)
            .bg(colors.bg_primary)
            .shadow(vec![ring(1., colors.border_focus).inset()])
            .child(
                div()
                    .h_full()
                    .px(px(FIELD_PADDING))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .invisible()
                    .child(mirror),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(FIELD_PADDING))
                    .right(px(FIELD_PADDING))
                    .flex()
                    .items_center()
                    .child(bare_input(&self.input).text_size(theme.scale.text.sm)),
            );
        div()
            .occlude()
            .flex()
            .flex_wrap()
            .gap(px(4.))
            .min_w_full()
            .max_w(px(WIDEST))
            .rounded(theme.radius.md)
            .when(has_tokens, |field| {
                field.w_full().min_h(px(FIELD_HEIGHT)).bg(colors.bg_primary)
            })
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::NORMAL)
            .text_color(colors.text_primary)
            .children(tokens)
            .child(input)
            .into_any_element()
    }

    fn render_suggestions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let suggestions = self.suggestions(cx);
        if suggestions.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let colors = theme.colors;
        let (text, radius) = (theme.scale.text, theme.radius.md);
        let title = match self.mode {
            Mode::Tags => t!("collections.cell.suggestedTags"),
            _ => t!("collections.cell.suggestedValues"),
        };
        let rows = suggestions.into_iter().enumerate().map(|(index, value)| {
            let label = match self.mode {
                Mode::Tags => tag_name(&value).to_owned(),
                _ => value.clone(),
            };
            div()
                .id(index)
                .flex()
                .flex_none()
                .h(px(28.))
                .items_center()
                .px(px(8.))
                .rounded(radius)
                .hover(move |style| style.bg(colors.bg_hover))
                .child(div().min_w_0().truncate().child(label))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |editor, _, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        match editor.mode.holds_tokens() {
                            true => editor.add(&value, window, cx),
                            false => editor.set_draft(&value, window, cx),
                        }
                    }),
                )
        });
        let rows: Vec<_> = rows.collect();
        let (least, most) = PANEL_WIDTH;
        let panel = FloatingSurface::new()
            .p(px(4.))
            .min_w(px(least))
            .max_w(px(most))
            .child(
                div()
                    .pt(px(2.))
                    .px(px(8.))
                    .pb(px(4.))
                    .text_size(text.xs)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_secondary)
                    .child(title),
            )
            .child(
                div()
                    .id("suggestions")
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .max_h(px(PANEL_HEIGHT))
                    .overflow_y_scroll()
                    .text_size(text.sm)
                    .text_color(colors.text_primary)
                    .children(rows),
            );
        Some(below(panel, true))
    }

    fn render_links(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.links.options.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let (colors, text, radius) = (theme.colors, theme.scale.text, theme.radius.md);
        let rows = self
            .links
            .options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                div()
                    .id(index)
                    .flex_none()
                    .py(px(5.))
                    .px(px(8.))
                    .rounded(radius)
                    .when(index == self.links.active, |row| row.bg(colors.bg_hover))
                    .child(
                        div()
                            .truncate()
                            .text_size(text.sm)
                            .line_height(relative(1.4))
                            .child(SharedString::from(option.title.clone())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(text.xs)
                            .line_height(relative(1.35))
                            .text_color(colors.text_tertiary)
                            .child(SharedString::from(option.path.clone())),
                    )
                    .on_mouse_move(cx.listener(move |editor, _: &MouseMoveEvent, _, cx| {
                        if editor.links.active != index {
                            editor.links.active = index;
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |editor, _, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            editor.choose_link(index, false, window, cx);
                        }),
                    )
            });
        let rows: Vec<_> = rows.collect();
        let panel = FloatingSurface::new().p(px(4.)).w(px(LINKS_WIDTH)).child(
            div()
                .id("links")
                .flex()
                .flex_col()
                .max_h(px(LINKS_HEIGHT))
                .overflow_y_scroll()
                .children(rows),
        );
        Some(below(panel, true))
    }
}

impl Render for CellEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = div()
            .id("cell-editor")
            .relative()
            .size_full()
            .on_click(|_, _, cx| cx.stop_propagation());
        if let Some(picker) = self.picker.clone() {
            let panel = FloatingSurface::new().child(picker.clone());
            return frame
                .on_key_down(cx.listener(move |editor, event: &KeyDownEvent, _, cx| {
                    let is_handled = picker.update(cx, |picker, cx| picker.key_down(event, cx));
                    if event.keystroke.key == "escape" {
                        editor.close(cx);
                    }
                    if is_handled || event.keystroke.key == "escape" {
                        cx.stop_propagation();
                    }
                }))
                .child(below(panel, true));
        }
        let panel = self
            .render_links(cx)
            .or_else(|| self.render_suggestions(cx));
        let field = div()
            .absolute()
            .top(px(FIELD_TOP))
            .min_w_full()
            .map(|place| match self.mode {
                Mode::Title => place.left_0(),
                _ => place.right_0(),
            })
            .child(self.render_field(cx))
            .children(panel);
        frame.child(deferred(field))
    }
}

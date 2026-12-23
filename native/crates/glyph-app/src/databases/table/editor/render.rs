use gpui::{
    AnyElement, Context, FontWeight, IntoElement, KeyDownEvent, MouseButton, Render, Role, Window,
    deferred, div, prelude::*, px,
};

use super::{CellEditor, Mode, panels::below};
use crate::{
    assets::IconName,
    databases::tag_name::tag_name,
    t,
    theme::{ActiveTheme as _, ring},
    ui::{FloatingSurface, Hinted as _, HoverFill, HoverFilled as _, Icon, bare_input},
};

const FIELD_HEIGHT: f32 = 28.;
const FIELD_TOP: f32 = 4.;
const FIELD_PADDING: f32 = 10.;
const WIDEST: f32 = 480.;
const TOKEN: &str = "cell-token";
const TOKEN_INPUT_HEIGHT: f32 = 22.;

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
            .hover_fill(HoverFill::new(colors.bg_active, theme.radius.sm))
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
            .role(Role::Button)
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
                    .child(
                        bare_input(&self.input)
                            .aria_label(self.column.display_label())
                            .text_size(theme.scale.text.sm),
                    ),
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
}

impl Render for CellEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = div()
            .id("cell-editor")
            .relative()
            .size_full()
            .on_click(|_, _, cx| cx.stop_propagation());
        if let Some(picker) = self.picker.clone() {
            let panel = FloatingSurface::new().fades_in().child(picker.clone());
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
                .child(below(panel));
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

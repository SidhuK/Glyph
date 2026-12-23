use glyph_core::ai_chat::ContextKind;
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
    relative,
};

use super::{Composer, ComposerEvent, draft, short_name};
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, IconButton},
};

const MENTION_ICON: f32 = 16.;
const SEND_SIZE: f32 = 28.;
const LOCKED_OPACITY: f32 = 0.5;

impl Composer {
    fn start_mention(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = draft::mention_start(&self.input.read(cx).content());
        self.input.update(cx, |input, cx| {
            if let Some((range, added)) = start {
                input.set_selected_range(range, cx);
                input.replace(added, window, cx);
            }
            input.focus(window, cx);
        });
        self.follow_text(window, cx);
    }

    pub(super) fn suggestion(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let path = self.active_note.clone()?;
        if self.attached.contains(ContextKind::File, &path) {
            return None;
        }
        let theme = cx.theme();
        let colors = theme.colors;
        let is_locked = self.is_locked(cx);
        let icon_size = theme.scale.icon.sm;
        let chip = div()
            .id("suggested-note")
            .debug_selector(|| "suggested-note".into())
            .flex()
            .items_center()
            .gap(px(4.))
            .h(px(24.))
            .pl(px(5.))
            .pr(px(6.))
            .rounded(theme.radius.md)
            .border_1()
            .border_dashed()
            .border_color(colors.border_default)
            .text_size(theme.scale.text.xs)
            .line_height(relative(1.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_secondary)
            .when(!is_locked, |chip| {
                chip.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            })
            .child(Icon::new(IconName::File).size(icon_size))
            .child(
                div()
                    .max_w(theme.scale.px(150.))
                    .truncate()
                    .child(short_name(&path)),
            )
            .child(Icon::new(IconName::Add).size(icon_size))
            .hinted(t!("ai.addToContext", name = path))
            .role(gpui::Role::Button)
            .map(|chip| {
                if is_locked {
                    return chip.opacity(LOCKED_OPACITY);
                }
                chip.cursor_pointer()
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .hover(move |style| style.text_color(colors.text_primary))
                    .on_click(cx.listener(move |composer, _, window, cx| {
                        composer.attach_files(std::slice::from_ref(&path), window, cx);
                        composer.focus(window, cx);
                    }))
            });
        let row = div().flex().pt(px(10.)).px(px(10.)).child(chip);
        Some(row.into_any_element())
    }

    fn round_button(
        &self,
        id: &'static str,
        icon: IconName,
        label: SharedString,
        is_enabled: bool,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = cx.theme();
        let colors = theme.colors;
        let (fill, ink) = if is_enabled {
            (colors.interactive_accent, colors.text_inverse)
        } else {
            (colors.bg_active, colors.text_quaternary)
        };
        div()
            .id(id)
            .debug_selector(move || id.into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(SEND_SIZE))
            .rounded_full()
            .bg(fill)
            .text_color(ink)
            .when(is_enabled, |button| {
                let hover = HoverFill::new(colors.interactive_accent_hover, px(SEND_SIZE / 2.));
                button.hover_fill(hover.resting(Some(fill)))
            })
            .child(Icon::new(icon).size(theme.scale.icon.md))
            .hinted(label)
            .role(gpui::Role::Button)
            .when(is_enabled, |button| {
                button.cursor_pointer().tab_index(0).focus_ring(cx)
            })
    }

    pub(super) fn bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_locked = self.is_locked(cx);
        let can_send = self.assistant.read(cx).can_ask() && self.has_text(cx);
        let mention = IconButton::new("mention", IconName::AtIcon)
            .size(px(26.))
            .icon_size(cx.theme().scale.px(MENTION_ICON))
            .disabled(is_locked)
            .hint(t!("ai.composer.mention"))
            .on_click(cx.listener(|composer, _, window, cx| composer.start_mention(window, cx)));
        let send = if is_locked {
            let label = t!("ai.composer.stop");
            self.round_button("stop-reply", IconName::StopIcon, label, true, cx)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::Stopped)))
        } else {
            let label = t!("ai.composer.send");
            self.round_button("send", IconName::ArrowUp02Icon, label, can_send, cx)
                .when(can_send, |button| {
                    button.on_click(cx.listener(|composer, _, window, cx| {
                        composer.ask(window, cx);
                    }))
                })
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .pl(px(5.))
            .pr(px(9.))
            .pb(px(9.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(4.))
                    .child(mention)
                    .child(self.model_menu(cx)),
            )
            .child(send)
    }
}

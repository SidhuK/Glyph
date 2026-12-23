use gpui::{Context, IntoElement, Window, div, prelude::*, px};

use super::QuickAdd;
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{Hint, Icon, Pressable},
};

const CANCEL: f32 = 30.;
const SUBMIT: f32 = 32.;
const SEPARATOR: f32 = 18.;

impl QuickAdd {
    fn render_actions(&self, can_add: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (form, submitted) = (cx.entity(), cx.entity());
        let theme = cx.theme();
        let colors = theme.colors;
        let cancel = Pressable::new("cancel")
            .selector("quick-add-cancel")
            .size(px(CANCEL))
            .justify_center()
            .rounded(theme.radius.md + px(2.))
            .text_color(colors.text_tertiary)
            .hover_fill(colors.bg_hover)
            .hover_ink(colors.text_primary)
            .hint(Hint::from(t!("tasks.quickAdd.cancel")).with_keys(vec!["Esc".into()]))
            .child(Icon::new(IconName::Cancel01Icon).size(theme.scale.icon.sm))
            .on_click(move |_, _, cx| form.update(cx, |form, cx| form.cancel(cx)));
        let submit = Pressable::new("submit")
            .selector("quick-add-submit")
            .disabled(!can_add)
            .size(px(SUBMIT))
            .justify_center()
            .rounded(theme.radius.md + px(3.))
            .bg(colors.interactive_accent)
            .text_color(colors.text_inverse)
            .hover_fill(colors.interactive_accent_hover)
            .hint(Hint::from(t!("tasks.quickAdd.add")).with_keys(vec!["↵".into()]))
            .child(
                Icon::new(IconName::ArrowUp02Icon)
                    .size(theme.scale.icon.md)
                    .color(colors.text_inverse),
            )
            .on_click(move |_, window, cx| {
                submitted.update(cx, |form, cx| form.submit(window, cx));
            });
        div()
            .flex()
            .flex_none()
            .ml_auto()
            .items_center()
            .gap(px(6.))
            .child(cancel)
            .child(submit)
    }

    pub(super) fn render_toolbar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let can_add = self.can_add(cx);
        let chips = self
            .fields
            .update(cx, |fields, cx| fields.render_chips(window, cx));
        let target = self.render_target(cx);
        let actions = self.render_actions(can_add, cx);
        let separator = cx.theme().colors.border_light;
        div()
            .relative()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .mt(px(8.))
            .children(chips)
            .child(
                div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(SEPARATOR))
                    .mx(px(2.))
                    .bg(separator),
            )
            .child(target)
            .child(actions)
    }
}

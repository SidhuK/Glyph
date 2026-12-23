use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, Render,
    Subscription, WeakEntity, Window, div, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};

use crate::{
    assets::IconName,
    editor::{EXAMPLE_ADDRESS, NoteEditor},
    t,
    theme::ActiveTheme as _,
    ui::{FloatingSurface, Hinted as _, HoverFill, HoverFilled as _, Icon, bare_input},
};

const WIDTH: f32 = 300.;

type Dismiss = Box<dyn Fn(&mut Window, &mut App)>;

pub struct LinkForm {
    note: WeakEntity<NoteEditor>,
    input: Entity<InputState>,
    linked: bool,
    dismiss: Dismiss,
    _events: Subscription,
}

impl LinkForm {
    pub fn new(
        note: WeakEntity<NoteEditor>,
        dismiss: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let current = note
            .upgrade()
            .and_then(|note| note.read(cx).active_link(cx));
        let linked = current.is_some();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(EXAMPLE_ADDRESS)
                .default_value(current.unwrap_or_default())
        });
        let events = cx.subscribe_in(&input, window, |form, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => form.apply(window, cx),
            InputEvent::Change => cx.notify(),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        Self {
            note,
            input,
            linked,
            dismiss: Box::new(dismiss),
            _events: events,
        }
    }

    fn can_apply(&self, cx: &App) -> bool {
        self.linked || !self.input.read(cx).value().trim().is_empty()
    }

    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_apply(cx) {
            let address = self.input.read(cx).value();
            self.set(&address, window, cx);
        }
    }

    fn set(&mut self, address: &str, window: &mut Window, cx: &mut Context<Self>) {
        (self.dismiss)(window, cx);
        self.note
            .update(cx, |note, cx| note.set_link(address, window, cx))
            .ok();
    }
}

impl Focusable for LinkForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for LinkForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let enabled = self.can_apply(cx);
        let apply = div()
            .id("apply-link")
            .flex()
            .flex_none()
            .size(px(26.))
            .items_center()
            .justify_center()
            .rounded(theme.radius.md)
            .when(enabled, |button| {
                button.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            })
            .child(Icon::new(IconName::CornerDownLeftIcon).size(theme.scale.icon.sm))
            .map(|button| {
                if !enabled {
                    return button.text_color(colors.text_tertiary).opacity(0.5);
                }
                button
                    .text_color(colors.text_secondary)
                    .hover(|style| style.text_color(colors.text_primary))
                    .on_click(cx.listener(|form, _, window, cx| form.apply(window, cx)))
            })
            .hinted(t!("editor:ribbon.linkApply"));
        FloatingSurface::new()
            .w(px(WIDTH))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(38.))
                    .pl(px(12.))
                    .pr(px(6.))
                    .child(
                        Icon::new(IconName::Link2)
                            .size(theme.scale.icon.sm)
                            .color(colors.text_tertiary),
                    )
                    .child(bare_input(&self.input).text_size(theme.scale.text.sm))
                    .child(apply),
            )
            .when(self.linked, |form| {
                form.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .min_h(px(36.))
                        .px(px(6.))
                        .border_t_1()
                        .border_color(colors.border_default)
                        .child(
                            div()
                                .id("remove-link")
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .h(px(24.))
                                .px(px(8.))
                                .rounded(theme.radius.sm)
                                .text_color(colors.text_secondary)
                                .hover(|style| {
                                    style
                                        .bg(colors.status_danger_bg)
                                        .text_color(colors.status_danger_fg)
                                })
                                .on_click(cx.listener(|form, _, window, cx| {
                                    form.set("", window, cx);
                                }))
                                .child(Icon::new(IconName::Unlink02Icon).size(theme.scale.icon.sm))
                                .child(t!("editor:ribbon.linkRemove")),
                        ),
                )
            })
    }
}

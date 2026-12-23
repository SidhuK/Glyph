use std::time::Duration;

use gpui::{
    Context, Entity, Focusable as _, IntoElement, KeyDownEvent, Render, SharedString, Subscription,
    Task, Window, div, prelude::*, px,
};

use crate::{
    assets::IconName,
    databases::state::Collections,
    t,
    theme::ActiveTheme as _,
    ui::{Icon, IconButton, InputEvent, InputState, bare_input},
};

const SAVE_DELAY: Duration = Duration::from_millis(300);
const WIDTH: f32 = 200.;
const MIN_WIDTH: f32 = 132.;
const YIELDING: f32 = 20.;

pub struct Search {
    collections: Entity<Collections>,
    input: Entity<InputState>,
    shown: (SharedString, SharedString),
    save: Option<Task<()>>,
    _changes: [Subscription; 2],
}

impl Search {
    pub fn new(
        collections: Entity<Collections>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("collections.searchView")));
        let changes = [
            cx.observe_in(&collections, window, |search, _, window, cx| {
                search.follow_view(window, cx);
            }),
            cx.subscribe(&input, |search, _, event, cx| match event {
                InputEvent::Change => search.save_soon(cx),
                _ => cx.notify(),
            }),
        ];
        let mut search = Self {
            collections,
            input,
            shown: Default::default(),
            save: None,
            _changes: changes,
        };
        search.follow_view(window, cx);
        search
    }

    fn follow_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.collections.read(cx).active().cloned() else {
            return;
        };
        let shown = (
            SharedString::from(active.view.id.clone()),
            SharedString::from(active.view.search.clone()),
        );
        if self.shown == shown {
            return;
        }
        let moved = self.shown.0 != shown.0;
        self.shown = shown.clone();
        if moved || self.save.is_none() {
            self.save = None;
            self.input
                .update(cx, |input, cx| input.set_value(shown.1, window, cx));
        }
        cx.notify();
    }

    fn save_soon(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        self.save = Some(cx.spawn(async move |search, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            if let Err(error) = search.update(cx, |search, cx| search.save(cx)) {
                tracing::debug!(%error, "the collection closed before its search was saved");
            }
        }));
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.save = None;
        let typed = self.input.read(cx).value();
        self.shown.1 = typed.clone();
        self.collections.update(cx, |collections, cx| {
            collections.change_view(move |view| view.search = typed.to_string(), cx);
        });
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.save_soon(cx);
    }
}

impl Render for Search {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.input.focus_handle(cx).is_focused(window);
        let empty = self.input.read(cx).value().is_empty();
        let theme = cx.theme();
        let colors = theme.colors;
        let (fill, border, icon) = match focused {
            true => (
                colors.bg_primary,
                colors.border_focus,
                colors.text_secondary,
            ),
            false => (
                colors.search_field_bg,
                gpui::transparent_black(),
                colors.text_tertiary,
            ),
        };
        div()
            .flex()
            .w(px(WIDTH))
            .min_w(px(MIN_WIDTH))
            .flex_shrink(YIELDING)
            .h(px(28.))
            .items_center()
            .gap(px(6.))
            .mr(px(8.))
            .px(px(8.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(border)
            .bg(fill)
            .capture_key_down(cx.listener(|search, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    search.clear(window, cx);
                }
            }))
            .child(
                Icon::new(IconName::SearchIcon)
                    .size(theme.scale.icon.sm)
                    .color(icon),
            )
            .child(bare_input(&self.input).text_size(theme.scale.text.sm))
            .when(!empty, |field| {
                field.child(
                    IconButton::new("clear-collection-search", IconName::Close)
                        .size(px(18.))
                        .icon_size(theme.scale.icon.sm)
                        .color(colors.text_tertiary)
                        .hint(t!("collections.clearSearch"))
                        .on_click(cx.listener(|search, _, window, cx| search.clear(window, cx))),
                )
            })
    }
}

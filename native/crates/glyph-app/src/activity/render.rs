use gpui::{
    AnyElement, Context, FontWeight, IntoElement, Render, SharedString, Window, div,
    linear_color_stop, linear_gradient, list, prelude::*, px,
};

use super::{
    grid::{bottom_room, content_width},
    pane::{ActivityPane, Collection, Item},
};
use crate::{
    commands::Command,
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{Button, ButtonSize, ButtonVariant, followed_focus, measured, show_item},
};

const TOP: f32 = 26.;
const TITLE_GAP: f32 = 26.;
const FADE: f32 = 12.;

impl ActivityPane {
    fn render_title(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let title = match self.collection {
            Collection::Inbox => t!("sidebar.inbox"),
            Collection::Archive => t!("sidebar.archive"),
        };
        div()
            .pt(px(TOP))
            .pb(px(TITLE_GAP))
            .text_size(theme.scale.text.xl)
            .line_height(theme.scale.text.xl * 1.2)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.text_primary)
            .child(title)
    }

    fn render_setup(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let label = match self.collection {
            Collection::Inbox => t!("noteCollections.configureInbox"),
            Collection::Archive => t!("noteCollections.enableArchive"),
        };
        let open = Command::OpenSpaceSettings.action();
        div()
            .flex()
            .flex_col()
            .items_start()
            .mx_auto()
            .w(content_width(
                self.viewport.width,
                window.viewport_size().width,
            ))
            .debug_selector(|| "activity-setup".into())
            .child(self.render_title(cx))
            .child(
                Button::new("set-up-collection", label)
                    .variant(ButtonVariant::Quiet)
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(open.clone()), cx);
                    }),
            )
            .into_any_element()
    }

    fn render_message(&self, text: SharedString, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div().flex().justify_center().child(
            div()
                .mt(px(12.))
                .mx(px(16.))
                .px(px(12.))
                .py(px(10.))
                .rounded(theme.radius.md)
                .border_1()
                .border_color(theme.colors.border_light)
                .text_size(theme.scale.text.sm)
                .text_color(theme.colors.text_secondary)
                .child(text),
        )
    }

    fn render_empty(&self, cx: &Context<Self>) -> AnyElement {
        let notes = self.notes.read(cx);
        if let Some(error) = notes.error() {
            let text = t!("activity.loadError", message = error.clone());
            return self.render_message(text, cx).into_any_element();
        }
        if notes.items().is_none() {
            return div().into_any_element();
        }
        let text = match self.collection {
            Collection::Inbox => t!("noteCollections.inboxEmpty"),
            Collection::Archive => t!("noteCollections.archiveEmpty"),
        };
        self.render_message(text, cx).into_any_element()
    }

    fn render_load_more(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let is_reading = self.notes.read(cx).is_reading_more();
        let label = match is_reading {
            true => t!("activity.loadingOlder"),
            false => t!("activity.loadOlder"),
        };
        div().flex().pt(px(TITLE_GAP)).child(
            Button::new("load-older", label)
                .variant(ButtonVariant::Quiet)
                .size(ButtonSize::Small)
                .disabled(is_reading)
                .on_click(cx.listener(|pane, _, _, cx| pane.read_more(cx))),
        )
    }

    fn render_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.items.get(index).copied() else {
            return div().into_any_element();
        };
        let content = match item {
            Item::Title => self.render_title(cx).into_any_element(),
            Item::Empty => self.render_empty(cx),
            Item::Cards(row) => self.render_cards(row, window, cx),
            Item::More => self.render_load_more(cx).into_any_element(),
            Item::End => div()
                .h(bottom_room(window.viewport_size().width))
                .into_any_element(),
        };
        let within = followed_focus(("activity-item", index), window, cx, move |pane, _, cx| {
            show_item(&pane.list, index);
            cx.notify();
        });
        div()
            .track_focus(&within)
            .flex()
            .w_full()
            .justify_center()
            .child(div().w(self.grid.content).child(content))
            .into_any_element()
    }
}

impl Render for ActivityPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scope = self.scope(cx);
        let body = match scope {
            Some(scope) => {
                self.sync(scope, window, cx);
                self.want_near(cx);
                self.covers.update(cx, |covers, cx| covers.trim(window, cx));
                list(self.list.clone(), cx.processor(Self::render_item))
                    .size_full()
                    .into_any_element()
            }
            None => self.render_setup(window, cx),
        };
        let background = cx.theme().colors.bg_primary;
        let fade = linear_gradient(
            0.,
            linear_color_stop(background, 0.),
            linear_color_stop(fade(background, 0.), 1.),
        );
        div()
            .id("activity")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(background)
            .child(measured(
                self.viewport,
                |pane: &mut Self, size| pane.viewport = size,
                cx,
            ))
            .when(self.viewport.width > px(0.), |pane| pane.child(body))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .h(px(FADE))
                    .bg(fade),
            )
    }
}

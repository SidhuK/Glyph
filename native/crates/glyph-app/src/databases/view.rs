use glyph_core::databases::source::SEARCH_SOURCE_LIMIT;
use gpui::{
    AnyElement, Context, Entity, IntoElement, Pixels, Render, SharedString, Size, Subscription,
    Window, div, prelude::*, px,
};

use super::{
    board::Board,
    chrome::{Title, Toolbar, TopBar, ViewTabs},
    creator::Creator,
    state::Collections,
    table::Table,
};
use crate::{
    shell::ShellContext,
    t,
    theme::{ActiveTheme as _, color::mix},
    ui::measured,
};

const ONE_ROW_TO_BASE: f32 = 37.;

pub struct DatabasesView {
    collections: Entity<Collections>,
    top_bar: Entity<TopBar>,
    title: Entity<Title>,
    tabs: Entity<ViewTabs>,
    toolbar: Entity<Toolbar>,
    table: Entity<Table>,
    board: Entity<Board>,
    creator: Option<Entity<Creator>>,
    bar: Size<Pixels>,
    _changes: Subscription,
}

fn grouped_digits(value: usize) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

impl DatabasesView {
    pub fn new(context: &ShellContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let collections = cx.new(|cx| Collections::new(context, cx));
        let toolbar = cx.new(|cx| Toolbar::new(collections.clone(), window, cx));
        Self {
            top_bar: cx.new(|cx| TopBar::new(collections.clone(), cx)),
            title: cx.new(|cx| Title::new(collections.clone(), cx)),
            tabs: cx.new(|cx| ViewTabs::new(collections.clone(), cx)),
            board: cx.new(|cx| Board::new(collections.clone(), toolbar.clone(), cx)),
            toolbar,
            table: cx.new(|cx| Table::new(collections.clone(), cx)),
            creator: None,
            bar: Size::default(),
            _changes: cx.observe(&collections, |_, _, cx| cx.notify()),
            collections,
        }
    }

    pub fn top_bar(&self) -> &Entity<TopBar> {
        &self.top_bar
    }

    fn render_notice(&self, text: SharedString, is_error: bool, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (colors, error) = (theme.colors, theme.colors.text_error);
        let (ink, border, fill) = match is_error {
            true => (
                error,
                mix(error, 24., colors.border_light),
                mix(error, 5., colors.bg_primary),
            ),
            false => (
                colors.text_secondary,
                colors.border_light,
                colors.bg_primary,
            ),
        };
        div()
            .flex_none()
            .mt(px(12.))
            .mx(px(16.))
            .py(px(10.))
            .px(px(12.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(border)
            .bg(fill)
            .text_size(theme.scale.text.sm)
            .text_color(ink)
            .child(text)
            .into_any_element()
    }

    fn render_creator(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let error = self.collections.read(cx).error().cloned();
        let error = error.map(|error| self.render_notice(error, true, cx));
        let collections = self.collections.clone();
        let creator = self
            .creator
            .get_or_insert_with(|| cx.new(|cx| Creator::new(collections, cx)));
        div()
            .flex()
            .flex_1()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .py(px(40.))
            .px(px(24.))
            .children(error)
            .child(creator.clone())
            .into_any_element()
    }

    fn render_collection(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let collections = self.collections.read(cx);
        let errors = [collections.error(), collections.lane_error()];
        let errors: Vec<_> = errors.into_iter().flatten().cloned().collect();
        let body = collections.active().map(|active| match active.is_board() {
            true => self.board.clone().into_any_element(),
            false => self.table.clone().into_any_element(),
        });
        let truncated = collections.rows().is_truncated().then(|| {
            let limit = grouped_digits(SEARCH_SOURCE_LIMIT);
            t!("collections.sourceTruncated", limit = limit)
        });
        let errors = errors
            .into_iter()
            .map(|error| self.render_notice(error, true, cx));
        let errors: Vec<_> = errors.collect();
        let is_narrow = self.bar.width > px(0.)
            && self.bar.width < cx.theme().scale.text.base * ONE_ROW_TO_BASE;
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_h_0()
            .child(self.title.clone())
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_none()
                    .min_h(px(44.))
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .py(px(6.))
                    .px(px(16.))
                    .when(is_narrow, |bar| bar.flex_col().items_stretch().gap(px(6.)))
                    .child(measured(
                        self.bar,
                        |view: &mut Self, size| view.bar = size,
                        cx,
                    ))
                    .child(self.tabs.clone())
                    .child(self.toolbar.clone()),
            )
            .children(errors)
            .children(truncated.map(|text| self.render_notice(text, false, cx)))
            .children(body)
            .into_any_element()
    }
}

impl Render for DatabasesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.collections
            .update(cx, |collections, cx| collections.refresh_if_stale(cx));
        let collections = self.collections.read(cx);
        let is_ready = collections.is_ready() || collections.error().is_some();
        let shows_creator = collections.active().is_none() || collections.is_creating();
        let content = match (is_ready, shows_creator) {
            (false, _) => None,
            (true, true) => Some(self.render_creator(cx)),
            (true, false) => {
                self.creator = None;
                Some(self.render_collection(cx))
            }
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().colors.bg_primary)
            .children(content)
    }
}

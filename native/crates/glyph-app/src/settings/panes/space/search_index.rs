use glyph_core::api::index_rebuild;
use gpui::{
    AppContext as _, Context, IntoElement, Render, SharedString, Task, Window, div, prelude::*, px,
};

use crate::{
    app::core,
    settings::{
        pane::Pane,
        parts::{Section, SettingsButton},
    },
    t,
    theme::ActiveTheme as _,
};

const STATUS_WIDTH: f32 = 280.;
const PEOPLE: &str = "space-search-index-people-tags";

fn text(key: &str) -> SharedString {
    t!(&format!("settings.general:space.searchIndex.{key}"))
}

pub(super) struct SearchIndex {
    pane: Pane,
    outcome: Option<SharedString>,
    running: Option<Task<()>>,
}

impl SearchIndex {
    pub fn new(pane: Pane) -> Self {
        Self {
            pane,
            outcome: None,
            running: None,
        }
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.outcome = None;
        let (core, window) = (core(cx).clone(), self.pane.window_label());
        let rebuilt = cx.background_spawn(async move { index_rebuild(&core, &window) });
        self.running = Some(cx.spawn(async move |index, cx| {
            let outcome = match rebuilt.await {
                Ok(_) => text("completed"),
                Err(error) => error.into(),
            };
            let shown = index.update(cx, |index, cx| {
                index.running = None;
                index.outcome = Some(outcome);
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed during an index rebuild");
            }
        }));
        cx.notify();
    }
}

impl Render for SearchIndex {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_running = self.running.is_some();
        let has_space = self.pane.context.is_some();
        let resting = if has_space { "ready" } else { "noSpace" };
        let status = self.outcome.clone().unwrap_or_else(|| text(resting));
        let action = if is_running { "rebuilding" } else { "rebuild" };
        let index = cx.entity();
        let rebuild = SettingsButton::new("rebuild-index", text(action), move |_, cx| {
            index.update(cx, |index, cx| index.rebuild(cx));
        });
        let theme = cx.theme();
        let status = div()
            .min_w_0()
            .max_w(px(STATUS_WIDTH))
            .truncate()
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_primary)
            .child(status);
        let is_saving = self.pane.rows.read(cx).saving > 0;
        Section::new(text("sectionTitle"))
            .row(
                self.pane
                    .row("space-search-index-status", text("status"), cx)
                    .help(text("description"))
                    .control(status)
                    .also(rebuild.disabled(is_running || !has_space)),
            )
            .row(
                self.pane
                    .toggle(PEOPLE, text("peopleMentions.label"), cx)
                    .help(text("peopleMentions.description"))
                    .toggle_disabled(is_saving),
            )
    }
}

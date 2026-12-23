use glyph_core::{
    palette::{PaletteResult, PaletteTarget, parse_palette_query},
    quick_search::{QuickSearchTarget, quick_search_open_in_main},
};
use gpui::{
    AppContext as _, Context, Entity, EventEmitter, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};

use super::{PaletteLaunch, sources::TAG_LIMIT, state::Palette, view::HEADER_HEIGHT};
use crate::{
    shell::ShellContext, t, theme::ActiveTheme as _, ui::bare_input, windows::show_main_window,
};

pub(super) const QUICK_LIST_HEIGHT: f32 = 460.;

pub struct PaletteDismissed;

impl EventEmitter<PaletteDismissed> for Palette {}

pub fn quick_search(
    context: ShellContext,
    window: &mut Window,
    cx: &mut gpui::App,
) -> Entity<Palette> {
    cx.new(|cx| {
        let entries = Vec::new();
        let palette = Palette::new(
            Some(context),
            PaletteLaunch::QuickSearch,
            "",
            entries,
            window,
            cx,
        );
        palette.focus_input(window, cx);
        palette
    })
}

fn quick_target(result: &PaletteResult) -> Option<QuickSearchTarget> {
    match &result.target {
        PaletteTarget::Note(path) => Some(QuickSearchTarget::Note { path: path.clone() }),
        PaletteTarget::Database(id) => Some(QuickSearchTarget::Collection { id: id.clone() }),
        _ => None,
    }
}

impl Palette {
    pub(super) fn is_quick(&self) -> bool {
        self.launch == PaletteLaunch::QuickSearch
    }

    pub(super) fn quick_tags(&self, query: &str, cx: &gpui::App) -> Vec<glyph_core::api::TagCount> {
        let wanted = parse_palette_query(query).text.trim().to_lowercase();
        let Some(context) = self.context.as_ref().filter(|_| !wanted.is_empty()) else {
            return Vec::new();
        };
        let tags = context.tags.read(cx).tags().iter();
        tags.filter(|tag| tag.tag.to_lowercase().contains(&wanted))
            .take(TAG_LIMIT)
            .cloned()
            .collect()
    }

    pub(super) fn open_in_main(&mut self, result: &PaletteResult, cx: &mut Context<Self>) {
        let (Some(target), Some(context)) = (quick_target(result), &self.context) else {
            return;
        };
        self.alert = None;
        let is_collection = matches!(target, QuickSearchTarget::Collection { .. });
        let opened = context.run(cx, move |core, _| quick_search_open_in_main(core, target));
        cx.spawn(async move |palette, cx| {
            let opened = opened.await;
            palette
                .update(cx, |palette, cx| match opened {
                    Ok(()) => {
                        if is_collection {
                            show_main_window(cx);
                        }
                        cx.emit(PaletteDismissed);
                    }
                    Err(error) => {
                        tracing::error!(%error, "a quick search result could not be opened");
                        palette.alert = Some(t!("quickSearch.openFailed", message = error));
                        cx.notify();
                    }
                })
                .ok();
        })
        .detach();
    }

    fn quick_alert(&self) -> Option<SharedString> {
        let failed = self.sources.search_failed;
        let failed = failed.then(|| t!("commandPalette.searchFailed"));
        self.alert.clone().or(failed)
    }

    pub(super) fn quick_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let size = theme.scale.text.md;
        let field = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .h(px(42.))
            .px(px(12.))
            .text_size(size)
            .child(bare_input(&self.input).text_size(size));
        let alert = self.quick_alert().map(|alert| {
            div()
                .flex_shrink_1()
                .min_w_0()
                .truncate()
                .text_size(theme.scale.text.base)
                .child(alert)
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(HEADER_HEIGHT))
            .pl(px(6.))
            .pr(px(10.))
            .border_b_1()
            .border_color(theme.colors.border_light)
            .child(field)
            .children(alert)
    }
}

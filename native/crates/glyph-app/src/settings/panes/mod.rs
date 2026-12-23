mod about;
mod ai;
mod appearance;
mod attachments;
mod developer;
mod editor;
mod experimental;
mod folio;
mod general;
mod git;
mod heading_palette;
mod shortcuts;
mod sidebar;
mod space;
mod typography;

use glyph_core::settings::SettingsTab;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, Render, Window, div,
    prelude::*, px,
};

use super::{pane::Pane, parts::error_notice};

type PaneContent = fn(&Pane, &mut Window, &mut App) -> Vec<AnyElement>;

struct SimplePane {
    pane: Pane,
    content: PaneContent,
}

impl Render for SimplePane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = (self.content)(&self.pane, window, cx);
        frame(&self.pane, content, cx)
    }
}

fn frame(pane: &Pane, content: Vec<AnyElement>, cx: &App) -> gpui::Div {
    let error = pane.rows.read(cx).error.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .children(error.map(|error| error_notice(error, cx)))
        .children(content)
}

pub(super) fn open(tab: SettingsTab, pane: Pane, window: &mut Window, cx: &mut App) -> AnyView {
    let simple = |content: PaneContent, cx: &mut App| -> AnyView {
        cx.new(|_| SimplePane {
            pane: pane.clone(),
            content,
        })
        .into()
    };
    match tab {
        SettingsTab::About => cx.new(|cx| about::AboutPane::new(pane, cx)).into(),
        SettingsTab::General => cx
            .new(|cx| general::GeneralPane::new(pane, window, cx))
            .into(),
        SettingsTab::Appearance => cx
            .new(|cx| appearance::AppearancePane::new(pane, cx))
            .into(),
        SettingsTab::Editor => simple(editor::content, cx),
        SettingsTab::Folio => simple(folio::content, cx),
        SettingsTab::Experimental => simple(experimental::content, cx),
        SettingsTab::Developer => cx.new(|_| developer::Developer::new(pane)).into(),
        SettingsTab::Sidebar => cx.new(|_| sidebar::SidebarPane::new(pane)).into(),
        SettingsTab::Shortcuts => cx
            .new(|cx| shortcuts::ShortcutsPane::new(pane, window, cx))
            .into(),
        SettingsTab::Space => cx.new(|cx| space::SpacePane::new(pane, window, cx)).into(),
        SettingsTab::Attachments => cx
            .new(|cx| attachments::AttachmentsPane::new(pane, window, cx))
            .into(),
        SettingsTab::Git => cx.new(|cx| git::GitPane::new(pane, window, cx)).into(),
        SettingsTab::Ai => cx.new(|cx| ai::AiPane::new(pane, window, cx)).into(),
        SettingsTab::Typography => cx
            .new(|cx| typography::Typography::new(pane, window, cx))
            .into(),
    }
}

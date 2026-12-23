mod assistant;
mod beam;
mod brief;
mod commands;
mod composer;
mod logo;
mod orb;
mod profiles;
mod selection;
#[cfg(test)]
mod tests;
mod view;

use gpui::{App, AppContext as _};

use self::view::{AssistantView, Place};
pub use self::{
    brief::brief,
    logo::{logo_file, provider_logo},
    profiles::{Profiles, has_effort, read_profiles, with_model},
};
use crate::{
    assets::IconName,
    commands::Command,
    shell::{Panel, PanelId, Section, ShellSettings, register_panel, register_section},
    t,
};

pub fn init(cx: &mut App) {
    let panel = Panel {
        id: PanelId::Assistant,
        icon: IconName::AiBrain04Icon,
        label: || t!("editor:toolbar.aiPanel"),
        command: Some(Command::ToggleAi),
        shown_at: |_, cx| ShellSettings::get(cx).ai_enabled,
        button_at: commands::has_note,
    };
    register_panel(panel, cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| AssistantView::new(context, Place::Sidebar, window, cx))
    });
    register_section(Section::Agent, cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| AssistantView::new(context, Place::Page, window, cx))
    });
    commands::init(cx);
}

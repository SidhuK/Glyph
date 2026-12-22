use glyph_core::workspace::{TabContent, WorkspaceTab};
use gpui::{Anchor, App, Context, IntoElement, SharedString, div, prelude::*, px};

use super::{PaneArea, PaneSnapshot, strip::TAB_HEIGHT, tab::tab_label};
use crate::{
    assets::IconName,
    files::file_glyph,
    shell::{Section, ShellContext},
    t,
    theme::ActiveTheme as _,
    ui::{DropdownMenu, Glyph, IconButton, Menu, MenuItem, appearance_glyph},
};

fn full_label(content: &TabContent) -> SharedString {
    let TabContent::File(path) = content else {
        return tab_label(content);
    };
    match path.rsplit_once('.') {
        Some((stem, extension))
            if !extension.contains('/') && !stem.is_empty() && !stem.ends_with('/') =>
        {
            stem.to_owned().into()
        }
        _ => path.clone().into(),
    }
}

fn tab_icon(content: &TabContent, context: &ShellContext, cx: &App) -> Glyph {
    match content {
        TabContent::Blank => IconName::PlusSignSquareIcon.into(),
        TabContent::Special(id) => Section::from_tab_id(id)
            .map_or(IconName::PlusSignSquareIcon, Section::icon)
            .into(),
        TabContent::File(path) => {
            let picked = context.files.read(cx).appearance(path);
            picked
                .and_then(|look| appearance_glyph(look.icon.as_deref()?))
                .unwrap_or_else(|| file_glyph(path, cx.theme()).0.into())
        }
    }
}

impl PaneArea {
    pub(super) fn render_tab_menu(
        &self,
        pane: &PaneSnapshot,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let context = self.context.clone();
        let tabs: Vec<WorkspaceTab> = pane.tabs.clone();
        let active = pane.active;
        let item = move |tab: &WorkspaceTab, cx: &App| {
            let (navigation, id) = (context.navigation.clone(), tab.id);
            let is_active = Some(id) == active;
            MenuItem::new(full_label(&tab.content), move |_, cx| {
                if !is_active {
                    navigation.update(cx, |navigation, cx| {
                        navigation.change(cx, |tabs| tabs.activate(id));
                    });
                }
            })
            .icon(tab_icon(&tab.content, &context, cx))
            .checked(is_active)
        };
        let theme = cx.theme();
        let trigger = IconButton::new("show-tabs", IconName::ArrowDown01Icon)
            .size(px(TAB_HEIGHT))
            .icon_size(px(14.))
            .color(theme.colors.text_secondary)
            .hint(t!("tabs.showAllTabs"));
        div().flex_none().child(
            DropdownMenu::new("all-tabs", trigger, move |_, cx| {
                Menu::new().items(tabs.iter().map(|tab| item(tab, cx)))
            })
            .anchor(Anchor::TopRight),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_names_files_by_their_whole_path() {
        let label = |path: &str| full_label(&TabContent::File(path.into())).to_string();
        assert_eq!(label("Work/Plan.v2.md"), "Work/Plan.v2");
        assert_eq!(label("Work/.hidden"), "Work/.hidden");
        assert_eq!(label("a.b/readme"), "a.b/readme");
    }
}

use glyph_core::{palette::parse_palette_query, rel_path::display_name_from_path};
use gpui::{
    Context, FontWeight, IntoElement, MouseButton, Role, SharedString, div, prelude::*, px,
};

use super::{state::Palette, text::scope_label, view::HEADER_HEIGHT};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{FocusRing as _, Icon, IconButton, Named as _, bare_input},
};

impl Palette {
    fn token(&self, label: SharedString, cx: &Context<Self>) -> gpui::Div {
        let theme = cx.theme();
        let accent = theme.colors.accent_color;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .h(px(22.))
            .mr(px(8.))
            .pl(px(7.))
            .rounded(theme.radius.sm)
            .bg(fade(accent, 13.))
            .text_color(accent)
            .text_size(theme.scale.text.xs)
            .font_weight(FontWeight::MEDIUM)
            .child(div().truncate().child(label))
    }

    fn scope_token(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if let Some(source) = self.moves() {
            let title = display_name_from_path(source);
            let label = t!("commandPalette.moveToken", title = title);
            let token = self
                .token(label, cx)
                .flex_shrink_1()
                .max_w(gpui::relative(0.6));
            return Some(token.pr(px(7.)));
        }
        let scope = parse_palette_query(&self.query(cx)).scope;
        let label = scope_label(scope)?;
        let theme = cx.theme();
        let icon = Icon::new(IconName::Cancel01Icon).size(theme.scale.icon.xs);
        let remove = div()
            .id("remove-scope")
            .named(Role::Button, t!("commandPalette.removeScope"))
            .tab_index(0)
            .inner_focus_ring(cx)
            .size(px(18.))
            .flex()
            .items_center()
            .justify_center()
            .opacity(0.7)
            .hover(|button| button.opacity(1.))
            .child(icon)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(|palette, _, window, cx| palette.remove_scope(window, cx)));
        Some(self.token(label, cx).pr(px(2.)).child(remove))
    }

    fn save_button(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.can_save_search(cx) {
            return None;
        }
        let is_saved = self.is_search_saved(cx);
        let theme = cx.theme();
        let (icon, color, hint) = if is_saved {
            (
                IconName::BookmarkFilledIcon,
                theme.colors.text_primary,
                t!("commandPalette.searchSaved"),
            )
        } else {
            (
                IconName::Bookmark01Icon,
                theme.colors.text_secondary,
                t!("commandPalette.saveSearch"),
            )
        };
        let is_busy = self.sources.databases.is_none() || self.sources.is_saving_search;
        Some(
            IconButton::new("save-search", Icon::new(icon).color(color))
                .size(px(28.))
                .icon_size(theme.scale.icon.md)
                .disabled(is_busy || is_saved)
                .hint(hint)
                .on_click(cx.listener(|palette, _, window, cx| palette.save_search(window, cx))),
        )
    }

    pub(super) fn search_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let failure = if self.sources.move_failed {
            Some(t!("commandPalette.moveFoldersFailed"))
        } else {
            let failed = self.sources.search_failed;
            failed.then(|| t!("commandPalette.searchFailed"))
        };
        let token = self.scope_token(cx).map(IntoElement::into_any_element);
        let save = self.save_button(cx).map(IntoElement::into_any_element);
        let theme = cx.theme();
        let muted = theme.colors.text_tertiary;
        let field = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .h(px(42.))
            .px(px(12.))
            .child(
                div().flex_none().mr(px(10.)).child(
                    Icon::new(IconName::Search01Icon)
                        .size(theme.scale.icon.md)
                        .color(muted),
                ),
            )
            .children(token)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(theme.scale.text.md)
                    .child(bare_input(&self.input).text_size(theme.scale.text.md)),
            );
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
            .children(failure.map(|failure| {
                div()
                    .flex_none()
                    .mr(px(8.))
                    .text_size(theme.scale.text.xs)
                    .text_color(muted)
                    .child(failure)
            }))
            .children(save)
    }
}

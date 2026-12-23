use gpui::{
    App, FontWeight, IntoElement, Pixels, RenderOnce, SharedString, Window, div, prelude::*, px,
    relative, rems,
};

use crate::{
    assets::IconName,
    settings::parts::{hovered_ring, selected_ring},
    t,
    theme::{ActiveTheme as _, Colors, ThemeDefinition, ring},
    ui::{DropdownMenu, FocusRing as _, IconButton, Menu, MenuItem, Named as _, RevealsFocus as _},
};

type Handler = std::rc::Rc<dyn Fn(&mut Window, &mut App)>;

fn swatch(colors: &Colors, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let dots = [
        colors.text_primary,
        colors.palette_red,
        colors.palette_orange,
        colors.palette_yellow,
        colors.palette_green,
        colors.palette_cyan,
        colors.palette_blue,
        colors.palette_purple,
        colors.palette_gray,
    ];
    let surface = colors.bg_primary;
    div()
        .flex()
        .flex_col()
        .justify_center()
        .gap(rems(0.6875))
        .h(rems(5.125))
        .px(rems(0.75))
        .overflow_hidden()
        .rounded(theme.radius.md)
        .border_1()
        .border_color(colors.border_default)
        .bg(surface)
        .child(
            div()
                .flex()
                .items_center()
                .gap(rems(0.375))
                .child(
                    div()
                        .text_size(rems(1.25))
                        .line_height(relative(1.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text_primary)
                        .child("Aa"),
                )
                .child(
                    div()
                        .ml_auto()
                        .px(rems(0.3125))
                        .py(rems(0.25))
                        .rounded(theme.radius.sm)
                        .bg(colors.bg_secondary)
                        .text_color(colors.link_color)
                        .font_family(theme.settings.mono_font.clone())
                        .text_size(rems(0.6875))
                        .line_height(relative(1.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .whitespace_nowrap()
                        .child("[[ ]]"),
                )
                .child(
                    div()
                        .flex_none()
                        .w(rems(0.5))
                        .h(rems(1.25))
                        .rounded_full()
                        .bg(colors.interactive_accent),
                ),
        )
        .child(
            div()
                .flex()
                .children(dots.into_iter().enumerate().map(|(index, color)| {
                    div()
                        .flex_none()
                        .size(rems(0.75))
                        .when(index > 0, |dot| dot.ml(px(-3.)))
                        .rounded_full()
                        .bg(color)
                        .shadow(vec![ring(1.5, surface)])
                })),
        )
}

#[derive(IntoElement)]
pub(super) struct ThemeCard {
    theme: ThemeDefinition,
    width: Pixels,
    is_selected: bool,
    on_pick: Handler,
    on_remove: Option<Handler>,
}

impl ThemeCard {
    pub fn new(
        theme: ThemeDefinition,
        width: Pixels,
        is_selected: bool,
        on_pick: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            theme,
            width,
            is_selected,
            on_pick: std::rc::Rc::new(on_pick),
            on_remove: None,
        }
    }

    pub fn on_remove(mut self, on_remove: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(std::rc::Rc::new(on_remove));
        self
    }
}

fn card_menu(name: SharedString, on_remove: Handler, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let trigger = IconButton::new("theme-options", IconName::MoreHorizontalIcon)
        .size(px(22.))
        .round()
        .icon_size(theme.scale.icon.sm)
        .hint(t!(
            "settings.appearance:themeCards.optionsAriaLabel",
            name = name
        ));
    let menu = DropdownMenu::new("theme-menu", trigger, move |_, _| {
        let on_remove = on_remove.clone();
        Menu::new().item(
            MenuItem::new(
                t!("settings.appearance:themeCards.remove"),
                move |window, cx| {
                    on_remove(window, cx);
                },
            )
            .icon(IconName::Delete02Icon)
            .destructive(),
        )
    });
    div()
        .rounded_full()
        .bg(theme.colors.bg_primary)
        .shadow(vec![ring(0.5, theme.colors.border_default)])
        .child(menu)
}

impl RenderOnce for ThemeCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let card = div().reveals_focus(self.theme.id.clone(), window, cx);
        let (selected, hovered) = (selected_ring(cx), hovered_ring(cx));
        let name = self.theme.label.clone();
        let group = SharedString::from(format!("theme-{}", self.theme.id));
        let is_selected = self.is_selected;
        let on_pick = self.on_pick;
        let menu = self.on_remove.map(|on_remove| {
            div()
                .absolute()
                .top(px(6.))
                .right(px(6.))
                .opacity(0.)
                .group_hover(group.clone(), |style| style.opacity(1.))
                .child(card_menu(name.clone(), on_remove, cx))
        });
        let theme = cx.theme();
        let colors = theme.colors;
        card.id(self.theme.id.clone())
            .group(group.clone())
            .flex()
            .flex_col()
            .flex_none()
            .w(self.width)
            .gap(px(7.))
            .items_center()
            .child(
                div()
                    .id("theme-swatch")
                    .named_choice(name, is_selected)
                    .w_full()
                    .rounded(theme.radius.md)
                    .tab_index(0)
                    .focus_ring(cx)
                    .map(|frame| {
                        if is_selected {
                            return frame.shadow(selected);
                        }
                        frame.group_hover(group, move |style| style.shadow(hovered))
                    })
                    .child(swatch(&self.theme.colors, cx)),
            )
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_size(theme.scale.text.sm)
                    .line_height(relative(1.3))
                    .map(|label| {
                        if is_selected {
                            label
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(colors.text_primary)
                        } else {
                            label.text_color(colors.text_secondary)
                        }
                    })
                    .child(self.theme.label),
            )
            .children(menu)
            .on_click(move |_, window, cx| {
                if !is_selected {
                    on_pick(window, cx);
                }
            })
    }
}

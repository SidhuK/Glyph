use gpui::{
    BoxShadow, ClipboardItem, Context, FontWeight, Hsla, IntoElement, Role, SharedString, Stateful,
    Window, div, img, point, prelude::*, px, relative,
};

use super::{AboutPane, developer_card::developer_card};
use crate::{
    app::core,
    assets::IconName,
    commands::{Command, RunCommand},
    t,
    theme::{
        ActiveTheme as _, Theme,
        color::{fade, hex, mix},
    },
    ui::{
        FocusRing as _, Hint, Hinted as _, HoverFill, HoverFilled as _, Icon, Named as _,
        RevealsFocus as _, Toast,
    },
};

const BRAND: u32 = 0x3d6df2;
const NAME: f32 = 34.;
const LOGO: f32 = 96.;
const GLOW_WIDTH: f32 = 80.;
pub(super) const DEVELOPER: &str = "Karat Sidhu";
const DISCORD: &str = "Discord";

fn glow(brand: Hsla) -> impl IntoElement {
    let halo = |alpha, blur, spread| BoxShadow {
        color: fade(brand, alpha),
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    };
    div()
        .absolute()
        .top(px(80.))
        .left(relative(0.5))
        .ml(px(-GLOW_WIDTH / 2.))
        .w(px(GLOW_WIDTH))
        .h(px(20.))
        .rounded_full()
        .shadow(vec![halo(11., 70., 70.), halo(13., 60., 30.)])
}

fn logo(brand: Hsla) -> impl IntoElement {
    let shadow = BoxShadow {
        color: fade(brand, 30.),
        offset: point(px(0.), px(8.)),
        blur_radius: px(22.),
        spread_radius: px(0.),
        inset: false,
    };
    div()
        .relative()
        .size(px(LOGO))
        .mb(px(18.))
        .child(
            div()
                .absolute()
                .inset(px(10.))
                .rounded(px(18.))
                .shadow(vec![shadow]),
        )
        .child(img("images/glyph-app-icon.png").size_full())
}

fn dev_badge(brand: Hsla, theme: &Theme) -> impl IntoElement + use<> {
    div()
        .px(px(7.))
        .py(px(2.))
        .border_1()
        .border_color(fade(brand, 55.))
        .rounded(theme.radius.sm)
        .bg(fade(brand, 16.))
        .text_color(mix(brand, 70., theme.colors.text_primary))
        .font_family(theme.fonts.mono.clone())
        .text_size(theme.scale.text.xs)
        .line_height(relative(1.4))
        .font_weight(FontWeight::SEMIBOLD)
        .child(t!("settings.general:about.devBadge"))
}

fn version_chip(version: SharedString, theme: &Theme) -> Stateful<gpui::Div> {
    let colors = theme.colors;
    div()
        .id("about-version")
        .flex()
        .h(px(26.))
        .mt(px(12.))
        .pl(px(10.))
        .pr(px(8.))
        .items_center()
        .gap(px(8.))
        .border_1()
        .border_color(colors.border_light)
        .rounded(theme.radius.md)
        .bg(fade(colors.text_primary, 4.))
        .text_color(colors.text_secondary)
        .font_family(theme.fonts.mono.clone())
        .text_size(theme.scale.text.xs)
        .hover(move |style| {
            style
                .bg(fade(colors.text_primary, 8.))
                .text_color(colors.text_primary)
        })
        .tab_index(0)
        .child(version)
        .child(
            Icon::new(IconName::Copy01Icon)
                .size(theme.scale.icon.sm)
                .color(colors.text_tertiary),
        )
}

fn footer_button(id: &'static str, theme: &Theme) -> Stateful<gpui::Div> {
    let colors = theme.colors;
    div()
        .id(id)
        .flex()
        .h(px(28.))
        .px(px(8.))
        .items_center()
        .gap(px(6.))
        .rounded(theme.radius.md)
        .text_size(theme.scale.text.sm)
        .font_weight(FontWeight::MEDIUM)
        .text_color(colors.text_secondary)
        .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
        .hover(move |style| style.text_color(colors.text_primary))
        .tab_index(0)
}

impl AboutPane {
    fn links(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let icon = |name| {
            Icon::new(name)
                .size(theme.scale.icon.md)
                .color(theme.colors.text_secondary)
        };
        let link = |id, label: SharedString, command: Command| {
            footer_button(id, theme)
                .inner_focus_ring(cx)
                .named_link(label.clone())
                .child(label)
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(RunCommand(command)), cx);
                })
        };
        let named = |id, name, label: SharedString, command: Command| {
            footer_button(id, theme)
                .inner_focus_ring(cx)
                .named_link(label.clone())
                .child(icon(name))
                .child(label)
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(RunCommand(command)), cx);
                })
        };
        let quiet = theme.colors.text_tertiary;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(2.))
            .child(named(
                "about-website",
                IconName::GlobeIcon,
                t!("settings.general:about.links.website"),
                Command::OpenGlyphWebsite,
            ))
            .child(named(
                "about-discord",
                IconName::DiscordIcon,
                DISCORD.into(),
                Command::OpenGlyphDiscord,
            ))
            .child(
                div()
                    .w(px(1.))
                    .h(px(16.))
                    .mx(px(6.))
                    .bg(theme.colors.border_default),
            )
            .child(
                link(
                    "about-terms",
                    t!("settings.general:about.links.terms"),
                    Command::OpenGlyphTerms,
                )
                .text_color(quiet),
            )
            .child(
                link(
                    "about-privacy",
                    t!("settings.general:about.links.privacy"),
                    Command::OpenGlyphPrivacy,
                )
                .text_color(quiet),
            )
    }

    fn credit(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let made_by = t!("settings.general:about.developer.madeBy");
        footer_button("about-credit", theme)
            .gap(px(4.))
            .ml(px(-8.))
            .text_color(colors.text_tertiary)
            .when(self.shows_developer, |credit| credit.bg(colors.bg_hover))
            .inner_focus_ring(cx)
            .named_button(format!("{made_by} {DEVELOPER}"))
            .aria_expanded(self.shows_developer)
            .child(made_by)
            .child(div().text_color(colors.text_primary).child(DEVELOPER))
            .on_click(cx.listener(|about, _, _, cx| {
                about.shows_developer = !about.shows_developer;
                cx.notify();
            }))
    }

    pub(super) fn hero(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let body = div().reveals_focus("about-top", window, cx);
        let footer = div().reveals_focus("about-links", window, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let brand = hex(BRAND);
        let info = core(cx).info();
        let version = SharedString::from(info.version.clone());
        let copied = version.clone();
        let is_dev = cfg!(debug_assertions);
        let place = self.pane.place(
            &[
                "about-app",
                "about-website",
                "about-discord",
                "about-terms",
                "about-privacy",
            ],
            cx,
        );
        let body = body
            .flex()
            .flex_col()
            .items_center()
            .px(px(24.))
            .pt(px(36.))
            .pb(px(40.))
            .child(glow(brand))
            .child(logo(brand))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_size(px(NAME))
                    .line_height(relative(1.1))
                    .font_weight(FontWeight::BOLD)
                    .child(info.name.clone())
                    .children(is_dev.then(|| dev_badge(brand, theme))),
            )
            .child(
                version_chip(version, theme)
                    .inner_focus_ring(cx)
                    .hinted(Hint::new(t!("settings.general:about.copyVersion")))
                    .role(Role::Button)
                    .on_click(move |_, window, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copied.to_string()));
                        Toast::success(t!("settings.general:about.versionCopied")).show(window, cx);
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .mt(px(20.))
                    .text_size(theme.scale.text.md)
                    .line_height(theme.scale.leading(theme.scale.text.md, 1.45))
                    .text_color(colors.text_secondary)
                    .child(t!("settings.general:about.tagline.first"))
                    .child(t!("settings.general:about.tagline.second")),
            );
        let footer = footer
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(px(16.))
            .gap_y(px(8.))
            .pl(px(16.))
            .pr(px(12.))
            .py(px(10.))
            .border_t_1()
            .border_color(colors.border_light)
            .rounded_b(theme.radius.xl - px(1.))
            .bg(mix(colors.text_primary, 2.5, colors.bg_secondary))
            .child(self.credit(cx))
            .child(self.links(cx));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .relative()
                    .overflow_hidden()
                    .border_1()
                    .border_color(colors.border_light)
                    .rounded(theme.radius.xl)
                    .bg(colors.bg_secondary)
                    .child(place.marker())
                    .child(body)
                    .child(footer)
                    .children(place.outline(cx)),
            )
            .children(self.shows_developer.then(|| developer_card(cx)))
    }
}

use glyph_core::{
    rel_path::display_name_from_path,
    workspace::{TabContent, WorkspaceTab},
};
use gpui::{
    Animation, AnimationExt as _, App, Context, FontWeight, IntoElement, Pixels, Render,
    RenderOnce, Role, SharedString, Window, div, prelude::*, px, relative,
};

use super::{
    drops::DraggedTab,
    strip::{LEAVE, TAB_GAP, TAB_HEIGHT},
};
use crate::{
    assets::IconName,
    shell::{Section, ShellContext},
    t,
    theme::{
        ActiveTheme as _,
        color::fade,
        motion::{BASE, Curve, SPRING_SMOOTH},
        ring,
    },
    ui::{FocusRing as _, Hinted as _, Icon, Named as _, animate},
};

const FULL_LABEL: usize = 20;
const CUT_LABEL: usize = 17;
const FADE_END: f32 = 1. / 3.;
const BUTTON: f32 = 18.;
const PLACEHOLDER: f32 = 0.34;

pub(super) fn tab_label(content: &TabContent) -> SharedString {
    match content {
        TabContent::Blank => t!("tabs.newTab"),
        TabContent::Special(id) => {
            Section::from_tab_id(id).map_or_else(|| t!("tabs.untitled"), Section::title)
        }
        TabContent::File(path) => compact(display_name_from_path(path).trim()).into(),
    }
}

fn compact(text: &str) -> String {
    if text.chars().count() <= FULL_LABEL {
        return text.to_owned();
    }
    let start: String = text.chars().take(CUT_LABEL).collect();
    format!("{start}...")
}

#[derive(IntoElement)]
pub(super) struct Tab {
    pub tab: WorkspaceTab,
    pub width: Pixels,
    pub is_active: bool,
    pub is_entering: bool,
    pub is_leaving: bool,
    pub is_dragged: bool,
    pub context: ShellContext,
}

struct TabGhost {
    label: SharedString,
    width: Pixels,
}

impl Render for TabGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let accent = theme.colors.interactive_accent;
        let mut shadow = theme.floating_shadow();
        shadow.push(ring(1., fade(accent, 28.)));
        div()
            .flex()
            .w(self.width)
            .h(px(TAB_HEIGHT))
            .items_center()
            .pl(px(26.))
            .pr(px(10.))
            .rounded(theme.radius.xl2)
            .border_1()
            .border_color(fade(accent, 72.))
            .bg(theme.colors.bg_primary)
            .shadow(shadow)
            .font_family(theme.fonts.ui.clone())
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.colors.text_primary)
            .child(div().truncate().child(self.label.clone()))
    }
}

impl Tab {
    fn side_button(&self, label: &SharedString, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let (navigation, id) = (self.context.navigation.clone(), self.tab.id);
        let button = div()
            .id("tab-action")
            .absolute()
            .left(px(6.))
            .top(px((TAB_HEIGHT - BUTTON) / 2.))
            .flex()
            .size(px(BUTTON))
            .items_center()
            .justify_center()
            .rounded_full()
            .role(Role::Button)
            .tab_index(0)
            .revealing_focus_ring(cx);
        if self.tab.is_pinned {
            return button
                .group("unpin")
                .opacity(0.82)
                .text_color(colors.text_secondary)
                .hover(move |style| style.opacity(1.).text_color(colors.text_primary))
                .child(
                    div()
                        .group_hover("unpin", |style| style.invisible())
                        .child(Icon::new(IconName::PinIcon).size(px(14.))),
                )
                .child(
                    div()
                        .absolute()
                        .invisible()
                        .group_hover("unpin", |style| style.visible())
                        .child(Icon::new(IconName::PinOffIcon).size(px(14.))),
                )
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    navigation.update(cx, |navigation, cx| {
                        navigation.change(cx, |tabs| tabs.toggle_pinned(id));
                    });
                })
                .hinted(t!("tabs.unpinNamed", label = label));
        }
        button
            .opacity(0.)
            .group_hover("tab", |style| style.opacity(1.))
            .child(
                div()
                    .flex()
                    .size(px(10.))
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(colors.text_primary)
                    .child(
                        Icon::new(IconName::Cancel01Icon)
                            .size(px(6.))
                            .color(colors.bg_primary),
                    ),
            )
            .on_click({
                let context = self.context.clone();
                move |_, window, cx| {
                    cx.stop_propagation();
                    context.close_tab(id, window, cx);
                }
            })
            .hinted(t!("tabs.closeNamed", label = label))
    }
}

impl RenderOnce for Tab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = tab_label(&self.tab.content);
        let title = match &self.tab.content {
            TabContent::File(path) => SharedString::from(path.clone()),
            TabContent::Blank | TabContent::Special(_) => label.clone(),
        };
        let id = self.tab.id;
        let key = SharedString::from(format!("{id:?}"));
        let lit = animate(
            SharedString::from(format!("tab-lit-{id:?}")),
            if self.is_active { 1. } else { 0. },
            (crate::theme::motion::PANE_SLIDE, Curve::OutQuint),
            window,
            cx,
        );
        let button = self.side_button(&label, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let text = div()
            .min_w_0()
            .truncate()
            .line_height(relative(1.2))
            .child(label.clone());
        let text = match &self.tab.renamed_from {
            Some(from) => text
                .with_animation(
                    SharedString::from(format!("renamed-{from}-{label}")),
                    Animation::new(BASE),
                    |text, progress| text.opacity(progress),
                )
                .into_any_element(),
            None => text.into_any_element(),
        };
        let dragged = DraggedTab {
            id,
            pane: self.tab.pane_id.clone().into(),
            label: label.clone(),
        };
        let (width, context, content) = (self.width, self.context.clone(), self.tab.content);
        let pill = div()
            .id("tab")
            .debug_selector(|| format!("tab:{label}"))
            .relative()
            .flex()
            .size_full()
            .items_center()
            .pl(px(26.))
            .pr(px(10.))
            .rounded(theme.radius.xl2)
            .border_1()
            .border_color(fade(colors.border_light, 60. * lit))
            .bg(fade(colors.bg_primary, 100. * lit))
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::MEDIUM)
            .text_color(if self.is_active {
                colors.text_primary
            } else {
                colors.text_tertiary
            })
            .hover(move |style| style.text_color(colors.text_primary))
            .cursor_pointer()
            .named(Role::Tab, label.clone())
            .aria_selected(self.is_active)
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(text)
            .on_drag(dragged, move |tab, _, _, cx| {
                let label = tab.label.clone();
                cx.new(|_| TabGhost { label, width })
            })
            .on_click(move |event, _, cx| {
                if event.click_count() == 2 {
                    if let TabContent::File(path) = &content {
                        context.rename_in_tree(path, cx);
                    }
                    return;
                }
                context.navigation.update(cx, |navigation, cx| {
                    navigation.change(cx, |tabs| tabs.activate(id))
                });
            })
            .hinted(title);
        let wrap = div()
            .id(key.clone())
            .group("tab")
            .relative()
            .flex_none()
            .w(width)
            .h(px(TAB_HEIGHT))
            .when(self.is_dragged, |tab| tab.opacity(PLACEHOLDER))
            .child(pill)
            .child(button);
        if self.is_leaving {
            return wrap
                .overflow_hidden()
                .with_animation(
                    (gpui::ElementId::from(key), "leaving"),
                    Animation::new(LEAVE),
                    move |tab, progress| {
                        let faded = (progress / FADE_END).min(1.);
                        let gone = Curve::OutQuint
                            .sample(((progress - FADE_END) / (1. - FADE_END)).max(0.));
                        tab.opacity(1. - faded)
                            .w(width * (1. - gone))
                            .mr(px(-TAB_GAP * gone))
                    },
                )
                .into_any_element();
        }
        if self.is_entering {
            return wrap
                .overflow_hidden()
                .with_animation(
                    (gpui::ElementId::from(key), "entering"),
                    Animation::new(SPRING_SMOOTH),
                    move |tab, progress| {
                        let grown = Curve::SpringSmooth.sample(progress);
                        tab.w(width * grown)
                            .mr(px(-TAB_GAP * (1. - grown)))
                            .opacity((progress * 2.).min(1.))
                    },
                )
                .into_any_element();
        }
        wrap.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_are_cut_like_before() {
        assert_eq!(compact("Exactly twenty chars"), "Exactly twenty chars");
        assert_eq!(compact("A name with 21 chars."), "A name with 21 ch...");
    }
}

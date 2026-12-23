mod phase;
mod side_button;

use glyph_core::{
    rel_path::display_name_from_path,
    workspace::{TabContent, WorkspaceTab},
};
use gpui::{
    App, Context, ElementId, FontWeight, IntoElement, Pixels, Render, RenderOnce, Role,
    SharedString, Window, div, prelude::*, px, relative,
};

use super::{
    drops::DraggedTab,
    strip::{TAB_GAP, TAB_HEIGHT},
};
use crate::{
    shell::{Section, ShellContext},
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
        motion::{Curve, SPRING_SMOOTH, TAB_LIT},
        ring,
    },
    ui::{
        FocusRing as _, GlideArea, Hinted as _, Homes as _, MorphText, Named as _, animate, carry,
        glide, hovering,
    },
};
pub(super) use phase::{ENTER, LEAVE, PLAIN_LEAVE, Phase};

const FULL_LABEL: usize = 20;
const CUT_LABEL: usize = 17;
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
    pub is_dragged: bool,
    pub phase: Phase,
    pub glides: bool,
    pub area: GlideArea,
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

impl RenderOnce for Tab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = tab_label(&self.tab.content);
        let title = match &self.tab.content {
            TabContent::File(path) => SharedString::from(path.clone()),
            TabContent::Blank | TabContent::Special(_) => label.clone(),
        };
        let id = self.tab.id;
        let key = SharedString::from(format!("{id:?}"));
        let place = ElementId::from(key.clone());
        let home = place.clone();
        let lit = animate(
            SharedString::from(format!("tab-lit-{id:?}")),
            if self.is_active { 1. } else { 0. },
            (TAB_LIT, Curve::OutQuint),
            window,
            cx,
        );
        let hover = hovering(SharedString::from(format!("tab-{id:?}")), window, cx);
        let button = self.side_button(&label, hover.shown, window, cx);
        let look = self.phase.look(cx.reduce_motion());
        let theme = cx.theme();
        let colors = theme.colors;
        let resting = mix(colors.text_primary, 100. * lit, colors.text_tertiary);
        let text = match &self.tab.renamed_from {
            Some(from) => {
                let old = tab_label(&TabContent::File(from.clone()));
                MorphText::new(old, label.clone()).into_any_element()
            }
            None => div()
                .min_w_0()
                .truncate()
                .child(label.clone())
                .into_any_element(),
        };
        let text = div()
            .min_w_0()
            .line_height(relative(1.2))
            .opacity(look.label)
            .child(text);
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
            .border_color(fade(colors.border_light, 60. * lit * look.pill))
            .bg(fade(colors.bg_primary, 100. * lit * look.pill))
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::MEDIUM)
            .text_color(hover.ink(resting, colors.text_primary))
            .cursor_pointer()
            .named(Role::Tab, label.clone())
            .aria_selected(self.is_active)
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(text)
            .on_drag(dragged, move |tab, grip, window, cx| {
                let label = tab.label.clone();
                carry(home.clone(), TabGhost { label, width }, grip, window, cx)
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
        let tab = div()
            .id(key.clone())
            .relative()
            .flex_none()
            .w(width * look.width)
            .mr(px(-TAB_GAP * (1. - look.width)))
            .h(px(TAB_HEIGHT))
            .when(self.phase != Phase::Still, |tab| tab.overflow_hidden())
            .homes(&place, self.is_dragged, PLACEHOLDER, cx)
            .child(hover.marker())
            .child(pill)
            .child(div().opacity(look.label).child(button));
        let motion = (SPRING_SMOOTH, Curve::SpringSmooth);
        glide(key, &self.area, motion, tab).only_when(self.glides)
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

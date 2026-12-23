use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, IntoElement, RenderOnce, Role,
    SharedString, Window, div, prelude::*, px, relative, rems,
};

use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, color::mix},
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, Named as _},
};

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub(super) const ROW_HEIGHT: f32 = 1.75;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BadgeStyle {
    Count,
    Accent,
}

#[derive(IntoElement)]
pub struct NavRow {
    id: ElementId,
    icon: IconName,
    label: SharedString,
    active: bool,
    creates: bool,
    badge: Option<(SharedString, BadgeStyle)>,
    trailing: Option<AnyElement>,
    hint: Option<SharedString>,
    on_click: OnClick,
}

impl NavRow {
    pub fn new(
        id: impl Into<ElementId>,
        icon: IconName,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            active: false,
            creates: false,
            badge: None,
            trailing: None,
            hint: None,
            on_click: Rc::new(on_click),
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub(super) fn creates(mut self) -> Self {
        self.creates = true;
        self
    }

    pub fn badge(mut self, badge: Option<SharedString>, style: BadgeStyle) -> Self {
        self.badge = badge.map(|text| (text, style));
        self
    }

    pub fn hint(mut self, hint: SharedString) -> Self {
        self.hint = Some(hint);
        self
    }

    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }
}

fn badge(text: SharedString, style: BadgeStyle, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let badge = div()
        .flex_none()
        .ml_auto()
        .text_size(theme.scale.text.xs2)
        .line_height(relative(1.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.colors.text_tertiary)
        .child(text);
    match style {
        BadgeStyle::Count => badge,
        BadgeStyle::Accent => badge
            .flex()
            .items_center()
            .justify_center()
            .min_w(px(18.))
            .h(px(18.))
            .px(px(5.))
            .rounded_full()
            .bg(theme.colors.interactive_accent)
            .text_color(theme.colors.text_inverse)
            .font_weight(FontWeight::SEMIBOLD),
    }
}

impl RenderOnce for NavRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let resting = if self.active || self.creates {
            colors.text_primary
        } else {
            theme.sidebar_label
        };
        let icon = match (self.creates, self.active) {
            (true, _) => colors.interactive_accent,
            (_, true) => colors.text_primary,
            _ => colors.text_secondary,
        };
        let hover = if self.active {
            mix(colors.interactive_accent, 12., colors.bg_hover)
        } else {
            colors.bg_hover
        };
        let selected = self.active.then_some(colors.state_selected);
        let (accent, primary) = (self.creates, colors.text_primary);
        let on_click = self.on_click;
        let title = self.label.clone();
        div()
            .id(self.id)
            .group("nav-row")
            .flex()
            .h(rems(ROW_HEIGHT))
            .min_w_0()
            .items_center()
            .gap(px(8.))
            .px(px(9.))
            .rounded(theme.radius.r8)
            .text_size(theme.scale.text.base)
            .text_color(resting)
            .when(!self.creates, |row| {
                row.hover(move |style| style.text_color(primary))
                    .hover_fill(HoverFill::new(hover, theme.radius.r8).resting(selected))
            })
            .named(Role::Button, self.label.clone())
            .when(self.active, |row| row.aria_selected(true))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(
                div()
                    .flex_none()
                    .text_color(icon)
                    .when(!accent, |icon| {
                        icon.group_hover("nav-row", move |style| style.text_color(primary))
                    })
                    .child(Icon::new(self.icon).size(theme.scale.icon.lg)),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(self.active, |label| label.font_weight(FontWeight::MEDIUM))
                    .child(self.label),
            )
            .children(self.badge.map(|(text, style)| badge(text, style, cx)))
            .children(self.trailing)
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .hinted(self.hint.unwrap_or_else(|| title.clone()))
            .named(Role::Button, title)
    }
}

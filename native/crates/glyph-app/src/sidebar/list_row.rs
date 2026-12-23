use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, FontWeight, Hsla, IntoElement, MouseButton, MouseDownEvent,
    RenderOnce, Role, SharedString, Window, div, prelude::*, px, relative, rems,
};

use super::nav_row::ROW_HEIGHT;
use crate::{
    theme::{ActiveTheme as _, color::mix},
    ui::{FocusRing as _, Glyph, Hinted as _, HoverFill, HoverFilled as _, Named as _, tabular},
};

const TWO_LINES: f32 = 39.;

type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Press = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub(super) struct ListRow {
    id: ElementId,
    icon: Glyph,
    icon_color: Option<Hsla>,
    label: SharedString,
    detail: Option<SharedString>,
    count: Option<SharedString>,
    title: SharedString,
    indent: f32,
    active: bool,
    on_click: Click,
    on_icon: Option<Click>,
    on_menu: Option<Press>,
}

impl ListRow {
    pub fn new(
        id: impl Into<ElementId>,
        icon: impl Into<Glyph>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let label = label.into();
        Self {
            id: id.into(),
            icon: icon.into(),
            icon_color: None,
            title: label.clone(),
            label,
            detail: None,
            count: None,
            indent: 0.,
            active: false,
            on_click: Rc::new(on_click),
            on_icon: None,
            on_menu: None,
        }
    }

    pub fn icon_color(mut self, color: Option<Hsla>) -> Self {
        self.icon_color = color;
        self
    }

    pub fn detail(mut self, detail: Option<SharedString>) -> Self {
        self.detail = detail;
        self
    }

    pub fn count(mut self, count: impl Into<SharedString>) -> Self {
        self.count = Some(count.into());
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn indent(mut self, indent: f32) -> Self {
        self.indent = indent;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn on_icon(mut self, act: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_icon = Some(Rc::new(act));
        self
    }

    pub fn on_menu(
        mut self,
        act: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_menu = Some(Rc::new(act));
        self
    }
}

impl RenderOnce for ListRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let (primary, accent) = (colors.text_primary, colors.interactive_accent);
        let hover = if self.active {
            mix(accent, 12., colors.bg_hover)
        } else {
            colors.bg_hover
        };
        let resting = if self.active {
            primary
        } else {
            theme.sidebar_label
        };
        let icon_color = match (self.icon_color, self.active) {
            (Some(color), _) => color,
            (None, true) => primary,
            (None, false) => colors.text_secondary,
        };
        let on_click = self.on_click;
        let has_detail = self.detail.is_some();
        let selected = self.active.then_some(colors.state_selected);
        let name = match &self.count {
            Some(count) => format!("{}, {count}", self.label).into(),
            None => self.label.clone(),
        };
        let icon = div()
            .id("icon")
            .flex_none()
            .when(has_detail, |icon| icon.mt(px(2.)))
            .text_color(icon_color)
            .when(self.icon_color.is_none(), |icon| {
                icon.group_hover("list-row", move |style| style.text_color(primary))
            })
            .child(self.icon.size(theme.scale.icon.lg))
            .when_some(self.on_icon, |icon, act| {
                icon.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    act(event, window, cx);
                })
            });
        let for_test = self.id.clone();
        div()
            .id(self.id)
            .debug_selector(move || format!("list-row:{for_test}"))
            .group("list-row")
            .flex()
            .flex_none()
            .h(rems(ROW_HEIGHT))
            .items_center()
            .when(self.detail.is_some(), |row| {
                row.h_auto().min_h(px(TWO_LINES)).items_start().py(px(4.))
            })
            .min_w_0()
            .gap(px(8.))
            .pl(px(9. + self.indent))
            .pr(px(9.))
            .rounded(theme.radius.r8)
            .text_size(theme.scale.text.base)
            .text_color(resting)
            .named(Role::Button, name)
            .aria_selected(self.active)
            .tab_index(0)
            .hover(move |style| style.text_color(primary))
            .hover_fill(HoverFill::new(hover, theme.radius.r8).resting(selected))
            .inner_focus_ring(cx)
            .child(icon)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(1.))
                    .child(
                        div()
                            .truncate()
                            .when(has_detail, |label| label.line_height(relative(1.25)))
                            .when(self.active, |label| label.font_weight(FontWeight::MEDIUM))
                            .child(self.label),
                    )
                    .children(self.detail.map(|detail| {
                        div()
                            .truncate()
                            .text_size(theme.scale.text.xs)
                            .line_height(relative(1.2))
                            .text_color(colors.text_tertiary)
                            .child(detail)
                    })),
            )
            .children(self.count.map(|count| {
                div()
                    .flex_none()
                    .text_size(theme.scale.text.xs2)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_tertiary)
                    .font_features(tabular())
                    .child(count)
            }))
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .when_some(self.on_menu, |row, act| {
                row.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    act(event, window, cx);
                })
            })
            .hinted(self.title)
    }
}

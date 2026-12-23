use gpui::{
    App, ClickEvent, Hsla, IntoElement, MouseButton, Pixels, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};
use gpui_base::Selectable;

use crate::{
    assets::IconName,
    theme::ActiveTheme as _,
    ui::{Hinted as _, HoverFill, HoverFilled as _, Icon},
};

const WIDTH: f32 = 30.;
pub const HEIGHT: f32 = 28.;
const STROKE: f32 = 1.9;
const CHEVRON_STROKE: f32 = 2.25;
const CHEVRON_OPACITY: f32 = 0.7;
const SWATCH_LIFT: f32 = 2.5;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct RibbonButton {
    icon: IconName,
    label: SharedString,
    active: bool,
    open: bool,
    menu: bool,
    swatch: Option<Hsla>,
    on_click: Option<ClickHandler>,
}

impl RibbonButton {
    pub fn new(icon: IconName, label: impl Into<SharedString>) -> Self {
        Self {
            icon,
            label: label.into(),
            active: false,
            open: false,
            menu: false,
            swatch: None,
            on_click: None,
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn with_chevron(mut self) -> Self {
        self.menu = true;
        self
    }

    pub fn swatch(mut self, swatch: Hsla) -> Self {
        self.swatch = Some(swatch);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl Selectable for RibbonButton {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for RibbonButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let lift: Pixels = px(if self.swatch.is_some() {
            SWATCH_LIFT * 2.
        } else {
            0.
        });
        let button = div()
            .id(self.label.clone())
            .relative()
            .flex()
            .flex_none()
            .h(px(HEIGHT))
            .items_center()
            .justify_center()
            .gap(px(1.))
            .rounded(theme.radius.md)
            .map(|button| {
                if self.menu {
                    button.pl(px(8.)).pr(px(4.))
                } else {
                    button.w(px(WIDTH))
                }
            })
            .map(|button| {
                if self.active {
                    button.bg(colors.state_on).text_color(colors.text_primary)
                } else if self.open {
                    button.bg(colors.bg_hover).text_color(colors.text_primary)
                } else {
                    button
                        .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
                        .hover(move |style| style.text_color(colors.text_primary))
                }
            })
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(
                div().pb(lift).child(
                    Icon::new(self.icon)
                        .stroke(STROKE)
                        .size(theme.scale.icon.md),
                ),
            )
            .when(self.menu, |button| {
                button.child(
                    div().opacity(CHEVRON_OPACITY).child(
                        Icon::new(IconName::ArrowDown01Icon)
                            .stroke(CHEVRON_STROKE)
                            .size(theme.scale.icon.xs),
                    ),
                )
            })
            .when_some(self.swatch, |button, swatch| {
                button.child(
                    div()
                        .absolute()
                        .bottom(px(3.))
                        .left(px((WIDTH - 12.) / 2.))
                        .w(px(12.))
                        .h(px(2.5))
                        .rounded(px(1.))
                        .bg(swatch),
                )
            });
        button
            .when_some(self.on_click, |button, handler| button.on_click(handler))
            .hinted(self.label)
    }
}

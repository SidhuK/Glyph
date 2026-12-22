use std::rc::Rc;

use gpui::{App, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};

use super::{Hinted as _, Icon};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, TextColor, color::fade, ring},
};

const SWATCH: f32 = 18.;
const SLASH: f32 = 11.;
const SLASH_TURN: f32 = 0.875;

type PickHandler = Rc<dyn Fn(Option<TextColor>, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct ColorRibbon {
    gap: f32,
    on_pick: PickHandler,
}

impl ColorRibbon {
    pub fn new(on_pick: impl Fn(Option<TextColor>, &mut Window, &mut App) + 'static) -> Self {
        Self {
            gap: 2.,
            on_pick: Rc::new(on_pick),
        }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
}

impl RenderOnce for ColorRibbon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let edge = fade(theme.colors.border_default, 72.);
        let inner = fade(theme.colors.border_default, 76.);
        let swatch = |id: &'static str, color: Option<TextColor>, label: SharedString| {
            let on_pick = self.on_pick.clone();
            div()
                .id(id)
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(SWATCH))
                .rounded_full()
                .border_1()
                .border_color(edge)
                .tab_index(0)
                .hinted(label)
                .on_click(move |_, window, cx| on_pick(color, window, cx))
        };
        let colors = TextColor::ALL
            .map(|color| swatch(color.id(), Some(color), color.label()).bg(color.resolve(theme)));
        let clear = swatch("clear-color", None, t!("collections.laneMenu.clearColor"))
            .shadow(vec![ring(1., inner).inset()])
            .child(
                Icon::new(IconName::MinusSignIcon)
                    .size(px(SLASH))
                    .color(fade(theme.colors.text_secondary, 90.))
                    .turn(SLASH_TURN),
            );
        div()
            .flex()
            .items_center()
            .gap(px(self.gap))
            .children(colors)
            .child(clear)
    }
}

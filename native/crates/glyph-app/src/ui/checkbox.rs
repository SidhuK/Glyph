use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, Pixels, RenderOnce, Role, SharedString, Toggled, Window, div,
    prelude::*, px,
};

use super::{FocusRing as _, Icon};
use crate::{assets::IconName, theme::ActiveTheme as _};

const BORDER: f32 = 1.75;
const RADIUS_RATIO: f32 = 0.3;
const CHECK_STROKE: f32 = 3.;
const DISABLED_OPACITY: f32 = 0.5;

type ToggleHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    checked: bool,
    label: Option<SharedString>,
    size: Option<Pixels>,
    disabled: bool,
    on_change: ToggleHandler,
}

impl Checkbox {
    pub fn new(
        id: impl Into<ElementId>,
        checked: bool,
        on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            checked,
            label: None,
            size: None,
            disabled: false,
            on_change: Rc::new(on_change),
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let size = self.size.unwrap_or(theme.scale.icon.md);
        let (checked, handler) = (self.checked, self.on_change);
        let group = SharedString::from(format!("checkbox-{:?}", self.id));
        div()
            .id(self.id)
            .role(Role::CheckBox)
            .aria_toggled(Toggled::from(checked))
            .when_some(self.label.clone(), |checkbox, label| {
                checkbox.aria_label(label)
            })
            .group(group.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(size)
                    .rounded(size * RADIUS_RATIO)
                    .map(|mark| {
                        if checked {
                            return mark.bg(colors.interactive_accent).child(
                                Icon::new(IconName::Tick02Icon)
                                    .stroke(CHECK_STROKE)
                                    .size(size)
                                    .color(colors.text_inverse),
                            );
                        }
                        mark.border(px(BORDER))
                            .border_color(colors.text_tertiary)
                            .group_hover(group, move |style| {
                                style.border_color(colors.text_secondary)
                            })
                    }),
            )
            .children(self.label)
            .map(|checkbox| {
                if self.disabled {
                    return checkbox.opacity(DISABLED_OPACITY);
                }
                checkbox
                    .tab_index(0)
                    .rounded(size * RADIUS_RATIO)
                    .map(|checkbox| match checked {
                        true => checkbox.focus_ring(cx),
                        false => checkbox.inner_focus_ring(cx),
                    })
                    .on_click(move |_, window, cx| handler(!checked, window, cx))
            })
    }
}

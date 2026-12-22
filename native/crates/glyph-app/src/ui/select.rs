use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, MouseButton, RenderOnce, SharedString, StyleRefinement, Styled,
    Window, div, prelude::*, px,
};
use gpui_base::{Selectable, StyledExt as _};

use super::{DropdownMenu, FocusRing as _, Glyph, Icon, Menu, MenuItem};
use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, color::fade},
};

const DISABLED_OPACITY: f32 = 0.5;

#[derive(Clone)]
pub struct SelectOption<T> {
    value: T,
    label: SharedString,
    icon: Option<Glyph>,
}

impl<T> SelectOption<T> {
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            icon: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<Glyph>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

type ChangeHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Select<T: Clone + PartialEq + 'static> {
    id: ElementId,
    value: T,
    options: Vec<SelectOption<T>>,
    disabled: bool,
    style: StyleRefinement,
    on_change: ChangeHandler<T>,
}

impl<T: Clone + PartialEq + 'static> Select<T> {
    pub fn new(
        id: impl Into<ElementId>,
        value: T,
        options: Vec<SelectOption<T>>,
        on_change: impl Fn(T, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            options,
            disabled: false,
            style: StyleRefinement::default(),
            on_change: Rc::new(on_change),
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl<T: Clone + PartialEq + 'static> Styled for Select<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Select<T> {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let selected = self
            .options
            .iter()
            .find(|option| option.value == self.value);
        let trigger = SelectTrigger {
            label: selected
                .map(|option| option.label.clone())
                .unwrap_or_default(),
            icon: selected.and_then(|option| option.icon.clone()),
            disabled: self.disabled,
            open: false,
        };
        if self.disabled {
            return trigger.into_any_element();
        }
        let (value, options, on_change) = (self.value, self.options, self.on_change);
        DropdownMenu::new(self.id, trigger, move |_, _| {
            Menu::new().items(options.iter().map(|option| {
                let (chosen, on_change) = (option.value.clone(), on_change.clone());
                let item = MenuItem::new(option.label.clone(), move |window, cx| {
                    on_change(chosen.clone(), window, cx)
                })
                .checked(option.value == value);
                match option.icon.clone() {
                    Some(icon) => item.icon(icon),
                    None => item,
                }
            }))
        })
        .match_trigger_width()
        .refine_style(&self.style)
        .into_any_element()
    }
}

#[derive(IntoElement)]
struct SelectTrigger {
    label: SharedString,
    icon: Option<Glyph>,
    disabled: bool,
    open: bool,
}

impl Selectable for SelectTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for SelectTrigger {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let chevron = if self.open {
            colors.text_secondary
        } else {
            fade(colors.text_tertiary, 88.)
        };
        div()
            .id("select-trigger")
            .flex()
            .w_full()
            .min_w_0()
            .h(px(28.))
            .items_center()
            .gap(px(6.))
            .pl(px(10.))
            .pr(px(8.))
            .rounded(theme.radius.md)
            .bg(if self.open {
                colors.bg_active
            } else {
                colors.search_field_bg
            })
            .text_color(if self.open {
                colors.text_primary
            } else {
                colors.text_secondary
            })
            .text_size(theme.scale.text.sm)
            .children(self.icon.map(|icon| div().flex_none().child(icon)))
            .child(div().flex_1().min_w_0().truncate().child(self.label))
            .child(
                Icon::new(IconName::ArrowDown01Icon)
                    .size(theme.scale.icon.sm)
                    .color(chevron),
            )
            .map(|trigger| {
                if self.disabled {
                    return trigger.opacity(DISABLED_OPACITY);
                }
                trigger
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .hover(move |style| style.bg(colors.bg_active).text_color(colors.text_primary))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            })
    }
}

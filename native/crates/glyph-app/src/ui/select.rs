use std::rc::Rc;

use gpui::{
    App, ElementId, Hsla, IntoElement, MouseButton, RenderOnce, Role, SharedString,
    StyleRefinement, Styled, Window, div, prelude::*, px,
};
use gpui_base::{Selectable, StyledExt as _};

use super::{DropdownMenu, FocusRing as _, Glyph, Icon, Menu, MenuItem};
use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, color::fade},
};

const DISABLED_OPACITY: f32 = 0.5;
const OUTLINED_HEIGHT: f32 = 26.;

#[derive(Clone)]
pub struct SelectOption<T> {
    value: T,
    label: SharedString,
    icon: Option<Glyph>,
    disabled: bool,
}

#[derive(Clone, Copy)]
struct Fill {
    resting: Hsla,
    hovered: Hsla,
}

#[derive(Clone, Copy)]
struct Outline {
    border: Hsla,
    hovered: Hsla,
    fill: Hsla,
}

impl<T> SelectOption<T> {
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            icon: None,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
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
    outline: Option<Outline>,
    fill: Option<Fill>,
    style: StyleRefinement,
    name: Option<SharedString>,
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
            outline: None,
            fill: None,
            style: StyleRefinement::default(),
            name: None,
            on_change: Rc::new(on_change),
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn filled(mut self, resting: Hsla, hovered: Hsla) -> Self {
        self.fill = Some(Fill { resting, hovered });
        self
    }

    pub fn outlined(mut self, border: Hsla, hovered: Hsla, fill: Hsla) -> Self {
        self.outline = Some(Outline {
            border,
            hovered,
            fill,
        });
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
            icon: selected
                .and_then(|option| option.icon.clone())
                .filter(|_| self.fill.is_none()),
            disabled: self.disabled,
            outline: self.outline,
            fill: self.fill,
            name: self.name,
            open: false,
        };
        if self.disabled {
            return div()
                .child(trigger)
                .refine_style(&self.style)
                .into_any_element();
        }
        let (value, options, on_change) = (self.value, self.options, self.on_change);
        DropdownMenu::new(self.id, trigger, move |_, _| {
            Menu::new().items(options.iter().map(|option| {
                let (chosen, on_change) = (option.value.clone(), on_change.clone());
                let item = MenuItem::new(option.label.clone(), move |window, cx| {
                    on_change(chosen.clone(), window, cx)
                })
                .checked(option.value == value)
                .disabled(option.disabled);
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
pub struct SelectTrigger {
    label: SharedString,
    icon: Option<Glyph>,
    disabled: bool,
    outline: Option<Outline>,
    fill: Option<Fill>,
    name: Option<SharedString>,
    open: bool,
}

impl SelectTrigger {
    pub fn filled(label: impl Into<SharedString>, resting: Hsla, hovered: Hsla) -> Self {
        Self {
            label: label.into(),
            icon: None,
            disabled: false,
            outline: None,
            fill: Some(Fill { resting, hovered }),
            name: None,
            open: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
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
        let fill = self.fill.unwrap_or(Fill {
            resting: colors.search_field_bg,
            hovered: colors.bg_active,
        });
        let ink = if self.open || self.fill.is_some() {
            colors.text_primary
        } else {
            colors.text_secondary
        };
        let chevron = if self.open || self.fill.is_some() {
            colors.text_secondary
        } else {
            fade(colors.text_tertiary, 88.)
        };
        let spoken = match self.name {
            Some(name) => SharedString::from(format!("{name}: {}", self.label)),
            None => self.label.clone(),
        };
        div()
            .id("select-trigger")
            .role(Role::ComboBox)
            .aria_expanded(self.open)
            .aria_label(spoken)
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
                fill.hovered
            } else {
                fill.resting
            })
            .text_color(ink)
            .text_size(theme.scale.text.sm)
            .when_some(self.outline, |trigger, outline| {
                let border = if self.open {
                    outline.hovered
                } else {
                    outline.border
                };
                trigger
                    .h(px(OUTLINED_HEIGHT))
                    .pl(px(8.))
                    .pr(px(6.))
                    .border_1()
                    .border_color(border)
                    .bg(outline.fill)
            })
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
                    .hover(move |style| match self.outline {
                        Some(outline) => style
                            .border_color(outline.hovered)
                            .text_color(colors.text_primary),
                        None => style.bg(fill.hovered).text_color(colors.text_primary),
                    })
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            })
    }
}

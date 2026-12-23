use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, ElementId, FontWeight, Hsla, IntoElement, Pixels, RenderOnce, Role,
    SharedString, Window, div, prelude::*, px, transparent_black,
};

use crate::{
    theme::{ActiveTheme as _, motion::SNAPPY, ring},
    ui::{FocusRing as _, Hint, Hinted as _, Named as _, Pill, PillTrack},
};

pub(in crate::settings) const TILE_WIDTH: f32 = 68.;
pub(in crate::settings) const TILE_HEIGHT: f32 = 46.;

type PickHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

fn two_rings(color: Hsla, cx: &App) -> Vec<BoxShadow> {
    vec![ring(3., color), ring(1.5, cx.theme().colors.bg_primary)]
}

pub(in crate::settings) fn selected_ring(cx: &App) -> Vec<BoxShadow> {
    two_rings(cx.theme().colors.interactive_accent, cx)
}

pub(in crate::settings) fn hovered_ring(cx: &App) -> Vec<BoxShadow> {
    two_rings(cx.theme().colors.border_default, cx)
}

pub(in crate::settings) struct Tile<T> {
    value: T,
    label: SharedString,
    hint: SharedString,
    preview: AnyElement,
    radius: Option<Pixels>,
}

impl<T> Tile<T> {
    pub fn new(
        value: T,
        label: impl Into<SharedString>,
        hint: impl Into<SharedString>,
        preview: impl IntoElement,
    ) -> Self {
        Self {
            value,
            label: label.into(),
            hint: hint.into(),
            preview: preview.into_any_element(),
            radius: None,
        }
    }

    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = Some(radius);
        self
    }
}

#[derive(IntoElement)]
pub(in crate::settings) struct TilePicker<T: Clone + PartialEq + 'static> {
    id: ElementId,
    value: Option<T>,
    tiles: Vec<Tile<T>>,
    on_pick: PickHandler<T>,
}

impl<T: Clone + PartialEq + 'static> TilePicker<T> {
    pub fn new(
        id: impl Into<ElementId>,
        value: Option<T>,
        tiles: Vec<Tile<T>>,
        on_pick: impl Fn(T, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            tiles,
            on_pick: Rc::new(on_pick),
        }
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for TilePicker<T> {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (selected, hovered) = (selected_ring(cx), hovered_ring(cx));
        let theme = cx.theme();
        let colors = theme.colors;
        let track = PillTrack::default();
        let chosen = self
            .tiles
            .iter()
            .find(|tile| self.value.as_ref() == Some(&tile.value));
        let radius = chosen.and_then(|tile| tile.radius);
        let pill = Pill::new(
            transparent_black(),
            radius.unwrap_or(theme.radius.md),
            SNAPPY,
        );
        let ring = track.pill(pill.shadow(selected));
        let tiles = self.tiles.into_iter().enumerate();
        let tiles = tiles.map(|(index, tile)| {
            let is_selected = self.value.as_ref() == Some(&tile.value);
            let (value, on_pick) = (tile.value, self.on_pick.clone());
            let hovered = hovered.clone();
            let name = tile.label.clone();
            let group = SharedString::from(format!("settings-tile-{index}"));
            div()
                .id(index)
                .group(group.clone())
                .flex()
                .flex_col()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .px(px(5.))
                .pt(px(5.))
                .pb(px(2.))
                .rounded(theme.radius.md)
                .tab_index(0)
                .inner_focus_ring(cx)
                .child(
                    div()
                        .relative()
                        .flex()
                        .w(px(TILE_WIDTH))
                        .h(px(TILE_HEIGHT))
                        .rounded(tile.radius.unwrap_or(theme.radius.md))
                        .map(|frame| {
                            if is_selected {
                                return frame.child(track.mark());
                            }
                            frame.group_hover(group, move |style| style.shadow(hovered))
                        })
                        .child(tile.preview),
                )
                .child(
                    div()
                        .text_size(theme.scale.text.xs)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if is_selected {
                            colors.text_primary
                        } else {
                            colors.text_secondary
                        })
                        .child(tile.label),
                )
                .on_click(move |_, window, cx| {
                    if !is_selected {
                        on_pick(value.clone(), window, cx);
                    }
                })
                .hinted(Hint::new(tile.hint.clone()))
                .named_choice(name, is_selected)
                .aria_description(tile.hint)
        });
        div()
            .id(self.id)
            .role(Role::RadioGroup)
            .relative()
            .flex()
            .flex_none()
            .gap(px(12.))
            .mr(px(-4.))
            .child(ring)
            .children(tiles)
    }
}

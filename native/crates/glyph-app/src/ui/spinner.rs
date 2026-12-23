use std::time::Duration;

use gpui::{Animation, AnimationExt as _, App, ElementId, IntoElement, Pixels, RenderOnce, Window};

use super::Icon;
use crate::{assets::IconName, theme::ActiveTheme as _};

const TURN: Duration = Duration::from_secs(1);

#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    icon: IconName,
    size: Option<Pixels>,
}

impl Spinner {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            icon: IconName::LoaderCircle,
            size: None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for Spinner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = self.size.unwrap_or(cx.theme().scale.icon.sm);
        let icon = Icon::new(self.icon).size(size);
        if cx.reduce_motion() {
            return icon.into_any_element();
        }
        icon.with_animation(self.id, Animation::new(TURN).repeat(), |icon, turned| {
            icon.turn(turned)
        })
        .into_any_element()
    }
}

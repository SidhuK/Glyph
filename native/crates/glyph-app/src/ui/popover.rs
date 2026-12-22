use gpui::{ElementId, px};
use gpui_base::Popover;

const TRIGGER_GAP: f32 = 4.;

pub fn popover(id: impl Into<ElementId>) -> Popover {
    Popover::new(id).offset(px(TRIGGER_GAP))
}

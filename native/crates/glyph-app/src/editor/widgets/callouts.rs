use gpui::{Bounds, IntoElement as _, point, size};
use markraft_gpui::Widget;

use super::Frame;
use crate::{
    assets::IconName,
    editor::present::{BlockKind, CalloutKind, callout_accent},
    ui::Icon,
};

const ICON_SCALE: f32 = 1.1;

fn icon(kind: CalloutKind) -> IconName {
    match kind {
        CalloutKind::Note => IconName::CalloutNoteIcon,
        CalloutKind::Info | CalloutKind::Other => IconName::CalloutInfoIcon,
        CalloutKind::Tip => IconName::CalloutTipIcon,
        CalloutKind::Warning => IconName::CalloutWarningIcon,
        CalloutKind::Error => IconName::CalloutErrorIcon,
        CalloutKind::Success => IconName::CalloutSuccessIcon,
    }
}

pub fn icons(frame: &Frame<'_>) -> Vec<Widget> {
    let mut widgets = Vec::new();
    for line in frame.lines {
        let Some(flow) = frame.facts.flow(line.index) else {
            continue;
        };
        for level in &flow.levels {
            let (BlockKind::Callout(kind), Some(top)) = (level.kind, level.top) else {
                continue;
            };
            let side = level.size * ICON_SCALE;
            let row = line.bounds.top() + top + frame.facts.theme.scale.px(12.);
            let origin = point(
                frame.column.left() + level.text_left,
                row + (level.line_height - side) / 2.,
            );
            widgets.push(Widget {
                bounds: Bounds::new(origin, size(side, side)),
                element: Icon::new(icon(kind))
                    .size(side)
                    .stroke(1.75)
                    .color(callout_accent(kind, &frame.facts.theme))
                    .into_any_element(),
            });
        }
    }
    widgets
}

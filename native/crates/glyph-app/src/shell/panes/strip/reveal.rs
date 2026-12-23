use glyph_core::workspace::TabId;
use gpui::{Pixels, point, px};

use super::{Strip, TAB_GAP};

impl Strip {
    pub(super) fn show_active(&mut self, active: Option<TabId>) {
        if self.active != active {
            self.active = active;
            self.is_revealed = false;
        }
    }

    pub(super) fn measured(&mut self, overflows: bool, width: Pixels) -> bool {
        let changed = self.overflows != overflows;
        if changed {
            self.overflows = overflows;
            self.is_revealed = false;
        }
        self.reveal_active(width) || changed
    }

    fn reveal_active(&mut self, width: Pixels) -> bool {
        if self.is_revealed {
            return false;
        }
        let shown = self.shown();
        let place = shown
            .iter()
            .position(|shown| Some(shown.tab.id) == self.active);
        let viewport = self.scroll.bounds().size.width;
        let Some(place) = place.filter(|_| viewport > px(0.)) else {
            return false;
        };
        let left = (width + px(TAB_GAP)) * place as f32;
        let offset = self.scroll.offset();
        let wanted = scroll_to_show(left, width, viewport, -offset.x);
        let reachable = wanted.min(self.scroll.max_offset().x).max(px(0.));
        self.scroll.set_offset(point(-reachable, offset.y));
        self.is_revealed = wanted - reachable < px(1.);
        true
    }
}

fn scroll_to_show(left: Pixels, width: Pixels, viewport: Pixels, scrolled: Pixels) -> Pixels {
    scrolled.max(left + width - viewport).min(left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_moves_only_as_far_as_the_active_tab_needs() {
        let scrolled = |left: f32, from: f32| {
            f32::from(scroll_to_show(px(left), px(150.), px(400.), px(from)))
        };
        assert_eq!(scrolled(155., 0.), 0.);
        assert_eq!(scrolled(310., 0.), 60.);
        assert_eq!(scrolled(155., 300.), 155.);
    }
}

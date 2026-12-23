use glyph_core::workspace::TabId;
use gpui::{Pixels, point, px};

use super::{Strip, TAB_GAP, TAB_HEIGHT};

const SLACK: f32 = 0.5;
const MENU_ROOM: f32 = TAB_HEIGHT + TAB_GAP + SLACK;

impl Strip {
    pub(super) fn show_active(&mut self, active: Option<TabId>) {
        if self.active != active {
            self.active = active;
            self.is_revealed = false;
        }
    }

    fn overflows_by(&mut self, excess: Pixels, room: Pixels) -> bool {
        if !self.overflows {
            self.crowded_at = None;
            return excess > px(SLACK);
        }
        let is_settled = *self.crowded_at.get_or_insert(room) == room;
        excess > px(if is_settled { SLACK } else { MENU_ROOM })
    }

    pub(super) fn measured(&mut self, excess: Pixels, room: Pixels, width: Pixels) -> bool {
        let overflows = match self.is_still() {
            true => self.overflows_by(excess, room),
            false => self.overflows,
        };
        let changed = self.overflows != overflows;
        if changed || self.room != room {
            self.overflows = overflows;
            self.room = room;
            self.is_revealed = false;
        }
        self.reveal_active(width) || changed
    }

    fn reveal_active(&mut self, width: Pixels) -> bool {
        if self.is_revealed {
            return false;
        }
        let place = self.tabs.iter().position(|tab| Some(tab.id) == self.active);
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
    fn the_tab_menu_leaves_when_its_own_room_is_enough() {
        let mut strip = Strip::default();
        let mut shows_menu = |excess: f32, room: f32| {
            strip.measured(px(excess), px(room), px(150.));
            strip.overflows
        };
        assert!(shows_menu(20., 300.));
        assert!(shows_menu(12., 310.));
        assert!(shows_menu(12., 310.));
        assert!(!shows_menu(12., 330.));
        assert!(shows_menu(3., 330.));
        assert!(shows_menu(15., 340.));
        assert!(shows_menu(90., 280.));
        assert!(!shows_menu(0., 280.));
    }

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

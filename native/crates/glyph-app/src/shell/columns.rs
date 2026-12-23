use gpui::{App, Pixels, Window, px};

use super::{
    PanelId, ShellContext, ShellSettings,
    layout::{PANEL, SIDEBAR},
    registry,
};

const NOTE_MIN: Pixels = px(280.);
const COMPACT_BELOW: Pixels = px(900.);
const COMPACT_LIST_MAX: Pixels = px(300.);
const COMPACT_LIST_MIN: Pixels = px(220.);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Columns {
    pub sidebar: Option<Pixels>,
    pub list: Option<Pixels>,
    pub panel: Option<Pixels>,
}

fn give(column: &mut Option<Pixels>, min: Pixels, missing: &mut Pixels) {
    if let Some(width) = column {
        let given = (*width - min).clamp(px(0.), (*missing).max(px(0.)));
        *width -= given;
        *missing -= given;
    }
}

impl Columns {
    pub fn fit(self, available: Pixels) -> Self {
        let mut fitted = self;
        if available <= COMPACT_BELOW {
            fitted.list = fitted.list.map(|width| width.min(COMPACT_LIST_MAX));
        }
        let taken = [fitted.sidebar, fitted.list, fitted.panel];
        let taken: Pixels = taken.into_iter().flatten().sum();
        let mut missing = taken + NOTE_MIN - available;
        give(&mut fitted.panel, PANEL.min, &mut missing);
        give(&mut fitted.list, COMPACT_LIST_MIN, &mut missing);
        give(&mut fitted.sidebar, SIDEBAR.min, &mut missing);
        if missing > px(0.) && self.list.is_some() && self.panel.is_some() {
            return Self { list: None, ..self }.fit(available);
        }
        fitted
    }

    pub fn shown(context: &ShellContext, window: &Window, cx: &App) -> Self {
        let layout = context.layout.read(cx);
        let sizes = layout.sizes();
        Self {
            sidebar: (!layout.sidebar_hidden(window, cx)).then_some(sizes.sidebar_width),
            list: registry::shows_list(context, cx).then_some(sizes.list_width),
            panel: open_panel(context, cx).map(|_| sizes.panel_width),
        }
        .fit(window.viewport_size().width)
    }
}

pub(super) fn open_panel(context: &ShellContext, cx: &App) -> Option<PanelId> {
    let open = context.layout.read(cx).panel()?;
    let location = context.navigation.read(cx).current();
    let is_offered = !ShellSettings::get(cx).zen
        && registry::panels(location.as_ref(), cx)
            .iter()
            .any(|panel| panel.id == open);
    is_offered.then_some(open)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(sidebar: f32, list: f32, panel: f32) -> Columns {
        Columns {
            sidebar: Some(px(sidebar)),
            list: Some(px(list)),
            panel: Some(px(panel)),
        }
    }

    #[test]
    fn a_wide_window_keeps_every_width() {
        let columns = all(260., 320., 340.);
        assert_eq!(columns.fit(px(1440.)), columns);
    }

    #[test]
    fn columns_shrink_before_the_note_does() {
        assert_eq!(all(260., 320., 340.).fit(px(1100.)), all(260., 300., 260.),);
    }

    #[test]
    fn the_list_makes_room_for_a_panel_in_the_smallest_window() {
        let columns = Columns {
            sidebar: None,
            ..all(0., 320., 340.)
        };
        let fitted = columns.fit(px(680.));
        assert_eq!(fitted.list, None);
        assert_eq!(fitted.panel, Some(px(340.)));
    }

    #[test]
    fn the_note_never_gets_too_narrow_beside_a_shown_sidebar() {
        for width in 761..1600 {
            let available = px(width as f32);
            for (sidebar, list, panel) in [(260., 320., 340.), (600., 420., 620.)] {
                let fitted = all(sidebar, list, panel).fit(available);
                let taken = [fitted.sidebar, fitted.list, fitted.panel];
                let taken: f32 = taken.into_iter().flatten().map(Pixels::as_f32).sum();
                assert!(available.as_f32() - taken >= 280., "{width}: {fitted:?}");
            }
        }
    }
}

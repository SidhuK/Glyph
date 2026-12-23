use gpui::{App, Bounds, DisplayId, Pixels, Window};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub id: DisplayId,
    pub frame: Bounds<Pixels>,
    pub usable: Bounds<Pixels>,
}

impl Screen {
    pub fn of(window: &Window, cx: &App) -> Option<Self> {
        let shown_on = window.display(cx).map(|display| display.id());
        let screens = screens(cx);
        let found = screens.iter().find(|screen| Some(screen.id) == shown_on);
        found.or(screens.first()).copied()
    }

    pub fn holding(bounds: Bounds<Pixels>, cx: &App) -> Option<Self> {
        let area = |screen: &Self| {
            let shared = screen.frame.intersect(&bounds).size;
            shared.width.as_f32().max(0.) * shared.height.as_f32().max(0.)
        };
        screens(cx)
            .into_iter()
            .max_by(|left, right| area(left).total_cmp(&area(right)))
    }

    pub fn from_global(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        if cfg!(target_os = "macos") {
            return Bounds::new(bounds.origin - self.frame.origin, bounds.size);
        }
        bounds
    }

    fn to_global(self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        if cfg!(target_os = "macos") {
            return Bounds::new(bounds.origin + self.frame.origin, bounds.size);
        }
        bounds
    }
}

pub fn global_bounds(window: &Window, cx: &App) -> Bounds<Pixels> {
    let bounds = window.bounds();
    Screen::of(window, cx).map_or(bounds, |screen| screen.to_global(bounds))
}

#[cfg(any(not(target_os = "macos"), test))]
pub fn screens(cx: &App) -> Vec<Screen> {
    let displays = cx.displays().into_iter();
    displays
        .map(|display| Screen {
            id: display.id(),
            frame: display.bounds(),
            usable: display.visible_bounds(),
        })
        .collect()
}

#[cfg(all(target_os = "macos", not(test)))]
pub fn screens(_: &App) -> Vec<Screen> {
    use gpui::{point, px, size};
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSScreen;
    use objc2_foundation::{NSNumber, NSRect, NSString};

    let Some(thread) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let screens = NSScreen::screens(thread);
    let Some(primary) = screens.firstObject() else {
        return Vec::new();
    };
    let height = primary.frame().size.height;
    let from_top = |rect: NSRect| {
        let top = height - rect.origin.y - rect.size.height;
        Bounds::new(
            point(px(rect.origin.x as f32), px(top as f32)),
            size(px(rect.size.width as f32), px(rect.size.height as f32)),
        )
    };
    let number = NSString::from_str("NSScreenNumber");
    screens
        .iter()
        .filter_map(|screen| {
            let id = screen.deviceDescription().objectForKey(&number)?;
            let id = id.downcast::<NSNumber>().ok()?;
            Some(Screen {
                id: DisplayId::new(id.as_u64()),
                frame: from_top(screen.frame()),
                usable: from_top(screen.visibleFrame()),
            })
        })
        .collect()
}

use gpui::{Bounds, Pixels, Window};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSPanel, NSScreen, NSView, NSWindow, NSWindowCollectionBehavior};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const NO_WINDOW: &str = "the window has no AppKit window";

pub(super) fn native(window: &Window) -> Result<Retained<NSWindow>, String> {
    MainThreadMarker::new().ok_or("windows can only change on the main thread")?;
    let handle = HasWindowHandle::window_handle(window).map_err(|error| error.to_string())?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err(NO_WINDOW.into());
    };
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    view.window().ok_or_else(|| NO_WINDOW.into())
}

pub fn hide(window: &Window) -> Result<(), String> {
    native(window)?.orderOut(None);
    Ok(())
}

pub fn show(window: &Window) -> Result<(), String> {
    native(window)?.makeKeyAndOrderFront(None);
    Ok(())
}

pub fn place(window: &Window, bounds: Bounds<Pixels>) -> Result<(), String> {
    let window = native(window)?;
    let thread = MainThreadMarker::new().ok_or(NO_WINDOW)?;
    let primary = NSScreen::screens(thread)
        .firstObject()
        .ok_or("no screen is connected")?;
    let [x, y, width, height] = [
        bounds.origin.x,
        bounds.origin.y,
        bounds.size.width,
        bounds.size.height,
    ]
    .map(|length| f64::from(length.as_f32()));
    let bottom = primary.frame().size.height - y - height;
    let frame = NSRect::new(NSPoint::new(x, bottom), NSSize::new(width, height));
    window.setFrame_display(frame, true);
    Ok(())
}

pub fn float(window: &Window) -> Result<(), String> {
    let window = native(window)?;
    window.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces);
    window.setHidesOnDeactivate(false);
    if let Some(panel) = window.downcast_ref::<NSPanel>() {
        panel.setBecomesKeyOnlyIfNeeded(false);
    }
    Ok(())
}

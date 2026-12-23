use gpui::{App, Bounds, Pixels, Window};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{
    NSFloatingWindowLevel, NSScreen, NSView, NSWindow, NSWindowCollectionBehavior,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const NO_WINDOW: &str = "the window has no AppKit window";

pub(crate) fn native(window: &Window) -> Result<Retained<NSWindow>, String> {
    MainThreadMarker::new().ok_or("windows can only change on the main thread")?;
    let handle = HasWindowHandle::window_handle(window).map_err(|error| error.to_string())?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err(NO_WINDOW.into());
    };
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    view.window().ok_or_else(|| NO_WINDOW.into())
}

pub(super) fn after_update(act: impl FnOnce() + 'static, cx: &App) {
    cx.foreground_executor()
        .spawn(async move { act() })
        .detach();
}

pub fn hide(window: &Window, cx: &App) -> Result<(), String> {
    let window = native(window)?;
    after_update(move || window.orderOut(None), cx);
    Ok(())
}

pub fn show(window: &Window, cx: &App) -> Result<(), String> {
    let window = native(window)?;
    after_update(move || window.makeKeyAndOrderFront(None), cx);
    Ok(())
}

pub fn place(window: &Window, bounds: Bounds<Pixels>, cx: &App) -> Result<(), String> {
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
    after_update(move || window.setFrame_display(frame, true), cx);
    Ok(())
}

pub fn float(window: &Window) -> Result<(), String> {
    let window = native(window)?;
    window.setLevel(NSFloatingWindowLevel);
    window.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces);
    Ok(())
}

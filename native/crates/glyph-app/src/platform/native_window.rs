use gpui::{App, Bounds, Pixels, Window};

#[cfg(all(target_os = "macos", not(test)))]
use super::appkit_window as system;
#[cfg(all(target_os = "linux", not(test)))]
use super::x11_window as system;
#[cfg(test)]
use stand_in as system;

pub fn hide_window(window: &Window, cx: &App) -> Result<(), String> {
    system::hide(window, cx)
}

pub fn show_window(window: &Window, cx: &App) -> Result<(), String> {
    system::show(window, cx)
}

pub fn place_window(window: &Window, bounds: Bounds<Pixels>, cx: &App) -> Result<(), String> {
    system::place(window, bounds, cx)
}

pub fn float_window(window: &Window) -> Result<(), String> {
    system::float(window)
}

#[cfg(test)]
mod stand_in {
    use super::{App, Bounds, Pixels, Window};

    pub fn hide(_: &Window, _: &App) -> Result<(), String> {
        Ok(())
    }

    pub fn show(_: &Window, _: &App) -> Result<(), String> {
        Ok(())
    }

    pub fn place(_: &Window, _: Bounds<Pixels>, _: &App) -> Result<(), String> {
        Ok(())
    }

    pub fn float(_: &Window) -> Result<(), String> {
        Ok(())
    }
}

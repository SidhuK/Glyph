use gpui::{Bounds, Pixels, Window};

#[cfg(all(target_os = "macos", not(test)))]
use super::appkit_window as system;
#[cfg(all(target_os = "linux", not(test)))]
use super::x11_window as system;
#[cfg(test)]
use stand_in as system;

pub fn hide_window(window: &Window) -> Result<(), String> {
    system::hide(window)
}

pub fn show_window(window: &Window) -> Result<(), String> {
    system::show(window)
}

pub fn place_window(window: &Window, bounds: Bounds<Pixels>) -> Result<(), String> {
    system::place(window, bounds)
}

pub fn float_window(window: &Window) -> Result<(), String> {
    system::float(window)
}

#[cfg(test)]
mod stand_in {
    use super::{Bounds, Pixels, Window};

    pub fn hide(_: &Window) -> Result<(), String> {
        Ok(())
    }

    pub fn show(_: &Window) -> Result<(), String> {
        Ok(())
    }

    pub fn place(_: &Window, _: Bounds<Pixels>) -> Result<(), String> {
        Ok(())
    }

    pub fn float(_: &Window) -> Result<(), String> {
        Ok(())
    }
}

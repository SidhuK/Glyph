use gpui::{Window, WindowBackgroundAppearance};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    Opaque,
    LightWindow,
    DarkWindow,
    FloatingCard,
}

impl Backdrop {
    pub fn appearance(self) -> WindowBackgroundAppearance {
        match self {
            Self::Opaque => WindowBackgroundAppearance::Opaque,
            _ => WindowBackgroundAppearance::Transparent,
        }
    }
}

#[cfg(all(target_os = "macos", not(test)))]
pub fn show_backdrop(
    window: &Window,
    backdrop: Backdrop,
    is_dark: Option<bool>,
) -> Result<(), String> {
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization as _, NSAppearanceNameAqua,
        NSAppearanceNameDarkAqua, NSView,
    };
    use raw_window_handle::{
        AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle,
    };
    use window_vibrancy::{NSVisualEffectMaterial, apply_vibrancy, clear_vibrancy};

    const WINDOW_RADIUS: f64 = 6.;
    const CARD_RADIUS: f64 = 20.;

    struct Content(objc2::rc::Retained<NSView>);

    impl HasWindowHandle for Content {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let view = std::ptr::NonNull::from(&*self.0).cast();
            let handle = RawWindowHandle::AppKit(AppKitWindowHandle::new(view));
            Ok(unsafe { WindowHandle::borrow_raw(handle) })
        }
    }

    let native = super::appkit_window::native(window)?;
    let appearance = is_dark.and_then(|is_dark| {
        let name = unsafe {
            match is_dark {
                true => NSAppearanceNameDarkAqua,
                false => NSAppearanceNameAqua,
            }
        };
        NSAppearance::appearanceNamed(name)
    });
    native.setAppearance(appearance.as_deref());
    let content = native
        .contentView()
        .ok_or("the window has no content view")?;
    let content = Content(content);
    clear_vibrancy(&content).map_err(|error| error.to_string())?;
    window.set_background_appearance(backdrop.appearance());
    let (material, radius) = match backdrop {
        Backdrop::Opaque => return Ok(()),
        Backdrop::LightWindow => (NSVisualEffectMaterial::Sidebar, WINDOW_RADIUS),
        Backdrop::DarkWindow => (NSVisualEffectMaterial::HudWindow, WINDOW_RADIUS),
        Backdrop::FloatingCard => (NSVisualEffectMaterial::HudWindow, CARD_RADIUS),
    };
    apply_vibrancy(&content, material, None, Some(radius)).map_err(|error| error.to_string())
}

#[cfg(any(not(target_os = "macos"), test))]
pub fn show_backdrop(window: &Window, backdrop: Backdrop, _: Option<bool>) -> Result<(), String> {
    window.set_background_appearance(backdrop.appearance());
    Ok(())
}

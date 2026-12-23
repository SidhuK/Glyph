use std::{fmt, rc::Rc};

use crate::commands::Shortcut;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutRefusal {
    OnlyOnMac,
    Unusable(String),
    Taken(String),
}

impl fmt::Display for ShortcutRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OnlyOnMac => write!(formatter, "global shortcuts only work on macOS"),
            Self::Unusable(error) | Self::Taken(error) => write!(formatter, "{error}"),
        }
    }
}

pub trait SystemShortcuts {
    fn register(&self, shortcut: &Shortcut) -> Result<u32, ShortcutRefusal>;
    fn unregister(&self, shortcut: &Shortcut) -> Result<(), ShortcutRefusal>;
}

pub type OnPress = Box<dyn Fn(u32) + Send + Sync>;

struct Unavailable(ShortcutRefusal);

impl SystemShortcuts for Unavailable {
    fn register(&self, _: &Shortcut) -> Result<u32, ShortcutRefusal> {
        Err(self.0.clone())
    }

    fn unregister(&self, _: &Shortcut) -> Result<(), ShortcutRefusal> {
        Err(self.0.clone())
    }
}

#[cfg(any(not(target_os = "macos"), test))]
pub fn system_shortcuts(_: OnPress) -> Rc<dyn SystemShortcuts> {
    Rc::new(Unavailable(ShortcutRefusal::OnlyOnMac))
}

#[cfg(all(target_os = "macos", not(test)))]
pub fn system_shortcuts(on_press: OnPress) -> Rc<dyn SystemShortcuts> {
    match carbon::HotKeys::new(on_press) {
        Ok(keys) => Rc::new(keys),
        Err(error) => Rc::new(Unavailable(ShortcutRefusal::Unusable(error))),
    }
}

#[cfg(all(target_os = "macos", not(test)))]
mod carbon {
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};

    use super::{OnPress, Shortcut, ShortcutRefusal, SystemShortcuts};

    pub struct HotKeys(GlobalHotKeyManager);

    fn hot_key(shortcut: &Shortcut) -> Result<HotKey, ShortcutRefusal> {
        let modifiers = [
            (shortcut.meta, "super"),
            (shortcut.ctrl, "control"),
            (shortcut.alt, "alt"),
            (shortcut.shift, "shift"),
        ];
        let held = modifiers.iter().filter(|(held, _)| *held);
        let names = held.map(|(_, name)| *name).chain([shortcut.key.as_ref()]);
        let written = names.collect::<Vec<_>>().join("+");
        written
            .parse()
            .map_err(|error| ShortcutRefusal::Unusable(format!("{error}")))
    }

    impl HotKeys {
        pub fn new(on_press: OnPress) -> Result<Self, String> {
            let manager = GlobalHotKeyManager::new().map_err(|error| error.to_string())?;
            GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
                if event.state() == HotKeyState::Pressed {
                    on_press(event.id());
                }
            }));
            Ok(Self(manager))
        }
    }

    impl SystemShortcuts for HotKeys {
        fn register(&self, shortcut: &Shortcut) -> Result<u32, ShortcutRefusal> {
            let key = hot_key(shortcut)?;
            let registered = self.0.register(key);
            registered.map_err(|error| ShortcutRefusal::Taken(error.to_string()))?;
            Ok(key.id())
        }

        fn unregister(&self, shortcut: &Shortcut) -> Result<(), ShortcutRefusal> {
            let removed = self.0.unregister(hot_key(shortcut)?);
            removed.map_err(|error| ShortcutRefusal::Unusable(error.to_string()))
        }
    }
}

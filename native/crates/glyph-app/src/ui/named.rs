use gpui::{Role, SharedString, StatefulInteractiveElement, Toggled};

pub trait Named: StatefulInteractiveElement {
    fn named(self, role: Role, label: impl Into<SharedString>) -> Self {
        self.role(role).aria_label(label)
    }

    fn switched(self, is_on: bool) -> Self {
        self.aria_toggled(Toggled::from(is_on))
    }
}

impl<T: StatefulInteractiveElement> Named for T {}

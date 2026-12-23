use gpui::{Role, SharedString, StatefulInteractiveElement, Toggled};

pub trait Named: StatefulInteractiveElement + Sized {
    fn named(self, role: Role, label: impl Into<SharedString>) -> Self {
        self.role(role).aria_label(label)
    }

    fn named_button(self, label: impl Into<SharedString>) -> Self {
        self.named(Role::Button, label)
    }

    fn named_link(self, label: impl Into<SharedString>) -> Self {
        self.named(Role::Link, label)
    }

    fn named_choice(self, label: impl Into<SharedString>, is_chosen: bool) -> Self {
        self.named(Role::RadioButton, label)
            .aria_toggled(Toggled::from(is_chosen))
    }

    fn switched(self, is_on: bool) -> Self {
        self.aria_toggled(Toggled::from(is_on))
    }
}

impl<T: StatefulInteractiveElement> Named for T {}

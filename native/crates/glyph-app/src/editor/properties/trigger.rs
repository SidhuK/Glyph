use gpui::{App, Div, IntoElement, RenderOnce, Stateful, Window};
use gpui_base::Selectable;

#[derive(IntoElement)]
pub struct Trigger {
    face: Stateful<Div>,
    open: bool,
}

impl Trigger {
    pub fn new(face: Stateful<Div>) -> Self {
        Self { face, open: false }
    }
}

impl Selectable for Trigger {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for Trigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.face
    }
}

use gpui::{
    AnyView, App, AppContext as _, Context, Entity, IntoElement, Render, StyleRefinement,
    Subscription, Window, div, prelude::*,
};

use super::ShellContext;
use crate::app::{day, minute};

pub(super) struct Steady {
    view: AnyView,
    _changes: [Subscription; 9],
}

impl Steady {
    pub fn new(view: impl Into<AnyView>, context: &ShellContext, cx: &mut App) -> Entity<Self> {
        let view = view.into();
        cx.new(|cx| Self {
            view,
            _changes: [
                redraws(&context.navigation, cx),
                redraws(&context.layout, cx),
                redraws(&context.sidebar, cx),
                redraws(&context.files, cx),
                redraws(&context.tags, cx),
                redraws(&context.appearance, cx),
                redraws(&context.git, cx),
                redraws(&minute(cx).clone(), cx),
                redraws(&day(cx).clone(), cx),
            ],
        })
    }
}

fn redraws<T: 'static>(model: &Entity<T>, cx: &mut Context<Steady>) -> Subscription {
    cx.observe(model, |_, _, cx| cx.notify())
}

pub(super) fn filling() -> StyleRefinement {
    StyleRefinement::default().size_full()
}

impl Render for Steady {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().size_full().child(self.view.clone())
    }
}

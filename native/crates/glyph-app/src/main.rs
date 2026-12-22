use gpui::{App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, WindowOptions, div};
use gpui_component::{Root, button::Button};

struct Shell;

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Button::new("ok").label("Glyph"))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        gpui_component::init(cx);
        cx.open_window(WindowOptions::default(), |window, cx| {
            let shell = cx.new(|_| Shell);
            cx.new(|cx| Root::new(shell, window, cx))
        })
        .detach();
    });
}

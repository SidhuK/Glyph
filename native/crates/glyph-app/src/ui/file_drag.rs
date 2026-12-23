use gpui::{DragMoveEvent, ExternalPaths, InteractiveElement, PlatformInput};

pub trait FollowsDraggedFiles: InteractiveElement + Sized {
    fn follows_dragged_files(self) -> Self {
        self.on_drag_move(|dragged: &DragMoveEvent<ExternalPaths>, window, cx| {
            if !window.last_input_was_keyboard() {
                return;
            }
            let moved = PlatformInput::MouseMove(dragged.event.clone());
            window.defer(cx, move |window, cx| {
                window.dispatch_event(moved, cx);
            });
        })
    }
}

impl<E: InteractiveElement> FollowsDraggedFiles for E {}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use gpui::{
        Context, FileDropEvent, IntoElement, Render, TestAppContext, VisualTestContext, Window,
        div, point, prelude::*, px,
    };

    use super::*;

    #[derive(Default)]
    struct Target {
        dropped: Vec<PathBuf>,
    }

    impl Render for Target {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .follows_dragged_files()
                .child(div().size_full().on_drop(cx.listener(
                    |target, paths: &ExternalPaths, _, _| {
                        target.dropped.extend_from_slice(paths.paths());
                    },
                )))
        }
    }

    #[gpui::test]
    fn files_can_be_dropped_right_after_typing(cx: &mut TestAppContext) {
        let (target, cx) = cx.add_window_view(|_, _| Target::default());
        let picture = PathBuf::from("/tmp/picture.png");
        let position = point(px(20.), px(20.));
        cx.simulate_keystrokes("a");
        let send = |event: FileDropEvent, cx: &mut VisualTestContext| {
            cx.update(|window, cx| window.dispatch_event(PlatformInput::FileDrop(event), cx));
            cx.run_until_parked();
        };
        let paths = ExternalPaths([picture.clone()].into_iter().collect());
        send(FileDropEvent::Entered { position, paths }, cx);
        send(FileDropEvent::Submit { position }, cx);
        assert_eq!(
            target.read_with(cx, |target, _| target.dropped.clone()),
            [picture]
        );
    }
}

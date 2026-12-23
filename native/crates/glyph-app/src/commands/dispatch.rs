use std::fmt;

use gpui::{AnyWindowHandle, App, Window};

use super::{
    Command, RunCommand,
    registry::{self, Registration},
};
use crate::windows::{accepts_every_command, in_main_window, main_window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchError {
    NoHandler(Command),
    NoWindow(Command),
    OutsideItsView(Command),
}

impl fmt::Display for DispatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHandler(command) => write!(formatter, "{} has no handler", command.id()),
            Self::NoWindow(command) => write!(formatter, "{} needs a window", command.id()),
            Self::OutsideItsView(command) => {
                write!(
                    formatter,
                    "{} is only handled by a focused view",
                    command.id()
                )
            }
        }
    }
}

impl std::error::Error for DispatchError {}

pub fn dispatch(command: Command, cx: &mut App) -> Result<(), DispatchError> {
    let Some(registration) = registry::registration(command, cx) else {
        return Err(if registry::is_view_command(command, cx) {
            DispatchError::OutsideItsView(command)
        } else {
            DispatchError::NoHandler(command)
        });
    };
    let focused = cx.active_window();
    let is_shared = |window: AnyWindowHandle| accepts_every_command(window.window_id(), cx);
    let window = match focused {
        Some(window) if registration.is_local || is_shared(window) => Some(window),
        None if registration.is_local || main_window(cx).is_none() => cx.windows().first().copied(),
        _ => None,
    };
    match window {
        Some(window) => cx.defer(move |cx| {
            let result = window.update(cx, |_, window, cx| registration.run(command, window, cx));
            if let Err(error) = result {
                tracing::warn!(%error, command = command.id(), "the window closed before the command ran");
            }
        }),
        None if registration.is_local => return Err(DispatchError::NoWindow(command)),
        None => in_main_window(cx, move |window, cx| registration.run(command, window, cx)),
    }
    Ok(())
}

impl Registration {
    fn run(&self, command: Command, window: &mut Window, cx: &mut App) {
        if registry::is_allowed(command, cx) && (self.enabled)(window, cx) {
            tracing::debug!(command = command.id(), "running a command");
            (self.handler)(window, cx);
        }
    }
}

impl Command {
    pub fn action(self) -> RunCommand {
        RunCommand(self)
    }

    pub fn is_enabled(self, window: &gpui::Window, cx: &App) -> bool {
        registry::is_allowed(self, cx)
            && registry::registration(self, cx)
                .is_some_and(|registration| (registration.enabled)(window, cx))
    }

    pub fn runs_in_view(self, cx: &App) -> bool {
        registry::is_view_command(self, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use super::*;
    use crate::commands::{register_in_view, register_when, unhandled_commands};

    #[gpui::test]
    fn runs_only_enabled_handlers(cx: &mut gpui::TestAppContext) {
        let runs = Rc::new(Cell::new(0));
        let enabled = Rc::new(Cell::new(false));
        cx.update(|cx| {
            crate::commands::init(Default::default(), cx);
            assert_eq!(unhandled_commands(cx).len(), 127);
            let (runs, enabled) = (runs.clone(), enabled.clone());
            register_when(
                Command::NewNote,
                cx,
                move |_, _| enabled.get(),
                move |_, _| runs.set(runs.get() + 1),
            );
            register_in_view(&[Command::Bold], cx);
            assert_eq!(unhandled_commands(cx).len(), 125);
        });
        cx.add_window(|_, _| gpui::Empty);
        cx.update(|cx| {
            assert_eq!(dispatch(Command::NewNote, cx), Ok(()));
            assert_eq!(
                dispatch(Command::Bold, cx),
                Err(DispatchError::OutsideItsView(Command::Bold))
            );
            assert_eq!(
                dispatch(Command::Italic, cx),
                Err(DispatchError::NoHandler(Command::Italic))
            );
        });
        assert_eq!(runs.get(), 0);
        enabled.set(true);
        cx.update(|cx| cx.dispatch_action(&RunCommand(Command::NewNote)));
        cx.run_until_parked();
        assert_eq!(runs.get(), 1);
    }
}

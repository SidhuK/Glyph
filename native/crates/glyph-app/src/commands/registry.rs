use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use gpui::{App, Global, Window};

use super::manifest::{COMMANDS, Command};

pub(super) type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
pub(super) type Condition = Rc<dyn Fn(&Window, &App) -> bool>;

#[derive(Clone)]
pub(super) struct Registration {
    pub handler: Handler,
    pub enabled: Condition,
}

#[derive(Default)]
struct CommandRegistry {
    handlers: HashMap<Command, Registration>,
    in_views: HashSet<Command>,
}

impl Global for CommandRegistry {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(CommandRegistry::default());
}

pub fn register(command: Command, cx: &mut App, handler: impl Fn(&mut Window, &mut App) + 'static) {
    register_when(command, cx, |_, _| true, handler);
}

pub fn register_when(
    command: Command,
    cx: &mut App,
    enabled: impl Fn(&Window, &App) -> bool + 'static,
    handler: impl Fn(&mut Window, &mut App) + 'static,
) {
    let registration = Registration {
        handler: Rc::new(handler),
        enabled: Rc::new(enabled),
    };
    let registry = cx.global_mut::<CommandRegistry>();
    let previous = registry.handlers.insert(command, registration);
    assert!(previous.is_none(), "{} has two handlers", command.id());
}

pub fn register_in_view(commands: &[Command], cx: &mut App) {
    cx.global_mut::<CommandRegistry>()
        .in_views
        .extend(commands.iter().copied());
}

pub(super) fn registration(command: Command, cx: &App) -> Option<Registration> {
    cx.global::<CommandRegistry>()
        .handlers
        .get(&command)
        .cloned()
}

pub(super) fn is_view_command(command: Command, cx: &App) -> bool {
    cx.global::<CommandRegistry>().in_views.contains(&command)
}

pub fn unhandled_commands(cx: &App) -> Vec<Command> {
    let registry = cx.global::<CommandRegistry>();
    COMMANDS
        .iter()
        .map(|info| info.command)
        .filter(|command| {
            !registry.handlers.contains_key(command) && !registry.in_views.contains(command)
        })
        .collect()
}

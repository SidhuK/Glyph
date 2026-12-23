use gpui::{App, Window};

use crate::{
    app,
    commands::{COMMANDS, Command, dispatch, unhandled_commands},
    i18n::Language,
    palette::offered_commands,
    platform::SystemRequest,
    shell::{Location, main_context},
    theme::{Appearance, CornerStyle, Theme, ThemeMode, WindowFrameStyle},
    windows,
};

pub(super) fn answer(line: &str, cx: &mut App) -> String {
    match run(line, cx) {
        Ok(reply) => reply,
        Err(error) => format!("error {error}"),
    }
}

fn run(line: &str, cx: &mut App) -> Result<String, String> {
    if let Some(path) = line.strip_prefix("open ") {
        open_file(path.trim(), cx)?;
        return Ok("ok".into());
    }
    if let Some(address) = line.strip_prefix("address ") {
        windows::follow_request(SystemRequest::Open(vec![address.trim().to_owned()]), cx);
        return Ok("ok".into());
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    match words.as_slice() {
        ["unhandled"] => {
            let commands = unhandled_commands(cx);
            let ids: Vec<_> = commands.into_iter().map(Command::id).collect();
            return Ok(ids.join(" "));
        }
        ["offered"] => return in_main(cx, |window, cx| offered_commands(window, cx).join("|")),
        ["enabled"] => {
            return in_main(cx, |window, cx| {
                let commands = COMMANDS.iter().map(|info| info.command);
                let enabled = commands.filter(|command| command.is_enabled(window, cx));
                enabled.map(Command::id).collect::<Vec<_>>().join(" ")
            });
        }
        ["press", id] => {
            let command = Command::from_id(id).ok_or("unknown command")?;
            in_main(cx, |window, cx| {
                window.dispatch_action(Box::new(command.action()), cx);
            })?;
        }
        ["quit"] => windows::follow_request(SystemRequest::Quit, cx),
        ["reopen"] => windows::show_main_window(cx),
        ["theme", id] => set_theme(id, cx)?,
        ["corners", id] => {
            let corners = CornerStyle::from_id(id).ok_or("unknown corner style")?;
            Theme::update_settings(cx, |settings| settings.corners = corners);
        }
        ["frame", style] => {
            let frame = match *style {
                "framed" => WindowFrameStyle::Framed,
                "frameless" => WindowFrameStyle::Frameless,
                _ => return Err("frames are framed or frameless".into()),
            };
            Theme::update_settings(cx, |settings| settings.window_frame = frame);
        }
        ["language", id] => {
            let language = Language::from_id(id).ok_or("unknown language")?;
            app::change_language(language, cx);
        }
        [id] => {
            let command = Command::from_id(id).ok_or("unknown command")?;
            dispatch(command, cx).map_err(|error| error.to_string())?;
        }
        _ => return Err("unknown request".into()),
    }
    Ok("ok".into())
}

fn in_main<R>(cx: &mut App, act: impl FnOnce(&mut Window, &mut App) -> R) -> Result<R, String> {
    let window = windows::main_window(cx).ok_or("no main window")?;
    let done = window.update(cx, |_, window, cx| act(window, cx));
    done.map_err(|error| error.to_string())
}

fn set_theme(id: &str, cx: &mut App) -> Result<(), String> {
    use crate::theme::ActiveTheme as _;
    let theme = cx.theme();
    let has = |appearance| {
        let definitions = theme.definitions(appearance);
        definitions.iter().any(|definition| definition.id == id)
    };
    let mode = if has(Appearance::Light) {
        ThemeMode::Light
    } else if has(Appearance::Dark) {
        ThemeMode::Dark
    } else {
        return Err("unknown theme".into());
    };
    Theme::update_settings(cx, |settings| {
        settings.mode = mode;
        match mode {
            ThemeMode::Dark => settings.dark_theme = id.to_owned().into(),
            ThemeMode::Light | ThemeMode::System => settings.light_theme = id.to_owned().into(),
        }
    });
    Ok(())
}

fn open_file(path: &str, cx: &mut App) -> Result<(), String> {
    let context = main_context(cx).ok_or("no space is open")?;
    context.open(Location::File(path.to_owned().into()), cx);
    Ok(())
}

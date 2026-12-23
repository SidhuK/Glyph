use std::process::ExitCode;

use glyph_app::{app, harness::Arguments, platform};

fn main() -> ExitCode {
    let arguments = match Arguments::parse(std::env::args_os().skip(1)) {
        Ok(arguments) => arguments,
        Err(error) => {
            eprintln!("glyph: {error}");
            return ExitCode::from(2);
        }
    };
    platform::launch(move |requests, cx| {
        if let Err(error) = app::start(arguments, requests, cx) {
            tracing::error!(%error, "Glyph could not start");
            eprintln!("glyph: {error:#}");
            platform::finish_quitting(true, cx);
        }
    });
    ExitCode::SUCCESS
}

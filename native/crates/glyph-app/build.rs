#[path = "build/commands.rs"]
mod commands;
#[path = "build/embed.rs"]
mod embed;
#[path = "build/icons.rs"]
mod icons;
#[path = "build/sources.rs"]
mod sources;

use std::{env, fs, path::PathBuf};

fn main() {
    let crate_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets the crate dir"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("cargo sets the output dir"));
    let sources = sources::Sources::new(&crate_dir);
    for path in sources.all() {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    println!("cargo:rerun-if-changed=build");

    let write = |name: &str, text: String| {
        fs::write(out_dir.join(name), text).expect("write generated source");
    };
    write("embedded_files.rs", embed::files(&sources.assets));
    write("embedded_locales.rs", embed::locales(&sources.locales));
    write(
        "command_table.rs",
        commands::command_table(&sources.command_manifest),
    );
    write(
        "icon_names.rs",
        icons::icon_enum(&sources.assets.join("icons")),
    );
}

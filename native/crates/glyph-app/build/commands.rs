use std::{fs, path::Path};

use serde_json::Value;

fn variant(id: &str) -> String {
    id.split(['-', '_'])
        .map(|word| {
            let mut letters = word.chars();
            let first = letters.next().map(|letter| letter.to_ascii_uppercase());
            first.into_iter().chain(letters).collect::<String>()
        })
        .collect()
}

fn capitalised(command: &Value, field: &str) -> String {
    variant(command[field].as_str().expect("manifest text field"))
}

fn shortcut(binding: &Value) -> String {
    let Some(key) = binding["key"].as_str() else {
        return "None".to_owned();
    };
    let held = |modifier: &str| binding[modifier].as_bool().unwrap_or(false);
    format!(
        "Some(DefaultShortcut {{ meta: {}, ctrl: {}, alt: {}, shift: {}, key: {key:?} }})",
        held("meta"),
        held("ctrl"),
        held("alt"),
        held("shift"),
    )
}

pub fn command_table(manifest: &Path) -> String {
    let text = fs::read_to_string(manifest).expect("read the command manifest");
    let manifest: Value = serde_json::from_str(&text).expect("parse the command manifest");
    let commands = manifest["commands"].as_object().expect("command map");
    let count = commands.len();
    let mut variants = String::new();
    let mut rows = String::new();
    for (id, command) in commands {
        let name = variant(id);
        variants.push_str(&format!("    {name},\n"));
        rows.push_str(&format!(
            "    CommandInfo {{\n        command: Command::{name},\n        id: {id:?},\n        \
             category: CommandCategory::{},\n        context: CommandContext::{},\n        \
             default_shortcut: {},\n        allow_in_editable: {},\n        in_palette: {},\n        \
             menu_id: {:?},\n    }},\n",
            capitalised(command, "category"),
            capitalised(command, "context"),
            shortcut(&command["defaultBinding"]),
            command["allowInEditable"].as_bool().unwrap_or(false),
            command["commandPalette"].as_bool().unwrap_or(true),
            command["menuId"].as_str(),
        ));
    }
    format!(
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]\n\
         pub enum Command {{\n{variants}}}\n\n\
         pub static COMMANDS: [CommandInfo; {count}] = [\n{rows}];\n"
    )
}

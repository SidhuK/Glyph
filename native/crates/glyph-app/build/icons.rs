use std::path::Path;

use crate::embed::sorted_entries;

pub fn icon_enum(directory: &Path) -> String {
    let names: Vec<String> = sorted_entries(directory)
        .iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "svg"))
        .map(|path| {
            let stem = path.file_stem().and_then(|stem| stem.to_str());
            stem.expect("icon names are UTF-8").to_owned()
        })
        .collect();
    let list = |format: &dyn Fn(&String) -> String| names.iter().map(format).collect::<String>();
    let variants = list(&|name| format!("    {name},\n"));
    let all = list(&|name| format!("        Self::{name},\n"));
    let stems = list(&|name| format!("            Self::{name} => {name:?},\n"));
    let parse = list(&|name| format!("            {name:?} => Some(Self::{name}),\n"));
    format!(
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\n\
         pub enum IconName {{\n{variants}}}\n\n\
         impl IconName {{\n\
         \x20   pub const ALL: &'static [Self] = &[\n{all}    ];\n\n\
         \x20   pub const fn as_str(self) -> &'static str {{\n        match self {{\n{stems}        }}\n    }}\n\n\
         \x20   pub fn from_name(name: &str) -> Option<Self> {{\n        match name {{\n{parse}            _ => None,\n        }}\n    }}\n\
         }}\n"
    )
}

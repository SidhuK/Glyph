use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn sorted_entries(directory: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        .map(|entry| entry.expect("read directory entry").path())
        .collect();
    entries.sort();
    entries
}

fn collect(directory: &Path, files: &mut Vec<PathBuf>) {
    for path in sorted_entries(directory) {
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}

fn absolute(path: &Path) -> String {
    let path = path
        .canonicalize()
        .unwrap_or_else(|error| panic!("resolve {}: {error}", path.display()));
    format!("{:?}", path.to_str().expect("asset paths are UTF-8"))
}

pub fn files(assets: &Path) -> String {
    let mut paths = Vec::new();
    collect(assets, &mut paths);
    let mut rows: Vec<(String, String)> = paths
        .iter()
        .map(|path| {
            let name = path.strip_prefix(assets).expect("asset is inside assets");
            (
                name.to_str().expect("asset names are UTF-8").to_owned(),
                absolute(path),
            )
        })
        .collect();
    rows.sort();
    let body: String = rows
        .iter()
        .map(|(name, path)| format!("    ({name:?}, include_bytes!({path})),\n"))
        .collect();
    format!("pub static FILES: &[(&str, &[u8])] = &[\n{body}];\n")
}

pub fn locales(root: &Path) -> String {
    let mut body = String::new();
    for language in sorted_entries(root) {
        if !language.is_dir() {
            continue;
        }
        let code = language.file_name().and_then(|name| name.to_str());
        let code = code.expect("locale folders are UTF-8");
        for file in sorted_entries(&language) {
            let namespace = file.file_stem().and_then(|name| name.to_str());
            let namespace = namespace.expect("locale files are UTF-8");
            let path = absolute(&file);
            body.push_str(&format!(
                "    ({code:?}, {namespace:?}, include_str!({path})),\n"
            ));
        }
    }
    format!("pub static LOCALES: &[(&str, &str, &str)] = &[\n{body}];\n")
}

pub fn manifest(path: &Path) -> String {
    format!(
        "pub static COMMAND_MANIFEST: &str = include_str!({});\n",
        absolute(path)
    )
}

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

const CODE_EXTENSIONS: [&str; 43] = [
    "action",
    "app",
    "appex",
    "applescript",
    "bash",
    "bundle",
    "command",
    "configprofile",
    "csh",
    "fileloc",
    "fish",
    "inetloc",
    "jar",
    "jnlp",
    "kext",
    "ksh",
    "mobileconfig",
    "mpkg",
    "osax",
    "pkg",
    "plugin",
    "prefpane",
    "py",
    "pyc",
    "pyw",
    "pyz",
    "qlgenerator",
    "safariextz",
    "saver",
    "scpt",
    "scptd",
    "service",
    "sh",
    "shortcut",
    "terminal",
    "tool",
    "url",
    "wdgt",
    "webloc",
    "wflow",
    "workflow",
    "xpc",
    "zsh",
];

const DOCUMENT_EXTENSIONS: [&str; 33] = [
    "aac", "avif", "bmp", "csv", "doc", "docx", "epub", "gif", "heic", "jpeg", "jpg", "key", "m4a",
    "md", "mov", "mp3", "mp4", "numbers", "odt", "pages", "pdf", "png", "ppt", "pptx", "rtf",
    "svg", "tiff", "txt", "wav", "webp", "xls", "xlsx", "zip",
];

fn has_extension(path: &Path, known: &[&str]) -> bool {
    path.extension().is_some_and(|extension| {
        let extension = extension.to_string_lossy();
        known
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
}

fn is_named_like_code(path: &Path) -> bool {
    has_extension(path, &CODE_EXTENSIONS)
}

pub fn runs_code(path: &Path) -> bool {
    let is_executable = !has_extension(path, &DOCUMENT_EXTENSIONS)
        && path
            .metadata()
            .is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0);
    let leads_to_code = || {
        path.canonicalize()
            .is_ok_and(|real| is_named_like_code(&real))
    };
    is_executable || is_named_like_code(path) || leads_to_code()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::index::TempSpace;

    #[test]
    fn files_that_run_code_are_known_by_name_bit_and_link_target() {
        let space = TempSpace::new();
        let at = |name: &str| space.path().join(name);
        for name in ["a.pdf", "a.COMMAND", "a.docx", "a.webloc", "noext", "run"] {
            fs::write(at(name), "").unwrap();
        }
        for name in ["run", "a.docx"] {
            fs::set_permissions(at(name), fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::create_dir(at("Tool.app")).unwrap();
        fs::create_dir(at("folder")).unwrap();
        symlink(at("a.COMMAND"), at("notes.pdf")).unwrap();
        for name in ["a.COMMAND", "a.webloc", "run", "Tool.app", "notes.pdf"] {
            assert!(runs_code(&at(name)), "{name}");
        }
        for name in ["a.pdf", "a.docx", "noext", "folder", "missing.pdf"] {
            assert!(!runs_code(&at(name)), "{name}");
        }
    }
}

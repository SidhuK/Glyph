use crate::rel_path::basename;

const INVALID_FOLDER_NAME_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FolderNameError {
    #[error("Folder name cannot be empty")]
    Empty,
    #[error("This folder name is reserved")]
    Reserved,
    #[error("Folder name cannot contain path separators")]
    Separator,
    #[error("Folder name contains invalid characters")]
    InvalidCharacters,
    #[error("Folder names cannot start with a dot")]
    Hidden,
    #[error("An item with this name already exists here")]
    Taken,
}

pub fn validate_folder_name<'a>(
    name: &str,
    siblings: impl IntoIterator<Item = &'a str>,
) -> Result<(), FolderNameError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(FolderNameError::Empty);
    }
    if matches!(name, "." | "..") {
        return Err(FolderNameError::Reserved);
    }
    if name.contains('/') {
        return Err(FolderNameError::Separator);
    }
    if name.contains(INVALID_FOLDER_NAME_CHARS) {
        return Err(FolderNameError::InvalidCharacters);
    }
    if name.starts_with('.') {
        return Err(FolderNameError::Hidden);
    }
    let name = name.to_lowercase();
    if siblings
        .into_iter()
        .any(|sibling| sibling.to_lowercase() == name)
    {
        return Err(FolderNameError::Taken);
    }
    Ok(())
}

pub fn space_label(space_path: Option<&str>) -> &str {
    space_path
        .filter(|path| !path.is_empty())
        .map_or("Glyph", basename)
}

pub fn folder_location_label(space_path: Option<&str>, parent_dir: &str) -> String {
    if parent_dir.is_empty() {
        let space = space_path.map_or("Space", |path| space_label(Some(path)));
        return format!("{space} (root)");
    }
    parent_dir
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

pub fn unique_sibling_file_name<'a>(
    siblings: impl IntoIterator<Item = &'a str>,
    stem: &str,
    extension: &str,
) -> String {
    let taken: Vec<String> = siblings.into_iter().map(str::to_lowercase).collect();
    std::iter::once(format!("{stem}.{extension}"))
        .chain((2..).map(|suffix| format!("{stem} {suffix}.{extension}")))
        .find(|name| !taken.contains(&name.to_lowercase()))
        .unwrap_or_default()
}

pub fn note_file_stem(title: &str) -> Option<String> {
    let stem = title.replace(['/', '\\', ':'], "-");
    let stem = stem.trim();
    let has_extension = stem
        .len()
        .checked_sub(3)
        .and_then(|start| stem.get(start..))
        .is_some_and(|extension| extension.eq_ignore_ascii_case(".md"));
    let stem = if has_extension {
        &stem[..stem.len() - 3]
    } else {
        stem
    };
    let stem = stem
        .trim_start_matches(|letter: char| letter.is_whitespace() || letter == '.')
        .trim();
    (!stem.is_empty()).then(|| stem.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_why_a_folder_name_is_refused() {
        let check = |name| validate_folder_name(name, ["Notes"]);
        assert_eq!(check(" Work "), Ok(()));
        assert_eq!(check(" "), Err(FolderNameError::Empty));
        assert_eq!(check(".."), Err(FolderNameError::Reserved));
        assert_eq!(check("a/b"), Err(FolderNameError::Separator));
        assert_eq!(check("a:b"), Err(FolderNameError::InvalidCharacters));
        assert_eq!(check(".git"), Err(FolderNameError::Hidden));
        assert_eq!(check("notes"), Err(FolderNameError::Taken));
    }

    #[test]
    fn labels_places_and_picks_free_names() {
        assert_eq!(space_label(Some("/Users/me/Vault/")), "Vault");
        assert_eq!(folder_location_label(Some("/a/Vault"), ""), "Vault (root)");
        assert_eq!(folder_location_label(None, "a/b"), "a / b");
        assert_eq!(
            unique_sibling_file_name(["untitled.md", "Untitled 2.md"], "Untitled", "md"),
            "Untitled 3.md"
        );
        assert_eq!(note_file_stem("..A/B: plan.MD"), Some("A-B- plan".into()));
        assert_eq!(note_file_stem(" . "), None);
    }
}

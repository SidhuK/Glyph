const IMAGE_EXTENSIONS: [&str; 10] = [
    "avif", "bmp", "gif", "jpeg", "jpg", "png", "svg", "tif", "tiff", "webp",
];

pub fn parent_dir(rel_path: &str) -> &str {
    rel_path.rfind('/').map_or("", |index| &rel_path[..index])
}

pub fn basename(rel_path: &str) -> &str {
    rel_path
        .split('/')
        .rfind(|part| !part.is_empty())
        .unwrap_or(rel_path)
}

pub fn split_editable_file_name(name: &str) -> (&str, &str) {
    let trimmed = name.trim();
    match trimmed.rfind('.') {
        Some(index) if index > 0 && index < trimmed.len() - 1 => trimmed.split_at(index),
        _ => (trimmed, ""),
    }
}

pub fn file_extension(path: &str) -> String {
    let name = basename(path);
    match name.rfind('.') {
        Some(index) if index > 0 && index < name.len() - 1 => name[index + 1..].to_lowercase(),
        _ => String::new(),
    }
}

pub fn is_markdown_path(rel_path: &str) -> bool {
    matches!(file_extension(rel_path).as_str(), "md" | "markdown")
}

pub fn is_excalidraw_path(rel_path: &str) -> bool {
    file_extension(rel_path) == "excalidraw"
}

pub fn is_pdf_path(rel_path: &str) -> bool {
    file_extension(rel_path) == "pdf"
}

pub fn is_image_path(rel_path: &str) -> bool {
    IMAGE_EXTENSIONS.contains(&file_extension(rel_path).as_str())
}

pub fn is_workspace_document_path(rel_path: &str) -> bool {
    is_markdown_path(rel_path) || is_excalidraw_path(rel_path) || is_pdf_path(rel_path)
}

fn has_explicit_file_extension(path: &str) -> bool {
    let extension = file_extension(path);
    !extension.contains(char::is_whitespace)
        && extension.contains(|letter: char| letter.is_ascii_alphabetic())
}

pub fn is_markdown_creatable_path(path: &str) -> bool {
    is_markdown_path(path) || !has_explicit_file_extension(path)
}

pub fn is_previewable_note_path(path: &str) -> bool {
    let without_heading = path.split('#').next().unwrap_or(path);
    let normalized = normalize_rel_path(without_heading);
    let file_name = basename(&normalized);
    !file_name.is_empty() && is_markdown_creatable_path(file_name)
}

pub fn display_name_from_path(rel_path: &str) -> &str {
    let file_name = basename(rel_path);
    if file_name.is_empty() {
        return rel_path;
    }
    if file_name.starts_with('.') {
        return file_name;
    }
    match file_name.rfind('.') {
        Some(index) if index < file_name.len() - 1 => &file_name[..index],
        _ => file_name,
    }
}

pub fn display_folder_from_path(rel_path: &str) -> String {
    let parts: Vec<&str> = rel_path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    parts
        .split_last()
        .map(|(_, folders)| folders.join(" / "))
        .unwrap_or_default()
}

pub fn normalize_rel_path(path: &str) -> String {
    path.trim()
        .replace('\u{200b}', "")
        .replace('\\', "/")
        .trim_matches('/')
        .to_string()
}

pub fn join_rel_path(segments: &[&str]) -> String {
    segments
        .iter()
        .map(|segment| normalize_rel_path(segment))
        .flat_map(|segment| {
            segment
                .split('/')
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn validate_rel_folder_path(path: &str) -> Result<(), &'static str> {
    let normalized = normalize_rel_path(path);
    if normalized.is_empty() {
        return Err("Folder path cannot be empty.");
    }
    for segment in normalized.split('/') {
        if segment.trim().is_empty() {
            return Err("Folder path cannot contain empty segments.");
        }
        if segment == ".." {
            return Err("Folder path cannot contain '..'.");
        }
        if segment.starts_with('.') {
            return Err("Folder path cannot contain hidden segments.");
        }
    }
    Ok(())
}

pub fn is_same_or_inside(path: &str, parent: &str) -> bool {
    path.strip_prefix(parent)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_simple_and_nested_folder_paths() {
        assert_eq!(validate_rel_folder_path("attachments"), Ok(()));
        assert_eq!(validate_rel_folder_path("assets/images"), Ok(()));
    }

    #[test]
    fn rejects_traversal_and_hidden_segments() {
        assert!(validate_rel_folder_path("../secret")
            .unwrap_err()
            .contains(".."));
        assert!(validate_rel_folder_path(".hidden")
            .unwrap_err()
            .contains("hidden"));
    }

    #[test]
    fn rejects_empty_paths() {
        assert!(validate_rel_folder_path("").unwrap_err().contains("empty"));
        assert!(validate_rel_folder_path("   ")
            .unwrap_err()
            .contains("empty"));
    }

    #[test]
    fn rejects_whitespace_only_segments() {
        assert!(validate_rel_folder_path("assets/ /images")
            .unwrap_err()
            .contains("empty"));
    }

    #[test]
    fn joins_normalized_path_segments() {
        assert_eq!(
            join_rel_path(&["notes", "attachments"]),
            "notes/attachments"
        );
        assert_eq!(join_rel_path(&["", "attachments"]), "attachments");
        assert_eq!(
            join_rel_path(&["notes/", "/attachments/"]),
            "notes/attachments"
        );
    }

    #[test]
    fn describes_file_names() {
        assert_eq!(split_editable_file_name(" Plan.v2.md "), ("Plan.v2", ".md"));
        assert_eq!(split_editable_file_name(".env"), (".env", ""));
        assert_eq!(display_name_from_path("Notes/Plan.md"), "Plan");
        assert_eq!(display_folder_from_path("Work/2026/Plan.md"), "Work / 2026");
        assert!(is_markdown_creatable_path("Version 1.2"));
        assert!(!is_markdown_creatable_path("photo.png"));
        assert!(is_previewable_note_path("Plan#Goals"));
        assert!(!is_same_or_inside("Workshop", "Work"));
    }
}

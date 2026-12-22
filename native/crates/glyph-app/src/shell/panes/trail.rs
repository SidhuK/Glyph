use glyph_core::rel_path::display_name_from_path;
use gpui::SharedString;

const FULL_PATH_LIMIT: usize = 4;
const TRAILING_PARTS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub label: SharedString,
    pub path: SharedString,
    pub is_file: bool,
    pub parent: Option<Box<Part>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Crumb {
    Part(Part),
    Hidden(Vec<Part>),
}

fn parts(path: &str) -> Vec<Part> {
    let segments: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let mut parts: Vec<Part> = Vec::new();
    for (index, segment) in segments.iter().enumerate() {
        let is_file = index + 1 == segments.len();
        let label = if is_file {
            display_name_from_path(segment)
        } else {
            segment
        };
        parts.push(Part {
            label: label.to_owned().into(),
            path: segments[..=index].join("/").into(),
            is_file,
            parent: parts.last().cloned().map(Box::new),
        });
    }
    parts
}

pub(super) fn trail(path: &str) -> Vec<Crumb> {
    let mut parts = parts(path);
    if parts.len() <= FULL_PATH_LIMIT {
        return parts.into_iter().map(Crumb::Part).collect();
    }
    let end = parts.split_off(parts.len() - TRAILING_PARTS);
    let hidden = parts.split_off(1);
    let mut crumbs: Vec<Crumb> = parts.into_iter().map(Crumb::Part).collect();
    crumbs.push(Crumb::Hidden(hidden));
    crumbs.extend(end.into_iter().map(Crumb::Part));
    crumbs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(path: &str) -> Vec<String> {
        trail(path)
            .into_iter()
            .map(|crumb| match crumb {
                Crumb::Part(part) => part.label.to_string(),
                Crumb::Hidden(parts) => format!("({})", parts.len()),
            })
            .collect()
    }

    #[test]
    fn long_paths_hide_their_middle() {
        assert_eq!(
            labels("Projects/Glyph/Plan.v2.md"),
            ["Projects", "Glyph", "Plan.v2"]
        );
        assert_eq!(labels("a/b/c/d/e.md"), ["a", "(2)", "d", "e"]);
    }

    #[test]
    fn parts_know_the_folder_their_chevron_browses() {
        let Some(Crumb::Part(last)) = trail("a/b/c/d/e.md").pop() else {
            panic!("the note comes last");
        };
        assert!(last.is_file);
        assert_eq!(last.parent.unwrap().path, "a/b/c/d");
    }
}

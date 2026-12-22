use markraft_core::{AttrValue, EditorState, TransactionSpec};

use super::set_attrs;
use crate::editor::{space::encoded_address, text::markdown};

fn escaped(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn resize_image(
    state: &EditorState,
    at: usize,
    width: u32,
    height: u32,
) -> Option<TransactionSpec> {
    let node = state.doc().node_at(at)?;
    if Some(node.type_id()) != markdown::types().image {
        return None;
    }
    let attr = |name: &str| {
        let value = node.attrs().get(name).and_then(AttrValue::as_str);
        value.unwrap_or_default().trim().to_owned()
    };
    let title = match attr("title") {
        title if title.is_empty() => title,
        title => format!(" title=\"{}\"", escaped(&title)),
    };
    let source = format!(
        "<img src=\"{}\" alt=\"{}\"{title} width=\"{width}\" height=\"{height}\" />",
        escaped(&encoded_address(&attr("src"))),
        escaped(&attr("alt")),
    );
    set_attrs(
        state,
        at,
        &[
            ("source", AttrValue::from(source)),
            ("width", AttrValue::from(width.to_string())),
            ("height", AttrValue::from(height.to_string())),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::edits::testing::{after, state, written};

    #[test]
    fn a_resized_image_is_written_as_a_tag_and_read_back() {
        let held = state("@Start\n\n![A \"b\"](my%20pic.png \"T\")\n");
        let sized = after(&held, resize_image(&held, 8, 320, 180));
        let tag = "<img src=\"my%20pic.png\" alt=\"A &quot;b&quot;\" title=\"T\" width=\"320\" height=\"180\" />";
        assert_eq!(written(&sized), format!("@Start\n\n{tag}"));
        let read = state(&format!("@Start\n\n{tag}\n"));
        assert_eq!(read.doc(), sized.doc());
        let again = after(&read, resize_image(&read, 8, 100, 56));
        assert!(written(&again).contains("width=\"100\" height=\"56\""));
        assert!(resize_image(&held, 1, 10, 10).is_none());
    }
}

use super::tree::Node;

pub(super) fn is_rtl(letter: char) -> bool {
    matches!(u32::from(letter),
        0x590..=0x8ff | 0xfb1d..=0xfdff | 0xfe70..=0xfefc | 0x1_0800..=0x1_0fff | 0x1_e800..=0x1_efff)
}

pub(super) fn direction(text: &str) -> Option<bool> {
    let strong = text
        .chars()
        .find(|letter| is_rtl(*letter) || letter.is_alphabetic());
    strong.map(is_rtl)
}

pub(super) fn direction_of(nodes: &[Node]) -> Option<bool> {
    nodes.iter().find_map(|node| match node {
        Node::Text(text) => direction(text),
        Node::Element(element) => direction_of(&element.children),
        Node::Picture(_) | Node::Footnote(_) => None,
    })
}

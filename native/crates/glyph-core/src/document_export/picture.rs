use std::collections::HashMap;

use super::tree::{Element, Node, Picture, Tag};
use crate::{rel_path::basename, string_enum::string_enum};

string_enum! {
    pub enum PictureFormat {
        Png => "image/png",
        Jpeg => "image/jpeg",
        Gif => "image/gif",
        Webp => "image/webp",
        Svg => "image/svg+xml",
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PictureSource {
    File { href: String, wiki_embed: bool },
    Inline(String),
    Svg(String),
    Mermaid(String),
    Formula { source: String, is_display: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportPicture {
    pub format: PictureFormat,
    pub bytes: Vec<u8>,
    pub width: f32,
    pub height: f32,
    pub below_baseline: f32,
}

pub type Pictures = HashMap<PictureSource, ExportPicture>;

pub(super) fn picture_words(picture: &Picture) -> Option<Node> {
    let code = |source: &str| Element::new(Tag::Code, vec![Node::Text(source.to_owned())]);
    match &picture.source {
        PictureSource::Mermaid(source) => {
            let code = Node::Element(code(source));
            Some(Node::Element(Element::new(Tag::Pre, vec![code])))
        }
        PictureSource::Formula { source, .. } => Some(Node::Element(code(source))),
        PictureSource::File { href, .. } if picture.alt.is_empty() => {
            Some(Node::Text(format!("[{}]", basename(href))))
        }
        _ if picture.alt.is_empty() => None,
        _ => Some(Node::Text(format!("[{}]", picture.alt))),
    }
}

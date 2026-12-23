use super::picture::PictureSource;

macro_rules! names {
    (pub enum $kind:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $kind {
            $($variant),+
        }

        impl $kind {
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }

            pub fn parse(name: &str) -> Option<Self> {
                match name {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

names! {
    pub enum Tag {
        A => "a", Abbr => "abbr", Article => "article", B => "b", Bdi => "bdi",
        Blockquote => "blockquote", Br => "br", Caption => "caption", Center => "center",
        Cite => "cite", Code => "code", Col => "col", Colgroup => "colgroup", Dd => "dd",
        Del => "del", Details => "details", Dfn => "dfn", Div => "div", Dl => "dl", Dt => "dt",
        Em => "em", Figcaption => "figcaption", Figure => "figure", Footer => "footer",
        H1 => "h1", H2 => "h2", H3 => "h3", H4 => "h4", H5 => "h5", H6 => "h6",
        Header => "header", Hr => "hr", I => "i", Input => "input", Ins => "ins", Kbd => "kbd",
        Li => "li", Main => "main", Mark => "mark", Nav => "nav", Ol => "ol", P => "p",
        Pre => "pre", Q => "q", Rp => "rp", Rt => "rt", Ruby => "ruby", S => "s",
        Samp => "samp", Section => "section", Small => "small", Span => "span",
        Strike => "strike", Strong => "strong", Style => "style", Sub => "sub",
        Summary => "summary", Sup => "sup", Table => "table", Tbody => "tbody", Td => "td",
        Tfoot => "tfoot", Th => "th", Thead => "thead", Tr => "tr", U => "u", Ul => "ul",
        Var => "var", Wbr => "wbr",
    }
}

names! {
    pub enum Name {
        Align => "align", Checked => "checked", Class => "class", Color => "data-glyph-color",
        Colspan => "colspan", Dir => "dir", Highlight => "data-glyph-highlight",
        Href => "href", Id => "id", Lang => "lang", Rowspan => "rowspan", Start => "start",
        Style => "style", Title => "title", Type => "type",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node {
    Text(String),
    Element(Element),
    Picture(Picture),
    Footnote(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Element {
    pub tag: Tag,
    pub attributes: Vec<(Name, String)>,
    pub children: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Picture {
    pub source: PictureSource,
    pub alt: String,
    pub width: Option<f32>,
    pub height: Option<f32>,
}

impl Element {
    pub fn new(tag: Tag, children: Vec<Node>) -> Self {
        let attributes = Vec::new();
        Self {
            tag,
            attributes,
            children,
        }
    }

    pub fn with(mut self, name: Name, value: impl Into<String>) -> Self {
        self.set(name, value.into());
        self
    }

    pub fn get(&self, name: Name) -> Option<&str> {
        let mut found = self.attributes.iter().filter(|(known, _)| *known == name);
        found.next().map(|(_, value)| value.as_str())
    }

    pub fn set(&mut self, name: Name, value: String) {
        self.remove(name);
        self.attributes.push((name, value));
    }

    pub fn remove(&mut self, name: Name) {
        self.attributes.retain(|(known, _)| *known != name);
    }

    pub fn elements(&self) -> impl Iterator<Item = &Self> {
        self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            _ => None,
        })
    }

    pub fn has_class(&self, wanted: &str) -> bool {
        let class = self.get(Name::Class).unwrap_or_default();
        class.split_whitespace().any(|class| class == wanted)
    }
}

pub(super) fn text_of(nodes: &[Node]) -> String {
    let mut text = String::new();
    for node in nodes {
        match node {
            Node::Text(part) => text.push_str(part),
            Node::Element(element) if element.tag == Tag::Br => text.push('\n'),
            Node::Element(element) => text.push_str(&text_of(&element.children)),
            Node::Picture(_) | Node::Footnote(_) => {}
        }
    }
    text
}

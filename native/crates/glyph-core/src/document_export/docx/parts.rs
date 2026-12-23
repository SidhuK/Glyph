use std::collections::HashMap;

use chrono::Utc;

use super::{
    super::{
        picture::{ExportPicture, PictureFormat, PictureSource},
        xml::{escape_xml, escaped, xml},
    },
    zip::ZipWriter,
};

const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006";
const WORD_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
const NAMESPACES: &str =
    "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\" \
xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" \
xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" mc:Ignorable=\"w14\"";
const STYLES: &str = include_str!("styles.xml");
const SETTINGS: &str = include_str!("settings.xml");

#[derive(Default)]
pub(super) struct Relations {
    entries: String,
    count: usize,
    known: HashMap<String, String>,
}

impl Relations {
    fn add(&mut self, kind: &str, target: &str, mode: &str) -> String {
        if let Some(id) = self.known.get(target) {
            return id.clone();
        }
        self.count += 1;
        let id = format!("rId{}", self.count);
        xml!(
            self.entries,
            "<Relationship Id=\"{id}\" Type=\"{RELATIONSHIPS}/{kind}\" Target=\""
        );
        escape_xml(target, &mut self.entries);
        xml!(self.entries, "\"{mode}/>");
        self.known.insert(target.to_owned(), id.clone());
        id
    }

    pub fn link(&mut self, address: &str) -> String {
        self.add("hyperlink", address, " TargetMode=\"External\"")
    }

    pub fn part(&mut self, kind: &str, target: &str) -> String {
        self.add(kind, target, "")
    }

    fn xml(&self) -> String {
        format!(
            "{DECLARATION}<Relationships xmlns=\"{PACKAGE}/relationships\">{}</Relationships>",
            self.entries
        )
    }
}

#[derive(Default)]
pub(super) struct Media<'a> {
    names: HashMap<&'a PictureSource, String>,
    files: Vec<(String, &'a ExportPicture)>,
}

fn extension(format: PictureFormat) -> &'static str {
    match format {
        PictureFormat::Png => "png",
        PictureFormat::Jpeg => "jpeg",
        PictureFormat::Gif => "gif",
        PictureFormat::Webp => "webp",
        PictureFormat::Svg => "svg",
    }
}

impl<'a> Media<'a> {
    pub fn name(&mut self, source: &'a PictureSource, picture: &'a ExportPicture) -> String {
        if let Some(name) = self.names.get(source) {
            return name.clone();
        }
        let number = self.files.len() + 1;
        let name = format!("media/image{number}.{}", extension(picture.format));
        self.files.push((name.clone(), picture));
        self.names.insert(source, name.clone());
        name
    }
}

pub(super) struct Story {
    pub xml: String,
    pub relations: Relations,
}

pub(super) struct Package<'a> {
    pub title: &'a str,
    pub body: Story,
    pub footnotes: Story,
    pub numbering: String,
    pub media: Media<'a>,
}

fn content_types() -> String {
    let mut out = format!("{DECLARATION}<Types xmlns=\"{PACKAGE}/content-types\">");
    for (extension, kind) in [
        (
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        ),
        ("xml", "application/xml"),
    ] {
        xml!(
            out,
            "<Default Extension=\"{extension}\" ContentType=\"{kind}\"/>"
        );
    }
    for format in PictureFormat::ALL {
        let extension = extension(*format);
        xml!(
            out,
            "<Default Extension=\"{extension}\" ContentType=\"{format}\"/>"
        );
    }
    for (part, kind) in [
        ("document", "document.main"),
        ("styles", "styles"),
        ("settings", "settings"),
        ("numbering", "numbering"),
        ("footnotes", "footnotes"),
    ] {
        xml!(
            out,
            "<Override PartName=\"/word/{part}.xml\" ContentType=\"{WORD_TYPE}.{kind}+xml\"/>"
        );
    }
    out.push_str("<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/><Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/></Types>");
    out
}

fn package_relations() -> String {
    format!(
        "{DECLARATION}<Relationships xmlns=\"{PACKAGE}/relationships\">\
         <Relationship Id=\"rId1\" Type=\"{RELATIONSHIPS}/officeDocument\" Target=\"word/document.xml\"/>\
         <Relationship Id=\"rId2\" Type=\"{PACKAGE}/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
         <Relationship Id=\"rId3\" Type=\"{RELATIONSHIPS}/extended-properties\" Target=\"docProps/app.xml\"/></Relationships>"
    )
}

fn core_properties(title: &str) -> String {
    let now = Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    format!(
        "{DECLARATION}<cp:coreProperties xmlns:cp=\"{PACKAGE}/metadata/core-properties\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title>\
         <dc:creator>Glyph</dc:creator><cp:lastModifiedBy>Glyph</cp:lastModifiedBy>\
         <dcterms:created xsi:type=\"dcterms:W3CDTF\">{now}</dcterms:created>\
         <dcterms:modified xsi:type=\"dcterms:W3CDTF\">{now}</dcterms:modified></cp:coreProperties>",
        escaped(title)
    )
}

fn app_properties() -> String {
    format!("{DECLARATION}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>Glyph</Application></Properties>")
}

fn story(root: &str, xml: &str) -> String {
    format!("{DECLARATION}<w:{root} {NAMESPACES}>{xml}</w:{root}>")
}

impl Package<'_> {
    pub fn zip(mut self) -> Result<Vec<u8>, String> {
        for part in ["styles", "settings", "numbering", "footnotes"] {
            self.body.relations.part(part, &format!("{part}.xml"));
        }
        let texts = [
            ("[Content_Types].xml", content_types()),
            ("_rels/.rels", package_relations()),
            ("docProps/core.xml", core_properties(self.title)),
            ("docProps/app.xml", app_properties()),
            ("word/document.xml", story("document", &self.body.xml)),
            ("word/_rels/document.xml.rels", self.body.relations.xml()),
            ("word/styles.xml", STYLES.to_owned()),
            ("word/settings.xml", SETTINGS.to_owned()),
            ("word/numbering.xml", story("numbering", &self.numbering)),
            (
                "word/footnotes.xml",
                story("footnotes", &self.footnotes.xml),
            ),
            (
                "word/_rels/footnotes.xml.rels",
                self.footnotes.relations.xml(),
            ),
        ];
        let mut zip = ZipWriter::default();
        for (name, text) in texts {
            zip.add(name, text.as_bytes())?;
        }
        for (name, picture) in self.media.files {
            zip.add(&format!("word/{name}"), &picture.bytes)?;
        }
        zip.finish()
    }
}

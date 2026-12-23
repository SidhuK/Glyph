use std::io::Cursor;

use glyph_core::api::{ExportDocument, PictureFormat, PictureSource};
use gpui::TestAppContext;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};

use crate::{export::pictures::Pages, shell::testing::OpenedSpace};

fn photo(format: ImageFormat) -> Vec<u8> {
    let image = RgbImage::from_pixel(8, 4, Rgb([200, 40, 40]));
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::from(image)
        .write_to(&mut bytes, format)
        .unwrap();
    bytes.into_inner()
}

fn turned() -> Vec<u8> {
    let mut bytes = photo(ImageFormat::Jpeg);
    let tiff = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let mut exif = vec![0xff, 0xe1, 0, (tiff.len() + 8) as u8];
    exif.extend(b"Exif\0\0");
    exif.extend(tiff);
    bytes.splice(2..2, exif);
    bytes
}

#[test]
fn word_is_given_only_kinds_it_can_show() {
    let shown = |pages: Pages, bytes| {
        let photo = pages.photo(bytes).unwrap();
        (photo.format, photo.width, photo.height)
    };
    let webp = photo(ImageFormat::WebP);
    assert_eq!(
        shown(Pages::Word, webp.clone()),
        (PictureFormat::Png, 8., 4.)
    );
    assert_eq!(shown(Pages::Print, webp), (PictureFormat::Webp, 8., 4.));
    let bitmap = photo(ImageFormat::Bmp);
    assert_eq!(shown(Pages::Print, bitmap), (PictureFormat::Png, 8., 4.));
    let svg = b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"30\" height=\"20\"/>";
    assert_eq!(
        shown(Pages::Word, svg.to_vec()),
        (PictureFormat::Png, 30., 20.)
    );
    assert_eq!(
        shown(Pages::Print, svg.to_vec()),
        (PictureFormat::Svg, 30., 20.)
    );
    assert!(Pages::Word.photo(b"not a picture".to_vec()).is_err());
}

#[test]
fn photos_are_stored_as_they_are_unless_they_lie_on_their_side() {
    let jpeg = photo(ImageFormat::Jpeg);
    assert_eq!(Pages::Word.photo(jpeg.clone()).unwrap().bytes, jpeg);
    let upright = Pages::Word.photo(turned()).unwrap();
    assert_eq!((upright.width, upright.height), (4., 8.));
    assert_eq!(upright.format, PictureFormat::Jpeg);
    assert_eq!(Pages::Print.photo(turned()).unwrap().bytes, turned());
}

#[test]
fn formulas_sit_on_the_line_and_diagrams_are_drawn() {
    for (pages, format) in [
        (Pages::Print, PictureFormat::Svg),
        (Pages::Word, PictureFormat::Png),
    ] {
        let formula = pages.formula("\\frac{a}{b}", false).unwrap();
        assert_eq!(formula.format, format);
        assert!(formula.below_baseline > 0. && formula.below_baseline < formula.height);
        let diagram = pages.diagram("graph TD\n A[Write] --> B").unwrap();
        assert_eq!(diagram.format, format);
        assert!(diagram.width > 20.);
        assert!(pages.diagram("nothing").is_err() && pages.formula("\\frac{", false).is_err());
    }
}

#[gpui::test]
fn only_pictures_of_the_space_are_read(cx: &mut TestAppContext) {
    let space = OpenedSpace::with(&[("Notes/a.md", ""), ("Notes/inside.svg", SVG)], cx);
    let outside = space.context.absolute("../outside.svg");
    std::fs::write(&outside, SVG).unwrap();
    std::os::unix::fs::symlink(&outside, space.context.absolute("Notes/link.svg")).unwrap();
    std::fs::write(space.context.absolute(".hidden.svg"), SVG).unwrap();
    let markdown = format!(
        "![](inside.svg) ![](../../outside.svg) ![]({0}) ![](file://{0}) ![](link.svg) ![](../.hidden.svg) ![[inside.svg]]",
        outside.display()
    );
    let document = ExportDocument::read(&markdown, "Notes/a.md").unwrap();
    let access = space.context.access();
    let pictures = Pages::Print
        .pictures(&document, "Notes/a.md", &access)
        .unwrap();
    std::fs::remove_file(&outside).unwrap();
    let mut found: Vec<bool> = pictures
        .keys()
        .map(|source| match source {
            PictureSource::File { href, wiki_embed } => {
                assert_eq!(href, "inside.svg");
                *wiki_embed
            }
            _ => panic!("{source:?}"),
        })
        .collect();
    found.sort_unstable();
    assert_eq!(found, [false, true]);
}

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"30\" height=\"20\"/>";

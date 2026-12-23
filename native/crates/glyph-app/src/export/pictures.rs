use std::io::Cursor;

use glyph_core::api::{
    ExportDocument, ExportPicture, ImageSourceRequest, PictureFormat, PictureSource, Pictures,
    space_read_image, space_resolve_image_sources_batch,
};
use image::{
    DynamicImage, ImageDecoder as _, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder,
    metadata::Orientation,
};

use crate::{shell::SpaceAccess, web_picture::inline_picture};

const JPEG_QUALITY: u8 = 92;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pages {
    Print,
    Word,
}

fn kept_format(pages: Pages, format: ImageFormat) -> Option<PictureFormat> {
    match format {
        ImageFormat::Png => Some(PictureFormat::Png),
        ImageFormat::Jpeg => Some(PictureFormat::Jpeg),
        ImageFormat::Gif => Some(PictureFormat::Gif),
        ImageFormat::WebP if pages == Pages::Print => Some(PictureFormat::Webp),
        _ => None,
    }
}

fn written(image: &DynamicImage, format: PictureFormat) -> Result<Vec<u8>, String> {
    let mut bytes = Cursor::new(Vec::new());
    let result = match format {
        PictureFormat::Jpeg => {
            image.write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY))
        }
        _ => image.write_to(&mut bytes, ImageFormat::Png),
    };
    result.map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

fn is_drawing(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(1024)];
    let text = String::from_utf8_lossy(start);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    text.starts_with("<svg")
        || (text.starts_with('<') && bytes.windows(4).any(|part| part == b"<svg"))
}

impl Pages {
    pub fn photo(self, bytes: Vec<u8>) -> Result<ExportPicture, String> {
        if is_drawing(&bytes) {
            let source = String::from_utf8(bytes).map_err(|error| error.to_string())?;
            return self.svg(&source);
        }
        let reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format();
        let reader = reader.map_err(|error| error.to_string())?;
        let found = reader.format().ok_or("the image has an unknown format")?;
        let mut decoder = reader.into_decoder().map_err(|error| error.to_string())?;
        let turn = decoder.orientation().map_err(|error| error.to_string())?;
        let (width, height) = decoder.dimensions();
        let kept = kept_format(self, found);
        let is_upright = turn == Orientation::NoTransforms || self == Self::Print;
        if let Some(format) = kept.filter(|_| is_upright) {
            drop(decoder);
            return Ok(photo(format, bytes, (width, height)));
        }
        let mut image = DynamicImage::from_decoder(decoder).map_err(|error| error.to_string())?;
        image.apply_orientation(turn);
        let format = kept.filter(|kept| *kept == PictureFormat::Jpeg);
        let format = format.unwrap_or(PictureFormat::Png);
        let size = (image.width(), image.height());
        Ok(photo(format, written(&image, format)?, size))
    }

    fn picture(
        self,
        source: &PictureSource,
        path: Option<&str>,
        access: &SpaceAccess,
    ) -> Result<ExportPicture, String> {
        match source {
            PictureSource::File { .. } => {
                let path = path.ok_or("the image is not in the space")?;
                let image = space_read_image(&access.core, &access.window, path, None)?;
                self.photo(image.bytes)
            }
            PictureSource::Inline(data) => self.photo(inline_picture(data)?),
            PictureSource::Svg(source) => self.svg(source),
            PictureSource::Mermaid(source) => self.diagram(source),
            PictureSource::Formula { source, is_display } => self.formula(source, *is_display),
        }
    }

    pub fn pictures(
        self,
        document: &ExportDocument,
        note: &str,
        access: &SpaceAccess,
    ) -> Result<Pictures, String> {
        let sources = document.picture_sources();
        let requests = sources.iter().filter_map(|source| match source {
            PictureSource::File { href, wiki_embed } => Some(ImageSourceRequest {
                href: href.clone(),
                wiki_embed: *wiki_embed,
            }),
            _ => None,
        });
        let paths = space_resolve_image_sources_batch(
            &access.core,
            &access.window,
            access.space.to_string(),
            note.to_owned(),
            requests.collect(),
        )?;
        let mut paths = paths.into_iter();
        let mut pictures = Pictures::new();
        for source in sources {
            let path = match source {
                PictureSource::File { .. } => paths.next().flatten(),
                _ => None,
            };
            match self.picture(&source, path.as_deref(), access) {
                Ok(picture) => {
                    pictures.insert(source, picture);
                }
                Err(error) => {
                    tracing::warn!(%error, "a picture is exported as its name");
                }
            }
        }
        Ok(pictures)
    }
}

fn photo(format: PictureFormat, bytes: Vec<u8>, (width, height): (u32, u32)) -> ExportPicture {
    ExportPicture {
        format,
        bytes,
        width: width as f32,
        height: height as f32,
        below_baseline: 0.,
    }
}

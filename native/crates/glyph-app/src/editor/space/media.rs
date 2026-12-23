use std::{fs::File, io::Read as _, path::PathBuf};

use glyph_core::api::{ImageSourceRequest, space_resolve_image_sources_batch};
use markraft_gpui::MAX_IMAGE_BYTES;

use super::NoteSpace;
use crate::{
    editor::{Drawing, is_drawing},
    web_picture::{fetch_picture, inline_picture, is_remote},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PictureSource {
    pub href: String,
    pub embed: bool,
}

fn without_file_access(picture: Vec<u8>) -> Vec<u8> {
    if !is_drawing(&picture) {
        return picture;
    }
    match Drawing::read(&String::from_utf8_lossy(&picture), gpui::black()) {
        Ok(drawing) => drawing.outlined().into_bytes(),
        Err(error) => {
            tracing::warn!(%error, "a drawing in the note could not be read");
            Vec::new()
        }
    }
}

impl NoteSpace {
    pub fn picture(&self, source: &str) -> Result<Vec<u8>, String> {
        self.picture_bytes(source).map(without_file_access)
    }

    fn picture_bytes(&self, source: &str) -> Result<Vec<u8>, String> {
        if is_remote(source) {
            let address = match source.strip_prefix("//") {
                Some(rest) => format!("https://{rest}"),
                None => source.to_owned(),
            };
            return fetch_picture(&self.core, &address);
        }
        if let Some(data) = source.strip_prefix("data:") {
            return inline_picture(data);
        }
        let candidates = [false, true].map(|embed| PictureSource {
            href: source.to_owned(),
            embed,
        });
        let found = self.resolve_pictures(candidates.to_vec())?;
        let path = found.into_iter().flatten().next();
        let path = path.ok_or_else(|| format!("{source} was not found"))?;
        let mut bytes = Vec::new();
        File::open(&path)
            .and_then(|file| file.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(bytes)
    }

    pub fn resolve_pictures(
        &self,
        sources: Vec<PictureSource>,
    ) -> Result<Vec<Option<PathBuf>>, String> {
        let requests = sources.into_iter().map(|source| ImageSourceRequest {
            href: source.href,
            wiki_embed: source.embed,
        });
        let found = space_resolve_image_sources_batch(
            &self.core,
            &self.window,
            self.root.to_string_lossy().into_owned(),
            self.path.to_string(),
            requests.collect(),
        )?;
        let paths = found
            .into_iter()
            .map(|path| path.map(|path| self.root.join(path)));
        Ok(paths.collect())
    }
}

#[cfg(test)]
mod tests {
    use super::without_file_access;

    #[test]
    fn a_drawing_reads_no_other_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("other.svg");
        let rect = "<rect width='4' height='4' fill='#ff0000'/>";
        let svg = |inside: &str| {
            format!(
                "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='9' height='4'>{inside}</svg>"
            )
        };
        std::fs::write(&file, svg(rect)).unwrap();
        let image = format!(
            "<image width='4' height='4' xlink:href='{}'/>",
            file.display()
        );
        let kept = |inside: &str| {
            String::from_utf8(without_file_access(svg(inside).into_bytes())).unwrap()
        };
        assert!(kept(rect).contains("#ff0000"));
        let safe = kept(&image);
        assert!(safe.contains("width=\"9\"") && !safe.contains("image"));
        let marked = format!("\u{feff} {}", svg(&image));
        let safe = without_file_access(marked.into_bytes());
        assert!(!String::from_utf8(safe).unwrap().contains("image"));
        assert_eq!(without_file_access(b"\x89PNG".to_vec()), b"\x89PNG");
    }
}

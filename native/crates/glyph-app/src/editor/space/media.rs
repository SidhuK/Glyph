use std::path::PathBuf;

use base64::Engine as _;
use glyph_core::{
    api::{
        ImageSourceRequest, space_import_images, space_resolve_image_sources_batch,
        space_save_pasted_image,
    },
    attachment_storage::attachment_target_dir,
};

use super::{
    NoteSpace,
    remote::{fetch_picture, is_remote},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PictureSource {
    pub href: String,
    pub embed: bool,
}

fn inline_picture(data: &str) -> Result<Vec<u8>, String> {
    let (kind, body) = data.split_once(',').ok_or("the image has no data")?;
    if kind.ends_with(";base64") {
        let engine = base64::engine::general_purpose::STANDARD;
        return engine.decode(body).map_err(|error| error.to_string());
    }
    let decoded = percent_encoding::percent_decode_str(body);
    Ok(decoded.collect())
}

impl NoteSpace {
    pub fn picture(&self, source: &str) -> Result<Vec<u8>, String> {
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
        std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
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

    fn attachment_dir(&self) -> String {
        let settings = self.settings().editor;
        attachment_target_dir(
            settings.attachment_storage_mode,
            Some(&settings.attachment_folder),
            &self.path,
        )
    }

    pub fn save_picture(
        &self,
        mime: &str,
        bytes: &[u8],
        name: Option<String>,
    ) -> Result<String, String> {
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        let saved = space_save_pasted_image(
            &self.core,
            &self.window,
            self.path.to_string(),
            self.attachment_dir(),
            format!("data:{mime};base64,{data}"),
            name,
        )?;
        Ok(saved.href)
    }

    pub fn import_pictures(&self, files: Vec<PathBuf>) -> Result<Vec<String>, String> {
        let files = files
            .into_iter()
            .map(|file| file.to_string_lossy().into_owned());
        let saved = space_import_images(
            &self.core,
            &self.window,
            self.path.to_string(),
            self.attachment_dir(),
            files.collect(),
        )?;
        Ok(saved.into_iter().map(|image| image.href).collect())
    }
}

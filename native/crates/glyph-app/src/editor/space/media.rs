use std::path::PathBuf;

use base64::Engine as _;
use glyph_core::{
    api::{
        ImageSourceRequest, space_resolve_image_sources_batch,
    },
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
}

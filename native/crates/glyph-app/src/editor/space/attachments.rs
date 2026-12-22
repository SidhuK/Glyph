use std::{
    borrow::Cow,
    path::{Path, PathBuf},
};

use base64::Engine as _;
use glyph_core::{
    api::{space_import_images, space_save_pasted_image},
    attachment_storage::attachment_target_dir,
    rel_path::{is_image_path, normalize_rel_path},
    space_fs::{helpers::deny_hidden_rel_path, read_write::pasted_image::write_or_reuse_asset},
};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};

use super::NoteSpace;

const ADDRESS: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'%')
    .add(b'(')
    .add(b')')
    .add(b'<')
    .add(b'>')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    pub name: String,
    pub href: String,
    pub picture: bool,
}

pub fn encoded_address(href: &str) -> String {
    let plain = percent_decode_str(href)
        .decode_utf8()
        .unwrap_or(Cow::Borrowed(href));
    utf8_percent_encode(&plain, ADDRESS).to_string()
}

impl Attachment {
    fn new(asset: &str, href: String, picture: bool) -> Self {
        Self {
            name: asset.rsplit('/').next().unwrap_or(asset).to_owned(),
            href,
            picture,
        }
    }

    pub fn to_markdown(&self) -> String {
        let name = self.name.replace(['[', ']'], " ");
        let href = encoded_address(&self.href);
        let mark = if self.picture { "!" } else { "" };
        format!("{mark}[{name}]({href})")
    }
}

fn href_from(note: &str, asset: &str) -> String {
    let mut from: Vec<&str> = note.split('/').collect();
    from.pop();
    let to: Vec<&str> = asset.split('/').collect();
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts = vec![".."; from.len() - shared];
    parts.extend(&to[shared..]);
    parts.join("/")
}

impl NoteSpace {
    fn attachment_dir(&self) -> String {
        let settings = self.settings().editor;
        attachment_target_dir(
            settings.attachment_storage_mode,
            Some(&settings.attachment_folder),
            self.path(),
        )
    }

    pub fn save_picture(
        &self,
        mime: &str,
        bytes: &[u8],
        name: Option<String>,
    ) -> Result<Attachment, String> {
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        let saved = space_save_pasted_image(
            self.core(),
            self.window(),
            self.path().to_owned(),
            self.attachment_dir(),
            format!("data:{mime};base64,{data}"),
            name,
        )?;
        Ok(Attachment::new(&saved.asset_rel_path, saved.href, true))
    }

    pub fn attach_pictures(&self, files: Vec<PathBuf>) -> Result<Vec<Attachment>, String> {
        let files = files
            .into_iter()
            .map(|file| file.to_string_lossy().into_owned());
        let saved = space_import_images(
            self.core(),
            self.window(),
            self.path().to_owned(),
            self.attachment_dir(),
            files.collect(),
        )?;
        let attached = saved
            .into_iter()
            .map(|image| Attachment::new(&image.asset_rel_path, image.href, true));
        Ok(attached.collect())
    }

    pub fn attach_files(&self, files: Vec<PathBuf>) -> Result<Vec<Attachment>, String> {
        files.iter().try_fold(Vec::new(), |mut attached, file| {
            if is_image_path(&file.to_string_lossy()) {
                attached.extend(self.attach_pictures(vec![file.clone()])?);
            } else {
                attached.push(self.attach_file(file)?);
            }
            Ok(attached)
        })
    }

    fn attach_file(&self, file: &Path) -> Result<Attachment, String> {
        if let Ok(inside) = file.strip_prefix(self.root()) {
            let inside = normalize_rel_path(&inside.to_string_lossy());
            if file.is_file() {
                let href = href_from(self.path(), &inside);
                return Ok(Attachment::new(&inside, href, false));
            }
        }
        let shown = file.display();
        let name = file.file_name().and_then(|name| name.to_str());
        let name = name.ok_or_else(|| format!("{shown} has no usable name"))?;
        if !file.is_file() {
            return Err(format!("{shown} is not a file"));
        }
        let folder = PathBuf::from(normalize_rel_path(&self.attachment_dir()));
        deny_hidden_rel_path(&folder)?;
        deny_hidden_rel_path(Path::new(name))?;
        let bytes = std::fs::read(file).map_err(|error| format!("{shown}: {error}"))?;
        let saved = write_or_reuse_asset(self.root(), &folder, name, &bytes)?;
        let saved = normalize_rel_path(&saved.to_string_lossy());
        let href = href_from(self.path(), &saved);
        Ok(Attachment::new(&saved, href, false))
    }
}

#[cfg(test)]
mod tests {
    use super::{Attachment, href_from};

    #[test]
    fn an_attachment_is_linked_from_the_note() {
        assert_eq!(href_from("a/b.md", "assets/x.pdf"), "../assets/x.pdf");
        assert_eq!(href_from("b.md", "assets/x.pdf"), "assets/x.pdf");
        assert_eq!(href_from("a/b.md", "a/x.pdf"), "x.pdf");
        let file = Attachment::new("a/My plan.pdf", "My plan.pdf".to_owned(), false);
        assert_eq!(file.to_markdown(), "[My plan.pdf](My%20plan.pdf)");
        let picture = Attachment::new("a/x.png", "x.png".to_owned(), true);
        assert_eq!(picture.to_markdown(), "![x.png](x.png)");
    }
}

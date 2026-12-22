use crate::rel_path::file_extension;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    Markdown,
    Canvas,
    Image,
    Video,
    Audio,
    Archive,
    Code,
    Json,
    Csv,
    Spreadsheet,
    Presentation,
    Html,
    Styles,
    Xml,
    Database,
    Executable,
    Design,
    Security,
    Config,
    Text,
    Pdf,
    Document,
    Other,
}

impl FileKind {
    pub fn of(rel_path: &str) -> Self {
        match file_extension(rel_path).as_str() {
            "md" | "mdx" | "markdown" => Self::Markdown,
            "excalidraw" => Self::Canvas,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "avif" | "heic" => {
                Self::Image
            }
            "mp4" | "avi" | "mov" | "webm" | "mkv" => Self::Video,
            "mp3" | "wav" | "ogg" | "flac" | "m4a" => Self::Audio,
            "zip" | "tar" | "gz" | "rar" | "7z" => Self::Archive,
            "js" | "jsx" | "ts" | "tsx" | "vue" | "svelte" => Self::Code,
            "json" => Self::Json,
            "csv" => Self::Csv,
            "xlsx" | "xls" => Self::Spreadsheet,
            "ppt" | "pptx" | "key" => Self::Presentation,
            "html" | "htm" => Self::Html,
            "css" | "scss" | "less" => Self::Styles,
            "xml" => Self::Xml,
            "sql" | "db" | "sqlite" => Self::Database,
            "exe" | "bin" | "app" | "deb" | "rpm" => Self::Executable,
            "psd" | "ai" | "sketch" | "fig" => Self::Design,
            "lock" | "pem" | "crt" | "p12" => Self::Security,
            "yaml" | "yml" | "toml" | "ini" | "env" => Self::Config,
            "txt" | "log" | "readme" => Self::Text,
            "pdf" => Self::Pdf,
            "doc" | "docx" | "rtf" => Self::Document,
            _ => Self::Other,
        }
    }

    pub fn label(self, rel_path: &str) -> String {
        let label = match self {
            Self::Image | Self::Text | Self::Document => return file_extension(rel_path),
            Self::Markdown => "markdown",
            Self::Canvas => "canvas",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Archive => "archive",
            Self::Code => "code",
            Self::Json => "json",
            Self::Csv => "csv",
            Self::Spreadsheet => "spreadsheet",
            Self::Presentation => "presentation",
            Self::Html => "html",
            Self::Styles => "styles",
            Self::Xml => "xml",
            Self::Database => "database",
            Self::Executable => "executable",
            Self::Design => "design",
            Self::Security => "security",
            Self::Config => "config",
            Self::Pdf => "pdf",
            Self::Other => "file",
        };
        label.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_files_by_extension() {
        let label = |path| FileKind::of(path).label(path);
        assert_eq!(label("a/Plan.MD"), "markdown");
        assert_eq!(label("a/photo.JPG"), "jpg");
        assert_eq!(label("a/plan.docx"), "docx");
        assert_eq!(label("a/board.excalidraw"), "canvas");
        assert_eq!(label("a/Makefile"), "file");
    }
}

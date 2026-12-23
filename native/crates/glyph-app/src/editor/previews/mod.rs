mod canvas;
mod drawing;
mod live;
mod mermaid;
mod page;
mod viewer;

use gpui::SharedString;

use crate::t;

pub use canvas::{CANVAS_CONTEXT, Canvas, CanvasEvent, MERMAID_HEIGHT};
pub use drawing::{Drawing, MeasuredFont, font_for, is_drawing};
#[cfg(target_os = "macos")]
pub use live::LivePage;
pub use mermaid::{Palette as DiagramPalette, draw as draw_diagram};
pub use page::{page_markdown, runs_code};
pub use viewer::open_viewer;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PreviewKind {
    Mermaid,
    Html,
    Svg,
}

impl PreviewKind {
    pub fn of(language: &str) -> Option<Self> {
        match language.trim().to_ascii_lowercase().as_str() {
            "mermaid" => Some(Self::Mermaid),
            "html" => Some(Self::Html),
            "svg" => Some(Self::Svg),
            _ => None,
        }
    }

    pub fn edit_label(self) -> SharedString {
        match self {
            Self::Mermaid => t!("editor:codeBlock.editMermaid"),
            Self::Html => t!("editor:codeBlock.editHtml"),
            Self::Svg => t!("editor:codeBlock.editSvg"),
        }
    }
}

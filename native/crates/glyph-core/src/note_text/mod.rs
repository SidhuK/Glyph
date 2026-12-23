pub(crate) mod backrefs;
pub mod code_fence;
pub mod diff;
mod diff_words;
pub mod extract;
pub mod headings;
pub mod images;
pub mod markdown_paste;
pub mod preview;
pub mod preview_lines;
#[cfg(test)]
mod tests;
pub mod wiki_link;

pub use diff::{parse_note_diff, DiffBlock, DiffRowKind, NoteDiff, NoteDiffRow};
pub use diff_words::{diff_words, DiffSegment, DiffSegmentKind};
pub use images::{first_image_ref, note_thumbnails, NoteImageRef, NoteThumbnail};
pub use preview::{
    count_words, inline_markdown_text, join_yaml_frontmatter, markdown_preview_snippet,
    note_preview_content, split_yaml_frontmatter,
};

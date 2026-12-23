use glyph_core::note_text::preview_lines::{PreviewLine, PreviewLineKind};
use gpui::{IndentAdjustment, LineFragment, LineWrapper, Pixels, SharedString};

const ELLIPSIS: char = '…';

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ShownLine {
    pub kind: PreviewLineKind,
    pub text: SharedString,
}

pub(super) struct Wrappers<'a> {
    pub body: &'a mut LineWrapper,
    pub heading: &'a mut LineWrapper,
}

fn wrap(text: &str, width: Pixels, wrapper: &mut LineWrapper) -> Vec<usize> {
    let fragments = [LineFragment::text(text)];
    let breaks = wrapper.wrap_line(&fragments, width, IndentAdjustment::NoIndent);
    breaks.map(|boundary| boundary.ix).collect()
}

pub(super) fn shown_lines(
    lines: &[PreviewLine],
    limit: usize,
    width: Pixels,
    wrappers: &mut Wrappers<'_>,
) -> Vec<ShownLine> {
    let mut shown = Vec::with_capacity(limit);
    for (index, line) in lines.iter().enumerate() {
        let wrapper = match line.kind {
            PreviewLineKind::Heading => &mut *wrappers.heading,
            _ => &mut *wrappers.body,
        };
        let breaks = wrap(&line.text, width, wrapper);
        let mut start = 0;
        for end in breaks.into_iter().chain([line.text.len()]) {
            let is_last = shown.len() + 1 == limit;
            let is_cut = is_last && (end < line.text.len() || index + 1 < lines.len());
            let mut text = line.text[start..end].trim_end().to_owned();
            if is_cut {
                text.push(ELLIPSIS);
            }
            shown.push(ShownLine {
                kind: line.kind,
                text: text.into(),
            });
            if is_last {
                return shown;
            }
            start = end;
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use glyph_core::note_text::preview_lines::preview_lines;
    use gpui::{TestAppContext, font, px};

    use super::*;

    #[gpui::test]
    fn a_preview_ends_in_an_ellipsis_only_when_it_is_cut(cx: &mut TestAppContext) {
        let text = cx.update(|cx| cx.text_system().clone());
        let mut body = text.line_wrapper(font("Geist"), px(13.));
        let mut heading = text.line_wrapper(font("Geist"), px(13.));
        let mut lines = |preview: &str, limit| -> Vec<String> {
            let mut wrappers = Wrappers {
                body: &mut body,
                heading: &mut heading,
            };
            let lines = preview_lines(preview);
            shown_lines(&lines, limit, px(10_000.), &mut wrappers)
                .into_iter()
                .map(|line| line.text.to_string())
                .collect()
        };
        assert_eq!(lines("# One\n\nTwo", 2), ["One", "Two"]);
        assert_eq!(lines("# One\n\nTwo\n\nThree", 2), ["One", "Two…"]);
        assert!(lines("", 2).is_empty());
    }
}

use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui::{App, Font, FontFeatures, FontWeight, Pixels, SharedString, TextRun, Window, px};

use crate::theme::ActiveTheme as _;

fn run_of(text: &str, weight: FontWeight, window: &Window, cx: &App) -> TextRun {
    let theme = cx.theme();
    TextRun {
        len: text.len(),
        font: Font {
            family: theme.fonts.ui.clone(),
            weight,
            ..window.text_style().font()
        },
        color: theme.colors.text_primary,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

pub fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

pub fn text_width(
    text: &str,
    size: Pixels,
    weight: FontWeight,
    window: &Window,
    cx: &App,
) -> Pixels {
    let text = SharedString::from(one_line(text));
    let run = run_of(&text, weight, window, cx);
    let line = window.text_system().shape_line(text, size, &[run], None);
    line.width.ceil()
}

type LineKey = (SharedString, u32);

#[derive(Default)]
pub struct TitleLines {
    size: Pixels,
    counts: RefCell<HashMap<LineKey, usize>>,
}

impl TitleLines {
    pub fn fit(&mut self, size: Pixels) {
        if self.size != size {
            self.size = size;
            self.counts.get_mut().clear();
        }
    }

    pub fn count(&self, text: &SharedString, width: Pixels, window: &Window, cx: &App) -> usize {
        let key = (text.clone(), width.as_f32().to_bits());
        if let Some(count) = self.counts.borrow().get(&key) {
            return *count;
        }
        let run = run_of(text, FontWeight::MEDIUM, window, cx);
        let width = Some(width.max(px(1.)));
        let shaped = window
            .text_system()
            .shape_text(text.clone(), self.size, &[run], width, None);
        let count = shaped.map_or(1, |lines| {
            lines
                .iter()
                .map(|line| line.wrap_boundaries().len() + 1)
                .sum()
        });
        self.counts.borrow_mut().insert(key, count);
        count
    }
}

pub fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

use std::{collections::HashMap, time::Duration};

use gpui::{
    App, ElementId, IntoElement, Pixels, RenderOnce, SharedString, TextRun, Window, div,
    prelude::*, px,
};

use super::presence;
use crate::theme::motion::Curve;

const MORPH: Duration = Duration::from_millis(420);
const SINK: f32 = 2.;

type Place = (char, Pixels);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Letter {
    char: char,
    from: Option<Pixels>,
    to: Option<Pixels>,
}

#[derive(IntoElement)]
pub struct MorphText {
    id: ElementId,
    from: SharedString,
    to: SharedString,
}

impl MorphText {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>) -> Self {
        let (from, to) = (from.into(), to.into());
        Self {
            id: SharedString::from(format!("morph-{from}-{to}")).into(),
            from,
            to,
        }
    }
}

fn numbered(places: &[Place]) -> impl Iterator<Item = ((char, usize), Pixels)> {
    let mut seen: HashMap<char, usize> = HashMap::new();
    places.iter().map(move |(char, x)| {
        let count = seen.entry(*char).or_default();
        *count += 1;
        ((*char, *count), *x)
    })
}

fn letters(from: &[Place], to: &[Place]) -> Vec<Letter> {
    let mut old: HashMap<(char, usize), Pixels> = numbered(from).collect();
    let mut letters: Vec<Letter> = numbered(to)
        .map(|(key, x)| Letter {
            char: key.0,
            from: old.remove(&key),
            to: Some(x),
        })
        .collect();
    letters.extend(numbered(from).filter_map(|(key, _)| {
        Some(Letter {
            char: key.0,
            from: Some(old.remove(&key)?),
            to: None,
        })
    }));
    letters
}

fn places(text: &SharedString, window: &Window) -> Vec<Place> {
    let style = window.text_style();
    let size = style.font_size.to_pixels(window.rem_size());
    let run = TextRun {
        len: text.len(),
        font: style.font(),
        color: style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text.clone(), size, &[run], None);
    text.char_indices()
        .map(|(index, char)| (char, line.x_for_index(index)))
        .collect()
}

impl RenderOnce for MorphText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let motion = (MORPH, Curve::Morph);
        let shown = presence(self.id, true, motion, motion, window, cx);
        let label = div().min_w_0().truncate().child(self.to.clone());
        if shown >= 1. {
            return label;
        }
        let letters = letters(&places(&self.from, window), &places(&self.to, window));
        let letters = letters.into_iter().map(|letter| {
            let (x, y, opacity) = match (letter.from, letter.to) {
                (Some(from), Some(to)) => (from + (to - from) * shown, 0., 1.),
                (Some(from), None) => (from, SINK * shown, 1. - shown),
                (None, to) => (to.unwrap_or_default(), 0., shown),
            };
            div()
                .absolute()
                .left(x)
                .top(px(y))
                .opacity(opacity)
                .child(SharedString::from(letter.char.to_string()))
        });
        div()
            .relative()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(label.opacity(0.))
            .children(letters)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_both_names_share_travel_and_the_others_come_and_go() {
        let from = [('a', px(0.)), ('b', px(8.))];
        let to = [('b', px(0.)), ('a', px(8.)), ('a', px(16.))];
        let letter = |char, from: Option<f32>, to: Option<f32>| Letter {
            char,
            from: from.map(px),
            to: to.map(px),
        };
        assert_eq!(
            letters(&from, &to),
            [
                letter('b', Some(8.), Some(0.)),
                letter('a', Some(0.), Some(8.)),
                letter('a', None, Some(16.)),
            ]
        );
        assert_eq!(letters(&from, &[]).len(), 2);
    }
}

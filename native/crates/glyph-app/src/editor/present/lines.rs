use gpui::{FontFeatures, FontWeight, Hsla, Pixels, SharedString, px};
use markraft_core::{
    kind::DocTypes,
    projection::{Line, Projection, RunContent},
};
use markraft_gpui::{Label, LineLook, TextLook};

use super::{
    blocks::{BlockKind, CalloutKind, TASK_NUMBER_WIDTH, text_attr},
    boxes::{callout_accent, item_level},
    flow::{FlowLine, Level, Tint},
    html::HtmlBlock,
    ink::InkColors,
    metrics::{FOOTNOTE_SCALE, Metrics, RAIL_GAP, leading},
};
use crate::{
    editor::languages::language_label,
    theme::{
        Theme,
        color::{fade, mix},
    },
    ui::tabular,
};

const DONE_STRIKE: f32 = 72.;
const CODE_SCALE: f32 = 0.875;
const CODE_LEADING: f32 = 1.55;
const CALLOUT_ICON_SPACE: f32 = 1.5;

pub struct LineRules<'a> {
    pub theme: &'a Theme,
    pub metrics: &'a Metrics,
    pub types: &'a DocTypes,
    pub projection: &'a Projection,
    pub bare: bool,
}

pub fn tint_ink(theme: &Theme, tint: Tint) -> Hsla {
    let colors = &theme.colors;
    match tint {
        Tint::Body => colors.editor_body_color,
        Tint::Quiet => colors.text_secondary,
        Tint::Faded => colors.text_tertiary,
    }
}

fn strike_ink(theme: &Theme, share: f32) -> Hsla {
    let colors = &theme.colors;
    mix(colors.text_tertiary, share, colors.bg_primary)
}

pub(super) fn task_ink(theme: &Theme) -> InkColors {
    InkColors {
        open: tint_ink(theme, Tint::Body),
        closed: tint_ink(theme, Tint::Faded),
        strike: strike_ink(theme, DONE_STRIKE),
    }
}

fn starts_with_tag(line: &Line) -> bool {
    line.runs().first().is_some_and(
        |run| matches!(&run.content, RunContent::Text(text) if text.trim_start().starts_with('<')),
    )
}

impl LineRules<'_> {
    fn ink(&self, tint: Tint) -> Hsla {
        tint_ink(self.theme, tint)
    }

    fn strike(&self, flow: &FlowLine) -> Option<Hsla> {
        use super::blocks::TaskMark;
        let share = match flow
            .levels
            .iter()
            .rev()
            .find(|level| level.kind.is_item())?
            .kind
        {
            BlockKind::Task(TaskMark::Done) => DONE_STRIKE,
            BlockKind::Task(TaskMark::Cancelled) => 45.,
            _ => return None,
        };
        Some(strike_ink(self.theme, share))
    }

    fn text(&self, flow: &FlowLine) -> TextLook {
        let own = flow.own();
        let colors = &self.theme.colors;
        let base = TextLook {
            size: Some(own.size),
            line_height: Some(own.line_height),
            color: Some(self.ink(flow.tint)),
            ..TextLook::default()
        };
        match own.kind {
            BlockKind::Heading(level) => {
                let heading = self.metrics.headings[level];
                let is_plain = flow.tint == Tint::Body || self.metrics.settings.colorful_headings;
                let color = if is_plain {
                    heading.color
                } else {
                    self.ink(flow.tint)
                };
                TextLook {
                    family: Some(self.theme.fonts.heading.clone()),
                    size: Some(heading.size),
                    line_height: Some(heading.line_height),
                    weight: Some(heading.weight),
                    color: Some(color),
                    ..TextLook::default()
                }
            }
            BlockKind::Code | BlockKind::Html => TextLook {
                family: Some(self.theme.fonts.mono.clone()),
                size: Some(own.size * CODE_SCALE),
                line_height: Some(leading(own.size * CODE_SCALE, CODE_LEADING)),
                color: Some(colors.text_primary),
                ..TextLook::default()
            },
            BlockKind::Comment
            | BlockKind::Toc
            | BlockKind::Summary
            | BlockKind::WholeDetails
            | BlockKind::DetailsEnd => TextLook {
                family: Some(self.theme.fonts.mono.clone()),
                size: Some(own.size * 0.85),
                color: Some(colors.text_tertiary),
                ..base
            },
            BlockKind::Cell if self.is_header(flow) => TextLook {
                weight: Some(FontWeight::SEMIBOLD),
                color: Some(colors.text_primary),
                ..base
            },
            _ => TextLook {
                strike: self.strike(flow),
                ..base
            },
        }
    }

    fn is_header(&self, flow: &FlowLine) -> bool {
        let row = flow.levels.iter().rev().nth(1);
        row.is_some_and(|row| row.kind == BlockKind::Row && row.index == 0)
    }

    fn label(&self, text: impl Into<SharedString>, color: Hsla, x: Pixels) -> Label {
        Label {
            text: text.into(),
            family: self.theme.fonts.ui.clone(),
            size: self.theme.scale.text.xs,
            weight: FontWeight::NORMAL,
            features: FontFeatures::default(),
            color,
            x,
            ends: false,
            row: None,
        }
    }

    fn heading_prefix(&self, level: usize, left: Pixels) -> Label {
        let quiet = fade(self.theme.colors.text_tertiary, 86.);
        let color = if self.metrics.settings.colorful_headings {
            self.metrics.headings[level].color
        } else {
            quiet
        };
        Label {
            family: self.theme.fonts.heading.clone(),
            weight: FontWeight::MEDIUM,
            ends: true,
            ..self.label(format!("H{}", level + 1), color, left - RAIL_GAP)
        }
    }

    fn callout_title(
        &self,
        line: &Line,
        depth: usize,
        flow: &FlowLine,
        kind: CalloutKind,
    ) -> Label {
        let level = &flow.levels[depth];
        let ancestor = &line.ancestors()[depth.min(line.ancestors().len() - 1)];
        let title = match text_attr(ancestor, "title").trim() {
            "" => capitalized(text_attr(ancestor, "callout")),
            title => title.to_owned(),
        };
        let top = level.top.unwrap_or_default() + self.theme.scale.px(12.);
        let ink = match kind {
            CalloutKind::Other => self.theme.colors.text_secondary,
            kind => callout_accent(kind, self.theme),
        };
        Label {
            family: self.metrics.font.clone(),
            size: level.size,
            weight: FontWeight::SEMIBOLD,
            row: Some((top, level.line_height)),
            ..self.label(
                title,
                ink,
                level.text_left + level.size * CALLOUT_ICON_SPACE,
            )
        }
    }

    fn ordinal(&self, line: &Line, flow: &FlowLine) -> Option<Label> {
        let (depth, item) = item_level(flow)?;
        let list = flow.levels.get(depth.checked_sub(1)?)?;
        if list.kind != BlockKind::Numbers {
            return None;
        }
        let nesting = flow.levels[..depth]
            .iter()
            .filter(|level| level.kind == BlockKind::Numbers)
            .count();
        let start = line
            .ancestors()
            .iter()
            .filter(|ancestor| Some(ancestor.node_type) == self.types.ordered_list)
            .nth(nesting - 1)
            .and_then(|list| list.attrs.get("start")?.as_int())
            .unwrap_or(1);
        let number = start + item.index as i64;
        if let BlockKind::Task(_) = item.kind {
            return Some(Label {
                family: self.metrics.font.clone(),
                size: item.size,
                ends: true,
                ..self.label(
                    format!("{number}."),
                    self.theme.colors.text_secondary,
                    item.left + item.size * TASK_NUMBER_WIDTH,
                )
            });
        }
        let text = if nesting == 2 {
            format!("{}.", letters(number))
        } else {
            format!("{number}.")
        };
        Some(Label {
            family: self.metrics.font.clone(),
            size: item.size,
            ends: true,
            features: tabular(),
            ..self.label(text, self.ink(flow.tint), item.text_left - item.size * 0.53)
        })
    }

    fn labels(&self, line: &Line, flow: &FlowLine) -> Vec<Label> {
        let own = flow.own();
        let mut labels = Vec::new();
        if let BlockKind::Heading(level) = own.kind
            && self.metrics.shows_prefixes()
        {
            labels.push(self.heading_prefix(level, flow.outer_left()));
        }
        for (depth, level) in flow.levels.iter().enumerate() {
            if let (BlockKind::Callout(kind), Some(_)) = (level.kind, level.top) {
                labels.push(self.callout_title(line, depth, flow, kind));
            }
        }
        labels.extend(self.ordinal(line, flow));
        if !self.bare && matches!(own.kind, BlockKind::Code | BlockKind::Html) {
            let name = match own.kind {
                BlockKind::Html if starts_with_tag(line) => "html",
                BlockKind::Html => "",
                _ => self.types.code_language(line).unwrap_or_default(),
            };
            let size = self.theme.scale.text.xs2;
            let top = own.top.unwrap_or_default() + px(4.);
            labels.extend(language_label(name).map(|name| Label {
                size,
                row: Some((top, leading(size, 1.6))),
                ..self.label(name, self.theme.colors.text_tertiary, own.left + px(15.))
            }));
        }
        labels.extend(self.footnote_labels(line, flow));
        labels
    }

    fn footnote(&self, line: &Line, flow: &FlowLine) -> Option<(String, Level)> {
        let own = flow.own();
        if own.kind != BlockKind::Paragraph || !self.types.starts_footnote(line) {
            return None;
        }
        let definition = self.types.footnote_of(line)?;
        let levels = flow.levels.iter().rev();
        let level = levels
            .copied()
            .find(|level| level.kind == BlockKind::Footnote)?;
        Some((format!("[^{}]", text_attr(definition, "label")), level))
    }

    fn footnote_labels(&self, line: &Line, flow: &FlowLine) -> Vec<Label> {
        let Some((mark, level)) = self.footnote(line, flow) else {
            return Vec::new();
        };
        let width = self.metrics.footnotes.mark(&mark, level.size);
        let height = flow.own().line_height;
        let body = Label {
            family: self.metrics.font.clone(),
            size: level.size,
            ..self.label(":", self.ink(flow.tint), level.left + width)
        };
        let raised = Label {
            size: level.size * FOOTNOTE_SCALE,
            weight: FontWeight::SEMIBOLD,
            color: self.theme.colors.interactive_accent,
            x: level.left + px(1.),
            row: Some((flow.above - level.size * 0.33, height)),
            text: mark.into(),
            ..body.clone()
        };
        vec![raised, body]
    }

    pub fn look(&self, index: usize, flow: &FlowLine, replaced: Option<Pixels>) -> LineLook {
        let Some(line) = self.projection.line(index) else {
            return LineLook::default();
        };
        let own = flow.own();
        let footnote = self.footnote(line, flow).map_or(px(0.), |(mark, level)| {
            self.metrics.footnotes.whole(&mark, level.size)
        });
        LineLook {
            hidden: false,
            indent: own.text_left + footnote,
            inset_right: flow.inset_right,
            above: flow.above,
            below: flow.below,
            text: self.text(flow),
            replaced,
            opacity: None,
            faded: Vec::new(),
            labels: self.labels(line, flow),
        }
    }
}

pub fn replaces(block: &HtmlBlock) -> bool {
    !matches!(block, HtmlBlock::Comment | HtmlBlock::Other)
}

fn capitalized(kind: &str) -> String {
    let kind = if kind.eq_ignore_ascii_case("warn") {
        "warning".to_owned()
    } else {
        kind.to_lowercase()
    };
    let mut letters = kind.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn letters(number: i64) -> String {
    let mut left = number.max(1);
    let mut text = Vec::new();
    while left > 0 {
        let digit = (left - 1) % 26;
        text.push(char::from(b'a' + digit as u8));
        left = (left - 1) / 26;
    }
    text.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_nested_items_with_letters() {
        assert_eq!(
            [1, 26, 27, 52, 53].map(letters),
            ["a", "z", "aa", "az", "ba"]
        );
        assert_eq!(capitalized("WARN"), "Warning");
    }
}

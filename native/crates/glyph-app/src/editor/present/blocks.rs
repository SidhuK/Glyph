use gpui::{Pixels, px};
use markraft_core::{AttrValue, NodeTypeId, kind::DocTypes, projection::Ancestor};

use super::metrics::Metrics;

const NUMBER_INSET: f32 = 20.;
const BULLET_INSET: f32 = 1.05;
pub const TASK_GAP: f32 = 0.55;
pub const TASK_NUMBER_WIDTH: f32 = 1.2;
pub const TOGGLE_SCALE: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CalloutKind {
    Note,
    Info,
    Tip,
    Warning,
    Error,
    Success,
    Other,
}

impl CalloutKind {
    pub fn of(kind: &str) -> Self {
        match kind.to_ascii_lowercase().as_str() {
            "note" => Self::Note,
            "info" => Self::Info,
            "tip" => Self::Tip,
            "warn" | "warning" => Self::Warning,
            "error" => Self::Error,
            "success" => Self::Success,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskMark {
    Open,
    Started,
    Done,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading(usize),
    Quote,
    Callout(CalloutKind),
    Footnote,
    Code,
    Bullets,
    Numbers,
    Item,
    Task(TaskMark),
    Rule,
    Html,
    Table,
    Row,
    Cell,
    Comment,
    Toc,
    Embed,
    Math,
    Details,
    Summary,
    DetailsEnd,
    WholeDetails,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlockBox {
    pub margin_top: Pixels,
    pub margin_bottom: Pixels,
    pub pad_top: Pixels,
    pub pad_bottom: Pixels,
    pub pad_left: Pixels,
    pub pad_right: Pixels,
    pub isolates: bool,
}

pub fn text_attr<'a>(ancestor: &'a Ancestor, name: &str) -> &'a str {
    ancestor
        .attrs
        .get(name)
        .and_then(AttrValue::as_str)
        .unwrap_or_default()
}

fn task_mark(ancestor: &Ancestor) -> TaskMark {
    match text_attr(ancestor, "status") {
        "/" => TaskMark::Started,
        "-" => TaskMark::Cancelled,
        _ if DocTypes::task_checked(&ancestor.attrs) => TaskMark::Done,
        _ => TaskMark::Open,
    }
}

pub fn kind_of(types: &DocTypes, ancestor: &Ancestor) -> BlockKind {
    let ty = ancestor.node_type;
    let is = |role: Option<NodeTypeId>| role == Some(ty);
    if is(types.heading) {
        let level = ancestor.attrs.get("level").and_then(AttrValue::as_int);
        BlockKind::Heading(level.unwrap_or(1).clamp(1, 6) as usize - 1)
    } else if is(types.blockquote) {
        match text_attr(ancestor, "callout") {
            "" => BlockKind::Quote,
            kind => BlockKind::Callout(CalloutKind::of(kind)),
        }
    } else if is(types.footnote_definition) {
        BlockKind::Footnote
    } else if is(types.code_block) {
        BlockKind::Code
    } else if is(types.bullet_list) {
        BlockKind::Bullets
    } else if is(types.ordered_list) {
        BlockKind::Numbers
    } else if is(types.list_item) {
        BlockKind::Item
    } else if is(types.task_item) {
        BlockKind::Task(task_mark(ancestor))
    } else if is(types.horizontal_rule) {
        BlockKind::Rule
    } else if is(types.raw_block) {
        BlockKind::Html
    } else if is(types.table) {
        BlockKind::Table
    } else if is(types.table_row) {
        BlockKind::Row
    } else if is(types.table_cell) {
        BlockKind::Cell
    } else {
        BlockKind::Paragraph
    }
}

impl BlockKind {
    pub fn is_list(self) -> bool {
        matches!(self, Self::Bullets | Self::Numbers)
    }

    pub fn is_markup(self) -> bool {
        matches!(
            self,
            Self::Comment | Self::Toc | Self::Summary | Self::DetailsEnd | Self::WholeDetails
        )
    }

    pub fn is_verbatim(self) -> bool {
        matches!(self, Self::Code | Self::Html) || self.is_markup()
    }

    pub fn is_item(self) -> bool {
        matches!(self, Self::Item | Self::Task(_))
    }

    fn precedes_wide_heading(self) -> bool {
        matches!(
            self,
            Self::Paragraph
                | Self::Bullets
                | Self::Numbers
                | Self::Quote
                | Self::Callout(_)
                | Self::Code
                | Self::Table
        )
    }

    pub fn layout(self, metrics: &Metrics) -> BlockBox {
        let plain = BlockBox::default();
        let space = |size| metrics.scale.px(size);
        match self {
            Self::Paragraph => BlockBox {
                margin_bottom: space(16.),
                ..plain
            },
            Self::Heading(_) => BlockBox {
                margin_top: metrics.heading_above,
                margin_bottom: metrics.heading_below,
                ..plain
            },
            Self::Quote => padded(space(12.), space(8.) + px(1.), space(12.)),
            Self::Callout(_) => padded(space(12.), space(12.), space(12.)),
            Self::Code | Self::Html => BlockBox {
                pad_top: space(24.),
                pad_bottom: space(16.),
                pad_left: space(16.),
                pad_right: space(16.),
                isolates: true,
                ..plain
            },
            Self::Bullets | Self::Numbers => BlockBox {
                margin_bottom: space(12.),
                ..plain
            },
            Self::Task(_) => BlockBox {
                isolates: true,
                ..plain
            },
            Self::Rule => BlockBox {
                margin_top: space(16.),
                margin_bottom: space(16.),
                ..plain
            },
            Self::Table => BlockBox {
                margin_top: px(12.),
                margin_bottom: px(12.),
                ..plain
            },
            Self::Details | Self::WholeDetails => BlockBox {
                pad_left: space(12.) + space(4.) + metrics.size * TOGGLE_SCALE,
                ..padded(space(12.), space(8.) + px(3.), space(12.) + px(1.))
            },
            Self::Summary => BlockBox {
                margin_bottom: space(8.),
                ..plain
            },
            Self::Toc => BlockBox {
                margin_top: space(12.),
                margin_bottom: space(16.),
                isolates: true,
                ..plain
            },
            Self::Embed => BlockBox {
                margin_bottom: space(16.),
                pad_top: px(8.),
                pad_bottom: px(8.),
                isolates: true,
                ..plain
            },
            Self::Footnote => BlockBox {
                margin_bottom: space(16.),
                ..plain
            },
            Self::Math => BlockBox {
                margin_top: space(16.),
                margin_bottom: space(16.),
                pad_top: space(12.),
                pad_bottom: space(12.),
                pad_left: space(16.),
                pad_right: space(16.),
                isolates: true,
            },
            Self::DetailsEnd | Self::Comment => plain,
            Self::Item | Self::Row | Self::Cell => plain,
        }
    }

    pub fn item_inset(self, list: Self, metrics: &Metrics, size: Pixels) -> Pixels {
        match (self, list) {
            (Self::Item, Self::Numbers) => metrics.scale.px(NUMBER_INSET),
            (Self::Item, _) => size * BULLET_INSET,
            (Self::Task(_), Self::Numbers) => {
                metrics.size + size * (TASK_GAP * 2. + TASK_NUMBER_WIDTH)
            }
            (Self::Task(_), _) => metrics.size + size * TASK_GAP,
            _ => px(0.),
        }
    }

    pub fn margin_after(self, previous: Self, metrics: &Metrics) -> Option<Pixels> {
        match (previous, self) {
            (Self::Task(_), Self::Task(_)) => Some(px(0.)),
            (Self::Item | Self::Task(_), Self::Item | Self::Task(_)) => Some(px(4.)),
            (previous, Self::Heading(_)) if !metrics.narrow && previous.precedes_wide_heading() => {
                Some(metrics.scale.px(32.))
            }
            _ => None,
        }
    }
}

fn padded(margin: Pixels, vertical: Pixels, horizontal: Pixels) -> BlockBox {
    BlockBox {
        margin_top: margin,
        margin_bottom: margin,
        pad_top: vertical,
        pad_bottom: vertical,
        pad_left: horizontal,
        pad_right: horizontal,
        isolates: true,
    }
}

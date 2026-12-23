use std::collections::HashSet;

use glyph_core::connections::{ConnectionsEdge, ConnectionsGraph, NodeRank};
use gpui::Hsla;

use crate::theme::Theme;

const FADED: f32 = 0.35;
const SELECTED_EDGE_INK: f32 = 0.6;
const EDGE_INK: f32 = 0.5;
const PATH_EDGE_MIN: f32 = 2.;
const PATH_EDGE_SCALE: f32 = 2.;
const HALO_INK: f32 = 0.16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub ground: Hsla,
    pub text: Hsla,
    pub linked: Hsla,
    pub unlinked: Hsla,
    pub accent: Hsla,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub node_scale: f32,
    pub link_opacity: f32,
    pub link_scale: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focus {
    pub selected: Option<usize>,
    pub matches: Option<HashSet<usize>>,
    path: Vec<usize>,
    path_nodes: HashSet<usize>,
    path_pairs: HashSet<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Titles {
    pub resting: bool,
    pub dots: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Path,
    Lens(usize),
    Search,
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Depth {
    Back,
    Rest,
    Near,
    Front,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeStyle {
    pub color: Hsla,
    pub ink: Hsla,
    pub is_strong: bool,
    pub is_labelled: bool,
    pub forces_label: bool,
    pub depth: Depth,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeStyle {
    pub color: Hsla,
    pub width: f32,
    pub depth: Depth,
}

pub struct Styles<'a> {
    pub graph: &'a ConnectionsGraph,
    pub focus: &'a Focus,
    pub palette: Palette,
    pub display: Display,
    pub titles: Titles,
}

fn pair(source: usize, target: usize) -> (usize, usize) {
    (source.min(target), source.max(target))
}

impl Palette {
    pub fn of(theme: &Theme) -> Self {
        let colors = theme.colors;
        let ground = gpui::white().blend(colors.bg_primary);
        let flat = |color| ground.blend(color);
        Self {
            ground,
            text: flat(colors.text_primary),
            linked: flat(colors.text_secondary),
            unlinked: flat(colors.text_tertiary),
            accent: flat(colors.interactive_accent),
        }
    }

    pub fn tone(&self, color: Hsla, weight: f32) -> Hsla {
        self.ground.blend(color.opacity(weight.clamp(0., 1.)))
    }

    pub fn halo(&self) -> Hsla {
        self.tone(self.accent, HALO_INK)
    }
}

impl Focus {
    pub fn set_path(&mut self, path: Option<Vec<usize>>) {
        self.path = path.unwrap_or_default();
        self.path_nodes = self.path.iter().copied().collect();
        let steps = self.path.windows(2);
        self.path_pairs = steps.map(|step| pair(step[0], step[1])).collect();
    }

    fn mode(&self) -> Mode {
        if self.path.len() >= 2 {
            Mode::Path
        } else if let Some(selected) = self.selected {
            Mode::Lens(selected)
        } else if self.matches.is_some() {
            Mode::Search
        } else {
            Mode::Rest
        }
    }

    fn matched(&self, node: usize) -> bool {
        self.matches
            .as_ref()
            .is_some_and(|matches| matches.contains(&node))
    }
}

impl Styles<'_> {
    fn faded(&self, style: NodeStyle) -> NodeStyle {
        NodeStyle {
            color: self.palette.tone(style.color, FADED),
            ink: self.palette.tone(self.palette.unlinked, FADED),
            is_strong: false,
            forces_label: false,
            depth: Depth::Back,
            ..style
        }
    }

    pub fn node(&self, index: usize) -> NodeStyle {
        let node = &self.graph.nodes[index];
        let resting = NodeStyle {
            color: match node.is_linked {
                true => self.palette.linked,
                false => self.palette.unlinked,
            },
            ink: self.palette.text,
            is_strong: node.is_center,
            is_labelled: self.titles.resting && (node.rank != NodeRank::Dot || self.titles.dots),
            forces_label: self.titles.resting && node.rank == NodeRank::Hub,
            depth: Depth::Rest,
        };
        let neighbour = NodeStyle {
            is_labelled: true,
            forces_label: true,
            depth: Depth::Near,
            ..resting
        };
        let accent = NodeStyle {
            color: self.palette.accent,
            is_strong: node.is_center || self.focus.selected == Some(index),
            depth: Depth::Front,
            ..neighbour
        };
        let is_match = self.focus.matched(index);
        match self.focus.mode() {
            Mode::Path if self.focus.path_nodes.contains(&index) => accent,
            Mode::Path => self.faded(resting),
            Mode::Lens(selected) if selected == index => accent,
            Mode::Lens(selected)
                if self.graph.neighbors(selected).binary_search(&index).is_ok() =>
            {
                if is_match {
                    accent
                } else {
                    neighbour
                }
            }
            Mode::Lens(_) => self.faded(if is_match { accent } else { resting }),
            Mode::Search if is_match => accent,
            Mode::Search => self.faded(resting),
            Mode::Rest => resting,
        }
    }

    pub fn edge(&self, edge: &ConnectionsEdge) -> EdgeStyle {
        let width = edge.size * self.display.link_scale;
        let palette = &self.palette;
        let ink = palette.tone(palette.text, self.display.link_opacity * EDGE_INK);
        let resting = EdgeStyle {
            color: ink,
            width,
            depth: Depth::Back,
        };
        let faded = EdgeStyle {
            color: palette.tone(ink, FADED),
            ..resting
        };
        match self.focus.mode() {
            Mode::Path
                if !self
                    .focus
                    .path_pairs
                    .contains(&pair(edge.source, edge.target)) =>
            {
                faded
            }
            Mode::Path => EdgeStyle {
                color: palette.accent,
                width: PATH_EDGE_MIN.max(width * PATH_EDGE_SCALE),
                depth: Depth::Near,
            },
            Mode::Lens(selected) if edge.source != selected && edge.target != selected => faded,
            Mode::Lens(_) => EdgeStyle {
                color: palette.tone(palette.accent, SELECTED_EDGE_INK),
                width: width.max(1.),
                depth: Depth::Rest,
            },
            Mode::Search if self.focus.matched(edge.source) && self.focus.matched(edge.target) => {
                EdgeStyle {
                    depth: Depth::Rest,
                    ..resting
                }
            }
            Mode::Search => faded,
            Mode::Rest => resting,
        }
    }
}

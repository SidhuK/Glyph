use std::rc::Rc;

use glyph_core::note_properties::tags::split_tag_path;
use gpui::{
    App, FontWeight, IntoElement, Refineable as _, RenderOnce, SharedString, StyleRefinement,
    Styled, StyledText, Window, div, prelude::*, px,
};

use super::{Hinted as _, Icon};
use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, TagTone, ring},
};

pub const TAG_HEIGHT: f32 = 20. / 14.;

type TagIcon = Rc<dyn Fn(&str, &App) -> Option<IconName>>;
type TagHint = Rc<dyn Fn(&str) -> SharedString>;

#[derive(IntoElement)]
pub struct HairlineTags {
    tags: Vec<SharedString>,
    hidden: usize,
    is_flat: bool,
    icon: Option<TagIcon>,
    hint: Option<TagHint>,
    style: StyleRefinement,
}

impl HairlineTags {
    pub fn new(tags: impl IntoIterator<Item = SharedString>, hidden: usize) -> Self {
        Self {
            tags: tags.into_iter().collect(),
            hidden,
            is_flat: false,
            icon: None,
            hint: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn first(tags: &[String], limit: usize) -> Self {
        let shown = tags.iter().take(limit).map(|tag| tag.clone().into());
        Self::new(shown, tags.len().saturating_sub(limit))
    }

    pub fn flat(mut self) -> Self {
        self.is_flat = true;
        self
    }

    pub fn icon(mut self, icon: impl Fn(&str, &App) -> Option<IconName> + 'static) -> Self {
        self.icon = Some(Rc::new(icon));
        self
    }

    pub fn hint(mut self, hint: impl Fn(&str) -> SharedString + 'static) -> Self {
        self.hint = Some(Rc::new(hint));
        self
    }

    fn render_tag(&self, tag: &SharedString, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let tone = TagTone::for_name(tag);
        let colors = match self.is_flat {
            true => tone.resolve_clear(theme),
            false => tone.resolve(theme),
        };
        let (parent, leaf) = split_tag_path(tag);
        let parent_ink = match self.is_flat {
            true => colors.ink_parent,
            false => colors.fill.blend(colors.ink_parent),
        };
        let highlights = (!parent.is_empty()).then(|| (0..parent.len(), parent_ink.into()));
        let icon = self.icon.as_ref().and_then(|icon| icon(tag, cx));
        let hint = self.hint.as_ref().map(|hint| hint(tag));
        div()
            .id(tag.clone())
            .flex()
            .min_w_0()
            .h_full()
            .items_center()
            .gap(px(4.))
            .px(px(6.))
            .rounded(theme.radius.sm)
            .bg(colors.fill)
            .when(!self.is_flat, |tag| {
                tag.shadow(vec![ring(1., colors.edge).inset()])
            })
            .text_color(colors.ink)
            .children(icon.map(|icon| Icon::new(icon).size(theme.scale.icon.xs).color(colors.ink)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(StyledText::new(format!("{parent}{leaf}")).with_highlights(highlights)),
            )
            .when_some(hint, |tag, hint| tag.hinted(hint))
    }
}

impl Styled for HairlineTags {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HairlineTags {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let tags: Vec<_> = self
            .tags
            .iter()
            .map(|tag| self.render_tag(tag, cx))
            .collect();
        let hidden = (self.hidden > 0).then(|| {
            div()
                .flex_none()
                .px(px(2.))
                .text_color(theme.colors.text_tertiary)
                .child(format!("+{}", self.hidden))
        });
        let mut list = div()
            .flex()
            .min_w_0()
            .h(theme.scale.text.base * TAG_HEIGHT)
            .items_center()
            .gap(px(4.))
            .text_size(theme.scale.text.xs2)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .children(tags)
            .children(hidden);
        list.style().refine(&self.style);
        list
    }
}

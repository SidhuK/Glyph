use glyph_core::{
    api::{
        UnlinkedMention, UnlinkedMentionsResult, space_link_unlinked_mentions, unlinked_mentions,
    },
    index::unlinked_mentions::LinkUnlinkedMentionsResult,
};
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, SharedString, Task, div, prelude::*, px, relative,
};

use super::{
    panel::InfoPanel,
    parts::{quiet_line, section_label},
};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{Hinted as _, HoverFill, HoverFilled as _, Icon},
};

#[derive(Default)]
pub(super) struct Mentions {
    found: Vec<UnlinkedMention>,
    loading: bool,
    linking: bool,
    linked: usize,
    skipped: usize,
    error: Option<SharedString>,
    folded: bool,
    work: Option<Task<()>>,
}

impl InfoPanel {
    pub(super) fn load_mentions(&mut self, cx: &mut Context<Self>) {
        let path = self.path(cx).to_string();
        let work = self.context.run(cx, move |core, window| {
            unlinked_mentions(core, window, path)
        });
        self.mentions.loading = self.mentions.found.is_empty();
        self.mentions.work = Some(cx.spawn(async move |this, cx| {
            let found = work.await;
            this.update(cx, |panel, cx| panel.mentions_loaded(found, cx))
                .ok();
        }));
    }

    fn mentions_loaded(
        &mut self,
        found: Result<UnlinkedMentionsResult, String>,
        cx: &mut Context<Self>,
    ) {
        self.mentions.loading = false;
        match found {
            Ok(result) => {
                self.mentions.found = result.mentions;
                self.mentions.error = None;
            }
            Err(error) => self.mentions.error = Some(error.into()),
        }
        cx.notify();
    }

    fn link_mentions(&mut self, mentions: Vec<UnlinkedMention>, cx: &mut Context<Self>) {
        if self.mentions.linking || mentions.is_empty() {
            return;
        }
        self.mentions.linking = true;
        self.mentions.linked = 0;
        self.mentions.skipped = 0;
        let path = self.path(cx).to_string();
        let work = self.context.run(cx, move |core, window| {
            space_link_unlinked_mentions(core, window, path, mentions)
        });
        self.mentions.work = Some(cx.spawn(async move |this, cx| {
            let linked = work.await;
            this.update(cx, |panel, cx| panel.mentions_linked(linked, cx))
                .ok();
        }));
        cx.notify();
    }

    fn mentions_linked(
        &mut self,
        linked: Result<LinkUnlinkedMentionsResult, String>,
        cx: &mut Context<Self>,
    ) {
        self.mentions.linking = false;
        match linked {
            Ok(result) => {
                self.mentions.linked = result.linked_count;
                self.mentions.skipped = result.skipped_count;
                self.load_links(cx);
                self.load_mentions(cx);
            }
            Err(error) => self.mentions.error = Some(error.into()),
        }
        cx.notify();
    }

    fn mentions_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let count = self.mentions.found.len();
        let folded = self.mentions.folded;
        let arrow = Icon::new(IconName::ArrowDown01Icon).size(theme.scale.icon.xs);
        let arrow = if folded { arrow.turn(0.75) } else { arrow };
        div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(8.))
            .child(
                section_label(&theme)
                    .id("mentions-toggle")
                    .gap(px(4.))
                    .mb(px(7.))
                    .cursor_pointer()
                    .child(t!("editor:unlinkedMentions.heading", count = count))
                    .child(arrow)
                    .on_click(cx.listener(|panel, _, _, cx| {
                        panel.mentions.folded = !panel.mentions.folded;
                        cx.notify();
                    })),
            )
            .when(!folded && count > 0, |header| {
                header.child(
                    self.link_button("link-all", cx)
                        .px(px(13.))
                        .child(t!("editor:unlinkedMentions.linkAll"))
                        .on_click(cx.listener(|panel, _, _, cx| {
                            panel.link_mentions(panel.mentions.found.clone(), cx);
                        })),
                )
            })
    }

    fn link_button(
        &self,
        id: impl Into<gpui::ElementId>,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = cx.theme();
        let hover = fade(theme.colors.bg_hover, 72.);
        div()
            .id(id.into())
            .flex_none()
            .px(px(5.))
            .py(px(3.))
            .rounded(px(4.))
            .text_size(theme.scale.text.xs)
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.colors.interactive_accent)
            .when(self.mentions.linking, |button| button.opacity(0.5))
            .when(!self.mentions.linking, |button| {
                button
                    .cursor_pointer()
                    .hover_fill(HoverFill::new(hover, px(4.)))
            })
    }

    fn mention_card(
        &self,
        index: usize,
        mention: &UnlinkedMention,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let source = mention.source_id.clone();
        let one = mention.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .px(px(7.))
            .py(px(6.))
            .rounded(theme.radius.md)
            .bg(fade(theme.colors.bg_hover, 52.))
            .text_size(theme.scale.text.xs)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_h(theme.scale.px(33.))
                    .child(
                        div()
                            .id(("mention-source", index))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.colors.text_primary)
                            .cursor_pointer()
                            .child(mention.source_title.clone())
                            .hinted(source.clone())
                            .on_click(cx.listener(move |panel, _, window, cx| {
                                panel.open_wiki(source.clone(), window, cx);
                            })),
                    )
                    .child(
                        self.link_button(("mention-link", index), cx)
                            .child(Icon::new(IconName::Link04Icon).size(theme.scale.icon.sm))
                            .hinted(t!("editor:unlinkedMentions.link"))
                            .on_click(cx.listener(move |panel, _, _, cx| {
                                panel.link_mentions(vec![one.clone()], cx);
                            })),
                    ),
            )
            .child(
                div()
                    .line_clamp(2)
                    .text_ellipsis()
                    .line_height(relative(1.35))
                    .text_color(theme.colors.text_secondary)
                    .child(mention.context.clone()),
            )
    }

    pub(super) fn mentions_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let state = &self.mentions;
        let section = div().flex().flex_col().child(self.mentions_header(cx));
        if state.folded {
            return section.into_any_element();
        }
        let mut lines: Vec<SharedString> = Vec::new();
        if state.loading {
            lines.push(t!("editor:unlinkedMentions.loading"));
        }
        lines.extend(state.error.clone());
        if state.skipped > 0 {
            lines.push(t!("editor:unlinkedMentions.skipped"));
        }
        if state.linked > 0 {
            lines.push(t!("editor:unlinkedMentions.linked", count = state.linked));
        }
        if lines.is_empty() && state.found.is_empty() {
            lines.push(t!("editor:unlinkedMentions.empty"));
        }
        let cards: Vec<_> = state
            .found
            .iter()
            .enumerate()
            .map(|(index, mention)| self.mention_card(index, mention, cx))
            .collect();
        section
            .children(lines.into_iter().map(|line| quiet_line(line, &theme)))
            .child(div().flex().flex_col().gap(px(6.)).children(cards))
            .into_any_element()
    }
}

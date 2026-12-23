use glyph_core::{
    api::{backlinks, databases_preview_context, note_relationships},
    dates::{DateDisplayFormat, format_clock_12h, format_date, parse_timestamp},
    index::relationships::{RelationshipGroup, group_relationships_by_field},
};
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
    relative,
};

use super::{
    panel::InfoPanel,
    parts::{quiet_line, section_label},
    text::{LinkedKind, note_label},
};
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{Hinted as _, HoverFill, HoverFilled as _, Icon},
};

#[derive(Default)]
pub(super) struct FileDates {
    pub modified: Option<String>,
    pub created: Option<String>,
}

#[derive(Default)]
pub(super) struct Links {
    back: Vec<(String, SharedString)>,
    related: Vec<RelationshipGroup>,
}

fn date_and_time(text: &str, format: DateDisplayFormat) -> String {
    match parse_timestamp(text) {
        Some(time) => {
            let date = format_date(time.date_naive(), format);
            format!("{date}, {}", format_clock_12h(time))
        }
        None => text.to_owned(),
    }
}

impl InfoPanel {
    pub(super) fn load_links(&mut self, cx: &mut Context<Self>) {
        let Some(space) = self.note.as_ref().and_then(|note| note.read(cx).space(cx)) else {
            return;
        };
        let work = space.run(cx, |space| {
            let (core, window) = (space.core(), space.window());
            let path = space.path().to_owned();
            let format = space.settings().ui.date_display_format;
            let modified = std::fs::metadata(space.absolute())
                .and_then(|file| file.modified())
                .map(|time| chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339());
            let context = databases_preview_context(core, window, path.clone(), None);
            let shown = |date: &str| date_and_time(date, format);
            let dates = FileDates {
                modified: match (&modified, &context) {
                    (Ok(modified), _) => Some(shown(modified)),
                    (Err(_), Ok(context)) => Some(shown(&context.updated)),
                    _ => None,
                },
                created: context.as_ref().ok().map(|context| shown(&context.created)),
            };
            let mut back: Vec<(String, SharedString)> = Vec::new();
            let linking = backlinks(core, window, path.clone(), None)?;
            let titled = linking.into_iter().map(|note| (note.id, note.title));
            let others = context.map(|context| context.backlinks).unwrap_or_default();
            for (path, title) in titled.chain(others.into_iter().map(|path| (path, String::new())))
            {
                if back.iter().any(|(held, _)| *held == path) {
                    continue;
                }
                let label = match title.trim() {
                    "" => note_label(&path),
                    title => title.to_owned(),
                };
                back.push((path, label.into()));
            }
            let related = group_relationships_by_field(note_relationships(core, window, path)?);
            Ok::<_, String>((dates, Links { back, related }))
        });
        self.loading_links = Some(cx.spawn(async move |this, cx| {
            let loaded = work.await;
            this.update(cx, |panel, cx| {
                match loaded {
                    Ok((dates, links)) => {
                        panel.dates = dates;
                        panel.links = links;
                        panel.links_error = None;
                    }
                    Err(error) => panel.links_error = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn open_wiki(
        &mut self,
        target: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = &self.note {
            note.update(cx, |note, cx| note.open_wiki_link(target, window, cx));
        }
    }

    fn open_target(
        &mut self,
        target: String,
        kind: &LinkedKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(note) = &self.note else {
            return;
        };
        note.update(cx, |note, cx| match kind {
            LinkedKind::Wiki => note.open_wiki_link(target, window, cx),
            LinkedKind::Markdown => note.open_link(target, window, cx),
        });
    }

    fn chip(
        &self,
        id: (&'static str, usize),
        label: SharedString,
        target: String,
        kind: LinkedKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(6.))
            .max_w_full()
            .h(px(26.))
            .px(px(8.))
            .border_1()
            .border_color(colors.border_default)
            .rounded(theme.radius.md)
            .bg(colors.bg_primary)
            .text_size(theme.scale.text.sm)
            .text_color(colors.text_primary)
            .cursor_pointer()
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .hover(move |style| style.border_color(colors.border_strong))
            .child(
                Icon::new(IconName::WikiLinkFileIcon)
                    .size(theme.scale.icon.sm)
                    .color(colors.text_tertiary),
            )
            .child(div().min_w_0().truncate().child(label))
            .child(
                Icon::new(IconName::WikiLinkArrowIcon)
                    .size(theme.scale.text.sm * 0.62)
                    .color(colors.text_tertiary),
            )
            .hinted(target.clone())
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.open_target(target.clone(), &kind, window, cx);
            }))
            .into_any_element()
    }

    fn chips(chips: Vec<AnyElement>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .children(chips)
    }

    fn related_section(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.links.related.is_empty() {
            return None;
        }
        let theme = cx.theme().clone();
        let mut shown = 0;
        let mut groups = Vec::new();
        for group in &self.links.related {
            let mut chips = Vec::new();
            for item in &group.items {
                let target = item.to_id.as_ref().unwrap_or(&item.target_title);
                if target.is_empty() {
                    continue;
                }
                let label = SharedString::from(item.target_label().to_owned());
                let id = ("related-note", shown);
                chips.push(self.chip(id, label, target.clone(), LinkedKind::Wiki, cx));
                shown += 1;
            }
            groups.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .text_size(theme.scale.text.sm)
                    .line_height(relative(1.28))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.colors.text_primary)
                            .child(group.field_key.clone()),
                    )
                    .child(Self::chips(chips)),
            );
        }
        let label = t!("editor:infoSidebar.backlinks.relationships");
        let section = div()
            .child(section_label(&theme).mb(px(4.)).child(label))
            .children(groups);
        Some(section.into_any_element())
    }

    pub(super) fn backlinks_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let back = self.links.back.clone().into_iter().enumerate();
        let back: Vec<_> = back
            .map(|(index, (path, label))| {
                self.chip(("backlink", index), label, path, LinkedKind::Wiki, cx)
            })
            .collect();
        let linked = self.facts.linked.clone().into_iter().enumerate();
        let linked: Vec<_> = linked
            .map(|(index, link)| {
                let label = link.label.into();
                self.chip(("linked-note", index), label, link.target, link.kind, cx)
            })
            .collect();
        let section = |label: SharedString, chips: Vec<AnyElement>, empty: SharedString| {
            let section = div().child(section_label(&theme).mb(px(4.)).child(label));
            if chips.is_empty() {
                section.child(quiet_line(empty, &theme))
            } else {
                section.child(Self::chips(chips))
            }
        };
        let no_backlinks = self
            .links_error
            .clone()
            .unwrap_or_else(|| t!("editor:infoSidebar.backlinks.empty"));
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .pt(px(8.))
            .child(section(
                t!("editor:infoSidebar.backlinks.heading"),
                back,
                no_backlinks,
            ))
            .child(self.mentions_section(cx))
            .children(self.related_section(cx))
            .child(section(
                t!("editor:infoSidebar.backlinks.linkedNotes"),
                linked,
                t!("editor:infoSidebar.backlinks.noLinkedNotes"),
            ))
            .into_any_element()
    }
}

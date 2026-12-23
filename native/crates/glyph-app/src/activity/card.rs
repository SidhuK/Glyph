use std::{rc::Rc, sync::Arc, time::Duration};

use glyph_core::{
    folio::FolioItem,
    note_text::preview_lines::{PreviewLineKind, preview_lines},
    rel_path::display_name_from_path,
};
use gpui::{
    AnimationExt as _, AnyElement, App, BoxShadow, ClickEvent, Context, FontWeight, Hsla,
    ImageSource, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ObjectFit, Pixels, Role,
    SharedString, Window, div, img, prelude::*, px,
};

use super::{
    grid::GAP,
    pane::{ActivityPane, Preview, THUMBNAIL_HEIGHT},
    preview::{ShownLine, Wrappers, shown_lines},
};
use crate::{
    t,
    theme::{
        ActiveTheme as _, TextColor, Theme,
        color::mix,
        motion::{Curve, SPRING_SNAPPY},
        ring,
    },
    ui::{
        FocusRing as _, Hinted as _, Menu, MenuItem, Named as _, TaskProgress, appearance_glyph,
        show_context_menu, tabular,
    },
};

const SIDE: f32 = 14.;
const TOP: f32 = 12.;
const LINE_GAP: f32 = 8.;
const TITLE_ROOM: f32 = 10.;
const TITLE_LEADING: f32 = 1.35;
const PREVIEW_LEADING: f32 = 1.45;
const PREVIEW_LINES: usize = 4;
const ROUND_CORNER_REACH: f32 = 0.5;
const RISE: f32 = 12.;
const STEP: Duration = Duration::from_millis(20);
const LAST_STEP: u32 = 9;

fn font(weight: FontWeight, window: &Window, cx: &App) -> gpui::Font {
    gpui::Font {
        family: cx.theme().fonts.ui.clone(),
        weight,
        ..window.text_style().font()
    }
}

fn card_fill(theme: &Theme) -> Hsla {
    let colors = theme.colors;
    match theme.is_dark() {
        true => mix(colors.text_primary, 4., colors.bg_primary),
        false => colors.bg_primary,
    }
}

impl ActivityPane {
    fn preview_of(
        &mut self,
        note: &Arc<FolioItem>,
        limit: usize,
        window: &Window,
        cx: &App,
    ) -> Rc<Vec<ShownLine>> {
        let width = self.grid.card - px(SIDE * 2.);
        if let Some(known) = self.previews.get(&note.note_path)
            && Arc::ptr_eq(&known.note, note)
            && (known.width, known.limit) == (width, limit)
        {
            return known.lines.clone();
        }
        let size = cx.theme().scale.text.sm;
        let text = window.text_system();
        let mut body = text.line_wrapper(font(FontWeight::NORMAL, window, cx), size);
        let mut heading = text.line_wrapper(font(FontWeight::MEDIUM, window, cx), size);
        let mut wrappers = Wrappers {
            body: &mut body,
            heading: &mut heading,
        };
        let lines = preview_lines(&note.preview);
        let lines = Rc::new(shown_lines(&lines, limit, width, &mut wrappers));
        let preview = Preview {
            note: note.clone(),
            width,
            limit,
            lines: lines.clone(),
        };
        self.previews.insert(note.note_path.clone(), preview);
        lines
    }

    pub(super) fn render_cards(
        &mut self,
        row: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let range = self.grid.row(row, self.shown.items.len());
        let notes = self.shown.items[range.clone()].to_vec();
        let cards: Vec<_> = range
            .zip(&notes)
            .map(|(index, note)| self.render_card(index, note, window, cx))
            .collect();
        div()
            .flex()
            .ml(self.grid.content - self.grid.feed)
            .w(self.grid.feed)
            .gap(px(GAP))
            .pb(px(GAP))
            .children(cards)
            .into_any_element()
    }

    fn render_card(
        &mut self,
        index: usize,
        note: &Arc<FolioItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = SharedString::from(note.note_path.clone());
        let mut extra = self.extras.read(cx).of(&path).cloned().unwrap_or_default();
        let covers = self.covers.read(cx);
        extra.cover = extra.cover.filter(|cover| !covers.has_failed(cover));
        let picture = extra.cover.as_ref().and_then(|cover| {
            self.covers
                .update(cx, |covers, cx| covers.picture(cover, cx))
        });
        let limit = match extra.cover {
            Some(_) => 1,
            None => PREVIEW_LINES,
        };
        let lines = self.preview_of(note, limit, window, cx);
        let theme = cx.theme();
        let (colors, text) = (theme.colors, theme.scale.text);
        let is_selected = self.selected.as_ref() == Some(&path);
        let edge = |color, width: f32, inset| BoxShadow {
            inset,
            ..ring(width, color)
        };
        let outline = match is_selected {
            true => edge(colors.border_strong, 1.5, false),
            false => edge(colors.border_default, 1., true),
        };
        let fill = card_fill(theme);
        let title_line = (text.base * TITLE_LEADING).floor();
        let preview_line = (text.sm * PREVIEW_LEADING).floor();
        let least = px(26. + LINE_GAP) + title_line + preview_line * PREVIEW_LINES as f32;
        let (clicked, pressed, asked) = (path.clone(), path.clone(), path.clone());
        let card = div()
            .id(path.clone())
            .debug_selector(|| format!("activity-card:{path}"))
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(LINE_GAP))
            .w(self.grid.card)
            .min_h(least)
            .px(px(SIDE))
            .pt(px(TOP))
            .pb(px(SIDE))
            .overflow_hidden()
            .rounded(theme.radius.r8)
            .bg(fill)
            .shadow(vec![outline])
            .when(!is_selected, |card| {
                let hovered = edge(colors.border_strong, 1., true);
                card.hover(move |style| style.shadow(vec![hovered]))
            })
            .tab_index(0)
            .focus_ring(cx)
            .on_click(cx.listener(
                move |pane, event: &ClickEvent, _, cx| match event.click_count() {
                    _ if event.is_keyboard() => {}
                    1 => pane.select(&clicked, cx),
                    _ => pane.context.peek_or_open(clicked.clone(), cx),
                },
            ))
            .on_key_down(cx.listener(move |pane, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "enter" => pane.context.peek_or_open(pressed.clone(), cx),
                    "space" => pane.select(&pressed, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |pane, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    if let Some(menu) = pane.archive_menu(&asked, cx) {
                        show_context_menu(menu, event.position, window, cx);
                    }
                }),
            )
            .child(self.render_top(note, extra.tasks, cx))
            .children(
                extra
                    .cover
                    .is_some()
                    .then(|| self.render_picture(picture, cx)),
            )
            .child(Self::render_preview(&lines, preview_line, cx))
            .hinted(t!("collections.boardCard.openHint"))
            .named(Role::Button, note.title.clone())
            .aria_selected(is_selected);
        self.rise(index, card, cx)
    }

    fn rise(
        &self,
        index: usize,
        card: impl IntoElement + Styled + 'static,
        cx: &App,
    ) -> AnyElement {
        if !self.is_new || cx.reduce_motion() {
            return card.into_any_element();
        }
        let delay = STEP * LAST_STEP.min(index as u32);
        let whole = delay + SPRING_SNAPPY;
        let animation = gpui::Animation::new(whole);
        let start = delay.as_secs_f32() / whole.as_secs_f32();
        card.with_animation(("card-rise", index), animation, move |card, progress| {
            let progress = ((progress - start) / (1. - start)).clamp(0., 1.);
            let progress = Curve::SpringSnappy.sample(progress);
            card.opacity(progress.clamp(0., 1.))
                .top(px(RISE * (1. - progress)))
        })
        .into_any_element()
    }

    fn select(&mut self, path: &SharedString, cx: &mut Context<Self>) {
        self.selected = Some(path.clone());
        cx.notify();
    }

    fn archive_menu(&self, path: &SharedString, cx: &Context<Self>) -> Option<Menu> {
        let files = self.context.files.read(cx);
        if !self.context.settings(cx).archive.enabled || !matches!(files.archived(), Some(Ok(_))) {
            return None;
        }
        let is_archived = files.is_archived(path);
        let label = match is_archived {
            true => t!("noteCollections.unarchive"),
            false => t!("noteCollections.archive"),
        };
        let (context, path) = (self.context.clone(), path.to_string());
        Some(Menu::new().item(MenuItem::new(label, move |window, cx| {
            context.set_archived(vec![path.clone()], !is_archived, window, cx);
        })))
    }

    fn render_top(
        &self,
        note: &FolioItem,
        tasks: Option<(u32, u32)>,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (colors, text, icon) = (theme.colors, theme.scale.text, theme.scale.icon);
        let look = self.context.files.read(cx).appearance(&note.note_path);
        let color = look.and_then(|look| look.color.as_deref());
        let color = color.and_then(TextColor::from_id);
        let color = color.map(|color| color.resolve(theme));
        let glyph = look
            .and_then(|look| look.icon.as_deref())
            .and_then(appearance_glyph);
        let title = SharedString::from(display_name_from_path(&note.note_path).to_owned());
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(TITLE_ROOM))
            .when(tasks.is_none(), |top| top.pr(px(TITLE_ROOM)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.))
                    .text_size(text.base)
                    .font_weight(FontWeight::MEDIUM)
                    .line_height((text.base * TITLE_LEADING).floor())
                    .text_color(color.unwrap_or(colors.text_primary))
                    .children(glyph.map(|glyph| {
                        div()
                            .flex_none()
                            .pt(px(1.))
                            .text_color(color.unwrap_or(colors.text_tertiary))
                            .child(glyph.size(icon.md))
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(title),
                    ),
            )
            .children(tasks.map(|(done, total)| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .pt(px(1.))
                    .text_size(text.xs)
                    .line_height(text.xs * 1.25)
                    .font_weight(FontWeight::MEDIUM)
                    .font_features(tabular())
                    .text_color(mix(colors.interactive_accent, 62., colors.text_primary))
                    .child(TaskProgress::new(done, total))
                    .child(format!("{done}/{total}"))
            }))
    }

    fn picture_height(&self, picture: &ImageSource) -> Pixels {
        let least = px(THUMBNAIL_HEIGHT);
        let ImageSource::Render(picture) = picture else {
            return least;
        };
        let size = picture.size(0);
        let width = self.grid.card - px(SIDE * 2.);
        (width * (size.height.0 as f32 / size.width.0.max(1) as f32)).max(least)
    }

    fn render_picture(&self, picture: Option<ImageSource>, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let radius = theme.radius.md;
        let around_corners = (radius * ROUND_CORNER_REACH).ceil();
        let shown = div()
            .size_full()
            .p(px(1.))
            .overflow_hidden()
            .rounded(radius)
            .bg(theme.colors.bg_secondary)
            .children(picture.map(|picture| {
                let height = self.picture_height(&picture);
                img(picture)
                    .w_full()
                    .h(height)
                    .rounded_t(radius)
                    .object_fit(ObjectFit::Cover)
            }));
        div()
            .relative()
            .flex_none()
            .h(px(THUMBNAIL_HEIGHT))
            .w_full()
            .child(shown)
            .child(
                div()
                    .absolute()
                    .inset(-around_corners)
                    .rounded(radius + around_corners)
                    .border(around_corners)
                    .border_color(card_fill(theme)),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(radius)
                    .border_1()
                    .border_color(theme.colors.border_light),
            )
    }

    fn render_preview(lines: &[ShownLine], height: Pixels, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let preview = div()
            .flex()
            .flex_col()
            .flex_none()
            .min_w_0()
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::NORMAL)
            .line_height(height)
            .text_color(colors.text_secondary);
        if lines.is_empty() {
            return preview
                .text_color(colors.text_tertiary)
                .child(t!("activity.noPreviewYet"));
        }
        preview.children(lines.iter().map(|line| {
            div()
                .truncate()
                .map(|text| match line.kind {
                    PreviewLineKind::Heading => text
                        .text_color(colors.text_primary)
                        .font_weight(FontWeight::MEDIUM),
                    PreviewLineKind::Quote | PreviewLineKind::Code => {
                        text.text_color(colors.text_tertiary)
                    }
                    _ => text,
                })
                .child(line.text.clone())
        }))
    }
}

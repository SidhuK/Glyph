use std::{path::Path, rc::Rc, sync::Arc, time::Duration};

use glyph_core::{
    api::AttachmentEntry,
    attachment_filters::{AttachmentTotals, AttachmentUsage, format_bytes},
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Context, FontWeight, IntoElement, Render,
    Window, div, prelude::*, px,
};

use super::{
    AttachmentsPane,
    outcome::trash_outcome,
    row::{AttachmentRow, HEIGHT, OVERHANG},
    text,
};
use crate::{
    assets::IconName,
    i18n::app_language,
    settings::{
        panes::frame,
        parts::{ROW_INSET, Section, error_notice},
    },
    shell::open_outside,
    t,
    theme::ActiveTheme as _,
    ui::{Icon, IconButton, virtual_rows},
};

const MAX_HEIGHT: f32 = 520.;
const RESCAN_OUTDENT: f32 = -7.;
const SPIN: Duration = Duration::from_millis(900);

fn note(message: gpui::SharedString, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .text_size(theme.scale.text.sm)
        .text_color(theme.colors.text_secondary)
        .child(message)
}

impl AttachmentsPane {
    fn summary(&self, cx: &App) -> AnyElement {
        let Some(entries) = &self.entries else {
            return note(text("scanning"), cx).into_any_element();
        };
        let unused = AttachmentTotals::of(entries.iter().filter(|entry| entry.is_unused()));
        if unused.count == 0 {
            return note(text("summary.clear"), cx).into_any_element();
        }
        let theme = cx.theme();
        let facts = t!(
            "settings.general:attachments.summary.facts",
            unused = unused.count,
            total = entries.len()
        );
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(theme.scale.text.xl)
                            .line_height(theme.scale.leading(theme.scale.text.xl, 1.2))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.colors.text_primary)
                            .child(format_bytes(unused.bytes, app_language())),
                    )
                    .child(note(text("summary.reclaimable"), cx)),
            )
            .child(note(facts, cx).text_size(theme.scale.text.xs))
            .into_any_element()
    }

    fn rescan_button(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let icon = Icon::new(IconName::ArrowReloadHorizontalIcon)
            .size(theme.scale.icon.md)
            .color(theme.colors.text_secondary);
        if self.scanning.is_some() {
            return div()
                .flex()
                .size(px(28.))
                .mr(px(RESCAN_OUTDENT))
                .items_center()
                .justify_center()
                .opacity(0.5)
                .with_animation(
                    "scanning",
                    Animation::new(SPIN).repeat(),
                    move |button, turn| button.child(icon.clone().turn(turn)),
                )
                .into_any_element();
        }
        let button = IconButton::new("rescan", IconName::ArrowReloadHorizontalIcon)
            .size(px(28.))
            .icon_size(theme.scale.icon.md)
            .hint(text("rescan"))
            .on_click(cx.listener(|attachments, _, _, cx| {
                attachments.outcome = None;
                attachments.scan(cx);
            }));
        div()
            .mr(px(RESCAN_OUTDENT))
            .child(button)
            .into_any_element()
    }

    fn toggle(&mut self, path: &str, cx: &mut Context<Self>) {
        self.filters.toggle(path);
        cx.notify();
    }

    fn row(&self, entry: &AttachmentEntry, cx: &mut Context<Self>) -> AttachmentRow {
        let space = self
            .pane
            .context
            .as_ref()
            .map(|context| context.space.clone());
        let file: Arc<Path> = Path::new(space.unwrap_or_default().as_ref())
            .join(&entry.rel_path)
            .into();
        let picture = entry.has_thumbnail().then(|| {
            let file = file.clone();
            self.thumbs
                .update(cx, |thumbs, cx| thumbs.picture(file, cx))
        });
        let (toggler, toggled) = (cx.entity(), entry.rel_path.clone());
        let revealed = file.clone();
        AttachmentRow {
            entry: entry.clone(),
            picture: picture.flatten(),
            is_selected: self.filters.is_selected(entry),
            on_toggle: Rc::new(move |_, cx| {
                toggler.update(cx, |attachments, cx| attachments.toggle(&toggled, cx));
            }),
            on_open: Rc::new(move |_, cx| open_outside(file.to_path_buf(), cx)),
            on_reveal: Rc::new(move |_, cx| cx.reveal_path(&revealed)),
        }
    }

    fn list(&self, cx: &Context<Self>) -> Option<AnyElement> {
        self.entries.as_ref()?;
        let shown = self.filters.visible(self.entries());
        if shown.is_empty() {
            let is_plain = self.filters.usage == AttachmentUsage::Unused
                && self.filters.query.trim().is_empty();
            let key = if is_plain {
                "emptyUnused"
            } else {
                "emptyFiltered"
            };
            let empty = note(text(key), cx).flex().justify_center().py(px(24.));
            return Some(empty.into_any_element());
        }
        let shown: Rc<Vec<AttachmentEntry>> = Rc::new(shown.into_iter().cloned().collect());
        let height = (shown.len() as f32 * HEIGHT).min(MAX_HEIGHT);
        let attachments = cx.entity();
        let rows = virtual_rows(
            "attachments",
            shown.len(),
            &self.scroll,
            move |range, _, cx| {
                attachments.update(cx, |attachments, cx| {
                    let rows = range.map(|index| {
                        let row = attachments.row(&shown[index], cx);
                        div().id(index).child(row)
                    });
                    rows.collect()
                })
            },
        );
        let list = div().h(px(height)).mx(px(-OVERHANG)).child(rows);
        Some(list.into_any_element())
    }
}

impl Render for AttachmentsPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let place = self.pane.place(&["attachments-browser"], cx);
        let storage = Section::new(text("storageTitle")).placed(place);
        if self.pane.context.is_none() {
            let empty = note(text("noSpace"), cx)
                .flex()
                .justify_center()
                .py(px(24.))
                .px(px(ROW_INSET));
            let content = vec![storage.element(empty).into_any_element()];
            return frame(&self.pane, content, cx);
        }
        let band = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .py(px(16.))
            .px(px(ROW_INSET))
            .child(self.summary(cx))
            .children(self.error.clone().map(|error| error_notice(error, cx)))
            .children(
                self.outcome
                    .as_ref()
                    .map(|outcome| trash_outcome(outcome, cx)),
            );
        let storage = storage.aside(self.rescan_button(cx)).element(band);
        let files = Section::new(text("filesTitle"))
            .description(text("footnote"))
            .element(
                div()
                    .flex()
                    .flex_col()
                    .px(px(ROW_INSET))
                    .pb(px(8.))
                    .child(self.toolbar(window, cx))
                    .child(self.list_header(cx))
                    .children(self.list(cx)),
            );
        let content = vec![storage.into_any_element(), files.into_any_element()];
        frame(&self.pane, content, cx)
    }
}

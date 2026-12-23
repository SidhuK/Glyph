use glyph_core::{
    api::{AttachmentEntry, AttachmentKind},
    attachment_filters::format_bytes,
    rel_path::parent_dir,
};
use gpui::{
    App, FontWeight, ImageSource, IntoElement, ObjectFit, RenderOnce, SharedString, Window, div,
    img, prelude::*, px,
};
use gpui_base::Selectable;

use super::{text, thumbs};
use crate::{
    assets::IconName,
    i18n::app_language,
    t,
    theme::{ActiveTheme as _, ring},
    ui::{
        Checkbox, FloatingSurface, FocusRing as _, HoverFill, HoverFilled as _, Icon, IconButton,
        Named as _, popover,
    },
};

pub(super) const HEIGHT: f32 = 52.;
pub(super) const SIZE_COLUMN: f32 = 76.;
pub(super) const ACTIONS_COLUMN: f32 = 56.;
pub(super) const OVERHANG: f32 = 8.;
pub(super) const CHECK: f32 = 13.;
const GROUP: &str = "attachment-row";
const NOTES_WIDTH: f32 = 300.;
const NOTES_HEIGHT: f32 = 200.;

type Handler = std::rc::Rc<dyn Fn(&mut Window, &mut App)>;

fn kind_icon(kind: AttachmentKind) -> IconName {
    match kind {
        AttachmentKind::Image => IconName::Image01Icon,
        AttachmentKind::Pdf => IconName::Pdf01Icon,
        AttachmentKind::Audio => IconName::MusicNote01Icon,
        AttachmentKind::Video => IconName::Video01Icon,
        AttachmentKind::Document => IconName::Doc01Icon,
        AttachmentKind::Archive => IconName::FileZipIcon,
    }
}

#[derive(IntoElement)]
struct UsedIn {
    label: SharedString,
    open: bool,
}

impl Selectable for UsedIn {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for UsedIn {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .id("used-in-trigger")
            .named_button(self.label.clone())
            .aria_expanded(self.open)
            .flex_none()
            .mx(px(-4.))
            .px(px(4.))
            .rounded(theme.radius.sm)
            .when(self.open, |button| {
                button.bg(colors.bg_active).text_color(colors.text_primary)
            })
            .hover_fill(HoverFill::new(colors.bg_active, theme.radius.sm))
            .hover(move |style| style.text_color(colors.text_primary))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(self.label)
    }
}

fn used_in(notes: Vec<String>) -> impl IntoElement {
    let trigger = UsedIn {
        label: t!("settings.general:attachments.usedIn", count = notes.len()),
        open: false,
    };
    popover("used-in")
        .trigger(trigger)
        .content(move |_, _, cx| {
            let theme = cx.theme();
            let colors = theme.colors;
            FloatingSurface::new()
                .w(px(NOTES_WIDTH))
                .py(px(10.))
                .px(px(12.))
                .child(
                    div()
                        .mb(px(8.))
                        .text_size(theme.scale.text.xs)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(colors.text_tertiary)
                        .child(text("referencedBy")),
                )
                .child(
                    div()
                        .id("notes")
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .max_h(px(NOTES_HEIGHT))
                        .overflow_y_scroll()
                        .children(notes.iter().map(|note| {
                            div()
                                .flex_none()
                                .truncate()
                                .text_size(theme.scale.text.sm)
                                .text_color(colors.text_primary)
                                .child(note.clone())
                        })),
                )
        })
}

fn thumb(kind: AttachmentKind, picture: Option<ImageSource>, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    div()
        .flex()
        .flex_none()
        .size(px(thumbs::SIZE))
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(theme.radius.md)
        .bg(colors.bg_hover)
        .shadow(vec![ring(1., colors.border_light)])
        .map(|thumb| match picture {
            Some(picture) => thumb.child(
                img(picture)
                    .size_full()
                    .rounded(theme.radius.md)
                    .object_fit(ObjectFit::Cover),
            ),
            None => thumb.child(
                Icon::new(kind_icon(kind))
                    .size(theme.scale.icon.sm)
                    .color(colors.text_tertiary),
            ),
        })
}

#[derive(IntoElement)]
pub(super) struct AttachmentRow {
    pub entry: AttachmentEntry,
    pub picture: Option<ImageSource>,
    pub is_selected: bool,
    pub on_toggle: Handler,
    pub on_open: Handler,
    pub on_reveal: Handler,
}

impl RenderOnce for AttachmentRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let entry = self.entry;
        let is_unused = entry.is_unused();
        let thumb = thumb(entry.kind, self.picture, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let folder = match parent_dir(&entry.rel_path) {
            "" => text("spaceRoot"),
            folder => folder.to_owned().into(),
        };
        let dot = entry.name.rfind('.').filter(|dot| *dot > 0);
        let (stem, extension) = entry.name.split_at(dot.unwrap_or(entry.name.len()));
        let name = div()
            .flex()
            .min_w_0()
            .text_size(theme.scale.text.sm)
            .text_color(colors.text_primary)
            .child(div().min_w_0().truncate().child(stem.to_owned()))
            .child(div().flex_none().child(extension.to_owned()));
        let path = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .text_size(theme.scale.text.xs)
            .text_color(colors.text_tertiary)
            .child(div().min_w_0().truncate().child(folder))
            .when(!is_unused, |path| {
                path.child("·").child(used_in(entry.referenced_by.clone()))
            });
        let toggle = self.on_toggle.clone();
        let check = div().flex_none().w(px(CHECK)).when(is_unused, |slot| {
            slot.child(
                Checkbox::new("selected", self.is_selected, move |_, window, cx| {
                    cx.stop_propagation();
                    toggle(window, cx);
                })
                .size(px(CHECK)),
            )
        });
        let (on_toggle, on_open, on_reveal) = (self.on_toggle, self.on_open, self.on_reveal);
        let action = |id: &'static str, icon, hint: &str, on_click: Handler| {
            IconButton::new(id, icon)
                .size(px(24.))
                .icon_size(theme.scale.icon.sm)
                .hint(text(hint))
                .on_click(move |_, window, cx| on_click(window, cx))
        };
        div()
            .id("attachment")
            .group(GROUP)
            .flex()
            .h(px(HEIGHT))
            .px(px(OVERHANG))
            .items_center()
            .gap(px(10.))
            .rounded(theme.radius.md)
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .when(self.is_selected, |row| row.bg(colors.bg_active))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(12.))
                    .child(check)
                    .child(thumb)
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .min_w_0()
                            .gap(px(2.))
                            .child(name)
                            .child(path),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .w(px(SIZE_COLUMN))
                    .text_size(theme.scale.text.xs)
                    .text_color(colors.text_tertiary)
                    .child(format_bytes(entry.size, app_language())),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .gap(px(2.))
                    .w(px(ACTIONS_COLUMN))
                    .opacity(0.)
                    .group_hover(GROUP, |style| style.opacity(1.))
                    .child(action("open", IconName::LinkSquare01Icon, "open", on_open))
                    .child(action(
                        "reveal",
                        IconName::FolderOpenIcon,
                        "reveal",
                        on_reveal,
                    )),
            )
            .when(is_unused, |row| {
                row.cursor_pointer()
                    .on_click(move |_, window, cx| on_toggle(window, cx))
            })
    }
}

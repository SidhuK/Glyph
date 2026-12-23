use glyph_core::api::PdfLock;
use gpui::{
    Context, IntoElement, ParentElement as _, SharedString, Styled as _, div, prelude::*, px,
};

use super::{Reader, Tool};
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{Icon, IconButton, tabular},
};

const HEIGHT: f32 = 36.;
const BUTTON_WIDTH: f32 = 41.;
const TOOLS: [(Tool, IconName, &str); 3] = [
    (Tool::Select, IconName::Cursor01Icon, "pdf.toolSelect"),
    (
        Tool::Highlight,
        IconName::HighlighterIcon,
        "pdf.toolHighlight",
    ),
    (Tool::Text, IconName::TextFontIcon, "pdf.toolText"),
];

impl Reader {
    fn status(&self) -> (Option<IconName>, SharedString, bool) {
        if let Some(error) = self.saving.error() {
            return (None, error.clone(), true);
        }
        let locked = self.lock.map(|lock| match lock {
            PdfLock::Protected => t!("pdf.readOnlyProtected"),
            PdfLock::Signed => t!("pdf.readOnlySigned"),
            PdfLock::Damaged => t!("pdf.readOnlyDamaged"),
        });
        match locked {
            Some(locked) => (Some(IconName::InformationCircleIcon), locked.into(), false),
            None if self.saving.is_dirty() => (
                Some(IconName::Loading03Icon),
                t!("pdf.saving").into(),
                false,
            ),
            None => (
                Some(IconName::Tick02Icon),
                t!("pdf.savedInFile").into(),
                false,
            ),
        }
    }

    pub(super) fn render_toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let button = |id: &'static str, icon: IconName, size: f32| {
            IconButton::new(id, icon)
                .size(px(26.))
                .width(px(BUTTON_WIDTH))
                .icon_size(px(size))
        };
        let separator = || {
            div()
                .flex_none()
                .w(px(1.))
                .h(px(16.))
                .mx(px(4.))
                .bg(colors.border_default)
        };
        let muted = |text: String| {
            div()
                .flex_none()
                .px(px(4.))
                .font_features(tabular())
                .child(text)
        };
        let scale = self.layout.as_ref().map_or(1., |layout| layout.scale());
        let (icon, status, is_error) = self.status();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .h(px(HEIGHT))
            .px(px(10.))
            .border_b_1()
            .border_color(colors.border_light)
            .bg(colors.bg_primary)
            .text_color(colors.text_secondary)
            .text_size(theme.scale.text.xs)
            .whitespace_nowrap()
            .overflow_hidden()
            .child(muted(
                t!(
                    "pdf.pageOf",
                    page = self.current_page() + 1,
                    count = self.shapes.len()
                )
                .to_string(),
            ))
            .child(separator())
            .child(
                button("pdf-zoom-out", IconName::MinusSignIcon, 14.)
                    .hint(t!("pdf.zoomOut"))
                    .on_click(cx.listener(|reader, _, _, cx| reader.zoom_out(cx))),
            )
            .child(muted(format!("{}%", (scale * 100.).round())))
            .child(
                button("pdf-zoom-in", IconName::PlusSignIcon, 14.)
                    .hint(t!("pdf.zoomIn"))
                    .on_click(cx.listener(|reader, _, _, cx| reader.zoom_in(cx))),
            )
            .child(separator())
            .children(TOOLS.map(|(tool, icon, label)| {
                let is_chosen = self.tool == tool;
                let button = button(label, icon, 15.)
                    .hint(t!(label))
                    .when(is_chosen, |button| button.color(colors.text_primary))
                    .disabled(tool != Tool::Select && !self.can_edit())
                    .on_click(cx.listener(move |reader, _, _, cx| reader.set_tool(tool, cx)));
                div()
                    .rounded(px(6.))
                    .when(is_chosen, |chosen| chosen.bg(colors.bg_hover))
                    .child(button)
            }))
            .child(separator())
            .child(
                button("pdf-copy-link", IconName::Link01Icon, 15.)
                    .hint(t!("pdf.copyPageLink"))
                    .on_click(cx.listener(|reader, _, window, cx| {
                        reader.copy_page_link(window, cx);
                    })),
            )
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .min_w_0()
                    .when(is_error, |status| status.text_color(colors.text_error))
                    .children(
                        icon.map(|icon| Icon::new(icon).size(px(13.)).color(colors.text_secondary)),
                    )
                    .child(div().min_w_0().truncate().child(status)),
            )
    }
}

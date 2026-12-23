use std::rc::Rc;

use gpui::{App, ClickEvent, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};

use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Icon},
};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct FolderButton {
    folder: SharedString,
    error: Option<SharedString>,
    on_click: ClickHandler,
}

impl FolderButton {
    pub fn new(
        folder: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            folder: folder.into(),
            error: None,
            on_click: Rc::new(on_click),
        }
    }

    pub fn error(mut self, error: Option<SharedString>) -> Self {
        self.error = error;
        self
    }
}

fn breadcrumb(folder: &str) -> SharedString {
    match folder.rsplit_once('/') {
        Some((above, _)) => above.replace('/', " / ").into(),
        None => t!("editor:extract.topLevel"),
    }
}

impl RenderOnce for FolderButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let failed = self.error.is_some();
        let name = match self.folder.rsplit('/').next() {
            Some(name) if !name.is_empty() => SharedString::from(name.to_owned()),
            _ => t!("editor:extract.spaceRoot"),
        };
        let line = |text: SharedString| div().max_w_full().truncate().child(text);
        div()
            .id("destination-folder")
            .flex()
            .w_full()
            .items_center()
            .min_h(px(40.))
            .px(px(10.))
            .py(px(7.))
            .gap(px(9.))
            .border_1()
            .rounded(theme.radius.md)
            .border_color(if failed {
                colors.status_danger_border
            } else {
                colors.border_default
            })
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .tab_index(0)
            .inner_focus_ring(cx)
            .on_click(move |event, window, cx| (self.on_click)(event, window, cx))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(theme.scale.icon.xl3)
                    .rounded(theme.radius.md)
                    .bg(fade(colors.bg_secondary, 76.))
                    .child(
                        Icon::new(IconName::Folder03Icon)
                            .size(theme.scale.icon.md)
                            .color(colors.text_secondary),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        line(name)
                            .text_size(theme.scale.text.base)
                            .font_weight(gpui::FontWeight::SEMIBOLD),
                    )
                    .child(
                        line(self.error.unwrap_or_else(|| breadcrumb(&self.folder)))
                            .text_size(theme.scale.text.sm)
                            .text_color(colors.text_tertiary),
                    ),
            )
    }
}

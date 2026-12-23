use glyph_core::{home::folders_above, rel_path::basename};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, Role, SharedString, Window, div, prelude::*,
    px,
};

use super::{
    colors::FolderColors, dates::HomeDates, layout::HEADING_HEIGHT, mini_folder::mini_folder,
    page::HomePage, scene::Scene,
};
use crate::{
    i18n::app_language,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Named as _, tabular},
};

const TITLE: f32 = 15.;
const TITLE_LEADING: f32 = 22.;
const SMALL: f32 = 13.;
const GAP: f32 = 9.;
const SLASH: f32 = 0.5;

fn heading_button(
    id: impl Into<SharedString>,
    label: SharedString,
    size: f32,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let colors = cx.theme().colors;
    div()
        .id(id.into())
        .flex_none()
        .text_size(px(size))
        .line_height(px(TITLE_LEADING))
        .font_weight(FontWeight::MEDIUM)
        .text_color(colors.text_secondary)
        .rounded(px(4.))
        .cursor_pointer()
        .hover(move |style| style.text_color(colors.text_primary))
        .tab_index(0)
        .inner_focus_ring(cx)
        .named(Role::Button, label.clone())
        .child(label)
}

impl HomePage {
    fn open_above(&mut self, path: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.show_span(None, cx);
        let scene = self.scene.clone();
        let place = scene.as_ref().and_then(|scene| scene.view.place.as_deref());
        if path != place {
            self.show_place(path, window, cx);
        }
    }

    fn render_above(&self, scene: &Scene, cx: &Context<Self>) -> Option<AnyElement> {
        let place = scene.view.place.as_deref()?;
        let mut above = folders_above(place);
        if scene.request.span.is_some() {
            above.push(place);
        }
        let whole = (None, t!("sidebar.allNotes"));
        let folders = above.into_iter().map(|path| {
            let name = SharedString::from(basename(path).to_owned());
            (Some(path.to_owned()), name)
        });
        let steps = std::iter::once(whole).chain(folders).map(|(path, name)| {
            let id = format!("home-above:{}", path.as_deref().unwrap_or_default());
            div()
                .flex()
                .flex_none()
                .gap(px(GAP))
                .child(heading_button(id, name, TITLE, cx).on_click(cx.listener(
                    move |page, _, window, cx| page.open_above(path.as_deref(), window, cx),
                )))
                .child(div().opacity(SLASH).child("/"))
        });
        Some(
            div()
                .flex()
                .flex_none()
                .gap(px(GAP))
                .text_size(px(TITLE))
                .line_height(px(TITLE_LEADING))
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().colors.text_secondary)
                .children(steps)
                .into_any_element(),
        )
    }

    fn render_close(&self, scene: &Scene, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let has_span = scene.request.span.is_some();
        let is_filtered = scene.request.scope.name().is_some() && scene.view.place.is_none();
        (has_span || is_filtered).then(|| {
            heading_button("home-close", t!("home.close"), SMALL, cx)
                .debug_selector(|| "home-close".into())
                .ml_auto()
                .on_click(cx.listener(move |page, _, window, cx| match has_span {
                    true => page.show_span(None, cx),
                    false => page.show_place(None, window, cx),
                }))
        })
    }

    pub(super) fn render_heading(
        &self,
        scene: &Scene,
        top: f32,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let span = scene.request.span;
        let scope_name = scene.request.scope.name().map(SharedString::from);
        let place = scene.view.place.as_deref();
        let count = scene.activity.count;
        let today = HomeDates::new(cx).today();
        let title: SharedString = match (span, &scope_name) {
            (Some(span), _) => span.label(today, app_language()).into(),
            (None, Some(name)) => name.clone(),
            (None, None) if scene.activity.folders.is_empty() => return None,
            (None, None) => t!("home.recent"),
        };
        let count = match (span, scope_name) {
            (None, None) => None,
            (Some(_), Some(name)) if place.is_none() => {
                Some(t!("home.noteCountIn", count = count, name = name))
            }
            _ => Some(t!("home.noteCount", count = count)),
        };
        let theme = cx.theme();
        let folder = place
            .filter(|_| span.is_none())
            .map(|place| mini_folder(FolderColors::mini(self.folder_color(place), theme)));
        Some(
            div()
                .absolute()
                .top(px(top))
                .left_0()
                .flex()
                .items_center()
                .gap(px(GAP))
                .w_full()
                .h(px(HEADING_HEIGHT))
                .pt(px(6.))
                .pb(px(HEADING_HEIGHT - 6. - TITLE_LEADING))
                .children(self.render_above(scene, cx))
                .children(folder)
                .child(
                    div()
                        .debug_selector(|| "home-title".into())
                        .min_w_0()
                        .truncate()
                        .text_size(px(TITLE))
                        .line_height(px(TITLE_LEADING))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.colors.text_primary)
                        .child(title),
                )
                .children(count.map(|count| {
                    div()
                        .flex_none()
                        .text_size(px(SMALL))
                        .line_height(px(TITLE_LEADING))
                        .font_weight(FontWeight::NORMAL)
                        .font_features(tabular())
                        .text_color(theme.colors.text_secondary)
                        .child(count)
                }))
                .children(self.render_close(scene, cx)),
        )
    }
}

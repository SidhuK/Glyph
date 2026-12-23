use glyph_core::rel_path::is_markdown_path;
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, MouseButton, MouseDownEvent, Pixels, Role,
    SharedString, Window, div, prelude::*, px,
};

use super::{
    PaneArea, PaneSnapshot,
    crumb_menus::{MENU_WIDTH, crumb_menu},
    trail::{Crumb, Part, trail},
};
use crate::{
    assets::IconName,
    shell::ShellContext,
    t,
    theme::ActiveTheme as _,
    ui::{
        Button, ButtonVariant, DropdownMenu, FocusRing as _, Hinted as _, HoverFill,
        HoverFilled as _, Icon, Menu, MenuItem, Named as _, WindowDrag as _, appearance_glyph,
        show_context_menu,
    },
};

const FOLDER_WIDTH: f32 = 160.;
const FILE_WIDTH: f32 = 280.;
const FILE_SHARE: f32 = 0.3;
const CRUMB_HEIGHT: f32 = 28.;

pub(super) fn opens_crumb_menu(
    context: &ShellContext,
    part: Part,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + use<> {
    let context = context.clone();
    move |event, window, cx| {
        let menu = crumb_menu(&context, &part);
        show_context_menu(menu, event.position, window, cx);
    }
}

impl PaneArea {
    pub(super) fn render_crumbs(
        &mut self,
        pane: &PaneSnapshot,
        path: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title_width = (window.viewport_size().width * FILE_SHARE).min(px(FILE_WIDTH));
        let mut items = Vec::new();
        for crumb in trail(path) {
            let (separator, content, is_file) = match crumb {
                Crumb::Hidden(parts) => (
                    Some(self.render_separator(cx).into_any_element()),
                    self.render_hidden(parts, cx).into_any_element(),
                    false,
                ),
                Crumb::Part(part) => {
                    let separator = part
                        .parent
                        .as_ref()
                        .map(|parent| self.render_browse(parent, cx).into_any_element());
                    let content = if part.is_file && is_markdown_path(&part.path) {
                        self.render_title(pane, &part, title_width, cx)
                    } else {
                        self.render_part(&part, title_width, cx).into_any_element()
                    };
                    (separator, content, part.is_file)
                }
            };
            items.push(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .when(is_file, |item| item.flex_shrink_0().max_w_full())
                    .children(separator)
                    .child(content),
            );
        }
        div()
            .flex()
            .min_w_0()
            .items_center()
            .overflow_hidden()
            .text_size(cx.theme().scale.text.sm)
            .children(items)
            .into_any_element()
    }

    fn render_separator(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div().flex_none().mx(px(2.)).child(
            Icon::new(IconName::ArrowRight01Icon)
                .size(theme.scale.icon.xs)
                .color(theme.colors.text_tertiary),
        )
    }

    fn render_part(
        &self,
        part: &Part,
        title_width: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let look = self.context.files.read(cx).appearance(&part.path);
        let icon = look.and_then(|look| appearance_glyph(look.icon.as_deref()?));
        let (context, folder, menu_part) = (self.context.clone(), part.path.clone(), part.clone());
        let role = match part.is_file {
            true => Role::Label,
            false => Role::Button,
        };
        div()
            .id(part.path.clone())
            .keeps_window_still()
            .flex()
            .h(px(CRUMB_HEIGHT))
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .px(px(7.))
            .rounded(theme.radius.md)
            .when(!part.is_file, |item| {
                item.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            })
            .children(icon.map(|icon| icon.size(theme.scale.icon.sm)))
            .child(div().min_w_0().truncate().child(part.label.clone()))
            .map(|item| {
                if part.is_file {
                    return item
                        .max_w(title_width)
                        .text_color(colors.text_primary)
                        .font_weight(FontWeight::MEDIUM);
                }
                item.max_w(px(FOLDER_WIDTH))
                    .text_color(colors.text_tertiary)
                    .cursor_pointer()
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .hover(move |style| style.text_color(colors.text_primary))
                    .on_click(move |_, _, cx| context.show_in_tree(&folder, cx))
            })
            .on_mouse_down(
                MouseButton::Right,
                opens_crumb_menu(&self.context, menu_part),
            )
            .hinted(part.path.clone())
            .named(role, part.label.clone())
    }

    fn render_hidden(&self, parts: Vec<Part>, _: &mut Context<Self>) -> impl IntoElement + use<> {
        let context = self.context.clone();
        let title = t!("breadcrumbs.hiddenItems", count = parts.len() as i64);
        DropdownMenu::new(
            "hidden-breadcrumbs",
            Button::new("hidden-breadcrumbs-trigger", "…")
                .variant(ButtonVariant::Ghost)
                .hint(title),
            move |_, _| {
                Menu::new().items(parts.iter().map(|part| {
                    let (context, folder) = (context.clone(), part.path.clone());
                    MenuItem::new(part.label.clone(), move |_, cx| {
                        context.show_in_tree(&folder, cx);
                    })
                    .icon(IconName::Folder01Icon)
                }))
            },
        )
        .menu_width(px(MENU_WIDTH))
    }
}

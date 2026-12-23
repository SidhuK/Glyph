use glyph_core::rel_path::{display_name_from_path, parent_dir};
use gpui::{Context, FontWeight, IntoElement, SharedString, div, prelude::*, px, relative};

use super::{
    Kind, Mode, QuickNote,
    controls::{Choice, choices},
};
use crate::{
    assets::IconName,
    shell::{FolderPicker, main_context},
    t,
    theme::{ActiveTheme as _, color::mix},
    ui::{DropdownMenu, Icon, IconButton, Menu, MenuItem, Pressable, WindowDrag as _},
};

const MENU_WIDTH: f32 = 280.;
const TRAFFIC_LIGHTS: f32 = 78.;

struct Crumb {
    label: SharedString,
    path: String,
    dir: String,
    is_last: bool,
}

impl QuickNote {
    fn crumbs(&self, cx: &Context<Self>) -> Vec<Crumb> {
        let path = self.path(cx);
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        (1..=parts.len())
            .map(|count| {
                let (dir, name) = (parts[..count - 1].join("/"), parts[count - 1]);
                let is_last = count == parts.len();
                let label = match (is_last, &self.chosen) {
                    (true, None) => t!("quickNoteTarget.today"),
                    (true, Some(_)) => display_name_from_path(name).to_owned().into(),
                    (false, _) => name.to_owned().into(),
                };
                Crumb {
                    label,
                    path: parts[..count].join("/"),
                    dir,
                    is_last,
                }
            })
            .collect()
    }

    fn today_item(&self, dir: &str, cx: &Context<Self>) -> Option<MenuItem> {
        if dir != parent_dir(&self.today_path(cx)) {
            return None;
        }
        let note = cx.entity();
        let item = MenuItem::new(t!("quickNoteTarget.today"), move |window, cx| {
            note.update(cx, |note, cx| note.choose(None, window, cx));
        });
        let item = item.icon(IconName::StickyNote03Icon);
        Some(item.checked(self.chosen.is_none()))
    }

    fn crumb_menu(&self, dir: &str, cx: &Context<Self>) -> Menu {
        let title = match dir.rsplit('/').next() {
            Some(name) if !name.is_empty() => SharedString::from(name.to_owned()),
            _ => t!("breadcrumbs.space"),
        };
        let today = self.today_item(dir, cx);
        let Some(context) = main_context(cx) else {
            return Menu::new().label(title).items(today);
        };
        let note = cx.entity();
        FolderPicker::new(&context, move |path, window, cx| {
            note.update(cx, |note, cx| note.choose(Some(path), window, cx));
        })
        .only_notes()
        .menu(dir.to_owned().into(), Some(title), today)
    }

    fn render_crumb(
        &self,
        crumb: Crumb,
        pulse: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let resting = match crumb.is_last {
            true => colors.text_primary,
            false => colors.text_secondary,
        };
        let ink = match crumb.is_last {
            true => mix(colors.accent_color, pulse * 100., resting),
            false => resting,
        };
        let chevron = |icon| {
            Icon::new(icon)
                .size(theme.scale.icon.xs)
                .color(colors.text_quaternary)
        };
        let is_nested = !crumb.dir.is_empty();
        let menu = self.crumb_menu(&crumb.dir, cx);
        let trigger = Pressable::new(SharedString::from(format!("crumb-{}", crumb.path)))
            .selector(format!("crumb-{}", crumb.path))
            .h(px(24.))
            .min_w_0()
            .max_w(px(190.))
            .flex_shrink(1.)
            .px(px(6.))
            .gap(px(3.))
            .text_size(theme.scale.text.sm)
            .line_height(relative(1.4))
            .text_color(ink)
            .when(crumb.is_last, |crumb| crumb.font_weight(FontWeight::MEDIUM))
            .hover_fill(colors.bg_hover)
            .hover_ink(colors.text_primary)
            .hint(t!("quickNoteTarget.browse", name = crumb.label.clone()))
            .when(is_nested, |button| {
                button.child(
                    div()
                        .flex_none()
                        .mr(px(2.))
                        .child(chevron(IconName::ArrowRight01Icon)),
                )
            })
            .child(div().min_w_0().truncate().child(crumb.label))
            .when(crumb.is_last, |button| {
                button.child(
                    div()
                        .flex_none()
                        .ml(px(1.))
                        .child(chevron(IconName::ArrowDown01Icon)),
                )
            });
        DropdownMenu::new(
            SharedString::from(format!("crumb-menu-{}", crumb.path)),
            trigger,
            move |_, _| menu.clone(),
        )
        .menu_width(px(MENU_WIDTH))
        .flex()
        .min_w_0()
    }

    pub(super) fn render_header(
        &self,
        pulse: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let crumbs: Vec<_> = self
            .crumbs(cx)
            .into_iter()
            .map(|crumb| self.render_crumb(crumb, pulse, cx).into_any_element())
            .collect();
        let (kinds, modes, reset) = (cx.entity(), cx.entity(), cx.entity());
        let kind = choices(
            "quick-note-kind",
            self.kind,
            [
                Choice {
                    value: Kind::Note,
                    label: t!("quickNoteWindow.kindNote"),
                    keys: Some("⌘1"),
                },
                Choice {
                    value: Kind::Task,
                    label: t!("quickNoteWindow.kindTask"),
                    keys: Some("⌘2"),
                },
            ],
            move |kind, window, cx| {
                kinds.update(cx, |note, cx| note.choose_kind(kind, window, cx));
            },
            cx,
        );
        let mode = (self.kind == Kind::Note).then(|| {
            choices(
                "quick-note-mode",
                self.mode,
                [
                    Choice {
                        value: Mode::Append,
                        label: t!("quickNoteWindow.append"),
                        keys: None,
                    },
                    Choice {
                        value: Mode::New,
                        label: t!("quickNoteWindow.newNote"),
                        keys: None,
                    },
                ],
                move |mode, window, cx| {
                    modes.update(cx, |note, cx| note.choose_mode(mode, window, cx));
                },
                cx,
            )
        });
        let theme = cx.theme();
        let border = theme.colors.border_light;
        let reset = self.chosen.is_some().then(|| {
            IconButton::new("reset-target", IconName::NoteIcon)
                .size(px(24.))
                .icon_size(theme.scale.icon.md)
                .color(theme.colors.text_tertiary)
                .hint(t!("quickNoteTarget.resetToToday"))
                .on_click(move |_, window, cx| {
                    reset.update(cx, |note, cx| note.choose(None, window, cx));
                })
        });
        div()
            .id("quick-note-header")
            .drags_window()
            .flex()
            .flex_none()
            .min_h(px(38.))
            .items_center()
            .gap(px(12.))
            .pt(px(9.))
            .pr(px(16.))
            .pl(px(TRAFFIC_LIGHTS))
            .child(kind)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(4.))
                    .children(reset)
                    .child(
                        div()
                            .id("quick-note-crumbs")
                            .flex()
                            .min_w_0()
                            .min_h(px(26.))
                            .items_center()
                            .px(px(2.))
                            .py(px(1.))
                            .border_1()
                            .border_color(gpui::transparent_black())
                            .rounded(theme.radius.md)
                            .overflow_x_scroll()
                            .hover(move |style| style.border_color(border))
                            .children(crumbs),
                    ),
            )
            .children(mode)
    }
}

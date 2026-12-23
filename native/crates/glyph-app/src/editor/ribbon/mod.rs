mod button;
mod link_popover;
mod menus;

use gpui::{
    Anchor, Animation, AnimationExt as _, App, Context, Div, Entity, IntoElement, Window, div,
    prelude::*, px,
};

use super::{NoteEditor, Paint, note::Format};
use crate::{
    assets::IconName,
    commands::Command,
    t,
    theme::{ActiveTheme as _, ring},
    ui::{DropdownMenu, Menu, popover},
};

use button::RibbonButton;
use link_popover::LinkForm;
use menus::NoteMenu;
pub use menus::highlight_label;

const OFFSET: f32 = 12.;
const PADDING: f32 = 4.;
const AIR: f32 = 16.;
const ENTER_RISE: f32 = 2.;
const ENTER: std::time::Duration = std::time::Duration::from_millis(140);
pub const CLEARANCE: f32 = button::HEIGHT + PADDING * 2. + OFFSET + AIR;

type BuildMenu = fn(&NoteMenu, &App) -> Menu;

fn group() -> Div {
    div().flex().flex_none().items_center().gap(px(4.))
}

fn command_button(
    note: &Entity<NoteEditor>,
    icon: IconName,
    label: gpui::SharedString,
    active: bool,
    command: Command,
) -> RibbonButton {
    let note = note.downgrade();
    RibbonButton::new(icon, label)
        .active(active)
        .on_click(move |_, window, cx| {
            note.update(cx, |note, cx| {
                note.run(command, window, cx);
                if command != Command::InsertImage {
                    note.focus_text(window, cx);
                }
            })
            .ok();
        })
}

fn menu(
    id: &'static str,
    note: &Entity<NoteEditor>,
    trigger: RibbonButton,
    anchor: Anchor,
    build: BuildMenu,
) -> DropdownMenu<RibbonButton> {
    let note = note.downgrade();
    DropdownMenu::new(id, trigger, move |_, cx| match note.upgrade() {
        Some(note) => {
            let format = note.read(cx).active_format(cx);
            build(
                &NoteMenu {
                    note: &note,
                    format,
                },
                cx,
            )
        }
        None => Menu::new(),
    })
    .anchor(anchor)
}

fn link_button(note: &Entity<NoteEditor>, active: bool) -> impl IntoElement + use<> {
    let note = note.downgrade();
    popover("ribbon-link")
        .anchor(Anchor::BottomLeft)
        .offset(px(8.))
        .trigger(RibbonButton::new(IconName::Link2, t!("editor:ribbon.link")).active(active))
        .content(move |_, window, cx| {
            let popover = cx.entity().downgrade();
            let note = note.clone();
            window.use_keyed_state("link-form", cx, |window, cx| {
                let dismiss = move |window: &mut Window, cx: &mut App| {
                    popover
                        .update(cx, |popover, cx| popover.dismiss(window, cx))
                        .ok();
                };
                cx.on_next_frame(window, |form: &mut LinkForm, window, cx| {
                    let focus = gpui::Focusable::focus_handle(form, cx);
                    focus.focus(window, cx);
                });
                LinkForm::new(note, dismiss, window, cx)
            })
        })
}

fn highlight_button(note: &Entity<NoteEditor>, format: &Format, cx: &App) -> RibbonButton {
    let note = note.downgrade();
    let on = format.highlight.is_some();
    let paint = Paint::Highlight((!on).then_some("yellow"));
    RibbonButton::new(IconName::HighlighterIcon, t!("editor:ribbon.highlight"))
        .active(on)
        .swatch(cx.theme().colors.status_warning_fg)
        .on_click(move |_, window, cx| {
            note.update(cx, |note, cx| {
                note.paint(paint, window, cx);
                note.focus_text(window, cx);
            })
            .ok();
        })
}

pub fn ribbon(
    note: &Entity<NoteEditor>,
    format: &Format,
    cx: &mut Context<NoteEditor>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let shadow = [
        vec![ring(0.5, theme.colors.border_default)],
        theme.overlay_shadow(),
    ]
    .concat();
    let blocks = group()
        .child(menu(
            "ribbon-heading",
            note,
            RibbonButton::new(IconName::HeadingIcon, t!("editor:ribbon.heading"))
                .active(format.heading.is_some())
                .with_chevron(),
            Anchor::BottomLeft,
            |menu, _| menu.headings(),
        ))
        .child(command_button(
            note,
            IconName::CheckmarkSquare02Icon,
            t!("editor:slash.todoList.title"),
            format.tasks,
            Command::TodoList,
        ))
        .child(menu(
            "ribbon-list",
            note,
            RibbonButton::new(
                IconName::LeftToRightListBulletIcon,
                t!("editor:ribbon.list"),
            )
            .active(format.bullets || format.numbers)
            .with_chevron(),
            Anchor::BottomLeft,
            |menu, _| menu.lists(),
        ));
    let marks = group()
        .child(command_button(
            note,
            IconName::Bold,
            t!("editor:ribbon.bold"),
            format.bold,
            Command::Bold,
        ))
        .child(command_button(
            note,
            IconName::Italic,
            t!("editor:ribbon.italic"),
            format.italic,
            Command::Italic,
        ))
        .child(highlight_button(note, format, cx));
    let inserts = group()
        .child(link_button(note, format.link))
        .child(command_button(
            note,
            IconName::TableIcon,
            t!("editor:slash.table.title"),
            false,
            Command::Table,
        ))
        .child(command_button(
            note,
            IconName::Image01Icon,
            t!("editor:slash.insertImage.title"),
            false,
            Command::InsertImage,
        ));
    let more = menu(
        "ribbon-more",
        note,
        RibbonButton::new(IconName::MoreVerticalIcon, t!("editor:ribbon.more")),
        Anchor::BottomRight,
        |menu, cx| menu.more(cx),
    );
    div()
        .absolute()
        .left(px(OFFSET))
        .right(px(OFFSET))
        .bottom(px(OFFSET))
        .flex()
        .justify_center()
        .child(
            div()
                .id("ribbon")
                .flex()
                .max_w_full()
                .overflow_x_scroll()
                .items_center()
                .gap(px(14.))
                .px(px(6.))
                .py(px(PADDING))
                .rounded(theme.radius.md)
                .bg(theme.colors.bg_primary)
                .text_color(theme.colors.text_secondary)
                .shadow(shadow)
                .occlude()
                .child(blocks)
                .child(marks)
                .child(inserts)
                .child(more),
        )
        .with_animation(
            "ribbon-in",
            Animation::new(ENTER).with_easing(gpui::ease_out_quint()),
            |bar, shown| {
                bar.opacity(shown)
                    .bottom(px(OFFSET - (1. - shown) * ENTER_RISE))
            },
        )
}

use gpui::{
    Anchor, App, FontWeight, IntoElement, RenderOnce, Window, div, prelude::*, px, relative, rems,
};

use super::{
    Sidebar,
    items::{SidebarItem, Target, period_items},
    nav_row::{NavRow, ROW_HEIGHT},
};
use crate::{
    assets::IconName,
    commands::{Command, RunCommand, shortcut_for},
    shell::ShellSettings,
    t,
    theme::{
        ActiveTheme as _,
        motion::{Curve, FAST},
    },
    ui::{
        DropdownMenu, FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, Menu,
        MenuItem, Selectable, animate,
    },
};

const TRIGGER_WIDTH: f32 = 24.;

fn create_menu(cx: &App) -> Menu {
    let settings = ShellSettings::get(cx);
    let item = |command, icon, label| MenuItem::command(command, cx).labelled(label).icon(icon);
    let mut menu = Menu::new().label(t!("sidebar.createSection"));
    if settings.sidebar_visible.contains(&SidebarItem::NewCanvas) {
        let label = t!("sidebar.newCanvas");
        menu = menu.item(item(Command::NewCanvas, IconName::PaintBoardIcon, label));
    }
    let periods = period_items(settings.periods)
        .into_iter()
        .filter_map(|period| match period.target {
            Target::Run(command) => Some(item(command, period.icon, period.label)),
            Target::Section(_) => None,
        });
    menu.item(item(
        Command::CreateFromTemplate,
        IconName::Layout01Icon,
        t!("sidebar.fromTemplate"),
    ))
    .item(item(
        Command::OpenQuickNote,
        IconName::StickyNote03Icon,
        t!("sidebar.quickNote"),
    ))
    .separator()
    .label(t!("sidebar.periodicNotesSection"))
    .items(periods)
}

#[derive(Default, IntoElement)]
struct CreateMenuTrigger {
    open: bool,
}

impl Selectable for CreateMenuTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for CreateMenuTrigger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let target = if self.open { 0.5 } else { 0. };
        let turn = animate(
            "create-menu-turn",
            target,
            (FAST, Curve::Standard),
            window,
            cx,
        );
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .id("create-menu-trigger")
            .flex()
            .flex_none()
            .w(px(TRIGGER_WIDTH))
            .h(rems(ROW_HEIGHT))
            .items_center()
            .justify_center()
            .rounded_r(theme.radius.r8)
            .text_color(colors.text_secondary)
            .tab_index(0)
            .inner_focus_ring(cx)
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.r8).pressed(colors.bg_active))
            .hover(move |style| style.text_color(colors.text_primary))
            .when(self.open, |trigger| {
                trigger.bg(colors.bg_active).text_color(colors.text_primary)
            })
            .child(
                Icon::new(IconName::ArrowDown01Icon)
                    .size(theme.scale.icon.sm)
                    .turn(turn),
            )
            .hinted(t!("sidebar.moreCreateOptions"))
    }
}

impl Sidebar {
    pub(super) fn render_create_row(&self, with_note: bool, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let folder = self.context.new_note_dir(cx);
        let mut title = if folder.is_empty() {
            t!("sidebar.newNoteInRoot")
        } else {
            t!("sidebar.newNoteInFolder", folder = folder)
        };
        if let Some(shortcut) = shortcut_for(Command::NewNote, cx) {
            title = format!("{title} ({})", shortcut.label()).into();
        }
        let colors = theme.colors;
        let shortcut = shortcut_for(Command::NewNote, cx).map(|shortcut| {
            div()
                .ml_auto()
                .pr(px(4.))
                .text_size(theme.scale.text.xs2)
                .line_height(relative(1.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(colors.text_secondary)
                .invisible()
                .group_hover("nav-row", |style| style.visible())
                .child(shortcut.label())
        });
        let new_note = with_note.then(|| {
            let row = NavRow::new(
                "new-note",
                IconName::PlusSignIcon,
                t!("sidebar.newNote"),
                |_, window: &mut Window, cx: &mut App| {
                    window.dispatch_action(Box::new(RunCommand(Command::NewNote)), cx)
                },
            )
            .hint(title)
            .creates();
            div().flex_1().min_w_0().child(match shortcut {
                Some(shortcut) => row.trailing(shortcut),
                None => row,
            })
        });
        div()
            .id("create-row")
            .group("create-row")
            .flex()
            .h(rems(ROW_HEIGHT))
            .items_center()
            .rounded(theme.radius.r8)
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.r8))
            .when(!with_note, |row| row.justify_end())
            .children(new_note)
            .child(
                div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(14.))
                    .bg(colors.border_default)
                    .group_hover("create-row", |style| style.invisible()),
            )
            .child(
                DropdownMenu::new("create-menu", CreateMenuTrigger::default(), |_, cx| {
                    create_menu(cx)
                })
                .anchor(Anchor::TopRight),
            )
    }
}

use gpui::{
    App, Context, Entity, FontWeight, IntoElement, KeyDownEvent, MouseButton, Pixels, Render,
    SharedString, Subscription, TextRun, Window, div, prelude::*, px,
};

use crate::{
    databases::{
        name_field::{NameField, NameFieldEvent},
        state::Collections,
    },
    t,
    theme::ActiveTheme as _,
    ui::Hinted as _,
};

const MIN_CHARACTERS: usize = 10;
const MAX_CHARACTERS: usize = 36;

pub struct Title {
    collections: Entity<Collections>,
    field: Option<(Entity<NameField>, Subscription)>,
    _changes: Subscription,
}

fn field_width(value: &str, window: &Window, cx: &App) -> Pixels {
    let mut font = window.text_style().font();
    font.weight = FontWeight::SEMIBOLD;
    let run = TextRun {
        len: 1,
        font,
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let size = cx.theme().scale.text.xl;
    let zero = window
        .text_system()
        .shape_line(SharedString::from("0"), size, &[run], None);
    let characters = value.trim().chars().count() + 1;
    zero.width() * characters.clamp(MIN_CHARACTERS, MAX_CHARACTERS) as f32
}

impl Title {
    pub fn new(collections: Entity<Collections>, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: cx.observe(&collections, |_, _, cx| cx.notify()),
            collections,
            field: None,
        }
    }

    fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.collections.read(cx).active().cloned() else {
            return;
        };
        let name = SharedString::from(active.name().to_owned());
        let field = cx.new(|cx| NameField::new(name, t!("collections.nameLabel"), window, cx));
        let events = cx.subscribe(&field, |title, _, event, cx| {
            title.field = None;
            if let NameFieldEvent::Commit(name) = event {
                title
                    .collections
                    .update(cx, |state, cx| state.rename(name, cx));
            }
            cx.notify();
        });
        self.field = Some((field, events));
        cx.notify();
    }
}

impl Render for Title {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, text, radius) = (theme.colors, theme.scale.text.xl, theme.radius.md);
        let leading = theme.scale.leading(text, 1.2);
        let row = div()
            .flex()
            .w_full()
            .min_w_0()
            .pt(px(8.))
            .px(px(16.))
            .text_size(text)
            .line_height(leading)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text_primary);
        let frame = || {
            div()
                .flex_initial()
                .min_w_0()
                .max_w_full()
                .ml(px(-7.))
                .px(px(6.))
                .py(px(2.))
                .rounded(radius)
                .border_1()
        };
        if let Some((field, _)) = &self.field {
            let width = field_width(&field.read(cx).value(cx), window, cx) + px(14.);
            return row.child(
                frame()
                    .w(width)
                    .h(leading + px(6.))
                    .border_color(colors.border_focus)
                    .child(field.clone()),
            );
        }
        let name = self.collections.read(cx).active().cloned();
        let name = name.map(|active| active.name().to_owned());
        row.child(
            frame()
                .id("collection-title")
                .relative()
                .border_color(gpui::transparent_black())
                .truncate()
                .tab_index(0)
                .focus_visible(move |style| style.border_color(colors.border_focus))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|title, event: &gpui::MouseDownEvent, window, cx| {
                        if event.click_count == 2 {
                            window.prevent_default();
                            title.start_rename(window, cx);
                        }
                    }),
                )
                .on_key_down(cx.listener(|title, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" {
                        cx.stop_propagation();
                        title.start_rename(window, cx);
                    }
                }))
                .children(name)
                .hinted(t!("collections.renameHint")),
        )
    }
}

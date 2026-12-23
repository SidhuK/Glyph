use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    MouseMoveEvent, Render, SharedString, Window, div, prelude::*, px,
};

use crate::{
    assets::IconName,
    theme::ActiveTheme as _,
    ui::{FloatingSurface, Icon, menu_row_frame},
};

const MIN_WIDTH: f32 = 188.;

type Mark = Rc<dyn Fn(&App) -> AnyElement>;

pub struct ChoiceOption {
    pub id: &'static str,
    pub label: SharedString,
    pub mark: Mark,
    pub hint: Option<SharedString>,
    pub selected: bool,
    pub keywords: Vec<&'static str>,
}

pub struct OptionChosen(pub &'static str);

pub struct OptionMenu {
    options: Vec<ChoiceOption>,
    active: usize,
    focus: FocusHandle,
}

impl EventEmitter<OptionChosen> for OptionMenu {}

impl Focusable for OptionMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn first_match(options: &[ChoiceOption], query: &str) -> usize {
    let query = query.trim().to_lowercase();
    let matching = |matches: &dyn Fn(&str) -> bool| {
        options.iter().position(|option| {
            matches(&option.label.to_lowercase())
                || option.keywords.iter().any(|keyword| matches(keyword))
        })
    };
    let typed = (!query.is_empty()).then(|| {
        matching(&|text| text == query).or_else(|| matching(&|text| text.starts_with(&query)))
    });
    typed
        .flatten()
        .or_else(|| options.iter().position(|option| option.selected))
        .unwrap_or(0)
}

impl OptionMenu {
    pub fn new(options: Vec<ChoiceOption>, query: &str, cx: &mut Context<Self>) -> Self {
        Self {
            active: first_match(&options, query),
            options,
            focus: cx.focus_handle(),
        }
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.options.len().saturating_sub(1);
        match event.keystroke.key.as_str() {
            "down" => self.active = (self.active + 1).min(last),
            "up" => self.active = self.active.saturating_sub(1),
            "home" => self.active = 0,
            "end" => self.active = last,
            "enter" => {
                if let Some(option) = self.options.get(self.active) {
                    cx.emit(OptionChosen(option.id));
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for OptionMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let rows = self.options.iter().enumerate().map(|(index, option)| {
            let id = option.id;
            menu_row_frame(index == self.active, cx)
                .id(id)
                .child((option.mark)(cx))
                .child(option.label.clone())
                .children(option.hint.clone().map(|hint| {
                    div()
                        .ml_auto()
                        .pl(px(12.))
                        .font_family(theme.fonts.mono.clone())
                        .text_color(theme.colors.text_tertiary)
                        .text_size(theme.scale.text.xs)
                        .child(hint)
                }))
                .when(option.selected, |row| {
                    row.child(
                        div()
                            .when(option.hint.is_none(), |check| check.ml_auto())
                            .child(Icon::new(IconName::Tick02Icon).size(theme.scale.icon.sm)),
                    )
                })
                .on_mouse_move(cx.listener(move |menu, _: &MouseMoveEvent, _, cx| {
                    if menu.active != index {
                        menu.active = index;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(OptionChosen(id))))
        });
        let rows: Vec<_> = rows.collect();
        FloatingSurface::new()
            .fades_in()
            .p(px(4.))
            .min_w(px(MIN_WIDTH))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(Self::key))
                    .children(rows),
            )
    }
}

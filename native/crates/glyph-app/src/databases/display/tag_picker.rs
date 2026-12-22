use std::rc::Rc;

use glyph_core::note_properties::tags::{normalize_tag_token, tag_label, tag_picker_options};
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement as _;

use crate::{
    assets::IconName,
    shell::ShellContext,
    t,
    tags::Tags,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{
        FloatingSurface, FocusRing as _, Icon, InputEvent, InputState, Selectable, bare_input,
        popover,
    },
};

const OPTION_LIMIT: usize = 200;
const WIDTH: f32 = 420.;
const RESULTS_HEIGHT: f32 = 240.;

type PickHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct TagPicker {
    tags: Entity<Tags>,
    value: SharedString,
    label: SharedString,
    description: SharedString,
    placeholder: SharedString,
    query: Entity<InputState>,
    is_open: bool,
    on_pick: PickHandler,
    _changes: Subscription,
}

impl TagPicker {
    pub fn new(
        context: &ShellContext,
        value: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx
            .new(|cx| InputState::new(window, cx).placeholder(t!("collections.tagPicker.search")));
        let changes = cx.subscribe(&query, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            tags: context.tags.clone(),
            value,
            label: SharedString::default(),
            description: SharedString::default(),
            placeholder: SharedString::default(),
            query,
            is_open: false,
            on_pick: Rc::new(|_, _, _| {}),
            _changes: changes,
        }
    }

    pub fn titled(
        mut self,
        label: SharedString,
        description: SharedString,
        placeholder: SharedString,
    ) -> Self {
        self.label = label;
        self.description = description;
        self.placeholder = placeholder;
        self
    }

    pub fn on_pick(mut self, on_pick: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Rc::new(on_pick);
        self
    }

    pub fn set_value(&mut self, value: SharedString, cx: &mut Context<Self>) {
        if self.value != value {
            self.value = value;
            cx.notify();
        }
    }

    fn pick(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.is_open = false;
        self.query
            .update(cx, |query, cx| query.set_value("", window, cx));
        cx.notify();
        let (on_pick, tag) = (self.on_pick.clone(), tag_label(tag));
        window.defer(cx, move |window, cx| on_pick(tag, window, cx));
    }

    fn render_option(
        &self,
        index: usize,
        tag: String,
        is_new: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let is_current = !is_new && normalize_tag_token(&self.value).as_ref() == Some(&tag);
        let label = match is_new {
            true => format!("Use {}", tag_label(&tag)),
            false => tag_label(&tag),
        };
        let accent = colors.interactive_accent;
        let highlighted = move |style: gpui::StyleRefinement| {
            style
                .border_color(colors.border_default)
                .bg(colors.bg_hover)
        };
        div()
            .id(index)
            .flex()
            .flex_none()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .py(px(8.))
            .px(px(10.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(match is_current {
                true => colors.border_default,
                false => fade(colors.border_light, 76.),
            })
            .bg(match is_current {
                true => colors.bg_hover,
                false => fade(colors.bg_primary, 88.),
            })
            .hover(highlighted)
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(label))
                    .when(is_new, |main| {
                        main.child(
                            div()
                                .text_color(colors.text_tertiary)
                                .child("Add this tag value directly."),
                        )
                    }),
            )
            .when(is_new, |option| {
                option.child(
                    div()
                        .flex()
                        .flex_none()
                        .h(px(22.))
                        .items_center()
                        .px(px(8.))
                        .rounded_full()
                        .bg(mix(accent, 7., colors.bg_secondary))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(mix(accent, 58., colors.text_secondary))
                        .child("New"),
                )
            })
            .on_click(cx.listener(move |picker, _, window, cx| picker.pick(&tag, window, cx)))
            .into_any_element()
    }

    fn render_results(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query.read(cx).value();
        let tags = self.tags.read(cx).tags();
        let options = tag_picker_options(tags, &query, OPTION_LIMIT);
        let typed = normalize_tag_token(&query).filter(|typed| {
            let mut explicit = tags.iter().filter(|tag| tag.is_explicit);
            explicit.all(|tag| tag.tag != *typed)
        });
        if options.is_empty() && typed.is_none() {
            return div()
                .pt(px(8.))
                .px(px(4.))
                .text_color(cx.theme().colors.text_tertiary)
                .child(t!("collections.tagPicker.empty"))
                .into_any_element();
        }
        let known = options.into_iter().map(|option| (option.tag, false));
        let choices = known.chain(typed.map(|typed| (typed, true))).enumerate();
        let rows: Vec<_> = choices
            .map(|(index, (tag, is_new))| self.render_option(index, tag, is_new, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .pl(px(2.))
            .pr(px(4.))
            .pb(px(2.))
            .children(rows)
            .into_any_element()
    }

    fn render_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let results = self.render_results(cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let text = theme.scale.text;
        FloatingSurface::new()
            .w(px(WIDTH))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .pt(px(2.))
                    .px(px(2.))
                    .pb(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(text.xs)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text_secondary)
                            .child(Icon::new(IconName::Hash).size(theme.scale.icon.sm))
                            .child(t!("collections.tagPicker.source")),
                    )
                    .child(
                        div()
                            .text_size(text.base)
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.label.clone()),
                    )
                    .child(
                        div()
                            .text_color(colors.text_tertiary)
                            .child(self.description.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .h(px(40.))
                    .mb(px(8.))
                    .items_center()
                    .gap(px(8.))
                    .px(px(9.))
                    .rounded(theme.radius.md)
                    .border_1()
                    .border_color(fade(colors.border_light, 76.))
                    .bg(fade(colors.bg_primary, 88.))
                    .child(
                        Icon::new(IconName::SearchIcon)
                            .size(theme.scale.icon.sm)
                            .color(colors.text_tertiary),
                    )
                    .child(bare_input(&self.query).text_size(text.sm)),
            )
            .child(
                div()
                    .h(px(RESULTS_HEIGHT))
                    .overflow_y_scrollbar()
                    .child(results),
            )
            .into_any_element()
    }
}

#[derive(IntoElement)]
struct Trigger {
    label: SharedString,
    detail: SharedString,
    is_open: bool,
}

impl Selectable for Trigger {
    fn selected(mut self, selected: bool) -> Self {
        self.is_open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl RenderOnce for Trigger {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .id("tag-picker-trigger")
            .flex()
            .w_full()
            .items_center()
            .gap(px(9.))
            .py(px(7.))
            .px(px(10.))
            .rounded(theme.radius.md + px(1.))
            .border_1()
            .border_color(fade(colors.border_default, 78.))
            .bg(mix(colors.bg_primary, 92., colors.bg_secondary))
            .hover(move |style| {
                style
                    .bg(colors.bg_hover)
                    .border_color(colors.border_default)
            })
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .size(theme.scale.icon.xl3)
                    .items_center()
                    .justify_center()
                    .rounded(theme.radius.md)
                    .bg(fade(colors.bg_secondary, 76.))
                    .text_color(colors.text_secondary)
                    .child(Icon::new(IconName::Hash).size(theme.scale.icon.sm)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .text_size(theme.scale.text.base)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text_primary)
                            .child(self.label),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(colors.text_tertiary)
                            .child(self.detail),
                    ),
            )
    }
}

impl Render for TagPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = normalize_tag_token(&self.value);
        let trigger = Trigger {
            label: match &chosen {
                Some(tag) => tag_label(tag).into(),
                None => self.placeholder.clone(),
            },
            detail: match chosen {
                Some(_) => t!("collections.tagPicker.selected"),
                None => t!("collections.tagPicker.open"),
            },
            is_open: self.is_open,
        };
        let (picker, changed) = (cx.entity(), cx.entity());
        popover("tag-picker")
            .open(self.is_open)
            .on_open_change(move |open, _, cx| {
                changed.update(cx, |picker, cx| {
                    picker.is_open = *open;
                    cx.notify();
                });
            })
            .trigger(trigger)
            .content(move |_, _, cx| picker.update(cx, |picker, cx| picker.render_panel(cx)))
    }
}

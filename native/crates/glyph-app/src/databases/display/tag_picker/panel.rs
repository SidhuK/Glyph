use glyph_core::note_properties::tags::{normalize_tag_token, tag_label, tag_picker_options};
use gpui::{AnyElement, Context, FontWeight, IntoElement, Role, div, prelude::*, px};
use gpui_component::scroll::ScrollableElement as _;

use super::TagPicker;
use crate::{
    assets::IconName,
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{FloatingSurface, FocusRing as _, Icon, Named as _, bare_input},
};

const OPTION_LIMIT: usize = 200;
const WIDTH: f32 = 420.;
const RESULTS_HEIGHT: f32 = 240.;

impl TagPicker {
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
            true => t!("native:tagPicker.use", tag = tag_label(&tag)),
            false => tag_label(&tag).into(),
        };
        let accent = colors.interactive_accent;
        let highlighted = move |style: gpui::StyleRefinement| {
            style
                .border_color(colors.border_default)
                .bg(colors.bg_hover)
        };
        div()
            .id(index)
            .named(Role::ListBoxOption, label.clone())
            .aria_selected(is_current)
            .named(Role::ListBoxOption, label.clone())
            .aria_selected(is_current)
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
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label),
                    )
                    .when(is_new, |main| {
                        main.child(
                            div()
                                .text_color(colors.text_tertiary)
                                .child(t!("native:tagPicker.useHint")),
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
                        .child(t!("native:tagPicker.isNew")),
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

    pub(super) fn render_panel(&self, cx: &mut Context<Self>) -> AnyElement {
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

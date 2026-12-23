use gpui::{Context, FontWeight, IntoElement, SharedString, black, div, prelude::*, px, relative};

use super::{Kind, Mode, QuickNote};
use crate::{
    assets::IconName,
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{FocusRing as _, Hint, HoverFill, HoverFilled as _, Icon, Named as _, Pressable, tabular},
};

const BUTTON: f32 = 32.;
const SAVED_WIDTH: f32 = 260.;

impl QuickNote {
    fn destination(&self, cx: &Context<Self>) -> SharedString {
        let path = self.path(cx);
        if self.kind == Kind::Task {
            return t!("quickNoteWindow.addsTaskTo", path = path);
        }
        if self.mode == Mode::New {
            let folder = match self.folder(cx) {
                folder if folder.is_empty() => t!("commandPalette.spaceRoot"),
                folder => folder.into(),
            };
            return t!("quickNoteWindow.createsIn", folder = folder);
        }
        let known = self.exists.as_ref().filter(|(known, _)| *known == path);
        match known {
            Some((_, false)) => t!("quickNoteWindow.createsFile", path = path),
            _ => t!("quickNoteWindow.appendsTo", path = path),
        }
    }

    fn status(&self, cx: &Context<Self>) -> SharedString {
        if self.kind == Kind::Task || self.characters == 0 {
            return self.destination(cx);
        }
        let words = t!("quickNoteWindow.words", count = self.words as i64);
        let characters = t!("quickNoteWindow.characters", count = self.characters as i64);
        format!("{words} · {characters}").into()
    }

    pub(super) fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let status = match &self.error {
            Some(error) => error.clone(),
            None => self.status(cx),
        };
        let is_failed = self.error.is_some();
        let save = self.render_save(cx).into_any_element();
        let note = cx.entity();
        let theme = cx.theme();
        let colors = theme.colors;
        let ink = match is_failed {
            true => colors.status_danger_fg,
            false => colors.text_tertiary,
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .pt(px(6.))
            .pr(px(18.))
            .pb(px(14.))
            .pl(px(20.))
            .child(
                div()
                    .debug_selector(move || match is_failed {
                        true => "quick-note-error".into(),
                        false => "quick-note-status".into(),
                    })
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.scale.text.xs)
                    .line_height(relative(1.5))
                    .text_color(ink)
                    .font_features(tabular())
                    .child(status),
            )
            .child(
                Pressable::new("quick-note-cancel")
                    .selector("quick-note-cancel")
                    .h(theme.scale.px(BUTTON))
                    .px(px(10.))
                    .text_size(theme.scale.text.sm)
                    .line_height(relative(1.4))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_secondary)
                    .hover_fill(colors.bg_hover)
                    .hover_ink(colors.text_primary)
                    .text(t!("quickNoteWindow.cancel"))
                    .on_click(move |_, window, cx| {
                        note.update(cx, |note, cx| note.dismiss(window, cx));
                    }),
            )
            .child(save)
    }

    fn render_save(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_task = self.kind == Kind::Task;
        let is_enabled = self.can_save(cx);
        let note = cx.entity();
        let theme = cx.theme();
        let colors = theme.colors;
        let (icon, label) = match (&self.confirmation, is_task) {
            (Some(name), true) => (
                IconName::CheckmarkCircle02Icon,
                t!("tasks.quickAdd.added", note = name.clone()),
            ),
            (Some(name), false) => (
                IconName::CheckmarkCircle02Icon,
                t!("quickNoteWindow.savedTo", name = name.clone()),
            ),
            (None, true) => (
                IconName::CheckmarkSquare02Icon,
                t!("quickNoteWindow.addTask"),
            ),
            (None, false) => (IconName::Save, t!("quickNoteWindow.save")),
        };
        let is_saved = self.confirmation.is_some();
        let is_lit = is_enabled || is_saved;
        let (fill, ink) = match (is_saved, is_lit) {
            (true, _) => (
                mix(colors.status_success_fg, 88., black()),
                colors.text_inverse,
            ),
            (false, true) => (colors.interactive_accent, colors.text_inverse),
            (false, false) => (colors.bg_hover, colors.text_placeholder),
        };
        let keys = if is_task { "↩" } else { "⌘↩" };
        let hint = match self.is_saving {
            true => t!("quickNoteWindow.saving"),
            false => t!("quickNoteWindow.save"),
        };
        let shortcut = (!is_saved).then(|| {
            div()
                .flex()
                .flex_none()
                .h(px(20.))
                .items_center()
                .px(px(5.))
                .rounded(theme.radius.sm)
                .bg(fade(ink, 16.))
                .text_size(theme.scale.text.xs)
                .child(keys)
        });
        let button = div()
            .id("quick-note-save")
            .named_button(label.clone())
            .debug_selector(|| "quick-note-save".into())
            .flex()
            .flex_none()
            .h(theme.scale.px(BUTTON))
            .items_center()
            .justify_center()
            .gap(px(8.))
            .pl(px(10.))
            .pr(px(6.))
            .rounded(theme.radius.md)
            .bg(fill)
            .text_color(ink)
            .when(is_saved, |button| button.max_w(px(SAVED_WIDTH)))
            .when(!is_lit, |button| button.opacity(0.5))
            .when(is_enabled && !is_saved, |button| {
                let hover = HoverFill::new(colors.interactive_accent_hover, theme.radius.md);
                button.hover_fill(hover.resting(Some(fill)))
            })
            .child(Icon::new(icon).size(theme.scale.icon.lg).color(ink))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.scale.text.sm)
                    .line_height(relative(1.4))
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .children(shortcut);
        button
            .when(is_enabled && !is_saved, |button| button.cursor_pointer())
            .when(is_enabled, |button| {
                button
                    .tab_index(0)
                    .focus_ring(cx)
                    .on_click(move |_, window, cx| {
                        note.update(cx, |note, cx| note.save(window, cx));
                    })
            })
            .when(is_enabled && !is_task, |button| {
                crate::ui::Hinted::hinted(button, Hint::from(hint).with_keys(vec!["⌘↩".into()]))
            })
    }
}

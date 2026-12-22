use glyph_core::folio::FolioScope;
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, MouseDownEvent, Render, SharedString,
    Subscription, Window, div, prelude::*, px, relative,
};

use super::{SidebarEmptyState, list_row::ListRow, pane::list_pane};
use crate::{
    assets::IconName,
    shell::ShellContext,
    t,
    tags::{TagRow, tag_rows},
    theme::ActiveTheme as _,
    ui::{Glyph, appearance_glyph, show_context_menu},
};

const TAG_INDENT: f32 = 16.;

pub(super) struct TagsPane {
    context: ShellContext,
    _changes: [Subscription; 3],
}

fn notes(count: u32) -> String {
    format!("{count} note{}", if count == 1 { "" } else { "s" })
}

impl TagsPane {
    pub fn new(context: ShellContext, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: [
                cx.observe(&context.tags, |_, _, cx| cx.notify()),
                cx.observe(&context.sidebar, |_, _, cx| cx.notify()),
                cx.observe(&context.navigation, |_, _, cx| cx.notify()),
            ],
            context,
        }
    }

    fn tag_row(&self, row: TagRow, selected: Option<&str>, cx: &Context<Self>) -> AnyElement {
        let beautiful = self.context.settings(cx).editor.beautiful_tags;
        let icon: Glyph = if beautiful {
            let icon = self.context.tags.read(cx).icon(&row.tag, cx);
            appearance_glyph(icon).unwrap_or_else(|| IconName::Tag01Icon.into())
        } else {
            IconName::Tag01Icon.into()
        };
        let scope = format!("#{}", row.tag);
        let (context, target) = (self.context.clone(), scope.clone());
        let list_row = ListRow::new(
            SharedString::from(scope.clone()),
            icon,
            row.label,
            move |_, window, cx| context.select_tag(&target, window, cx),
        )
        .indent(row.depth as f32 * TAG_INDENT)
        .count(row.count.to_string())
        .title(format!("{scope} · {}", notes(row.count)))
        .active(selected == Some(scope.as_str()));
        let (context, tag) = (self.context.clone(), row.tag.clone());
        let list_row = list_row.on_menu(move |event: &MouseDownEvent, window, cx| {
            let menu = context.tag_menu(&tag, cx);
            show_context_menu(menu, event.position, window, cx);
        });
        if !beautiful {
            return list_row.into_any_element();
        }
        let context = self.context.clone();
        list_row
            .on_icon(move |_, window, cx| context.pick_tag_icon(&row.tag, window, cx))
            .into_any_element()
    }

    fn people_rows(&self, selected: Option<&str>, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut people = self.context.tags.read(cx).people().to_vec();
        if people.is_empty() {
            return Vec::new();
        }
        people.sort_by(|left, right| {
            glyph_core::text_order::compare_natural(&left.handle, &right.handle)
        });
        let theme = cx.theme();
        let header = div()
            .flex()
            .flex_none()
            .pt(theme.scale.px(12.))
            .px(px(9.))
            .pb(px(2.))
            .text_size(theme.scale.text.xs2)
            .line_height(relative(1.25))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.text_secondary)
            .child(t!("tags.people"));
        let mut rows = vec![header.into_any_element()];
        rows.extend(people.into_iter().map(|person| {
            let scope = format!("@{}", person.handle.trim_start_matches('@'));
            let (context, target) = (self.context.clone(), scope.clone());
            ListRow::new(
                SharedString::from(scope.clone()),
                IconName::UserIcon,
                person.handle,
                move |_, window, cx| context.select_person(&target, window, cx),
            )
            .count(person.count.to_string())
            .title(format!("{scope} · {}", notes(person.count)))
            .active(selected == Some(scope.as_str()))
            .into_any_element()
        }));
        rows
    }
}

impl Render for TagsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tags = self.context.tags.read(cx);
        if let Some(error) = tags.error() {
            let theme = cx.theme();
            return div()
                .px(px(12.))
                .py(px(8.))
                .text_size(theme.scale.text.sm)
                .text_color(theme.colors.text_tertiary)
                .child(error.clone())
                .into_any_element();
        }
        let scope = self.context.shown_scope(cx).cloned();
        let (tag, person) = match &scope {
            Some(FolioScope::Tag(tag)) => (Some(tag.as_str()), None),
            Some(FolioScope::Person(person)) => (None, Some(person.as_str())),
            _ => (None, None),
        };
        let mut rows: Vec<AnyElement> = tag_rows(tags.tags())
            .into_iter()
            .map(|row| self.tag_row(row, tag, cx))
            .collect();
        rows.extend(self.people_rows(person, cx));
        if rows.is_empty() {
            return SidebarEmptyState::new(IconName::Tag01Icon, t!("tasks.properties.noTags"))
                .hint(t!("sidebar.tagsHint"))
                .into_any_element();
        }
        list_pane("tags", rows).into_any_element()
    }
}

impl ShellContext {
    pub fn select_tag(&self, tag: &str, window: &mut Window, cx: &mut gpui::App) {
        if self.browses_notes(cx) {
            self.browse(FolioScope::Tag(tag.to_owned()), cx);
        } else {
            crate::palette::search_for(self, tag, window, cx);
        }
    }

    pub fn select_person(&self, handle: &str, window: &mut Window, cx: &mut gpui::App) {
        if self.browses_notes(cx) {
            self.browse(FolioScope::Person(handle.to_owned()), cx);
        } else {
            crate::palette::search_for(self, handle, window, cx);
        }
    }
}

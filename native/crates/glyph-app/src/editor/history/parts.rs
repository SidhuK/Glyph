use glyph_core::api::GitHistoryCommit;
use gpui::{FontWeight, IntoElement, SharedString, div, prelude::*, px};

use crate::{
    editor::info::grouped,
    t,
    theme::{Theme, color::mix},
};

pub fn subject(commit: &GitHistoryCommit) -> SharedString {
    if commit.subject.is_empty() {
        t!("editor:infoSidebar.history.untitled")
    } else {
        commit.subject.clone().into()
    }
}

pub fn change_stats(commit: &GitHistoryCommit, theme: &Theme) -> Option<impl IntoElement + use<>> {
    let added = commit.added_count + commit.modified_count;
    let deleted = commit.deleted_count + commit.modified_count;
    if added == 0 && deleted == 0 {
        return None;
    }
    let colors = theme.colors;
    let count = |mark: &str, count: u32| format!("{mark}{}", grouped(count as usize));
    Some(
        div()
            .flex()
            .flex_none()
            .gap(px(6.))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .when(added > 0, |stats| {
                let color = mix(colors.status_success_fg, 82., colors.text_primary);
                stats.child(div().text_color(color).child(count("+", added)))
            })
            .when(deleted > 0, |stats| {
                let color = mix(colors.status_danger_fg, 84., colors.text_primary);
                stats.child(div().text_color(color).child(count("−", deleted)))
            }),
    )
}

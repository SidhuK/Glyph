use std::rc::Rc;

use glyph_core::api::{DatabaseDefinition, DatabaseSource};
use gpui::{
    AnyElement, App, Context, Div, Entity, Focusable as _, FontWeight, SharedString, Subscription,
    Window, div, prelude::*, px,
};

use super::{
    DisplayPanel, Section,
    controls::{hint, quiet_select},
    filter_row::FilterText,
    folder_picker::FolderPicker,
    tag_picker::TagPicker,
};
use crate::{
    assets::IconName,
    databases::state::{ActiveView, Collections},
    t,
    theme::ActiveTheme as _,
    ui::{Checkbox, InputEvent, InputState, SelectOption},
};

const ALL_NOTES: &str = "all_notes";
const FOLDER: &str = "folder";
const TAG: &str = "tag";
const SEARCH: &str = "search";
const SEARCH_EXAMPLE: &str = "tag:projects \"roadmap\"";

pub(super) struct SourceInput {
    query: Entity<InputState>,
    _changes: Subscription,
}

fn kind_icon(kind: &str) -> IconName {
    match kind {
        FOLDER => IconName::Folder01Icon,
        TAG => IconName::Tag01Icon,
        SEARCH => IconName::Search01Icon,
        _ => IconName::NotebookIcon,
    }
}

fn kind_label(kind: &str) -> SharedString {
    t!(&format!("collections.source.kinds.{kind}"))
}

fn source_label(source: &DatabaseSource) -> SharedString {
    let empty = match source.kind.as_str() {
        _ if source.kind != ALL_NOTES && !source.value.is_empty() => {
            return source.value.clone().into();
        }
        FOLDER => "collections.source.folder",
        TAG => "collections.source.tag",
        SEARCH => "collections.source.searchQuery",
        _ => return kind_label(ALL_NOTES),
    };
    t!(empty)
}

fn labelled(label: SharedString, control: impl IntoElement, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(theme.scale.text.xs)
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.colors.text_secondary)
                .child(label),
        )
        .child(control)
}

impl SourceInput {
    pub(super) fn new(window: &mut Window, cx: &mut Context<DisplayPanel>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_EXAMPLE));
        let changes = cx.subscribe(&query, |panel, query, event, cx| match event {
            InputEvent::Change => {
                let value = query.read(cx).value().to_string();
                panel.change_source(cx, move |source| source.value.clone_from(&value));
            }
            _ => cx.notify(),
        });
        Self {
            query,
            _changes: changes,
        }
    }
}

impl DisplayPanel {
    pub(super) fn source_tag_picker(
        collections: &Entity<Collections>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TagPicker> {
        let context = collections.read(cx).context().clone();
        let panel = cx.entity().downgrade();
        cx.new(|cx| {
            TagPicker::new(&context, SharedString::default(), window, cx)
                .titled(
                    t!("collections.source.tag"),
                    t!("collections.source.tagDescription"),
                    t!("collections.source.chooseTag"),
                )
                .on_pick(move |tag, _, cx| {
                    let picked = panel.update(cx, |panel, cx| {
                        panel.change_source(cx, move |source| source.value.clone_from(&tag));
                    });
                    if let Err(error) = picked {
                        tracing::debug!(%error, "the panel closed before a tag was picked");
                    }
                })
        })
    }

    pub(super) fn sync_source(
        &mut self,
        active: &Rc<ActiveView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = &active.document.database.source;
        let value = SharedString::from(source.value.clone());
        let query = &self.source.query;
        let is_typing = query.focus_handle(cx).is_focused(window);
        if !is_typing && query.read(cx).value() != value {
            query.update(cx, |query, cx| query.set_value(value.clone(), window, cx));
        }
        self.source_tag
            .update(cx, |picker, cx| picker.set_value(value, cx));
    }

    fn change_database(
        &self,
        cx: &mut App,
        change: impl Fn(&mut DatabaseDefinition) + Send + Sync + 'static,
    ) {
        self.collections
            .update(cx, |collections, cx| collections.change(change, cx));
    }

    fn change_source(
        &self,
        cx: &mut App,
        change: impl Fn(&mut DatabaseSource) + Send + Sync + 'static,
    ) {
        self.change_database(cx, move |database| change(&mut database.source));
    }

    pub(super) fn render_source_row(
        &self,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let source = &active.document.database.source;
        let is_open = self.expanded == Some(Section::Source);
        let detail = is_open.then(|| self.render_source(active, cx));
        let title = (kind_icon(&source.kind), t!("collections.source.title"));
        self.render_disclosure(title, source_label(source), Section::Source, detail, cx)
    }

    fn render_source(&self, active: &Rc<ActiveView>, cx: &mut Context<Self>) -> AnyElement {
        let database = &active.document.database;
        let kinds = [ALL_NOTES, FOLDER, TAG, SEARCH]
            .map(|kind| SelectOption::new(kind.to_owned(), kind_label(kind)).icon(kind_icon(kind)));
        let panel = cx.entity();
        let kind = quiet_select(
            "source-kind",
            database.source.kind.clone(),
            kinds.into(),
            cx,
            move |kind, _, cx| {
                panel.update(cx, |panel, cx| {
                    panel.change_source(cx, move |source| source.kind.clone_from(&kind));
                });
            },
        );
        let context = self.collections.read(cx).context().clone();
        let panel = cx.entity();
        let save_in = FolderPicker::new(
            "save-new-in",
            context,
            database.new_note.folder.clone(),
            t!("collections.source.folder"),
            move |folder, _, cx| {
                panel.update(cx, |panel, cx| {
                    panel.change_database(cx, move |database| {
                        database.new_note.folder.clone_from(&folder);
                    });
                });
            },
        );
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(hint(t!("collections.source.hint"), cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(labelled(
                        t!("collections.source.showFrom"),
                        kind.w_full(),
                        cx,
                    ))
                    .children(self.render_source_value(&database.source, cx))
                    .child(labelled(t!("collections.source.saveNewIn"), save_in, cx)),
            )
            .into_any_element()
    }

    fn render_source_value(
        &self,
        source: &DatabaseSource,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match source.kind.as_str() {
            FOLDER => Some(self.render_folder_source(source, cx)),
            TAG => Some(self.source_tag.clone().into_any_element()),
            SEARCH => {
                let field = FilterText(self.source.query.clone());
                let label = t!("collections.source.searchQuery");
                Some(labelled(label, field, cx).into_any_element())
            }
            _ => None,
        }
    }

    fn render_folder_source(&self, source: &DatabaseSource, cx: &mut Context<Self>) -> AnyElement {
        let context = self.collections.read(cx).context().clone();
        let (chosen, nested) = (cx.entity(), cx.entity());
        let folder = FolderPicker::new(
            "source-folder",
            context,
            source.value.clone(),
            t!("collections.source.chooseFolder"),
            move |folder, _, cx| {
                chosen.update(cx, |panel, cx| {
                    panel.change_source(cx, move |source| source.value.clone_from(&folder));
                });
            },
        );
        let recursive = Checkbox::new("include-subfolders", source.recursive, move |on, _, cx| {
            nested.update(cx, |panel, cx| {
                panel.change_source(cx, move |source| source.recursive = on);
            });
        });
        let ink = cx.theme().colors.text_secondary;
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(labelled(t!("collections.source.folder"), folder, cx))
            .child(
                div()
                    .text_color(ink)
                    .child(recursive.label(t!("collections.source.includeSubfolders"))),
            )
            .into_any_element()
    }
}

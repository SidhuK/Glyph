use std::collections::BTreeMap;

use glyph_core::{
    api::{
        NoteProperty, TagCount, databases_status_color_set, databases_status_colors_get, tags_list,
    },
    dates::DateDisplayFormat,
    events::CoreEvent,
};
use gpui::{
    Context, EventEmitter, IntoElement, Pixels, Render, SharedString, Subscription, Task,
    WeakEntity, Window, div, prelude::*, px,
};

use super::{
    edit::{Editing, Part},
    raw::RawText,
    yaml::{newline_of, read_properties, remove_property, rename_property, write_block},
};
use crate::{
    app::{SaveRegistration, core_events},
    assets::IconName,
    editor::{NoteSession, NoteSpace},
    t,
    theme::{ActiveTheme as _, TextColor},
    ui::{FocusRing as _, Icon, report_error},
};

const TAG_LIMIT: u32 = 40;

pub enum PropertiesEvent {
    Changed(String),
    Settled,
    OpenLink(String),
}

pub struct Row {
    pub id: usize,
    pub property: NoteProperty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelView {
    List,
    Raw,
}

pub struct PropertiesPanel {
    pub(super) space: Option<NoteSpace>,
    pub(super) block: String,
    held: String,
    pub(super) view: PanelView,
    pub(super) rows: Vec<Row>,
    pub(super) editing: Option<Editing>,
    pub(super) raw: Option<RawText>,
    pub(super) tags: Vec<TagCount>,
    pub(super) status_colors: BTreeMap<String, String>,
    pub(super) dates: DateDisplayFormat,
    pub(super) row_height: Pixels,
    next_id: usize,
    loading: Option<Task<()>>,
    pub(super) session: Option<WeakEntity<NoteSession>>,
    pub(super) _leaving: Option<SaveRegistration>,
    recolored: Option<Subscription>,
}

impl EventEmitter<PropertiesEvent> for PropertiesPanel {}

impl PropertiesPanel {
    pub fn new(space: Option<NoteSpace>, block: &str, cx: &mut Context<Self>) -> Self {
        let mut panel = Self {
            space: None,
            block: String::new(),
            held: String::new(),
            view: PanelView::List,
            rows: Vec::new(),
            editing: None,
            raw: None,
            tags: Vec::new(),
            status_colors: BTreeMap::new(),
            dates: DateDisplayFormat::default(),
            row_height: px(32.),
            next_id: 0,
            loading: None,
            session: None,
            _leaving: None,
            recolored: None,
        };
        panel.set_space(space, cx);
        panel.set_block(block, cx);
        panel
    }

    pub fn dense(mut self) -> Self {
        self.row_height = px(30.);
        self
    }

    pub fn set_space(&mut self, space: Option<NoteSpace>, cx: &mut Context<Self>) {
        self.space = space;
        let Some(space) = &self.space else {
            return;
        };
        let root = space.root().to_string_lossy().into_owned();
        self.recolored = Some(
            cx.subscribe(&core_events(cx), move |panel, _, envelope, cx| {
                if let CoreEvent::StatusColorsChanged { space, colors } = &envelope.event
                    && *space == root
                {
                    panel.status_colors = colors.clone();
                    cx.notify();
                }
            }),
        );
        let work = space.run(cx, |space| {
            let (core, window) = (space.core(), space.window());
            (
                tags_list(core, window, Some(TAG_LIMIT), None, None),
                databases_status_colors_get(core, window),
                space.settings().ui.date_display_format,
            )
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let (tags, colors, dates) = work.await;
            this.update(cx, |panel, cx| {
                match tags {
                    Ok(tags) => panel.tags = tags,
                    Err(error) => tracing::warn!("cannot list tags: {error}"),
                }
                match colors {
                    Ok(colors) => panel.status_colors = colors,
                    Err(error) => tracing::warn!("cannot read status colours: {error}"),
                }
                panel.dates = dates;
                cx.notify();
            })
            .ok();
        }));
    }

    pub fn set_block(&mut self, block: &str, cx: &mut Context<Self>) {
        block.clone_into(&mut self.held);
        if self.block == block && self.next_id > 0 {
            return;
        }
        block.clone_into(&mut self.block);
        self.raw = None;
        self.read_rows();
        cx.notify();
    }

    pub(super) fn catch_up(&mut self, cx: &mut Context<Self>) {
        let session = self.session.as_ref().and_then(|session| session.upgrade());
        let block = session.and_then(|session| session.read(cx).front_block().ok());
        if let Some(block) = block.filter(|block| *block != self.held) {
            self.set_block(&block, cx);
        }
    }

    fn edited_value(&self) -> Option<Option<String>> {
        let editing = self.editing.as_ref();
        let row = editing.filter(|editing| editing.part == Part::Text)?.row;
        self.row(row).map(|row| row.property.value_text.clone())
    }

    fn read_rows(&mut self) {
        let edited = self.edited_value();
        match read_properties(&self.block) {
            Ok(properties) => {
                let mut held = std::mem::take(&mut self.rows);
                let editing = self.editing.as_ref().map(|editing| editing.row);
                let nameless = |row: &Row| row.property.key.is_empty() && Some(row.id) == editing;
                let nameless = held.iter().position(nameless);
                let nameless = nameless.map(|place| held.remove(place));
                self.rows = properties
                    .into_iter()
                    .map(|property| {
                        let place = held.iter().position(|row| row.property.key == property.key);
                        let id = match place {
                            Some(place) => held.remove(place).id,
                            None => self.new_id(),
                        };
                        Row { id, property }
                    })
                    .chain(nameless)
                    .collect();
                self.next_id = self.next_id.max(1);
            }
            Err(error) => {
                tracing::debug!("front matter is shown as text: {error}");
                self.rows.clear();
                self.view = PanelView::Raw;
            }
        }
        let is_current = self.edited_value() == edited;
        let editing = self.editing.take().filter(|_| is_current);
        self.editing = editing.filter(|editing| self.row(editing.row).is_some());
    }

    fn new_id(&mut self) -> usize {
        self.next_id += 1;
        self.next_id
    }

    pub(super) fn row(&self, id: usize) -> Option<&Row> {
        self.rows.iter().find(|row| row.id == id)
    }

    pub(super) fn can_list(&self) -> bool {
        !self.rows.is_empty() || self.block.trim().is_empty()
    }

    pub(super) fn commit(&mut self, block: String, cx: &mut Context<Self>) {
        if self.block != block {
            self.block.clone_from(&block);
            cx.emit(PropertiesEvent::Changed(block));
        }
        cx.notify();
    }

    pub(super) fn change(
        &mut self,
        id: usize,
        change: impl FnOnce(&mut NoteProperty),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = self.try_change(id, change, cx) {
            report_error(t!("editor:properties.failed"), &error, window, cx);
        }
    }

    pub(super) fn try_change(
        &mut self,
        id: usize,
        change: impl FnOnce(&mut NoteProperty),
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.catch_up(cx);
        let Some(place) = self.rows.iter().position(|row| row.id == id) else {
            return Ok(());
        };
        cx.notify();
        let mut property = self.rows[place].property.clone();
        change(&mut property);
        let property = property.normalized_for_kind();
        let named = !property.key.trim().is_empty();
        let written = named.then(|| super::yaml::write_property(&self.block, &property));
        let block = written.transpose()?;
        self.rows[place].property = property;
        if let Some(block) = block {
            self.commit(block, cx);
        }
        Ok(())
    }

    pub(super) fn rename(
        &mut self,
        id: usize,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = key.trim();
        if key.is_empty() && self.row(id).is_some_and(|row| !row.property.key.is_empty()) {
            return self.remove(id, window, cx);
        }
        if let Err(error) = self.try_rename(id, key, cx) {
            report_error(t!("editor:properties.failed"), &error, window, cx);
        }
    }

    pub(super) fn try_rename(
        &mut self,
        id: usize,
        key: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.catch_up(cx);
        let Some(place) = self.rows.iter().position(|row| row.id == id) else {
            return Ok(());
        };
        let held = self.rows[place].property.key.clone();
        if key == held || key.is_empty() {
            return Ok(());
        }
        let taken = self
            .rows
            .iter()
            .any(|row| row.id != id && row.property.key.to_lowercase() == key.to_lowercase());
        let block = if taken {
            return Err(format!("duplicate property key '{key}'"));
        } else if held.is_empty() {
            let mut property = self.rows[place].property.clone();
            key.clone_into(&mut property.key);
            super::yaml::write_property(&self.block, &property)?
        } else {
            rename_property(&self.block, &held, key)?
        };
        key.clone_into(&mut self.rows[place].property.key);
        self.commit(block, cx);
        Ok(())
    }

    pub(super) fn remove(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.catch_up(cx);
        let Some(place) = self.rows.iter().position(|row| row.id == id) else {
            return;
        };
        let key = self.rows[place].property.key.clone();
        let written = match key.is_empty() {
            true => Ok(self.block.clone()),
            false => remove_property(&self.block, &key),
        };
        match written {
            Ok(block) => {
                self.rows.remove(place);
                self.commit(block, cx);
            }
            Err(error) => report_error(t!("editor:properties.failed"), &error, window, cx),
        }
    }

    pub(super) fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.new_id();
        self.rows.push(Row {
            id,
            property: NoteProperty::empty(),
        });
        self.edit_key(id, window, cx);
        cx.notify();
    }

    pub(super) fn write_raw(&mut self, text: &str, cx: &mut Context<Self>) {
        let block = write_block(text, newline_of(&self.block));
        self.commit(block, cx);
        self.editing = None;
        let view = self.view;
        self.read_rows();
        self.view = view;
    }

    pub(super) fn paint_status(
        &mut self,
        status: String,
        color: Option<TextColor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(space) = &self.space else {
            return;
        };
        let color = color.map(|color| color.id().to_owned());
        let work = space.run(cx, move |space| {
            databases_status_color_set(space.core(), space.window(), status, color)
        });
        cx.spawn_in(window, async move |this, cx| {
            let colors = work.await;
            if let Err(error) = colors {
                this.update_in(cx, |_, window, cx| {
                    report_error(t!("editor:properties.failed"), &error, window, cx);
                })
                .ok();
            }
        })
        .detach();
    }

    fn list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let ids: Vec<usize> = self.rows.iter().map(|row| row.id).collect();
        let rows: Vec<_> = ids
            .into_iter()
            .filter_map(|id| self.row_element(id, window, cx))
            .collect();
        let add = div()
            .id("add-property")
            .debug_selector(|| "add-property".into())
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(18.))
            .text_size(theme.scale.text.sm)
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(theme.colors.text_tertiary)
            .hover(|style| style.text_color(theme.colors.text_primary))
            .cursor_pointer()
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_center()
                    .w(px(18.))
                    .child(Icon::new(IconName::PlusSignIcon).size(theme.scale.icon.sm)),
            )
            .child(t!("editor:properties.add"))
            .on_click(cx.listener(|panel, _, window, cx| panel.add(window, cx)));
        div()
            .flex()
            .flex_col()
            .children(rows)
            .child(div().flex().pt(px(12.)).pb(px(7.)).child(add))
    }
}

impl Render for PropertiesPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.view {
            PanelView::List => self.list(window, cx).into_any_element(),
            PanelView::Raw => self.raw_text(window, cx).into_any_element(),
        };
        div()
            .key_context(super::edit::PANEL_CONTEXT)
            .flex()
            .flex_col()
            .gap(px(4.))
            .w_full()
            .min_w_0()
            .font_family(cx.theme().fonts.ui.clone())
            .child(self.toolbar(window, cx))
            .child(body)
    }
}

pub fn labelled(key: &str) -> SharedString {
    glyph_core::note_properties::property_label(key).into()
}

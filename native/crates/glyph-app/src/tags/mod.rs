mod refactor;
mod rows;

use std::collections::BTreeMap;

use glyph_core::{
    api::{
        PersonCount, TagAppearance, TagCount, people_list, tag_appearance_list, tag_appearance_set,
        tags_list,
    },
    note_properties::tag_icons::tag_icon,
};
use gpui::{App, AppContext as _, Context, Entity, SharedString, Subscription, Task, Window};

pub use rows::{TagRow, tag_rows};

use crate::{
    app,
    shell::{ShellContext, SpaceAccess, SpaceChanges, SpaceEvent},
    t,
    ui::{AppearancePicker, AppearancePickerEvent, report_error},
};

const TAG_LIMIT: u32 = 2000;

type Loaded = (
    Vec<TagCount>,
    Vec<PersonCount>,
    BTreeMap<String, TagAppearance>,
);

pub struct Tags {
    access: SpaceAccess,
    tags: Vec<TagCount>,
    people: Vec<PersonCount>,
    appearance: BTreeMap<String, TagAppearance>,
    error: Option<SharedString>,
    is_refactoring: bool,
    _load: Option<Task<()>>,
    _changes: Subscription,
}

impl Tags {
    pub fn new(
        access: SpaceAccess,
        changes: &Entity<SpaceChanges>,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = cx.subscribe(changes, |tags, _, event, cx| match event {
            SpaceEvent::Changed(_) | SpaceEvent::Indexed => tags.load(cx),
        });
        let mut tags = Self {
            access,
            tags: Vec::new(),
            people: Vec::new(),
            appearance: BTreeMap::new(),
            error: None,
            is_refactoring: false,
            _load: None,
            _changes: changes,
        };
        tags.load(cx);
        tags
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let loaded = self
            .access
            .run(cx, |core, window| -> Result<Loaded, String> {
                Ok((
                    tags_list(core, window, Some(TAG_LIMIT), None, None)?,
                    people_list(core, window, Some(TAG_LIMIT), None)?,
                    tag_appearance_list(core, window)?,
                ))
            });
        self._load = Some(cx.spawn(async move |tags, cx| {
            let loaded = loaded.await;
            let shown = tags.update(cx, |tags, cx| {
                match loaded {
                    Ok((list, people, appearance)) => {
                        tags.tags = list;
                        tags.people = people;
                        tags.appearance = appearance;
                        tags.error = None;
                    }
                    Err(error) => tags.error = Some(error.into()),
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the space closed before its tags were read");
            }
        }));
    }

    pub fn tags(&self) -> &[TagCount] {
        &self.tags
    }

    pub fn people(&self) -> &[PersonCount] {
        &self.people
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    pub fn is_refactoring(&self) -> bool {
        self.is_refactoring
    }

    pub fn icon<'a>(&'a self, tag: &str, cx: &App) -> &'a str {
        tag_icon(
            tag,
            &self.appearance,
            app::settings(cx).editor.beautiful_tags,
        )
    }

    fn picked_icon(&self, tag: &str) -> Option<SharedString> {
        let picked = self.appearance.get(tag)?.icon.clone()?;
        Some(picked.into())
    }
}

impl ShellContext {
    pub fn pick_tag_icon(&self, tag: &str, window: &mut Window, cx: &mut App) {
        let shown = self.tags.read(cx).picked_icon(tag);
        let picker = cx.new(|cx| AppearancePicker::new(shown, window, cx));
        let tag = tag.to_owned();
        self.pick_icon(picker, window, cx, move |context, event, window, cx| {
            let icon = match event {
                AppearancePickerEvent::Icon(icon) => Some(icon.to_string()),
                AppearancePickerEvent::Reset => None,
                AppearancePickerEvent::Color(_) => return,
            };
            let tag = tag.clone();
            let saved = context.run(cx, move |core, window| {
                tag_appearance_set(core, window, tag, icon)
            });
            context.finish(
                saved,
                window,
                cx,
                |context, saved, window, cx| match saved {
                    Ok(_) => context.tags.update(cx, |tags, cx| tags.load(cx)),
                    Err(error) => {
                        report_error(t!("tags.iconUpdateFailed"), &error, window, cx);
                    }
                },
            );
        });
    }
}

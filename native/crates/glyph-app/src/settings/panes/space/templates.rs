use glyph_core::{
    Core,
    api::{TemplateEntry, templates_list},
    dates::periods::PeriodKind,
    settings::{
        SettingsScope, space_setting_write,
        space_settings::{
            TEMPLATES_DAILY_NOTE_TEMPLATE, TEMPLATES_MONTHLY_NOTE_TEMPLATE,
            TEMPLATES_QUARTERLY_NOTE_TEMPLATE, TEMPLATES_WEEKLY_NOTE_TEMPLATE,
        },
    },
};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, Render, SharedString, Task, Window, div,
    prelude::*,
};

use super::{folder_field::FolderField, folders::TEMPLATES};
use crate::{
    app::core,
    assets::IconName,
    settings::{
        pane::{Pane, settings_select, space_scope},
        parts::{Section, SettingsRow},
    },
    t,
    ui::SelectOption,
};

const PERIODS: [(PeriodKind, &str, &str); 4] = [
    (PeriodKind::Day, "space-default-daily-template", "day"),
    (PeriodKind::Week, "space-default-weekly-template", "week"),
    (PeriodKind::Month, "space-default-monthly-template", "month"),
    (
        PeriodKind::Quarter,
        "space-default-quarterly-template",
        "quarter",
    ),
];

fn save_template(
    core: &Core,
    scope: &SettingsScope,
    kind: PeriodKind,
    path: Option<String>,
) -> Result<(), String> {
    let setting = match kind {
        PeriodKind::Day => &TEMPLATES_DAILY_NOTE_TEMPLATE,
        PeriodKind::Week => &TEMPLATES_WEEKLY_NOTE_TEMPLATE,
        PeriodKind::Month => &TEMPLATES_MONTHLY_NOTE_TEMPLATE,
        PeriodKind::Quarter => &TEMPLATES_QUARTERLY_NOTE_TEMPLATE,
    };
    space_setting_write(core, setting, &path, scope)
}

fn listed_templates(
    core: &Core,
    window: &str,
    folder: &str,
    chosen: Vec<(PeriodKind, String)>,
) -> Result<Vec<TemplateEntry>, String> {
    let scope = space_scope(core, window)?;
    let templates = templates_list(core, window, folder)?;
    for (kind, path) in chosen {
        if !templates.iter().any(|template| template.rel_path == path) {
            save_template(core, &scope, kind, None)?;
        }
    }
    Ok(templates)
}

fn shown_path(path: &str, folder: &str) -> SharedString {
    let inside = path.strip_prefix(folder).unwrap_or(path);
    inside.trim_start_matches('/').to_owned().into()
}

pub(super) struct Templates {
    pane: Pane,
    folder: Entity<FolderField>,
    listed: Option<String>,
    templates: Vec<TemplateEntry>,
    loading: Option<Task<()>>,
}

impl Templates {
    pub fn new(pane: Pane, cx: &mut Context<Self>) -> Self {
        let field = pane.clone();
        Self {
            pane,
            folder: cx.new(|_| FolderField::new(field, TEMPLATES)),
            listed: None,
            templates: Vec::new(),
            loading: None,
        }
    }

    fn follow_folder(&mut self, cx: &mut Context<Self>) {
        let settings = &self.pane.settings(cx).templates;
        if self.listed == settings.folder {
            return;
        }
        self.listed = settings.folder.clone();
        self.templates.clear();
        let Some(folder) = settings.folder.clone() else {
            self.loading = None;
            return;
        };
        let chosen = PERIODS.iter();
        let chosen =
            chosen.filter_map(|(kind, ..)| Some((*kind, settings.for_period(*kind)?.to_owned())));
        let chosen: Vec<_> = chosen.collect();
        let (core, window) = (core(cx).clone(), self.pane.window_label());
        let listed =
            cx.background_spawn(async move { listed_templates(&core, &window, &folder, chosen) });
        self.loading = Some(cx.spawn(async move |templates, cx| {
            let listed = listed.await;
            let shown = templates.update(cx, |templates, cx| {
                let error = listed.as_ref().err().map(SharedString::from);
                templates
                    .folder
                    .update(cx, |folder, cx| folder.fail(error, cx));
                templates.templates = listed.unwrap_or_default();
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed before the templates were listed");
            }
        }));
    }

    fn period_row(
        &self,
        (kind, id, name): (PeriodKind, &'static str, &str),
        cx: &Context<Self>,
    ) -> SettingsRow {
        let settings = &self.pane.settings(cx).templates;
        let folder = settings.folder.as_deref().unwrap_or_default();
        let none = SelectOption::new(None, t!("settings.general:templates.none"))
            .icon(IconName::UnavailableIcon);
        let listed = self.templates.iter().map(|template| {
            let path = template.rel_path.clone();
            SelectOption::new(Some(path.clone()), shown_path(&path, folder))
                .icon(IconName::NoteIcon)
        });
        let pane = self.pane.clone();
        let select = settings_select(
            id,
            settings.for_period(kind).map(str::to_owned),
            [none].into_iter().chain(listed).collect(),
            cx,
            move |path, _, cx| {
                pane.save_in_space(cx, move |core, scope| {
                    save_template(core, scope, kind, path)
                });
            },
        );
        let label = t!(&format!("settings.general:periodNoteTemplates.{name}"));
        self.pane
            .row(id, label, cx)
            .control(select.disabled(self.templates.is_empty()))
    }
}

impl Render for Templates {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_folder(cx);
        let has_folder = self.listed.is_some();
        let count = self.templates.len();
        let help = div()
            .child(t!("settings.general:templates.folder.description"))
            .when(has_folder, |help| {
                help.child(
                    div().child(t!("settings.general:templates.folder.found", count = count)),
                )
            });
        let periods = self.pane.settings(cx).daily_notes.clone();
        let rows = PERIODS.into_iter();
        let rows = rows
            .filter(|(kind, ..)| periods.is_enabled(*kind))
            .map(|period| self.period_row(period, cx));
        let rows: Vec<_> = rows.collect();
        Section::new(t!("settings.general:templates.sectionTitle"))
            .row(
                self.pane
                    .row(
                        "space-template-folder",
                        t!("settings.general:templates.folder.label"),
                        cx,
                    )
                    .help(help)
                    .control(self.folder.clone()),
            )
            .rows(rows)
    }
}

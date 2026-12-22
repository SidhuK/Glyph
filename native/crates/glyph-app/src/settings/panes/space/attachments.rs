use glyph_core::{
    Core,
    rel_path::{normalize_rel_path, validate_rel_folder_path},
    settings::{
        AttachmentStorageMode, SettingsScope, space_setting_write,
        space_settings::{ATTACHMENT_FOLDER, ATTACHMENT_STORAGE_MODE, DEFAULT_ATTACHMENT_FOLDER},
    },
};
use gpui::{
    AnyElement, AppContext as _, Context, Entity, Focusable as _, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};

use super::{folder_field::FolderField, folders::ATTACHMENTS};
use crate::{
    assets::IconName,
    settings::{
        pane::{Pane, settings_select},
        parts::{Section, SettingsButton, Tone, error_notice, text_box},
    },
    t,
    ui::{InputEvent, InputState, SelectOption},
};

const SUBFOLDER_WIDTH: f32 = 180.;

fn text(key: &str) -> SharedString {
    t!(&format!("settings.general:space.attachments.{key}"))
}

fn icon(mode: AttachmentStorageMode) -> IconName {
    match mode {
        AttachmentStorageMode::SpaceRoot => IconName::Home01Icon,
        AttachmentStorageMode::SpecificFolder => IconName::Folder01Icon,
        AttachmentStorageMode::NoteFolder => IconName::NoteIcon,
        AttachmentStorageMode::NoteSubfolder => IconName::FolderTreeIcon,
    }
}

fn save_mode(
    core: &Core,
    scope: &SettingsScope,
    previous: AttachmentStorageMode,
    next: AttachmentStorageMode,
) -> Result<(), String> {
    space_setting_write(core, &ATTACHMENT_STORAGE_MODE, &next, scope)?;
    if next.reads_folder_differently_from(previous) {
        let folder = DEFAULT_ATTACHMENT_FOLDER.to_owned();
        space_setting_write(core, &ATTACHMENT_FOLDER, &folder, scope)?;
    }
    Ok(())
}

pub(super) struct AttachmentLocation {
    pane: Pane,
    folder: Entity<FolderField>,
    subfolder: Entity<InputState>,
    error: Option<SharedString>,
    _typing: Subscription,
}

impl AttachmentLocation {
    pub fn new(pane: Pane, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = pane.clone();
        let saved = pane.settings(cx).editor.attachment_folder.clone();
        let subfolder = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(DEFAULT_ATTACHMENT_FOLDER)
                .default_value(saved)
        });
        let typing = cx.subscribe(&subfolder, |location, _, event, cx| match event {
            InputEvent::Change => {
                location.error = None;
                cx.notify();
            }
            InputEvent::Blur | InputEvent::PressEnter { .. } => location.save_subfolder(cx),
            _ => {}
        });
        Self {
            pane,
            folder: cx.new(|_| FolderField::new(field, ATTACHMENTS)),
            subfolder,
            error: None,
            _typing: typing,
        }
    }

    fn mode(&self, cx: &gpui::App) -> AttachmentStorageMode {
        self.pane.settings(cx).editor.attachment_storage_mode
    }

    fn save_subfolder(&mut self, cx: &mut Context<Self>) {
        let typed = self.subfolder.read(cx).value();
        cx.notify();
        if let Err(error) = validate_rel_folder_path(&typed) {
            self.error = Some(error.into());
            return;
        }
        let folder = normalize_rel_path(&typed);
        if folder != self.pane.settings(cx).editor.attachment_folder {
            self.save_folder(folder, cx);
        }
    }

    fn save_folder(&self, folder: String, cx: &mut Context<Self>) {
        self.pane.save_in_space(cx, move |core, scope| {
            space_setting_write(core, &ATTACHMENT_FOLDER, &folder, scope)
        });
    }

    fn reset_subfolder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        self.subfolder.update(cx, |input, cx| {
            input.set_value(DEFAULT_ATTACHMENT_FOLDER, window, cx);
        });
        self.save_folder(DEFAULT_ATTACHMENT_FOLDER.to_owned(), cx);
    }

    fn follow_folder(&self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.pane.settings(cx).editor.attachment_folder.clone();
        let is_typing = self.subfolder.focus_handle(cx).is_focused(window);
        let is_saving = self.pane.rows.read(cx).saving > 0;
        if is_typing || is_saving || self.error.is_some() {
            return;
        }
        self.subfolder.update(cx, |input, cx| {
            if input.value().as_ref() != saved {
                input.set_value(saved, window, cx);
            }
        });
    }

    fn folder_editor(&self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        match self.mode(cx) {
            AttachmentStorageMode::SpecificFolder => Some(self.folder.clone().into_any_element()),
            AttachmentStorageMode::NoteSubfolder => {
                let location = cx.entity();
                let reset = SettingsButton::new(
                    "reset-subfolder",
                    t!("settings.general:folderPicker.reset"),
                    move |window, cx| {
                        location.update(cx, |location, cx| location.reset_subfolder(window, cx));
                    },
                )
                .tone(Tone::Ghost)
                .hint(text("resetSubfolder"));
                let input = text_box(&self.subfolder, px(SUBFOLDER_WIDTH), false, window, cx);
                let row = div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(12.))
                    .child(input)
                    .child(reset);
                Some(row.into_any_element())
            }
            _ => None,
        }
    }
}

impl Render for AttachmentLocation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_folder(window, cx);
        let mode = self.mode(cx);
        let options = AttachmentStorageMode::ALL.iter().map(|mode| {
            SelectOption::new(*mode, text(&format!("options.{mode}"))).icon(icon(*mode))
        });
        let pane = self.pane.clone();
        let select = settings_select(
            "attachment-location",
            mode,
            options.collect(),
            cx,
            move |next, _, cx| {
                pane.save_in_space(cx, move |core, scope| save_mode(core, scope, mode, next));
            },
        );
        let help = div()
            .child(text("description"))
            .child(div().child(text(&format!("help.{mode}"))));
        let editor = self.folder_editor(window, cx);
        let error = self.error.clone().map(|error| error_notice(error, cx));
        let control = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().flex().justify_end().child(select))
            .children(editor)
            .children(error);
        Section::new(text("sectionTitle")).row(
            self.pane
                .row("space-attachments-location", text("location"), cx)
                .help(help)
                .control(control),
        )
    }
}

mod api_key;
mod connection;
mod provider;
#[cfg(test)]
mod tests;

use glyph_core::{
    CoreEvent,
    api::{
        AiModel, AiProfile, AiProviderKind, ai_active_profile_set, ai_models_list,
        ai_profile_upsert, ai_secret_status,
    },
};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable as _, IntoElement, Render,
    SharedString, Subscription, Task, Window, div, prelude::*,
};
use serde_json::json;

use self::provider::{base_url_placeholder, needs_api_key};
use crate::{
    ai::{Profiles, read_profiles},
    app::{core, core_events},
    settings::{pane::Pane, parts::Section},
    t,
    theme::ActiveTheme as _,
    ui::{InputEvent, InputState, translated_input},
};

const TOOLS_ON: &str = "create";
const TOOLS_OFF: &str = "chat";

enum Models {
    Unread,
    Loading { _task: Task<()> },
    Ready(Vec<AiModel>),
    Failed(SharedString),
}

impl Models {
    fn ready(&self) -> Option<&[AiModel]> {
        match self {
            Self::Ready(models) => Some(models),
            _ => None,
        }
    }
}

pub(super) struct AiPane {
    pane: Pane,
    profiles: Vec<AiProfile>,
    draft: Option<AiProfile>,
    models: Models,
    has_key: Option<bool>,
    key: Entity<InputState>,
    key_notice: Option<Task<()>>,
    base_url: Entity<InputState>,
    effort: Entity<InputState>,
    reading: Option<Task<()>>,
    changing_key: Option<Task<()>>,
    switching: Option<Task<()>>,
    _events: [Subscription; 4],
}

struct Loaded {
    profiles: Vec<AiProfile>,
    active: Option<AiProfile>,
    has_key: Option<bool>,
}

fn text(key: &str) -> SharedString {
    t!(&format!("settings.ai:{key}"))
}

fn written(input: &Entity<InputState>, cx: &App) -> Option<String> {
    let value = input.read(cx).value();
    (!value.is_empty()).then(|| value.to_string())
}

fn address(profile: &AiProfile) -> (Option<&str>, bool) {
    (profile.base_url.as_deref(), profile.allow_private_hosts)
}

fn load(core: &glyph_core::Core, window: &str) -> Result<Loaded, String> {
    let Profiles { all, active } = read_profiles(core, window)?;
    let id = active.as_ref().map(|active| active.id.clone());
    let has_key = id
        .map(|id| ai_secret_status(core, window, id))
        .transpose()?;
    Ok(Loaded {
        profiles: all,
        active,
        has_key,
    })
}

impl AiPane {
    pub fn new(pane: Pane, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let key = translated_input(|| text("apiKey.placeholder"), window, cx);
        key.update(cx, |key, cx| key.set_masked(true, window, cx));
        let base_url = cx.new(|cx| InputState::new(window, cx));
        let effort = translated_input(|| text("reasoning.placeholder"), window, cx);
        let events = [
            cx.observe(&pane.rows, |_, _, cx| cx.notify()),
            cx.subscribe(&base_url, |ai, input, event, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    let url = written(&input, cx);
                    ai.change(|draft| draft.base_url = url, cx);
                }
            }),
            cx.subscribe(&effort, |ai, input, event, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    let effort = written(&input, cx);
                    ai.change(|draft| draft.reasoning_effort = effort, cx);
                }
            }),
            cx.subscribe_in(&core_events(cx), window, |ai, _, envelope, window, cx| {
                if matches!(envelope.event, CoreEvent::AiProfilesUpdated) {
                    ai.read(window, cx);
                }
            }),
        ];
        let mut ai = Self {
            pane,
            profiles: Vec::new(),
            draft: None,
            models: Models::Unread,
            has_key: None,
            key,
            key_notice: None,
            base_url,
            effort,
            reading: None,
            changing_key: None,
            switching: None,
            _events: events,
        };
        ai.read(window, cx);
        ai
    }

    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let loaded = self.pane.in_background(cx, load);
        self.reading = Some(cx.spawn_in(window, async move |ai, cx| {
            let loaded = loaded.await;
            let shown = ai.update_in(cx, |ai, window, cx| match loaded {
                Ok(loaded) => ai.show(loaded, window, cx),
                Err(error) => ai.pane.rows.update(cx, |rows, cx| rows.fail(error, cx)),
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed before the AI profiles were read");
            }
        }));
    }

    fn show(&mut self, loaded: Loaded, window: &mut Window, cx: &mut Context<Self>) {
        if self.switching.is_some() || self.pane.rows.read(cx).saving > 0 {
            return;
        }
        self.profiles = loaded.profiles;
        self.has_key = loaded.has_key;
        self.show_profile(loaded.active, window, cx);
    }

    fn show_profile(
        &mut self,
        profile: Option<AiProfile>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = |profile: &Option<AiProfile>| profile.as_ref().map(|profile| profile.id.clone());
        let is_other = id(&self.draft) != id(&profile);
        self.draft = profile;
        if is_other {
            self.forget_models();
            self.key_notice = None;
            self.key.update(cx, |key, cx| key.set_value("", window, cx));
        }
        let draft = self.draft.as_ref();
        let fields = [
            (
                &self.base_url,
                draft.and_then(|draft| draft.base_url.clone()),
            ),
            (
                &self.effort,
                draft.and_then(|draft| draft.reasoning_effort.clone()),
            ),
        ];
        for (input, value) in fields {
            let is_typing = !is_other && input.focus_handle(cx).is_focused(window);
            let value = value.unwrap_or_default();
            if !is_typing && input.read(cx).value().as_ref() != value {
                input.update(cx, |input, cx| input.set_value(value, window, cx));
            }
        }
        if let Some(draft) = draft {
            let placeholder = base_url_placeholder(draft.provider);
            self.base_url.update(cx, |input, cx| {
                input.set_placeholder(placeholder, window, cx);
            });
        }
        cx.notify();
    }

    fn change(&mut self, change: impl FnOnce(&mut AiProfile), cx: &mut Context<Self>) {
        let Some(draft) = &mut self.draft else {
            return;
        };
        let before = draft.clone();
        change(draft);
        if json!(draft) == json!(before) {
            return;
        }
        let next = draft.clone();
        if address(&next) != address(&before) {
            self.forget_models();
        }
        if let Some(kept) = self.profiles.iter_mut().find(|kept| kept.id == next.id) {
            *kept = next.clone();
        }
        self.pane.save(cx, move |core, window| {
            ai_profile_upsert(core, window, next).map(|_| ())
        });
        cx.notify();
    }

    fn switch(&mut self, provider: AiProviderKind, window: &mut Window, cx: &mut Context<Self>) {
        let mut profiles = self.profiles.iter();
        let Some(next) = profiles
            .find(|profile| profile.provider == provider)
            .cloned()
        else {
            return;
        };
        if self.draft.as_ref().is_some_and(|draft| draft.id == next.id) {
            return;
        }
        self.pane.rows.update(cx, |rows, cx| rows.clear_error(cx));
        let id = next.id.clone();
        self.has_key = None;
        self.show_profile(Some(next), window, cx);
        let switched = self.pane.in_background(cx, move |core, window| {
            ai_active_profile_set(core, window, Some(id))
        });
        self.switching = Some(cx.spawn_in(window, async move |ai, cx| {
            let switched = switched.await;
            let shown = ai.update_in(cx, |ai, window, cx| {
                ai.switching = None;
                if let Err(error) = switched {
                    ai.pane.rows.update(cx, |rows, cx| rows.fail(error, cx));
                }
                ai.read(window, cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed while the provider changed");
            }
        }));
    }

    fn can_list_models(&self, provider: AiProviderKind) -> bool {
        !needs_api_key(provider) || self.has_key == Some(true)
    }

    fn forget_models(&mut self) {
        self.models = Models::Unread;
    }

    fn list_models(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = &self.draft else {
            return;
        };
        if !matches!(self.models, Models::Unread)
            || !self.can_list_models(draft.provider)
            || self.pane.rows.read(cx).saving > 0
        {
            return;
        }
        let (id, provider) = (draft.id.clone(), draft.provider);
        let (core, window) = (core(cx).clone(), self.pane.window_label());
        let task = cx.spawn(async move |ai, cx| {
            let models = ai_models_list(&core, &window, id, Some(provider)).await;
            let shown = ai.update(cx, |ai, cx| {
                ai.models = match models {
                    Ok(models) => Models::Ready(models),
                    Err(error) => Models::Failed(error.into()),
                };
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed before the models were listed");
            }
        });
        self.models = Models::Loading { _task: task };
    }

    fn availability(&self, is_enabled: bool, cx: &Context<Self>) -> Section {
        let section = Section::new(text("availability.title")).row(
            self.pane
                .toggle("ai-features", text("availability.features"), cx)
                .help(text("availability.featuresHelp")),
        );
        if is_enabled {
            let tools = "ai-assistant-behavior-tools";
            let pane = self.pane.clone();
            let has_tools = pane.value(tools, cx) == json!(TOOLS_ON);
            return section.row(
                self.pane
                    .row(tools, text("availability.tools"), cx)
                    .help(text("availability.toolsHelp"))
                    .toggle(has_tools, move |has_tools, _, cx| {
                        let mode = if has_tools { TOOLS_ON } else { TOOLS_OFF };
                        pane.write(tools, json!(mode), cx);
                    }),
            );
        }
        let theme = cx.theme();
        let hidden = div()
            .max_w(gpui::px(240.))
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_tertiary)
            .child(text("availability.hidden"));
        section.row(
            self.pane
                .row("ai-configuration", text("availability.configuration"), cx)
                .help(text("availability.configurationHelp"))
                .control(hidden),
        )
    }
}

impl Render for AiPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_enabled = self.pane.is_on("ai-features", cx);
        if is_enabled {
            self.list_models(cx);
        }
        let mut content: Vec<AnyElement> =
            vec![self.availability(is_enabled, cx).into_any_element()];
        if let Some(draft) = self.draft.as_ref().filter(|_| is_enabled) {
            content.push(self.connection(draft, window, cx).into_any_element());
            if needs_api_key(draft.provider) {
                content.push(self.api_key(window, cx).into_any_element());
            }
        }
        super::frame(&self.pane, content, cx)
    }
}

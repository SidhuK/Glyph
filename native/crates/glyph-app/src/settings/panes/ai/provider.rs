use glyph_core::api::{AiModel, AiProfile, AiProviderKind};
use gpui::{Context, IntoElement, SharedString, Window, div, prelude::*, px};

use super::{
    AiPane, Models,
    connection::{Connection, connection_picker, provider_menu},
    text,
};
use crate::{
    i18n::translate_optional,
    settings::{
        pane::{SELECT_MAX_WIDTH, SELECT_MIN_WIDTH, settings_select},
        parts::{Section, SettingsButton, SettingsRow, text_box},
    },
    theme::ActiveTheme as _,
    ui::SelectOption,
};

const FIELD_WIDTH: f32 = 240.;

pub(super) fn needs_api_key(provider: AiProviderKind) -> bool {
    matches!(
        provider,
        AiProviderKind::Openai
            | AiProviderKind::Anthropic
            | AiProviderKind::Gemini
            | AiProviderKind::Openrouter
            | AiProviderKind::OpenaiCompat
    )
}

fn has_effort(provider: AiProviderKind) -> bool {
    matches!(
        provider,
        AiProviderKind::CodexChatgpt | AiProviderKind::Pi | AiProviderKind::Grok
    )
}

fn names_chats(provider: AiProviderKind) -> bool {
    matches!(
        provider,
        AiProviderKind::CodexChatgpt
            | AiProviderKind::ClaudeCode
            | AiProviderKind::Cursor
            | AiProviderKind::Opencode
    )
}

pub(super) fn has_base_url(provider: AiProviderKind) -> bool {
    matches!(
        provider,
        AiProviderKind::OpenaiCompat | AiProviderKind::LlamaCpp
    )
}

pub(super) fn base_url_placeholder(provider: AiProviderKind) -> &'static str {
    match provider {
        AiProviderKind::LlamaCpp => "http://localhost:8080/v1",
        _ => "https://api.example.com/v1",
    }
}

fn sentence_case(value: &str) -> String {
    let mut letters = value.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

fn effort_label(effort: &str) -> SharedString {
    translate_optional(&format!("settings.ai:reasoning.levels.{effort}"))
        .unwrap_or_else(|| sentence_case(effort).into())
}

pub(super) fn with_model(profile: &AiProfile, id: &str, models: &[AiModel]) -> AiProfile {
    let model = models.iter().find(|model| model.id == id);
    let current = profile.reasoning_effort.clone();
    let offered = model.and_then(|model| model.reasoning_effort.as_deref());
    let is_offered = offered
        .unwrap_or_default()
        .iter()
        .any(|option| Some(&option.effort) == current.as_ref());
    let fallback = model.and_then(|model| model.default_reasoning_effort.clone());
    let effort = match is_offered {
        true => current,
        false => fallback.or(current),
    };
    AiProfile {
        model: id.to_owned(),
        reasoning_effort: effort.filter(|_| has_effort(profile.provider)),
        ..profile.clone()
    }
}

fn model_options(
    models: &[AiModel],
    first: SharedString,
    value: &str,
) -> Vec<SelectOption<String>> {
    let is_known = value.is_empty() || models.iter().any(|model| model.id == value);
    let unknown = (!is_known).then(|| SelectOption::new(value.to_owned(), value.to_owned()));
    let known = models
        .iter()
        .map(|model| SelectOption::new(model.id.clone(), model.name.clone()));
    let first = SelectOption::new(String::new(), first);
    std::iter::once(first).chain(unknown).chain(known).collect()
}

impl AiPane {
    fn model_status(&self, draft: &AiProfile, cx: &Context<Self>) -> Option<gpui::Div> {
        let theme = cx.theme();
        let status = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .py(px(8.))
            .px(px(10.))
            .text_size(theme.scale.text.xs)
            .text_color(theme.colors.text_tertiary)
            .text_center();
        if !self.can_list_models(draft.provider) {
            return Some(status.child(text("model.needsApiKey")));
        }
        match &self.models {
            Models::Ready(models) if models.is_empty() => Some(status.child(text("model.empty"))),
            Models::Failed(error) => {
                let ai = cx.entity();
                let retry =
                    SettingsButton::new("retry-models", text("model.retry"), move |_, cx| {
                        ai.update(cx, |ai, cx| {
                            ai.forget_models();
                            cx.notify();
                        });
                    });
                let error = div().w_full().child(error.clone());
                Some(
                    status
                        .text_color(theme.colors.status_danger_fg)
                        .child(error)
                        .child(retry),
                )
            }
            _ => None,
        }
    }

    fn model(&self, draft: &AiProfile, cx: &Context<Self>) -> SettingsRow {
        let models = self.models.ready();
        let options = match self.models {
            Models::Loading(_) => vec![SelectOption::new(
                draft.model.clone(),
                text("model.connecting"),
            )],
            _ => model_options(
                models.unwrap_or_default(),
                text("model.placeholder"),
                &draft.model,
            ),
        };
        let ai = cx.entity();
        let select = settings_select(
            "ai-model",
            draft.model.clone(),
            options,
            cx,
            move |id: String, _, cx| {
                ai.update(cx, |ai, cx| {
                    let models = ai.models.ready().unwrap_or_default().to_vec();
                    ai.change(|draft| *draft = with_model(draft, &id, &models), cx);
                });
            },
        )
        .disabled(models.is_none());
        let status = self.model_status(draft, cx);
        self.pane
            .row("ai-provider-model", text("model.label"), cx)
            .help(text("model.description"))
            .control(
                div()
                    .min_w(px(SELECT_MIN_WIDTH))
                    .max_w(px(SELECT_MAX_WIDTH))
                    .child(select.w_full())
                    .children(status),
            )
    }

    fn chat_naming(&self, draft: &AiProfile, cx: &Context<Self>) -> Option<SettingsRow> {
        if !names_chats(draft.provider) {
            return None;
        }
        let value = draft.chat_naming_model.clone().unwrap_or_default();
        let models = self.models.ready().unwrap_or_default();
        let options = model_options(models, text("chatNaming.sameModel"), &value);
        let ai = cx.entity();
        let select = settings_select("ai-naming", value, options, cx, move |id: String, _, cx| {
            let model = Some(id).filter(|id| !id.is_empty());
            ai.update(cx, |ai, cx| {
                ai.change(|draft| draft.chat_naming_model = model, cx);
            });
        });
        Some(
            self.pane
                .row("ai-chat-naming-model", text("chatNaming.label"), cx)
                .help(text("chatNaming.description"))
                .control(select),
        )
    }

    fn effort(
        &self,
        draft: &AiProfile,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<SettingsRow> {
        if !has_effort(draft.provider) {
            return None;
        }
        let models = self.models.ready().unwrap_or_default();
        let model = models.iter().find(|model| model.id == draft.model);
        let offered = model.and_then(|model| model.reasoning_effort.as_deref());
        let offered = offered.unwrap_or_default();
        let value = draft
            .reasoning_effort
            .clone()
            .or_else(|| model?.default_reasoning_effort.clone())
            .or_else(|| Some(offered.first()?.effort.clone()))
            .unwrap_or_default();
        let chosen = offered.iter().find(|option| option.effort == value);
        let help = chosen
            .and_then(|option| option.description.clone())
            .filter(|description| !description.is_empty())
            .map_or_else(|| text("reasoning.description"), SharedString::from);
        let row = self
            .pane
            .row("ai-reasoning-level", text("reasoning.label"), cx)
            .help(help);
        if offered.is_empty() {
            let theme = cx.theme();
            let hint = div()
                .mt(px(4.))
                .text_size(theme.scale.text.xs)
                .text_color(theme.colors.text_tertiary)
                .child(text("reasoning.manualHint"));
            let field = text_box(&self.effort, px(FIELD_WIDTH), false, window, cx);
            return Some(row.control(div().w(px(FIELD_WIDTH)).child(field).child(hint)));
        }
        let options = offered
            .iter()
            .map(|option| SelectOption::new(option.effort.clone(), effort_label(&option.effort)));
        let ai = cx.entity();
        let select = settings_select(
            "ai-effort",
            value,
            options.collect(),
            cx,
            move |effort: String, _, cx| {
                ai.update(cx, |ai, cx| {
                    ai.change(|draft| draft.reasoning_effort = Some(effort), cx);
                });
            },
        );
        Some(row.control(select))
    }

    fn server(&self, draft: &AiProfile, window: &Window, cx: &Context<Self>) -> Vec<SettingsRow> {
        if !has_base_url(draft.provider) {
            return Vec::new();
        }
        let (url_help, network_help) = match draft.provider {
            AiProviderKind::LlamaCpp => {
                ("baseUrl.descriptionLlama", "localNetwork.descriptionLlama")
            }
            _ => (
                "baseUrl.descriptionCustom",
                "localNetwork.descriptionCustom",
            ),
        };
        let ai = cx.entity();
        let field = text_box(&self.base_url, px(FIELD_WIDTH), false, window, cx);
        vec![
            self.pane
                .row("ai-base-url", text("baseUrl.label"), cx)
                .help(text(url_help))
                .control(field),
            self.pane
                .row("ai-local-network", text("localNetwork.label"), cx)
                .help(text(network_help))
                .toggle(draft.allow_private_hosts, move |allowed, _, cx| {
                    ai.update(cx, |ai, cx| {
                        ai.change(|draft| draft.allow_private_hosts = allowed, cx);
                    });
                }),
        ]
    }

    pub(super) fn connection(
        &self,
        draft: &AiProfile,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let (typed, chosen) = (cx.entity(), cx.entity());
        let picker = connection_picker(
            draft.provider,
            move |provider, window, cx| {
                typed.update(cx, |ai, cx| ai.switch(provider, window, cx));
            },
            cx,
        );
        let menu = provider_menu(
            draft.provider,
            move |provider, window, cx| {
                chosen.update(cx, |ai, cx| ai.switch(provider, window, cx));
            },
            cx,
        );
        Section::new(text("connection.sectionTitle"))
            .row(
                self.pane
                    .row("ai-connection-type", text("connection.type.label"), cx)
                    .help(text("connection.type.description"))
                    .control(picker),
            )
            .row(
                self.pane
                    .row("ai-provider-service", text("connection.provider.label"), cx)
                    .help(Connection::of(draft.provider).text("providerDescription"))
                    .control(div().w(px(SELECT_MIN_WIDTH)).child(menu)),
            )
            .row(self.model(draft, cx))
            .rows(self.chat_naming(draft, cx))
            .rows(self.effort(draft, window, cx))
            .rows(self.server(draft, window, cx))
    }
}

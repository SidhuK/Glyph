use glyph_core::{
    ai_chat::format_model_id,
    api::{AiModel, ai_models_list, ai_profile_upsert},
};
use gpui::{Context, SharedString};

use super::Assistant;
use crate::{ai::profiles::with_model, t};

pub enum ModelList {
    Unread,
    Loading,
    Ready(Vec<AiModel>),
    Failed(SharedString),
}

impl Assistant {
    pub fn models(&self) -> &ModelList {
        &self.models
    }

    fn known_models(&self) -> &[AiModel] {
        match &self.models {
            ModelList::Ready(models) => models,
            _ => &[],
        }
    }

    pub fn list_models(&mut self, cx: &mut Context<Self>) {
        if matches!(self.models, ModelList::Loading) {
            return;
        }
        let Some(active) = &self.active else {
            return;
        };
        let (id, provider) = (active.id.clone(), active.provider);
        let (core, window) = (self.access.core.clone(), self.access.window.clone());
        self.models = ModelList::Loading;
        self._listing = Some(cx.spawn(async move |assistant, cx| {
            let models = ai_models_list(&core, &window, id, Some(provider)).await;
            let shown = assistant.update(cx, |assistant, cx| {
                assistant.models = match models {
                    Ok(models) => ModelList::Ready(models),
                    Err(error) => ModelList::Failed(error.into()),
                };
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the space closed before its models were listed");
            }
        }));
        cx.notify();
    }

    pub fn pick_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(active) = &self.active else {
            return;
        };
        let next = with_model(active, id, self.known_models());
        let saved = self.access.run(cx, move |core, window| {
            ai_profile_upsert(core, window, next)
        });
        self.finish(saved, cx, |assistant, saved, _| match saved {
            Ok(saved) => {
                if assistant
                    .active
                    .as_ref()
                    .is_some_and(|active| active.id == saved.id)
                {
                    assistant.active = Some(saved);
                }
                assistant.profile_error = None;
            }
            Err(error) => assistant.profile_error = Some(error.into()),
        });
    }

    pub fn model_label(&self) -> SharedString {
        let Some(active) = self.active.as_ref().filter(|one| !one.model.is_empty()) else {
            return t!("ai.modelSelector.label");
        };
        self.model_name(&active.model)
            .filter(|name| **name != active.model)
            .map_or_else(|| format_model_id(&active.model).into(), SharedString::from)
    }

    pub fn model_name(&self, id: &str) -> Option<String> {
        let models = self.known_models();
        let model = models.iter().find(|model| model.id == id)?;
        (!model.name.is_empty()).then(|| model.name.clone())
    }
}

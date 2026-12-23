mod chat;
mod history;
mod models;

use std::{
    collections::HashMap,
    time::{SystemTime, UNIX_EPOCH},
};

use glyph_core::{
    CoreEvent,
    ai_chat::{Activity, Conversation, SelectedPassage},
    api::{AiContextIndexResponse, AiProfile, ai_context_index},
};
use gpui::{
    App, AppContext as _, Context, Entity, EntityId, EventEmitter, Global, SharedString,
    Subscription, Task,
};
use gpui_component::input::InputContent;

pub use self::{chat::Question, history::ChatList, models::ModelList};
use super::profiles::read_profiles;
use crate::{
    app::core_events,
    shell::{ShellContext, SpaceAccess, SpaceEvent},
};

#[derive(Clone, Debug)]
pub enum AssistantEvent {
    Unsent {
        asker: EntityId,
        draft: InputContent,
        error: Option<SharedString>,
    },
    Opened,
    Handed,
}

#[derive(Clone, Debug)]
pub struct PickedText {
    pub passage: SelectedPassage,
    pub source: super::selection::PassageSource,
}

#[derive(Clone, Debug)]
pub enum Handout {
    Files(Vec<SharedString>),
    Prompt(SharedString),
    Selection(PickedText),
}

struct Preparing {
    asker: EntityId,
    draft: InputContent,
    _task: Task<()>,
}

pub struct Assistant {
    access: SpaceAccess,
    pub(super) conversation: Conversation,
    preparing: Option<Preparing>,
    _clock: Option<Task<()>>,
    _listing: Option<Task<()>>,
    active: Option<AiProfile>,
    profile_error: Option<SharedString>,
    models: ModelList,
    history: ChatList,
    index: AiContextIndexResponse,
    index_error: Option<SharedString>,
    is_index_stale: bool,
    handouts: Vec<Handout>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<AssistantEvent> for Assistant {}

#[derive(Default)]
struct Assistants(HashMap<EntityId, Entity<Assistant>>);

impl Global for Assistants {}

pub(super) fn now_ms() -> u64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed.map_or(0, |elapsed| elapsed.as_millis() as u64)
}

pub fn assistant(context: &ShellContext, cx: &mut App) -> Entity<Assistant> {
    let key = context.navigation.entity_id();
    if let Some(known) = cx.default_global::<Assistants>().0.get(&key) {
        return known.clone();
    }
    let assistant = cx.new(|cx| Assistant::new(context, cx));
    cx.global_mut::<Assistants>()
        .0
        .insert(key, assistant.clone());
    cx.observe_release(&context.navigation, move |_, cx| {
        let closed = cx.global_mut::<Assistants>().0.remove(&key);
        if let Some(assistant) = closed {
            assistant.update(cx, |assistant, cx| assistant.stop(cx));
        }
    })
    .detach();
    assistant
}

impl Assistant {
    fn new(context: &ShellContext, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.subscribe(&core_events(cx), |assistant, _, envelope, cx| {
                assistant.follow(&envelope.event, cx);
            }),
            cx.subscribe(&context.changes, |assistant, _, _: &SpaceEvent, _| {
                assistant.is_index_stale = true
            }),
        ];
        let mut assistant = Self {
            access: context.access(),
            conversation: Conversation::default(),
            preparing: None,
            _clock: None,
            _listing: None,
            active: None,
            profile_error: None,
            models: ModelList::Unread,
            history: ChatList::default(),
            index: AiContextIndexResponse {
                folders: Vec::new(),
                files: Vec::new(),
            },
            index_error: None,
            is_index_stale: true,
            handouts: Vec::new(),
            _subscriptions: subscriptions,
        };
        assistant.read_profiles(cx);
        assistant
    }

    fn follow(&mut self, event: &CoreEvent, cx: &mut Context<Self>) {
        match event {
            CoreEvent::AiProfilesUpdated => self.read_profiles(cx),
            CoreEvent::AiDone(_) if self.history.chats.is_some() => self.read_history(cx),
            _ => {}
        }
        if self.conversation.apply(event, now_ms()) {
            cx.notify();
        }
    }

    fn read_profiles(&mut self, cx: &mut Context<Self>) {
        let read = self.access.run(cx, read_profiles);
        self.finish(read, cx, |assistant, profiles, _| match profiles {
            Ok(profiles) => {
                let id = |profile: &Option<AiProfile>| profile.as_ref().map(|one| one.id.clone());
                if id(&assistant.active) != id(&profiles.active) {
                    assistant.models = ModelList::Unread;
                }
                assistant.active = profiles.active;
                assistant.profile_error = None;
            }
            Err(error) => assistant.profile_error = Some(error.into()),
        });
    }

    pub fn refresh_index(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.is_index_stale) {
            return;
        }
        let read = self.access.run(cx, ai_context_index);
        self.finish(read, cx, |assistant, index, _| match index {
            Ok(index) => {
                assistant.index = index;
                assistant.index_error = None;
            }
            Err(error) => {
                assistant.index_error = Some(error.into());
                assistant.is_index_stale = true;
            }
        });
    }

    fn finish<T: 'static>(
        &self,
        work: Task<T>,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        cx.spawn(async move |assistant, cx| {
            let result = work.await;
            let shown = assistant.update(cx, |assistant, cx| {
                done(assistant, result, cx);
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the space closed before the assistant was ready");
            }
        })
        .detach();
    }

    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    pub fn is_awaiting_reply(&self) -> bool {
        self.preparing.is_some() || self.conversation.is_awaiting_reply()
    }

    pub fn activity(&self) -> Option<Activity> {
        self.conversation.activity(now_ms())
    }

    pub fn active_profile(&self) -> Option<&AiProfile> {
        self.active.as_ref()
    }

    pub fn profile_error(&self) -> Option<&SharedString> {
        self.profile_error.as_ref()
    }

    pub fn index(&self) -> &AiContextIndexResponse {
        &self.index
    }

    pub fn index_error(&self) -> Option<&SharedString> {
        self.index_error.as_ref()
    }

    pub fn hand(&mut self, handout: Handout, cx: &mut Context<Self>) {
        self.handouts.push(handout);
        cx.emit(AssistantEvent::Handed);
    }

    pub fn take_handouts(&mut self) -> Vec<Handout> {
        std::mem::take(&mut self.handouts)
    }
}

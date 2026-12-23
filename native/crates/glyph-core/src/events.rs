use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll};

use futures_channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};
use futures_util::Stream;

use crate::ai_rig::types::{AiChunkEvent, AiDoneEvent, AiErrorEvent, AiToolEvent};
use crate::deeplink::{DeeplinkErrorPayload, DeeplinkEvent};
use crate::git_sync::types::GitSyncStatus;
use crate::index::IndexProgress;
use crate::note_mutation::SpaceChange;
use crate::settings::SettingsChange;
use crate::updater::AvailableUpdate;

#[derive(Clone, Debug)]
pub enum CoreEvent {
    SpaceChanged(SpaceChange),
    SpaceSession {
        window: String,
        root: Option<String>,
    },
    SpaceRegistryUpdated,
    IndexProgress(IndexProgress),
    GitSyncStatus(GitSyncStatus),
    SettingsUpdated(SettingsChange),
    AiChunk(AiChunkEvent),
    AiTool(AiToolEvent),
    AiDone(AiDoneEvent),
    AiError(AiErrorEvent),
    AiProfilesUpdated,
    StatusColorsChanged {
        space: String,
        colors: BTreeMap<String, String>,
    },
    OpenCollection {
        id: String,
    },
    DeeplinkAction(DeeplinkEvent),
    DeeplinkError(DeeplinkErrorPayload),
    UpdateReady(AvailableUpdate),
}

macro_rules! event_from {
    ($($payload:ty => $variant:ident),+ $(,)?) => {
        $(impl From<$payload> for CoreEvent {
            fn from(payload: $payload) -> Self {
                Self::$variant(payload)
            }
        })+
    };
}

event_from! {
    SpaceChange => SpaceChanged,
    IndexProgress => IndexProgress,
    GitSyncStatus => GitSyncStatus,
    SettingsChange => SettingsUpdated,
    AiChunkEvent => AiChunk,
    AiToolEvent => AiTool,
    AiDoneEvent => AiDone,
    AiErrorEvent => AiError,
    DeeplinkEvent => DeeplinkAction,
    DeeplinkErrorPayload => DeeplinkError,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventTarget {
    All,
    Window(String),
}

impl EventTarget {
    pub fn reaches(&self, window: &str) -> bool {
        match self {
            Self::All => true,
            Self::Window(target) => target == window,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CoreEventEnvelope {
    pub target: EventTarget,
    pub event: CoreEvent,
}

pub struct EventReceiver(UnboundedReceiver<CoreEventEnvelope>);

impl EventReceiver {
    pub fn try_next(&mut self) -> Option<CoreEventEnvelope> {
        self.0.try_recv().ok()
    }
}

impl Stream for EventReceiver {
    type Item = CoreEventEnvelope;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.0).poll_next(cx)
    }
}

#[derive(Default)]
pub(crate) struct EventHub {
    subscribers: Mutex<Vec<UnboundedSender<CoreEventEnvelope>>>,
}

impl EventHub {
    pub(crate) fn subscribe(&self) -> EventReceiver {
        let (sender, receiver) = unbounded();
        self.subscribers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(sender);
        EventReceiver(receiver)
    }

    pub(crate) fn send(&self, target: EventTarget, event: CoreEvent) {
        let envelope = CoreEventEnvelope { target, event };
        self.subscribers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|subscriber| subscriber.unbounded_send(envelope.clone()).is_ok());
    }
}

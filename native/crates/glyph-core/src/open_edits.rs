use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use futures_channel::{mpsc, oneshot};

const LONGEST_SAVE: Duration = Duration::from_secs(20);

pub type SaveReply = oneshot::Sender<Result<(), String>>;

#[derive(Default)]
pub struct OpenEdits(Mutex<Option<mpsc::UnboundedSender<SaveReply>>>);

impl OpenEdits {
    pub(crate) fn requests(&self) -> mpsc::UnboundedReceiver<SaveReply> {
        let (sender, requests) = mpsc::unbounded();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
        requests
    }

    fn ask(&self) -> Option<oneshot::Receiver<Result<(), String>>> {
        let sender = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (reply, answer) = oneshot::channel();
        sender.as_ref()?.unbounded_send(reply).ok()?;
        Some(answer)
    }

    pub(crate) async fn save(&self) -> Result<(), String> {
        let Some(answer) = self.ask() else {
            return Ok(());
        };
        match tokio::time::timeout(LONGEST_SAVE, answer).await {
            Ok(Ok(saved)) => saved,
            Ok(Err(_)) => Err("the open notes could not be saved".to_string()),
            Err(_) => Err("the open notes are still being saved".to_string()),
        }
    }
}

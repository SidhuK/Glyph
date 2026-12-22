use std::{cell::RefCell, collections::HashMap, rc::Rc};

use futures::future::join_all;
use gpui::{App, AppContext as _, Global, Task, Window, WindowId};

type Save = Rc<dyn Fn(&mut App) -> Task<Result<(), String>>>;

#[derive(Default)]
struct SaveList {
    next: usize,
    saves: Vec<(usize, Save)>,
}

#[derive(Clone, Default)]
pub struct Saves(Rc<RefCell<SaveList>>);

#[must_use = "dropping the registration removes the save"]
pub struct SaveRegistration {
    list: Saves,
    id: usize,
}

impl Drop for SaveRegistration {
    fn drop(&mut self) {
        let mut list = self.list.0.borrow_mut();
        list.saves.retain(|(id, _)| *id != self.id);
    }
}

impl Saves {
    pub fn register(
        &self,
        save: impl Fn(&mut App) -> Task<Result<(), String>> + 'static,
    ) -> SaveRegistration {
        let mut list = self.0.borrow_mut();
        let id = list.next;
        list.next += 1;
        list.saves.push((id, Rc::new(save)));
        SaveRegistration {
            list: self.clone(),
            id,
        }
    }

    pub fn flush(&self, cx: &mut App) -> Task<Result<(), String>> {
        let saves: Vec<Save> = self
            .0
            .borrow()
            .saves
            .iter()
            .map(|(_, save)| save.clone())
            .collect();
        if saves.is_empty() {
            return Task::ready(Ok(()));
        }
        let running: Vec<_> = saves.iter().map(|save| save(cx)).collect();
        cx.background_spawn(async move { join_all(running).await.into_iter().collect() })
    }
}

#[derive(Default)]
struct WindowSaves(HashMap<WindowId, Saves>);

impl Global for WindowSaves {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(WindowSaves::default());
    cx.on_window_closed(|cx, id| {
        cx.global_mut::<WindowSaves>().0.remove(&id);
    })
    .detach();
}

pub fn saves_in(window: &Window, cx: &mut App) -> Saves {
    let saves = &mut cx.global_mut::<WindowSaves>().0;
    saves
        .entry(window.window_handle().window_id())
        .or_default()
        .clone()
}

pub(super) fn flush_window(window: WindowId, cx: &mut App) -> Task<Result<(), String>> {
    match cx.global::<WindowSaves>().0.get(&window).cloned() {
        Some(saves) => saves.flush(cx),
        None => Task::ready(Ok(())),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[gpui::test]
    async fn every_save_runs_and_one_failure_is_reported(cx: &mut gpui::TestAppContext) {
        let saves = Saves::default();
        let runs = Rc::new(Cell::new(0));
        let register = |result: Result<(), String>| {
            let runs = runs.clone();
            saves.register(move |_| {
                runs.set(runs.get() + 1);
                Task::ready(result.clone())
            })
        };
        let _saved = register(Ok(()));
        let failing = register(Err("disk full".into()));
        let flushed = cx.update(|cx| saves.flush(cx)).await;
        assert_eq!(flushed, Err("disk full".into()));
        assert_eq!(runs.get(), 2);
        drop(failing);
        assert_eq!(cx.update(|cx| saves.flush(cx)).await, Ok(()));
        assert_eq!(runs.get(), 3);
    }
}

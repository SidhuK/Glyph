use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc};

use futures::future::join_all;
use gpui::{AnyWindowHandle, App, AppContext as _, Global, SharedString, Task, Window, WindowId};

type Save = Rc<dyn Fn(&mut App) -> Task<Result<(), String>>>;
type Rescue = Rc<dyn Fn(&App) -> Option<Unsaved>>;
type Content = Task<Result<Vec<u8>, String>>;
type Act = Rc<dyn Fn(&mut App)>;

#[derive(Clone)]
pub struct Unsaved {
    pub path: PathBuf,
    pub reason: Option<SharedString>,
    pub content: Rc<dyn Fn(&mut App) -> Content>,
    pub discard: Act,
}

struct Registered {
    id: usize,
    finish_typing: Option<Act>,
    save: Save,
    rescue: Rescue,
}

#[derive(Default)]
struct SaveList {
    next: usize,
    is_asking: bool,
    saves: Vec<Registered>,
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
        list.saves.retain(|save| save.id != self.id);
    }
}

pub struct Asking(Saves);

impl Drop for Asking {
    fn drop(&mut self) {
        self.0.0.borrow_mut().is_asking = false;
    }
}

impl Saves {
    pub fn ask(&self) -> Option<Asking> {
        let was_asking = std::mem::replace(&mut self.0.borrow_mut().is_asking, true);
        (!was_asking).then(|| Asking(self.clone()))
    }

    pub fn register(
        &self,
        save: impl Fn(&mut App) -> Task<Result<(), String>> + 'static,
    ) -> SaveRegistration {
        self.register_file(save, |_| None)
    }

    pub fn register_file(
        &self,
        save: impl Fn(&mut App) -> Task<Result<(), String>> + 'static,
        rescue: impl Fn(&App) -> Option<Unsaved> + 'static,
    ) -> SaveRegistration {
        let mut list = self.0.borrow_mut();
        let id = list.next;
        list.next += 1;
        list.saves.push(Registered {
            id,
            finish_typing: None,
            save: Rc::new(save),
            rescue: Rc::new(rescue),
        });
        SaveRegistration {
            list: self.clone(),
            id,
        }
    }

    pub fn register_typing(&self, finish: impl Fn(&mut App) + 'static) -> SaveRegistration {
        let registration = self.register(|_| Task::ready(Ok(())));
        let mut list = self.0.borrow_mut();
        if let Some(last) = list.saves.last_mut() {
            last.finish_typing = Some(Rc::new(finish));
        }
        registration
    }

    pub fn finish_typing(&self, cx: &mut App) {
        let saves = self.0.borrow();
        let typing = saves
            .saves
            .iter()
            .filter_map(|save| save.finish_typing.clone());
        let typing: Vec<_> = typing.collect();
        drop(saves);
        typing.iter().for_each(|finish| finish(cx));
    }

    pub fn unsaved(&self, cx: &App) -> Vec<Unsaved> {
        let saves = &self.0.borrow().saves;
        saves.iter().filter_map(|save| (save.rescue)(cx)).collect()
    }

    pub fn flush(&self, cx: &mut App) -> Task<Result<(), String>> {
        let saves: Vec<Save> = self
            .0
            .borrow()
            .saves
            .iter()
            .map(|registered| registered.save.clone())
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

pub(super) fn all_saves(cx: &App) -> Vec<(AnyWindowHandle, Saves)> {
    let saves = &cx.global::<WindowSaves>().0;
    let windows = cx.windows().into_iter();
    windows
        .filter_map(|window| Some((window, saves.get(&window.window_id())?.clone())))
        .collect()
}

pub(super) fn flush_all(cx: &mut App) -> Task<Result<(), String>> {
    let saves = all_saves(cx).into_iter();
    let running: Vec<_> = saves.map(|(_, saves)| saves.flush(cx)).collect();
    cx.background_spawn(async move { join_all(running).await.into_iter().collect() })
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

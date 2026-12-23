use std::{rc::Rc, sync::Arc};

use glyph_core::{
    home::{HomeActivity, HomeView},
    rel_path::basename,
};
use gpui::{AppContext as _, Context, point, px};

use super::{
    flight::Doors,
    layout::{Layout, column_width},
    page::HomePage,
    scene::{ActivityRead, Cards, Dated, Listed, NewestNotes, Request, Scene},
    year::YearFolder,
};
use crate::notes::{ListedFiles, NoteItems};

impl HomePage {
    pub(super) fn follow_newest(&mut self, cx: &mut Context<Self>) {
        let newest = self.newest.read(cx);
        let Some(items) = newest.items().cloned() else {
            cx.notify();
            return;
        };
        let is_known = |known: &Rc<NoteItems>| Rc::ptr_eq(known, &items);
        if self.newest_items.as_ref().is_some_and(is_known) {
            cx.notify();
            return;
        }
        self.newest_notes = NewestNotes {
            notes: items.notes.clone(),
            files: items.files.items.clone(),
        };
        self.newest_items = Some(items);
        self.dated = Dated::default();
        self.revision += 1;
        self.refresh(cx);
    }

    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        let (Some(wanted), Some(_)) = (self.wanted.clone(), &self.newest_items) else {
            return;
        };
        if self.reading.is_some() {
            self.is_stale = true;
            return;
        }
        self.is_stale = false;
        let revision = self.revision;
        let read = ActivityRead {
            request: wanted.request.clone(),
            glance: wanted.glance,
            setup: wanted.setup,
            newest: self.newest_notes.clone(),
            dated: self.dated.clone(),
        };
        let read = self
            .context
            .run(cx, move |core, window| read.run(core, window));
        self.reading = Some(cx.spawn(async move |page, cx| {
            let read = read.await;
            let shown = page.update(cx, |page, cx| {
                page.reading = None;
                match read {
                    Ok((dated, activity)) => {
                        if page.revision == revision {
                            page.dated = dated;
                        }
                        page.error = None;
                        page.list_cards(wanted.request, Arc::new(activity), cx);
                    }
                    Err(error) => {
                        tracing::error!(%error, "the home page could not be read");
                        page.error = Some(error.into());
                    }
                }
                if page.is_stale {
                    page.refresh(cx);
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the home page closed before it was read");
            }
        }));
    }

    pub(super) fn list_cards(
        &mut self,
        request: Request,
        activity: Arc<HomeActivity>,
        cx: &mut Context<Self>,
    ) {
        let mut query = self.note_query(request.scope.clone(), ListedFiles::None);
        query.notes.paths = activity.span_paths.as_ref().map(|paths| {
            let mut paths: Vec<String> = paths.iter().cloned().collect();
            paths.sort_unstable();
            paths
        });
        self.activity = Some((request, activity));
        self.arranged = None;
        self.listed
            .update(cx, |listed, cx| listed.show(query.clone(), cx));
        self.arrange(cx);
    }

    pub(super) fn arrange(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some((request, activity)) = self.activity.clone() else {
            return;
        };
        let Some(items) = self.listed.read(cx).items().cloned() else {
            return;
        };
        let has_paths = items.query.notes.paths.is_some();
        if items.query.notes.scope != request.scope || has_paths != request.span.is_some() {
            return;
        }
        if self
            .arranged
            .as_ref()
            .is_some_and(|(known, listed)| *known == request && Rc::ptr_eq(listed, &items))
        {
            return;
        }
        self.arranged = Some((request.clone(), items.clone()));
        let view = HomeView::of(&request.scope);
        let newest = self.newest_notes.clone();
        let templates = self.setup.templates_folder.clone();
        let listed = Listed {
            notes: items.notes.clone(),
            has_more: items.has_more(),
        };
        let arranged = cx.background_spawn({
            let (view, activity) = (view.clone(), activity.clone());
            async move { Cards::arrange(&view, &activity, &newest, listed, templates.as_deref()) }
        });
        self.arranging = Some(cx.spawn(async move |page, cx| {
            let cards = arranged.await;
            let scene = Scene {
                request,
                view,
                activity,
                cards: Arc::new(cards),
            };
            if let Err(error) = page.update(cx, |page, cx| page.set_scene(scene, cx)) {
                tracing::debug!(%error, "the home page closed before its cards were placed");
            }
        }));
    }

    pub(super) fn set_scene(&mut self, scene: Scene, cx: &mut Context<Self>) {
        let layout = Layout::of(
            &scene,
            self.card_look(cx),
            column_width(self.size.width.into()),
        );
        let previous = self.scene.take().map(|scene| (scene, self.layout.clone()));
        if let Some((previous, before)) = previous {
            let is_new_view = previous.request != scene.request;
            if is_new_view {
                self.is_flying = true;
                self.doors = Doors::between(
                    previous.view.place.as_deref(),
                    scene.view.place.as_deref(),
                    |folder| before.mouth(&previous, folder),
                    |folder| layout.mouth(&scene, folder),
                );
                self.scroll.set_offset(point(px(0.), px(0.)));
            }
            if !cx.reduce_motion() {
                self.leave_behind(&previous, &before, &scene, is_new_view);
            }
        }
        self.show_year(&scene, cx);
        self.layout = Rc::new(layout);
        let scene = Rc::new(scene);
        self.remember_scene(scene.clone(), cx);
        self.scene = Some(scene);
        cx.notify();
    }

    pub(super) fn show_year(&self, scene: &Scene, cx: &mut Context<Self>) {
        let activity = scene.activity.clone();
        let folder = match &activity.focus {
            Some(focus) => Some(YearFolder {
                name: basename(focus).to_owned().into(),
                color: self.folder_color(focus),
            }),
            None => scene.request.scope.name().map(|name| YearFolder {
                name: name.into(),
                color: None,
            }),
        };
        self.tray.update(cx, |tray, cx| {
            tray.show(activity, folder, scene.request.span, cx);
        });
    }
}

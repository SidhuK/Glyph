use std::time::Instant;

use gpui::{Context, IntoElement, Role, Window, div, prelude::*};

use super::{
    dates::HomeDates,
    flight::{Pose, Timing},
    ghosts::{Leaving, folder_away},
    layout::Layout,
    page::HomePage,
    scene::Scene,
};
use crate::{t, ui::Named as _};

const FADED: f32 = 0.32;
const FADE: f32 = 0.18;

impl HomePage {
    fn lift_of(&mut self, folder: &str, now: Instant, cx: &Context<Self>) -> f32 {
        if cx.reduce_motion() {
            self.lifts.clear();
        }
        let is_lifted = self.glance.as_deref() == Some(folder);
        let target = Pose::at(f32::from(u8::from(is_lifted)), 0.);
        self.lifts.settle(folder, target, 0., now).x
    }

    pub(super) fn render_shelf(
        &mut self,
        scene: &Scene,
        layout: &Layout,
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let dates = HomeDates::new(cx);
        let scale = layout.shelf.scale;
        let folders = &scene.activity.folders;
        let mut shown = Vec::with_capacity(folders.len());
        for (folder, spot) in folders.iter().zip(&layout.shelf.spots) {
            let path = folder.path.as_str();
            let count = scene.activity.folder_counts.get(path).copied();
            let count = count.unwrap_or(0);
            let place = Pose {
                opacity: if count == 0 { FADED } else { 1. },
                ..Pose::at(spot.x, layout.shelf_top + spot.y)
            };
            if self.is_flying && !self.folder_moves.knows(path) && !cx.reduce_motion() {
                let from = folder_away(place, self.doors.entry, scale);
                let timing = Timing {
                    fade: FADE,
                    ..Timing::default()
                };
                self.folder_moves.enter(path, from, place, timing, now);
            }
            let pose = self.folder_moves.settle(path, place, FADE, now);
            let lift = self.lift_of(path, now, cx);
            let sheets = self.sheets(folder, &scene.cards.sheets, dates, window, cx);
            let (opened, hovered, selector) = (path.to_owned(), path.to_owned(), path.to_owned());
            let focus = self
                .folder_focus
                .entry(path.to_owned())
                .or_insert_with(|| cx.focus_handle().tab_stop(true))
                .clone();
            let button = self
                .render_folder(folder, &sheets, count, (scale, lift, pose), window, cx)
                .debug_selector(move || format!("home-folder:{selector}"))
                .cursor_pointer()
                .named(
                    Role::Button,
                    t!(
                        "home.folderLabel",
                        count = count,
                        name = folder.name.clone()
                    ),
                )
                .track_focus(&focus)
                .on_hover(cx.listener(move |page, is_over: &bool, _, cx| {
                    page.hover_folder(&hovered, *is_over, cx);
                }))
                .on_click(cx.listener(move |page, _, window, cx| {
                    page.show_place(Some(&opened), window, cx);
                }));
            shown.push(button.into_any_element());
        }
        let paths = || folders.iter().map(|folder| folder.path.as_str());
        self.folder_moves.keep(paths());
        self.lifts.keep(paths());
        self.folder_focus
            .retain(|path, _| paths().any(|known| known == path));
        shown
    }

    pub(super) fn render_leaving_folders(
        &mut self,
        now: Instant,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let dates = HomeDates::new(cx);
        let ghosts = std::mem::take(&mut self.ghosts);
        let folders: Vec<_> = ghosts
            .iter()
            .filter_map(|ghost| match &ghost.what {
                Leaving::Folder {
                    folder,
                    cards,
                    count,
                    scale,
                } => {
                    let sheets = self.sheets(folder, &cards.sheets, dates, window, cx);
                    let look = (*scale, 0., ghost.motion.pose(now));
                    Some(self.render_folder(folder, &sheets, *count, look, window, cx))
                }
                Leaving::Card { .. } => None,
            })
            .collect();
        self.ghosts = ghosts;
        div().id("leaving-folders").children(folders)
    }
}

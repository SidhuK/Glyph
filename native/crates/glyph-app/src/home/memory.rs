use std::{path::PathBuf, rc::Rc};

use gpui::{App, Context, Global, Subscription};

use super::{folder_art::FolderArt, page::HomePage, scene::Scene};

#[derive(Default)]
struct Memory {
    last: Option<(PathBuf, Rc<Scene>)>,
    art: FolderArt,
}

impl Global for Memory {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(Memory::default());
}

pub(super) fn take_art(cx: &mut App) -> FolderArt {
    std::mem::take(&mut cx.global_mut::<Memory>().art)
}

pub(super) fn keep_art(cx: &mut Context<HomePage>) -> Subscription {
    cx.on_release(|page, cx| {
        cx.global_mut::<Memory>().art = std::mem::take(&mut page.art);
    })
}

impl HomePage {
    pub(super) fn remember_scene(&self, scene: Rc<Scene>, cx: &mut App) {
        cx.global_mut::<Memory>().last = Some((self.context.absolute(""), scene));
    }

    pub(super) fn recall_scene(&mut self, cx: &mut Context<Self>) {
        if self.scene.is_some() {
            return;
        }
        let Some((space, scene)) = cx.global::<Memory>().last.clone() else {
            return;
        };
        let wanted = self.wanted.as_ref().map(|wanted| &wanted.request);
        if space == self.context.absolute("") && wanted == Some(&scene.request) {
            self.show_year(&scene, cx);
            self.scene = Some(scene);
        }
    }
}

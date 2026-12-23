use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, Pixels, SharedString, Subscription, Window,
    canvas, div, prelude::*, px, relative,
};

use super::NoteEditor;
use crate::{
    editor::{
        EditorMode,
        properties::{PropertiesEvent, PropertiesPanel},
        raw::Page,
    },
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::report_error,
};

const BANNER_TOP: Pixels = px(12.);
const BELOW: Pixels = px(6.);

pub(super) struct FrontPanel {
    panel: Entity<PropertiesPanel>,
    height: Pixels,
    _events: Subscription,
}

impl NoteEditor {
    fn wants_front_matter(&self, cx: &App) -> bool {
        self.mode == EditorMode::Edit
            && self.settings.front_matter_in_editor
            && !self.options.read_only
            && self.options.surface.has_front_matter()
            && !self.session.read(cx).front_matter().is_empty()
    }

    pub(super) fn show_front_matter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.front.take();
        if !self.wants_front_matter(cx) {
            if held.is_some() {
                self.apply_look(window, cx);
            }
            return;
        }
        let block = self.session.read(cx).front_matter().block.clone();
        let front = match held {
            Some(front) => {
                front
                    .panel
                    .update(cx, |panel, cx| panel.set_block(&block, cx));
                front
            }
            None => {
                let space = self.space(cx);
                let session = &self.session;
                let panel = cx
                    .new(|cx| PropertiesPanel::new(space, &block, cx).follow(session, window, cx));
                FrontPanel {
                    _events: cx.subscribe_in(&panel, window, Self::properties_event),
                    panel,
                    height: px(0.),
                }
            }
        };
        self.front = Some(front);
    }

    pub fn set_front_matter(
        &mut self,
        block: String,
        cx: &mut Context<Self>,
    ) -> Result<(), SharedString> {
        let session = self.session.clone();
        let Some(view) = self.view.clone().filter(|_| self.mode.is_raw()) else {
            return session.update(cx, |session, cx| session.set_front_matter(block, cx));
        };
        let held = session.read(cx).front_block()?;
        if held == block {
            return Ok(());
        }
        session.read(cx).can_hold_front_matter()?;
        let held = held.lines().count();
        view.update(cx, |view, cx| {
            let scroll = view.scroll_offset();
            let page = Page::of(view.state(), view.projection());
            let edit = page.replace_top(held, &block);
            if let Some(spec) = edit.spec(view.state(), &page) {
                view.dispatch([spec], cx);
            }
            view.set_scroll_offset(scroll, cx);
        });
        let doc = view.read(cx).committed_document().clone();
        session.update(cx, |session, cx| session.edited(doc, cx));
        Ok(())
    }

    fn properties_event(
        &mut self,
        _: &Entity<PropertiesPanel>,
        event: &PropertiesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PropertiesEvent::Changed(block) => {
                if let Err(error) = self.set_front_matter(block.clone(), cx) {
                    report_error(t!("editor:properties.failed"), &error, window, cx);
                }
            }
            PropertiesEvent::Settled => self.session.update(cx, |session, cx| session.save(cx)),
            PropertiesEvent::OpenLink(target) => self.open_wiki_link(target.clone(), window, cx),
        }
    }

    pub(super) fn front_room(&self) -> Pixels {
        match &self.front {
            Some(front) if front.height > px(0.) => front.height + BELOW,
            _ => px(0.),
        }
    }

    pub(super) fn front_panel(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let front = self.front.as_ref()?;
        let view = self.view.as_ref()?.read(cx);
        let size = window.viewport_size();
        let top = self.find_room() + self.options.surface.panel_top(size.height);
        let top = top - view.scroll_offset();
        let theme = cx.theme().clone();
        let metrics = self.metrics(&theme, window);
        let note = cx.entity().downgrade();
        let measure = canvas(
            move |bounds, window, _| {
                window.on_next_frame(move |window, cx| {
                    note.update(cx, |note, cx| {
                        note.front_measured(bounds.size.height, window, cx)
                    })
                    .ok();
                });
            },
            |_, (), _, _| {},
        );
        let width = metrics.column.map(|column| column + metrics.gutter * 2.);
        let side = (size.width * 0.014).max(px(8.)).min(px(14.));
        let card = div()
            .relative()
            .w_full()
            .when_some(width, gpui::Styled::max_w)
            .px(side)
            .py(px(5.))
            .rounded(theme.radius.md)
            .bg(fade(theme.colors.bg_secondary, 54.))
            .text_size(theme.scale.text.sm)
            .line_height(relative(1.42))
            .block_mouse_except_scroll()
            .child(measure.absolute().size_full().top_0().left_0())
            .child(front.panel.clone());
        Some(
            div()
                .absolute()
                .top(top)
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .when(width.is_none(), |row| row.px(px(12.)))
                .child(card)
                .into_any_element(),
        )
    }

    pub(super) fn rollover_button(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let theme = cx.theme().clone();
        let metrics = self.metrics(&theme, window);
        let banner = self.rollover_banner(cx)?;
        let row = div()
            .flex()
            .justify_end()
            .w_full()
            .when_some(metrics.column, gpui::Styled::max_w)
            .child(banner);
        Some(
            div()
                .absolute()
                .top(BANNER_TOP)
                .left_0()
                .right_0()
                .px(metrics.gutter)
                .flex()
                .justify_center()
                .child(row)
                .into_any_element(),
        )
    }

    fn front_measured(&mut self, height: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(front) = &mut self.front
            && front.height != height
        {
            front.height = height;
            self.apply_look(window, cx);
            cx.notify();
        }
    }
}

use std::{cell::Cell, rc::Rc};

use futures::channel::mpsc::unbounded;
use glyph_core::rel_path::is_markdown_path;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, DragMoveEvent, Entity, FocusHandle,
    Focusable, IntoElement, Pixels, Render, SharedString, Subscription, Window, canvas, deferred,
    div, prelude::*, px,
};

use super::{
    document::{Canvas, CanvasEvent, CanvasState},
    export::save_export,
    surface::open_surface,
};
use crate::{
    canvas::unavailable::Unavailable,
    commands::EDITABLE_CONTEXTS,
    shell::ShellContext,
    sidebar::DraggedEntry,
    t,
    theme::{ActiveTheme as _, Theme},
    ui::landed,
};

enum Content {
    Missing(Entity<Unavailable>),
    Open(Entity<Canvas>),
}

pub struct CanvasFile {
    context: ShellContext,
    content: Content,
    focus: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    takes_note: bool,
    _subscriptions: Vec<Subscription>,
}

impl CanvasFile {
    pub fn new(
        context: ShellContext,
        path: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (events, heard) = unbounded();
        let mut subscriptions = Vec::new();
        let (content, focus) = match open_surface(events, window, cx) {
            Err(message) => {
                let missing = cx.new(|cx| Unavailable::new(message, cx));
                let focus = missing.focus_handle(cx);
                (Content::Missing(missing), focus)
            }
            Ok(surface) => {
                let focus = surface.focus_handle(cx);
                let open = cx.new(|cx| Canvas::new(context.clone(), path, surface, heard, cx));
                subscriptions = vec![
                    cx.observe(&open, |_, _, cx| cx.notify()),
                    cx.subscribe_in(&open, window, Self::follow),
                    cx.on_focus_in(&focus, window, |file, _, cx| file.set_active(true, cx)),
                    cx.on_focus_out(&focus, window, |file, _, _, cx| file.set_active(false, cx)),
                    cx.on_release(|file, cx| file.save_last_edits(cx)),
                ];
                (Content::Open(open), focus)
            }
        };
        Self {
            context,
            content,
            focus,
            bounds: Rc::default(),
            takes_note: false,
            _subscriptions: subscriptions,
        }
    }

    fn follow(
        &mut self,
        canvas: &Entity<Canvas>,
        event: &CanvasEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            CanvasEvent::OpenNote(path) => self.context.open_in_new_tab(path.clone(), cx),
            CanvasEvent::Export { name, data } => {
                let path = canvas.read(cx).path.clone();
                save_export(&self.context, &path, name, data.clone(), window, cx);
            }
        }
    }

    fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if let Content::Open(canvas) = &self.content {
            canvas.update(cx, |canvas, _| canvas.set_active(active));
        }
        if active && let Some(pane) = &self.context.pane {
            self.context
                .navigation
                .update(cx, |navigation, cx| navigation.focus_pane(pane, cx));
        }
    }

    fn save_last_edits(&mut self, cx: &mut App) {
        let Content::Open(canvas) = &self.content else {
            return;
        };
        let canvas = canvas.clone();
        let saved = canvas.update(cx, |canvas, cx| canvas.flush(cx));
        cx.spawn(async move |cx| {
            let Err(error) = saved.await else {
                return drop(canvas);
            };
            tracing::error!(%error, "the last canvas edits could not be saved");
            let copied = canvas.update(cx, |canvas, cx| canvas.copy_refused(cx));
            if let Some(copied) = copied
                && let Err(error) = copied.await
            {
                tracing::error!(%error, "the last canvas edits are lost");
            }
        })
        .detach();
    }

    fn aim(&mut self, event: &DragMoveEvent<DraggedEntry>, cx: &mut Context<Self>) {
        let entry = event.drag(cx);
        let takes_note = !entry.is_dir
            && is_markdown_path(&entry.path)
            && event.bounds.contains(&event.event.position);
        if self.takes_note != takes_note {
            self.takes_note = takes_note;
            cx.notify();
        }
    }

    fn catch_note(&self, cx: &Context<Self>) -> AnyElement {
        let catcher = div()
            .id("canvas-drop")
            .absolute()
            .inset_0()
            .on_drop(cx.listener(|file, entry: &DraggedEntry, window, cx| {
                landed(cx);
                file.takes_note = false;
                let place = window.mouse_position() - file.bounds.get().origin;
                if let Content::Open(canvas) = &file.content {
                    canvas.read(cx).drop_note(&entry.path, place);
                }
                cx.notify();
            }));
        deferred(catcher).into_any_element()
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let canvas = match &self.content {
            Content::Missing(missing) => return missing.clone().into_any_element(),
            Content::Open(canvas) => canvas,
        };
        canvas.update(cx, |canvas, cx| canvas.follow_app(cx));
        let canvas = canvas.read(cx);
        let error = match &canvas.state {
            CanvasState::Failed(message) => Some(message.clone()),
            _ => canvas.saving.error().cloned(),
        };
        let is_drawable = canvas.is_drawable();
        let accent = theme.colors.text_accent;
        div()
            .size_full()
            .when(is_drawable, |body| body.child(canvas.surface.element()))
            .when(self.takes_note && is_drawable, |body| {
                body.child(
                    notice(t!("canvas.dropNote"), &theme)
                        .top(px(16.))
                        .text_color(accent),
                )
                .child(self.catch_note(cx))
            })
            .when_some(error, |body, error| {
                let color = theme.colors.text_error;
                body.child(notice(error, &theme).bottom(px(16.)).text_color(color))
            })
            .into_any_element()
    }

    fn is_typing(&self, cx: &App) -> bool {
        match &self.content {
            Content::Open(canvas) => canvas.read(cx).is_typing(),
            Content::Missing(_) => false,
        }
    }
}

fn notice(text: impl Into<SharedString>, theme: &Theme) -> gpui::Div {
    let text: SharedString = text.into();
    let card = div()
        .px(px(12.))
        .py(px(7.))
        .border_1()
        .border_color(theme.colors.border_default)
        .rounded(px(8.))
        .bg(theme.colors.bg_primary)
        .child(text);
    div()
        .debug_selector(|| "canvas-notice".into())
        .absolute()
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(card)
}

impl Focusable for CanvasFile {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CanvasFile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.body(cx);
        let bounds = self.bounds.clone();
        let is_drawn = match &self.content {
            Content::Open(canvas) => canvas.read(cx).is_drawable(),
            Content::Missing(_) => true,
        };
        div()
            .debug_selector(|| "canvas-file".into())
            .size_full()
            .relative()
            .bg(cx.theme().colors.bg_primary)
            .when(!is_drawn, |file| file.track_focus(&self.focus))
            .when(self.is_typing(cx), |file| {
                file.key_context(EDITABLE_CONTEXTS[1])
            })
            .on_drag_move(cx.listener(|file, event, _, cx| file.aim(event, cx)))
            .child(
                canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(body)
    }
}

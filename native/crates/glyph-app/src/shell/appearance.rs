use std::rc::Rc;

use glyph_core::api::{FileTreeAppearance, file_tree_appearance_set};
use gpui::{
    Anchor, AnyElement, App, Context, Entity, IntoElement, Pixels, Point, Render, SharedString,
    Subscription, Window, anchored, deferred, div, prelude::*, px,
};

use super::ShellContext;
use crate::{
    t,
    theme::TextColor,
    ui::{AppearancePicker, AppearancePickerEvent, FloatingSurface, report_error},
};

const WINDOW_MARGIN: f32 = 8.;

struct OpenPicker {
    picker: Entity<AppearancePicker>,
    position: Point<Pixels>,
    _changes: Subscription,
}

#[derive(Default)]
pub struct AppearanceHost {
    open: Option<OpenPicker>,
}

type OnPick = Rc<dyn Fn(&AppearancePickerEvent, &mut Window, &mut App)>;

impl AppearanceHost {
    fn show(
        &mut self,
        picker: Entity<AppearancePicker>,
        on_pick: OnPick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changes = cx.subscribe_in(&picker, window, move |host, picker, event, window, cx| {
            on_pick(event, window, cx);
            if picker.read(cx).is_done_after(event) {
                host.close(window, cx);
            }
        });
        self.open = Some(OpenPicker {
            picker,
            position: window.mouse_position(),
            _changes: changes,
        });
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.open.take() {
            open.picker
                .update(cx, |picker, cx| picker.restore_focus(window, cx));
            cx.notify();
        }
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
}

impl Render for AppearanceHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(open) = &self.open else {
            return div().into_any_element();
        };
        let surface = div()
            .id("appearance-popover")
            .child(FloatingSurface::new().child(open.picker.clone()))
            .occlude()
            .on_mouse_down_out(cx.listener(|host, _, window, cx| host.close(window, cx)))
            .on_key_down(cx.listener(|host, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    host.close(window, cx);
                }
            }));
        let element: AnyElement = deferred(
            anchored()
                .position(open.position)
                .anchor(Anchor::TopLeft)
                .snap_to_window_with_margin(px(WINDOW_MARGIN))
                .child(surface),
        )
        .with_priority(1)
        .into_any_element();
        element
    }
}

impl ShellContext {
    pub fn pick_icon(
        &self,
        picker: Entity<AppearancePicker>,
        window: &mut Window,
        cx: &mut App,
        on_pick: impl Fn(&Self, &AppearancePickerEvent, &mut Window, &mut App) + 'static,
    ) {
        let context = self.clone();
        let on_pick: OnPick =
            Rc::new(move |event, window, cx| on_pick(&context, event, window, cx));
        self.appearance.update(cx, |host, cx| {
            host.show(picker, on_pick, window, cx);
        });
    }

    pub fn pick_appearance(&self, path: &str, window: &mut Window, cx: &mut App) {
        let shown = self.files.read(cx).appearance(path).cloned();
        let shown = shown.unwrap_or_default();
        let color = shown.color.as_deref().and_then(TextColor::from_id);
        let icon = shown.icon.map(SharedString::from);
        let picker = cx.new(|cx| {
            AppearancePicker::new(icon, window, cx)
                .with_emoji()
                .with_colors(color)
        });
        let path = path.to_owned();
        self.pick_icon(picker, window, cx, move |context, event, window, cx| {
            let current = context.files.read(cx).appearance(&path).cloned();
            let mut next = current.unwrap_or_default();
            match event {
                AppearancePickerEvent::Icon(icon) => next.icon = Some(icon.to_string()),
                AppearancePickerEvent::Color(color) => {
                    next.color = color.map(|color| color.id().to_owned());
                }
                AppearancePickerEvent::Reset => next = FileTreeAppearance::default(),
            }
            context.set_appearance(path.clone(), next, window, cx);
        });
    }

    fn set_appearance(
        &self,
        path: String,
        next: FileTreeAppearance,
        window: &mut Window,
        cx: &mut App,
    ) {
        let previous = self.files.read(cx).appearance(&path).cloned();
        self.files.update(cx, |files, cx| {
            files.set_appearance(&path, next.clone().normalized(), cx);
        });
        let target = path.clone();
        let saved = self.run(cx, move |core, window| {
            file_tree_appearance_set(core, window, target, next.color, next.icon)
        });
        self.finish(saved, window, cx, move |context, saved, window, cx| {
            if let Err(error) = saved {
                context
                    .files
                    .update(cx, |files, cx| files.set_appearance(&path, previous, cx));
                report_error(t!("fileTree.appearance.updateFailed"), &error, window, cx);
            }
        });
    }
}

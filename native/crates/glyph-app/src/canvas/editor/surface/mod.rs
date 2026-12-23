#[cfg(target_os = "macos")]
mod webkit;

use std::rc::Rc;

use futures::channel::mpsc::UnboundedSender;
use gpui::{AnyElement, App, FocusHandle, Window};

use super::messages::{HostMessage, PageMessage};
#[cfg(not(target_os = "macos"))]
use crate::t;

#[derive(Debug, PartialEq)]
pub enum SurfaceEvent {
    Said(PageMessage),
    Stopped,
}

pub type SurfaceEvents = UnboundedSender<SurfaceEvent>;

pub trait Surface {
    fn send(&self, message: &HostMessage);
    fn focus_handle(&self, cx: &App) -> FocusHandle;
    fn element(&self) -> AnyElement;
}

#[cfg(test)]
pub type SurfaceMaker = Rc<dyn Fn(SurfaceEvents, &mut App) -> Rc<dyn Surface>>;

#[cfg(test)]
pub struct TestSurfaces(pub SurfaceMaker);

#[cfg(test)]
impl gpui::Global for TestSurfaces {}

pub fn open_surface(
    events: SurfaceEvents,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn Surface>, String> {
    #[cfg(test)]
    if let Some(TestSurfaces(make)) = cx.try_global::<TestSurfaces>() {
        return Ok(make.clone()(events, cx));
    }
    platform_surface(events, window, cx)
}

#[cfg(target_os = "macos")]
fn platform_surface(
    events: SurfaceEvents,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn Surface>, String> {
    webkit::WebSurface::open(events, window, cx)
}

#[cfg(not(target_os = "macos"))]
fn platform_surface(
    _: SurfaceEvents,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn Surface>, String> {
    Err(t!("canvas.macOnly").to_string())
}

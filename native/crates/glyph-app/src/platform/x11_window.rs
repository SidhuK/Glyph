use gpui::{App, Bounds, Pixels, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11rb::{
    connection::Connection as _,
    properties::{WmSizeHints, WmSizeHintsSpecification},
    protocol::xproto::{
        ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, EventMask, Gravity,
        UNMAP_NOTIFY_EVENT, UnmapNotifyEvent,
    },
    rust_connection::RustConnection,
};

const ONLY_X11: &str = "Glyph can only hide and place windows on X11";
const ADD_STATE: u32 = 1;
const FROM_APPLICATION: u32 = 1;

struct Target {
    connection: RustConnection,
    root: u32,
    id: u32,
}

impl Target {
    fn of(window: &Window) -> Result<Self, String> {
        let handle = HasWindowHandle::window_handle(window).map_err(described)?;
        let id = match handle.as_raw() {
            RawWindowHandle::Xcb(handle) => handle.window.get(),
            RawWindowHandle::Xlib(handle) => handle.window as u32,
            _ => return Err(ONLY_X11.into()),
        };
        let (connection, screen) = x11rb::connect(None).map_err(described)?;
        let root = connection.setup().roots[screen].root;
        Ok(Self {
            connection,
            root,
            id,
        })
    }

    fn flush(&self) -> Result<(), String> {
        self.connection.flush().map_err(described)?;
        let answered = self.connection.get_input_focus().map_err(described)?;
        answered.reply().map(|_| ()).map_err(described)
    }

    fn atom(&self, name: &str) -> Result<u32, String> {
        let cookie = self.connection.intern_atom(false, name.as_bytes());
        let reply = cookie.map_err(described)?.reply().map_err(described)?;
        Ok(reply.atom)
    }

    fn ask_for_state(&self, names: [&str; 2]) -> Result<(), String> {
        let data = [
            ADD_STATE,
            self.atom(names[0])?,
            self.atom(names[1])?,
            FROM_APPLICATION,
            0,
        ];
        let kind = self.atom("_NET_WM_STATE")?;
        let message = ClientMessageEvent::new(32, self.id, kind, data);
        self.tell_root(message)
    }

    fn keep_place(&self) -> Result<(), String> {
        let place = self
            .connection
            .translate_coordinates(self.id, self.root, 0, 0);
        let place = place.map_err(described)?.reply().map_err(described)?;
        self.ask_for_corner((i32::from(place.dst_x), i32::from(place.dst_y)))
    }

    fn ask_for_corner(&self, corner: (i32, i32)) -> Result<(), String> {
        let hints = WmSizeHints::get_normal_hints(&self.connection, self.id);
        let hints = hints.map_err(described)?.reply().map_err(described)?;
        let mut hints = hints.unwrap_or_default();
        hints.position = Some((WmSizeHintsSpecification::UserSpecified, corner.0, corner.1));
        hints.win_gravity = Some(Gravity::STATIC);
        let kept = hints.set_normal_hints(&self.connection, self.id);
        kept.map(|_| ()).map_err(described)
    }

    fn tell_root(&self, event: impl Into<[u8; 32]>) -> Result<(), String> {
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let sent = self
            .connection
            .send_event(false, self.root, mask, event.into());
        sent.map(|_| ()).map_err(described)
    }
}

fn described(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn hide(window: &Window, _: &App) -> Result<(), String> {
    let target = Target::of(window)?;
    let unmapped = target.connection.unmap_window(target.id);
    unmapped.map_err(described)?;
    target.tell_root(UnmapNotifyEvent {
        response_type: UNMAP_NOTIFY_EVENT,
        sequence: 0,
        event: target.root,
        window: target.id,
        from_configure: false,
    })?;
    target.flush()
}

pub fn show(window: &Window, _: &App) -> Result<(), String> {
    let target = Target::of(window)?;
    target.keep_place()?;
    let mapped = target.connection.map_window(target.id);
    mapped.map_err(described)?;
    target.flush()
}

pub fn place(window: &Window, bounds: Bounds<Pixels>, _: &App) -> Result<(), String> {
    let target = Target::of(window)?;
    let bounds = bounds.to_device_pixels(window.scale_factor());
    target.ask_for_corner((bounds.origin.x.0, bounds.origin.y.0))?;
    let change = ConfigureWindowAux::new()
        .x(bounds.origin.x.0)
        .y(bounds.origin.y.0)
        .width(bounds.size.width.0 as u32)
        .height(bounds.size.height.0 as u32);
    let placed = target.connection.configure_window(target.id, &change);
    placed.map_err(described)?;
    target.flush()
}

pub fn float(window: &Window) -> Result<(), String> {
    let target = Target::of(window)?;
    target.ask_for_state(["_NET_WM_STATE_ABOVE", "_NET_WM_STATE_STICKY"])?;
    target.ask_for_state(["_NET_WM_STATE_SKIP_TASKBAR", "_NET_WM_STATE_SKIP_PAGER"])?;
    target.flush()
}

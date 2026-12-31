//! X11, spoken to directly where the window library doesn't reach. Wayland has none of this.

use std::error::Error;

use kroma_core::geometry::Point;
use kroma_core::window::WindowSettings;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, PropMode};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::Manner;

const STATE: &[u8] = b"_NET_WM_STATE";
/// What a desktop calls a window without an entry in its task bar and in its pager.
const HIDDEN_FROM: [&[u8]; 2] = [b"_NET_WM_STATE_SKIP_TASKBAR", b"_NET_WM_STATE_SKIP_PAGER"];
/// What it calls one that is as large as the screen allows.
const MAXIMIZED: [&[u8]; 2] = [
    b"_NET_WM_STATE_MAXIMIZED_HORZ",
    b"_NET_WM_STATE_MAXIMIZED_VERT",
];
/// What it calls one that lies over the whole screen, with its panels.
const FULL: &[u8] = b"_NET_WM_STATE_FULLSCREEN";
/// What it calls one that stays in front of others.
const ABOVE: &[u8] = b"_NET_WM_STATE_ABOVE";
/// When the user last did something in a window. Zero means that it doesn't want the keyboard.
const USER_TIME: &[u8] = b"_NET_WM_USER_TIME";
/// What a message about the state of a window begins with.
const REMOVE: u32 = 0;
const ADD: u32 = 1;
/// The message comes from an ordinary program.
const FROM_APP: u32 = 1;

pub(crate) fn prepare(
    attributes: WindowAttributes,
    _: &WindowSettings,
    _: bool,
) -> WindowAttributes {
    attributes
}

/// Shows a window. The desktop forgets what a hidden one is like, so it hears all of it again.
pub(crate) fn show(window: &Window, manner: Manner) {
    if let Some(id) = id_of(window) {
        complain(introduce(id, manner));
    }
    window.set_visible(true);
}

/// Whether the desktop can show what is behind a window. On X11, that takes a compositor.
pub(crate) fn shows_behind(window: &Window) -> bool {
    id_of(window).is_none() || has_compositor().unwrap_or(false)
}

fn has_compositor() -> Result<bool, Box<dyn Error>> {
    let (connection, screen) = x11rb::connect(None)?;
    // Every compositor holds on to this name, so that there is only one.
    let name = format!("_NET_WM_CM_S{screen}");
    let atom = connection
        .intern_atom(false, name.as_bytes())?
        .reply()?
        .atom;
    Ok(connection.get_selection_owner(atom)?.reply()?.owner != x11rb::NONE)
}

/**
    Lies a window over the whole screen it is on. The window library can do that too, but it takes
    the keyboard away from whatever the user is doing. Returns whether this is X11.
*/
pub(crate) fn set_covers(window: &Window, covers: bool) -> bool {
    let id = id_of(window);
    if let Some(id) = id {
        complain(change(id, &[FULL], covers));
    }
    id.is_some()
}

pub(crate) fn set_in_taskbar(window: &Window, shows: bool) {
    if let Some(id) = id_of(window) {
        complain(change(id, &HIDDEN_FROM, !shows));
    }
}

/// The desktop decides which windows have a shadow.
pub(crate) fn set_shadow(_: &Window, _: Option<bool>, _: bool) {}

fn id_of(window: &Window) -> Option<u32> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok(),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

fn complain(outcome: Result<(), Box<dyn Error>>) {
    if let Err(error) = outcome {
        eprintln!("kroma: the desktop didn't hear about a window: {error}");
    }
}

/// Notes on a hidden window what the desktop reads when it shows.
fn introduce(window: u32, manner: Manner) -> Result<(), Box<dyn Error>> {
    let (connection, _) = x11rb::connect(None)?;
    let atom = |name| -> Result<u32, Box<dyn Error>> {
        Ok(connection.intern_atom(false, name)?.reply()?.atom)
    };
    let mut names: Vec<&[u8]> = Vec::new();
    if manner.on_top {
        names.push(ABOVE);
    }
    if manner.covers_screen {
        names.push(FULL);
    }
    if manner.maximized {
        names.extend(MAXIMIZED);
    }
    if !manner.in_taskbar {
        names.extend(HIDDEN_FROM);
    }
    let states = names.into_iter().map(atom).collect::<Result<Vec<_>, _>>()?;
    if !states.is_empty() {
        connection
            .change_property32(
                PropMode::APPEND,
                window,
                atom(STATE)?,
                AtomEnum::ATOM,
                &states,
            )?
            .check()?;
    }
    if !manner.takes_focus {
        let name = atom(USER_TIME)?;
        connection
            .change_property32(PropMode::REPLACE, window, name, AtomEnum::CARDINAL, &[0])?
            .check()?;
    }
    Ok(())
}

/// Asks the desktop to change what a window is like that shows already.
fn change(window: u32, names: &[&[u8]], is_so: bool) -> Result<(), Box<dyn Error>> {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let state = connection.intern_atom(false, STATE)?.reply()?.atom;
    // A message has room for two of them.
    let mut states = [0; 2];
    for (state, name) in states.iter_mut().zip(names) {
        *state = connection.intern_atom(false, name)?.reply()?.atom;
    }
    let what = if is_so { ADD } else { REMOVE };
    let message = [what, states[0], states[1], FROM_APP, 0];
    let event = ClientMessageEvent::new(32, window, state, message);
    let to = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    connection.send_event(false, root, to, event)?.check()?;
    Ok(())
}

/// Where the mouse is, also while it is over other programs.
pub(crate) struct Mouse(RustConnection);

impl Mouse {
    /// Nothing on Wayland, which never tells.
    pub fn connect(window: &Window) -> Option<Self> {
        id_of(window)?;
        let (connection, _) = x11rb::connect(None).ok()?;
        Some(Self(connection))
    }

    /// Where it is, in logical pixels from the corner of what is inside a window.
    pub fn over(&self, window: &Window) -> Option<Point> {
        let place = self.0.query_pointer(id_of(window)?).ok()?.reply().ok()?;
        let scale = window.scale_factor() as f32;
        // On another screen of an old kind, there is no answer.
        place.same_screen.then(|| {
            Point::new(
                f32::from(place.win_x) / scale,
                f32::from(place.win_y) / scale,
            )
        })
    }
}

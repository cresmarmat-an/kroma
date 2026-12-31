//! Where windows are, and which screens there are to put them on.

use kroma_core::geometry::{Point, Size};
use kroma_core::window::{Screen, WindowSettings};
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, Position};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window};

use crate::native;

/// Every screen, the main one first.
pub(crate) fn screens(events: &ActiveEventLoop) -> Vec<(MonitorHandle, Screen)> {
    let main = main_monitor(events);
    let mut found: Vec<_> = events
        .available_monitors()
        .map(|monitor| {
            let is_main = Some(&monitor) == main.as_ref();
            let screen = screen(&monitor, is_main);
            (monitor, screen)
        })
        .collect();
    found.sort_by_key(|(_, screen)| !screen.is_main);
    found
}

/// Wayland doesn't say which one is the main one, so the first has to do.
fn main_monitor(events: &ActiveEventLoop) -> Option<MonitorHandle> {
    let main = events.primary_monitor();
    main.or_else(|| events.available_monitors().next())
}

fn screen(monitor: &MonitorHandle, is_main: bool) -> Screen {
    let (corner, pixels) = (monitor.position(), monitor.size());
    Screen::new(
        monitor.name().unwrap_or_default(),
        (corner.x, corner.y),
        (pixels.width, pixels.height),
        monitor.scale_factor() as f32,
        is_main,
    )
}

/// The screen that an app means. It may have been unplugged, and then it is the main one.
fn find(events: &ActiveEventLoop, wanted: Option<&Screen>) -> Option<MonitorHandle> {
    let all = screens(events);
    let is_same = |screen: &Screen, wanted: &Screen| {
        (&screen.name, screen.corner) == (&wanted.name, wanted.corner)
    };
    let found = wanted.and_then(|wanted| {
        let same = all.iter().find(|(_, screen)| is_same(screen, wanted));
        // It may have been moved in the system's settings.
        same.or_else(|| {
            let has_name = !wanted.name.is_empty();
            let mut named = all.iter().filter(|_| has_name);
            named.find(|(_, screen)| screen.name == wanted.name)
        })
    });
    found.or(all.first()).map(|(monitor, _)| monitor.clone())
}

/// Turns a place on a screen into one that the system understands.
fn place_on(monitor: &MonitorHandle, at: Point) -> Position {
    let scale = monitor.scale_factor();
    let corner: LogicalPosition<f64> = monitor.position().to_logical(scale);
    let place = LogicalPosition::new(corner.x + f64::from(at.x), corner.y + f64::from(at.y));
    if cfg!(target_os = "macos") {
        // Here, all screens together are measured in logical pixels.
        place.into()
    } else {
        place.to_physical::<i32>(scale).into()
    }
}

/// Which screen a window is on and where it is on it, as far as the system says so.
pub(crate) fn whereabouts(
    events: &ActiveEventLoop,
    window: &Window,
) -> (Option<Screen>, Option<Point>) {
    let monitor = window.current_monitor();
    let monitor = monitor.or_else(|| main_monitor(events));
    let Some(monitor) = monitor else {
        return (None, None);
    };
    let is_main = Some(&monitor) == main_monitor(events).as_ref();
    let screen = screen(&monitor, is_main);
    let at = window.outer_position().ok().map(|outer| {
        let on_screen = |place: PhysicalPosition<i32>, scale: f64| {
            let own_scale = if cfg!(target_os = "macos") {
                scale
            } else {
                monitor.scale_factor()
            };
            place.to_logical::<f64>(own_scale)
        };
        let corner = on_screen(monitor.position(), monitor.scale_factor());
        let place = on_screen(outer, window.scale_factor());
        Point::new((place.x - corner.x) as f32, (place.y - corner.y) as f32)
    });
    (Some(screen), at)
}

/// Where a window goes, or nothing if the system may choose.
pub(crate) fn wanted(events: &ActiveEventLoop, settings: &WindowSettings) -> Option<Position> {
    let monitor = find(events, settings.screen.as_ref())?;
    let whole: LogicalSize<f32> = monitor.size().to_logical(monitor.scale_factor());
    let at = match settings.position {
        _ if settings.covers_screen => Point::default(),
        Some(at) => at,
        // The app only says which screen, so it goes in the middle.
        None if settings.screen.is_some() => Point::new(
            ((whole.width - settings.size.width) / 2.0).max(0.0),
            ((whole.height - settings.size.height) / 2.0).max(0.0),
        ),
        None => return None,
    };
    Some(place_on(&monitor, at))
}

/// Puts a window where the app wants it, and makes it as large as it should be there.
pub(crate) fn place(events: &ActiveEventLoop, window: &Window, settings: &WindowSettings) {
    let monitor = find(events, settings.screen.as_ref());
    if let Some(at) = wanted(events, settings) {
        window.set_outer_position(at);
    }
    // The answers say whether it happened at once. If not, an event tells later.
    if let Some(monitor) = monitor.filter(|_| settings.covers_screen) {
        let _ = window.request_inner_size(monitor.size());
        // Desktops on Linux keep other windows off their panels.
        if !native::set_covers(window, true) && cfg!(target_os = "linux") {
            // Wayland places no windows but these.
            window.set_fullscreen(Some(Fullscreen::Borderless(Some(monitor))));
        }
    } else {
        resize(window, settings.size);
    }
}

/// Moves a window to a place on a screen. Without a screen, that is the main one.
pub(crate) fn move_to(
    events: &ActiveEventLoop,
    window: &Window,
    screen: Option<&Screen>,
    at: Point,
) {
    if let Some(monitor) = find(events, screen) {
        window.set_outer_position(place_on(&monitor, at));
    }
}

/// Makes the inside of a window as large as the app says.
pub(crate) fn resize(window: &Window, size: Size) {
    let size = LogicalSize::new(size.width, size.height);
    let _ = window.request_inner_size(size);
}

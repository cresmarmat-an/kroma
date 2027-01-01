//! More than one window, and what a window is like from outside.

use std::panic::Location;
use std::rc::Rc;

use kroma_core::geometry::{Point, Size};
use kroma_core::image::Image;
use kroma_core::window::{Catches, Screen, WindowSettings};

use crate::Ui;

/**
    What a window should be like, for [`Ui::window`] and [`App::window`](crate::App::window). Plain
    words in its place make an ordinary window with that title.

    What you say here is said again each time your code runs. Only what changed reaches the window,
    so one that the user moved or resized stays where it is.
*/
#[derive(Clone, Debug, PartialEq)]
#[must_use = "a window only opens once Ui::window or App::window gets it"]
pub struct Window {
    settings: WindowSettings,
}

impl From<&str> for Window {
    fn from(title: &str) -> Self {
        Self::new(title)
    }
}

impl From<String> for Window {
    fn from(title: String) -> Self {
        Self::new(title)
    }
}

impl Window {
    /// An ordinary window with this title, 720 by 480 large.
    pub fn new(title: impl Into<String>) -> Self {
        Self::with(WindowSettings::new(title.into()))
    }

    pub(crate) fn with(settings: WindowSettings) -> Self {
        Self { settings }
    }

    pub(crate) fn into_settings(self) -> WindowSettings {
        self.settings
    }

    fn change(mut self, change: impl FnOnce(&mut WindowSettings)) -> Self {
        change(&mut self.settings);
        self
    }

    /// Sets the size of the window's inside in logical pixels.
    pub fn size(self, width: f32, height: f32) -> Self {
        self.change(|settings| settings.size = some_size(width, height))
    }

    /// Keeps the user from making the window smaller than this, in logical pixels.
    pub fn min_size(self, width: f32, height: f32) -> Self {
        self.change(|settings| settings.smallest = Some(some_size(width, height)))
    }

    /// Whether the user can change the size.
    pub fn resizable(self, resizable: bool) -> Self {
        self.change(|settings| settings.resizable = resizable)
    }

    /**
        Puts the window's top left corner here, in logical pixels from the corner of its screen.
        That is the main one, unless [`Window::on`] says another. Without this, the system finds a
        place. On Wayland it always does, because there no app can place its windows.
    */
    pub fn position(self, x: f32, y: f32) -> Self {
        self.change(|settings| settings.position = Some(Point::new(x, y)))
    }

    /// Puts the window on one of the [screens](Ui::screens), in the middle if nothing says where.
    pub fn on(self, screen: &Screen) -> Self {
        self.change(|settings| settings.screen = Some(screen.clone()))
    }

    /**
        Covers a whole screen, without a frame. With [`Window::transparent`] and
        [`Window::click_through`], this is a layer to draw over everything else.
    */
    pub fn covers(self, screen: &Screen) -> Self {
        self.on(screen)
            .change(|settings| settings.covers_screen = true)
    }

    /// Sets the picture in the title bar and the task bar, as far as the system shows one.
    pub fn icon(self, icon: Image) -> Self {
        self.change(|settings| settings.icon = Some(icon))
    }

    /// Makes the window as large as the screen allows.
    pub fn maximized(self, maximized: bool) -> Self {
        self.change(|settings| settings.maximized = maximized)
    }

    /// Leaves out the system's title bar and frame when it is `false`, as
    /// [`App::decorations`](crate::App::decorations) does.
    pub fn decorations(self, decorations: bool) -> Self {
        self.change(|settings| settings.decorations = decorations)
    }

    /**
        Lets what is behind the window show wherever your app draws nothing, and through whatever
        it draws half see-through. The theme's background isn't drawn then. Such a window mostly
        looks best without [`Window::decorations`]. Where it can't work, the window has an ordinary
        background, and [`Ui::is_see_through`] says so. Changing this opens the window anew.
    */
    pub fn transparent(self, transparent: bool) -> Self {
        self.change(|settings| settings.transparent = transparent)
    }

    /// Keeps the window in front of others, also while they are used. Wayland has no such thing.
    pub fn on_top(self, on_top: bool) -> Self {
        self.change(|settings| settings.on_top = on_top)
    }

    /**
        Whether the window has an entry in the task bar. On Linux, this works with X11 and not with
        Wayland. A Mac shows apps in its Dock and not windows, so it changes nothing there.
    */
    pub fn in_taskbar(self, in_taskbar: bool) -> Self {
        self.change(|settings| settings.in_taskbar = in_taskbar)
    }

    /**
        Whether the system draws a shadow around the window. On Windows, this is for windows without
        [`Window::decorations`], which have none unless you ask. On Linux, the desktop decides.
    */
    pub fn shadow(self, shadow: bool) -> Self {
        self.change(|settings| settings.shadow = Some(shadow))
    }

    /// Whether the window gets the keyboard when it opens. Without it, the user can go on typing
    /// where they were. A desktop on Wayland decides that itself.
    pub fn focused(self, focused: bool) -> Self {
        self.change(|settings| settings.takes_focus = focused)
    }

    /// Whether the window can be seen. A hidden one keeps running, and shows again at once.
    pub fn visible(self, visible: bool) -> Self {
        self.change(|settings| settings.visible = visible)
    }

    /// Lets every click go through to whatever is behind the window.
    pub fn click_through(self, click_through: bool) -> Self {
        self.change(|settings| settings.catches = nothing_if(click_through))
    }

    /**
        Lets clicks go through where your app draws nothing, so only what shows can be clicked. That
        needs [`Window::transparent`] to make sense. It works on Windows, on a Mac and with X11. On
        Wayland the window takes every click, because it can't know where the mouse is.
    */
    pub fn click_through_gaps(self, click_through: bool) -> Self {
        self.change(|settings| settings.catches = contents_if(click_through))
    }
}

/// A window needs at least one pixel, whatever the app worked out.
fn some_size(width: f32, height: f32) -> Size {
    Size::new(width.max(1.0), height.max(1.0))
}

fn nothing_if(click_through: bool) -> Catches {
    if click_through {
        Catches::Nothing
    } else {
        Catches::Everything
    }
}

fn contents_if(click_through: bool) -> Catches {
    if click_through {
        Catches::Contents
    } else {
        Catches::Everything
    }
}

impl Ui<'_, '_> {
    /**
        Opens another window for as long as `open` is true. When the user closes it, `open` becomes
        false. `content` describes it, with the same data as everything around it:

        ```no_run
        let (mut settings_open, mut volume) = (false, 0.5);
        kroma::run("Player", move |ui| {
            ui.text(format!("Volume {:.0}%", volume * 100.0));
            if ui.button("Settings").clicked() {
                settings_open = true;
            }
            ui.window("Settings", &mut settings_open, |ui| {
                ui.slider("Volume", &mut volume, 0.0..=1.0);
            });
        })
        # .unwrap();
        ```

        For more than a title, give it a [`Window`]:

        ```no_run
        # use kroma::Window;
        # let mut open = true;
        # kroma::run("Main", move |ui| {
        let search = Window::new("Search")
            .size(480.0, 64.0)
            .decorations(false)
            .on_top(true)
            .in_taskbar(false);
        ui.window(search, &mut open, |ui| {
            ui.text("What are you looking for?");
        });
        # });
        ```

        Everything in `content` belongs to that window: [`Ui::window_size`], [`Ui::close_window`],
        dialogs, shortcuts and the rest. Windows of a list need a [`Ui::key`] each. Closing the
        window that the app starts with ends the app. On a phone there is only one window, so
        `open` becomes false at once.
    */
    #[track_caller]
    pub fn window(
        &mut self,
        window: impl Into<Window>,
        open: &mut bool,
        content: impl FnOnce(&mut Ui),
    ) {
        let settings = window.into().settings;
        self.builder
            .open_window(Location::caller(), settings, open, |builder| {
                content(&mut Ui { builder });
            });
    }

    /**
        The computer's screens, the main one first. Your code runs again when that changes, as long
        as it asks. There are none while the app is tested without a window.
    */
    pub fn screens(&mut self) -> Rc<[Screen]> {
        self.builder.screens()
    }

    /// The screen that this window is on, if the system says so.
    pub fn screen(&mut self) -> Option<Screen> {
        self.builder.screen()
    }

    /**
        Where this window's top left corner is, in logical pixels from the corner of its
        [screen](Ui::screen). Your code runs again when it moves, as long as it asks. Wayland
        doesn't tell.
    */
    pub fn window_position(&mut self) -> Option<Point> {
        self.builder.position()
    }

    /**
        Whether what is behind this window really shows. That needs [`Window::transparent`], and a
        system that can do it. Windows can't while it draws with OpenGL, and a desktop on X11 needs
        a compositor, which nearly all have. A layer over the whole screen should look here and
        close itself, because without this it would cover everything.
    */
    pub fn is_see_through(&self) -> bool {
        self.builder.is_see_through()
    }

    /// Moves this window to a place on a screen, in logical pixels from the screen's corner. This
    /// doesn't work on Wayland.
    pub fn set_window_position(&mut self, screen: &Screen, x: f32, y: f32) {
        self.builder.asks().position = Some((screen.clone(), Point::new(x, y)));
    }

    /// Changes the size of this window's inside, in the same pixels as [`Ui::window_size`].
    pub fn set_window_size(&mut self, width: f32, height: f32) {
        self.builder.asks().size = Some(some_size(width, height));
    }

    /// Keeps this window in front of others, or lets it go behind them again. See
    /// [`Window::on_top`].
    pub fn set_on_top(&mut self, on_top: bool) {
        self.builder.asks().on_top = Some(on_top);
    }

    /// Lets every click go through this window, or takes them again. See
    /// [`Window::click_through`].
    pub fn set_click_through(&mut self, click_through: bool) {
        self.builder.asks().catches = Some(nothing_if(click_through));
    }

    /// Lets clicks through where nothing is drawn, or takes them again. See
    /// [`Window::click_through_gaps`].
    pub fn set_click_through_gaps(&mut self, click_through: bool) {
        self.builder.asks().catches = Some(contents_if(click_through));
    }

    /**
        Hides this window, or shows it again. Your code goes on running while it is hidden, for
        example when a [`Ui::waker`] calls, so it can come back.
    */
    pub fn set_window_visible(&mut self, visible: bool) {
        self.builder.asks().visible = Some(visible);
    }

    /// Brings this window to the front and gives it the keyboard, as far as the system allows it.
    pub fn focus_window(&mut self) {
        self.builder.asks().focus = true;
    }
}

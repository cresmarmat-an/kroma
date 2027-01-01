//! What an app and its window tell each other besides clicks.

use std::path::PathBuf;

use kroma_core::image::Image;
use kroma_core::input::Modifiers;
use kroma_core::keys::Keys;
use kroma_core::theme::Theme;
use kroma_core::wake::Waker;
use kroma_shell::WindowHandle;

use crate::Ui;

impl Ui<'_, '_> {
    /**
        Whether the user has just pressed a key combination, such as `"Ctrl+S"`, `"F5"` or
        `"Delete"`. On a Mac, Ctrl means Command. Ask every time your code runs, since only keys
        that were asked for are looked at. A dialog stops the shortcuts of everything behind it,
        and a text field keeps the keys it needs itself, such as Ctrl+V and Ctrl+Left.

        Some keyboards write extra letters with Ctrl and Alt together, such as an @ with
        `"Ctrl+Alt+Q"` on a German one in Windows. Those keys go on writing there.

        # Panics

        If the words name no key combination, because that is a mistake in the app.
    */
    #[track_caller]
    pub fn shortcut(&mut self, keys: &str) -> bool {
        match keys.parse::<Keys>() {
            Ok(keys) => self.builder.pressed_keys(keys, false),
            Err(error) => panic!("{error}"),
        }
    }

    /**
        The same as [`Ui::shortcut`], and again and again while the user holds the keys, as fast as
        letters come. That is for small steps, such as moving something or zooming. Saving or
        deleting should happen once.

        # Panics

        If the words name no key combination, because that is a mistake in the app.
    */
    #[track_caller]
    pub fn repeating_shortcut(&mut self, keys: &str) -> bool {
        match keys.parse::<Keys>() {
            Ok(keys) => self.builder.pressed_keys(keys, true),
            Err(error) => panic!("{error}"),
        }
    }

    /**
        Which of Ctrl, Shift and Alt the user holds, for a click, a drag or the wheel that means
        something else then. On a Mac, `command` is the Command key.

        ```no_run
        # let mut picked = std::collections::BTreeSet::new();
        # kroma::run("Files", move |ui| {
        for name in ["Letter", "Photo"] {
            if ui.leaf(name).selected(picked.contains(name)).clicked() {
                if !ui.modifiers().command {
                    picked.clear();
                }
                picked.insert(name);
            }
        }
        # });
        ```
    */
    pub fn modifiers(&mut self) -> Modifiers {
        self.builder.modifiers()
    }

    /**
        Something that wakes the window from another thread. Give it to a thread that loads or
        works out something, and call [`Waker::wake`] when the window should look again:

        ```no_run
        use std::sync::mpsc;

        let (send, receive) = mpsc::channel();
        let mut words = String::from("Not loaded yet");
        kroma::run("Loading", move |ui| {
            if let Ok(loaded) = receive.try_recv() {
                words = loaded;
            }
            ui.text(&words);
            if ui.button("Load").clicked() {
                let (send, waker) = (send.clone(), ui.waker());
                std::thread::spawn(move || {
                    let loaded = std::fs::read_to_string("notes.txt").unwrap_or_default();
                    if send.send(loaded).is_ok() {
                        waker.wake();
                    }
                });
            }
        });
        ```
    */
    pub fn waker(&self) -> Waker {
        self.builder.waker()
    }

    /**
        Whether the user has just tried to close the window. An app that asks this decides itself
        when to close, for example after a question about unsaved work:

        ```no_run
        # let (mut unsaved, mut asking) = (true, false);
        # kroma::run("Closing", move |ui| {
        if ui.close_asked() {
            if unsaved {
                asking = true;
            } else {
                ui.close_window();
            }
        }
        # });
        ```
    */
    pub fn close_asked(&mut self) -> bool {
        self.builder.close_asked()
    }

    /// Closes the window after this frame, which ends [`run`](crate::App::run).
    pub fn close_window(&mut self) {
        self.builder.asks().close = true;
    }

    /**
        Whether this window has the keyboard, so that what the user types goes to it. Your code
        runs again when that changes, as long as it asks. That is the moment to save, for example:

        ```no_run
        # let (mut unsaved, text) = (true, String::new());
        # kroma::run("Saving", move |ui| {
        if unsaved && !ui.has_focus() {
            unsaved = std::fs::write("notes.txt", &text).is_err();
        }
        # });
        ```

        Every [window](Ui::window) of an app answers for itself.
    */
    pub fn has_focus(&mut self) -> bool {
        self.builder.has_focus()
    }

    /**
        Makes everything in this window larger or smaller, on top of the scaling of the screen:
        1.25 is a quarter larger. It stays within 0.25 and 5. The window keeps its size, so less
        fits in, and your code sees a smaller [`Ui::window_size`]. Call it once at the top of your
        code:

        ```no_run
        # let mut zoom = 1.0;
        # kroma::run("Zoom", move |ui| {
        if ui.repeating_shortcut("Ctrl+Plus") {
            zoom += 0.1;
        }
        if ui.repeating_shortcut("Ctrl+-") {
            zoom -= 0.1;
        }
        zoom = f32::clamp(zoom, 0.75, 2.0);
        ui.set_zoom(zoom);
        # });
        ```

        Every [window](Ui::window) has a zoom of its own. Sizes that describe one from outside, as
        in [`App::size`](crate::App::size), [`Window::size`](crate::Window::size) and places on a
        screen, don't change with it.
    */
    pub fn set_zoom(&mut self, zoom: f32) {
        self.builder.set_zoom(zoom);
    }

    /// How much larger than usual everything in this window is. See [`Ui::set_zoom`].
    pub fn zoom(&self) -> f32 {
        self.builder.zoom()
    }

    /// Changes the theme of the whole window while the app runs, as for a dark mode.
    pub fn set_theme(&mut self, theme: Theme) {
        self.builder.set_theme(theme);
    }

    /**
        Sets the space between the window's edges and everything in it. Call it once at the top of
        your code, with 0 for an app that uses the window up to its edges.
    */
    pub fn margin(&mut self, margin: f32) {
        self.builder.set_margin(margin);
    }

    /// Changes the words in the title bar.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.builder.asks().title = Some(title.into());
    }

    /// Fills the whole screen with the window, or puts it back.
    pub fn set_full_screen(&mut self, full: bool) {
        self.builder.asks().full_screen = Some(full);
    }

    /// Whether the window fills the whole screen.
    pub fn is_full_screen(&self) -> bool {
        self.builder.is_full_screen()
    }

    /// Puts the window away in the task bar, or in the Dock on a Mac.
    pub fn minimize_window(&mut self) {
        self.builder.asks().minimize = true;
    }

    /// Makes the window as large as the screen allows, or puts it back.
    pub fn set_maximized(&mut self, maximized: bool) {
        self.builder.asks().maximized = Some(maximized);
    }

    /// Whether the window is as large as the screen allows.
    pub fn is_maximized(&self) -> bool {
        self.builder.is_maximized()
    }

    /**
        Lets the window follow the mouse until the user lets go. Call it when the user has just
        pressed something of your own. For a whole bar, [`Container::moves_window`] is easier.

        [`Container::moves_window`]: crate::Container::moves_window
    */
    pub fn start_window_drag(&mut self) {
        self.builder.asks().drag = true;
    }

    /**
        The window itself, for libraries that open something in it or in front of it, such as a
        file dialog, a view of a web page or a video. They find what they need through the traits
        in [`raw_window_handle`](crate::raw_window_handle). There is none while the app is tested
        without a window.

        Kroma draws below whatever such a library puts into the window. Where that belongs, say
        [`Response::area`](crate::Response::area) and [`Container::area`](crate::Container::area).
    */
    pub fn window_handle(&self) -> Option<WindowHandle> {
        self.builder.window_handle()?.downcast_ref().cloned()
    }

    /// Files that the user has just dropped on the window.
    pub fn dropped_files(&self) -> Vec<PathBuf> {
        self.builder.dropped().to_vec()
    }

    /**
        Text that the user has just pasted with Ctrl+V while no text field has the keyboard. A
        dialog keeps it from everything behind it, as with [`Ui::shortcut`].
    */
    pub fn pasted_text(&mut self) -> Option<String> {
        self.builder.pasted_text().map(|text| text.to_string())
    }

    /**
        A picture that the user has just pasted with Ctrl+V, such as a screenshot. It also arrives
        while a text field has the keyboard, unless there is text on the clipboard too:

        ```no_run
        # let (mut words, mut pictures) = (String::new(), Vec::new());
        # kroma::run("Message", move |ui| {
        pictures.extend(ui.pasted_image());
        for picture in &pictures {
            ui.image(picture, "A pasted picture");
        }
        ui.text_area("Message", &mut words);
        # });
        ```
    */
    pub fn pasted_image(&mut self) -> Option<Image> {
        self.builder.pasted_image()
    }

    /// Opens an https, http or mailto address in the browser or the mail program.
    pub fn open_address(&mut self, address: impl Into<String>) {
        self.builder.asks().address = Some(address.into());
    }

    /// Puts text on the clipboard.
    pub fn copy(&mut self, text: impl Into<String>) {
        self.builder.copy(text.into());
    }
}

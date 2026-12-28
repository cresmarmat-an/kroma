//! What a window is like from outside, and the screens it can be on.

use crate::geometry::{Point, Size};
use crate::image::Image;

/// What a window should be like. A change to it reaches the window while it is open.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowSettings {
    /// The words in the title bar.
    pub title: String,
    /// The size inside the frame, in logical pixels.
    pub size: Size,
    /// The user can't make the window smaller than this.
    pub smallest: Option<Size>,
    /// Whether the user can change the size.
    pub resizable: bool,
    /// Where its top left corner goes, in logical pixels from the corner of `screen`.
    pub position: Option<Point>,
    /// The screen that `position` and `covers_screen` mean. Without one, it is the main screen.
    pub screen: Option<Screen>,
    /// Whether it covers all of that screen.
    pub covers_screen: bool,
    /// The picture in the title bar and the task bar.
    pub icon: Option<Image>,
    /// Whether it starts as large as the screen allows.
    pub maximized: bool,
    /// Whether the system draws a title bar and a frame around it.
    pub decorations: bool,
    /// Whether what is behind the window shows wherever nothing is drawn.
    pub transparent: bool,
    /// Whether it stays in front of other windows.
    pub on_top: bool,
    /// Whether it has an entry in the task bar.
    pub in_taskbar: bool,
    /// Whether the system draws a shadow around it, or nothing for what is usual.
    pub shadow: Option<bool>,
    /// Whether it gets the keyboard when it opens.
    pub takes_focus: bool,
    /// Whether it can be seen at all.
    pub visible: bool,
    /// What happens to clicks on it.
    pub catches: Catches,
}

/// Which clicks a window takes. The others go to whatever is behind it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Catches {
    /// All of them.
    #[default]
    Everything,
    /// Those on something that is drawn or can be used.
    Contents,
    /// None.
    Nothing,
}

impl WindowSettings {
    /// A plain window with a title.
    pub fn new(title: String) -> Self {
        Self {
            title,
            size: Self::SIZE,
            smallest: None,
            resizable: true,
            position: None,
            screen: None,
            covers_screen: false,
            icon: None,
            maximized: false,
            decorations: true,
            transparent: false,
            on_top: false,
            in_taskbar: true,
            shadow: None,
            takes_focus: true,
            visible: true,
            catches: Catches::Everything,
        }
    }

    /// The size of a window that says nothing about it.
    const SIZE: Size = Size::new(720.0, 480.0);

    /// The size it is going to have, as far as that is known before it opens.
    pub(crate) fn first_size(&self) -> Size {
        match &self.screen {
            Some(screen) if self.covers_screen => screen.size,
            _ => self.size,
        }
    }
}

/// One of the computer's screens.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Screen {
    /// What the system calls it. It may be empty.
    pub name: String,
    /// Its size in logical pixels.
    pub size: Size,
    /// How many physical pixels one logical pixel has here.
    pub scale: f32,
    /// Whether it is the one where windows open first.
    pub is_main: bool,
    /// Where its top left corner is among all screens, in physical pixels.
    pub corner: (i32, i32),
}

impl Screen {
    /// A screen with its corner and size in physical pixels.
    pub fn new(
        name: String,
        corner: (i32, i32),
        pixels: (u32, u32),
        scale: f32,
        is_main: bool,
    ) -> Self {
        Self {
            name,
            size: Size::new(pixels.0 as f32 / scale, pixels.1 as f32 / scale),
            scale,
            is_main,
            corner,
        }
    }
}

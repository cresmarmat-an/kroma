//! What a control is, in words a screen reader can use.

use std::rc::Rc;

use crate::geometry::Area;
use crate::id::Id;

/// What kind of thing an element is.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Role {
    /// Only holds other elements.
    #[default]
    Group,
    /// Text to read.
    Text,
    /// The title of a part of the window.
    Heading,
    /// A picture.
    Image,
    /// Does something when clicked.
    Button,
    /// Turns something on or off.
    Switch,
    /// Picks a number from a range.
    Slider,
    /// Takes one line of text.
    TextField,
}

impl Role {
    /// Whether a screen reader user is lost without a label.
    pub(crate) fn needs_label(self) -> bool {
        matches!(
            self,
            Self::Image | Self::Button | Self::Switch | Self::Slider | Self::TextField
        )
    }
}

/// A number within limits, such as the position of a slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    /// The number now.
    pub now: f32,
    /// The lowest it can be.
    pub min: f32,
    /// The highest it can be.
    pub max: f32,
}

impl Value {
    /// How far along the range the number is, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        let span = self.max - self.min;
        if span > 0.0 {
            ((self.now - self.min) / span).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// One element as a screen reader sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticNode {
    /// Which element.
    pub id: Id,
    /// The element it sits in. The window itself has none.
    pub parent: Option<Id>,
    /// What it is.
    pub role: Role,
    /// Its name.
    pub label: Rc<str>,
    /// Where it is, in physical pixels.
    pub area: Area,
    /// Its number, if it has one.
    pub value: Option<Value>,
    /// Its text, if it is a text field. A secret one only says how long it is.
    pub text: Option<Rc<str>>,
    /// Whether its text is a secret.
    pub secret: bool,
    /// Whether it is on, for something that can be on or off.
    pub on: Option<bool>,
    /// Whether it can't be used right now.
    pub disabled: bool,
    /// Whether the keyboard and a click can reach it.
    pub interactive: bool,
}

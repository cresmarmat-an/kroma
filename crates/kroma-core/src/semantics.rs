//! What a control is, in words a screen reader can use.

use std::rc::Rc;

use crate::geometry::Area;
use crate::id::Id;
use crate::typing::Selection;

/// What kind of thing an element is.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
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
    /// Text with many lines that the user can change.
    TextArea,
    /// A box that is ticked or not.
    CheckBox,
    /// One of several, of which only one can be on.
    RadioButton,
    /// Picks one of several things from a list that opens.
    ComboBox,
    /// A list of things to do that opens over the window.
    Menu,
    /// One of the things in a menu.
    MenuItem,
    /// A row of menus.
    MenuBar,
    /// One of the things in a list to pick from.
    Option,
    /// Asks for something before anything else goes on.
    Dialog,
    /// A row of tabs.
    TabList,
    /// Shows one of several pages.
    Tab,
    /// How far something has come.
    Progress,
    /// A line between things.
    Separator,
    /// Rows of cells below a heading.
    Table,
    /// One line of a table.
    Row,
    /// One place in a line of a table.
    Cell,
    /// The name of a column, which may sort the table.
    ColumnHeader,
    /// Things that hold other things, which can be folded away.
    Tree,
    /// One of the things in a tree.
    TreeItem,
    /// Something that opens in the browser or the mail program.
    Link,
}

impl Role {
    /// Whether a screen reader user is lost without a label.
    pub(crate) fn needs_label(self) -> bool {
        matches!(
            self,
            Self::Image
                | Self::Button
                | Self::Switch
                | Self::Slider
                | Self::TextField
                | Self::TextArea
                | Self::CheckBox
                | Self::RadioButton
                | Self::ComboBox
                | Self::MenuItem
                | Self::Option
                | Self::Dialog
                | Self::Tab
                | Self::Progress
                | Self::ColumnHeader
                | Self::TreeItem
                | Self::Link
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
#[non_exhaustive]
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
    /// What is selected in its text and where the caret is, if that isn't a secret.
    pub selection: Option<Selection>,
    /// Whether what it opens or folds away shows, if it does that.
    pub expanded: Option<bool>,
    /// Whether its text is a secret.
    pub secret: bool,
    /// Whether it is on, for something that can be on or off.
    pub on: Option<bool>,
    /// More about it, which others see when the mouse rests on it.
    pub tip: Option<Rc<str>>,
    /// Whether it can't be used right now.
    pub disabled: bool,
    /// Whether the keyboard and a click can reach it.
    pub interactive: bool,
}

//! The list of elements the app's code describes for one frame.

use std::rc::Rc;

use crate::edit::Shown;
use crate::hash::FastMap;
use crate::id::Id;
use crate::input::Sense;
use crate::layout::{BoxLayout, LayoutBox};
use crate::look::{Look, panel_look};
use crate::path::Path;
use crate::scroll::Scrolling;
use crate::semantics::{Role, Value};
use crate::style::Style;
use crate::text::TextSpec;
use crate::theme::Theme;

/// Everything a control says about itself.
#[derive(Clone)]
pub struct Element {
    /// The name themes use to style it, such as `"button"`.
    pub name: &'static str,
    /// What it is.
    pub role: Role,
    /// Its text, or its name for a screen reader if it shows none.
    pub label: Rc<str>,
    /// Sizes and alignment. Padding and smallest size from the style win over these.
    pub layout: BoxLayout,
    /// The control's own default style. The theme's style for the name goes on top.
    pub style: Style,
    /// How it is drawn.
    pub look: Rc<dyn Look>,
    /// How far outside its area it may draw. Without a number, the look decides.
    pub spill: Option<f32>,
    /// The part of it that can be hit, measured from its top left corner. Without one, all of it.
    pub form: Option<Path>,
    /// Whether what is inside it is cut off at its edge.
    pub clips: bool,
    /// How what is inside it scrolls, if it does. That cuts it off too.
    pub scrolling: Option<Scrolling>,
    /// Whether it is as large as its label.
    pub fits_label: bool,
    /// What it reacts to.
    pub sense: Sense,
    /// Its number, if it has one.
    pub value: Option<Value>,
    /// Whether it is on, if it can be on or off.
    pub on: Option<bool>,
    /// What it shows if text can be typed into it. It is then as high as one line.
    pub field: Option<Shown>,
    /// Whether the user has just changed its number, its text or whether it is on.
    pub changed: bool,
    /// Whether the user has just pressed Enter in it.
    pub submitted: bool,
    /// Whether it can't be used right now.
    pub disabled: bool,
}

impl Element {
    /// An element that shows and does nothing yet.
    pub fn new(name: &'static str, role: Role, label: &str) -> Self {
        Self {
            name,
            role,
            label: label.into(),
            layout: BoxLayout::default(),
            style: Style::new(),
            look: Rc::new(panel_look),
            spill: None,
            form: None,
            clips: false,
            scrolling: None,
            fits_label: false,
            sense: Sense::Nothing,
            value: None,
            on: None,
            field: None,
            changed: false,
            submitted: false,
            disabled: false,
        }
    }
}

/// An element at its place in the tree.
pub(crate) struct Node {
    pub id: Id,
    pub parent: Option<usize>,
    pub element: Element,
    pub theme: Rc<Theme>,
    /// The index just past the last element inside this one.
    pub end: usize,
}

impl Node {
    pub fn layout_box(&self) -> LayoutBox {
        let Element {
            layout,
            style,
            fits_label,
            field,
            ..
        } = &self.element;
        let layout = BoxLayout {
            padding: style.padding.unwrap_or(layout.padding),
            min: style.min_size.unwrap_or(layout.min),
            ..*layout
        };
        LayoutBox {
            layout,
            end: self.end,
            measured: *fits_label || field.is_some(),
        }
    }

    /// The words that decide how large it is, in its own font.
    pub fn text_spec(&self) -> TextSpec {
        let Element {
            label,
            style,
            field,
            ..
        } = &self.element;
        // The label of a text field is only its name.
        let text = if field.is_some() {
            Rc::default()
        } else {
            label.clone()
        };
        TextSpec {
            text,
            family: style
                .font
                .clone()
                .unwrap_or_else(|| self.theme.font.clone()),
            size: style.font_size.unwrap_or(self.theme.font_size),
            weight: style.font_weight.unwrap_or(NORMAL_WEIGHT),
            italic: style.italic.unwrap_or(false),
        }
    }
}

const NORMAL_WEIGHT: f32 = 400.0;

/// The elements of one frame, each directly followed by what is inside it.
#[derive(Default)]
pub(crate) struct Tree {
    pub nodes: Vec<Node>,
    open: Vec<Open>,
}

struct Open {
    node: usize,
    /// How many children of each name there are, which tells siblings apart.
    counts: FastMap<&'static str, usize>,
}

impl Tree {
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.open.clear();
    }

    /// Adds an element inside the one that is open, and opens it.
    pub fn open(&mut self, element: Element, key: Option<u64>, theme: Rc<Theme>) -> usize {
        let index = self.nodes.len();
        let parent = self.open.last().map(|open| open.node);
        let id = self.next_id(element.name, key);
        self.nodes.push(Node {
            id,
            parent,
            element,
            theme,
            end: index + 1,
        });
        self.open.push(Open {
            node: index,
            counts: FastMap::default(),
        });
        index
    }

    /// The identity of the element that is open.
    pub fn open_id(&self) -> Id {
        self.open
            .last()
            .map_or(Id::ROOT, |open| self.nodes[open.node].id)
    }

    /// A key gives an element the same identity wherever it moves. Without one, its place counts.
    fn next_id(&mut self, name: &'static str, key: Option<u64>) -> Id {
        let Some(open) = self.open.last_mut() else {
            return Id::ROOT;
        };
        let parent = self.nodes[open.node].id;
        if let Some(key) = key {
            return parent.child(("key", key));
        }
        let count = open.counts.entry(name).or_default();
        *count += 1;
        parent.child((name, *count))
    }

    /// Closes the element that was opened last.
    pub fn close(&mut self) {
        if let Some(open) = self.open.pop() {
            self.nodes[open.node].end = self.nodes.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(name: &'static str) -> Element {
        Element::new(name, Role::Group, "")
    }

    fn add(tree: &mut Tree, name: &'static str, key: Option<u64>) -> Id {
        let index = tree.open(element(name), key, Rc::new(Theme::dark()));
        tree.close();
        tree.nodes[index].id
    }

    #[test]
    fn identity_survives_new_siblings_of_another_kind() {
        let mut tree = Tree::default();
        tree.open(element("window"), None, Rc::new(Theme::dark()));
        let before = add(&mut tree, "button", None);
        tree.clear();
        tree.open(element("window"), None, Rc::new(Theme::dark()));
        add(&mut tree, "text", None);
        assert_eq!(add(&mut tree, "button", None), before);
        assert_ne!(add(&mut tree, "button", None), before);
    }

    #[test]
    fn keys_keep_identity_when_items_move() {
        let mut tree = Tree::default();
        tree.open(element("window"), None, Rc::new(Theme::dark()));
        let (first, second) = (
            add(&mut tree, "row", Some(1)),
            add(&mut tree, "row", Some(2)),
        );
        tree.clear();
        tree.open(element("window"), None, Rc::new(Theme::dark()));
        assert_eq!(add(&mut tree, "row", Some(2)), second);
        assert_eq!(add(&mut tree, "row", Some(1)), first);
    }

    #[test]
    fn ends_cover_everything_inside() {
        let mut tree = Tree::default();
        tree.open(element("window"), None, Rc::new(Theme::dark()));
        tree.open(element("row"), None, Rc::new(Theme::dark()));
        add(&mut tree, "button", None);
        tree.close();
        add(&mut tree, "button", None);
        tree.close();
        let ends: Vec<usize> = tree.nodes.iter().map(|node| node.end).collect();
        assert_eq!(ends, [4, 3, 3, 4]);
    }
}

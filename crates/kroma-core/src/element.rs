//! The list of elements the app's code describes for one frame.

use std::any::TypeId;
use std::ops::Range;
use std::rc::Rc;

use crate::cursor::Cursor;
use crate::edit::{Shown, Stretch};
use crate::geometry::{Area, Insets, Point};
use crate::hash::FastMap;
use crate::id::Id;
use crate::input::{Roving, Sense};
use crate::layout::{BoxLayout, LayoutBox};
use crate::look::{Look, panel_look};
use crate::path::Path;
use crate::popup::Popup;
use crate::rich::{Highlighter, Part, Rich};
use crate::scroll::{Scrolling, across_of};
use crate::semantics::{Role, Value};
use crate::style::Style;
use crate::text::TextSpec;
use crate::theme::Theme;
use crate::typing::Selection;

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
    /// Whether the words stay on one line, however narrow it gets.
    pub one_line: bool,
    /// What it reacts to.
    pub sense: Sense,
    /// Its number, if it has one.
    pub value: Option<Value>,
    /// Whether it is on, if it can be on or off.
    pub on: Option<bool>,
    /// What it shows if text can be typed into it. It is then as high as one line.
    pub field: Option<Shown>,
    /// The styles of parts of its label.
    pub rich: Option<Rc<Rich>>,
    /// The part of the label of the element around it that it lies on, wherever that shows.
    pub part: Option<Part>,
    /// Which part of its label was just clicked, counted as in `rich`.
    pub clicked_part: Option<usize>,
    /// Whether the user can select its label, and what of it is selected.
    pub selected: Option<Range<usize>>,
    /// Whether it takes in typing by itself.
    pub types: bool,
    /// Whether the Tab key does something in it instead of leading to the next element.
    pub takes_tab: bool,
    /// Where the caret is that it draws by itself, from its top left corner.
    pub caret: Option<Area>,
    /// What is selected in its [`Element::text`], if a screen reader should follow that.
    pub selection: Option<Selection>,
    /// The colors of the text in it, if it is a text field.
    pub highlighter: Option<Highlighter>,
    /// What it says besides its name, such as what was picked in a drop-down list.
    pub text: Option<Rc<str>>,
    /// Whether what it opens or folds away shows, if it does that.
    pub expanded: Option<bool>,
    /// Whether the user has just changed its number, its text or whether it is on.
    pub changed: bool,
    /// Whether the user has just pressed Enter in it.
    pub submitted: bool,
    /// Whether it can't be used right now.
    pub disabled: bool,
    /// Makes it lie over the rest of the window. Its place in the layout is then ignored.
    pub popup: Option<Popup>,
    /// Whether the right mouse button and the menu key mean something on it.
    pub has_menu: bool,
    /// Makes the arrow keys go through what is inside it, and Tab go past all of it at once.
    pub roves: Option<Roving>,
    /// A few words that show after the mouse has rested on it.
    pub tip: Option<Rc<str>>,
    /// What the mouse looks like over it. Without one, what it reacts to decides.
    pub cursor: Option<Cursor>,
    /// Whether the mouse can take what it stands for somewhere else.
    pub carries: bool,
    /// The kind of thing that can be dropped on it.
    pub accepts: Option<TypeId>,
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
            one_line: false,
            sense: Sense::Nothing,
            value: None,
            on: None,
            field: None,
            rich: None,
            part: None,
            clicked_part: None,
            selected: None,
            types: false,
            takes_tab: false,
            caret: None,
            selection: None,
            highlighter: None,
            text: None,
            expanded: None,
            changed: false,
            submitted: false,
            disabled: false,
            popup: None,
            has_menu: false,
            roves: None,
            tip: None,
            cursor: None,
            carries: false,
            accepts: None,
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
    /// Room for the numbers of its lines, beside the padding on the left. The layout finds it out.
    pub gutter: f32,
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

    /// The part of a label that it lies on, and the element with that label.
    pub fn part_of(&self) -> Option<(Range<usize>, usize)> {
        Some((self.element.part.as_ref()?.bytes.clone(), self.parent?))
    }

    /// Puts it on some words of the element around it. Returns the area that all of them need.
    pub fn lie_on(&mut self, stretches: &[Stretch], inside: Area) -> Area {
        let shown = |stretch: &Stretch| {
            let area = stretch.area.across(inside.x).down(inside.y);
            let area = area.intersect(inside);
            (area.width > 0.0).then_some(Stretch {
                area,
                baseline: stretch.baseline + inside.y,
            })
        };
        let shown: Vec<Stretch> = stretches.iter().filter_map(shown).collect();
        let corners = shown.iter().flat_map(|Stretch { area, .. }| {
            [
                Point::new(area.x, area.y),
                Point::new(area.right(), area.bottom()),
            ]
        });
        let corners: Vec<Point> = corners.collect();
        let whole = if corners.is_empty() {
            Area::new(inside.x, inside.y, 0.0, 0.0)
        } else {
            Area::around(&corners)
        };
        let own = shown.iter().map(|stretch| Stretch {
            area: stretch.area.across(-whole.x).down(-whole.y),
            baseline: stretch.baseline - whole.y,
        });
        let own: Rc<[Stretch]> = own.collect();
        // One part is as large as the area, so only several need a form of their own.
        self.element.form = (own.len() > 1).then(|| {
            own.iter().fold(Path::new(), |path, Stretch { area, .. }| {
                path.move_to((area.x, area.y))
                    .line_to((area.right(), area.y))
                    .line_to((area.right(), area.bottom()))
                    .line_to((area.x, area.bottom()))
                    .close()
            })
        });
        if let Some(part) = &mut self.element.part {
            part.stretches = own;
        }
        whole
    }

    /// The space inside its edges.
    pub fn padding(&self) -> Insets {
        let given = self.element.style.padding;
        let given = given.unwrap_or(self.element.layout.padding);
        Insets {
            left: given.left + self.gutter,
            ..given
        }
    }

    /// Whether it is a text that scrolls across too, because its lines go on to the right.
    pub fn has_long_lines(&self) -> bool {
        let field = self.element.field.as_ref();
        field.is_some_and(|field| field.long_lines)
    }

    /// What the scrolling of this element is known by, for each way it scrolls.
    pub fn scrolls(&self) -> impl Iterator<Item = Id> {
        let down = self.element.scrolling.as_ref().map(|_| self.id);
        let across = self.has_long_lines().then(|| across_of(self.id));
        down.into_iter().chain(across)
    }

    /// What a text field shows, in its own font.
    pub fn field_spec(&self, field: &Shown) -> TextSpec {
        TextSpec {
            text: field.text.clone(),
            ..self.text_spec()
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
        let rich = self.element.rich.as_ref();
        TextSpec {
            text,
            pieces: rich.map(|rich| rich.pieces.clone()).unwrap_or_default(),
            family: style
                .font
                .clone()
                .unwrap_or_else(|| self.theme.font.clone()),
            size: style.font_size.unwrap_or(self.theme.font_size),
            weight: style.font_weight.unwrap_or(NORMAL_WEIGHT),
            italic: style.italic.unwrap_or(false),
            joined: style.ligatures.unwrap_or(true),
        }
    }
}

pub(crate) const NORMAL_WEIGHT: f32 = 400.0;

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
            gutter: 0.0,
        });
        self.open.push(Open {
            node: index,
            counts: FastMap::default(),
        });
        index
    }

    /// How many elements with this name are around what is described now.
    pub fn depth(&self, name: &str) -> usize {
        let open = self.open.iter().map(|open| &self.nodes[open.node]);
        open.filter(|node| node.element.name == name).count()
    }

    /// The closest element around this node through which the arrow keys go.
    pub fn roving_around(&self, index: usize) -> Option<(Id, Roving)> {
        let parents = std::iter::successors(self.nodes[index].parent, |&parent| {
            self.nodes[parent].parent
        });
        parents
            .map(|parent| &self.nodes[parent])
            .find_map(|node| Some((node.id, node.element.roves?)))
    }

    /// The closest element with this name around what is described now.
    pub fn around(&self, name: &str) -> Option<Id> {
        let mut open = self.open.iter().rev().map(|open| &self.nodes[open.node]);
        open.find(|node| node.element.name == name)
            .map(|node| node.id)
    }

    /**
        Moves popups and what is inside them behind everything else, so they are drawn last and
        hit first. They then sit in the window itself. One that opened from another comes later.
    */
    pub fn raise_popups(&mut self) {
        if self.nodes.iter().all(|node| node.element.popup.is_none()) {
            return;
        }
        let mut layers = vec![Vec::new()];
        let mut layer_of = Vec::with_capacity(self.nodes.len());
        for (index, node) in self.nodes.iter().enumerate() {
            let layer = match node.parent {
                Some(_) if node.element.popup.is_some() => {
                    layers.push(Vec::new());
                    layers.len() - 1
                }
                Some(parent) => layer_of[parent],
                None => 0,
            };
            layer_of.push(layer);
            layers[layer].push(index);
        }
        let mut moved_to = vec![0; self.nodes.len()];
        for (new, old) in layers.iter().flatten().enumerate() {
            moved_to[*old] = new;
        }
        let mut old: Vec<Option<Node>> = self.nodes.drain(..).map(Some).collect();
        for (new, index) in layers.iter().flatten().enumerate() {
            let Some(mut node) = old[*index].take() else {
                continue;
            };
            node.end = new + 1;
            node.parent = match node.element.popup {
                Some(_) => node.parent.map(|_| 0),
                None => node.parent.map(|parent| moved_to[parent]),
            };
            self.nodes.push(node);
        }
        for index in (1..self.nodes.len()).rev() {
            if let Some(parent) = self.nodes[index].parent {
                self.nodes[parent].end = self.nodes[parent].end.max(self.nodes[index].end);
            }
        }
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
    use crate::popup::{Anchor, PopupKind};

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
    fn popups_move_behind_everything_else() {
        let popup = |tree: &mut Tree, name: &'static str| {
            let popup = Popup {
                owner: Id::ROOT,
                kind: PopupKind::Menu,
                anchor: Anchor::Window,
                bar: None,
            };
            let element = Element {
                popup: Some(popup),
                ..element(name)
            };
            tree.open(element, None, Rc::new(Theme::dark()));
        };
        let mut tree = Tree::default();
        tree.open(element("window"), None, Rc::new(Theme::dark()));
        tree.open(element("row"), None, Rc::new(Theme::dark()));
        popup(&mut tree, "menu");
        add(&mut tree, "item", None);
        popup(&mut tree, "submenu");
        add(&mut tree, "deep item", None);
        tree.close();
        add(&mut tree, "last item", None);
        tree.close();
        add(&mut tree, "button", None);
        tree.close();
        tree.close();
        tree.raise_popups();
        let shape: Vec<_> = tree
            .nodes
            .iter()
            .map(|node| (node.element.name, node.parent, node.end))
            .collect();
        let expected = [
            ("window", None, 8),
            ("row", Some(0), 3),
            ("button", Some(1), 3),
            ("menu", Some(0), 6),
            ("item", Some(3), 5),
            ("last item", Some(3), 6),
            ("submenu", Some(0), 8),
            ("deep item", Some(6), 8),
        ];
        assert_eq!(shape, expected);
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

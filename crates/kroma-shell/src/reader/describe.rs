//! Puts Kroma's elements into the screen reader library's words, and its requests into Kroma's.

use accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId, Rect, Role as ReaderRole, Toggled, TreeId,
    TreeInfo, TreeUpdate,
};
use kroma_core::engine::Engine;
use kroma_core::id::Id;
use kroma_core::input::Event;
use kroma_core::semantics::{Role, SemanticNode};

/// The whole window as the screen reader library wants it.
pub(super) fn describe(engine: &Engine, title: &str) -> TreeUpdate {
    let elements = engine.semantics();
    let mut nodes: Vec<(NodeId, Node)> = elements
        .iter()
        .map(|element| (node_id(element.id), node(element)))
        .collect();
    // Parents come before their children, and the first element is the window.
    let places: std::collections::HashMap<Id, usize> = elements
        .iter()
        .enumerate()
        .map(|(place, element)| (element.id, place))
        .collect();
    for element in &elements {
        if let Some(parent) = element.parent.and_then(|parent| places.get(&parent)) {
            nodes[*parent].1.push_child(node_id(element.id));
        }
    }
    if let Some((_, window)) = nodes.first_mut() {
        window.set_role(ReaderRole::Window);
        window.set_label(title);
    }
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(node_id(Id::ROOT))),
        tree_id: TreeId::ROOT,
        focus: node_id(engine.focus().unwrap_or(Id::ROOT)),
    }
}

/// What a screen reader's request means to the elements.
pub(super) fn translate(request: &ActionRequest) -> Option<Event> {
    let id = Id::from_number(request.target_node.0);
    match (request.action, &request.data) {
        (Action::Click, _) => Some(Event::Activate(id)),
        (Action::Focus, _) => Some(Event::Focus(id)),
        (Action::ScrollIntoView, _) => Some(Event::Reveal(id)),
        (Action::SetValue, Some(ActionData::NumericValue(value))) => {
            Some(Event::SetValue(id, *value as f32))
        }
        (Action::SetValue, Some(ActionData::Value(text))) => {
            Some(Event::SetText(id, text.as_ref().into()))
        }
        _ => None,
    }
}

fn node_id(id: Id) -> NodeId {
    NodeId(id.number())
}

fn node(element: &SemanticNode) -> Node {
    let mut node = Node::new(match element.role {
        Role::Text => ReaderRole::Label,
        Role::Heading => ReaderRole::Heading,
        Role::Image => ReaderRole::Image,
        Role::Button => ReaderRole::Button,
        Role::Switch => ReaderRole::Switch,
        Role::Slider => ReaderRole::Slider,
        Role::TextField if element.secret => ReaderRole::PasswordInput,
        Role::TextField => ReaderRole::TextInput,
        Role::TextArea => ReaderRole::MultilineTextInput,
        Role::CheckBox => ReaderRole::CheckBox,
        Role::RadioButton => ReaderRole::RadioButton,
        Role::ComboBox => ReaderRole::ComboBox,
        Role::Menu => ReaderRole::Menu,
        Role::MenuItem => ReaderRole::MenuItem,
        Role::MenuBar => ReaderRole::MenuBar,
        Role::Option => ReaderRole::MenuListOption,
        Role::Dialog => ReaderRole::Dialog,
        Role::TabList => ReaderRole::TabList,
        Role::Tab => ReaderRole::Tab,
        Role::Progress => ReaderRole::ProgressIndicator,
        Role::Separator => ReaderRole::Splitter,
        Role::Table => ReaderRole::Table,
        Role::Row => ReaderRole::Row,
        Role::Cell => ReaderRole::Cell,
        Role::ColumnHeader => ReaderRole::ColumnHeader,
        Role::Tree => ReaderRole::Tree,
        Role::TreeItem => ReaderRole::TreeItem,
        Role::Link => ReaderRole::Link,
        // A group, or something newer than this list.
        _ => ReaderRole::GenericContainer,
    });
    let area = element.area;
    node.set_bounds(Rect {
        x0: area.x.into(),
        y0: area.y.into(),
        x1: area.right().into(),
        y1: area.bottom().into(),
    });
    // Plain text carries its words as a value. Everything else is named by them.
    if element.role == Role::Text {
        node.set_value(&*element.label);
    } else if !element.label.is_empty() {
        node.set_label(&*element.label);
    }
    if let Some(text) = &element.text {
        node.set_value(&**text);
        if matches!(element.role, Role::TextField | Role::TextArea) {
            node.add_action(Action::SetValue);
        }
    }
    let is_picked = matches!(
        element.role,
        Role::Tab | Role::Option | Role::TreeItem | Role::Row
    );
    match element.on {
        Some(on) if is_picked => node.set_selected(on),
        Some(on) => node.set_toggled(Toggled::from(on)),
        None => {}
    }
    if let Some(expanded) = element.expanded {
        node.set_expanded(expanded);
    }
    if let Some(tip) = &element.tip {
        node.set_description(&**tip);
    }
    if element.role == Role::Dialog {
        node.set_modal();
    }
    if let Some(value) = element.value {
        node.set_numeric_value(value.now.into());
        node.set_min_numeric_value(value.min.into());
        node.set_max_numeric_value(value.max.into());
        node.add_action(Action::SetValue);
    }
    if element.disabled {
        node.set_disabled();
    }
    node.add_action(Action::ScrollIntoView);
    if element.interactive {
        node.add_action(Action::Focus);
        node.add_action(Action::Click);
    }
    node
}

//! Puts Kroma's elements into the screen reader library's words, and its requests into Kroma's.

use accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId, Rect, Role as ReaderRole, Toggled, TreeId,
    TreeInfo, TreeUpdate,
};
use kroma_core::engine::Engine;
use kroma_core::id::Id;
use kroma_core::input::Event;
use kroma_core::semantics::{Role, SemanticNode};
use kroma_core::typing::Selection;

use super::runs::Runs;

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
    for (place, element) in elements.iter().enumerate() {
        let Some((runs, selection)) = runs(element) else {
            continue;
        };
        let inside = runs.nodes();
        let field = &mut nodes[place].1;
        field.set_children(inside.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        field.set_text_selection(runs.selected(selection));
        field.add_action(Action::SetTextSelection);
        if !runs.is_whole {
            field.clear_value();
        }
        nodes.extend(inside);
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
pub(super) fn translate(request: &ActionRequest, engine: &Engine) -> Option<Event> {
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
        (Action::SetTextSelection, Some(ActionData::SetTextSelection(selected))) => {
            let elements = engine.semantics();
            let element = elements.iter().find(|element| element.id == id)?;
            let (runs, _) = runs(element)?;
            Some(Event::Select(id, runs.selection(selected)?))
        }
        _ => None,
    }
}

/// The text of a field in pieces, and what of it is selected.
fn runs(element: &SemanticNode) -> Option<(Runs<'_>, Selection)> {
    if !matches!(element.role, Role::TextField | Role::TextArea) {
        return None;
    }
    let (text, selection) = (element.text.as_deref()?, element.selection?);
    Some((Runs::new(element.id, text, selection.caret), selection))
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use accesskit::{TextPosition, TextSelection};
    use accesskit_consumer::Tree;
    use kroma_core::builder::Builder;
    use kroma_core::element::Element;
    use kroma_core::engine::Viewport;
    use kroma_core::geometry::{Insets, Size};
    use kroma_core::theme::Theme;
    use kroma_text::Text;

    use super::*;

    const VIEWPORT: Viewport = Viewport {
        size: Size::new(400.0, 300.0),
        scale: 1.0,
        covered: Insets::all(0.0),
    };

    /// A window with one text that has this part of it selected.
    fn window(text: &'static str, selection: Selection) -> Engine {
        let mut engine = Engine::new(Theme::light());
        let mut view = move |ui: &mut Builder| {
            let page = ui.add(Element::new("page", Role::TextArea, "Page"));
            ui.typed(page);
            ui.set_written(page, text.into(), selection);
        };
        engine.frame(&mut view, &mut Text::new(), VIEWPORT, Duration::ZERO);
        engine
    }

    /// The number of the element that the window describes first.
    fn page(engine: &Engine) -> Id {
        engine.semantics()[1].id
    }

    #[test]
    fn a_screen_reader_reads_letters_words_and_lines() {
        let engine = window(
            "one two\nthree\n",
            Selection {
                anchor: 4,
                caret: 7,
            },
        );
        let tree = Tree::new(describe(&engine, "Test"), true);
        let state = tree.state();
        let root = state.root();
        let page = root.children().next().expect("the page is there");
        assert!(page.supports_text_ranges());
        assert_eq!(page.document_range().text(), "one two\nthree\n");
        let selected = page.text_selection().expect("something is selected");
        assert_eq!(selected.text(), "two");
        let caret = page.text_selection_focus().expect("there is a caret");
        // It stands before the line break, so it is still on the first line.
        assert_eq!(caret.to_raw().character_index, 7);
        assert_eq!(
            caret.backward_to_line_start(),
            page.document_range().start()
        );
        assert!(selected.start().is_word_start());
        let next = caret.forward_to_line_start();
        assert_eq!(next.to_raw().character_index, 0);
        assert!(next.is_paragraph_start());
        assert!(next.forward_to_line_start().is_document_end());
    }

    #[test]
    fn an_empty_text_has_a_caret_too() {
        let engine = window("", Selection::at(0));
        let tree = Tree::new(describe(&engine, "Test"), true);
        let root = tree.state().root();
        let page = root.children().next().expect("the page is there");
        let caret = page.text_selection_focus().expect("there is a caret");
        assert!(caret.is_document_start() && caret.is_document_end());
    }

    #[test]
    fn a_screen_reader_moves_the_caret() {
        let engine = window("one\ntwo", Selection::at(0));
        let id = page(&engine);
        let elements = engine.semantics();
        let (runs, _) = runs(&elements[1]).expect("it has text");
        let to = Selection {
            anchor: 5,
            caret: 2,
        };
        let mut request = ActionRequest {
            action: Action::SetTextSelection,
            target_tree: TreeId::ROOT,
            target_node: node_id(id),
            data: Some(ActionData::SetTextSelection(runs.selected(to))),
        };
        assert_eq!(translate(&request, &engine), Some(Event::Select(id, to)));
        // A piece that is gone by now selects nothing.
        let gone = TextPosition {
            node: NodeId(7),
            character_index: 0,
        };
        request.data = Some(ActionData::SetTextSelection(TextSelection {
            anchor: gone,
            focus: gone,
        }));
        assert_eq!(translate(&request, &engine), None);
    }
}

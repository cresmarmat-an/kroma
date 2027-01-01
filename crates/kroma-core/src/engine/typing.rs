//! What typing means for a control that takes it in by itself.

use super::Engine;
use super::editing::Blink;
use crate::id::Id;
use crate::input::{Event, Key, Shortcut, Target};
use crate::typing::Typing;

impl Engine {
    /// The control with the keyboard, if it takes in typing by itself.
    fn typed_into(&self) -> Option<&Target> {
        let focus = self.input.focus()?;
        self.own_typing(focus)
    }

    pub(super) fn own_typing(&self, id: Id) -> Option<&Target> {
        self.targets
            .iter()
            .find(|target| target.id == id && target.types)
    }

    /// What typing goes to now, whether Kroma or the app takes it in.
    pub(super) fn writes_in(&self) -> Option<Id> {
        self.focused_field()
            .or_else(|| self.typed_into().map(|target| target.id))
    }

    /// Whether the control with the keyboard uses the Tab key instead of letting it lead on.
    pub(super) fn keeps_tab(&self) -> bool {
        let focus = self.input.focus();
        let target = self.targets.iter().find(|target| Some(target.id) == focus);
        !self.tab_leaves
            && target.is_some_and(|target| {
                self.tree.nodes[target.node].element.takes_tab && !self.is_read_only(target)
            })
    }

    /**
        Hands an event to the control of the app's own that has the keyboard. It waits only until
        the app's code has run once: if that doesn't ask, the typing is gone.
    */
    pub(super) fn type_with(&mut self, event: Event) -> (bool, Option<Event>) {
        // A screen reader works a control whether it has the keyboard or not.
        match event {
            Event::SetText(id, text) if self.own_typing(id).is_some() => {
                self.type_into(id, Typing::SelectAll);
                self.type_into(id, Typing::Pasted(text));
                return (true, None);
            }
            Event::Select(id, selection) if self.own_typing(id).is_some() => {
                self.type_into(id, Typing::Select(selection));
                return (true, None);
            }
            _ => {}
        }
        let Some(id) = self.typed_into().map(|target| target.id) else {
            return (false, Some(event));
        };
        let typing = match event {
            Event::Key { key: Key::Tab, .. } if !self.keeps_tab() => return (false, Some(event)),
            // A space arrives as typed text too.
            Event::Key { down: false, .. }
            | Event::Key {
                key: Key::Space, ..
            } => return (false, None),
            Event::Key { key, held, .. } => Typing::Key(key, held),
            Event::Typed(text) if text.is_empty() => return (false, None),
            Event::Typed(text) => Typing::Text(text),
            Event::Composing(text, caret) => {
                let was_composing = self.composes.take().is_some();
                if text.is_empty() && !was_composing {
                    return (false, None);
                }
                self.composes = (!text.is_empty()).then_some(id);
                Typing::Composing(text, caret)
            }
            Event::Pasted(text) => Typing::Pasted(text),
            Event::Shortcut(shortcut) => match shortcut {
                Shortcut::SelectAll => Typing::SelectAll,
                Shortcut::Copy => Typing::Copy,
                Shortcut::Cut => Typing::Cut,
                Shortcut::Undo => Typing::Undo,
                Shortcut::Redo => Typing::Redo,
            },
            event => return (false, Some(event)),
        };
        self.type_into(id, typing);
        (true, None)
    }

    /// Ends what a control was composing when the keyboard goes elsewhere, or it would stay there.
    pub(super) fn stop_composing(&mut self) {
        if let Some(id) = self.composes.take() {
            self.type_into(id, Typing::Composing("".into(), None));
        }
    }

    fn type_into(&mut self, id: Id, typing: Typing) {
        // Whoever can't use a mouse has to get out again: Escape, and then Tab.
        self.tab_leaves = matches!(typing, Typing::Key(Key::Escape, _));
        self.news.typed.push((id, typing));
        self.blink = Blink::START;
        self.stale = true;
    }
}

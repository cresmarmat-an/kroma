//! What a text looked like before, for undo and redo.

/// More steps than this are forgotten, oldest first.
const MOST_STEPS: usize = 200;

/// A text at one moment, with its selection.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Moment<S> {
    pub text: String,
    pub selection: S,
}

/// What kind of change was made. Changes of one kind in a row are undone together.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    Typing,
    Deleting,
    /// Something that is always undone by itself, such as pasting.
    Single,
}

#[derive(Debug)]
pub(super) struct History<S> {
    past: Vec<Moment<S>>,
    future: Vec<Moment<S>>,
    last: Option<Kind>,
}

impl<S> Default for History<S> {
    fn default() -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            last: None,
        }
    }
}

impl<S> History<S> {
    /// Remembers how the text was before a change.
    pub fn record(&mut self, kind: Kind, before: impl FnOnce() -> Moment<S>) {
        self.future.clear();
        if kind != Kind::Single && self.last == Some(kind) {
            return;
        }
        self.last = Some(kind);
        self.past.push(before());
        if self.past.len() > MOST_STEPS {
            self.past.remove(0);
        }
    }

    /// Makes the next change a step of its own.
    pub fn pause(&mut self) {
        self.last = None;
    }

    pub fn undo(&mut self, now: impl FnOnce() -> Moment<S>) -> Option<Moment<S>> {
        self.pause();
        let before = self.past.pop()?;
        self.future.push(now());
        Some(before)
    }

    pub fn redo(&mut self, now: impl FnOnce() -> Moment<S>) -> Option<Moment<S>> {
        self.pause();
        let after = self.future.pop()?;
        self.past.push(now());
        Some(after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(text: &str) -> Moment<()> {
        Moment {
            text: text.to_owned(),
            selection: (),
        }
    }

    #[test]
    fn typing_is_one_step_until_something_else_happens() {
        let mut history = History::default();
        history.record(Kind::Typing, || moment(""));
        history.record(Kind::Typing, || moment("a"));
        history.pause();
        history.record(Kind::Typing, || moment("ab"));
        assert_eq!(history.undo(|| moment("abc")), Some(moment("ab")));
        assert_eq!(history.undo(|| moment("ab")), Some(moment("")));
        assert_eq!(history.undo(|| moment("")), None);
        assert_eq!(history.redo(|| moment("")), Some(moment("ab")));
    }

    #[test]
    fn a_new_change_ends_redo_and_old_steps_are_dropped() {
        let mut history = History::default();
        for step in 0..MOST_STEPS + 5 {
            history.record(Kind::Single, || moment(&step.to_string()));
        }
        assert_eq!(history.past.len(), MOST_STEPS);
        history.undo(|| moment("last"));
        history.record(Kind::Single, || moment("other"));
        assert_eq!(history.redo(|| moment("now")), None);
    }
}

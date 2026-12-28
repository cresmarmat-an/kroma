//! What a text looked like before, for undo and redo.

use std::ops::Range;
use std::rc::Rc;

use super::compare::shared_ends;

/// More steps than this are forgotten, oldest first.
const MOST_STEPS: usize = 200;

/// A text at one moment, with its selection.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Moment<S> {
    pub text: Rc<str>,
    pub selection: S,
}

/// A moment as what differs from the text of a known one, so long texts don't fill the memory.
#[derive(Debug)]
struct Step<S> {
    /// The part of the known text that has to go.
    part: Range<usize>,
    /// What was there instead.
    text: Box<str>,
    selection: S,
}

impl<S> Step<S> {
    fn between(known: &str, moment: Moment<S>) -> Self {
        let (head, tail) = shared_ends(known, &moment.text);
        Self {
            part: head..known.len() - tail,
            text: moment.text[head..moment.text.len() - tail].into(),
            selection: moment.selection,
        }
    }

    fn from(self, known: &str) -> Moment<S> {
        let (before, after) = (&known[..self.part.start], &known[self.part.end..]);
        Moment {
            text: [before, &self.text, after].concat().into(),
            selection: self.selection,
        }
    }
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
    /// Each one differs from the moment after it, and the last one from `latest` or from now.
    past: Vec<Step<S>>,
    /// How it was before the changes that are still being made.
    latest: Option<Moment<S>>,
    /// Each one differs from the moment before it, and the last one from now.
    future: Vec<Step<S>>,
    last: Option<Kind>,
}

impl<S> Default for History<S> {
    fn default() -> Self {
        Self {
            past: Vec::new(),
            latest: None,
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
        let before = before();
        if let Some(earlier) = self.latest.take() {
            self.past.push(Step::between(&before.text, earlier));
        }
        self.latest = Some(before);
        if self.past.len() >= MOST_STEPS {
            self.past.remove(0);
        }
    }

    /// Makes the next change a step of its own.
    pub fn pause(&mut self) {
        self.last = None;
    }

    pub fn undo(&mut self, now: Moment<S>) -> Option<Moment<S>> {
        self.pause();
        let latest = self.latest.take();
        let before = latest.or_else(|| Some(self.past.pop()?.from(&now.text)))?;
        self.future.push(Step::between(&before.text, now));
        Some(before)
    }

    pub fn redo(&mut self, now: Moment<S>) -> Option<Moment<S>> {
        self.pause();
        // Whatever can be done again was undone, so `latest` is empty here.
        let after = self.future.pop()?.from(&now.text);
        self.past.push(Step::between(&after.text, now));
        Some(after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(text: &str) -> Moment<()> {
        Moment {
            text: text.into(),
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
        assert_eq!(history.undo(moment("abc")), Some(moment("ab")));
        assert_eq!(history.undo(moment("ab")), Some(moment("")));
        assert_eq!(history.undo(moment("")), None);
        assert_eq!(history.redo(moment("")), Some(moment("ab")));
    }

    #[test]
    fn a_new_change_ends_redo_and_old_steps_are_dropped() {
        let mut history = History::default();
        for step in 0..MOST_STEPS + 5 {
            history.record(Kind::Single, || moment(&step.to_string()));
        }
        assert_eq!(history.past.len() + 1, MOST_STEPS);
        history.undo(moment("last"));
        history.record(Kind::Single, || moment("other"));
        assert_eq!(history.redo(moment("now")), None);
    }

    #[test]
    fn long_texts_come_back_as_they_were() {
        let mut texts = vec!["a line é\n".repeat(500)];
        for (at, new) in [(0, "x"), (900, "déjà"), (3000, ""), (4000, "\n")] {
            let mut text = texts.last().expect("there is one").clone();
            let at = text.floor_char_boundary(at);
            let end = text.floor_char_boundary(at + 7);
            text.replace_range(at..end, new);
            texts.push(text);
        }
        let mut history = History::default();
        for text in &texts[..4] {
            history.record(Kind::Single, || moment(text));
        }
        let kept: usize = history.past.iter().map(|step| step.text.len()).sum();
        assert!(kept < 1000, "only differences are kept, not {kept} bytes");
        let mut now = moment(&texts[4]);
        for text in texts[..4].iter().rev() {
            now = history.undo(now).expect("there is more");
            assert_eq!(*now.text, **text);
        }
        assert_eq!(history.undo(now.clone()), None);
        for text in &texts[1..] {
            now = history.redo(now).expect("there is more");
            assert_eq!(*now.text, **text);
        }
        now = history.undo(now).expect("there is more");
        assert_eq!(*now.text, *texts[3]);
    }
}

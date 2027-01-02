//! The text fields of a window, and how the last frame drew them.

use std::rc::Rc;

use super::{Caret, Edit, Editor, Manner, Outcome, Page, Shown};
use crate::geometry::Point;
use crate::hash::FastMap;
use crate::id::Id;
use crate::text::TextSpec;
use crate::typing::Selection;

#[derive(Default)]
struct Field {
    editor: Editor,
    /// What was typed, if the app hasn't taken it in as it is.
    draft: Option<String>,
    /// The font the line was drawn in. Clicks are measured in the same one.
    font: Option<TextSpec>,
    /// The width that long lines were broken at, if they were.
    width: Option<f32>,
    /// Where the text starts, measured from the top left corner of the field.
    start: Point,
    /// How far a line that is too long has moved to the left.
    moved: f32,
    /// Whether the caret has to be scrolled into view.
    follows: bool,
    /// Whether the app wants Enter to send the text, as long as it keeps saying so.
    enter_sends: bool,
    /// Whether the app wants the text to stay as it is, as long as it keeps saying so.
    read_only: bool,
    /// Whether the app wants its own changes to be undone too, as long as it keeps saying so.
    undoable: bool,
    /// Whether the app selected what is selected, and nothing happened in the field since.
    told: bool,
    /// Whether this frame describes the field.
    described: bool,
}

/// Remembers every text field on screen.
#[derive(Default)]
pub(crate) struct Editors {
    fields: FastMap<Id, Field>,
    /// Text on its way to the clipboard.
    pub copied: Option<String>,
    /// Whether a text changed or was sent while the app's code ran, so what came before is old.
    acted: bool,
}

impl Editors {
    pub fn wait(&mut self, id: Id, edit: Edit) {
        let field = self.fields.entry(id).or_default();
        field.told = false;
        field.editor.wait(edit);
    }

    pub fn draft(&self, id: Id) -> Option<&str> {
        self.fields.get(&id)?.draft.as_deref()
    }

    pub fn keep_draft(&mut self, id: Id, draft: Option<String>) {
        if let Some(field) = self.fields.get_mut(&id) {
            field.draft = draft;
        }
    }

    /// Lets Enter send a text with many lines, until the app's code runs again.
    pub fn send_on_enter(&mut self, id: Id, sends: bool) {
        self.fields.entry(id).or_default().enter_sends = sends;
    }

    pub fn sends_on_enter(&self, id: Id) -> bool {
        self.fields.get(&id).is_some_and(|field| field.enter_sends)
    }

    /// Keeps a text as it is, until the app's code runs again.
    pub fn protect(&mut self, id: Id, read_only: bool) {
        self.fields.entry(id).or_default().read_only = read_only;
    }

    /// Lets the user take back changes by the app, until the app's code runs again.
    pub fn keep_undo(&mut self, id: Id, undoable: bool) {
        self.fields.entry(id).or_default().undoable = undoable;
    }

    /// Selects something for the app, and says what is selected then: the anchor, and the caret.
    pub fn select(&mut self, id: Id, part: Selection) -> (usize, Caret) {
        let field = self.fields.entry(id).or_default();
        field.editor.select(part);
        field.told = true;
        field.follows = true;
        field.editor.selection()
    }

    /// Whether what is selected in a field is what the app selected last.
    pub fn was_told(&self, id: Id) -> bool {
        self.fields.get(&id).is_some_and(|field| field.told)
    }

    pub fn rest(&mut self, id: Id) {
        if let Some(field) = self.fields.get_mut(&id) {
            field.editor.rest();
        }
    }

    pub fn is_held(&self, id: Id) -> bool {
        self.fields
            .get(&id)
            .is_some_and(|field| field.editor.is_held())
    }

    /// Lets go of the text that the mouse was selecting.
    pub fn let_go(&mut self) {
        for field in self.fields.values_mut() {
            field.editor.let_go();
        }
    }

    pub fn start(&self, id: Id) -> Point {
        self.fields
            .get(&id)
            .map_or_else(Point::default, |field| field.start)
    }

    /// Whether the caret of a field has moved since the last call, so it has to be shown.
    pub fn take_follows(&mut self, id: Id) -> bool {
        let field = self.fields.get_mut(&id);
        field.is_some_and(|field| std::mem::take(&mut field.follows))
    }

    /// Does what has been waiting for a field, and says what it shows then.
    pub fn work(
        &mut self,
        id: Id,
        text: &mut String,
        manner: Manner,
        font: TextSpec,
        measure: &mut dyn FnMut(&TextSpec, Option<f32>) -> Rc<Page>,
    ) -> (Outcome, Shown) {
        let field = self.fields.entry(id).or_default();
        field.described = true;
        let manner = Manner {
            enter_sends: std::mem::take(&mut field.enter_sends),
            read_only: manner.read_only || std::mem::take(&mut field.read_only),
            undoable: std::mem::take(&mut field.undoable),
            ..manner
        };
        let font = field.font.clone().unwrap_or(font);
        let width = field.width;
        let mut outcome = field.editor.work(text, manner, &mut |text| {
            let spec = TextSpec {
                text,
                ..font.clone()
            };
            measure(&spec, width)
        });
        field.follows |= outcome.moved;
        self.acted |= outcome.changed || outcome.submitted;
        if let Some(copied) = outcome.copied.take() {
            self.copied = Some(copied);
        }
        (outcome, field.editor.shown(text, manner))
    }

    /// Whether a text changed or was sent since the last call.
    pub fn take_acted(&mut self) -> bool {
        std::mem::take(&mut self.acted)
    }

    /// Forgets fields that are no longer on screen.
    pub fn forget_missing(&mut self) {
        self.fields
            .retain(|_, field| std::mem::take(&mut field.described));
    }

    /**
        Notes where a single line is drawn, and moves it so that its caret shows if it is too long.
        Returns how far. `start` is the space left of the text and above it, and `caret` is
        nothing in a field without one.
    */
    pub fn place(
        &mut self,
        id: Id,
        font: &TextSpec,
        start: Point,
        width: f32,
        caret: Option<(f32, f32)>,
    ) -> f32 {
        let field = self.fields.entry(id).or_default();
        field.moved = match caret {
            Some((caret, length)) => field
                .moved
                .min((length - width).max(0.0))
                .clamp((caret - width).max(0.0), caret.max(0.0)),
            None => 0.0,
        };
        field.start = Point::new(start.x - field.moved, start.y);
        field.width = None;
        if field.font.as_ref() != Some(font) {
            field.font = Some(font.clone());
        }
        field.moved
    }

    /// Notes where a text with many lines is drawn, and how long its rows may get.
    pub fn place_page(&mut self, id: Id, font: &TextSpec, start: Point, width: f32) {
        let field = self.fields.entry(id).or_default();
        field.start = start;
        field.width = Some(width);
        if field.font.as_ref() != Some(font) {
            field.font = Some(font.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_moves_only_as_far_as_its_caret_needs() {
        let mut editors = Editors::default();
        let font = TextSpec {
            text: "".into(),
            family: "".into(),
            size: 14.0,
            weight: 400.0,
            italic: false,
            joined: true,
            pieces: Rc::default(),
        };
        let start = Point::new(8.0, 4.0);
        let mut place = |caret| editors.place(Id::ROOT, &font, start, 100.0, caret);
        assert_eq!(place(Some((250.0, 250.0))), 150.0);
        assert_eq!(place(Some((180.0, 250.0))), 150.0);
        assert_eq!(place(Some((120.0, 250.0))), 120.0);
        // Erasing at the end pulls the line back.
        assert_eq!(place(Some((130.0, 130.0))), 30.0);
        assert_eq!(place(Some((0.0, 0.0))), 0.0);
        assert_eq!(place(None), 0.0);
        assert_eq!(editors.start(Id::ROOT), start);
    }
}

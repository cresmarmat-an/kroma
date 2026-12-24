use super::line::tests::line;
use super::*;

/// A text field without a window. Every letter is ten pixels wide.
#[derive(Default)]
struct Field {
    editor: Editor,
    text: String,
    secret: bool,
}

impl Field {
    fn with(text: &str) -> Self {
        let mut field = Self {
            text: text.to_owned(),
            ..Self::default()
        };
        field.work(&[]);
        field
    }

    fn work(&mut self, edits: &[Edit]) -> Outcome {
        for edit in edits {
            self.editor.wait(edit.clone());
        }
        self.editor
            .work(&mut self.text, self.secret, &mut |text| Rc::new(line(text)))
    }

    fn type_letters(&mut self, text: &str) {
        for letter in text.chars() {
            self.work(&[Edit::Type(letter.to_string().into())]);
        }
    }

    fn shown(&self) -> Shown {
        self.editor.shown(&self.text, self.secret)
    }
}

const BACKSPACE: Edit = Edit::Erase {
    forward: false,
    word: false,
};

fn go(to: Goal, select: bool) -> Edit {
    Edit::Go { to, select }
}

fn press(x: f32, grain: Grain) -> Edit {
    Edit::Press {
        x,
        grain,
        select: false,
    }
}

#[test]
fn typing_and_erasing_happen_at_the_caret() {
    let mut field = Field::with("hllo");
    field.work(&[go(Goal::Start, false), go(Goal::Right, false)]);
    assert!(field.work(&[Edit::Type("e".into())]).changed);
    assert_eq!(field.text, "hello");
    field.work(&[BACKSPACE, BACKSPACE, BACKSPACE]);
    assert_eq!(field.text, "llo");
    let erase = Edit::Erase {
        forward: true,
        word: true,
    };
    field.work(&[erase]);
    assert_eq!(field.text, "");
    assert!(!field.work(&[BACKSPACE]).changed);
}

#[test]
fn typed_letters_replace_the_selection() {
    let mut field = Field::with("one two");
    field.work(&[go(Goal::PreviousWord, true), Edit::Type("2".into())]);
    assert_eq!(field.text, "one 2");
    field.work(&[Edit::SelectAll, Edit::Paste("a\r\nb\tc\u{7}\n".into())]);
    assert_eq!(field.text, "a b c");
}

#[test]
fn an_arrow_leaves_a_selection_on_its_own_side() {
    let mut field = Field::with("hello");
    for (arrow, expected) in [(Goal::Left, 0), (Goal::Right, 5)] {
        field.work(&[Edit::SelectAll, go(arrow, false)]);
        assert_eq!(field.shown().caret.index, expected);
        assert!(field.shown().selected.is_empty());
    }
}

#[test]
fn clicks_select_letters_words_and_everything() {
    let mut field = Field::with("one two six");
    field.work(&[press(41.0, Grain::Letter), Edit::Pull { x: 61.0 }]);
    assert_eq!(field.shown().selected, 4..6);
    field.work(&[press(55.0, Grain::Word)]);
    assert_eq!(field.shown().selected, 4..7);
    field.work(&[Edit::Pull { x: 85.0 }]);
    assert_eq!(field.shown().selected, 4..11);
    field.work(&[Edit::Pull { x: 5.0 }]);
    assert_eq!(field.shown().selected, 0..7);
    field.work(&[press(5.0, Grain::All)]);
    assert_eq!(field.shown().selected, 0..11);
    let extend = Edit::Press {
        x: 30.0,
        grain: Grain::Letter,
        select: true,
    };
    field.work(&[go(Goal::Start, false), extend]);
    assert_eq!(field.shown().selected, 0..3);
}

#[test]
fn undo_goes_back_word_by_word() {
    let mut field = Field::default();
    field.type_letters("one two");
    field.work(&[Edit::Undo]);
    assert_eq!(field.text, "one ");
    field.work(&[Edit::Undo, Edit::Undo]);
    assert_eq!(field.text, "");
    field.work(&[Edit::Redo, Edit::Redo, Edit::Redo]);
    assert_eq!(field.text, "one two");
    field.work(&[Edit::SelectAll, Edit::Cut, Edit::Undo]);
    assert_eq!(field.text, "one two");
    assert_eq!(field.shown().selected, 0..7);
}

#[test]
fn only_a_selection_is_copied() {
    let mut field = Field::with("héllo");
    assert_eq!(field.work(&[Edit::Copy]).copied, None);
    let copied = field.work(&[Edit::SelectAll, Edit::Copy]).copied;
    assert_eq!(copied.as_deref(), Some("héllo"));
    let cut = field.work(&[Edit::Cut]);
    assert_eq!((cut.copied.as_deref(), cut.changed), (Some("héllo"), true));
    assert_eq!(field.text, "");
}

#[test]
fn a_secret_shows_dots_and_is_never_copied() {
    let mut field = Field::with("pä ss");
    field.secret = true;
    assert_eq!(&*field.shown().text, "•••••");
    assert_eq!(field.work(&[Edit::SelectAll, Edit::Copy]).copied, None);
    field.work(&[press(21.0, Grain::Letter), BACKSPACE]);
    assert_eq!(field.text, "p ss");
    field.work(&[press(1.0, Grain::Word)]);
    assert_eq!(field.shown().selected, 0..12);
}

#[test]
fn composed_letters_show_before_they_count() {
    let mut field = Field::with("ab");
    field.work(&[go(Goal::Left, false), Edit::Compose("ni".into(), Some(1))]);
    let shown = field.shown();
    assert_eq!((&*shown.text, field.text.as_str()), ("anib", "ab"));
    assert_eq!((shown.composing, shown.caret.index), (1..3, 2));
    field.work(&[Edit::Compose("".into(), None), Edit::Type("你".into())]);
    assert_eq!(field.text, "a你b");
    assert!(field.shown().composing.is_empty());
}

#[test]
fn a_text_the_app_changed_keeps_a_valid_caret() {
    let mut field = Field::with("hello");
    field.work(&[go(Goal::Left, false)]);
    field.text = "hé".to_owned();
    field.work(&[Edit::Type("!".into())]);
    assert_eq!(field.text, "hé!");
    field.text.clear();
    field.type_letters("next");
    assert_eq!(field.text, "next");
}

#[test]
fn enter_only_reports_and_a_reader_can_replace_everything() {
    let mut field = Field::with("old");
    let outcome = field.work(&[Edit::Submit]);
    assert!(outcome.submitted && !outcome.changed);
    field.work(&[Edit::Replace("new text".into())]);
    assert_eq!(field.text, "new text");
}

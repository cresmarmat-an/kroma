use super::line::tests::line;
use super::*;

/// A text field without a window. Every letter is ten pixels wide.
#[derive(Default)]
struct Field {
    editor: Editor,
    text: String,
    manner: Manner,
    /// How many letters fit on a row.
    wraps_at: Option<usize>,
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
        self.editor.work(&mut self.text, self.manner, &mut |text| {
            let wraps_at = self.wraps_at;
            Rc::new(Page::new(&text, wraps_at.is_some(), &mut |paragraph, _| {
                Rc::new(wrapped(paragraph, wraps_at.unwrap_or(usize::MAX)))
            }))
        })
    }

    fn type_letters(&mut self, text: &str) {
        for letter in text.chars() {
            self.work(&[Edit::Type(letter.to_string().into())]);
        }
    }

    fn shown(&self) -> Shown {
        self.editor.shown(&self.text, self.manner)
    }
}

/// A line that goes on below after so many letters.
fn wrapped(text: &str, most: usize) -> Vec<TextLine> {
    let whole = line(text);
    if whole.clusters.is_empty() {
        return vec![whole];
    }
    let rows = whole.clusters.chunks(most).map(|clusters| {
        let left = clusters[0].x;
        let moved = |cluster: &Cluster| Cluster {
            x: cluster.x - left,
            ..cluster.clone()
        };
        TextLine {
            clusters: clusters.iter().map(moved).collect(),
            height: whole.height,
            baseline: whole.baseline,
        }
    });
    rows.collect()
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
        at: Point::new(x, 0.0),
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
    field.work(&[
        press(41.0, Grain::Letter),
        Edit::Pull {
            at: Point::new(61.0, 0.0),
        },
    ]);
    assert_eq!(field.shown().selected, 4..6);
    field.work(&[press(55.0, Grain::Word)]);
    assert_eq!(field.shown().selected, 4..7);
    field.work(&[Edit::Pull {
        at: Point::new(85.0, 0.0),
    }]);
    assert_eq!(field.shown().selected, 4..11);
    field.work(&[Edit::Pull {
        at: Point::new(5.0, 0.0),
    }]);
    assert_eq!(field.shown().selected, 0..7);
    field.work(&[press(5.0, Grain::All)]);
    assert_eq!(field.shown().selected, 0..11);
    let extend = Edit::Press {
        at: Point::new(30.0, 0.0),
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
    field.manner.secret = true;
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
    let outcome = field.work(&[Edit::Submit { shift: false }]);
    assert!(outcome.submitted && !outcome.changed);
    field.work(&[Edit::Replace("new text".into())]);
    assert_eq!(field.text, "new text");
}

/// A text with several lines, of which none has more than five letters.
fn page(text: &str) -> Field {
    let mut field = Field {
        text: text.to_owned(),
        manner: Manner {
            many_lines: true,
            ..Manner::default()
        },
        wraps_at: Some(5),
        ..Field::default()
    };
    field.work(&[]);
    field
}

#[test]
fn enter_and_pasting_make_lines_where_there_can_be_several() {
    let mut field = page("one");
    field.work(&[
        Edit::Submit { shift: false },
        Edit::Paste("two\r\n\tthree".into()),
    ]);
    assert_eq!(field.text, "one\ntwo\n    three");
    field.work(&[Edit::Undo, Edit::Undo]);
    assert_eq!(field.text, "one");
}

#[test]
fn up_and_down_keep_to_their_column() {
    let mut field = page("four\na\nlongerline");
    let mut seen = Vec::new();
    for to in [Goal::Up, Goal::Up, Goal::Up, Goal::Up] {
        field.work(&[go(to, false)]);
        seen.push(field.shown().caret.index);
    }
    // The last row ends at its fifth letter, the one above as well. The others are shorter.
    assert_eq!(seen, [12, 6, 4, 0]);
    field.work(&[go(Goal::Down, false)]);
    assert_eq!(field.shown().caret.index, 6);
}

#[test]
fn the_caret_crosses_line_breaks_and_goes_on_below() {
    let mut field = page("ab\n\nlongerline");
    field.work(&[go(Goal::Start, false)]);
    let mut seen = Vec::new();
    for _ in 0..12 {
        field.work(&[go(Goal::Right, false)]);
        seen.push(field.shown().caret.index);
    }
    assert_eq!(seen, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    for expected in (0..12).rev() {
        field.work(&[go(Goal::Left, false)]);
        assert_eq!(field.shown().caret.index, expected);
    }
}

#[test]
fn home_and_end_stay_on_the_row_the_user_sees() {
    let mut field = page("longerline");
    field.work(&[go(Goal::RowStart, false)]);
    assert_eq!(field.shown().caret.index, 5);
    field.work(&[go(Goal::Left, false), go(Goal::RowEnd, false)]);
    let caret = field.shown().caret;
    assert_eq!((caret.index, caret.after_letter), (5, true));
    field.work(&[Edit::Type("!".into())]);
    assert_eq!(field.text, "longe!rline");
}

#[test]
fn erasing_joins_lines_and_three_clicks_take_one() {
    let mut field = page("one\ntwo");
    let click = |y: f32, grain| Edit::Press {
        at: Point::new(1.0, y),
        grain,
        select: false,
    };
    field.work(&[click(25.0, Grain::Letter), BACKSPACE]);
    assert_eq!(field.text, "onetwo");
    field.work(&[Edit::Undo, click(25.0, Grain::All)]);
    assert_eq!(field.shown().selected, 4..7);
}

//! Text whose parts look different, and text that can be selected.

use std::ops::Range;
use std::rc::Rc;

use kroma_core::color::Color;
use kroma_core::cursor::Cursor;
use kroma_core::element::Element;
use kroma_core::geometry::Point;
use kroma_core::input::Sense;
use kroma_core::layout::BoxLayout;
use kroma_core::look::{PartLook, text_look};
use kroma_core::rich::{Highlighter, Paint, Part, Rich};
use kroma_core::semantics::Role;
use kroma_core::style::Style;
use kroma_core::text::Piece;

use super::Response;
use crate::Ui;

/// A part of a text that looks in its own way: see [`Ui::rich_text`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    words: String,
    piece: Piece,
    paint: Paint,
    opens: Option<Opens>,
}

/// What a click on a span does.
#[derive(Clone, Debug, PartialEq)]
enum Opens {
    Address(String),
    /// Only the app knows.
    Something,
}

impl Span {
    /// Words that look like the text around them, until you say otherwise.
    pub fn new(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            ..Self::default()
        }
    }

    /// Sets the color of the letters.
    pub fn color(mut self, color: Color) -> Self {
        self.paint.color = Some(color);
        self
    }

    /// Fills what lies behind the words, as for a piece of code in a sentence.
    pub fn fill(mut self, color: Color) -> Self {
        self.paint.fill = Some(color);
        self
    }

    /// Sets how thick the letters are. 400 is normal and 700 is bold.
    pub fn font_weight(mut self, weight: f32) -> Self {
        self.piece.weight = Some(weight);
        self
    }

    /// Sets the size of the letters.
    pub fn font_size(mut self, size: f32) -> Self {
        self.piece.size = Some(size);
        self
    }

    /// Sets the font family.
    pub fn font(mut self, family: impl Into<Rc<str>>) -> Self {
        self.piece.family = Some(family.into());
        self
    }

    /// Makes the letters lean to the right.
    pub fn italic(mut self) -> Self {
        self.piece.italic = Some(true);
        self
    }

    /// Draws a line under the words.
    pub fn underlined(mut self) -> Self {
        self.paint.underlined = true;
        self
    }

    /// Draws a line through the words.
    pub fn crossed_out(mut self) -> Self {
        self.paint.crossed_out = true;
        self
    }

    /**
        Opens an address in the browser or the mail program when the words are clicked. Only https,
        http and mailto addresses are opened.
    */
    pub fn link(mut self, address: impl Into<String>) -> Self {
        self.opens = Some(Opens::Address(address.into()));
        self
    }

    /// Makes the words a link that means something to your app: see [`Response::clicked_span`].
    pub fn clickable(mut self) -> Self {
        self.opens = Some(Opens::Something);
        self
    }
}

impl From<&str> for Span {
    fn from(words: &str) -> Self {
        Self::new(words)
    }
}

impl From<String> for Span {
    fn from(words: String) -> Self {
        Self::new(words)
    }
}

impl<'b> Ui<'_, 'b> {
    /**
        Adds a text whose parts can look different. It wraps as one text does:

        ```no_run
        # use kroma::{MONOSPACE_FONT, Span};
        # kroma::run("Read me", |ui| {
        let gray = ui.theme().outline;
        ui.rich_text([
            Span::new("Run "),
            Span::new("cargo add").font(MONOSPACE_FONT).fill(gray),
            Span::new(" first. "),
            Span::new("It has to be a new version.").font_weight(700.0),
            Span::new(" More is in "),
            Span::new("the book").link("https://doc.rust-lang.org/cargo/"),
        ]);
        # });
        ```
    */
    pub fn rich_text(
        &mut self,
        spans: impl IntoIterator<Item = impl Into<Span>>,
    ) -> Response<'_, 'b> {
        let theme = self.theme();
        let (color, accent) = (theme.text, theme.accent);
        let mut words = String::new();
        let (mut pieces, mut paints, mut links) = (Vec::new(), Vec::new(), Vec::new());
        for (number, span) in spans.into_iter().map(Into::into).enumerate() {
            let start = words.len();
            words.push_str(&span.words);
            let bytes = start..words.len();
            let mut paint = span.paint;
            if let Some(opens) = span.opens {
                let color = *paint.color.get_or_insert(accent);
                links.push((number, bytes.clone(), opens, color));
            }
            paints.push(paint);
            pieces.push(Piece {
                bytes,
                ..span.piece
            });
        }
        let label = words.as_str();
        let text = Element {
            style: Style::new().text(color),
            look: Rc::new(text_look),
            fits_label: true,
            rich: Some(Rc::new(Rich {
                pieces: pieces.into(),
                paints,
            })),
            ..Element::new("rich_text", Role::Text, label)
        };
        let mut clicked = None;
        let element = self.builder.nest(text, |builder| {
            for (number, bytes, opens, color) in links {
                let element = builder.add(link(&label[bytes.clone()], bytes, color));
                if let Opens::Address(address) = &opens {
                    builder.set_tip(element, address);
                }
                if builder.interaction(element).clicks > 0 {
                    clicked = Some((number, opens));
                }
            }
        });
        if self.builder.is_on_one_line() {
            self.builder.set_one_line(element);
        }
        if let Some((number, opens)) = clicked {
            self.builder.set_clicked_part(element, number);
            if let Opens::Address(address) = opens {
                self.open_address(&address);
            }
        }
        Response {
            builder: self.builder,
            element,
        }
    }
}

/// Lies on the words of a link and takes the clicks.
fn link(words: &str, bytes: Range<usize>, color: Color) -> Element {
    Element {
        layout: BoxLayout {
            place: Some(Point::default()),
            ..BoxLayout::default()
        },
        style: Style::new().text(color).radius(2.0),
        look: Rc::new(PartLook),
        part: Some(Part::new(bytes)),
        sense: Sense::Click,
        cursor: Some(Cursor::Hand),
        ..Element::new("link", Role::Link, words)
    }
}

impl Response<'_, '_> {
    /**
        Lets the user select the words of a text with the mouse and copy them with Ctrl+C. Two
        clicks select a word, and three a paragraph. A selection stays in one text, so put what
        belongs together in one. For a long log, a [`Ui::text_area`] that is
        [`read_only`](Self::read_only) is faster.
    */
    pub fn selectable(self, selectable: bool) -> Self {
        self.builder.set_selectable(self.element, selectable);
        self
    }

    /// The number of the span in a [`Ui::rich_text`] that was just clicked, if it is a link.
    pub fn clicked_span(&self) -> Option<usize> {
        self.builder.clicked_part(self.element)
    }

    /**
        Colors parts of a [`Ui::text_area`], as an editor for code does. `colors` gets the number of
        a line, counted from 0, and what is on it. It gives the parts of it that have a color of
        their own, in bytes. It is asked again whenever the line is drawn, and only for lines that
        show, so a long text is no problem:

        ```no_run
        # let mut code = String::new();
        # kroma::run("Code", move |ui| {
        let quiet = ui.theme().text_quiet;
        ui.text_area("Code", &mut code)
            .highlight(move |_, line| match line.find("//") {
                Some(start) => vec![(start..line.len(), quiet)],
                None => Vec::new(),
            });
        # });
        ```
    */
    pub fn highlight(
        self,
        colors: impl Fn(usize, &str) -> Vec<(Range<usize>, Color)> + 'static,
    ) -> Self {
        let highlighter = Highlighter::new(colors);
        self.builder.set_highlighter(self.element, highlighter);
        self
    }

    /// Lets the user read, select and copy what is in a text field, but not change it.
    pub fn read_only(self, read_only: bool) -> Self {
        self.builder.set_read_only(self.element, read_only);
        self
    }
}

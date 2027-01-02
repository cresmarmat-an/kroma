//! Text that was measured without drawing it.

use std::ops::Range;
use std::rc::Rc;

use crate::builder::Builder;
use crate::edit::{Caret, Page};
use crate::element::NORMAL_WEIGHT;
use crate::geometry::{Area, Point, Size};
use crate::style::Style;
use crate::text::TextSpec;

/**
    How large a text is and where its letters are, for code of the app that has to know before
    anything is drawn. Places are in logical pixels from the text's top left corner, and letters
    are counted in bytes, as in a [`str`].
*/
#[derive(Clone, Debug)]
pub struct Measured {
    text: Rc<str>,
    page: Rc<Page>,
}

impl Measured {
    /// How much room the text takes.
    pub fn size(&self) -> Size {
        Size::new(self.page.width(), self.page.height())
    }

    /// The place between two letters that is closest to a point, such as one that was clicked.
    pub fn index_at(&self, point: impl Into<Point>) -> usize {
        self.page.caret_at(point.into()).index
    }

    /// Where a caret stands before the letter that starts at `index`. It has no width.
    pub fn caret(&self, index: usize) -> Area {
        let index = self.text.floor_char_boundary(index);
        self.page.caret_area(Caret {
            index,
            after_letter: false,
        })
    }

    /// What a part of the text covers, with an area for each line it is on.
    pub fn areas(&self, part: Range<usize>) -> Vec<Area> {
        let inside = |index| self.text.floor_char_boundary(index);
        let part = inside(part.start)..inside(part.end);
        let stretches = self.page.stretches(&part).into_iter();
        stretches.map(|stretch| stretch.area).collect()
    }
}

impl Builder<'_> {
    /// Measures a text in the font of a style. Lines longer than `width` go on below, if it is
    /// given.
    pub fn measure_text(&mut self, text: &str, style: &Style, width: Option<f32>) -> Measured {
        let text: Rc<str> = text.into();
        let family = style.font.as_ref().unwrap_or(&self.theme.font);
        let spec = TextSpec {
            text: text.clone(),
            family: family.clone(),
            size: style.font_size.unwrap_or(self.theme.font_size),
            weight: style.font_weight.unwrap_or(NORMAL_WEIGHT),
            italic: style.italic.unwrap_or(false),
            joined: style.ligatures.unwrap_or(true),
            pieces: Rc::default(),
        };
        // Without a width, only the line breaks in the text itself count.
        let width = Some(width.unwrap_or(f32::MAX));
        let page = self.text.page(self.engine, &spec, width);
        Measured { text, page }
    }
}

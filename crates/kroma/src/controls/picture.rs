//! A picture.

use std::rc::Rc;

use kroma_core::element::Element;
use kroma_core::image::Image;
use kroma_core::layout::BoxLayout;
use kroma_core::look::State;
use kroma_core::paint::Painter;
use kroma_core::semantics::Role;

use super::{Response, blank};
use crate::Ui;

impl<'b> Ui<'_, 'b> {
    /**
        Adds a picture, one image pixel to one logical pixel unless it gets another size. The
        description is what a screen reader says.
    */
    pub fn image(&mut self, image: &Image, description: impl AsRef<str>) -> Response<'_, 'b> {
        let shown = image.clone();
        let look = move |paint: &mut Painter, state: &State| {
            paint.image(state.area, &shown, state.style.radius);
        };
        let layout = BoxLayout {
            width: (image.width() as f32).into(),
            height: (image.height() as f32).into(),
            ..BoxLayout::default()
        };
        let element = self.builder.add(Element {
            layout,
            look: Rc::new(look),
            ..blank("image", Role::Image, description.as_ref())
        });
        Response {
            builder: self.builder,
            element,
        }
    }
}

//! Dragging something from one place in the window and dropping it on another.

use kroma_core::builder::{Builder, ElementRef};
use kroma_core::geometry::Point;

use super::{Container, Response};

/// What happens where things can be dropped: see [`Container::drop_target`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct DropZone<T> {
    /// Where the mouse holds something over it that fits, from its top left corner.
    pub over: Option<Point>,
    /// What the user has just dropped, and where.
    pub dropped: Option<(T, Point)>,
}

impl<T: Clone + 'static> DropZone<T> {
    fn of(builder: &mut Builder, element: ElementRef) -> Self {
        Self {
            over: builder.set_accepts::<T>(element),
            dropped: builder.landed(element),
        }
    }
}

impl Response<'_, '_> {
    /**
        Lets the user drag what this stands for with the mouse and drop it somewhere that takes the
        same type: see [`Container::drop_target`]. Its label follows the mouse on the way, and
        Escape calls it off. `payload` is only called when the user begins.

        The keyboard and fingers can't do this, so offer another way too, such as a menu.
    */
    pub fn drag_source<T: 'static>(self, payload: impl FnOnce() -> T) -> Self {
        self.builder.set_carries(self.element, payload);
        self
    }

    /// Lets the user drop things of one type on it. It works like [`Container::drop_target`].
    pub fn drop_target<T: Clone + 'static>(&mut self) -> DropZone<T> {
        DropZone::of(self.builder, self.element)
    }
}

impl Container<'_, '_> {
    /**
        Lets the user drop things of one type on the container, wherever in it that is:

        ```no_run
        # use kroma::Style;
        # let mut basket: Vec<&'static str> = Vec::new();
        # kroma::run("Shop", move |ui| {
        ui.button("Apple").drag_source(|| "Apple");
        let accent = ui.theme().accent;
        let mut area = ui.card(|ui| {
            for fruit in &basket {
                ui.text(fruit);
            }
        });
        let zone = area.drop_target::<&'static str>();
        if zone.over.is_some() {
            area.style(Style::new().border(2.0, accent));
        }
        if let Some((fruit, _)) = zone.dropped {
            basket.push(fruit);
        }
        # });
        ```
    */
    pub fn drop_target<T: Clone + 'static>(&mut self) -> DropZone<T> {
        DropZone::of(self.builder, self.element)
    }
}

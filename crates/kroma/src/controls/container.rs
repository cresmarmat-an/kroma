//! Things that hold and arrange other things.

use kroma_core::builder::{Builder, ElementRef};
use kroma_core::element::Element;
use kroma_core::geometry::{Insets, Point, Size};
use kroma_core::input::Sense;
use kroma_core::layout::{Align, BoxLayout, Direction, Justify, Length};
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use crate::Ui;

/// A row, column or card that was just added.
pub struct Container<'a, 'b> {
    pub(super) builder: &'a mut Builder<'b>,
    pub(super) element: ElementRef,
}

impl<'b> Ui<'_, 'b> {
    /// Puts things side by side, centered on each other. Too many of them wrap to a new line.
    pub fn row(&mut self, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        let layout = BoxLayout {
            direction: Direction::Row,
            wrap: true,
            gap: self.theme().spacing,
            align: Align::Center,
            ..BoxLayout::default()
        };
        self.container("row", layout, Style::new(), content)
    }

    /**
        Puts things side by side on one line that never wraps, for a toolbar, a title bar or a
        status bar. It is as wide as what it is in. Where that is too narrow, texts are cut off with
        "…", and buttons keep their size:

        ```no_run
        # kroma::run("Bar", |ui| {
        ui.bar(|ui| {
            ui.button("New");
            ui.spacer();
            ui.quiet_text("3 files");
        });
        # });
        ```
    */
    pub fn bar(&mut self, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        let on_one_line = |ui: &mut Ui| {
            ui.builder
                .on_one_line(|builder| content(&mut Ui { builder }))
        };
        self.row(on_one_line).wrap(false).width(Length::Fill(1.0))
    }

    /// Puts things below each other.
    pub fn column(&mut self, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        let layout = BoxLayout {
            gap: self.theme().spacing,
            ..BoxLayout::default()
        };
        self.container("column", layout, Style::new(), content)
    }

    /// Puts things below each other on a raised surface.
    pub fn card(&mut self, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        let theme = self.theme();
        let layout = BoxLayout {
            gap: theme.spacing * 1.5,
            padding: Insets::all(theme.spacing * 2.0),
            ..BoxLayout::default()
        };
        let style = Style::new()
            .fill(theme.surface)
            .border(1.0, theme.outline)
            .radius(theme.radius * 1.5);
        self.container("card", layout, style, content)
    }

    /**
        Puts something at a place of its own, measured from the top left of what it is in. It takes
        up no room, may lie over other things, and may stick out.
    */
    pub fn at(&mut self, x: f32, y: f32, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        let layout = BoxLayout {
            place: Some(Point::new(x, y)),
            gap: self.theme().spacing,
            ..BoxLayout::default()
        };
        self.container("at", layout, Style::new(), content)
    }

    /// Takes up a share of the free space, which pushes what follows away.
    pub fn spacer(&mut self) {
        let layout = BoxLayout {
            width: Length::Fill(1.0),
            height: Length::Fill(1.0),
            ..BoxLayout::default()
        };
        self.builder.add(Element {
            layout,
            ..Element::new("spacer", Role::Group, "")
        });
    }

    pub(super) fn container(
        &mut self,
        name: &'static str,
        layout: BoxLayout,
        style: Style,
        content: impl FnOnce(&mut Ui),
    ) -> Container<'_, 'b> {
        let element = Element {
            layout,
            style,
            ..Element::new(name, Role::Group, "")
        };
        let element = self
            .builder
            .nest(element, |builder| content(&mut Ui { builder }));
        Container {
            builder: self.builder,
            element,
        }
    }
}

impl Container<'_, '_> {
    /// Changes how the container looks.
    pub fn style(self, style: Style) -> Self {
        self.builder.restyle(self.element, style);
        self
    }

    /// Sets the space between the things inside.
    pub fn gap(self, gap: f32) -> Self {
        self.change(|layout| layout.gap = gap)
    }

    /// Sets the space between the edge and the things inside.
    pub fn padding(self, padding: f32) -> Self {
        self.change(|layout| layout.padding = Insets::all(padding))
    }

    /// Sets where things sit across the direction they are lined up in.
    pub fn align(self, align: Align) -> Self {
        self.change(|layout| layout.align = align)
    }

    /// Sets where things sit along the direction they are lined up in.
    pub fn justify(self, justify: Justify) -> Self {
        self.change(|layout| layout.justify = justify)
    }

    /// Sets the width. A plain number is in logical pixels.
    pub fn width(self, width: impl Into<Length>) -> Self {
        self.change(|layout| layout.width = width.into())
    }

    /// Sets the height. A plain number is in logical pixels.
    pub fn height(self, height: impl Into<Length>) -> Self {
        self.change(|layout| layout.height = height.into())
    }

    /**
        Sets whether what doesn't fit in a row goes on in a new line. A row that doesn't wrap makes
        what is in it narrower instead.
    */
    pub fn wrap(self, wrap: bool) -> Self {
        self.change(|layout| layout.wrap = wrap)
    }

    /// Never lets the container get smaller than this, however little is in it.
    pub fn min_size(self, width: f32, height: f32) -> Self {
        self.change(|layout| layout.min = Size::new(width, height))
    }

    /// Never lets the container get larger than this.
    pub fn max_size(self, width: f32, height: f32) -> Self {
        self.change(|layout| layout.max = Size::new(width, height))
    }

    /**
        Lets the user move the window by it, where nothing else in it reacts to the mouse. A double
        click makes the window as large as the screen, or puts it back. This is for an app without
        the system's title bar: see [`App::decorations`](crate::App::decorations).
    */
    pub fn moves_window(self) -> Self {
        self.builder.set_sense(self.element, Sense::Window);
        self
    }

    /// Cuts off what sticks out of the container, along its round corners.
    pub fn clip(self) -> Self {
        self.builder.set_clips(self.element, true);
        self
    }

    fn change(self, change: impl FnOnce(&mut BoxLayout)) -> Self {
        self.builder.relayout(self.element, change);
        self
    }
}

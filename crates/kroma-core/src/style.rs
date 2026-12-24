//! How a control looks: the options people set, and the finished values a look draws with.

use crate::color::{CLEAR, Color};
use crate::geometry::{Insets, Size};

/// What an area is filled with. A single color is a gradient with two equal ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fill {
    /// The color at the start.
    pub from: Color,
    /// The color at the end.
    pub to: Color,
    /// Where the gradient heads, in degrees. 0 runs left to right and 90 runs top to bottom.
    pub angle: f32,
}

impl Fill {
    /// A gradient between two colors.
    pub const fn gradient(from: Color, to: Color, angle: f32) -> Self {
        Self { from, to, angle }
    }

    /// Whether the whole area has one color.
    pub fn is_solid(&self) -> bool {
        self.from == self.to
    }

    fn mix(self, other: Self, amount: f32) -> Self {
        // A solid color has no direction, so it takes over the one it blends with.
        let angle = match (self.is_solid(), other.is_solid()) {
            (true, _) => other.angle,
            (false, true) => self.angle,
            (false, false) => blend(self.angle, other.angle, amount),
        };
        Self {
            from: self.from.mix(other.from, amount),
            to: self.to.mix(other.to, amount),
            angle,
        }
    }
}

impl From<Color> for Fill {
    fn from(color: Color) -> Self {
        Self {
            from: color,
            to: color,
            angle: 0.0,
        }
    }
}

/// A line along the inside of an edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Border {
    /// Thickness in logical pixels.
    pub width: f32,
    /// Color of the line.
    pub color: Color,
}

/// A soft copy of a shape, drawn under it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    /// Color, usually see-through black.
    pub color: Color,
    /// How far it lies below the shape.
    pub drop: f32,
    /// How soft the edge is. A colored shadow with no drop and a wide blur is a glow.
    pub blur: f32,
}

impl Shadow {
    /// How far the shadow can reach outside its shape.
    pub fn reach(&self) -> f32 {
        if self.color.opacity > 0.0 {
            self.drop.abs() + self.blur * 1.5
        } else {
            0.0
        }
    }
}

/// The options that can be set on a control. Anything left out keeps its default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub(crate) fill: Option<Fill>,
    pub(crate) text: Option<Color>,
    pub(crate) border: Option<Border>,
    pub(crate) radius: Option<f32>,
    pub(crate) shadow: Option<Shadow>,
    pub(crate) opacity: Option<f32>,
    pub(crate) scale: Option<f32>,
    pub(crate) padding: Option<Insets>,
    pub(crate) min_size: Option<Size>,
    pub(crate) font_size: Option<f32>,
    pub(crate) font_weight: Option<f32>,
    pub(crate) hovered: Option<Box<Style>>,
    pub(crate) pressed: Option<Box<Style>>,
    pub(crate) disabled: Option<Box<Style>>,
}

impl Style {
    /// A style that changes nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the background to a color or a gradient.
    pub fn fill(mut self, fill: impl Into<Fill>) -> Self {
        self.fill = Some(fill.into());
        self
    }

    /// Sets the text color.
    pub fn text(mut self, color: Color) -> Self {
        self.text = Some(color);
        self
    }

    /// Draws a line along the inside of the edge.
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.border = Some(Border { width, color });
        self
    }

    /// Rounds the corners. Half the height or more gives round ends.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Draws a soft shadow below.
    pub fn shadow(mut self, color: Color, drop: f32, blur: f32) -> Self {
        self.shadow = Some(Shadow { color, drop, blur });
        self
    }

    /// Fades the whole control. 0 is invisible and 1 is solid.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = Some(opacity);
        self
    }

    /// Draws the control larger or smaller without moving anything around it.
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = Some(scale);
        self
    }

    /// Sets the space between the edge and the content.
    pub fn padding(mut self, horizontal: f32, vertical: f32) -> Self {
        self.padding = Some(Insets::symmetric(horizontal, vertical));
        self
    }

    /// Sets the smallest size the control may have.
    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_size = Some(Size::new(width, height));
        self
    }

    /// Sets the text size in logical pixels.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Sets the text weight. 400 is normal and 700 is bold.
    pub fn font_weight(mut self, weight: f32) -> Self {
        self.font_weight = Some(weight);
        self
    }

    /// Changes the look while a mouse is over the control. Colors and shapes only, not sizes.
    pub fn hovered(mut self, change: impl FnOnce(Style) -> Style) -> Self {
        self.hovered = Some(Box::new(change(*self.hovered.unwrap_or_default())));
        self
    }

    /// Changes the look while the control is held down. Colors and shapes only, not sizes.
    pub fn pressed(mut self, change: impl FnOnce(Style) -> Style) -> Self {
        self.pressed = Some(Box::new(change(*self.pressed.unwrap_or_default())));
        self
    }

    /// Changes the look while the control can't be used. Colors and shapes only, not sizes.
    pub fn disabled(mut self, change: impl FnOnce(Style) -> Style) -> Self {
        self.disabled = Some(Box::new(change(*self.disabled.unwrap_or_default())));
        self
    }

    /// Puts this style on top of another one. Options left out here come from the one below.
    pub fn over(self, below: Self) -> Self {
        let state = |above: Option<Box<Self>>, below: Option<Box<Self>>| match (above, below) {
            (Some(above), Some(below)) => Some(Box::new(above.over(*below))),
            (above, below) => above.or(below),
        };
        Self {
            fill: self.fill.or(below.fill),
            text: self.text.or(below.text),
            border: self.border.or(below.border),
            radius: self.radius.or(below.radius),
            shadow: self.shadow.or(below.shadow),
            opacity: self.opacity.or(below.opacity),
            scale: self.scale.or(below.scale),
            padding: self.padding.or(below.padding),
            min_size: self.min_size.or(below.min_size),
            font_size: self.font_size.or(below.font_size),
            font_weight: self.font_weight.or(below.font_weight),
            hovered: state(self.hovered, below.hovered),
            pressed: state(self.pressed, below.pressed),
            disabled: state(self.disabled, below.disabled),
        }
    }

    /// The finished values for a control that is this far into being hovered and pressed.
    pub fn resolve(&self, hover: f32, press: f32, disabled: bool) -> Visual {
        let resting = Visual::default().with(self);
        if disabled {
            return resting.with_state(self.disabled.as_deref());
        }
        let hovered = resting.with_state(self.hovered.as_deref());
        // A press happens on top of a hover, so options a press leaves out stay hovered.
        let pressed = hovered.with_state(self.pressed.as_deref());
        resting.mix(hovered, hover).mix(pressed, press)
    }
}

/// Every value filled in, ready to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visual {
    /// Background.
    pub fill: Fill,
    /// Text color.
    pub text: Color,
    /// Line along the inside of the edge.
    pub border: Border,
    /// Corner rounding.
    pub radius: f32,
    /// Shadow under the shape.
    pub shadow: Shadow,
    /// Opacity of everything together.
    pub opacity: f32,
    /// Size on screen compared to the size in the layout.
    pub scale: f32,
}

impl Default for Visual {
    fn default() -> Self {
        Self {
            fill: CLEAR.into(),
            text: CLEAR,
            border: Border::default(),
            radius: 0.0,
            shadow: Shadow::default(),
            opacity: 1.0,
            scale: 1.0,
        }
    }
}

impl Visual {
    fn with(self, style: &Style) -> Self {
        Self {
            fill: style.fill.unwrap_or(self.fill),
            text: style.text.unwrap_or(self.text),
            border: style.border.unwrap_or(self.border),
            radius: style.radius.unwrap_or(self.radius),
            shadow: style.shadow.unwrap_or(self.shadow),
            opacity: style.opacity.unwrap_or(self.opacity),
            scale: style.scale.unwrap_or(self.scale),
        }
    }

    fn with_state(self, style: Option<&Style>) -> Self {
        style.map_or(self, |style| self.with(style))
    }

    fn mix(self, other: Self, amount: f32) -> Self {
        if amount <= 0.0 || self == other {
            return self;
        }
        Self {
            fill: self.fill.mix(other.fill, amount),
            text: self.text.mix(other.text, amount),
            border: Border {
                width: blend(self.border.width, other.border.width, amount),
                color: self.border.color.mix(other.border.color, amount),
            },
            radius: blend(self.radius, other.radius, amount),
            shadow: Shadow {
                color: self.shadow.color.mix(other.shadow.color, amount),
                drop: blend(self.shadow.drop, other.shadow.drop, amount),
                blur: blend(self.shadow.blur, other.shadow.blur, amount),
            },
            opacity: blend(self.opacity, other.opacity, amount),
            scale: blend(self.scale, other.scale, amount),
        }
    }
}

fn blend(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{BLACK, WHITE, rgb};

    #[test]
    fn the_upper_style_wins_and_the_rest_stays() {
        let below = Style::new()
            .fill(BLACK)
            .radius(4.0)
            .hovered(|s| s.fill(WHITE).scale(1.1));
        let above = Style::new().fill(WHITE).hovered(|s| s.scale(1.2));
        let both = above.over(below);
        assert_eq!(both.fill, Some(WHITE.into()));
        assert_eq!(both.radius, Some(4.0));
        let hovered = both.hovered.expect("both styles change on hover");
        assert_eq!(
            (hovered.scale, hovered.fill),
            (Some(1.2), Some(WHITE.into()))
        );
    }

    #[test]
    fn states_blend_from_resting() {
        let style = Style::new()
            .scale(1.0)
            .hovered(|s| s.scale(2.0))
            .pressed(|s| s.radius(8.0));
        assert_eq!(style.resolve(0.5, 0.0, false).scale, 1.5);
        let pressed = style.resolve(1.0, 1.0, false);
        assert_eq!((pressed.scale, pressed.radius), (2.0, 8.0));
    }

    #[test]
    fn disabled_ignores_the_mouse() {
        let style = Style::new()
            .hovered(|s| s.scale(2.0))
            .disabled(|s| s.opacity(0.4));
        let visual = style.resolve(1.0, 1.0, true);
        assert_eq!((visual.scale, visual.opacity), (1.0, 0.4));
    }

    #[test]
    fn a_solid_color_blends_into_a_gradient() {
        let gradient = Fill::gradient(rgb(0xff0000), rgb(0x0000ff), 90.0);
        let half = Fill::from(rgb(0xff0000)).mix(gradient, 0.5);
        assert_eq!(half.angle, 90.0);
        assert_eq!(half.from, rgb(0xff0000));
    }
}

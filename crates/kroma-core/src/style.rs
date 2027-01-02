//! How a control looks: the options people set, and the finished values a look draws with.

use std::rc::Rc;

use crate::color::{CLEAR, Color};
use crate::fill::Fill;
use crate::geometry::{Insets, Size};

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

/// How something mixes with what is already drawn where it goes.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum Blend {
    /// It lies on top.
    #[default]
    Normal,
    /// It darkens, like a colored film over a photo. White changes nothing.
    Multiply,
    /// It brightens, like a second projector on the same wall. Black changes nothing.
    Screen,
    /// It adds its light, which gets to white sooner. Good for glows and sparks.
    Add,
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
    pub(crate) turn: Option<f32>,
    pub(crate) padding: Option<Insets>,
    pub(crate) min_size: Option<Size>,
    pub(crate) font: Option<Rc<str>>,
    pub(crate) italic: Option<bool>,
    pub(crate) ligatures: Option<bool>,
    pub(crate) font_size: Option<f32>,
    pub(crate) font_weight: Option<f32>,
    pub(crate) hovered: Option<Box<Style>>,
    pub(crate) pressed: Option<Box<Style>>,
    pub(crate) disabled: Option<Box<Style>>,
    pub(crate) backdrop_blur: Option<f32>,
    pub(crate) blend: Option<Blend>,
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

    /**
        Blurs whatever lies behind the control, like frosted glass. `blur` is how wide a sharp edge
        gets, in logical pixels, as in a shadow. It only shows through a background that isn't
        solid, so give it one, such as `theme.surface.alpha(0.6)`.
    */
    pub fn backdrop_blur(mut self, blur: f32) -> Self {
        self.backdrop_blur = Some(blur);
        self
    }

    /// Sets how the control itself mixes with what is behind it. What is inside it stays normal.
    pub fn blend(mut self, blend: Blend) -> Self {
        self.blend = Some(blend);
        self
    }

    /// Fades the control and what is in it. 0 is invisible and 1 is solid.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = Some(opacity);
        self
    }

    /// Draws the control and what is in it larger or smaller, without moving anything around it.
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = Some(scale);
        self
    }

    /// Turns the control and what is in it clockwise, without moving anything around it.
    pub fn turn(mut self, degrees: f32) -> Self {
        self.turn = Some(degrees);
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

    /// Sets the font family. A family that isn't installed falls back to the built-in font.
    pub fn font(mut self, family: impl Into<Rc<str>>) -> Self {
        self.font = Some(family.into());
        self
    }

    /// Makes the text lean to the right. Kroma leans the letters itself if the font has no italics.
    pub fn italic(mut self, italic: bool) -> Self {
        self.italic = Some(italic);
        self
    }

    /// Lets signs such as `=>` and `!=` join into one, as many fonts for code do, or keeps them
    /// apart. They join unless you say `false`.
    pub fn ligatures(mut self, ligatures: bool) -> Self {
        self.ligatures = Some(ligatures);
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
            turn: self.turn.or(below.turn),
            padding: self.padding.or(below.padding),
            min_size: self.min_size.or(below.min_size),
            font: self.font.or(below.font),
            italic: self.italic.or(below.italic),
            ligatures: self.ligatures.or(below.ligatures),
            font_size: self.font_size.or(below.font_size),
            font_weight: self.font_weight.or(below.font_weight),
            hovered: state(self.hovered, below.hovered),
            pressed: state(self.pressed, below.pressed),
            disabled: state(self.disabled, below.disabled),
            backdrop_blur: self.backdrop_blur.or(below.backdrop_blur),
            blend: self.blend.or(below.blend),
        }
    }

    /// The finished values for a control that is this far into being hovered and pressed.
    pub fn resolve(&self, hover: f32, press: f32, disabled: bool) -> Visual {
        let resting = Visual::default().with(self);
        if disabled {
            return resting.with_state(self.disabled.as_deref());
        }
        if hover == 0.0 && press == 0.0 {
            return resting;
        }
        let hovered = resting.clone().with_state(self.hovered.as_deref());
        // A press happens on top of a hover, so options a press leaves out stay hovered.
        let pressed = hovered.clone().with_state(self.pressed.as_deref());
        resting.mix(&hovered, hover).mix(&pressed, press)
    }
}

/// How a control deals with what is behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Behind {
    pub blur: f32,
    pub blend: Blend,
}

impl Behind {
    /// The values for a control that is this far into being hovered and pressed.
    pub fn of(style: &Style, hover: f32, press: f32, disabled: bool) -> Self {
        let resting = Self::default().with(Some(style));
        if disabled {
            return resting.with(style.disabled.as_deref());
        }
        let hovered = resting.with(style.hovered.as_deref());
        let pressed = hovered.with(style.pressed.as_deref());
        resting.mix(hovered, hover).mix(pressed, press)
    }

    fn with(self, style: Option<&Style>) -> Self {
        Self {
            blur: style
                .and_then(|style| style.backdrop_blur)
                .unwrap_or(self.blur),
            blend: style.and_then(|style| style.blend).unwrap_or(self.blend),
        }
    }

    /// A blur can change step by step. A way of mixing can't, so it changes halfway.
    fn mix(self, other: Self, amount: f32) -> Self {
        Self {
            blur: blend(self.blur, other.blur, amount),
            blend: if amount < 0.5 {
                self.blend
            } else {
                other.blend
            },
        }
    }
}

/// Every value filled in, ready to draw.
#[derive(Clone, Debug, PartialEq)]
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
    /// How far it is turned clockwise, in degrees.
    pub turn: f32,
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
            turn: 0.0,
        }
    }
}

impl Visual {
    fn with(self, style: &Style) -> Self {
        Self {
            fill: style.fill.clone().unwrap_or(self.fill),
            text: style.text.unwrap_or(self.text),
            border: style.border.unwrap_or(self.border),
            radius: style.radius.unwrap_or(self.radius),
            shadow: style.shadow.unwrap_or(self.shadow),
            opacity: style.opacity.unwrap_or(self.opacity),
            scale: style.scale.unwrap_or(self.scale),
            turn: style.turn.unwrap_or(self.turn),
        }
    }

    fn with_state(self, style: Option<&Style>) -> Self {
        match style {
            Some(style) => self.with(style),
            None => self,
        }
    }

    fn mix(self, other: &Self, amount: f32) -> Self {
        if amount <= 0.0 || self == *other {
            return self;
        }
        Self {
            fill: self.fill.mix(&other.fill, amount),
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
            turn: blend(self.turn, other.turn, amount),
        }
    }
}

fn blend(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{BLACK, WHITE};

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
    fn what_is_behind_changes_with_the_states_too() {
        let style = Style::new()
            .backdrop_blur(10.0)
            .hovered(|s| s.backdrop_blur(20.0))
            .pressed(|s| s.blend(Blend::Add))
            .disabled(|s| s.backdrop_blur(0.0));
        let behind = |hover, press, disabled| Behind::of(&style, hover, press, disabled);
        assert_eq!(behind(0.5, 0.0, false).blur, 15.0);
        let pressed = behind(1.0, 1.0, false);
        assert_eq!((pressed.blur, pressed.blend), (20.0, Blend::Add));
        assert_eq!(behind(1.0, 0.2, false).blend, Blend::Normal);
        assert_eq!(behind(1.0, 1.0, true).blur, 0.0);
    }

    #[test]
    fn disabled_ignores_the_mouse() {
        let style = Style::new()
            .hovered(|s| s.scale(2.0))
            .disabled(|s| s.opacity(0.4));
        let visual = style.resolve(1.0, 1.0, true);
        assert_eq!((visual.scale, visual.opacity), (1.0, 0.4));
    }
}

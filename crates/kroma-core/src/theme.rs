//! The colors, shapes, type and speed that every control starts from.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::color::{BLACK, Color, WHITE, rgb};
use crate::style::Style;

/// The name of the font that comes with Kroma.
pub const BUILT_IN_FONT: &str = "Inter";
/// Stands for whatever font the operating system uses in its own windows.
pub const SYSTEM_FONT: &str = "system-ui";
/// Stands for a font of the computer whose letters are all equally wide, as for code.
pub const MONOSPACE_FONT: &str = "monospace";
/// Stands for a font of the computer with small feet on its letters, as in books.
pub const SERIF_FONT: &str = "serif";

/// Values shared by the whole app, or by one panel of it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Theme {
    /// Behind everything.
    pub background: Color,
    /// Cards and panels.
    pub surface: Color,
    /// Controls that wait to be used, such as a plain button.
    pub control: Color,
    /// Lines around surfaces and controls.
    pub outline: Color,
    /// Normal text.
    pub text: Color,
    /// Text that matters less.
    pub text_quiet: Color,
    /// The one color that stands out.
    pub accent: Color,
    /// Corner rounding of controls.
    pub radius: f32,
    /// The basic distance. Gaps and padding are made from it.
    pub spacing: f32,
    /// Font family.
    pub font: Rc<str>,
    /// Size of normal text.
    pub font_size: f32,
    /// How long a change takes, in seconds. 0 turns movement off.
    pub motion: f32,
    controls: BTreeMap<&'static str, Style>,
}

impl Theme {
    /// Light text on dark surfaces.
    pub fn dark() -> Self {
        Self {
            background: rgb(0x1f2122),
            surface: rgb(0x292c2d),
            control: rgb(0x36393a),
            outline: rgb(0x4b5051),
            text: rgb(0xf1f3f2),
            text_quiet: rgb(0xacb3b1),
            accent: rgb(0x64cfae),
            ..Self::light()
        }
    }

    /// Dark text on light surfaces.
    pub fn light() -> Self {
        Self {
            background: rgb(0xf2f3f3),
            surface: WHITE,
            control: WHITE,
            outline: rgb(0xcdd1d1),
            text: rgb(0x17191a),
            text_quiet: rgb(0x5a6162),
            accent: rgb(0x0b6b57),
            radius: 6.0,
            spacing: 8.0,
            font: BUILT_IN_FONT.into(),
            font_size: 14.0,
            motion: 0.18,
            controls: BTreeMap::new(),
        }
    }

    /// Sets the color that stands out.
    pub fn accent(mut self, color: Color) -> Self {
        self.accent = color;
        self
    }

    /// Sets the corner rounding of controls.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Sets the basic distance that gaps and padding are made from.
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// Sets the font family. A family that isn't installed falls back to the built-in font.
    pub fn font(mut self, family: &str) -> Self {
        self.font = family.into();
        self
    }

    /// Sets the size of normal text in logical pixels.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    /// Sets how long a change takes, in seconds. 0 turns movement off.
    pub fn motion(mut self, seconds: f32) -> Self {
        self.motion = seconds;
        self
    }

    /// Styles every control with this name, such as `"button"` or one you made yourself.
    pub fn control(mut self, name: &'static str, style: Style) -> Self {
        let below = self.controls.remove(name).unwrap_or_default();
        self.controls.insert(name, style.over(below));
        self
    }

    /// Styles every button.
    pub fn button(self, style: Style) -> Self {
        self.control("button", style)
    }

    /// The style set for controls with this name.
    pub fn style_of(&self, name: &str) -> Style {
        self.controls.get(name).cloned().unwrap_or_default()
    }

    /// Whether the background is darker than the text on it.
    pub fn is_dark(&self) -> bool {
        self.background.luminance() < self.text.luminance()
    }

    /// A shadow color that suits the background.
    pub fn shadow(&self) -> Color {
        BLACK.alpha(if self.is_dark() { 0.45 } else { 0.12 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READABLE: f32 = 4.5;

    #[test]
    fn default_themes_are_readable() {
        for theme in [Theme::dark(), Theme::light()] {
            for behind in [theme.background, theme.surface, theme.control] {
                assert!(behind.contrast(theme.text) >= READABLE);
                assert!(behind.contrast(theme.text_quiet) >= READABLE, "{behind:?}");
            }
            assert!(theme.accent.contrast(theme.accent.readable_text()) >= READABLE);
        }
    }

    #[test]
    fn later_control_styles_add_to_earlier_ones() {
        let theme = Theme::dark()
            .button(Style::new().radius(3.0).scale(2.0))
            .button(Style::new().scale(1.0));
        assert_eq!(
            theme.style_of("button"),
            Style::new().radius(3.0).scale(1.0)
        );
        assert_eq!(theme.style_of("knob"), Style::new());
    }
}

//! Colors, kept in the sRGB values people type in design tools.

/// A color with opacity. Each part runs from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    /// Red.
    pub red: f32,
    /// Green.
    pub green: f32,
    /// Blue.
    pub blue: f32,
    /// Opacity. 0 is invisible and 1 is solid.
    pub opacity: f32,
}

/// Solid white.
pub const WHITE: Color = rgb(0xffffff);
/// Solid black.
pub const BLACK: Color = rgb(0x000000);
/// Nothing at all.
pub const CLEAR: Color = Color {
    red: 0.0,
    green: 0.0,
    blue: 0.0,
    opacity: 0.0,
};

/// Makes a solid color from a hex number, as in `rgb(0xff6b35)`.
pub const fn rgb(hex: u32) -> Color {
    Color {
        red: channel(hex >> 16),
        green: channel(hex >> 8),
        blue: channel(hex),
        opacity: 1.0,
    }
}

const fn channel(bits: u32) -> f32 {
    (bits & 0xff) as f32 / 255.0
}

impl Color {
    /// The same color with another opacity, from 0 to 1.
    pub const fn alpha(self, opacity: f32) -> Self {
        Self { opacity, ..self }
    }

    /// Blends towards another color. 0 keeps this one and 1 gives the other.
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let blend = |from: f32, to: f32| from + (to - from) * amount;
        /*
            A see-through end has no color of its own to show, so its channels are weighted by
            opacity. Without this, fading from clear to orange passes through brown.
        */
        let opacity = blend(self.opacity, other.opacity);
        if opacity <= 0.0 {
            return CLEAR;
        }
        let weighted =
            |from: f32, to: f32| blend(from * self.opacity, to * other.opacity) / opacity;
        Self {
            red: weighted(self.red, other.red),
            green: weighted(self.green, other.green),
            blue: weighted(self.blue, other.blue),
            opacity,
        }
    }

    /// How bright the color looks, from 0 to 1, as the WCAG accessibility rules define it.
    pub fn luminance(self) -> f32 {
        let linear = |value: f32| {
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.red) + 0.7152 * linear(self.green) + 0.0722 * linear(self.blue)
    }

    /// The WCAG contrast between two solid colors, from 1 to 21. Body text needs 4.5.
    pub fn contrast(self, other: Self) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Black or white, whichever is easier to read on this color.
    pub fn readable_text(self) -> Self {
        if self.contrast(WHITE) >= self.contrast(BLACK) {
            WHITE
        } else {
            BLACK
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_numbers_read_like_design_tools() {
        let orange = rgb(0xff6b35);
        assert_eq!(orange.red, 1.0);
        assert!((orange.green - 107.0 / 255.0).abs() < 1e-6);
        assert!((orange.blue - 53.0 / 255.0).abs() < 1e-6);
    }

    #[test]
    fn mixing_from_clear_keeps_the_hue() {
        let half = CLEAR.mix(rgb(0xff8800), 0.5);
        assert!((half.red - 1.0).abs() < 1e-6);
        assert!((half.opacity - 0.5).abs() < 1e-6);
    }

    #[test]
    fn black_on_white_has_the_highest_contrast() {
        assert!((BLACK.contrast(WHITE) - 21.0).abs() < 0.01);
        assert_eq!(rgb(0xffc857).readable_text(), BLACK);
        assert_eq!(rgb(0x1a1423).readable_text(), WHITE);
    }
}

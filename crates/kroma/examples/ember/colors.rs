//! Warm graphite, and one color for each kind of value that flows through the graph.

use kroma::{Color, Style, Theme, rgb};

pub const LINE: Color = rgb(0x0f0e0c);
pub const CANVAS: Color = rgb(0x161512);
pub const PANEL: Color = rgb(0x1e1c19);
pub const RAISED: Color = rgb(0x2a2723);
pub const EDGE: Color = rgb(0x3b3731);
pub const TEXT: Color = rgb(0xf4eee2);
pub const QUIET: Color = rgb(0xa79f90);

pub const EMBER: Color = rgb(0xff8a3d);
pub const NUMBERS: Color = rgb(0x4fd1b5);
pub const FORCES: Color = rgb(0x6fb1ff);
pub const CURVES: Color = rgb(0xf2c14e);
pub const COLORS: Color = rgb(0xff6b6b);

pub fn theme() -> Theme {
    let mut theme = Theme::dark().accent(EMBER).radius(6.0).font_size(12.0);
    theme.background = LINE;
    theme.surface = CANVAS;
    theme.control = RAISED;
    theme.outline = EDGE;
    theme.text = TEXT;
    theme.text_quiet = QUIET;
    theme
        .spacing(8.0)
        // The panels reach the edge of the window, and the lines between them are its background.
        .control("window", Style::new().padding(0.0, 0.0))
        .control("text_field", Style::new().padding(9.0, 6.0))
        .control("main_button", Style::new().padding(14.0, 6.0))
}

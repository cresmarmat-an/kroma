//! The colors and the type of the map. Black, brown, green and blue belong to the printed sheet,
//! and magenta only to what the designer adds, as pilots' charts have it.

use kroma::{Color, Style, Theme, rgb};

pub const PAPER: Color = rgb(0xf7f8f5);
/// Panels around the map.
pub const MARGIN: Color = rgb(0xe8ebe6);
pub const LINE: Color = rgb(0xc3cac3);
pub const INK: Color = rgb(0x1d282c);
pub const QUIET: Color = rgb(0x55625f);
pub const MAGENTA: Color = rgb(0xc2127c);

pub const CONTOUR: Color = rgb(0xc08a52);
pub const CONTOUR_DARK: Color = rgb(0x9a5f2d);
/// The earth in the cross-section.
pub const EARTH: Color = rgb(0xecdcc4);
pub const SEA: Color = rgb(0xa8cfe5);
pub const SHELF: Color = rgb(0xbddbeb);
pub const SHALLOW: Color = rgb(0xd5e9f2);
pub const COAST: Color = rgb(0x2a7aa5);
pub const WATER_TEXT: Color = rgb(0x1f6187);
pub const WOOD: Color = rgb(0xcde3bd);
pub const WOOD_INK: Color = rgb(0x4f8045);
pub const ROAD: Color = rgb(0xffe28c);
pub const ROAD_EDGE: Color = rgb(0x6f6a5a);

/// Barlow by Jeremy Tribby. Its letters come from road signs, so they stay clear when small.
pub const FONT: &str = "Barlow Semi Condensed";
pub const FONTS: [&[u8]; 4] = [
    include_bytes!("fonts/BarlowSemiCondensed-Regular.ttf"),
    include_bytes!("fonts/BarlowSemiCondensed-Medium.ttf"),
    include_bytes!("fonts/BarlowSemiCondensed-SemiBold.ttf"),
    include_bytes!("fonts/BarlowSemiCondensed-Italic.ttf"),
];

pub const NORMAL: f32 = 400.0;
pub const MEDIUM: f32 = 500.0;
pub const SEMIBOLD: f32 = 600.0;
pub const SMALL: f32 = 12.0;
pub const BODY: f32 = 13.5;

pub fn theme() -> Theme {
    let mut theme = Theme::light()
        .accent(MAGENTA)
        .radius(2.0)
        .spacing(6.0)
        .font(FONT)
        .font_size(BODY)
        .motion(0.09)
        .control("window", Style::new().padding(0.0, 0.0));
    theme.background = MARGIN;
    theme.surface = PAPER;
    theme.control = PAPER;
    theme.outline = LINE;
    theme.text = INK;
    theme.text_quiet = QUIET;
    theme
}

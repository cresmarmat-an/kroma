//! Kroma's name as it stands in the README: one color for each letter, and all of them in the O.
//! Give it a folder, and it saves the pictures there instead of opening a window, together with the
//! icons and the link picture of the website.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path as FilePath;

use kroma::testing::Tester;
use kroma::{
    Area, CLEAR, Color, Fill, Painter, Path, Point, Role, Size, State, Style, Theme, Ui, rgb,
};

/// Height of the letters. The O is a little taller, as round letters have to be to look equal.
const TALL: f32 = 120.0;
const MARGIN: f32 = 12.0;
/// Sharp enough for screens with twice as many pixels.
const SAVED_SCALE: f32 = 2.5;

/// The icon in a browser's tab, in pixels.
const TAB_ICONS: [f32; 3] = [16.0, 32.0, 48.0];
/// How much of a tab icon the O takes. Both edges fall on whole pixels in all three sizes.
const O_IN_TAB: Size = Size::new(1.0, 0.875);
/// The icon of a page on a phone's home screen, which is a filled square there.
const PHONE_ICON: f32 = 180.0;
const O_ON_PHONE: Size = Size::new(0.72, 0.61);
const PAPER: Color = rgb(0xffffff);
/// The picture that goes with a link to the website, which is 1200 by 630 when saved.
const PREVIEW: Size = Size::new(960.0, 504.0);
const PREVIEW_SCALE: f32 = 1.25;

#[derive(Clone, Copy)]
struct Colors {
    red: Color,
    orange: Color,
    yellow: Color,
    green: Color,
    blue: Color,
    violet: Color,
    pink: Color,
}

const ON_DARK: Colors = Colors {
    red: rgb(0xff4d4d),
    orange: rgb(0xff8a1f),
    yellow: rgb(0xffc933),
    green: rgb(0x1fd6a2),
    blue: rgb(0x2f8bff),
    violet: rgb(0x8f5bff),
    pink: rgb(0xff4fa3),
};
/// Deeper colors, because yellow and green get lost on white.
const ON_LIGHT: Colors = Colors {
    red: rgb(0xe5333b),
    orange: rgb(0xf26a00),
    yellow: rgb(0xf2a100),
    green: rgb(0x00a87e),
    blue: rgb(0x1769e0),
    violet: rgb(0x6d3be0),
    pink: rgb(0xe0307f),
};

/// What a letter is filled with.
enum Paint {
    One(fn(&Colors) -> Color),
    All,
}

struct Letter {
    /// An SVG path that starts at the left edge of the letter and at the top of the line.
    outline: &'static str,
    width: f32,
    /// How far away the next letter is, set by eye.
    space: f32,
    paint: Paint,
}

/// The outlines come from Archivo by Omnibus-Type, which is under the SIL Open Font License.
const LETTERS: [Letter; 5] = [
    Letter {
        outline: "M0 120V0.08H36.23V55.27L93.18 0.08H138.42L87.78 49.29L139.56 120H95.5L61.57 71.96 \
            L36.23 93.42V120Z",
        width: 139.56,
        space: 12.0,
        paint: Paint::One(|colors| colors.red),
    },
    Letter {
        outline: "M0 120V0.08H90.33Q103.6 0.08 112.38 5.4Q121.15 10.73 125.56 19.51 \
            Q129.96 28.29 129.96 38.74Q129.96 50.32 124.6 59.52Q119.23 68.73 108.97 74.08 \
            L133.12 120H92.39L72.98 79.94H36.23V120ZM36.23 53.74H79.68Q85.59 53.74 89.26 49.97 \
            Q92.92 46.2 92.92 39.84Q92.92 35.65 91.26 32.68Q89.6 29.71 86.66 28.12 \
            Q83.71 26.53 79.68 26.53H36.23Z",
        width: 133.12,
        space: 9.0,
        paint: Paint::One(|colors| colors.orange),
    },
    Letter {
        outline: "M73.38 122.09Q50.73 122.09 34.24 114.86Q17.75 107.64 8.87 93.78Q0 79.92 0 60.07 \
            Q0 40.05 8.87 26.21Q17.75 12.36 34.24 5.17Q50.73 -2.02 73.38 -2.02 \
            Q96.31 -2.02 112.72 5.17Q129.14 12.36 138.02 26.21Q146.89 40.05 146.89 60.07 \
            Q146.89 79.92 138.02 93.78Q129.14 107.64 112.72 114.86Q96.31 122.09 73.38 122.09Z \
            M73.42 95.32Q81.79 95.32 88.5 93.08Q95.21 90.84 99.96 86.6Q104.72 82.36 107.21 76.32 \
            Q109.71 70.29 109.71 62.86V57.04Q109.71 49.61 107.21 43.6Q104.72 37.6 99.96 33.4 \
            Q95.21 29.21 88.5 26.98Q81.79 24.76 73.42 24.76Q65.06 24.76 58.35 26.98 \
            Q51.64 29.21 46.91 33.4Q42.17 37.6 39.71 43.6Q37.24 49.61 37.24 57.04V62.86 \
            Q37.24 70.29 39.71 76.32Q42.17 82.36 46.91 86.6Q51.64 90.84 58.35 93.08 \
            Q65.06 95.32 73.42 95.32Z",
        width: 146.89,
        space: 15.0,
        paint: Paint::All,
    },
    Letter {
        outline: "M0 120V0.08H55.16L72.08 49.81Q73.23 52.94 74.69 57.83Q76.14 62.71 77.63 67.88 \
            Q79.12 73.05 80.22 77.12H81.5Q82.46 73.62 83.85 68.83Q85.25 64.04 86.78 58.96 \
            Q88.3 53.88 89.59 49.87L106.51 0.08H160.07V120H124.27V64.67 \
            Q124.27 59.53 124.36 53.77Q124.46 48 124.62 42.78Q124.79 37.56 124.82 34.24H123.43 \
            Q122.55 37.56 121.15 42.38Q119.74 47.2 118.3 52.03Q116.86 56.85 115.6 60.37 \
            L94.66 120H63.29L42.26 60.39Q40.77 55.97 39.24 51.09Q37.72 46.21 36.51 41.72 \
            Q35.31 37.24 34.46 34.29H33.06Q33.24 37.54 33.36 42.62Q33.47 47.71 33.57 53.43 \
            Q33.67 59.16 33.67 64.67V120Z",
        width: 160.07,
        space: 9.0,
        paint: Paint::One(|colors| colors.blue),
    },
    Letter {
        outline: "M0 120 53.65 0.08H94.71L148.38 120H109.47L101.69 101.27H44.98L37.28 120ZM55.6 75.11 \
            H91.09L81.79 51.87Q81.14 50.16 80.09 47.33Q79.05 44.5 77.92 41.22 \
            Q76.79 37.94 75.78 34.89Q74.76 31.84 74.07 29.84H72.81Q71.74 33.02 70.28 37.12 \
            Q68.81 41.22 67.41 45.18Q66 49.14 64.9 51.91Z",
        width: 148.38,
        space: 0.0,
        paint: Paint::One(|colors| colors.violet),
    },
];

fn main() -> kroma::Result {
    let (width, height) = title_size();
    if let Some(folder) = std::env::args().nth(1) {
        return save_all(FilePath::new(&folder));
    }
    kroma::app("Kroma")
        .theme(bare(rgb(0x0d1117), MARGIN, MARGIN))
        .size(width, height)
        .run(|ui| title(ui, ON_DARK))
}

fn save_all(folder: &FilePath) -> kroma::Result {
    let (width, height) = title_size();
    for (ending, colors) in [("dark", ON_DARK), ("light", ON_LIGHT)] {
        Tester::new(move |ui| title(ui, colors))
            .theme(bare(CLEAR, MARGIN, MARGIN))
            .window(width, height, SAVED_SCALE)
            .screenshot()?
            .save(folder.join(format!("title-{ending}.png")))?;
        for side in TAB_ICONS {
            Tester::new(move |ui| icon(ui, colors, side, O_IN_TAB))
                .theme(bare(CLEAR, 0.0, 0.0))
                .window(side, side, 1.0)
                .screenshot()?
                .save(folder.join(format!("icon-{ending}-{side}.png")))?;
        }
    }
    Tester::new(|ui| icon(ui, ON_LIGHT, PHONE_ICON, O_ON_PHONE))
        .theme(bare(PAPER, 0.0, 0.0))
        .window(PHONE_ICON, PHONE_ICON, 1.0)
        .screenshot()?
        .save(folder.join("icon-phone.png"))?;
    let word = width - MARGIN * 2.0;
    let (across, down) = ((PREVIEW.width - word) / 2.0, (PREVIEW.height - TALL) / 2.0);
    Tester::new(|ui| title(ui, ON_LIGHT))
        .theme(bare(PAPER, across, down))
        .window(PREVIEW.width, PREVIEW.height, PREVIEW_SCALE)
        .screenshot()?
        .save(folder.join("preview.png"))?;
    Ok(())
}

fn title_size() -> (f32, f32) {
    let word: f32 = LETTERS
        .iter()
        .map(|letter| letter.width + letter.space)
        .sum();
    ((word + MARGIN * 2.0).ceil(), TALL + MARGIN * 2.0)
}

/// Nothing but a background, and empty space at the sides and above.
fn bare(background: Color, across: f32, down: f32) -> Theme {
    let mut theme = Theme::dark().control("window", Style::new().padding(across, down));
    theme.background = background;
    theme
}

fn title(ui: &mut Ui, colors: Colors) {
    let (width, _) = title_size();
    ui.custom(Role::Heading, "Kroma")
        .size(width - MARGIN * 2.0, TALL)
        .draw(move |paint: &mut Painter, title: &State| {
            let mut left = title.area.x;
            for letter in &LETTERS {
                let outline = Path::svg(letter.outline)
                    .unwrap_or_default()
                    .moved(left, title.area.y);
                let fill = match letter.paint {
                    Paint::One(pick) => pick(&colors).into(),
                    Paint::All => wheel(&colors),
                };
                paint.fill(&outline, fill);
                left += letter.width + letter.space;
            }
        });
}

/// The O alone in the middle of a square. It takes this share of the square's width and height.
fn icon(ui: &mut Ui, colors: Colors, side: f32, share: Size) {
    ui.custom(Role::Image, "Kroma").size(side, side).draw(
        move |paint: &mut Painter, square: &State| {
            let round = LETTERS
                .iter()
                .find(|letter| matches!(letter.paint, Paint::All));
            let Some(outline) = round.and_then(|letter| Path::svg(letter.outline).ok()) else {
                return;
            };
            let place = Area::new(
                square.area.x + side * (1.0 - share.width) / 2.0,
                square.area.y + side * (1.0 - share.height) / 2.0,
                side * share.width,
                side * share.height,
            );
            paint.fill(&stretched(outline, place), wheel(&colors));
        },
    );
}

/// The path with its edges on those of the area.
fn stretched(path: Path, area: Area) -> Path {
    let from = path.bounds();
    let (across, down) = (area.width / from.width, area.height / from.height);
    path.map(|point| {
        Point::new(
            area.x + (point.x - from.x) * across,
            area.y + (point.y - from.y) * down,
        )
    })
}

/// Every color, around the middle of the letter and starting at its left.
fn wheel(colors: &Colors) -> Fill {
    let around = [
        colors.yellow,
        colors.green,
        colors.blue,
        colors.violet,
        colors.pink,
        colors.red,
        colors.orange,
        colors.yellow,
    ];
    let last = (around.len() - 1) as f32;
    let places = around.into_iter().enumerate();
    Fill::around(
        180.0,
        places.map(|(place, color)| (place as f32 / last, color)),
    )
}

//! Everything in Kroma, except that running a program takes its pictures instead of opening its
//! window. So every picture on the website is drawn by the very code beside it.

mod jpeg;
mod shots;

use std::fmt::Write;
use std::path::{Path as FilePath, PathBuf};

use kroma_core::input::{Event, Pointer};
use real_kroma::testing::{Screenshot, Tester};

pub use real_kroma::*;

use shots::{Act, Shot};

/// Names the folder that the pictures go to.
const FOLDER: &str = "KROMA_PICTURES";
/// Physical pixels in a logical one: for ordinary screens and for sharp ones.
const SCALES: [f32; 2] = [1.0, 2.0];
/// Keeps the programs here apart from the same ones that do open a window.
const PREFIX: &str = "studio-";
const OUTSIDE: Point = Point::new(-100.0, -100.0);

/// Stands in for [`real_kroma::run`].
pub fn run(title: impl Into<String>, view: impl FnMut(&mut Ui) + 'static) -> Result {
    app(title).run(view)
}

/// Stands in for [`real_kroma::app`].
pub fn app(_title: impl Into<String>) -> App {
    App {
        theme: None,
        size: Size::new(720.0, 480.0),
        fonts: Vec::new(),
    }
}

/// Stands in for [`real_kroma::App`].
pub struct App {
    theme: Option<Theme>,
    size: Size,
    fonts: Vec<Vec<u8>>,
}

impl App {
    /// Sets the theme. Without one, every picture is taken in light and in dark.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Sets the size of the window's inside in logical pixels.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Size::new(width, height);
        self
    }

    /// Changes nothing, since nobody resizes a picture.
    pub fn min_size(self, _width: f32, _height: f32) -> Self {
        self
    }

    /// Adds a font from the bytes of its file.
    pub fn add_font(mut self, file: impl Into<Vec<u8>>) -> Self {
        self.fonts.push(file.into());
        self
    }

    /// Takes the pictures that the program's name asks for.
    pub fn run(mut self, mut view: impl FnMut(&mut Ui) + 'static) -> Result {
        let folder = PathBuf::from(std::env::var_os(FOLDER).ok_or("KROMA_PICTURES is not set")?);
        let program = std::env::current_exe()?;
        let program = program
            .file_stem()
            .and_then(|name| name.to_str()?.strip_prefix(PREFIX))
            .ok_or("the name of a program here starts with studio-")?
            .to_owned();
        let mut fonts = std::mem::take(&mut self.fonts);
        let mut tester = Tester::new(move |ui| {
            for font in fonts.drain(..) {
                ui.add_font(font)
                    .expect("a font that the program brings along");
            }
            view(ui);
        });
        for shot in shots::of(&program) {
            let size = shot.size.unwrap_or(self.size);
            // A theme can move things, so it has to be there before the mouse goes to them.
            let theme = self.theme.clone().unwrap_or_else(Theme::light);
            tester = tester.theme(theme).window(size.width, size.height, 1.0);
            for act in &shot.acts {
                act.play(&mut tester)?;
            }
            for (ending, mut theme) in self.themes() {
                if shot.is_bare {
                    theme.background = CLEAR;
                }
                tester = tester.theme(theme);
                let name = format!("{}{ending}", shot.name);
                tester = take(tester, &shot, size, &folder.join(name))?;
            }
        }
        Ok(())
    }

    fn themes(&self) -> Vec<(&'static str, Theme)> {
        match &self.theme {
            Some(theme) => vec![("", theme.clone())],
            None => vec![("-light", Theme::light()), ("-dark", Theme::dark())],
        }
    }
}

/// Draws one picture in every scale, and writes down where its buttons are.
fn take(mut tester: Tester, shot: &Shot, size: Size, file: &FilePath) -> Result<Tester> {
    for scale in SCALES {
        tester = tester.window(size.width, size.height, scale);
        let name = format!("{}@{scale}x", file.display());
        let mut picture = tester.screenshot()?;
        if let Some(part) = shot.part {
            picture = cropped(&picture, part, scale);
        }
        if shot.has_photos {
            std::fs::write(name + ".jpg", photo(&picture)?)?;
        } else {
            picture.save(name + ".png")?;
        }
    }
    tester = tester.window(size.width, size.height, 1.0);
    if shot.finds_buttons {
        std::fs::write(file.with_extension("places"), places(&tester, size)?)?;
    }
    Ok(tester)
}

/// Only the pixels in a part of the window, which has to lie inside the picture.
fn cropped(picture: &Screenshot, part: Area, scale: f32) -> Screenshot {
    let [left, top, width, height] =
        [part.x, part.y, part.width, part.height].map(|side| (side * scale).round() as u32);
    let across = left as usize * 4..(left + width) as usize * 4;
    let rows = picture.pixels.chunks_exact(picture.width as usize * 4);
    let rows = rows.skip(top as usize).take(height as usize);
    Screenshot {
        width,
        height,
        pixels: rows.flat_map(|row| &row[across.clone()]).copied().collect(),
    }
}

fn photo(picture: &Screenshot) -> Result<Vec<u8>> {
    let photo = jpeg::Picture {
        width: picture.width as usize,
        height: picture.height as usize,
        pixels: &picture.pixels,
    };
    Ok(jpeg::write(&photo).ok_or("the picture is too large for a JPEG file")?)
}

/// The left, top, width and height of every button, in percent of the picture.
fn places(tester: &Tester, size: Size) -> Result<String> {
    let mut places = String::new();
    for element in tester.elements() {
        if element.role == Role::Button {
            let area = element.area;
            let across = |length: f32| length / size.width * 100.0;
            let down = |length: f32| length / size.height * 100.0;
            writeln!(
                places,
                "{:.3} {:.3} {:.3} {:.3} {}",
                across(area.x),
                down(area.y),
                across(area.width),
                down(area.height),
                element.label
            )?;
        }
    }
    Ok(places)
}

impl Act {
    fn play(&self, tester: &mut Tester) -> Result {
        match self {
            Self::Click(label) => tester.click(label)?,
            Self::RightClick(label) => tester.right_click(label)?,
            Self::Hover(label) => tester.hover(label)?,
            Self::Drag(label, x, y) => tester.drag(label, *x, *y)?,
            Self::Scroll(label, x, y) => tester.scroll(label, *x, *y)?,
            Self::ClickAt(x, y) => tester.send(&[
                Event::Moved(Pointer::Mouse, Point::new(*x, *y)),
                Event::Down(Pointer::Mouse),
                Event::Up(Pointer::Mouse),
            ]),
            Self::Press(label) => tester.press(label)?,
            Self::Release => tester.release(),
            Self::Type(text) => tester.type_text(text),
            Self::Close => tester.send(&[Event::CloseAsked]),
            Self::Wait(time) => tester.wait(*time),
            Self::Leave => tester.send(&[Event::Moved(Pointer::Mouse, OUTSIDE)]),
        }
        Ok(())
    }
}

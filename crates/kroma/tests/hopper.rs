//! Draws, takes it back and changes the film, as in the hopper example.

#[path = "../examples/hopper/art.rs"]
mod art;
#[path = "../examples/hopper/bench.rs"]
mod bench;
#[path = "../examples/hopper/sprite.rs"]
mod sprite;

use kroma::Point;
use kroma::testing::{Event, Pointer, TestError, Tester};
use sprite::{CLEAR, Frame, HEIGHT, History, Sprite, WIDTH};

fn cells(frame: &Frame, color: u8) -> usize {
    let runs = frame.runs().into_iter();
    runs.filter(|run| run.color == color)
        .map(|run| run.length)
        .sum()
}

#[test]
fn a_fast_hand_leaves_no_gaps() {
    let mut frame = Sprite::frog().frames.remove(0);
    let before = cells(&frame, 12);
    frame.line((0, 0), (WIDTH - 1, 3), 12);
    assert_eq!(cells(&frame, 12) - before, WIDTH);
}

#[test]
fn the_bucket_stops_at_other_colors_and_at_the_edges() {
    let mut frame = Sprite::frog().frames.remove(0);
    let frog = WIDTH * HEIGHT - cells(&frame, 12) - empty(&frame);
    frame.fill((0, 0), 12);
    assert_eq!(empty(&frame), WIDTH * HEIGHT - frog - cells(&frame, 12));
    assert!(cells(&frame, 12) > WIDTH);
}

fn empty(frame: &Frame) -> usize {
    let places = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    places.filter(|&cell| frame.at(cell) == CLEAR).count()
}

#[test]
fn every_change_can_be_taken_back_and_made_again() {
    let (mut sprite, mut history) = (Sprite::frog(), History::default());
    let first = sprite.clone();
    history.remember(&sprite);
    sprite.frames[0].fill((0, 0), 9);
    let changed = sprite.clone();
    history.undo(&mut sprite);
    assert!(sprite == first && !history.can_undo());
    history.redo(&mut sprite);
    assert!(sprite == changed && !history.can_redo());
}

fn app() -> Tester {
    let mut bench = bench::Bench::new();
    let app = Tester::new(move |ui| bench.show(ui))
        .calm()
        .theme(art::theme())
        .window(1240.0, 790.0, 1.0);
    art::FILES
        .into_iter()
        .fold(app, |app, file| app.add_font(file))
}

#[test]
fn the_pencil_draws_and_ctrl_z_takes_it_back() -> Result<(), TestError> {
    let mut app = app();
    app.click("Color 9")?;
    let area = app.area("Drawing")?;
    let corner = Point::new(area.x + 10.0, area.y + 10.0);
    let before = app.screenshot()?.pixel(corner.x as u32, corner.y as u32);
    app.send(&[
        Event::Moved(Pointer::Mouse, corner),
        Event::Down(Pointer::Mouse),
        Event::Up(Pointer::Mouse),
        Event::Moved(Pointer::Mouse, Point::new(1.0, 1.0)),
    ]);
    let drawn = app.screenshot()?.pixel(corner.x as u32, corner.y as u32);
    assert_eq!(drawn, Some([0xc8, 0x45, 0x3b, 0xff]));
    app.shortcut("Ctrl+Z");
    assert_eq!(
        app.screenshot()?.pixel(corner.x as u32, corner.y as u32),
        before
    );
    Ok(())
}

#[test]
fn the_film_can_shrink_to_one_picture_and_no_further() -> Result<(), TestError> {
    let mut app = app();
    app.shortcut("Ctrl+D");
    assert!(app.has("Picture 7"));
    for _ in 0..8 {
        app.right_click("Picture 1")?;
        app.click("Delete")?;
    }
    assert!(app.has("Picture 1") && !app.has("Picture 2"));
    app.shortcut("Ctrl+Z");
    assert!(app.has("Picture 2"));
    Ok(())
}

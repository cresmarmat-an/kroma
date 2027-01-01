use std::cell::RefCell;

use super::*;
use crate::builder::ElementRef;
use crate::color::{BLACK, WHITE};
use crate::edit::TextLine;
use crate::input::{Key, Pointer};
use crate::layout::Length;
use crate::look::label_look;
use crate::paint::Drawing;
use crate::path::Path;
use crate::shader::{Inputs, Shader};
use crate::style::Style;
use crate::text::{FontError, GlyphImage, ShapedText, TextSpec};

mod typing;
mod windows;

/// Text where every letter is 10 wide and 20 tall.
struct Blocks;

impl TextEngine for Blocks {
    fn shape(&mut self, spec: &TextSpec, _: Option<f32>, _: f32) -> ShapedText {
        let size = Size::new(spec.text.chars().count() as f32 * 10.0, 20.0);
        ShapedText {
            size,
            runs: Vec::new(),
        }
    }

    fn lines(&mut self, _: &TextSpec, _: Option<f32>, _: f32) -> Vec<TextLine> {
        Vec::new()
    }

    fn draw(&mut self, _: u32, _: f32, _: u32, _: f32) -> GlyphImage {
        GlyphImage::default()
    }

    fn add_font(&mut self, _: Vec<u8>) -> Result<Vec<String>, FontError> {
        Err(FontError::NotAFont)
    }

    fn font_names(&mut self) -> Rc<[String]> {
        Rc::default()
    }
}

const VIEWPORT: Viewport = Viewport {
    size: Size::new(400.0, 300.0),
    scale: 1.0,
    covered: Insets::all(0.0),
};
const FRAME: Duration = Duration::from_millis(16);

fn button(ui: &mut Builder, label: &str) -> ElementRef {
    ui.add(Element {
        style: Style::new()
            .fill(WHITE)
            .text(BLACK)
            .hovered(|s| s.scale(2.0)),
        look: Rc::new(label_look),
        fits_label: true,
        sense: Sense::Click,
        ..Element::new("button", Role::Button, label)
    })
}

fn frame<'a>(engine: &'a mut Engine, view: &mut View) -> Frame<'a> {
    engine.frame(view, &mut Blocks, VIEWPORT, FRAME)
}

fn click(engine: &mut Engine, point: Point) {
    engine.handle(Event::Moved(Pointer::Mouse, point));
    engine.handle(Event::Down(Pointer::Mouse));
    engine.handle(Event::Up(Pointer::Mouse));
}

#[test]
fn a_press_that_is_over_before_the_next_frame_is_still_seen() {
    for sense in [Sense::Drag, Sense::Move] {
        let mut engine = Engine::new(Theme::dark());
        let seen = RefCell::new(Vec::new());
        let mut view = |ui: &mut Builder| {
            let pad = ui.add(Element {
                sense,
                layout: BoxLayout {
                    width: Length::Px(100.0),
                    height: Length::Px(50.0),
                    ..BoxLayout::default()
                },
                ..Element::new("pad", Role::Image, "Pad")
            });
            seen.borrow_mut().extend(ui.held_at(pad));
        };
        engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
        let corner = engine.semantics()[1].area;
        let at = |x: f32| Point::new(corner.x + x, corner.y + 20.0);
        click(&mut engine, at(30.0));
        engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
        assert_eq!(seen.take(), [Point::new(30.0, 20.0)], "with {sense:?}");
        engine.refresh();
        engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
        assert!(seen.take().is_empty(), "it is over");

        // What is dragged away and let go between two frames ends where it was let go.
        engine.handle(Event::Moved(Pointer::Mouse, at(10.0)));
        engine.handle(Event::Down(Pointer::Mouse));
        engine.handle(Event::Moved(Pointer::Mouse, at(90.0)));
        engine.handle(Event::Up(Pointer::Mouse));
        engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
        assert_eq!(seen.take(), [Point::new(90.0, 20.0)]);
    }
}

#[test]
fn the_first_frame_already_has_the_zoom_of_the_app() {
    let mut engine = Engine::new(Theme::dark());
    let mut view = |ui: &mut Builder| {
        ui.set_zoom(1.5);
        button(ui, "Save");
    };
    assert_eq!(frame(&mut engine, &mut view).scale, 1.5);
    let width = engine.semantics()[0].area.width;
    assert_eq!(
        width, VIEWPORT.size.width,
        "the window is as large as before"
    );
}

/// The middle of the first element, given the window's own padding.
const FIRST: Point = Point::new(30.0, 30.0);

#[test]
fn a_click_shows_in_the_same_frame() {
    let mut engine = Engine::new(Theme::dark());
    let mut count = 0;
    let mut view = |ui: &mut Builder| {
        let add = button(ui, &format!("{count}"));
        if ui.interaction(add).clicks > 0 {
            count += 1;
        }
    };
    frame(&mut engine, &mut view);
    click(&mut engine, FIRST);
    click(&mut engine, FIRST);
    frame(&mut engine, &mut view);
    assert_eq!(&*engine.semantics()[1].label, "2");
}

#[test]
fn hovering_draws_without_running_the_app() {
    let mut engine = Engine::new(Theme::dark());
    let mut runs = 0;
    let mut view = |ui: &mut Builder| {
        runs += 1;
        button(ui, "Hover me");
    };
    frame(&mut engine, &mut view);
    assert!(engine.handle(Event::Moved(Pointer::Mouse, FIRST)));
    assert!(frame(&mut engine, &mut view).moving);
    while frame(&mut engine, &mut view).moving {}
    assert_eq!(runs, 1);
}

#[test]
fn asking_about_hover_runs_the_app_on_hover() {
    let mut engine = Engine::new(Theme::dark());
    let mut hovered = false;
    let mut view = |ui: &mut Builder| {
        let element = button(ui, "Hover me");
        hovered = ui.is_hovered(element);
    };
    frame(&mut engine, &mut view);
    engine.handle(Event::Moved(Pointer::Mouse, FIRST));
    frame(&mut engine, &mut view);
    assert!(hovered);
}

#[test]
fn movement_can_be_turned_off() {
    let mut engine = Engine::new(Theme::dark().motion(0.0));
    let mut view = |ui: &mut Builder| {
        button(ui, "Still");
    };
    frame(&mut engine, &mut view);
    engine.handle(Event::Moved(Pointer::Mouse, FIRST));
    assert!(!frame(&mut engine, &mut view).moving);
}

#[test]
fn disabled_buttons_do_nothing() {
    let mut engine = Engine::new(Theme::dark());
    let mut clicked = false;
    let mut view = |ui: &mut Builder| {
        let element = button(ui, "Off");
        ui.set_disabled(element, true);
        clicked |= ui.interaction(element).clicks > 0;
    };
    frame(&mut engine, &mut view);
    click(&mut engine, FIRST);
    frame(&mut engine, &mut view);
    assert!(!clicked);
}

#[test]
fn focus_rings_are_drawn_over_any_look() {
    let mut engine = Engine::new(Theme::dark());
    let mut view = |ui: &mut Builder| {
        let element = button(ui, "Bare");
        ui.redraw_with(element, Rc::new(|_: &mut Painter, _: &State| {}));
    };
    let before = frame(&mut engine, &mut view).primitives.len();
    engine.handle(Event::Key {
        key: Key::Tab,
        down: true,
        held: Held::default(),
    });
    assert_eq!(frame(&mut engine, &mut view).primitives.len(), before + 1);
}

#[test]
fn a_look_can_not_paint_over_its_neighbors() {
    let mut engine = Engine::new(Theme::dark());
    let everywhere = |paint: &mut Painter, _: &State| {
        paint.rect(Area::new(0.0, 0.0, 400.0, 300.0), WHITE);
    };
    let mut view = |ui: &mut Builder| {
        let element = button(ui, "Greedy");
        ui.redraw_with(element, Rc::new(everywhere));
    };
    let frame = frame(&mut engine, &mut view);
    let greedy = frame.primitives.last().expect("the look drew a shape");
    assert_eq!(greedy.clip.area, Area::new(16.0, 16.0, 76.0, 36.0));
}

#[test]
fn a_round_cut_stays_round_at_the_edge_of_the_window() {
    let mut engine = Engine::new(Theme::dark());
    let round = |paint: &mut Painter, state: &State| {
        paint.clipped(state.area, 40.0, |paint| paint.rect(state.area, WHITE));
    };
    let mut view = |ui: &mut Builder| {
        let mut element = Element::new("disc", Role::Image, "Disc");
        element.look = Rc::new(round);
        element.layout = BoxLayout {
            place: Some(Point::new(-60.0, -60.0)),
            width: Length::Px(80.0),
            height: Length::Px(80.0),
            ..BoxLayout::default()
        };
        ui.add(element);
    };
    let frame = frame(&mut engine, &mut view);
    let disc = frame.primitives.last().expect("the look drew a shape");
    assert_eq!(disc.clip.radius, 40.0);
}

#[test]
fn pressing_works_after_the_pressed_element_is_gone() {
    let mut engine = Engine::new(Theme::dark());
    let mut shown = true;
    frame(&mut engine, &mut |ui: &mut Builder| {
        button(ui, "Bye");
    });
    engine.handle(Event::Moved(Pointer::Mouse, FIRST));
    engine.handle(Event::Down(Pointer::Mouse));
    engine.refresh();
    frame(&mut engine, &mut |_: &mut Builder| shown = false);
    engine.handle(Event::Up(Pointer::Mouse));
    assert!(!shown);
    assert_eq!(engine.focus(), None);
}

#[test]
fn edges_land_on_physical_pixels() {
    let snapped = snap(Area::new(10.3, 0.2, 20.5, 10.0), 1.5);
    for edge in [snapped.x, snapped.y, snapped.right(), snapped.bottom()] {
        let physical = edge * 1.5;
        assert!((physical - physical.round()).abs() < 1e-3, "{edge}");
    }
}

#[test]
fn low_contrast_is_reported_on_solid_colors_only() {
    let mut engine = Engine::new(Theme::dark());
    frame(&mut engine, &mut |ui: &mut Builder| {
        let bad = button(ui, "Bad");
        ui.restyle(bad, Style::new().fill(WHITE).text(WHITE));
        let glass = button(ui, "Glass");
        ui.restyle(glass, Style::new().fill(WHITE.alpha(0.1)).text(WHITE));
    });
    assert_eq!(engine.warned.len(), 1);
    assert!(engine.warned.iter().all(|warning| warning.contains("Bad")));
}

#[test]
fn a_turned_group_is_hit_where_it_shows() {
    let mut engine = Engine::new(Theme::dark());
    let mut clicks = 0;
    let mut view = |ui: &mut Builder| {
        let group = Element {
            layout: BoxLayout {
                width: 200.0.into(),
                height: 200.0.into(),
                ..BoxLayout::default()
            },
            ..window_element(&Theme::dark(), Insets::default())
        };
        let group = ui.nest(group, |ui| {
            let element = button(ui, "Turned");
            clicks += ui.interaction(element).clicks;
        });
        ui.relayout(group, |layout| layout.padding = Insets::default());
        ui.restyle(group, Style::new().turn(90.0));
    };
    frame(&mut engine, &mut view);
    // The group turns around (124, 124), which takes its top left corner to its top right one.
    for position in [Point::new(30.0, 30.0), Point::new(218.0, 30.0)] {
        click(&mut engine, position);
        frame(&mut engine, &mut view);
    }
    assert_eq!(clicks, 1);
}

#[test]
fn only_the_form_of_a_control_reacts() {
    let mut engine = Engine::new(Theme::dark());
    let mut clicks = 0;
    let mut view = |ui: &mut Builder| {
        let element = button(ui, "Corner");
        ui.set_form(
            element,
            Path::polygon(&[(0.0, 0.0), (20.0, 0.0), (0.0, 20.0)].map(Point::from)),
        );
        clicks += ui.interaction(element).clicks;
    };
    frame(&mut engine, &mut view);
    for position in [Point::new(28.0, 28.0), Point::new(42.0, 42.0)] {
        click(&mut engine, position);
        frame(&mut engine, &mut view);
    }
    assert_eq!(clicks, 1);
}

#[test]
fn an_element_can_follow_the_mouse_and_use_the_wheel() {
    let seen = Rc::new(RefCell::new((None, 0.0)));
    let noted = seen.clone();
    let mut view = move |ui: &mut Builder| {
        let pad = button(ui, "Pad");
        let place = ui.hovered_at(pad);
        noted.borrow_mut().0 = place;
        noted.borrow_mut().1 += ui.scrolled(pad).y;
    };
    let mut engine = Engine::new(Theme::dark());
    frame(&mut engine, &mut view);
    let area = engine.targets[0].area;
    let on_pad = |x: f32| Point::new(area.x + x, area.y + 5.0);
    for x in [3.0, 8.0] {
        assert!(engine.handle(Event::Moved(Pointer::Mouse, on_pad(x))));
        frame(&mut engine, &mut view);
        assert_eq!(seen.borrow().0, Some(Point::new(x, 5.0)));
    }
    let wheel = Event::Scrolled {
        distance: Point::new(0.0, 30.0),
        smooth: false,
    };
    assert!(engine.handle(wheel.clone()));
    frame(&mut engine, &mut view);
    assert_eq!(seen.borrow().1, 30.0);
    let outside = Point::new(area.right() + 50.0, area.bottom() + 50.0);
    engine.handle(Event::Moved(Pointer::Mouse, outside));
    engine.handle(wheel);
    frame(&mut engine, &mut view);
    assert_eq!(*seen.borrow(), (None, 30.0));
}

#[test]
fn an_app_that_moves_something_gets_every_frame_until_it_is_done() {
    let mut engine = Engine::new(Theme::dark());
    let (mut runs, mut left) = (0, 0.05);
    let mut view = |ui: &mut Builder| {
        runs += 1;
        if left > 0.0 {
            left -= ui.animate();
            // Asking twice doesn't take the time away from anyone.
            assert_eq!(ui.animate(), FRAME.as_secs_f32());
        }
    };
    let mut frames = 0;
    let mut elapsed = FRAME;
    loop {
        let shown = engine.frame(&mut view, &mut Blocks, VIEWPORT, elapsed);
        elapsed = FRAME;
        frames += 1;
        if !shown.running {
            break;
        }
    }
    assert_eq!((frames, runs), (5, 5));
}

#[test]
fn a_long_rest_counts_as_a_short_step() {
    let mut engine = Engine::new(Theme::dark());
    let mut seen = Vec::new();
    let mut view = |ui: &mut Builder| seen.push(ui.animate());
    for elapsed in [Duration::from_hours(1), FRAME] {
        engine.frame(&mut view, &mut Blocks, VIEWPORT, elapsed);
    }
    assert_eq!(seen, [LONGEST_STEP, FRAME.as_secs_f32()]);
}

#[test]
fn a_moving_shader_keeps_the_window_going_unless_the_user_wants_calm() {
    let mut engine = Engine::new(Theme::dark());
    let shader = Shader::moving("");
    let mut view = |ui: &mut Builder| {
        let shader = shader.clone();
        ui.add(Element {
            look: Rc::new(move |paint: &mut Painter, state: &State| {
                let circle = Path::circle(state.area.center(), 5.0);
                paint.shade(&circle, &shader, Inputs::new());
            }),
            ..Element::new("water", Role::Image, "Water")
        });
    };
    let mut time = 0.0;
    for _ in 0..3 {
        let shown = engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
        assert!(shown.running && !shown.moving);
        let drawn = shown.primitives.iter().find_map(|primitive| {
            let Drawing::Shade { time, .. } = primitive.drawing else {
                return None;
            };
            Some(time)
        });
        let now = drawn.expect("the shader is drawn");
        assert!(now > time);
        time = now;
    }
    engine.set_calm(true);
    let shown = engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
    assert!(!shown.running);
}

#[test]
fn what_is_cut_off_can_not_be_hit() {
    let mut engine = Engine::new(Theme::dark());
    let mut clicks = 0;
    let mut view = |ui: &mut Builder| {
        let small = Element {
            layout: BoxLayout {
                width: 20.0.into(),
                height: 20.0.into(),
                ..BoxLayout::default()
            },
            ..window_element(&Theme::dark(), Insets::default())
        };
        let small = ui.nest(small, |ui| {
            let element = button(ui, "Cut");
            clicks += ui.interaction(element).clicks;
        });
        ui.relayout(small, |layout| layout.padding = Insets::default());
        ui.set_clips(small, true);
    };
    frame(&mut engine, &mut view);
    for position in [Point::new(30.0, 30.0), Point::new(60.0, 30.0)] {
        click(&mut engine, position);
        frame(&mut engine, &mut view);
    }
    assert_eq!(clicks, 1);
}

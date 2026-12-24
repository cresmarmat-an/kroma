use super::*;
use crate::builder::ElementRef;
use crate::color::{BLACK, WHITE};
use crate::input::{Key, Pointer};
use crate::look::label_look;
use crate::text::{GlyphImage, ShapedText, TextSpec};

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

    fn draw(&mut self, _: u32, _: f32, _: u32, _: f32) -> GlyphImage {
        GlyphImage::default()
    }
}

const VIEWPORT: Viewport = Viewport {
    size: Size::new(400.0, 300.0),
    scale: 1.0,
};
const FRAME: Duration = Duration::from_millis(16);

fn button(ui: &mut Builder, label: &str) -> ElementRef {
    ui.add(Element {
        name: "button",
        role: Role::Button,
        label: label.into(),
        layout: BoxLayout::default(),
        style: Style::new()
            .fill(WHITE)
            .text(BLACK)
            .hovered(|s| s.scale(2.0)),
        look: Rc::new(label_look),
        spill: None,
        fits_label: true,
        sense: Sense::Click,
        value: None,
        on: None,
        disabled: false,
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
        shift: false,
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
    let Some(Primitive::Shape(shape)) = frame.primitives.last() else {
        panic!("the look drew a shape");
    };
    assert_eq!(shape.clip, Area::new(16.0, 16.0, 76.0, 36.0));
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

//! Runs programs that an app brings itself, and checks what they draw.

use std::rc::Rc;
use std::time::Duration;

use kroma::testing::{Screenshot, TestError, Tester};
use kroma::{
    Area, BLACK, Color, Grid, Image, Inputs, Painter, Path, Role, Shader, State, WHITE, rgb,
};

const RED: Color = rgb(0xff0000);
const BLUE: Color = rgb(0x0000ff);
const SIDE: f32 = 100.0;

/// A black window of 100 by 100 with something drawn on it.
fn window(look: impl Fn(&mut Painter) + 'static) -> Tester {
    let look = Rc::new(look);
    Tester::new(move |ui| {
        let look = look.clone();
        let edge = ui.theme().spacing * 3.0;
        ui.at(-edge, -edge, |ui| {
            ui.custom(Role::Image, "Canvas").size(SIDE, SIDE).draw(
                move |paint: &mut Painter, canvas: &State| {
                    paint.rect(canvas.area, BLACK);
                    look(paint);
                },
            );
        });
    })
    .window(SIDE, SIDE, 1.0)
}

/// The left three quarters of the window.
fn wide() -> Path {
    Path::rounded(Area::new(0.0, 0.0, 75.0, SIDE), [0.0; 4])
}

fn shaded(code: &'static str, inputs: Inputs) -> Result<Screenshot, TestError> {
    let shader = Shader::new(code);
    window(move |paint| paint.shade(&wide(), &shader, inputs.clone())).screenshot()
}

fn check(picture: &Screenshot, expected: &[(u32, u32, Color)]) {
    for &(x, y, color) in expected {
        let found = picture.pixel(x, y).expect("the pixel is in the picture");
        let wanted = [color.red, color.green, color.blue].map(|part| (part * 255.0).round() as i32);
        let is_close = found
            .iter()
            .zip(wanted)
            .all(|(&found, wanted)| (i32::from(found) - wanted).abs() <= 4);
        assert!(is_close, "({x}, {y}) is {found:?} and not {wanted:?}");
    }
}

#[test]
fn a_shader_knows_which_pixel_it_is() -> Result<(), TestError> {
    let picture = shaded(
        "fn shade(spot: Spot) -> vec4f {
            let right = step(0.5, spot.place.x);
            let low = step(60.0, spot.point.y);
            let is_right_size = all(spot.size == vec2f(75.0, 100.0)) && spot.pixel == 1.0;
            return vec4f(right, select(0.0, 1.0, is_right_size), low, 1.0);
        }",
        Inputs::new(),
    )?;
    let expected = [
        (10, 10, rgb(0x00ff00)),
        (60, 10, rgb(0xffff00)),
        (10, 90, rgb(0x00ffff)),
        (90, 50, BLACK),
    ];
    check(&picture, &expected);
    Ok(())
}

#[test]
fn a_shader_gets_its_inputs_by_name() -> Result<(), TestError> {
    let picture = shaded(
        "fn shade(spot: Spot) -> vec4f {
            if spot.point.y < values.line {
                return values.tint;
            }
            return vec4f(values.pair.y, values.pair.x, 0.0, 1.0);
        }",
        Inputs::new()
            .set("line", 50.0)
            .set("tint", BLUE)
            .set("pair", (0.0, 1.0)),
    )?;
    check(&picture, &[(30, 20, BLUE), (30, 80, RED)]);
    Ok(())
}

#[test]
fn a_shader_looks_up_pictures_and_grids() -> Result<(), TestError> {
    let halves = [[255, 0, 0, 255].repeat(10), [0, 0, 255, 255].repeat(10)].concat();
    let image = Image::from_rgba(20, 20, halves.repeat(20)).expect("the size is right");
    let grid = Grid::from_fn(1, 2, |_, y| [y as f32, 0.0, 0.0, 0.0]);
    let whole = Area::new(0.0, 0.0, SIDE, SIDE);
    let picture = shaded(
        "fn shade(spot: Spot) -> vec4f {
            return photo(spot.place) * (1.0 - heights(spot.place).x);
        }",
        Inputs::new()
            .image_over("photo", &image, whole)
            .grid("heights", &grid),
    )?;
    let expected = [
        (10, 10, RED),
        (72, 10, BLUE),
        (10, 90, BLACK),
        (10, 50, Color { red: 0.25, ..BLACK }),
    ];
    // Half as red, and half as solid.
    check(&picture, &expected);
    Ok(())
}

#[test]
fn a_shader_only_shows_inside_its_shape() -> Result<(), TestError> {
    let shader = Shader::new("fn shade(spot: Spot) -> vec4f { return vec4f(1.0); }");
    let mut window = window(move |paint| {
        let ring = Path::circle((50.0, 50.0), 40.0).hole(&Path::circle((50.0, 50.0), 20.0));
        paint.clipped(Area::new(0.0, 0.0, SIDE, 50.0), 0.0, |paint| {
            paint.faded(0.5, |paint| paint.shade(&ring, &shader, Inputs::new()));
        });
    });
    let gray = rgb(0x808080);
    let expected = [
        (50, 20, gray),
        (50, 40, BLACK),
        (5, 5, BLACK),
        (50, 80, BLACK),
    ];
    check(&window.screenshot()?, &expected);
    Ok(())
}

#[test]
fn a_mistake_is_explained_with_its_line_and_never_ends_the_app() {
    let broken =
        "fn shade(spot: Spot) -> vec4f {\n    let size = spot.sise;\n    return vec4f(1.0);\n}";
    let missing = "fn color() -> vec4f { return vec4f(1.0); }";
    let cases = [
        (broken, "line 2"),
        (
            "fn shade(spot: Spot) -> vec4f { return vec4f(1.0) }",
            "line 1",
        ),
        (
            "fn shade(spot: Spot) -> vec4f { return values.speed; }",
            "line 1",
        ),
        (missing, "fn shade(spot: Spot) -> vec4f"),
        ("", "fn shade(spot: Spot) -> vec4f"),
    ];
    for (code, expected) in cases {
        let shader = Shader::new(code);
        let mut window = window(move |paint| paint.shade(&wide(), &shader, Inputs::new()));
        // It is said again as long as it is true.
        for _ in 0..2 {
            let Err(TestError::Render(error)) = window.screenshot() else {
                panic!("{code} has a mistake");
            };
            let message = error.to_string();
            println!("{message}\n");
            assert!(message.contains(expected), "{message}");
        }
    }
}

#[test]
fn time_passes_for_moving_shaders_only() -> Result<(), TestError> {
    let code = "fn shade(spot: Spot) -> vec4f { return vec4f(step(0.5, spot.time)); }";
    for (shader, calm, expected) in [
        (Shader::moving(code), false, WHITE),
        (Shader::moving(code), true, BLACK),
        (Shader::new(code), false, BLACK),
    ] {
        let mut window = window(move |paint| {
            paint.shade(&wide(), &shader, Inputs::new());
        });
        if calm {
            window = window.calm();
        }
        window.wait(Duration::from_secs(1));
        check(&window.screenshot()?, &[(30, 30, expected)]);
    }
    Ok(())
}

#[test]
fn several_uses_of_one_shader_keep_their_own_inputs() -> Result<(), TestError> {
    let shader = Shader::new("fn shade(spot: Spot) -> vec4f { return values.tint; }");
    let mut window = window(move |paint| {
        for (index, tint) in [RED, WHITE, BLUE].into_iter().enumerate() {
            let row = Area::new(0.0, index as f32 * 30.0, SIDE, 25.0);
            let inputs = Inputs::new().set("tint", tint);
            paint.shade(&Path::rounded(row, [5.0; 4]), &shader, inputs);
        }
    });
    check(
        &window.screenshot()?,
        &[
            (50, 10, RED),
            (50, 40, WHITE),
            (50, 70, BLUE),
            (50, 27, BLACK),
        ],
    );
    Ok(())
}

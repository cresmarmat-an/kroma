//! Frosted glass, ways of mixing colors, and shaders that see what is behind them.

use kroma::testing::{Screenshot, TestError, Tester};
use kroma::{
    Area, BLACK, Blend, Color, Inputs, Painter, Path, Role, Shader, State, Style, Theme, WHITE, rgb,
};

const SIZE: f32 = 200.0;
/// The space that a window keeps at its edge.
const EDGE: f32 = 24.0;

/// Draws in a window of this size, and takes a picture.
fn drawn(scale: f32, draw: impl Fn(&mut Painter) + 'static) -> Result<Screenshot, TestError> {
    let draw = std::rc::Rc::new(draw);
    let mut app = Tester::new(move |ui| {
        let draw = draw.clone();
        ui.at(-EDGE, -EDGE, |ui| {
            ui.custom(Role::Image, "Canvas")
                .size(SIZE, SIZE)
                .draw(move |paint: &mut Painter, _: &State| draw(paint));
        });
    })
    .window(SIZE, SIZE, scale);
    app.screenshot()
}

fn whole() -> Area {
    Area::new(0.0, 0.0, SIZE, SIZE)
}

fn left_half() -> Area {
    Area::new(0.0, 0.0, SIZE / 2.0, SIZE)
}

fn red(shot: &Screenshot, x: u32, y: u32) -> f32 {
    f32::from(shot.pixel(x, y).expect("the pixel is in the picture")[0]) / 255.0
}

/// The share of a bell curve below a number of its spreads.
fn below(x: f32) -> f32 {
    let steps = 2000;
    let width = (x + 8.0) / steps as f32;
    let heights = (0..steps).map(|step| {
        let at = -8.0 + (step as f32 + 0.5) * width;
        (-0.5 * at * at).exp()
    });
    heights.sum::<f32>() * width / std::f32::consts::TAU.sqrt()
}

#[test]
fn glass_blurs_what_is_behind_it_like_a_bell_curve() -> Result<(), TestError> {
    for (scale, blur) in [
        (1.0, 6.0),
        (1.0, 16.0),
        (2.0, 16.0),
        (1.0, 40.0),
        (1.0, 57.0),
    ] {
        let shot = drawn(scale, move |paint| {
            paint.rect(whole(), WHITE);
            paint.rect(left_half(), BLACK);
            paint.backdrop_blur(Area::new(0.0, 50.0, SIZE, 100.0), 0.0, blur);
        })?;
        let spread = blur * scale / 2.0;
        let edge = SIZE * scale / 2.0;
        let mut worst = 0.0_f32;
        for step in -20..=20 {
            let x = edge + step as f32 * spread / 8.0;
            let expected = below((x.floor() + 0.5 - edge) / spread);
            let found = red(&shot, x as u32, (SIZE * scale / 2.0) as u32);
            worst = worst.max((found - expected).abs());
        }
        assert!(
            worst < 0.05,
            "blur {blur} at scale {scale} is off by {worst}"
        );
        // Outside the glass, the edge is as sharp as it was.
        let line = (20.0 * scale) as u32;
        assert_eq!(red(&shot, edge as u32 - 1, line), 0.0);
        assert_eq!(red(&shot, edge as u32, line), 1.0);
    }
    Ok(())
}

#[test]
fn a_blur_grows_evenly_from_nothing() -> Result<(), TestError> {
    let mut before = 0.0;
    for step in 0..40 {
        let blur = step as f32 * 0.5;
        let shot = drawn(1.0, move |paint| {
            paint.rect(whole(), WHITE);
            paint.rect(left_half(), BLACK);
            paint.backdrop_blur(whole(), 0.0, blur);
        })?;
        let beside = red(&shot, 97, 100);
        assert!(beside >= before - 0.004, "{blur} is sharper than less");
        assert!(
            beside - before < 0.12,
            "{blur} jumps from {before} to {beside}"
        );
        before = beside;
    }
    assert!(before > 0.2);
    Ok(())
}

#[test]
fn a_blurred_even_color_stays_as_it_is() -> Result<(), TestError> {
    let color = rgb(0x3366CC);
    let shot = drawn(1.0, move |paint| {
        paint.rect(whole(), color);
        paint.backdrop_blur(Area::new(20.0, 20.0, 160.0, 160.0), 24.0, 30.0);
    })?;
    let pixels = shot.pixels.as_chunks::<4>().0;
    let is_same = |pixel: &[u8; 4]| {
        let mut parts = pixel.iter().zip([0x33, 0x66, 0xCC, 0xFF]);
        parts.all(|(&is, wanted): (&u8, i32)| (i32::from(is) - wanted).abs() <= 1)
    };
    assert!(
        pixels.iter().all(is_same),
        "also at the edges of the window"
    );
    Ok(())
}

#[test]
fn a_control_can_be_glass_without_showing_its_shadow() -> Result<(), TestError> {
    let shot = |shadow: bool| {
        let mut theme = Theme::light();
        theme.background = WHITE;
        let mut app = Tester::new(move |ui| {
            let mut style = Style::new()
                .fill(WHITE.alpha(0.2))
                .radius(12.0)
                .backdrop_blur(20.0);
            if shadow {
                style = style.shadow(BLACK, 0.0, 20.0);
            }
            ui.at(50.0 - EDGE, 50.0 - EDGE, |ui| {
                ui.column(|_| ()).width(100.0).height(100.0).style(style);
            });
        })
        .theme(theme)
        .window(SIZE, SIZE, 1.0);
        app.screenshot()
    };
    let (with, without) = (shot(true)?, shot(false)?);
    assert_eq!(red(&without, 100, 100), 1.0);
    assert_eq!(red(&with, 100, 100), 1.0, "the shadow is only around it");
    assert!(red(&with, 45, 100) < 0.7);
    Ok(())
}

#[test]
fn later_glass_shows_what_was_drawn_on_earlier_glass() -> Result<(), TestError> {
    let shot = drawn(1.0, |paint| {
        paint.rect(whole(), WHITE);
        paint.backdrop_blur(Area::new(10.0, 10.0, 80.0, 180.0), 0.0, 10.0);
        paint.rect(Area::new(10.0, 10.0, 180.0, 90.0), BLACK);
        paint.backdrop_blur(Area::new(110.0, 10.0, 80.0, 180.0), 0.0, 10.0);
    })?;
    assert!(red(&shot, 150, 50) < 0.01 && red(&shot, 150, 160) > 0.99);
    let middle = red(&shot, 150, 100);
    assert!((0.4..0.6).contains(&middle), "{middle}");
    assert_eq!(red(&shot, 50, 100), 1.0);
    Ok(())
}

#[test]
fn colors_mix_as_in_other_programs() -> Result<(), TestError> {
    let (below, above) = (rgb(0x8040C0), rgb(0x40C0A0));
    let parts = |color: Color| [color.red, color.green, color.blue];
    let mixed = |blend: Blend, below: f32, above: f32| match blend {
        Blend::Multiply => below * above,
        Blend::Screen => 1.0 - (1.0 - below) * (1.0 - above),
        Blend::Add => (below + above).min(1.0),
        _ => above,
    };
    for blend in [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Add] {
        for opacity in [1.0, 0.5] {
            let shot = drawn(1.0, move |paint| {
                paint.rect(whole(), below);
                paint.blended(blend, |paint| {
                    let above = above.alpha(opacity);
                    // An upright box, one of any form, and a program each take a way of their own.
                    paint.rect(Area::new(10.0, 10.0, 50.0, 50.0), above);
                    let path = Path::rounded(Area::new(70.0, 10.0, 50.0, 50.0), [9.0; 4]);
                    paint.fill(&path, above);
                    let code = "fn shade(spot: Spot) -> vec4f { return values.color; }";
                    let path = Path::rounded(Area::new(130.0, 10.0, 50.0, 50.0), [9.0; 4]);
                    paint.shade(&path, &Shader::new(code), Inputs::new().set("color", above));
                });
                paint.rect(Area::new(10.0, 100.0, 50.0, 50.0), above);
            })?;
            for x in [35, 95, 155] {
                let found = shot.pixel(x, 35).expect("it is in the picture");
                let expected = parts(below).into_iter().zip(parts(above));
                for (found, (below, above)) in found.into_iter().zip(expected) {
                    // Added light is dimmed by its opacity first. The others are mixed in.
                    let expected = if blend == Blend::Add {
                        (below + above * opacity).min(1.0)
                    } else {
                        below + (mixed(blend, below, above) - below) * opacity
                    };
                    let found = f32::from(found) / 255.0;
                    assert!(
                        (found - expected).abs() < 0.01,
                        "{blend:?} at {x} with {opacity}: {found}, not {expected}"
                    );
                }
            }
            let after = shot.pixel(35, 125).expect("it is in the picture");
            assert_eq!(
                after,
                [0x40, 0xC0, 0xA0, 255],
                "only what is asked for is mixed"
            );
        }
    }
    Ok(())
}

#[test]
fn a_style_mixes_the_control_and_not_what_is_in_it() -> Result<(), TestError> {
    let mut theme = Theme::light();
    theme.background = rgb(0x8080FF);
    let mut app = Tester::new(|ui| {
        ui.at(-EDGE, -EDGE, |ui| {
            ui.column(|ui| {
                ui.column(|_| ())
                    .width(50.0)
                    .height(50.0)
                    .style(Style::new().fill(rgb(0x00FF00)));
            })
            .style(
                Style::new()
                    .fill(rgb(0xFF0000))
                    .padding(25.0, 25.0)
                    .blend(Blend::Multiply),
            );
        });
    })
    .theme(theme)
    .window(SIZE, SIZE, 1.0);
    let shot = app.screenshot()?;
    assert_eq!(shot.pixel(10, 10), Some([0x80, 0, 0, 255]));
    assert_eq!(shot.pixel(50, 50), Some([0, 255, 0, 255]));
    Ok(())
}

#[test]
fn a_shader_sees_what_is_behind_it() -> Result<(), TestError> {
    // It shows the mirror image, so it needs places outside its own.
    let mirror = "fn shade(spot: Spot) -> vec4f {
        return backdrop(vec2f(-spot.place.x, spot.place.y));
    }";
    for turn in [0.0, 90.0] {
        let shot = drawn(1.0, move |paint| {
            paint.rect(whole(), WHITE);
            paint.rect(Area::new(80.0, 0.0, 10.0, SIZE), BLACK);
            let area = Area::new(100.0, 60.0, 80.0, 80.0);
            let path = Path::rounded(area, [0.0; 4]);
            paint.turned(turn, area.center(), |paint| {
                paint.shade(&path, &Shader::new(mirror), Inputs::new());
            });
        })?;
        if turn == 0.0 {
            // The stripe is 10 to 20 pixels left of the shape, so it shows as far inside it.
            assert_eq!(red(&shot, 115, 100), 0.0);
            assert_eq!([red(&shot, 105, 100), red(&shot, 125, 100)], [1.0, 1.0]);
        } else {
            // Turned with the shape, left is up, and there is no stripe above it.
            assert_eq!([red(&shot, 115, 100), red(&shot, 140, 75)], [1.0, 1.0]);
        }
    }
    Ok(())
}

#[test]
fn a_program_with_a_backdrop_of_its_own_keeps_it() -> Result<(), TestError> {
    let own = "fn backdrop(place: vec2f) -> vec4f { return vec4f(0.0, 1.0, 0.0, 1.0); }
        fn shade(spot: Spot) -> vec4f { return backdrop(spot.place); }";
    let picture = kroma::Image::from_rgba(1, 1, vec![0, 255, 0, 255]).expect("one pixel");
    let shot = drawn(1.0, move |paint| {
        paint.rect(whole(), WHITE);
        let left = Path::rounded(Area::new(0.0, 0.0, 50.0, 50.0), [0.0; 4]);
        paint.shade(&left, &Shader::new(own), Inputs::new());
        let right = Path::rounded(Area::new(100.0, 0.0, 50.0, 50.0), [0.0; 4]);
        let code = "fn shade(spot: Spot) -> vec4f { return backdrop(spot.place); }";
        let inputs = Inputs::new().image("backdrop", &picture);
        paint.shade(&right, &Shader::new(code), inputs);
    })?;
    for x in [25, 125] {
        assert_eq!(shot.pixel(x, 25), Some([0, 255, 0, 255]));
    }
    Ok(())
}

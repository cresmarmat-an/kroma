//! Draws with every tool a look has, and checks the pixels that come out.

use std::cell::Cell;
use std::rc::Rc;

use kroma::testing::{Screenshot, TestError, Tester};
use kroma::{
    Area, BLACK, Color, Fill, Image, Painter, Path, Point, Role, Shadow, State, Stroke, Style,
    TextPlace, WHITE, rgb,
};

const RED: Color = rgb(0xff0000);
const BLUE: Color = rgb(0x0000ff);
const SIDE: f32 = 100.0;

/// What a look draws on a black square of 100 by 100 that fills the window.
fn draw(look: impl Fn(&mut Painter) + 'static) -> Result<Screenshot, TestError> {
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
    .screenshot()
}

/// Checks pixels against colors, and allows for the rounding of different GPUs.
fn check(picture: &Screenshot, expected: &[(u32, u32, Color)]) {
    for &(x, y, color) in expected {
        let found = picture.pixel(x, y).expect("the pixel is in the picture");
        let wanted = [color.red, color.green, color.blue].map(|part| (part * 255.0).round() as i32);
        let close = found
            .iter()
            .zip(wanted)
            .all(|(&found, wanted)| (i32::from(found) - wanted).abs() <= 4);
        assert!(close, "({x}, {y}) is {found:?} and not {wanted:?}");
    }
}

#[test]
fn shapes_of_any_form_can_be_filled_and_drawn_as_lines() -> Result<(), TestError> {
    let picture = draw(|paint| {
        let triangle = Path::polygon(&[(10.0, 10.0), (50.0, 10.0), (10.0, 50.0)].map(Point::from));
        paint.fill(&triangle, WHITE);
        paint.stroke(&Path::arc((70.0, 70.0), 20.0, 0.0, 90.0), 6.0, RED);
        paint.line((60.0, 10.0), (90.0, 40.0), 4.0, BLUE);
    })?;
    check(
        &picture,
        &[
            (15, 15, WHITE),
            (45, 45, BLACK),
            (84, 84, RED),
            (70, 70, BLACK),
            (55, 55, BLACK),
            (75, 25, BLUE),
            (85, 15, BLACK),
        ],
    );
    Ok(())
}

#[test]
fn holes_stay_empty() -> Result<(), TestError> {
    let picture = draw(|paint| {
        let ring = Path::circle((50.0, 50.0), 40.0).hole(&Path::circle((50.0, 50.0), 20.0));
        paint.fill(&ring, WHITE);
    })?;
    check(&picture, &[(50, 20, WHITE), (50, 50, BLACK), (5, 5, BLACK)]);
    Ok(())
}

#[test]
fn gradients_run_through_all_their_colors() -> Result<(), TestError> {
    let picture = draw(|paint| {
        let stripes = [(0.0, RED), (0.5, RED), (0.5, BLUE), (1.0, WHITE)];
        paint.rounded(
            Area::new(0.0, 0.0, 100.0, 30.0),
            0.0,
            Fill::straight(0.0, stripes),
        );
        let quarters = [(0.0, RED), (0.5, RED), (0.5, BLUE), (1.0, BLUE)];
        paint.fill(
            &Path::circle((25.0, 65.0), 25.0),
            Fill::around(0.0, quarters),
        );
        let target = [(0.0, WHITE), (0.5, WHITE), (0.5, RED), (1.0, RED)];
        paint.circle(Point::new(75.0, 65.0), 25.0, Fill::outward(target));
    })?;
    check(
        &picture,
        &[
            (10, 10, RED),
            (52, 10, BLUE.mix(WHITE, 0.05)),
            (75, 10, BLUE.mix(WHITE, 0.51)),
            (25, 80, RED),
            (25, 50, BLUE),
            (75, 65, WHITE),
            (75, 45, RED),
        ],
    );
    Ok(())
}

#[test]
fn turned_things_end_up_turned() -> Result<(), TestError> {
    let picture = draw(|paint| {
        paint.turned(90.0, (50.0, 50.0), |paint| {
            paint.rect(Area::new(10.0, 45.0, 40.0, 10.0), RED);
            paint.fill(&Path::circle((80.0, 50.0), 10.0), BLUE);
        });
        paint.turned(45.0, (50.0, 50.0), |paint| {
            paint.rect(Area::new(45.0, 45.0, 10.0, 10.0), WHITE);
        });
    })?;
    check(
        &picture,
        &[
            (50, 20, RED),
            (20, 50, BLACK),
            (50, 80, BLUE),
            (50, 45, WHITE),
            (45, 57, BLACK),
        ],
    );
    Ok(())
}

#[test]
fn round_cuts_apply_to_everything_inside() -> Result<(), TestError> {
    let picture = draw(|paint| {
        paint.clipped(Area::new(10.0, 10.0, 80.0, 80.0), 40.0, |paint| {
            paint.rect(Area::new(0.0, 0.0, 100.0, 100.0), RED);
            paint.turned(45.0, (50.0, 50.0), |paint| {
                paint.rect(Area::new(0.0, 45.0, 100.0, 10.0), WHITE);
            });
        });
    })?;
    check(
        &picture,
        &[
            (50, 12, RED),
            (50, 50, WHITE),
            (25, 25, WHITE),
            (15, 15, BLACK),
            (5, 50, BLACK),
        ],
    );
    Ok(())
}

/// Twice as wide as tall: the left half is red and the right half is blue.
fn red_and_blue() -> Image {
    let half = |color: [u8; 4]| std::iter::repeat_n(color, 20).flatten();
    let row: Vec<u8> = half([255, 0, 0, 255])
        .chain(half([0, 0, 255, 255]))
        .collect();
    Image::from_rgba(40, 20, row.repeat(20)).expect("the size is right")
}

#[test]
fn a_look_chooses_which_part_of_a_picture_shows() -> Result<(), TestError> {
    let image = red_and_blue();
    let picture = draw(move |paint| {
        let area = Area::new(-100.0, 0.0, 200.0, 100.0);
        paint.picture_over(&Path::circle((50.0, 50.0), 40.0), &image, area);
    })?;
    check(&picture, &[(15, 50, BLUE), (85, 50, BLUE), (5, 5, BLACK)]);
    Ok(())
}

#[test]
fn pictures_fill_any_form_without_being_squeezed() -> Result<(), TestError> {
    let image = red_and_blue();
    let picture = draw(move |paint| {
        paint.picture(&Path::circle((50.0, 50.0), 40.0), &image);
    })?;
    check(
        &picture,
        &[
            (30, 50, RED),
            (70, 50, BLUE),
            (12, 12, BLACK),
            (88, 88, BLACK),
        ],
    );
    Ok(())
}

#[test]
fn a_wheel_of_slices_reacts_slice_by_slice() -> Result<(), TestError> {
    let last = Rc::new(Cell::new(None));
    let seen = last.clone();
    let mut app = Tester::new(move |ui| {
        for quarter in 0..4 {
            let start = quarter as f32 * 90.0;
            let slice = Path::slice((50.0, 50.0), 20.0, 50.0, start, start + 90.0);
            ui.at(0.0, 0.0, |ui| {
                let clicked = ui
                    .custom(Role::Button, format!("Slice {quarter}"))
                    .size(SIDE, SIDE)
                    .draw(|_: &mut Painter, _: &State| {})
                    .form(slice)
                    .clicked();
                if clicked {
                    last.set(Some(quarter));
                }
            });
        }
    });
    let corner = app.area("Slice 0")?;
    let mut click = |x: f32, y: f32| {
        use kroma_core::input::{Event, Pointer};
        seen.set(None);
        app.send(&[
            Event::Moved(Pointer::Mouse, Point::new(corner.x + x, corner.y + y)),
            Event::Down(Pointer::Mouse),
            Event::Up(Pointer::Mouse),
        ]);
        seen.get()
    };
    assert_eq!(click(75.0, 75.0), Some(0));
    assert_eq!(click(25.0, 75.0), Some(1));
    assert_eq!(click(25.0, 25.0), Some(2));
    assert_eq!(click(75.0, 25.0), Some(3));
    assert_eq!(click(50.0, 50.0), None, "the hole in the middle");
    assert_eq!(click(2.0, 2.0), None, "outside the ring");
    Ok(())
}

#[test]
fn containers_cut_off_what_sticks_out() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.column(|ui| {
            ui.at(-20.0, -20.0, |ui| {
                ui.custom(Role::Image, "Big")
                    .size(200.0, 200.0)
                    .draw(|paint: &mut Painter, big: &State| paint.rect(big.area, RED));
            });
        })
        .width(60.0)
        .height(60.0)
        .style(Style::new().radius(30.0))
        .clip();
    })
    .window(SIDE, SIDE, 1.0);
    let background = kroma::Theme::dark().background;
    let edge = kroma::Theme::dark().spacing as u32 * 3;
    let picture = app.screenshot()?;
    check(
        &picture,
        &[
            (edge + 30, edge + 30, RED),
            (edge + 2, edge + 2, background),
            (edge + 65, edge + 30, background),
        ],
    );
    Ok(())
}

/// A page full of moving paths must not run out of room for them.
#[test]
fn many_different_paths_keep_showing() -> Result<(), TestError> {
    let frame = Rc::new(Cell::new(0));
    let shown = frame.clone();
    let mut app = Tester::new(move |ui| {
        let step = shown.get() as f32;
        let edge = ui.theme().spacing * 3.0;
        ui.at(-edge, -edge, |ui| {
            ui.custom(Role::Image, "Canvas").size(400.0, 400.0).draw(
                move |paint: &mut Painter, _: &State| {
                    let circle = Path::circle((200.0, 200.0), 150.0 + step);
                    paint.fill(&circle, WHITE);
                    paint.stroke(&circle, Stroke::new(8.0), RED);
                },
            );
        });
    });
    for step in 0..30 {
        frame.set(step);
        app.send(&[kroma_core::input::Event::Blurred]);
        app = app.window(720.0 + step as f32, 480.0, 1.0);
        let picture = app.screenshot()?;
        check(&picture, &[(200, 200, WHITE), (200, 50 - step, RED)]);
    }
    Ok(())
}

/// Shapes that need more room than the GPU has at once are drawn in rounds, and none is missing.
#[test]
fn a_page_with_too_many_shapes_is_drawn_in_rounds() -> Result<(), TestError> {
    /// Each takes the room of the whole window, and all of them more than the GPU has.
    const COUNT: usize = 80;
    const WINDOW: f32 = 1000.0;
    let mut app = Tester::new(|ui| {
        let edge = ui.theme().spacing * 3.0;
        ui.at(-edge, -edge, |ui| {
            ui.custom(Role::Image, "Canvas").size(WINDOW, WINDOW).draw(
                |paint: &mut Painter, canvas: &State| {
                    paint.rect(canvas.area, BLACK);
                    for number in 0..COUNT {
                        let shift = number as f32 * 0.01;
                        let mut comb = vec![Point::new(0.0, WINDOW)];
                        for tooth in 0..200 {
                            let x = tooth as f32 * 5.0 + shift;
                            comb.push(Point::new(x, WINDOW));
                            comb.push(Point::new(x + 2.5, 20.0));
                        }
                        paint.fill(
                            &Path::polygon(&comb),
                            if number % 2 == 0 { WHITE } else { BLUE },
                        );
                        // One dot after each shape says that it was reached.
                        let dot = Area::new(number as f32 * 12.0, 0.0, 10.0, 10.0);
                        paint.fill(&Path::rounded(dot, [2.0; 4]), RED);
                    }
                },
            );
        });
    })
    .window(WINDOW, WINDOW, 1.0);
    let picture = app.screenshot()?;
    for number in 0..COUNT as u32 {
        check(&picture, &[(number * 12 + 5, 5, RED)]);
    }
    // The last shape lies over all others.
    check(&picture, &[(1, 990, BLUE)]);
    Ok(())
}

#[test]
fn a_shape_of_any_form_has_the_same_shadow_as_a_box() -> Result<(), TestError> {
    let area = Area::new(30.0, 25.0, 40.0, 40.0);
    let shadow = Shadow {
        color: WHITE,
        drop: 5.0,
        blur: 16.0,
    };
    let boxed = draw(move |paint| paint.shadow(area, 0.0, shadow))?;
    let free = draw(move |paint| paint.shadow_of(&Path::rounded(area, [0.0; 4]), shadow))?;
    for y in 0..SIDE as u32 {
        for x in 0..SIDE as u32 {
            let shade = |picture: &Screenshot| picture.pixel(x, y).map_or(0, |pixel| pixel[0]);
            let (wanted, found) = (shade(&boxed), shade(&free));
            assert!(
                wanted.abs_diff(found) <= 8,
                "({x}, {y}) is {found} and not {wanted}"
            );
        }
    }
    Ok(())
}

#[test]
fn one_line_can_have_many_colors() -> Result<(), TestError> {
    let line = Area::new(4.0, 30.0, 92.0, 40.0);
    let widest = |picture: &Screenshot, color: usize| {
        let has = |x: u32| {
            let mut pixels = (0..SIDE as u32).filter_map(|y| picture.pixel(x, y));
            pixels.any(|pixel| pixel[color] > 100 && pixel[2 - color] < 60)
        };
        let columns: Vec<u32> = (0..SIDE as u32).filter(|&x| has(x)).collect();
        (columns.first().copied(), columns.last().copied())
    };
    let parts = [("MMM", RED), ("MMM", BLUE)];
    let picture = draw(move |paint| paint.text_in_colors(line, &parts, TextPlace::Line))?;
    let (red, blue) = (widest(&picture, 0), widest(&picture, 2));
    assert!(red.1.is_some() && red.1 < blue.0, "{red:?} {blue:?}");
    // What is cut off ends with a sign in the color of the letters before it.
    let long = [("MMMMMMMMMM", RED), ("MMMMMM", BLUE)];
    let picture = draw(move |paint| paint.text_in_colors(line, &long, TextPlace::Line))?;
    assert_eq!(widest(&picture, 2), (None, None));
    let end = widest(&picture, 0).1.expect("some of it is red");
    assert!((70..=97).contains(&end), "{end}");
    Ok(())
}

#[test]
fn parts_of_one_line_can_be_bold_and_lean() -> Result<(), TestError> {
    let line = Area::new(4.0, 4.0, 92.0, 40.0);
    // How many pixels of each color the letters take.
    let ink = |picture: &Screenshot| {
        let (pixels, _) = picture.pixels.as_chunks::<4>();
        [0, 2].map(|part| pixels.iter().filter(|pixel| pixel[part] > 128).count())
    };
    let of = |red: Style, blue: Style| {
        let picture = draw(move |paint| {
            let parts = [("ll", &red), ("ll", &blue)];
            paint.text_in_styles(line, &parts, BLUE, TextPlace::Line);
        })?;
        Ok::<_, TestError>(ink(&picture))
    };
    let red = Style::new().text(RED);
    let [thin, other] = of(red.clone(), Style::new())?;
    assert!(
        thin > 0 && other > 0,
        "a part without a color takes the usual one"
    );
    let [bold, _] = of(red.clone().font_weight(900.0), Style::new())?;
    assert!(bold > thin + thin / 3, "{bold} is hardly more than {thin}");
    let lean = of(red.italic(true), Style::new())?;
    assert_ne!(lean, [thin, other]);
    Ok(())
}

#[test]
fn a_large_card_looks_the_same_however_it_is_painted() -> Result<(), TestError> {
    let paper = rgb(0xe8e2d4).alpha(0.7);
    // One color goes a faster way than two, even if nobody can tell the two apart.
    let nearly = Color {
        blue: paper.blue + 0.0001,
        ..paper
    };
    let card = |fill: Fill| {
        let mut app = Tester::new(move |ui| {
            let fill = fill.clone();
            ui.margin(0.0);
            ui.custom(Role::Image, "Card").size(500.0, 400.0).draw(
                move |paint: &mut Painter, canvas: &State| {
                    paint.rect(canvas.area, BLUE);
                    let area = Area::new(20.3, 10.0, 440.0, 380.5);
                    paint.clipped(Area::new(0.0, 0.0, 450.2, 400.0), 0.0, |paint| {
                        paint.rounded(area, 12.0, fill.clone());
                    });
                },
            );
        })
        .window(500.0, 400.0, 1.25);
        app.screenshot()
    };
    let (fast, careful) = (
        card(paper.into())?,
        card(Fill::gradient(paper, nearly, 0.0))?,
    );
    for y in 0..500 {
        for x in 0..625 {
            let (fast, careful) = (fast.pixel(x, y), careful.pixel(x, y));
            let pairs = fast
                .into_iter()
                .flatten()
                .zip(careful.into_iter().flatten());
            let differs = pairs.map(|(a, b)| a.abs_diff(b)).max();
            assert!(
                differs.is_some_and(|most| most <= 1),
                "({x}, {y}) is {fast:?} and not {careful:?}"
            );
        }
    }
    Ok(())
}

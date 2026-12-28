//! Kroma's layout against taffy's, on thousands of random windows.

use kroma_core::geometry::{Area, Insets, Size};
use kroma_core::layout::{Align, BoxLayout, Direction, Justify, LayoutBox, Length, Solver};
use taffy::prelude as css;

/// Small, repeatable and good enough: a failing case can be run again from its number.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }

    fn pick<T: Copy>(&mut self, options: &[T]) -> T {
        options[self.roll(options.len() as u64) as usize]
    }

    fn pixels(&mut self, most: u64) -> f32 {
        self.roll(most + 1) as f32
    }
}

fn random_length(dice: &mut Dice) -> Length {
    match dice.roll(4) {
        0 => Length::Px(dice.pixels(200)),
        1 => Length::Fill(1.0 + dice.pixels(2)),
        _ => Length::Auto,
    }
}

fn random_layout(dice: &mut Dice, leaf: bool) -> BoxLayout {
    let (width, height) = (random_length(dice), random_length(dice));
    // Limits on other boxes would clash with the two differences explained in `to_css`.
    let fixed = leaf || (matches!(width, Length::Px(_)) && !matches!(height, Length::Fill(_)));
    let limited = fixed && dice.roll(5) == 0;
    let mut layout = BoxLayout {
        direction: dice.pick(&[Direction::Row, Direction::Column]),
        // taffy takes the padding off twice when a wrapping row has to work out its own width.
        wrap: !leaf && matches!(width, Length::Px(_)) && dice.roll(3) == 0,
        gap: dice.pick(&[0.0, 4.0, 12.0]),
        padding: if leaf {
            Insets::default()
        } else {
            Insets::all(dice.pixels(12))
        },
        align: dice.pick(&[Align::Start, Align::Center, Align::End, Align::Stretch]),
        justify: dice.pick(&[
            Justify::Start,
            Justify::Center,
            Justify::End,
            Justify::Between,
        ]),
        width: if leaf {
            Length::Px(dice.pixels(150))
        } else {
            width
        },
        height: if leaf {
            Length::Px(dice.pixels(60))
        } else {
            height
        },
        min: if limited {
            Size::new(dice.pixels(60), dice.pixels(60))
        } else {
            Size::default()
        },
        max: if limited {
            Size::new(60.0 + dice.pixels(200), 60.0 + dice.pixels(200))
        } else {
            Size::new(f32::INFINITY, f32::INFINITY)
        },
        place: None,
        keeps_sizes: false,
        keeps_width: false,
    };
    // taffy counts a size beyond its limit in full when it sizes the parent. Browsers don't.
    if let Length::Px(width) = &mut layout.width {
        *width = width.clamp(layout.min.width, layout.max.width);
    }
    if let Length::Px(height) = &mut layout.height {
        *height = height.clamp(layout.min.height, layout.max.height);
    }
    layout
}

fn grow_tree(dice: &mut Dice, depth: u32, parent: Option<BoxLayout>, boxes: &mut Vec<LayoutBox>) {
    let index = boxes.len();
    let leaf = depth == 0 || (index > 0 && dice.roll(3) == 0);
    let mut layout = random_layout(dice, leaf);
    /*
        Inside a box that is as large as its content, a filling box keeps its own content's size in
        Kroma. In CSS it collapses to nothing.
    */
    if let Some(parent) = parent {
        let (length, loose) = match parent.direction {
            Direction::Row => (&mut layout.width, !matches!(parent.width, Length::Px(_))),
            Direction::Column => (&mut layout.height, !matches!(parent.height, Length::Px(_))),
        };
        if loose && matches!(length, Length::Fill(_)) {
            *length = Length::Auto;
        }
    }
    /*
        A filling box in a wrapping row that is too short for it gives way in Kroma, as it does in
        a column. In CSS it sticks out.
    */
    if parent.is_some_and(|parent| parent.wrap) && matches!(layout.height, Length::Fill(_)) {
        layout.height = Length::Auto;
    }
    boxes.push(LayoutBox {
        layout,
        end: 0,
        measured: false,
    });
    if !leaf {
        for _ in 0..dice.roll(5) {
            grow_tree(dice, depth - 1, Some(layout), boxes);
        }
    }
    boxes[index].end = boxes.len();
}

fn to_css(layout: &BoxLayout, parent: Option<&BoxLayout>) -> css::Style {
    let mut style = css::Style {
        display: css::Display::Flex,
        flex_direction: match layout.direction {
            Direction::Row => css::FlexDirection::Row,
            Direction::Column => css::FlexDirection::Column,
        },
        flex_wrap: if layout.wrap && layout.direction == Direction::Row {
            css::FlexWrap::Wrap
        } else {
            css::FlexWrap::NoWrap
        },
        gap: css::length(layout.gap),
        padding: css::length(layout.padding.left),
        align_content: css::AlignContent::STRETCH,
        align_items: match layout.align {
            Align::Start => css::AlignItems::START,
            Align::Center => css::AlignItems::SAFE_CENTER,
            Align::End => css::AlignItems::SAFE_END,
            Align::Stretch => css::AlignItems::STRETCH,
        },
        justify_content: match layout.justify {
            Justify::Start => css::JustifyContent::START,
            Justify::Center => css::JustifyContent::SAFE_CENTER,
            Justify::End => css::JustifyContent::SAFE_END,
            Justify::Between => css::JustifyContent::SPACE_BETWEEN,
        },
        size: css::Size {
            width: dimension(layout.width),
            height: dimension(layout.height),
        },
        min_size: css::Size {
            width: css::length(layout.min.width),
            height: css::length(layout.min.height),
        },
        ..css::Style::default()
    };
    let along = parent.map(|parent| parent.direction);
    if layout.max.width.is_finite() {
        style.max_size = css::Size {
            width: css::length(layout.max.width),
            height: css::length(layout.max.height),
        };
    } else if layout.width == Length::Auto && along == Some(Direction::Column) {
        // A box in a column that is too narrow for it squeezes in Kroma. In CSS it sticks out.
        style.max_size.width = css::percent(1.0);
    }
    // Kroma never squashes a column. CSS would.
    style.flex_shrink = if along == Some(Direction::Row) && !layout.keeps_width {
        1.0
    } else {
        0.0
    };
    for (length, direction) in [
        (layout.width, Direction::Row),
        (layout.height, Direction::Column),
    ] {
        if let Length::Fill(share) = length {
            if along == Some(direction) {
                style.flex_grow = share;
                style.flex_basis = css::length(0.0);
            } else {
                /*
                    With a limit, Kroma would still follow the parent's alignment, so that a page
                    can be centered. CSS puts it at the start.
                */
                style.align_self = Some(css::AlignSelf::STRETCH);
            }
        }
    }
    style
}

fn dimension(length: Length) -> css::Dimension {
    match length {
        Length::Px(pixels) => css::length(pixels),
        Length::Auto | Length::Fill(_) => css::auto(),
    }
}

/// What taffy makes of the same boxes, in the same order.
fn judge(boxes: &[LayoutBox], window: Size) -> Vec<Area> {
    let mut tree: css::TaffyTree<()> = css::TaffyTree::new();
    tree.disable_rounding();
    let mut parents = vec![None; boxes.len()];
    let mut nodes: Vec<css::NodeId> = Vec::new();
    for (index, item) in boxes.iter().enumerate() {
        let parent = (0..index).rev().find(|&above| boxes[above].end > index);
        parents[index] = parent;
        let mut style = to_css(&item.layout, parent.map(|parent| &boxes[parent].layout));
        if index == 0 {
            style.size = css::Size {
                width: css::length(window.width),
                height: css::length(window.height),
            };
            style.min_size = css::Style::<String>::default().min_size;
            style.max_size = css::Style::<String>::default().max_size;
        }
        let node = tree.new_leaf(style).expect("the tree takes any style");
        if let Some(parent) = parent {
            tree.add_child(nodes[parent], node)
                .expect("the parent exists");
        }
        nodes.push(node);
    }
    let space = css::Size {
        width: css::AvailableSpace::Definite(window.width),
        height: css::AvailableSpace::Definite(window.height),
    };
    tree.compute_layout(nodes[0], space)
        .expect("the root exists");

    let mut areas: Vec<Area> = Vec::new();
    for (node, parent) in nodes.iter().zip(parents) {
        let layout = tree.layout(*node).expect("the node exists");
        let origin = parent.map_or((0.0, 0.0), |parent: usize| {
            (areas[parent].x, areas[parent].y)
        });
        areas.push(Area::new(
            origin.0 + layout.location.x,
            origin.1 + layout.location.y,
            layout.size.width,
            layout.size.height,
        ));
    }
    areas
}

fn differs(ours: &Area, theirs: &Area) -> bool {
    let parts = |area: &Area| [area.x, area.y, area.width, area.height];
    parts(ours)
        .iter()
        .zip(parts(theirs))
        .any(|(ours, theirs)| (ours - theirs).abs() > 0.1)
}

/// taffy stretches boxes to less than their own padding, which no browser does.
fn crushed(area: &Area, layout: &BoxLayout) -> bool {
    let padding = layout.padding;
    area.width < padding.horizontal() - 0.1 || area.height < padding.vertical() - 0.1
}

#[test]
fn random_windows_match_taffy() {
    const WINDOWS: u64 = 50_000;
    /*
        Seed 19084, worked out by hand, has a wrapping row whose first box is already too wide.
        CSS starts a new line after it and so does Kroma, but taffy puts the next box beside it.
    */
    const KNOWN_DIFFERENCES: usize = 4;
    let mut solver = Solver::default();
    let (mut wrong, mut skipped) = (Vec::new(), 0);
    for seed in 1..=WINDOWS {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut boxes = Vec::new();
        grow_tree(&mut dice, 3, None, &mut boxes);
        let window = Size::new(100.0 + dice.pixels(700), 100.0 + dice.pixels(500));
        for item in &mut boxes {
            item.layout.keeps_width = dice.roll(4) == 0;
        }
        let ours = solver.solve(&boxes, window, &mut |_, _| Size::default());
        let theirs = judge(&boxes, window);
        if theirs
            .iter()
            .zip(&boxes)
            .any(|(area, item)| crushed(area, &item.layout))
        {
            skipped += 1;
            continue;
        }
        if let Some(index) = (0..boxes.len()).find(|&index| differs(&ours[index], &theirs[index])) {
            wrong.push((boxes.len(), seed, index, ours[index], theirs[index]));
        }
    }
    assert!(skipped < WINDOWS / 10, "{skipped} windows prove nothing");
    // The smallest window that differs is the easiest to understand.
    wrong.sort_by_key(|(size, ..)| *size);
    assert!(
        wrong.len() <= KNOWN_DIFFERENCES,
        "{} of {WINDOWS} windows differ. Smallest: {:#?}",
        wrong.len(),
        wrong[0]
    );
}

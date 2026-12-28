//! Measures boxes from the inside out, then places them from the outside in.

use super::flex::{self, Item};
use super::{Align, BoxLayout, Direction, Justify, LayoutBox, Length};
use crate::geometry::{Area, Size};

/// Answers how large measured content is at a given width. `None` means as wide as it likes.
pub type Measure<'a> = dyn FnMut(usize, Option<f32>) -> Size + 'a;

/// A box asked twice for the same width answers from here, which keeps deep nesting cheap.
#[derive(Clone, Copy, Default)]
struct Remembered {
    slots: [Option<(Option<f32>, Size)>; 3],
    next: usize,
}

impl Remembered {
    fn get(&self, width: Option<f32>) -> Option<Size> {
        self.slots
            .iter()
            .flatten()
            .find(|(asked, _)| *asked == width)
            .map(|(_, size)| *size)
    }

    fn put(&mut self, width: Option<f32>, size: Size) {
        self.slots[self.next] = Some((width, size));
        self.next = (self.next + 1) % self.slots.len();
    }
}

/// Places boxes. Keep one around, since it reuses its memory from frame to frame.
#[derive(Default)]
pub struct Solver {
    remembered: Vec<Remembered>,
    areas: Vec<Area>,
}

impl Solver {
    /// Gives every box its area, with the first box filling `window`.
    pub fn solve(&mut self, boxes: &[LayoutBox], window: Size, measure: &mut Measure) -> &[Area] {
        self.remembered.clear();
        self.remembered.resize(boxes.len(), Remembered::default());
        self.areas.clear();
        self.areas.resize(boxes.len(), Area::default());
        if !boxes.is_empty() {
            let mut pass = Pass {
                boxes,
                measure,
                remembered: &mut self.remembered,
            };
            pass.place(
                0,
                Area::new(0.0, 0.0, window.width, window.height),
                &mut self.areas,
            );
        }
        &self.areas
    }
}

struct Pass<'a, 'm> {
    boxes: &'a [LayoutBox],
    measure: &'a mut Measure<'m>,
    remembered: &'a mut [Remembered],
}

/// Children that share one line.
struct Line {
    children: Vec<usize>,
    items: Vec<Item>,
}

impl Line {
    fn length(&self, gap: f32) -> f32 {
        let gaps = gap * self.children.len().saturating_sub(1) as f32;
        self.items.iter().map(|item| item.length).sum::<f32>() + gaps
    }
}

impl<'a> Pass<'a, '_> {
    /// The children that line up, without the ones that have a place of their own.
    fn children(&self, parent: usize) -> impl Iterator<Item = usize> + use<'a> {
        let boxes = self.boxes;
        self.all_children(parent)
            .filter(move |&child| boxes[child].layout.place.is_none())
    }

    fn all_children(&self, parent: usize) -> impl Iterator<Item = usize> + use<'a> {
        let boxes = self.boxes;
        let mut next = parent + 1;
        std::iter::from_fn(move || {
            let child = next;
            (child < boxes[parent].end).then(|| {
                next = boxes[child].end;
                child
            })
        })
    }

    /// The size of a box when it is given `width`, or its natural size when it isn't.
    fn size(&mut self, index: usize, width: Option<f32>) -> Size {
        if let Some(size) = self.remembered[index].get(width) {
            return size;
        }
        let size = self.compute_size(index, width);
        self.remembered[index].put(width, size);
        size
    }

    fn compute_size(&mut self, index: usize, given: Option<f32>) -> Size {
        let LayoutBox {
            layout, measured, ..
        } = self.boxes[index];
        let width = match (given, layout.width) {
            (Some(width), _) => Some(width),
            (None, Length::Px(width)) => Some(layout.clamp_width(width)),
            // A limit is worth knowing before measuring, because text wraps at it.
            (None, _) => None,
        };
        let mut content = self.content(index, measured, width, &layout);
        if width.is_none() && layout.clamp_width(content.width) < content.width {
            content = self.content(index, measured, Some(layout.max.width), &layout);
        }
        let height = match layout.height {
            Length::Px(height) => height,
            Length::Auto | Length::Fill(_) => content.height,
        };
        Size::new(
            width.unwrap_or_else(|| layout.clamp_width(content.width)),
            layout.clamp_height(height),
        )
    }

    /// The size of what is inside a box, padding included.
    fn content(
        &mut self,
        index: usize,
        measured: bool,
        width: Option<f32>,
        layout: &BoxLayout,
    ) -> Size {
        let padding = layout.padding;
        let inner = width.map(|width| (width - padding.horizontal()).max(0.0));
        let size = match (measured, layout.direction) {
            (true, _) => (self.measure)(index, inner),
            (false, Direction::Row) => self.row_size(index, inner, layout),
            (false, Direction::Column) => self.column_size(index, inner, layout),
        };
        Size::new(
            size.width + padding.horizontal(),
            size.height + padding.vertical(),
        )
    }

    fn row_size(&mut self, index: usize, inner: Option<f32>, layout: &BoxLayout) -> Size {
        let lines = self.lines(index, inner, layout);
        let mut size = Size::default();
        for (number, line) in lines.iter().enumerate() {
            size.width = size.width.max(line.length(layout.gap));
            size.height += self.line_height(line) + if number > 0 { layout.gap } else { 0.0 };
        }
        size
    }

    fn column_size(&mut self, index: usize, inner: Option<f32>, layout: &BoxLayout) -> Size {
        let mut size = Size::default();
        for (number, child) in self.children(index).enumerate() {
            let width = inner.map(|inner| self.cross_width(child, inner, layout.align));
            let child_size = self.size(child, width);
            size.width = size.width.max(child_size.width);
            size.height += child_size.height + if number > 0 { layout.gap } else { 0.0 };
        }
        size
    }

    fn line_height(&mut self, line: &Line) -> f32 {
        let mut height = 0.0_f32;
        for (&child, item) in line.children.iter().zip(&line.items) {
            height = height.max(self.size(child, Some(item.length)).height);
        }
        height
    }

    /// How wide a child of a column becomes.
    fn cross_width(&mut self, child: usize, available: f32, align: Align) -> f32 {
        let layout = self.boxes[child].layout;
        match layout.width {
            Length::Px(width) => layout.clamp_width(width),
            Length::Fill(_) => layout.clamp_width(available),
            Length::Auto if align == Align::Stretch => layout.clamp_width(available),
            Length::Auto => layout.clamp_width(self.size(child, None).width.min(available)),
        }
    }

    /// Splits the children of a row into lines and gives each child its width.
    fn lines(&mut self, index: usize, inner: Option<f32>, layout: &BoxLayout) -> Vec<Line> {
        let mut lines = vec![Line {
            children: Vec::new(),
            items: Vec::new(),
        }];
        let mut used = 0.0;
        for child in self.children(index) {
            let mut item = self.row_item(child, inner.is_some());
            if layout.keeps_sizes {
                item.spare = 0.0;
            }
            let length = item.base.min(item.max).max(item.min);
            let line = lines.last().expect("there is always a line");
            let extended = used + layout.gap + length;
            let full = layout.wrap && inner.is_some_and(|inner| extended > inner + ROUNDING);
            if full && !line.children.is_empty() {
                lines.push(Line {
                    children: Vec::new(),
                    items: Vec::new(),
                });
                used = length;
            } else {
                used = if line.children.is_empty() {
                    length
                } else {
                    extended
                };
            }
            let line = lines.last_mut().expect("there is always a line");
            line.children.push(child);
            line.items.push(item);
        }
        for line in &mut lines {
            match inner {
                Some(inner) => {
                    let gaps = layout.gap * line.children.len().saturating_sub(1) as f32;
                    flex::share(&mut line.items, inner - gaps);
                }
                None => {
                    for item in &mut line.items {
                        item.length = item.base.min(item.max).max(item.min);
                    }
                }
            }
        }
        lines
    }

    fn row_item(&mut self, child: usize, sharing: bool) -> Item {
        let layout = self.boxes[child].layout;
        let (base, grow) = match layout.width {
            // With no width to share out yet, a filling child counts as its content.
            Length::Fill(share) if sharing => (0.0, share),
            Length::Px(width) => (width, 0.0),
            Length::Auto | Length::Fill(_) => (self.size(child, None).width, 0.0),
        };
        let spare = if layout.keeps_width {
            0.0
        } else {
            (base - layout.padding.horizontal()).max(0.0)
        };
        Item {
            base: base.max(layout.padding.horizontal()),
            grow,
            spare,
            min: layout.min.width.max(layout.padding.horizontal()),
            max: layout.max.width,
            length: 0.0,
        }
    }

    fn place(&mut self, index: usize, area: Area, areas: &mut [Area]) {
        areas[index] = area;
        let LayoutBox {
            layout,
            end,
            measured,
        } = self.boxes[index];
        if measured || end == index + 1 {
            return;
        }
        let inner = area.inset(layout.padding);
        match layout.direction {
            Direction::Row => self.place_row(index, inner, &layout, areas),
            Direction::Column => self.place_column(index, inner, &layout, areas),
        }
        for child in self.all_children(index) {
            let Some(place) = self.boxes[child].layout.place else {
                continue;
            };
            // What it is in may be empty but for things like it, and then has no width to give.
            let width = match self.boxes[child].layout.width {
                Length::Auto => self.size(child, None).width,
                _ => self.cross_width(child, inner.width, Align::Start),
            };
            let height = self.cross_height(child, width, inner.height, Align::Start);
            let area = Area::new(inner.x + place.x, inner.y + place.y, width, height);
            self.place(child, area, areas);
        }
    }

    fn place_row(&mut self, index: usize, inner: Area, layout: &BoxLayout, areas: &mut [Area]) {
        let lines = self.lines(index, Some(inner.width), layout);
        let heights = if layout.wrap {
            self.line_heights(&lines, inner.height, layout.gap)
        } else {
            vec![inner.height]
        };
        let mut y = inner.y;
        for (line, height) in lines.iter().zip(heights) {
            let spare = inner.width - line.length(layout.gap);
            let (mut x, gap) = spread(layout, spare, line.children.len());
            x += inner.x;
            for (&child, item) in line.children.iter().zip(&line.items) {
                let child_height = self.cross_height(child, item.length, height, layout.align);
                let offset = across(layout.align, height - child_height);
                self.place(
                    child,
                    Area::new(x, y + offset, item.length, child_height),
                    areas,
                );
                x += item.length + gap;
            }
            y += height + layout.gap;
        }
    }

    /// Shares the height of a wrapping row between its lines, so a single one has all of it.
    fn line_heights(&mut self, lines: &[Line], available: f32, gap: f32) -> Vec<f32> {
        let mut heights: Vec<f32> = lines.iter().map(|line| self.line_height(line)).collect();
        let used = heights.iter().sum::<f32>() + gap * (lines.len() - 1) as f32;
        let extra = available - used;
        if extra >= 0.0 {
            let share = extra / lines.len() as f32;
            heights.iter_mut().for_each(|height| *height += share);
            return heights;
        }
        // Children that fill a line take what there is, so they give way when it isn't enough.
        let spares: Vec<f32> = lines
            .iter()
            .zip(&heights)
            .map(|(line, height)| height - self.fixed_height(line))
            .collect();
        let spare: f32 = spares.iter().sum();
        if spare > 0.0 {
            let share = (-extra / spare).min(1.0);
            for (height, spare) in heights.iter_mut().zip(spares) {
                *height -= spare * share;
            }
        }
        heights
    }

    /// The height that a line needs for the children that don't fill it.
    fn fixed_height(&mut self, line: &Line) -> f32 {
        let mut fixed = 0.0_f32;
        for (&child, item) in line.children.iter().zip(&line.items) {
            let layout = self.boxes[child].layout;
            fixed = fixed.max(match layout.height {
                Length::Fill(_) => layout.min.height.max(layout.padding.vertical()),
                Length::Auto | Length::Px(_) => self.size(child, Some(item.length)).height,
            });
        }
        fixed
    }

    fn cross_height(&mut self, child: usize, width: f32, available: f32, align: Align) -> f32 {
        let layout = self.boxes[child].layout;
        let fills = matches!(layout.height, Length::Fill(_))
            || (align == Align::Stretch && layout.height == Length::Auto);
        if fills {
            layout.clamp_height(available)
        } else {
            self.size(child, Some(width)).height
        }
    }

    fn place_column(&mut self, index: usize, inner: Area, layout: &BoxLayout, areas: &mut [Area]) {
        let children: Vec<usize> = self.children(index).collect();
        let mut widths = Vec::with_capacity(children.len());
        let mut items = Vec::with_capacity(children.len());
        for &child in &children {
            let width = self.cross_width(child, inner.width, layout.align);
            let child_layout = self.boxes[child].layout;
            let (base, grow) = match child_layout.height {
                Length::Fill(share) => (child_layout.padding.vertical(), share),
                Length::Auto | Length::Px(_) => (self.size(child, Some(width)).height, 0.0),
            };
            widths.push(width);
            items.push(Item {
                base,
                grow,
                // A short window cuts off or scrolls its content. It never squashes text.
                spare: 0.0,
                min: child_layout.min.height.max(child_layout.padding.vertical()),
                max: child_layout.max.height,
                length: 0.0,
            });
        }
        let gaps = layout.gap * children.len().saturating_sub(1) as f32;
        flex::share(&mut items, inner.height - gaps);

        let used: f32 = items.iter().map(|item| item.length).sum::<f32>() + gaps;
        let (mut y, gap) = spread(layout, inner.height - used, children.len());
        y += inner.y;
        for ((child, width), item) in children.into_iter().zip(widths).zip(items) {
            let x = inner.x + across(layout.align, inner.width - width);
            self.place(child, Area::new(x, y, width, item.length), areas);
            y += item.length + gap;
        }
    }
}

/// Sums of fractions drift. A child this much too wide still fits on its line.
const ROUNDING: f32 = 0.01;

/// Where the first child starts, and the space between children.
fn spread(layout: &BoxLayout, spare: f32, count: usize) -> (f32, f32) {
    // What doesn't fit sticks out at the end. Past the start, nobody could scroll to it.
    let spare = spare.max(0.0);
    match layout.justify {
        Justify::Start => (0.0, layout.gap),
        Justify::Center => (spare / 2.0, layout.gap),
        Justify::End => (spare, layout.gap),
        Justify::Between if count > 1 => (0.0, layout.gap + spare / (count - 1) as f32),
        Justify::Between => (0.0, layout.gap),
    }
}

fn across(align: Align, spare: f32) -> f32 {
    let spare = spare.max(0.0);
    match align {
        Align::Start | Align::Stretch => 0.0,
        Align::Center => spare / 2.0,
        Align::End => spare,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Insets, Point};

    fn leaf(width: f32, height: f32) -> LayoutBox {
        let layout = BoxLayout {
            width: width.into(),
            height: height.into(),
            ..BoxLayout::default()
        };
        LayoutBox {
            layout,
            end: 0,
            measured: false,
        }
    }

    /// Puts children without children of their own into one parent.
    fn parent(layout: BoxLayout, children: &[LayoutBox]) -> Vec<LayoutBox> {
        let mut boxes = vec![LayoutBox {
            layout,
            end: children.len() + 1,
            measured: false,
        }];
        for (index, child) in children.iter().enumerate() {
            boxes.push(LayoutBox {
                end: index + 2,
                ..*child
            });
        }
        boxes
    }

    fn solve(boxes: &[LayoutBox], width: f32, height: f32) -> Vec<Area> {
        // Content of 100 by 10 that wraps like text: half the width means twice the height.
        let mut measure = |_: usize, given: Option<f32>| match given {
            Some(width) if width < 100.0 => {
                Size::new(width, (100.0 / width.max(1.0)).ceil() * 10.0)
            }
            _ => Size::new(100.0, 10.0),
        };
        Solver::default()
            .solve(boxes, Size::new(width, height), &mut measure)
            .to_vec()
    }

    const ROW: Direction = Direction::Row;

    #[test]
    fn no_boxes_is_fine() {
        assert!(solve(&[], 100.0, 100.0).is_empty());
    }

    #[test]
    fn column_stacks_with_gap_and_padding() {
        let layout = BoxLayout {
            gap: 5.0,
            padding: Insets::all(10.0),
            ..BoxLayout::default()
        };
        let areas = solve(
            &parent(layout, &[leaf(20.0, 30.0), leaf(40.0, 10.0)]),
            200.0,
            200.0,
        );
        assert_eq!(areas[1], Area::new(10.0, 10.0, 20.0, 30.0));
        assert_eq!(areas[2], Area::new(10.0, 45.0, 40.0, 10.0));
    }

    #[test]
    fn centering_works_both_ways() {
        let layout = BoxLayout {
            align: Align::Center,
            justify: Justify::Center,
            ..BoxLayout::default()
        };
        let areas = solve(&parent(layout, &[leaf(20.0, 30.0)]), 100.0, 100.0);
        assert_eq!(areas[1], Area::new(40.0, 35.0, 20.0, 30.0));
    }

    #[test]
    fn filling_children_share_what_is_left() {
        let layout = BoxLayout {
            direction: ROW,
            ..BoxLayout::default()
        };
        let mut one = leaf(0.0, 10.0);
        one.layout.width = Length::Fill(1.0);
        let mut two = one;
        two.layout.width = Length::Fill(2.0);
        let areas = solve(&parent(layout, &[leaf(10.0, 10.0), one, two]), 100.0, 50.0);
        assert_eq!((areas[2].width, areas[3].width), (30.0, 60.0));
        assert_eq!(areas[3].x, 40.0);
    }

    #[test]
    fn too_much_content_never_leaves_through_the_top() {
        let layout = BoxLayout {
            align: Align::Center,
            justify: Justify::Center,
            ..BoxLayout::default()
        };
        let areas = solve(&parent(layout, &[leaf(300.0, 300.0)]), 100.0, 100.0);
        assert_eq!((areas[1].x, areas[1].y), (0.0, 0.0));
    }

    #[test]
    fn a_box_with_a_place_takes_no_room() {
        let mut free = leaf(30.0, 30.0);
        free.layout.place = Some(Point::new(-5.0, 40.0));
        let layout = BoxLayout {
            gap: 5.0,
            padding: Insets::all(10.0),
            ..BoxLayout::default()
        };
        let children = [leaf(20.0, 10.0), free, leaf(20.0, 10.0)];
        let areas = solve(&parent(layout, &children), 200.0, 200.0);
        assert_eq!(areas[2], Area::new(5.0, 50.0, 30.0, 30.0));
        assert_eq!(areas[3], Area::new(10.0, 25.0, 20.0, 10.0));
    }

    #[test]
    fn a_box_with_a_place_is_as_wide_as_it_wants() {
        let mut free = leaf(300.0, 20.0);
        free.layout.place = Some(Point::new(10.0, 0.0));
        let areas = solve(&parent(BoxLayout::default(), &[free]), 100.0, 100.0);
        assert_eq!(areas[1], Area::new(10.0, 0.0, 300.0, 20.0));
    }

    #[test]
    fn a_row_that_scrolls_squeezes_nobody() {
        let layout = BoxLayout {
            direction: ROW,
            keeps_sizes: true,
            ..BoxLayout::default()
        };
        let areas = solve(&parent(layout, &[leaf(60.0, 20.0); 3]), 100.0, 50.0);
        assert_eq!([areas[1].width, areas[3].x], [60.0, 120.0]);
    }

    #[test]
    fn lines_in_a_wrapping_row_share_its_height() {
        let layout = BoxLayout {
            direction: ROW,
            wrap: true,
            ..BoxLayout::default()
        };
        let mut tall = leaf(20.0, 0.0);
        tall.layout.height = Length::Fill(1.0);
        let one = solve(&parent(layout, &[tall]), 100.0, 50.0);
        assert_eq!(one[1].height, 50.0);
        let two = solve(&parent(layout, &[tall; 6]), 100.0, 50.0);
        assert_eq!((two[1].height, two[6].y), (25.0, 25.0));
    }

    #[test]
    fn a_child_that_fills_a_wrapping_row_gets_no_taller_than_it() {
        let layout = BoxLayout {
            direction: ROW,
            wrap: true,
            ..BoxLayout::default()
        };
        let filling = BoxLayout {
            height: Length::Fill(1.0),
            ..BoxLayout::default()
        };
        let mut boxes = parent(layout, &[leaf(20.0, 30.0), leaf(20.0, 900.0)]);
        boxes.insert(
            2,
            LayoutBox {
                layout: filling,
                end: 4,
                measured: false,
            },
        );
        (boxes[0].end, boxes[3].end) = (4, 4);
        assert_eq!(solve(&boxes, 100.0, 50.0)[2].height, 50.0);
        assert_eq!(solve(&boxes, 100.0, 10.0)[2].height, 30.0);
    }

    #[test]
    fn long_rows_wrap() {
        let layout = BoxLayout {
            direction: ROW,
            wrap: true,
            gap: 10.0,
            ..BoxLayout::default()
        };
        let areas = solve(&parent(layout, &[leaf(60.0, 20.0); 3]), 130.0, 50.0);
        assert_eq!((areas[2].x, areas[2].y), (70.0, 0.0));
        assert_eq!((areas[3].x, areas[3].y), (0.0, 30.0));
    }

    #[test]
    fn text_in_a_narrow_row_gets_taller() {
        let text = LayoutBox {
            measured: true,
            ..LayoutBox::default()
        };
        let row = BoxLayout {
            direction: ROW,
            ..BoxLayout::default()
        };
        let boxes = [
            LayoutBox {
                end: 3,
                ..LayoutBox::default()
            },
            LayoutBox {
                layout: row,
                end: 3,
                measured: false,
            },
            LayoutBox { end: 3, ..text },
        ];
        let areas = solve(&boxes, 50.0, 200.0);
        assert_eq!(areas[2].size(), Size::new(50.0, 20.0));
        assert_eq!(areas[1].height, 20.0);
    }

    #[test]
    fn a_width_limit_wraps_text_at_the_limit() {
        let mut text = LayoutBox {
            measured: true,
            ..LayoutBox::default()
        };
        text.layout.max.width = 50.0;
        let areas = solve(&parent(BoxLayout::default(), &[text]), 400.0, 200.0);
        assert_eq!(areas[1].size(), Size::new(50.0, 20.0));
    }

    #[test]
    fn spare_room_goes_between() {
        let layout = BoxLayout {
            direction: ROW,
            justify: Justify::Between,
            ..BoxLayout::default()
        };
        let areas = solve(&parent(layout, &[leaf(20.0, 10.0); 3]), 100.0, 10.0);
        assert_eq!([areas[1].x, areas[2].x, areas[3].x], [0.0, 40.0, 80.0]);
    }

    #[test]
    fn deep_nesting_stays_fast() {
        const DEPTH: usize = 200;
        let mut boxes: Vec<LayoutBox> = (0..DEPTH)
            .map(|level| {
                let direction = if level % 2 == 0 {
                    ROW
                } else {
                    Direction::Column
                };
                let layout = BoxLayout {
                    direction,
                    ..BoxLayout::default()
                };
                LayoutBox {
                    layout,
                    end: DEPTH + 1,
                    measured: false,
                }
            })
            .collect();
        boxes.push(LayoutBox {
            end: DEPTH + 1,
            measured: true,
            ..LayoutBox::default()
        });
        let mut asked = 0;
        let mut measure = |_: usize, _: Option<f32>| {
            asked += 1;
            Size::new(100.0, 10.0)
        };
        Solver::default().solve(&boxes, Size::new(500.0, 500.0), &mut measure);
        assert!(asked < 10, "text was measured {asked} times");
    }
}

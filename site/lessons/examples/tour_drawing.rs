use kroma::{
    Area, BLACK, Color, Fill, Painter, Path, Point, Role, Shadow,
    State, Stroke, Theme, WHITE, rgb,
};

const CHARCOAL: Color = rgb(0x26292b);
const YELLOW: Color = rgb(0xffc928);
const RUST: Color = rgb(0xd9572b);
const SEA: Color = rgb(0x2f6fe0);

fn drawing(paint: &mut Painter, canvas: &State) {
    let area = canvas.area;
    let at = |x: f32, y: f32| Point::new(area.x + x, area.y + y);

    // A box above its shadow, then a gradient on a circle.
    let tile = Area::new(area.x, area.y, 90.0, 90.0);
    let below = Shadow {
        color: BLACK.alpha(0.5),
        drop: 8.0,
        blur: 16.0,
    };
    paint.shadow(tile, 20.0, below);
    paint.rounded(tile, 20.0, Fill::gradient(YELLOW, RUST, 45.0));
    paint.circle(
        at(165.0, 45.0),
        45.0,
        Fill::outward([(0.0, WHITE), (1.0, SEA)]),
    );

    // Any shape, filled or as a line, and turned.
    let star = Path::svg(
        "M12 2l3 7 7 .6-5.4 4.7L18.2 22 12 18l-6.2 4 1.6-7.7L2 9.6 9 9z",
    );
    let star = star.unwrap_or_default().fit(Area::new(
        area.x + 230.0,
        area.y,
        90.0,
        90.0,
    ));
    paint.fill(&star, YELLOW);
    paint.turned(20.0, star.bounds().center(), |paint| {
        paint.stroke(
            &star,
            Stroke::new(2.0).dashed(6.0, 5.0),
            WHITE.alpha(0.6),
        );
    });

    // A smooth line through points.
    let points = [130.0, 175.0, 120.0, 160.0, 125.0, 150.0, 110.0];
    let points: Vec<Point> = (0..points.len())
        .map(|step| at(step as f32 * 53.0, points[step]))
        .collect();
    paint.stroke(
        &Path::smooth(&points),
        5.0,
        Fill::gradient(SEA, YELLOW, 0.0),
    );

    // Letters take gradients too.
    paint.lettered(34.0, 700.0, |paint| {
        let line =
            Area::new(area.x, area.y + 185.0, area.width, 50.0);
        paint.text(
            line,
            canvas.label,
            Fill::gradient(SEA, YELLOW, 0.0),
        );
    });
}

fn main() -> kroma::Result {
    let mut theme = Theme::dark();
    theme.background = CHARCOAL;
    kroma::app("Drawing")
        .theme(theme)
        .size(368.0, 290.0)
        .run(|ui| {
            ui.custom(Role::Image, "Draw anything")
                .size(320.0, 240.0)
                .draw(drawing);
        })
}

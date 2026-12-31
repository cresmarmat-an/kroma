/*
    How things of every kind look. The versions that use this have a function `fill_color`, which
    gives the color of the fill at a pixel.
*/

// Distance from the edge of a rounded box around zero. Negative is inside.
fn distance_to_edge(point: vec2f, half_size: vec2f, radius: f32) -> f32 {
    let outside = abs(point) - half_size + radius;
    return length(max(outside, vec2f(0.0))) + min(max(outside.x, outside.y), 0.0) - radius;
}

// The share of a bell curve below x, close enough for the eye.
fn below(x: f32) -> f32 {
    let t = abs(x);
    let falloff = 1.0 + (0.278393 + (0.230389 + 0.078108 * t * t) * t) * t;
    let squared = falloff * falloff;
    return 0.5 + 0.5 * sign(x) * (1.0 - 1.0 / (squared * squared));
}

const SHADOW_SLICES: i32 = 8;

/*
    How dark a blurred rounded box is at a point. Across, the blur has an exact answer for each
    slice of the box. Down, the slices are added up.
*/
fn shadow(point: vec2f, half_size: vec2f, radius: f32, softness: f32) -> f32 {
    let spread = softness * 1.41421356;
    let start = clamp(point.y - softness * 3.0, -half_size.y, half_size.y);
    let end = clamp(point.y + softness * 3.0, -half_size.y, half_size.y);
    let step = (end - start) / f32(SHADOW_SLICES);
    var total = 0.0;
    for (var slice = 0; slice < SHADOW_SLICES; slice++) {
        let y = start + step * (f32(slice) + 0.5);
        let into_corner = max(abs(y) - half_size.y + radius, 0.0);
        let half_width =
            half_size.x - radius + sqrt(max(radius * radius - into_corner * into_corner, 0.0));
        let across =
            below((point.x + half_width) / spread) - below((point.x - half_width) / spread);
        let away = (y - point.y) / softness;
        total += across * exp(-0.5 * away * away);
    }
    return total * step / (softness * 2.50662827);
}

fn draw_shape(in: Corner) -> vec4f {
    let half_size = in.area.zw * 0.5;
    let point = in.pixel - in.area.xy - half_size;
    let radius = min(in.details.x, min(half_size.x, half_size.y));
    if in.details.z > 0.0 {
        // Design tools give the blur as the full width of the soft edge, which is two deviations.
        return fill_color(in) * shadow(point, half_size, radius, in.details.z * 0.5);
    }

    let fill = fill_color(in);
    let edge = distance_to_edge(point, half_size, radius);
    let covered = clamp(0.5 - edge, 0.0, 1.0);
    // The line lies on top of the fill, so a see-through line shows the fill and not the window.
    let on_line = select(0.0, clamp(edge + in.details.y + 0.5, 0.0, 1.0), in.details.y > 0.0);
    let line = weighted(in.border, on_line);
    return (line + fill * (1.0 - line.a)) * covered;
}

fn texture_place(in: Corner) -> vec2f {
    return mix(in.source.xy, in.source.zw, (in.pixel - in.area.xy) / in.area.zw);
}

fn draw_letter(in: Corner) -> vec4f {
    let covered = textureSampleLevel(letters, smooth_sampler, texture_place(in), 0.0).r;
    let color = fill_color(in);
    // Light letters look thinner than dark ones when blended this way, so they get a little more.
    let brightness = dot(color.rgb, vec3f(0.299, 0.587, 0.114)) / max(color.a, 0.001);
    return color * mix(covered, pow(covered, 0.75), brightness);
}

fn draw_picture(in: Corner, sampled: vec4f) -> vec4f {
    let half_size = in.area.zw * 0.5;
    let radius = min(in.details.x, min(half_size.x, half_size.y));
    let edge = distance_to_edge(in.pixel - in.area.xy - half_size, half_size, radius);
    return sampled * in.fill_from.a * clamp(0.5 - edge, 0.0, 1.0);
}

// Where a pixel lies in the picture, or in the texture with the colored letters.
fn colored_place(in: Corner, shows_picture: bool) -> vec2f {
    return select(texture_place(in), (in.pixel - in.frame.xy) / in.frame.zw, shows_picture);
}

fn straight_direction(in: Corner, half_size: vec2f) -> vec2f {
    return in.course.xy / half_size * 0.5;
}

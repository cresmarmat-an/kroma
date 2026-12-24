/*
    What both versions of the GPU program share. Each instance is one thing to draw: a rounded box,
    a shadow, a letter, a picture or a shape of any form. Positions are physical pixels, and colors
    stay in sRGB values from start to end, which is how design tools and browsers blend them.

    A version adds the `Corner` that goes from one stage to the other, the function `fill_color`,
    and the two entry points `place` and `paint`.
*/

struct Window {
    size: vec2f,
}

@group(0) @binding(0) var<uniform> window: Window;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var letters: texture_2d<f32>;
@group(0) @binding(3) var colored: texture_2d<f32>;

const SHAPE: u32 = 0u;
const LETTER: u32 = 1u;
const COLORED_LETTER: u32 = 2u;
const PICTURE: u32 = 3u;
// The kind and the course of the gradient come in one number, this far apart.
const COURSE_STEP: u32 = 8u;

struct Instance {
    // Left, top, width, height, before turning.
    @location(0) area: vec4f,
    // The same for what cuts it off, which may be turned differently.
    @location(1) clip: vec4f,
    // The first color, or the first stop and how many there are.
    @location(2) fill_from: vec4f,
    @location(3) fill_to: vec4f,
    @location(4) border: vec4f,
    // Corner radius, border width, blur, and the kind with the course of the gradient.
    @location(5) details: vec4f,
    // The part of the texture to show.
    @location(6) source: vec4f,
    // What the gradient or the picture is stretched over.
    @location(7) frame: vec4f,
    // Three numbers that depend on the course, and the corner radius of the clip.
    @location(8) course: vec4f,
    // Cosine, sine, and how far to move after turning.
    @location(9) turn: vec4f,
    @location(10) clip_turn: vec4f,
}

/*
    A corner of the box an instance is drawn in, before turning. Soft edges reach past the area, and
    even a sharp one needs a pixel to fade out in. The edge of a mask or a letter is in its texture.
*/
fn corner_of(index: u32, instance: Instance) -> vec2f {
    let kind = u32(instance.details.w) % COURSE_STEP;
    let has_edge = kind == SHAPE || kind == PICTURE;
    let reach = select(0.0, instance.details.z * 1.5 + 1.0, has_edge);
    let low = instance.area.xy - reach;
    let high = instance.area.xy + instance.area.zw + reach;
    return mix(low, high, vec2f(f32(index & 1u), f32(index >> 1u)));
}

fn cut_off(pixel: vec2f, instance: Instance) -> vec2f {
    return clamp(pixel, instance.clip.xy, instance.clip.xy + instance.clip.zw);
}

fn on_window(pixel: vec2f) -> vec4f {
    return vec4f(pixel / window.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
}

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

fn weighted(color: vec4f, amount: f32) -> vec4f {
    return vec4f(color.rgb * color.a, color.a) * amount;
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

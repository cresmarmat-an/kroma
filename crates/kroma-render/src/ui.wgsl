/*
    Draws every part of a frame: rounded boxes, shadows, letters and pictures. Each instance is one
    of them. Positions are physical pixels, and colors stay in sRGB values from start to end, which
    is how design tools and browsers blend them.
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

struct Instance {
    // Left, top, width, height.
    @location(0) area: vec4f,
    // Left, top, right, bottom.
    @location(1) clip: vec4f,
    @location(2) fill_from: vec4f,
    @location(3) fill_to: vec4f,
    @location(4) border: vec4f,
    // Corner radius, border width, blur, kind.
    @location(5) details: vec4f,
    // The part of the texture to show, or the direction of the gradient.
    @location(6) source: vec4f,
}

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) area: vec4f,
    @location(1) @interpolate(flat) fill_from: vec4f,
    @location(2) @interpolate(flat) fill_to: vec4f,
    @location(3) @interpolate(flat) border: vec4f,
    @location(4) @interpolate(flat) details: vec4f,
    @location(5) @interpolate(flat) source: vec4f,
    @location(6) pixel: vec2f,
}

@vertex
fn place(@builtin(vertex_index) index: u32, instance: Instance) -> Corner {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u));
    // Soft edges reach past the area, and even a sharp one needs a pixel to fade out in.
    let reach = select(0.0, instance.details.z * 1.5 + 1.0, u32(instance.details.w) == SHAPE);
    let low = instance.area.xy - reach;
    let high = instance.area.xy + instance.area.zw + reach;
    let pixel = clamp(mix(low, high, corner), instance.clip.xy, instance.clip.zw);

    var out: Corner;
    out.position = vec4f(pixel / window.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
    out.area = instance.area;
    out.fill_from = instance.fill_from;
    out.fill_to = instance.fill_to;
    out.border = instance.border;
    out.details = instance.details;
    out.source = instance.source;
    out.pixel = pixel;
    return out;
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
        return weighted(in.fill_from, shadow(point, half_size, radius, in.details.z * 0.5));
    }

    let along = dot(point / max(half_size, vec2f(0.001)), in.source.xy) * 0.5 + 0.5;
    let fill = mix(weighted(in.fill_from, 1.0), weighted(in.fill_to, 1.0), clamp(along, 0.0, 1.0));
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
    // Light letters look thinner than dark ones when blended this way, so they get a little more.
    let brightness = dot(in.fill_from.rgb, vec3f(0.299, 0.587, 0.114));
    return weighted(in.fill_from, mix(covered, pow(covered, 0.75), brightness));
}

@fragment
fn paint(in: Corner) -> @location(0) vec4f {
    // Sampled for every kind, because the GPU has to compare neighbors to pick a level.
    let sampled = textureSample(colored, smooth_sampler, texture_place(in));
    switch u32(in.details.w) {
        case LETTER: { return draw_letter(in); }
        case COLORED_LETTER: { return sampled * in.fill_from.a; }
        case PICTURE: {
            let half_size = in.area.zw * 0.5;
            let radius = min(in.details.x, min(half_size.x, half_size.y));
            let edge = distance_to_edge(in.pixel - in.area.xy - half_size, half_size, radius);
            return sampled * in.fill_from.a * clamp(0.5 - edge, 0.0, 1.0);
        }
        default: { return draw_shape(in); }
    }
}

/*
    The version that draws everything: turned things, round cuts, shapes of any form and gradients
    of every kind. It is made when a window first uses one of those.
*/

@group(0) @binding(4) var masks: texture_2d<f32>;
@group(0) @binding(5) var stops: texture_2d<f32>;

const MASK: u32 = 4u;
const CUTOUT: u32 = 5u;

const SOLID: u32 = 0u;
const STRAIGHT: u32 = 1u;
const OUTWARD: u32 = 2u;
// Added to the others when the colors are in the texture.
const LISTED: u32 = 4u;

const STOP_COLUMNS: u32 = 256u;
const TURN: f32 = 6.28318531;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) area: vec4f,
    @location(1) @interpolate(flat) fill_from: vec4f,
    @location(2) @interpolate(flat) fill_to: vec4f,
    @location(3) @interpolate(flat) border: vec4f,
    @location(4) @interpolate(flat) details: vec4f,
    @location(5) @interpolate(flat) source: vec4f,
    @location(6) @interpolate(flat) frame: vec4f,
    @location(7) @interpolate(flat) course: vec4f,
    @location(8) @interpolate(flat) clip: vec4f,
    @location(9) pixel: vec2f,
    @location(10) clip_pixel: vec2f,
}

fn turned(point: vec2f, turn: vec4f) -> vec2f {
    let x = point.x * turn.x - point.y * turn.y;
    let y = point.x * turn.y + point.y * turn.x;
    return vec2f(x, y) + turn.zw;
}

fn turned_back(point: vec2f, turn: vec4f) -> vec2f {
    let moved = point - turn.zw;
    return vec2f(moved.x * turn.x + moved.y * turn.y, moved.y * turn.x - moved.x * turn.y);
}

@vertex
fn place(@builtin(vertex_index) index: u32, instance: Instance) -> Corner {
    var pixel = corner_of(index, instance);
    // Pixels that would be cut off anyway need no work, if they are easy to tell.
    if all(instance.turn == instance.clip_turn) {
        pixel = cut_off(pixel, instance);
    }
    let on_screen = turned(pixel, instance.turn);

    var out: Corner;
    out.position = on_window(on_screen);
    out.area = instance.area;
    out.fill_from = instance.fill_from;
    out.fill_to = instance.fill_to;
    out.border = instance.border;
    out.details = instance.details;
    out.source = instance.source;
    out.frame = instance.frame;
    out.course = instance.course;
    out.clip = instance.clip;
    out.pixel = pixel;
    out.clip_pixel = turned_back(on_screen, instance.clip_turn);
    return out;
}

/*
    Where a pixel lies in a gradient, from 0 to 1, and how much of the gradient one pixel covers.
    The second number keeps hard edges between colors smooth.
*/
fn along_gradient(in: Corner, course: u32) -> vec2f {
    let half_size = max(in.frame.zw * 0.5, vec2f(0.001));
    let point = in.pixel - in.frame.xy - half_size;
    switch course {
        case STRAIGHT: {
            let direction = straight_direction(in, half_size);
            return vec2f(dot(point, direction) + 0.5, length(direction));
        }
        case OUTWARD: {
            let reach = half_size * max(in.course.z, 0.001);
            let away = (point - (in.course.xy * 2.0 - 1.0) * half_size) / reach;
            return vec2f(length(away), 1.0 / min(reach.x, reach.y));
        }
        default: {
            let turns = (atan2(point.y, point.x) - in.course.x) / TURN;
            return vec2f(fract(turns), 1.0 / (TURN * max(length(point), 0.5)));
        }
    }
}

fn stop_pixel(index: u32) -> vec4f {
    return textureLoad(stops, vec2u(index % STOP_COLUMNS, index / STOP_COLUMNS), 0);
}

// The color of a gradient with its stops in the texture.
fn listed_color(in: Corner, at: vec2f) -> vec4f {
    let start = u32(in.fill_from.x);
    let count = u32(in.fill_from.y);
    var color = weighted(stop_pixel(start), 1.0);
    var before = stop_pixel(start + 1u).x;
    for (var index = 1u; index < count; index++) {
        let next = stop_pixel(start + index * 2u);
        let place = stop_pixel(start + index * 2u + 1u).x;
        let width = max(place - before, at.y);
        let amount = clamp((at.x - (before + place) * 0.5) / width + 0.5, 0.0, 1.0);
        color = mix(color, weighted(next, 1.0), amount);
        before = place;
    }
    return color;
}

fn gradient_color(in: Corner, at: vec2f, listed: bool) -> vec4f {
    if listed {
        return listed_color(in, at);
    }
    let amount = clamp(at.x, 0.0, 1.0);
    return mix(weighted(in.fill_from, 1.0), weighted(in.fill_to, 1.0), amount);
}

// The color of the fill at this pixel, multiplied by its opacity.
fn fill_color(in: Corner) -> vec4f {
    let code = u32(in.details.w) / COURSE_STEP;
    if code == SOLID {
        return weighted(in.fill_from, 1.0);
    }
    let course = code % LISTED;
    let listed = code >= LISTED;
    let at = along_gradient(in, course);
    let color = gradient_color(in, at, listed);
    if course == STRAIGHT || course == OUTWARD {
        return color;
    }
    // Around a center, the end meets the start. That edge is smoothed like any other.
    let from_seam = min(at.x, 1.0 - at.x) / at.y;
    if from_seam >= 0.5 {
        return color;
    }
    let other_side = select(0.0, 1.0, at.x < 0.5);
    return mix(color, gradient_color(in, vec2f(other_side, at.y), listed), 0.5 - from_seam);
}

fn mask_at(in: Corner) -> f32 {
    return textureSampleLevel(masks, smooth_sampler, texture_place(in), 0.0).r;
}

fn draw(in: Corner) -> vec4f {
    let kind = u32(in.details.w) % COURSE_STEP;
    let shows_picture = kind == PICTURE || kind == CUTOUT;
    // Sampled for every kind, because the GPU has to compare neighbors to pick a level.
    let sampled = textureSample(colored, smooth_sampler, colored_place(in, shows_picture));
    switch kind {
        case LETTER: { return draw_letter(in); }
        case COLORED_LETTER: { return sampled * fill_color(in).a; }
        case PICTURE: { return draw_picture(in, sampled); }
        case MASK: { return fill_color(in) * mask_at(in); }
        case CUTOUT: { return sampled * in.fill_from.a * mask_at(in); }
        default: { return draw_shape(in); }
    }
}

@fragment
fn paint(in: Corner) -> @location(0) vec4f {
    let half_size = in.clip.zw * 0.5;
    let radius = min(in.course.w, min(half_size.x, half_size.y));
    let edge = distance_to_edge(in.clip_pixel - in.clip.xy - half_size, half_size, radius);
    return draw(in) * clamp(0.5 - edge, 0.0, 1.0);
}

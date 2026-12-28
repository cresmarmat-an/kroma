
/*
    What surrounds a program that an app brings itself. The app's code comes first, so the lines of
    its mistakes are right, and what it can use is added after this. Names that begin with `kroma_`
    are Kroma's own.
*/

struct Spot {
    // From 0 to 1 across and down the shape.
    place: vec2f,
    // The same in logical pixels.
    point: vec2f,
    // How large the shape is, in logical pixels.
    size: vec2f,
    // The size of one physical pixel, in logical ones.
    pixel: f32,
    // Seconds since the app started.
    time: f32,
}

struct kroma_Window {
    size: vec2f,
}

struct kroma_Frame {
    // The size of the shape in logical pixels, one physical pixel, and the time.
    basics: vec4f,
    // How a place on the shape becomes one on each picture: a factor, then a shift.
    fits: array<vec4f, 8>,
    // How many pixels of each picture lie on one of the screen, as a level.
    levels: array<vec4f, 2>,
}

@group(0) @binding(0) var<uniform> kroma_window: kroma_Window;
@group(0) @binding(1) var kroma_sampler: sampler;
@group(0) @binding(4) var kroma_masks: texture_2d<f32>;
@group(1) @binding(0) var<uniform> kroma_frame: kroma_Frame;

// The same as everywhere else in Kroma, but only what is needed here.
struct kroma_Instance {
    @location(0) area: vec4f,
    @location(1) clip: vec4f,
    @location(2) fill_from: vec4f,
    @location(6) source: vec4f,
    @location(7) frame: vec4f,
    @location(8) course: vec4f,
    @location(9) turn: vec4f,
    @location(10) clip_turn: vec4f,
}

struct kroma_Corner {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) clip: vec4f,
    // The radius of the clip, and the opacity.
    @location(1) @interpolate(flat) details: vec2f,
    @location(2) place: vec2f,
    @location(3) mask_place: vec2f,
    @location(4) clip_pixel: vec2f,
    // What the shape is stretched over, and how it is turned.
    @location(5) @interpolate(flat) frame: vec4f,
    @location(6) @interpolate(flat) turn: vec4f,
}

// The same for whatever the app's program calls.
var<private> kroma_onto: vec4f;
var<private> kroma_turn: vec4f;

@vertex
fn kroma_place(@builtin(vertex_index) index: u32, instance: kroma_Instance) -> kroma_Corner {
    let share = vec2f(f32(index & 1u), f32(index >> 1u));
    let pixel = instance.area.xy + instance.area.zw * share;
    let turn = instance.turn;
    let turned = vec2f(
        pixel.x * turn.x - pixel.y * turn.y,
        pixel.x * turn.y + pixel.y * turn.x,
    ) + turn.zw;
    let back = instance.clip_turn;
    let moved = turned - back.zw;

    var out: kroma_Corner;
    out.position =
        vec4f(turned / kroma_window.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
    out.clip = instance.clip;
    out.details = vec2f(instance.course.w, instance.fill_from.a);
    out.place = (pixel - instance.frame.xy) / max(instance.frame.zw, vec2f(0.001));
    out.frame = instance.frame;
    out.turn = instance.turn;
    out.mask_place = mix(instance.source.xy, instance.source.zw, share);
    out.clip_pixel =
        vec2f(moved.x * back.x + moved.y * back.y, moved.y * back.x - moved.x * back.y);
    return out;
}

// How much of a pixel the shape covers, after everything around it was cut off.
fn kroma_covered(in: kroma_Corner) -> f32 {
    let half_size = in.clip.zw * 0.5;
    let radius = min(in.details.x, min(half_size.x, half_size.y));
    let outside = abs(in.clip_pixel - in.clip.xy - half_size) - half_size + radius;
    let edge = length(max(outside, vec2f(0.0))) + min(max(outside.x, outside.y), 0.0) - radius;
    let mask = textureSampleLevel(kroma_masks, kroma_sampler, in.mask_place, 0.0).r;
    return mask * clamp(0.5 - edge, 0.0, 1.0);
}

@fragment
fn kroma_paint(in: kroma_Corner) -> @location(0) vec4f {
    let covered = kroma_covered(in) * in.details.y;
    // Nothing shows here, so the app's program can be saved the work.
    if covered <= 0.0 {
        return vec4f(0.0);
    }
    kroma_onto = in.frame;
    kroma_turn = in.turn;
    let basics = kroma_frame.basics;
    var spot: Spot;
    spot.place = in.place;
    spot.point = in.place * basics.xy;
    spot.size = basics.xy;
    spot.pixel = basics.z;
    spot.time = basics.w;
    let color = clamp(shade(spot), vec4f(0.0), vec4f(1.0));
    return vec4f(color.rgb * color.a, color.a) * covered;
}

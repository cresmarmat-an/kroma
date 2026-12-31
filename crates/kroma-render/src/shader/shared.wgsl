/*
    What every version of the GPU program shares. Each instance is one thing to draw: a rounded box,
    a shadow, a letter, a picture or a shape of any form. Positions are physical pixels, and colors
    stay in sRGB values from start to end, which is how design tools and browsers blend them.

    A version adds the `Corner` that goes from one stage to the other, and the two entry points
    `place` and `paint`.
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

fn weighted(color: vec4f, amount: f32) -> vec4f {
    return vec4f(color.rgb * color.a, color.a) * amount;
}

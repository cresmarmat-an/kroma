
@group(1) @binding(10) var kroma_backdrop: texture_2d<f32>;

// Where a place on the shape is in the window, from 0 to 1.
fn kroma_behind(place: vec2f) -> vec2f {
    let pixel = kroma_onto.xy + kroma_onto.zw * place;
    let turn = kroma_turn;
    let turned = vec2f(
        pixel.x * turn.x - pixel.y * turn.y,
        pixel.x * turn.y + pixel.y * turn.x,
    ) + turn.zw;
    return turned / kroma_window.size;
}

/*
    Looks a color up on one level, mixed from sixteen pixels by smooth curves. Mixing only the four
    closest ones would show the pixels of the small levels as squares.
*/
fn kroma_smooth(at: vec2f, level: f32) -> vec4f {
    let size = vec2f(textureDimensions(kroma_backdrop, i32(level)));
    let pixel = at * size - 0.5;
    let part = fract(pixel);
    let start = pixel - part;
    let rest = 1.0 - part;
    let first = rest * rest * rest / 6.0;
    let second = (4.0 - 6.0 * part * part + 3.0 * part * part * part) / 6.0;
    let fourth = part * part * part / 6.0;
    let left = first + second;
    let right = 1.0 - left;
    // A look between two pixels mixes them, so four looks do.
    let low = (start - 0.5 + second / left) / size;
    let high = (start + 1.5 + fourth / right) / size;
    let above = textureSampleLevel(kroma_backdrop, kroma_sampler, low, level) * left.x
        + textureSampleLevel(kroma_backdrop, kroma_sampler, vec2f(high.x, low.y), level) * right.x;
    let below = textureSampleLevel(kroma_backdrop, kroma_sampler, vec2f(low.x, high.y), level)
        * left.x + textureSampleLevel(kroma_backdrop, kroma_sampler, high, level) * right.x;
    return above * left.y + below * right.y;
}

fn kroma_straight(color: vec4f) -> vec4f {
    return vec4f(color.rgb / max(color.a, 0.001), color.a);
}

fn backdrop(place: vec2f) -> vec4f {
    let at = kroma_behind(place);
    return kroma_straight(textureSampleLevel(kroma_backdrop, kroma_sampler, at, 0.0));
}

/*
    A level of `l` with its smooth curves is as soft as a bell curve whose spread, times itself, is
    0.583 * 4^l - 0.25 in pixels of the window. The blur is twice that spread.
*/
const kroma_CURVES: f32 = 0.583;
const kroma_LOST: f32 = 0.25;
const kroma_SHARPEST: f32 = 0.577;

fn backdrop_soft(place: vec2f, blur: f32) -> vec4f {
    let at = kroma_behind(place);
    let spread = max(blur, 0.0) * 0.5 / kroma_frame.basics.z;
    let last = f32(textureNumLevels(kroma_backdrop)) - 1.0;
    let wanted = 0.5 * log2((spread * spread + kroma_LOST) / kroma_CURVES);
    let level = clamp(wanted, 0.0, last);
    let lower = floor(level);
    var color = kroma_smooth(at, lower);
    if level > lower {
        color = mix(color, kroma_smooth(at, lower + 1.0), level - lower);
    }
    // Even the first level is a little soft, so less than that is mixed with the sharp picture.
    if spread < kroma_SHARPEST {
        let sharp = textureSampleLevel(kroma_backdrop, kroma_sampler, at, 0.0);
        color = mix(sharp, color, spread / kroma_SHARPEST);
    }
    return kroma_straight(color);
}

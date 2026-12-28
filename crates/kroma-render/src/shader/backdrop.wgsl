/*
    Makes a picture of what was drawn so far that can be looked up at any softness: each level is
    half as large as the one before it, and a little blurred. The last step of a frame that did
    this copies the finished picture to the window.
*/

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

// One triangle that covers everything.
@vertex
fn cover(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4f(corner * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
}

/*
    Four looks between the pixels weigh sixteen of them, 1 3 3 1 in both directions. That keeps
    fine details from flickering when they move.
*/
@fragment
fn halve(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(source));
    let half_size = max(floor(size * 0.5), vec2f(1.0));
    let center = position.xy / half_size;
    let step = vec2f(0.75) / size;
    return 0.25 * (
        textureSampleLevel(source, smooth_sampler, center + step * vec2f(-1.0, -1.0), 0.0)
        + textureSampleLevel(source, smooth_sampler, center + step * vec2f(1.0, -1.0), 0.0)
        + textureSampleLevel(source, smooth_sampler, center + step * vec2f(-1.0, 1.0), 0.0)
        + textureSampleLevel(source, smooth_sampler, center + step * vec2f(1.0, 1.0), 0.0)
    );
}

@fragment
fn show(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return textureLoad(source, vec2i(position.xy), 0);
}

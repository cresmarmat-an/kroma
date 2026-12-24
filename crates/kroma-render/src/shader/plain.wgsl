/*
    The version that every window starts with. It knows upright boxes, shadows, letters and
    pictures, in one color or two. Most windows never need more, and a small program is ready sooner.
*/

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
    @location(8) pixel: vec2f,
}

@vertex
fn place(@builtin(vertex_index) index: u32, instance: Instance) -> Corner {
    var out: Corner;
    out.pixel = cut_off(corner_of(index, instance), instance);
    out.position = on_window(out.pixel);
    out.area = instance.area;
    out.fill_from = instance.fill_from;
    out.fill_to = instance.fill_to;
    out.border = instance.border;
    out.details = instance.details;
    out.source = instance.source;
    out.frame = instance.frame;
    out.course = instance.course;
    return out;
}

// The color of the fill at this pixel, multiplied by its opacity.
fn fill_color(in: Corner) -> vec4f {
    let half_size = max(in.frame.zw * 0.5, vec2f(0.001));
    let point = in.pixel - in.frame.xy - half_size;
    let along = clamp(dot(point, straight_direction(in, half_size)) + 0.5, 0.0, 1.0);
    return mix(weighted(in.fill_from, 1.0), weighted(in.fill_to, 1.0), along);
}

@fragment
fn paint(in: Corner) -> @location(0) vec4f {
    let kind = u32(in.details.w) % COURSE_STEP;
    // Sampled for every kind, because the GPU has to compare neighbors to pick a level.
    let sampled = textureSample(colored, smooth_sampler, colored_place(in, kind == PICTURE));
    switch kind {
        case LETTER: { return draw_letter(in); }
        case COLORED_LETTER: { return sampled * fill_color(in).a; }
        case PICTURE: { return draw_picture(in, sampled); }
        default: { return draw_shape(in); }
    }
}

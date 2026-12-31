/*
    The version for one color over many pixels, like the background of a window. Every pixel gets
    the same color without a look at edges, corners or textures, which is most of the work where the
    processor draws, and saves time on a small graphics chip too.
*/

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) color: vec4f,
}

@vertex
fn place(@builtin(vertex_index) index: u32, instance: Instance) -> Corner {
    let far = vec2f(f32(index & 1u), f32(index >> 1u));
    var out: Corner;
    out.position = on_window(cut_off(instance.area.xy + instance.area.zw * far, instance));
    out.color = weighted(instance.fill_from, 1.0);
    return out;
}

@fragment
fn paint(in: Corner) -> @location(0) vec4f {
    return in.color;
}

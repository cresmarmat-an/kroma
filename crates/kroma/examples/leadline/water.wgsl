// The big photo behind moving water. All lengths are in the units of the sheet.

// Long waves that never stop: a direction with its number, then height, and speed.
const SWELL = array<vec4f, 6>(
    vec4f(0.0110, 0.0190, 9.0, 0.62),
    vec4f(-0.0190, 0.0130, 7.2, 0.74),
    vec4f(0.0310, -0.0080, 3.4, 0.93),
    vec4f(0.0120, 0.0370, 2.9, 1.02),
    vec4f(-0.0430, -0.0220, 1.5, 1.22),
    vec4f(0.0520, 0.0330, 0.9, 1.37),
);

// How far behind the surface the photo catches the light.
const DEEP = 105.0;

struct Surface {
    slope: vec2f,
    // How the slope changes: across, crosswise and down.
    bend: vec3f,
}

fn swell(at: vec2f, time: f32) -> Surface {
    var surface: Surface;
    // The waves wander a little, so their pattern never repeats.
    let point = at + 22.0 * sin(at.yx * vec2f(0.0071, 0.0053) + time * vec2f(0.21, 0.17));
    for (var index = 0; index < 6; index++) {
        let wave = SWELL[index];
        let phase = dot(wave.xy, point) - wave.w * time + f32(index) * 1.7;
        surface.slope += wave.z * wave.xy * cos(phase);
        surface.bend -= wave.z * sin(phase) * vec3f(wave.x * wave.x, wave.x * wave.y, wave.y * wave.y);
    }
    return surface;
}

// The waves that the app works out, from whatever touched the water.
fn ripples(place: vec2f, size: vec2f) -> Surface {
    const STEP = 11.0;
    let across = vec2f(STEP, 0.0) / size;
    let down = vec2f(0.0, STEP) / size;
    let right = waves(place + across).xy;
    let left = waves(place - across).xy;
    let below = waves(place + down).xy;
    let above = waves(place - down).xy;
    var surface: Surface;
    surface.slope = (right + left + below + above) * 0.25;
    surface.bend = vec3f(right.x - left.x, (right.y - left.y + below.x - above.x) * 0.5, below.y - above.y) / (STEP * 2.0);
    return surface;
}

// How bright the light is that bent water gathers on something `deep` behind it.
fn gathered(bend: vec3f, deep: f32) -> f32 {
    let spread = (1.0 + deep * bend.x) * (1.0 + deep * bend.z) - deep * deep * bend.y * bend.y;
    return 1.0 / sqrt(spread * spread + 0.09);
}

// The photo of this place, or on the way there from the one before.
fn scene(place: vec2f, blur: f32) -> vec3f {
    if values.mix >= 1.0 {
        return photo_soft(place, blur).rgb;
    }
    // The new photo comes in through the waves, where they are bright first.
    return mix(former_soft(place, blur).rgb, photo_soft(place, blur).rgb, smoothstep(0.0, 1.0, values.mix));
}

// The bells of the jellies draw together and let go again.
fn beat(point: vec2f, spot: vec4f, time: f32) -> vec2f {
    let away = point - spot.xy;
    let near = exp(-dot(away, away) / (spot.z * spot.z));
    let far = length(away) / spot.z;
    return away * near * spot.w * sin(time * 1.9 - far * 2.2 + spot.x);
}

fn shade(spot: Spot) -> vec4f {
    let time = values.time;
    let point = spot.point;

    // Where the surface of the sea is on the photo. It rises above it on the way down.
    let line = mix(values.sea, -0.25, smoothstep(0.0, 0.3, values.sunk))
        + 0.006 * sin(point.x * 0.021 + time * 1.7) * step(0.001, values.sunk);
    let below = smoothstep(line, line + 0.045, spot.place.y);
    let under = step(line, spot.place.y) * smoothstep(0.0, 0.05, values.sunk) * step(0.0, values.sea);

    var surface = swell(point, time);
    var own = ripples(spot.place, spot.size);
    // The steepest waves would only tear the photo apart, and draw knots of light on it.
    own.slope *= 9.0 / (1.0 + length(own.slope) * 9.0);
    own.bend *= 9.0 / (1.0 + length(own.bend) * 9.0 * DEEP * 0.85);
    surface.slope = (surface.slope * 0.30 * values.swell + own.slope) * below;
    surface.bend = (surface.bend * values.swell + own.bend) * below;

    var bent = -surface.slope * 34.0;
    let beats = beat(point, values.first, time) + beat(point, values.second, time) + beat(point, values.third, time);
    bent += beats * values.swell * below;
    // Water bends blue more than red.
    let shift = bent / spot.size;
    let blur = values.sunk * 0.7;
    var color = vec3f(
        scene(spot.place + shift * 0.93, blur).r,
        scene(spot.place + shift, blur).g,
        scene(spot.place + shift * 1.07, blur).b,
    );
    let dry = color;

    // Light that the waves gather, in fine lines. Less of it gets down to the deep.
    let light = gathered(surface.bend, DEEP);
    let reaches = 1.0 - 0.75 * values.sunk;
    color *= 1.0 + (min(light, 3.0) - 1.0) * vec3f(0.13, 0.17, 0.19) * below * reaches;

    // The sky on the slopes of waves that face it.
    let tilt = dot(own.slope, vec2f(-0.56, 0.83));
    color += vec3f(0.30, 0.52, 0.80) * smoothstep(0.08, 0.75, tilt) * below * reaches;

    // A photo from above the sea gets the color of water once the camera is below it.
    color = mix(color, color * vec3f(0.35, 0.72, 0.80) + vec3f(0.0, 0.05, 0.08), under);

    // Water takes the red first, then the green, and the blue last.
    let sunk = values.sunk;
    color *= exp(-sunk * vec3f(2.7, 1.45, 0.95));

    // The torch brings the colors back, a warm round light with a soft edge.
    let away = length(point + bent * 1.5 - values.torch.xy);
    let beam = values.torch.z * (0.75 * smoothstep(215.0, 90.0, away) + 0.25 * smoothstep(420.0, 60.0, away));
    // Down here there is open water where the photo has its sky, and nothing in it that shines back.
    let above = 1.0 - smoothstep(values.sea - 0.005, values.sea + 0.03, spot.place.y);
    let is_sky = under * above * smoothstep(0.42, 0.62, dot(dry, vec3f(0.3, 0.6, 0.1)));
    let shines = mix(vec3f(1.0), vec3f(0.03, 0.13, 0.20), is_sky);
    let lit = dry * vec3f(1.12, 1.02, 0.88) * (1.0 + 0.10 * (min(light, 3.0) - 1.0)) * shines;
    // Eyes get used to the torch, so everything else looks a little darker.
    color *= 1.0 - 0.32 * values.torch.z;
    color = mix(color, max(color, lit), beam * (0.75 + 0.25 * sunk));
    color += vec3f(0.07, 0.07, 0.05) * beam * shines;

    return vec4f(color, 1.0);
}

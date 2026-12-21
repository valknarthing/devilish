// The logo of the menus: forged script, thorns that burst out of it, ember light and sparks. See logo.rs.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Logo {
    // Seconds since the entrance began, beat (0 to 1), 1 for a calm picture without flashes, unused.
    motion: vec4<f32>,
}

@group(1) @binding(0) var<uniform> logo: Logo;
@group(1) @binding(1) var thorns: texture_2d<f32>;
@group(1) @binding(2) var smooth_edges: sampler;
@group(1) @binding(3) var word: texture_2d<f32>;
// Soft shapes: glow of the thorns, glow of the word, dark halo.
@group(1) @binding(4) var glow: texture_2d<f32>;

const EMBER = vec3<f32>(1.0, 0.20, 0.03);
const WHITE = vec3<f32>(1.0, 0.72, 0.38);
// The field in units, as in tools/blender/logo.py.
const FIELD = vec2<f32>(1000.0, 720.0);

fn part(t: f32, start: f32, end: f32) -> f32 {
    return clamp((t - start) / (end - start), 0.0, 1.0);
}

fn ease(x: f32) -> f32 {
    return 1.0 - pow(1.0 - x, 3.0);
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(vec3(p.xyx) * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

// Samples only inside of the picture.
fn pick(image: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    let inside = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);
    return textureSampleLevel(image, smooth_edges, uv, 0.0) * inside;
}

fn sparks(p: vec2<f32>, t: f32) -> f32 {
    var light = 0.0;
    for (var layer = 0; layer < 3; layer++) {
        let n = f32(layer);
        let size = 62.0 + 34.0 * n;
        let q = vec2(p.x + 14.0 * sin(t * 0.7 + n * 2.0) + n * 37.0, p.y + t * (46.0 + 30.0 * n)) / size;
        let cell = floor(q);
        let luck = hash(cell + n * 17.0);
        let place = vec2(0.2 + 0.6 * hash(cell + 3.1), 0.2 + 0.6 * hash(cell + 7.7));
        let far = length(fract(q) - place) * size;
        light += step(0.74, luck) * (0.6 + 0.4 * sin(t * 9.0 + luck * 60.0)) * smoothstep(2.6 + n * 0.5, 0.6, far) * (0.35 + 0.2 * n);
    }
    // Nothing is cut off at the border.
    let edge = 1.0 - smoothstep(0.8, 1.0, max(abs(p.x) / 500.0, abs(p.y) / 360.0));
    return light * edge;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let t = logo.motion.x;
    let lively = 1.0 - logo.motion.z;
    let running = part(t, 3.2, 4.2);
    let beat = logo.motion.y * running * (0.25 + 0.75 * lively);
    let p = (in.uv - 0.5) * FIELD;

    // Thorns grow out of the word until they fill the field, then flex with the beat.
    let grown = ease(part(t, 1.15, 2.5));
    let angle = atan2(p.y, p.x);
    let reach = 40.0 + grown * 800.0 * (0.82 + 0.10 * sin(angle * 9.0) + 0.08 * sin(angle * 23.0 + 1.0));
    let shown = step(0.001, grown) * smoothstep(reach + 5.0, reach - 5.0, length(p * vec2(0.95, 1.1)));
    let breath = 0.006 * sin(t * 1.1) * running;
    let size = vec2(0.75 + 0.25 * grown, (0.75 + 0.25 * grown) * (0.965 + 0.035 * beat + breath));
    let uv = (in.uv - 0.5) / size + 0.5;
    let spikes = pick(thorns, uv) * vec4(1.0, 1.0, 1.0, shown);
    let warm = pick(glow, uv).r * shown;

    // The word is forged: it glows, then cools to black iron.
    let forged = part(t, 0.1, 1.0);
    let word_uv = (in.uv - 0.5) / (1.06 - 0.06 * ease(forged)) + 0.5;
    let script = pick(word, word_uv) * vec4(1.0, 1.0, 1.0, forged * forged * forged);
    let soft = pick(glow, word_uv);

    // From back to front, colours multiplied by their alpha.
    let halo = 0.72 * soft.b * max(forged * soft.g * 1.4, shown);
    var color = vec3(0.0);
    var alpha = clamp(halo, 0.0, 0.8);
    let heat = max((1.0 - part(t, 1.2, 2.9)) * 0.9, running * (0.05 + 0.24 * beat));
    color = mix(color, spikes.rgb, spikes.a);
    alpha = alpha + spikes.a * (1.0 - alpha);
    var light = EMBER * warm * heat;
    // A gleam runs outwards through the thorns.
    let wave = fract((t - 3.4) / 3.4) * 900.0 - 60.0;
    light += WHITE * spikes.a * running * 0.13 * smoothstep(110.0, 0.0, abs(length(p) - wave));

    // The word throws a shadow on the thorns.
    let shade = clamp(soft.g * 0.75, 0.0, 0.75) * script.a + clamp(soft.g * 0.55, 0.0, 0.55) * forged;
    color *= 1.0 - clamp(shade, 0.0, 0.8);
    light *= 1.0 - 0.85 * script.a;
    color = mix(color, script.rgb, script.a);
    alpha = alpha + script.a * (1.0 - alpha);
    light += EMBER * soft.g * (0.95 * sin(forged * 3.1416) + running * (0.10 + 0.22 * beat)) * (1.0 - 0.8 * script.a * running);
    let flare = sin(part(t, 0.5, 1.5) * 3.1416) * 0.7;
    light += WHITE * pick(word, word_uv).a * flare;

    // The moment when the thorns break out.
    let burst = exp(-(t - 1.15) * 6.0) * step(1.15, t) * lively;
    light += WHITE * 0.75 * burst * pow(clamp(1.0 - length(p / FIELD) * 2.0, 0.0, 1.0), 1.5);
    light += vec3(1.0, 0.5, 0.16) * sparks(p, t + 20.0) * part(t, 0.0, 1.5);

    // Light adds to what is behind the logo; the interface blends, so light brings some alpha along.
    color += light;
    alpha = clamp(alpha + max(light.r, max(light.g, light.b)) * 0.7, 0.0, 1.0);
    return vec4(color / max(alpha, 0.001), alpha);
}

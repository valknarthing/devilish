// Bends the finished picture: hot air above fires, shock waves, and the smear of a heavy hit.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Ripple {
    // Place in the picture, radius and strength, all as parts of its height.
    heat: array<vec4<f32>, 6>,
    waves: array<vec4<f32>, 4>,
    // Place, strength.
    blow: vec4<f32>,
    // Width by height, time.
    view: vec4<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var<uniform> ripple: Ripple;

// The sampler of the engine does not blend neighbouring pixels.
fn smooth_at(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(picture));
    let p = uv * vec2<f32>(size) - 0.5;
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let most = size - 1;
    let a = textureLoad(picture, clamp(i, vec2(0), most), 0).rgb;
    let b = textureLoad(picture, clamp(i + vec2(1, 0), vec2(0), most), 0).rgb;
    let c = textureLoad(picture, clamp(i + vec2(0, 1), vec2(0), most), 0).rgb;
    let d = textureLoad(picture, clamp(i + vec2(1, 1), vec2(0), most), 0).rgb;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let wide = vec2(ripple.view.x, 1.0);
    let time = ripple.view.y;
    var bend = vec2(0.0);
    for (var i = 0; i < 6; i++) {
        let spot = ripple.heat[i];
        if spot.w <= 0.0 { continue; }
        // A column of hot air that rises from the fire.
        let p = (in.uv - spot.xy) * wide / spot.z;
        let up = -p.y;
        let column = exp(-p.x * p.x * 3.0) * smoothstep(-0.4, 0.3, up) * (1.0 - smoothstep(0.8, 2.6, up));
        let wave = sin(up * 11.0 - time * 7.0 + 2.0 * sin(p.x * 5.0 + time * 2.3));
        let cross = sin(up * 7.0 - time * 5.1 + p.x * 9.0);
        bend += vec2(wave, 0.5 * cross) * column * spot.w;
    }
    for (var i = 0; i < 4; i++) {
        let ring = ripple.waves[i];
        if ring.w <= 0.0 { continue; }
        let p = (in.uv - ring.xy) * wide;
        let far = length(p);
        let edge = (far - ring.z) / (0.02 + 0.22 * ring.z);
        bend -= p / max(far, 0.001) * exp(-edge * edge) * ring.w;
    }
    let uv = in.uv + bend / wide;
    if ripple.blow.z > 0.0 {
        // Smears away from the hit, more towards the edges of the picture.
        let ray = (uv - ripple.blow.xy) * ripple.blow.z;
        // Every pixel starts a little differently, so that no copies can be seen.
        let start = fract(52.9829189 * fract(dot(in.position.xy, vec2(0.06711056, 0.00583715))));
        var sum = vec3(0.0);
        for (var i = 0; i < 12; i++) {
            sum += smooth_at(uv - ray * (f32(i) + start) / 12.0);
        }
        return vec4(sum / 12.0, 1.0);
    }
    if dot(bend, bend) < 1e-9 {
        return textureLoad(picture, vec2<i32>(in.position.xy), 0);
    }
    return vec4(smooth_at(uv), 1.0);
}

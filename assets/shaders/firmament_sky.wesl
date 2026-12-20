// Sky of the Shattered Firmament: storm clouds around the wound through which the star fell.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), u.x),
                mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), u.x),
                mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

fn clouds(start: vec3<f32>) -> f32 {
    var p = start;
    var sum = 0.0;
    var size = 0.5;
    for (var i = 0; i < 5; i++) {
        sum += noise(p) * size;
        p = p * 2.07 + vec3(1.7, 9.2, 3.1);
        size *= 0.5;
    }
    return sum;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    let t = globals.time * 0.012;
    let warp = clouds(d * 2.4 + vec3(t, -t * 0.5, 0.0));
    let density = clouds(d * vec3(2.6, 4.6, 2.6) + vec3(warp * 1.6 + t, warp, -t));

    // The wound: a ragged vertical tear behind the halo.
    let side = d.x + 0.02 + (warp - 0.5) * 0.16 * (0.3 + d.y);
    let width = 0.022 + 0.05 * smoothstep(0.75, 0.15, d.y);
    let front = smoothstep(0.0, 0.3, -d.z);
    let core = exp(-abs(side) / width * 1.6) * front * smoothstep(-0.1, 0.12, d.y);
    let glow = exp(-abs(side) * 4.2) * front * smoothstep(-0.35, 0.3, d.y);

    let night = mix(vec3(0.0015, 0.0012, 0.005), vec3(0.010, 0.005, 0.017), density);
    let blood = vec3(0.075, 0.005, 0.004) * smoothstep(0.42, -0.12, d.y) * (0.25 + density);
    let cover = smoothstep(0.36, 0.66, density);
    let lit = vec3(0.95, 0.30, 0.10) * glow * glow * (1.15 - cover) * 0.5
        + vec3(1.0, 0.62, 0.32) * glow * smoothstep(0.47, 0.5, density) * smoothstep(0.58, 0.5, density) * 0.3;
    let star = step(0.9972, hash(floor(d * 210.0))) * (1.0 - cover) * smoothstep(0.1, 0.5, d.y) * 0.5;
    let wound = vec3(1.0, 0.72, 0.42) * core * (4.5 - 3.6 * cover);
    let below = smoothstep(0.0, -0.5, d.y);
    let color = night + blood + lit + wound + star;
    return vec4(mix(color, vec3(0.012, 0.002, 0.003), below * 0.7), 1.0);
}

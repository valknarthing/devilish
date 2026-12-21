// Sky of all arenas: clouds, horizon and one light, see `SkyDef` in arena.rs.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import constants;

struct Sky {
    // Colour, share of stars.
    night: vec4<f32>,
    // Colour, density at which clouds close.
    cloud: vec4<f32>,
    // Colour, height.
    horizon: vec4<f32>,
    // Colour, strength.
    glow: vec4<f32>,
    // Position of the light (x, y), size, kind: 1 tear, 2 disc, 3 curtains of light.
    shape: vec4<f32>,
    // Speed, lightning.
    motion: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;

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

/// Round points of light of different size. Some of them twinkle.
fn stars(d: vec3<f32>) -> f32 {
    let cell = floor(d * 210.0);
    let luck = hash(cell);
    let middle = normalize(cell + 0.5) * 210.0;
    // Only where the whole star lies in its cell.
    let room = 0.5 - max(max(abs(middle.x - cell.x - 0.5), abs(middle.y - cell.y - 0.5)), abs(middle.z - cell.z - 0.5));
    if luck < 0.994 || room < 0.2 {
        return 0.0;
    }
    let kind = fract(luck * 7919.0);
    let far = distance(d * 210.0, middle) / (0.14 + 0.16 * kind * kind);
    let twinkle = 0.8 + 0.2 * sin(globals.time * (1.0 + 3.0 * kind) + kind * 40.0);
    return exp(-far * far * 3.0) * (0.5 + 2.2 * kind * kind) * twinkle;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    let t = globals.time * 0.012 * sky.motion.x;
    let warp = clouds(d * 2.4 + vec3(t, -t * 0.5, 0.0));
    let density = clouds(d * vec3(2.6, 4.6, 2.6) + vec3(warp * 1.6 + t, warp, -t));
    let cover = smoothstep(sky.cloud.w - 0.15, sky.cloud.w + 0.15, density);
    let front = smoothstep(0.0, 0.3, -d.z);

    var core = 0.0;
    var glow = 0.0;
    var veil = vec3(0.0);
    if sky.shape.w < 1.5 {
        // A ragged vertical tear.
        let side = d.x - sky.shape.x + (warp - 0.5) * 0.16 * (0.3 + d.y);
        let width = sky.shape.z * (0.44 + smoothstep(0.75, 0.15, d.y));
        core = exp(-abs(side) / width * 1.6) * front * smoothstep(-0.1, 0.12, d.y);
        glow = exp(-abs(side) * 4.2) * front * smoothstep(-0.35, 0.3, d.y);
    } else if sky.shape.w < 2.5 {
        // A moon, or what is left of a sun.
        let centre = normalize(vec3(sky.shape.x, sky.shape.y, -1.0));
        let far = acos(clamp(dot(d, centre), -1.0, 1.0));
        let spots = 0.65 + 0.7 * clouds(d * 22.0);
        core = smoothstep(sky.shape.z, sky.shape.z * 0.94, far) * spots * 0.35;
        glow = exp(-max(far - sky.shape.z, 0.0) * 5.0);
    } else {
        // Curtains of light.
        let wave = d.x * 3.0 + warp * 2.6;
        let fold = pow(0.5 + 0.5 * sin(wave * 3.1 + t * 9.0), 3.0);
        let rays = 0.55 + 0.45 * noise(vec3(wave * 14.0, t * 8.0, 0.0));
        let foot = 0.16 + 0.1 * sin(wave * 1.3 + 1.0);
        let body = smoothstep(foot, foot + 0.05, d.y) * exp(-max(d.y - foot, 0.0) * 4.2);
        veil = mix(sky.glow.rgb, sky.glow.brg, smoothstep(foot, foot + 0.5, d.y)) * body * fold * rays * sky.glow.w;
    }

    let night = mix(sky.night.rgb, sky.cloud.rgb, density);
    let horizon = sky.horizon.rgb * smoothstep(sky.horizon.w, sky.horizon.w - 0.54, d.y) * (0.25 + density);
    let lit = sky.glow.rgb * sky.glow.w * glow * glow * (1.15 - cover) * 0.5
        + sky.glow.rgb * vec3(1.05, 2.1, 3.2) * glow * smoothstep(0.47, 0.5, density) * smoothstep(0.58, 0.5, density) * 0.3 * sky.glow.w;
    let star = stars(d) * (1.0 - cover) * smoothstep(0.1, 0.5, d.y) * sky.night.w;
    let light = mix(sky.glow.rgb, vec3(1.0, 0.95, 0.85), 0.35) * core * (4.5 - 3.6 * cover) * sky.glow.w;
    let bolt = vec3(0.55, 0.62, 0.9) * sky.motion.y * (0.1 + smoothstep(0.35, 0.7, density));
    let below = smoothstep(0.0, -0.5, d.y);
    let color = night + horizon + lit + light + star + veil * (1.0 - cover * 0.7) + bolt;
    return vec4(mix(color, sky.horizon.rgb * 0.15, below * 0.7), 1.0);
}

// Floors: the usual material, with puddles, wear, and a mirror image of what stands on them.
// See mirror.rs, which draws the mirror image.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import constants;

struct Wet {
    // Strength of the mirror image, share of the floor under water, roughness of the dry floor,
    // 1 if rain falls into the puddles.
    look: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> wet: Wet;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var mirror: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var mirror_sampler: sampler;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1137));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 7.13);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn clouds(p: vec2<f32>) -> f32 {
    return 0.55 * noise(p) + 0.28 * noise(p * 2.3 + 7.1) + 0.17 * noise(p * 5.1 + 3.7);
}

// Slope of the rings that drops make, one drop in each square at its own time.
fn rings(p: vec2<f32>, time: f32) -> vec2<f32> {
    var slope = vec2(0.0);
    for (var layer = 0; layer < 2; layer++) {
        let q = p * 2.2 + f32(layer) * 0.5;
        let cell = floor(q);
        let turn = time * 1.1 + hash(cell + f32(layer) * 17.0);
        let age = fract(turn);
        let at = 0.3 + 0.4 * vec2(hash(cell + floor(turn)), hash(cell.yx + floor(turn) + 5.0));
        let away = fract(q) - at;
        let far = length(away);
        let edge = (far - age * 0.3) * 40.0;
        slope += away / max(far, 0.01) * cos(edge) * exp(-edge * edge * 0.12) * (1.0 - age);
    }
    return slope;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let place = in.world_position.xyz;
    // Walls and steps of the same stone stay dry.
    let level = smoothstep(0.8, 0.95, in.world_normal.y) * (1.0 - smoothstep(0.03, 0.12, abs(place.y)));
    let large = clouds(place.xz * 0.55);
    let small = clouds(place.xz * 2.7 + 11.0);
    // Dirt gathers in some places, others are worn smooth.
    let worn = mix(0.72, 1.12, smoothstep(0.25, 0.7, 0.6 * large + 0.4 * small));
    pbr.material.base_color = vec4(pbr.material.base_color.rgb * worn, pbr.material.base_color.a);
    // Water fills the low parts of the stone first.
    let deep = 0.62 * large + 0.38 * small - (1.0 - wet.look.y);
    let damp = smoothstep(-0.12, 0.02, deep) * level;
    let water = smoothstep(0.0, 0.035, deep) * level;
    var up = vec3(0.0, 1.0, 0.0);
    if wet.look.w > 0.5 && water > 0.0 {
        let slope = rings(place.xz, globals.time) * 0.10;
        up = normalize(vec3(slope.x, 1.0, slope.y));
    }
    pbr.N = normalize(mix(pbr.N, up, water * 0.96));
    let rough = mix(mix(pbr.material.perceptual_roughness, wet.look.z * 0.7, damp * 0.6), 0.06, water);
    pbr.material.perceptual_roughness = rough;
    pbr.material.base_color = vec4(pbr.material.base_color.rgb * mix(1.0, 0.5, max(damp * 0.6, water)),
                                   pbr.material.base_color.a);
    let shown = wet.look.x * level;
    // The mirror image takes the place of the general surroundings.
    let general = pbr.specular_occlusion;
    pbr.specular_occlusion = general * (1.0 - 0.8 * shown);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    if shown > 0.0 {
        let uv = (in.position.xy - view.viewport.xy) / view.viewport.zw;
        let bent = uv + pbr.N.xz * vec2(0.05, 0.10);
        // A rough floor spreads the image, most of all upwards, as streaks under lamps.
        let blur = rough * rough * vec2(0.03, 0.11);
        let start = hash(in.position.xy) * 6.283;
        var sum = vec3(0.0);
        for (var i = 0; i < 8; i++) {
            let turn = start + f32(i) * 2.4;
            let far = sqrt((f32(i) + 0.5) / 8.0);
            let tap = textureSampleLevel(mirror, mirror_sampler, bent + vec2(cos(turn), sin(turn)) * far * blur, 0.0).rgb;
            // Single bright points would make spots.
            sum += min(tap, vec3(6.0));
        }
        let facing = saturate(dot(pbr.N, pbr.V));
        let bare = 0.07 + (max(1.0 - rough, 0.07) - 0.07) * pow(1.0 - facing, 5.0);
        out.color = vec4(out.color.rgb + sum / 8.0 * bare * shown * general * mix(0.55, 1.0, water), out.color.a);
    }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

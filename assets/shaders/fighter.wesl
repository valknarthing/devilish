// Fighters: the usual material, and what cloth, skin, feathers and glowing parts do with light.
// See `Fabric` in model.rs and tools/paint.py, which paints the maps.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::mesh_view_bindings::globals;
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import constants;

struct Fabric {
    // Brightness of the glow, 1 with a map of kinds, start of the pulse, 1 with a map of the glow.
    glow: vec4<f32>,
    // Eyes: where they look, 1 for eyes with lids, 1 when they do not blink.
    eyes: vec4<f32>,
    // Lids: how far closed, slant toward the nose, lower lid raised, opened wide.
    lids: vec4<f32>,
    // Eyes: radius of the pupil in the picture (0: as painted), flare of glowing eyes.
    face: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> fabric: Fabric;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var kinds: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var kinds_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var glow: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var glow_sampler: sampler;

// How far the lids are closed by blinking: a short moment every few seconds.
fn blink() -> f32 {
    let clock = globals.time + fabric.glow.z * 7.3;
    let round = floor(clock / 3.7);
    let chance = fract(sin(round * 12.99 + fabric.glow.z * 3.1) * 43758.55);
    let since = clock - round * 3.7 - 0.3 - chance * 2.6;
    let once = smoothstep(0.0, 0.07, since) * (1.0 - smoothstep(0.1, 0.25, since));
    // Now and then twice.
    let again = smoothstep(0.3, 0.37, since) * (1.0 - smoothstep(0.4, 0.55, since));
    return max(once, again * step(0.7, chance));
}

@fragment
fn fragment(seen: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = seen;
    // Which eye, 1 for the one on the +x side (moved by 2, see face.rs), and where on it.
    var side = 0.0;
    var spot = vec2(0.5);
@if(VERTEX_UVS_A) {
    side = select(0.0, 1.0, seen.uv.x > 1.5);
    in.uv.x -= 2.0 * side;
    spot = in.uv;
    // The iris moves over the ball.
    in.uv -= fabric.eyes.xy;
    if fabric.face.x > 0.0 && fabric.eyes.z > 0.5 {
        // The pupil grows or shrinks; the iris around it is squeezed or stretched to make room.
        let centred = in.uv * 2.0 - 1.0;
        let away = length(centred);
        let wanted = fabric.face.x;
        let painted = 0.17;
        let iris = 0.44;
        let inner = away * painted / wanted;
        let outer = painted + (away - wanted) * (iris - painted) / (iris - wanted);
        let moved = select(select(outer, inner, away < wanted), away, away >= iris);
        in.uv = centred * (moved / max(away, 1e-5)) * 0.5 + 0.5;
    }
}
    var pbr = pbr_input_from_standard_material(in, is_front);
@if(VERTEX_UVS_A) {
    // How open the place lies, cloth, how much light shines through.
    let kind = textureSample(kinds, kinds_sampler, in.uv).rgb;
    let maps = fabric.glow.y;
    let cloth = kind.g * maps;
    let thin = kind.b * maps;
    let open = mix(1.0, kind.r, maps);
    // Little light reaches the bottom of an engraving, whatever direction it comes from.
    var colour = pbr.material.base_color.rgb * mix(0.35, 1.0, open);
    // Skin: warmer and deeper than its paint, or the pale faces turn white in bright light.
    let skin = smoothstep(0.08, 0.3, thin) * (1.0 - smoothstep(0.45, 0.7, thin));
    colour *= mix(vec3(1.0), vec3(0.74, 0.6, 0.55), skin);
    pbr.specular_occlusion *= open;
    // Relief finer than a pixel would sparkle: such places shine more softly.
    let bend = dot(dpdx(pbr.N), dpdx(pbr.N)) + dot(dpdy(pbr.N), dpdy(pbr.N));
    let rough = pbr.material.perceptual_roughness;
    // From far away the shape of the body counts, not every line on it.
    pbr.N = normalize(mix(pbr.N, normalize(in.world_normal) * select(-1.0, 1.0, is_front), saturate(bend * 1.6) * 0.75));
    pbr.material.perceptual_roughness = sqrt(sqrt(saturate(pow(rough, 4.0) + min(bend * 0.5, 0.18))));
    // Fibres stand up: velvet is dark from the front and bright at its edges.
    let edge = pow(1.0 - saturate(dot(pbr.N, pbr.V)), 2.0);
    let velvet = colour * (0.75 + 1.9 * edge) + vec3(0.03) * edge;
    pbr.material.base_color = vec4(mix(colour, velvet, cloth), pbr.material.base_color.a);
    pbr.material.diffuse_transmission = thin * 0.22;
    // Eyes, gems and runes breathe slowly.
    let breath = 0.85 + 0.15 * sin(globals.time * 2.1 + fabric.glow.z);
    let flare = max(1.0 + fabric.face.y, 0.3);
    let shine = textureSample(glow, glow_sampler, in.uv).rgb * (fabric.glow.x * fabric.glow.w * breath * flare);
    pbr.material.emissive = vec4(pbr.material.emissive.rgb + shine, pbr.material.emissive.a);
    if fabric.eyes.z > 0.5 {
        // Across the ball and up, -1 to 1. The upper lid comes down, the lower one rises a little.
        let place = vec2(spot.x * 2.0 - 1.0, 1.0 - spot.y * 2.0);
        let closed = max(fabric.lids.x, blink() * (1.0 - fabric.eyes.w));
        let open = 1.0 - closed;
        let bow = place.x * place.x;
        // 1 at the nose, -1 at the outer corner.
        let inward = select(place.x, -place.x, side > 0.5);
        // Anger pulls the upper lid down toward the nose, fear opens it wide.
        let upper = mix(0.4, -0.36, closed) - 0.3 * bow * open
            + fabric.lids.w * 0.16 * open
            - fabric.lids.y * (0.1 + 0.22 * inward) * open;
        // Pain and a smile push the lower lid up.
        let lower = min(
            mix(-0.62, -0.34, closed) + 0.2 * bow * open
                + fabric.lids.z * (0.26 - 0.12 * bow) * open
                - fabric.lids.w * 0.06,
            upper - 0.02,
        );
        let fine = max(fwidth(place.y), 0.01);
        let above = smoothstep(-fine, fine, place.y - upper);
        let below = smoothstep(-fine, fine, lower - place.y);
        let cover = max(above, below);
        // Lashes and the shadow of the edge.
        let lash = 1.0 - smoothstep(0.0, 0.11 + fine, place.y - upper);
        let fold = 1.0 - 0.35 * smoothstep(0.1, 0.0, abs(place.y - upper - 0.42));
        let tone = kind * vec3(0.74, 0.6, 0.55) * fold * mix(1.0, 0.12, lash * above);
        pbr.material.base_color = vec4(mix(pbr.material.base_color.rgb, tone, cover), pbr.material.base_color.a);
        pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.6, cover);
        pbr.material.emissive = vec4(pbr.material.emissive.rgb - shine * cover, pbr.material.emissive.a);
    }
}
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

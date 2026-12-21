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
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> fabric: Fabric;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var kinds: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var kinds_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var glow: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var glow_sampler: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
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
    let shine = textureSample(glow, glow_sampler, in.uv).rgb * (fabric.glow.x * fabric.glow.w * breath);
    pbr.material.emissive = vec4(pbr.material.emissive.rgb + shine, pbr.material.emissive.a);
}
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

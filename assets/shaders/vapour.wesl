// Smoke, fire and magic: particles that dissolve in shreds and fade softly where they touch things.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::view_transformations::depth_ndc_to_view_z;
import constants;

@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var shapes: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var shapes_sampler: sampler;
// 1 for layers that add light, 0 for those that cover.
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> adds: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let shape = textureSample(shapes, shapes_sampler, in.uv);
    // How far it has dissolved: thin parts go first.
    let gone = in.uv_b.x;
    var alpha = saturate((shape.a - gone) / (1.0 - 0.75 * gone)) * in.color.a;
@if(DEPTH_PREPASS) {
    // Depth in metres over which it fades in front of a surface.
    if in.uv_b.y > 0.0 {
        let behind = depth_ndc_to_view_z(prepass_depth(in.position, 0u));
        let here = depth_ndc_to_view_z(in.position.z);
        alpha *= saturate((here - behind) / in.uv_b.y);
    }
}
    let colour = in.color.rgb * shape.rgb;
    if adds.x > 0.5 {
        return vec4(colour * alpha, 0.0);
    }
    return vec4(colour, alpha);
}

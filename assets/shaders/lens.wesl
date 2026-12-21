// Depth blur without halos. Takes the place of the engine's own shader (see optics.rs) and keeps
// its interface: names, bindings and passes must match `dof.wesl` of Bevy 0.20.
// The original also mixes sharp bodies into the blur behind them, which frays their edges.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::depth_ndc_to_view_z;

struct DepthOfFieldParams {
    focal_distance: f32,
    focal_length: f32,
    coc_scale_factor: f32,
    max_circle_of_confusion_diameter: f32,
    max_depth: f32,
    pad_a: u32,
    pad_b: u32,
    pad_c: u32,
}

struct DualOutput {
    @location(0) output_0: vec4<f32>,
    @location(1) output_1: vec4<f32>,
}

@if(MULTISAMPLED)
@group(0) @binding(1) var depth_texture: texture_depth_multisampled_2d;
@else
@group(0) @binding(1) var depth_texture: texture_depth_2d;
@group(0) @binding(2) var color_texture_a: texture_2d<f32>;
@if(DUAL_INPUT)
@group(0) @binding(3) var color_texture_b: texture_2d<f32>;
@group(1) @binding(0) var<uniform> dof_params: DepthOfFieldParams;
@group(1) @binding(1) var color_texture_sampler: sampler;

// Radius in pixels over which a point is spread, 0 for what is in focus.
fn spread(pixel: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(color_texture_a));
    let raw = textureLoad(depth_texture, clamp(pixel, vec2(0), size - 1), 0);
    let depth = min(-depth_ndc_to_view_z(raw), dof_params.max_depth);
    let focus = dof_params.focal_distance;
    let wide = dof_params.coc_scale_factor * abs(depth - focus)
        / (depth * max(focus - dof_params.focal_length, 1e-6));
    return 0.5 * min(wide * f32(size.y), dof_params.max_circle_of_confusion_diameter);
}

// Share of a point `away` pixels from here: none if it is too sharp to reach this place.
fn reach(place: vec2<f32>, away: f32) -> f32 {
    return saturate(spread(vec2<i32>(floor(place))) - away + 1.0);
}

fn gaussian(place: vec2<f32>, along: vec2<f32>) -> vec4<f32> {
    let radius = spread(vec2<i32>(place));
    let size = vec2<f32>(textureDimensions(color_texture_a));
    var sum = textureSampleLevel(color_texture_a, color_texture_sampler, place / size, 0.0).rgb;
    if radius < 0.5 {
        return vec4(sum, 1.0);
    }
    var total = 1.0;
    let sigma = radius * 0.5;
    let support = i32(ceil(sigma * 1.5));
    for (var i = 1; i <= support; i += 2) {
        // Two neighbours at once, with the weight of both.
        let away = f32(i) + 0.5;
        let weight = 2.0 * exp(-away * away / (2.0 * sigma * sigma));
        for (var side = -1.0; side < 2.0; side += 2.0) {
            let near = place + along * side * f32(i);
            let far = place + along * side * f32(i + 1);
            let share = weight * min(reach(near, f32(i)), reach(far, f32(i + 1)));
            sum += textureSampleLevel(
                color_texture_a, color_texture_sampler, 0.5 * (near + far) / size, 0.0).rgb * share;
            total += share;
        }
    }
    return vec4(sum / total, 1.0);
}

@fragment
fn gaussian_horizontal(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return gaussian(in.position.xy, vec2(1.0, 0.0));
}

@fragment
fn gaussian_vertical(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return gaussian(in.position.xy, vec2(0.0, 1.0));
}

// The hexagon of a lens, made of blurs in three directions.
const DOWN = vec2(0.0, 1.0);
const RIGHT = vec2(0.8660254, -0.5);
const LEFT = vec2(-0.8660254, -0.5);

fn box(colors: texture_2d<f32>, place: vec2<f32>, along: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(colors));
    let support = i32(round(spread(vec2<i32>(place))));
    var sum = textureSampleLevel(colors, color_texture_sampler, place / size, 0.0).rgb;
    var total = 1.0;
    for (var i = 1; i <= support; i += 1) {
        let there = place + along * f32(i);
        let share = reach(there, f32(i));
        sum += textureSampleLevel(colors, color_texture_sampler, there / size, 0.0).rgb * share;
        total += share;
    }
    return sum / total;
}

@fragment
fn bokeh_pass_a(in: FullscreenVertexOutput) -> DualOutput {
    let vertical = box(color_texture_a, in.position.xy, DOWN);
    let diagonal = box(color_texture_a, in.position.xy, RIGHT);
    var output: DualOutput;
    output.output_0 = vec4(vertical, 1.0);
    output.output_1 = vec4(mix(vertical, diagonal, 0.5), 1.0);
    return output;
}

@if(DUAL_INPUT)
@fragment
fn bokeh_pass_b(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let a = box(color_texture_a, in.position.xy, RIGHT);
    let b = box(color_texture_b, in.position.xy, LEFT);
    return vec4(mix(a, b, 0.5), 1.0);
}

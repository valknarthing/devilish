// Enlarges the scene to the size of the window. A plain filter turns slanted edges into steps; this
// one looks at the brightness around every pixel, finds the direction of the edge and smooths along
// it, not across. After "FidelityFX Super Resolution 1.0" (EASU) by AMD, MIT licence, see CREDITS.md.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var scene: texture_2d<f32>;

struct Edge {
    direction: vec2<f32>,
    strength: f32,
}

// Roughly the spacing of the eye: overshoots stay equal in dark and bright places.
fn pick(at: vec2<i32>, last: vec2<i32>) -> vec3<f32> {
    return sqrt(textureLoad(scene, clamp(at, vec2(0), last), 0).rgb);
}

fn brightness(color: vec3<f32>) -> f32 {
    return color.g + 0.5 * (color.r + color.b);
}

// What the cross around one of the four nearest pixels says about the edge.
fn look(edge: ptr<function, Edge>, weight: f32, up: f32, left: f32, here: f32, right: f32, down: f32) {
    let across = right - left;
    let along = down - up;
    let x = abs(across) / max(max(abs(right - here), abs(here - left)), 1e-5);
    let y = abs(along) / max(max(abs(down - here), abs(here - up)), 1e-5);
    let clear = saturate(vec2(x, y));
    (*edge).direction += vec2(across, along) * weight;
    (*edge).strength += dot(clear * clear, vec2(weight));
}

struct Shape {
    direction: vec2<f32>,
    stretch: vec2<f32>,
    lobe: f32,
    limit: f32,
}

fn tap(sum: ptr<function, vec4<f32>>, offset: vec2<f32>, shape: Shape, color: vec3<f32>) {
    let turned = vec2(
        dot(offset, shape.direction),
        dot(offset, vec2(-shape.direction.y, shape.direction.x)),
    ) * shape.stretch;
    // Close to a Lanczos kernel without sine and square root.
    let far = min(dot(turned, turned), shape.limit);
    var base = 0.4 * far - 1.0;
    var window = shape.lobe * far - 1.0;
    base = 1.5625 * base * base - 0.5625;
    window *= window;
    *sum += vec4(color, 1.0) * (base * window);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = textureDimensions(scene);
    let last = vec2<i32>(size) - 1;
    let place = in.uv * vec2<f32>(size) - 0.5;
    let corner = floor(place);
    let p = place - corner;
    let at = vec2<i32>(corner);

    //     b c
    //   e f g h
    //   i j k l
    //     n o
    let f = pick(at, last);
    let g = pick(at + vec2(1, 0), last);
    let j = pick(at + vec2(0, 1), last);
    let k = pick(at + vec2(1, 1), last);
    let low = min(min(f, g), min(j, k));
    let high = max(max(f, g), max(j, k));
    // Most of the picture is blurred background without any edge.
    if (all(high - low < vec3(0.012))) {
        let color = mix(mix(f, g, p.x), mix(j, k, p.x), p.y);
        return vec4(color * color, 1.0);
    }
    let b = pick(at + vec2(0, -1), last);
    let c = pick(at + vec2(1, -1), last);
    let e = pick(at + vec2(-1, 0), last);
    let h = pick(at + vec2(2, 0), last);
    let i = pick(at + vec2(-1, 1), last);
    let l = pick(at + vec2(2, 1), last);
    let n = pick(at + vec2(0, 2), last);
    let o = pick(at + vec2(1, 2), last);
    let fb = brightness(f);
    let gb = brightness(g);
    let jb = brightness(j);
    let kb = brightness(k);

    var edge = Edge(vec2(0.0), 0.0);
    look(&edge, (1.0 - p.x) * (1.0 - p.y), brightness(b), brightness(e), fb, gb, jb);
    look(&edge, p.x * (1.0 - p.y), brightness(c), fb, gb, brightness(h), kb);
    look(&edge, (1.0 - p.x) * p.y, fb, brightness(i), jb, kb, brightness(n));
    look(&edge, p.x * p.y, gb, jb, kb, brightness(l), brightness(o));

    let long = dot(edge.direction, edge.direction);
    let direction = select(edge.direction * inverseSqrt(max(long, 1e-9)), vec2(1.0, 0.0), long < 3e-5);
    let clear = 0.25 * edge.strength * edge.strength;
    let reach = 1.0 / max(abs(direction.x), abs(direction.y));
    let lobe = 0.5 - 0.29 * clear;
    let shape = Shape(
        direction,
        vec2(1.0 + (reach - 1.0) * clear, 1.0 - 0.5 * clear),
        lobe,
        1.0 / lobe,
    );

    var sum = vec4(0.0);
    tap(&sum, vec2(0.0, -1.0) - p, shape, b);
    tap(&sum, vec2(1.0, -1.0) - p, shape, c);
    tap(&sum, vec2(-1.0, 0.0) - p, shape, e);
    tap(&sum, vec2(0.0, 0.0) - p, shape, f);
    tap(&sum, vec2(1.0, 0.0) - p, shape, g);
    tap(&sum, vec2(2.0, 0.0) - p, shape, h);
    tap(&sum, vec2(-1.0, 1.0) - p, shape, i);
    tap(&sum, vec2(0.0, 1.0) - p, shape, j);
    tap(&sum, vec2(1.0, 1.0) - p, shape, k);
    tap(&sum, vec2(2.0, 1.0) - p, shape, l);
    tap(&sum, vec2(0.0, 2.0) - p, shape, n);
    tap(&sum, vec2(1.0, 2.0) - p, shape, o);
    // Never brighter or darker than the pixels next to it.
    let color = clamp(sum.rgb / sum.a, low, high);
    return vec4(color * color, 1.0);
}

// Licence of the method above:
//
// Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
//
// Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
// associated documentation files (the "Software"), to deal in the Software without restriction,
// including without limitation the rights to use, copy, modify, merge, publish, distribute,
// sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all copies or
// substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
// NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
// NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES
// OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
// CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

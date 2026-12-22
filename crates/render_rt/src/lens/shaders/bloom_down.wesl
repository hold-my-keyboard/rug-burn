// One step down the bloom pyramid: thirteen taps, as in "Next Generation Post Processing in Call
// of Duty: Advanced Warfare" (Jimenez 2014).
import package::lens::shaders::bindings::linear_clamp;

@group(1) @binding(0) var source: texture_2d<f32>;
@group(1) @binding(1) var dest: texture_storage_2d<rgba16float, write>;

fn at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, linear_clamp, uv, 0.0).rgb;
}

@compute @workgroup_size(8, 8, 1)
fn down(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(dest);
    if any(id.xy >= size) {
        return;
    }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let t = 1.0 / vec2<f32>(textureDimensions(source));
    var corners = at(uv + t * vec2<f32>(-2.0, -2.0)) + at(uv + t * vec2<f32>(2.0, -2.0));
    corners += at(uv + t * vec2<f32>(-2.0, 2.0)) + at(uv + t * vec2<f32>(2.0, 2.0));
    var sides = at(uv + t * vec2<f32>(0.0, -2.0)) + at(uv + t * vec2<f32>(0.0, 2.0));
    sides += at(uv + t * vec2<f32>(-2.0, 0.0)) + at(uv + t * vec2<f32>(2.0, 0.0));
    var inner = at(uv) + at(uv + t * vec2<f32>(-1.0, -1.0)) + at(uv + t * vec2<f32>(1.0, -1.0));
    inner += at(uv + t * vec2<f32>(-1.0, 1.0)) + at(uv + t * vec2<f32>(1.0, 1.0));
    let sum = corners * 0.03125 + sides * 0.0625 + inner * 0.125;
    textureStore(dest, vec2<i32>(id.xy), vec4<f32>(sum, 1.0));
}

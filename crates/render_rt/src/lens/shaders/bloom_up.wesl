// One step up the bloom pyramid: a 3x3 tent of the smaller level is added to the bigger one.
import package::lens::shaders::bindings::linear_clamp;

@group(1) @binding(0) var source: texture_2d<f32>;
@group(1) @binding(1) var dest: texture_storage_2d<rgba16float, read_write>;

/// How much of the smaller levels is carried up: below one, wide glow is softer than tight glow.
/// All levels together come to 2.7 times the first. With much more, wide glow lies over the whole
/// picture like a veil and turns its blacks grey.
const CARRY: f32 = 0.65;

fn at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, linear_clamp, uv, 0.0).rgb;
}

@compute @workgroup_size(8, 8, 1)
fn up(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(dest);
    if any(id.xy >= size) {
        return;
    }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let t = 1.0 / vec2<f32>(textureDimensions(source));
    var sum = at(uv) * 4.0;
    sum += (at(uv + t * vec2<f32>(-1.0, 0.0)) + at(uv + t * vec2<f32>(1.0, 0.0))) * 2.0;
    sum += (at(uv + t * vec2<f32>(0.0, -1.0)) + at(uv + t * vec2<f32>(0.0, 1.0))) * 2.0;
    sum += at(uv + t * vec2<f32>(-1.0, -1.0)) + at(uv + t * vec2<f32>(1.0, -1.0));
    sum += at(uv + t * vec2<f32>(-1.0, 1.0)) + at(uv + t * vec2<f32>(1.0, 1.0));
    let here = textureLoad(dest, vec2<i32>(id.xy)).rgb;
    textureStore(dest, vec2<i32>(id.xy), vec4<f32>(here + sum * (CARRY / 16.0), 1.0));
}

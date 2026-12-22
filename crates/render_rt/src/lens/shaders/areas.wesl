// How bright every part of the picture is, for the local exposure (`local_light.wesl`). The
// picture is divided into square fields. Each keeps the mean of its darker and of its brighter
// half apart, so that a field with the edge between a dark car and a bright window knows both.
import package::lens::shaders::bindings::linear_clamp;
import package::lens::shaders::base::luma;

@group(1) @binding(0) var half_in: texture_2d<f32>;
@group(1) @binding(1) var areas_out: texture_storage_2d<rgba16float, write>;

/// Looks along each side of a field, and all of them.
const LOOKS: u32 = 12u;
const ALL: u32 = 144u;

@compute @workgroup_size(8, 8, 1)
fn measure(@builtin(global_invocation_id) id: vec3<u32>) {
    let fields = textureDimensions(areas_out);
    if any(id.xy >= fields) {
        return;
    }
    var levels: array<f32, 144>;
    var sum = 0.0;
    for (var i = 0u; i < ALL; i += 1u) {
        let place = (vec2<f32>(f32(i % LOOKS), f32(i / LOOKS)) + 0.5) / f32(LOOKS);
        let uv = (vec2<f32>(id.xy) + place) / vec2<f32>(fields);
        let c = textureSampleLevel(half_in, linear_clamp, uv, 0.0).rgb;
        let level = log2(max(luma(c), 1.0e-5));
        levels[i] = level;
        sum += level;
    }
    let mean = sum / f32(ALL);
    // Sum of the levels and number of looks on either side of the mean.
    var dark = vec2<f32>(0.0);
    var bright = vec2<f32>(0.0);
    for (var i = 0u; i < ALL; i += 1u) {
        let look = vec2<f32>(levels[i], 1.0);
        if look.x < mean {
            dark += look;
        } else {
            bright += look;
        }
    }
    textureStore(areas_out, vec2<i32>(id.xy), vec4<f32>(
        dark.x / max(dark.y, 1.0),
        dark.y / f32(ALL),
        bright.x / max(bright.y, 1.0),
        bright.y / f32(ALL),
    ));
}

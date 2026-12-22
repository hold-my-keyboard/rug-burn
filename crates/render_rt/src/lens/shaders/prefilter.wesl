// Full resolution picture to half resolution: colour, and the signed blur radius (half resolution
// pixels, positive behind the subject) in the alpha channel.
import package::lens::shaders::bindings::{lens, point_clamp};
import package::lens::shaders::base::{clamp_bright, merge_blurred};
import package::lens::shaders::focus::{blur_radii, depth_pixel, inverse_distance, ray_slope};

@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var depth: texture_depth_2d;
@group(1) @binding(2) var half_out: texture_storage_2d<rgba16float, write>;

fn depth_at(uv: vec2<f32>) -> f32 {
    let p = depth_pixel(uv) / vec2<f32>(textureDimensions(depth));
    return textureSampleLevel(depth, point_clamp, p, 0);
}

fn colour_at(pixel: vec2<i32>, last: vec2<i32>) -> vec3<f32> {
    return clamp_bright(textureLoad(src, min(pixel, last), 0).rgb);
}

@compute @workgroup_size(8, 8, 1)
fn prefilter(@builtin(global_invocation_id) id: vec3<u32>) {
    let half_size = textureDimensions(half_out);
    if any(id.xy >= half_size) {
        return;
    }
    let out_size = lens.sizes.xy;
    let last = vec2<i32>(out_size) - 1;
    let corner = vec2<i32>(id.xy * 2u);
    let uv = (vec2<f32>(corner) + 1.0) / out_size;

    // The depth of each of the four output pixels, nearest sample.
    let quarter = 0.5 / out_size;
    let depths = vec4<f32>(
        depth_at(uv - quarter),
        depth_at(uv + vec2<f32>(quarter.x, -quarter.y)),
        depth_at(uv + vec2<f32>(-quarter.x, quarter.y)),
        depth_at(uv + quarter),
    );
    let radii = 0.5 * blur_radii(ray_slope(uv), inverse_distance(depths));
    textureStore(half_out, vec2<i32>(id.xy), merge_blurred(
        vec4<f32>(colour_at(corner, last), radii.x),
        vec4<f32>(colour_at(corner + vec2<i32>(1, 0), last), radii.y),
        vec4<f32>(colour_at(corner + vec2<i32>(0, 1), last), radii.z),
        vec4<f32>(colour_at(corner + vec2<i32>(1, 1), last), radii.w),
    ));
}

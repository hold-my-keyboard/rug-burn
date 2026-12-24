// Full resolution picture to half resolution: colour, and the signed blur radius (half resolution
// pixels, positive behind the subject) in the alpha channel.
import package::lens::shaders::bindings::{lens, point_clamp};
import package::lens::shaders::base::{clamp_bright, merge_blurred};
import package::lens::shaders::focus::{blur_radii, depth_pixel, inverse_distance, ray_slope};

@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var depth: texture_depth_2d;
@group(1) @binding(2) var half_out: texture_storage_2d<rgba16float, write>;

/// Depth of the four pixels of a block, each time the nearest one next to it.
///
/// The colours have been steadied by the upscaler, the depth has not: its outlines jump by up to a pixel
/// from frame to frame. So the outline of a sharp thing in front was taken for a part of the blurred room
/// behind it in some frames, and its colour flickered through the blur. This way it always belongs to the
/// thing in front.
fn nearest_depths(middle: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(depth));
    let at = depth_pixel(middle);
    let low = max(at - 1.0, vec2<f32>(1.0));
    let high = min(at + 1.0, lens.sizes.zw - 1.0);
    let top_left = textureGather(depth, point_clamp, low / size);
    let top_right = textureGather(depth, point_clamp, vec2<f32>(high.x, low.y) / size);
    let bottom_left = textureGather(depth, point_clamp, vec2<f32>(low.x, high.y) / size);
    let bottom_right = textureGather(depth, point_clamp, high / size);
    // Gather order: bottom left, bottom right, top right, top left. Larger is nearer.
    let inner = max(max(top_left.y, top_right.x), max(bottom_left.z, bottom_right.w));
    return max(vec4<f32>(inner), vec4<f32>(
        nearest(top_left),
        nearest(top_right),
        nearest(bottom_left),
        nearest(bottom_right),
    ));
}

fn nearest(depths: vec4<f32>) -> f32 {
    return max(max(depths.x, depths.y), max(depths.z, depths.w));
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

    let radii = 0.5 * blur_radii(ray_slope(uv), inverse_distance(nearest_depths(uv)));
    textureStore(half_out, vec2<i32>(id.xy), merge_blurred(
        vec4<f32>(colour_at(corner, last), radii.x),
        vec4<f32>(colour_at(corner + vec2<i32>(1, 0), last), radii.y),
        vec4<f32>(colour_at(corner + vec2<i32>(0, 1), last), radii.z),
        vec4<f32>(colour_at(corner + vec2<i32>(1, 1), last), radii.w),
    ));
}

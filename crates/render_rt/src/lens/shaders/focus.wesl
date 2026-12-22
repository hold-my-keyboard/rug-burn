// The focus model of the lens: how blurred a point in the scene is.
//
// These functions read the uniforms directly: passing the whole struct along would copy its
// array of spots for every call, which costs more than all the rest of the lens.
import package::lens::shaders::bindings::{lens, view};
import package::lens::shaders::base::MAX_SPOTS;

/// Slopes (right, up) of the view ray through a point of the picture, uv from the top left.
fn ray_slope(uv: vec2<f32>) -> vec2<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    return ndc / vec2<f32>(view.clip_from_view[0][0], view.clip_from_view[1][1]);
}

/// Where a point of the (steady) picture lies in the depth buffer, in internal pixels: the
/// geometry of a frame is drawn with a sub-pixel offset for the upscaler.
fn depth_pixel(uv: vec2<f32>) -> vec2<f32> {
    let jitter = view.clip_from_view[2].xy * vec2<f32>(-0.5, 0.5);
    return clamp((uv + jitter) * lens.sizes.zw, vec2<f32>(0.5), lens.sizes.zw - 0.5);
}

/// Inverse forward distance of depth buffer values (reverse z, infinite far plane).
fn inverse_distance(depth: vec4<f32>) -> vec4<f32> {
    return depth / view.clip_from_view[3][2];
}

/// Blur of four points on the same view ray, as a share of the full blur: negative in front of
/// the sharp range, positive behind it. Explained at `Optics` in `lens/focus.rs`.
fn blur_shares(slope: vec2<f32>, inverse: vec4<f32>) -> vec4<f32> {
    let rise = dot(lens.up.xyz, vec3<f32>(slope, 1.0));
    let height = rise / max(inverse, vec4<f32>(1.0e-5)) + lens.up.w;
    let above = smoothstep(vec4<f32>(lens.tilt.y), vec4<f32>(lens.tilt.z), abs(height));
    let behind = max(1.0 - lens.range.y * inverse, vec4<f32>(0.0));
    let front = clamp(lens.range.x * inverse - 1.0, vec4<f32>(0.0), vec4<f32>(1.0));
    return behind * mix(vec4<f32>(lens.tilt.x), vec4<f32>(1.0), above) - front;
}

/// 0 inside a spot that has to stay readable, 1 outside, soft in between.
fn outside_spots(p: vec3<f32>) -> f32 {
    var outside = 1.0;
    for (var i = 0u; i < min(lens.flags.y, MAX_SPOTS); i += 1u) {
        let away = distance(p, lens.spots[i].xyz) * lens.spots[i].w;
        outside = min(outside, smoothstep(1.0, 1.75, away));
    }
    return outside;
}

/// Signed blur radius in output pixels of four points on one view ray.
fn blur_radii(slope: vec2<f32>, inverse: vec4<f32>) -> vec4<f32> {
    let radii = blur_shares(slope, inverse) * lens.range.z;
    let allowed = lens.range.w;
    if lens.flags.y == 0u || all(abs(radii) <= vec4<f32>(allowed)) {
        return radii;
    }
    let ray = vec3<f32>(slope, 1.0);
    let forward = 1.0 / max(inverse, vec4<f32>(1.0e-5));
    let outside = vec4<f32>(
        outside_spots(ray * forward.x),
        outside_spots(ray * forward.y),
        outside_spots(ray * forward.z),
        outside_spots(ray * forward.w),
    );
    let limit = mix(vec4<f32>(allowed), vec4<f32>(lens.range.z), outside);
    return clamp(radii, -limit, limit);
}

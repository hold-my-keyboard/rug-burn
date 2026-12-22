// Depth of field at half resolution. Two layers are gathered with discs of taps:
//
// * far: everything behind the subject. A pixel collects colour only from pixels whose own blur
//   reaches it, so sharp things never bleed into the blur, and the blur stops at the edge of a
//   sharper object in front. Written as colour times coverage, so the compositor can tell
//   "no blur here" from "black".
// * near: everything in front of the subject. It spills over what is behind it, up to the largest
//   radius of the neighbourhood (`tiles`), and fades out at its own edge.
//
// The taps lie on rings, each tap standing for the same area, and read the level of the picture's
// pyramid whose texels are about that big. So a bright point becomes an even, round disc with all
// of its light, there is no noise, and nothing crawls when the camera moves.
import package::lens::shaders::bindings::{linear_clamp, lens};

@group(1) @binding(0) var half_tex: texture_2d<f32>;
@group(1) @binding(1) var tiles_tex: texture_2d<f32>;
@group(1) @binding(2) var far_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(3) var near_out: texture_storage_2d<rgba16float, write>;

/// Blurs below this many half resolution pixels are left to the sharp picture.
const MIN_RADIUS: f32 = 0.4;
const MAX_RINGS: f32 = 4.0;
const TAU: f32 = 6.2831853;

/// Rings that a disc of this radius needs: more would only be visible in bigger discs.
fn ring_count(radius: f32) -> f32 {
    return clamp(ceil(radius * 0.36), 1.0, MAX_RINGS);
}

/// Pyramid level whose texels are about as big as the gap between two rings.
fn tap_level(gap: f32) -> f32 {
    return clamp(log2(max(gap, 1.0)) - 0.1, 0.0, 3.0);
}

/// Blur radius at a tap, unfiltered: halfway between a thing in front and the wall behind it the
/// filtered radius passes through zero, and there is nothing sharp there.
fn tap_blur(uv: vec2<f32>, level: u32) -> f32 {
    let size = vec2<f32>(textureDimensions(half_tex, level));
    let texel = clamp(vec2<i32>(uv * size), vec2<i32>(0), vec2<i32>(size) - 1);
    return textureLoad(half_tex, texel, level).a;
}

/// How many taps' worth of light a point with this blur gives, where the disc of taps has the
/// squared radius `widest`.
fn tap_share(blur: f32, widest: f32) -> f32 {
    return min(widest / max(blur * blur, 1.0), 4.0);
}

@compute @workgroup_size(8, 8, 1)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(half_tex);
    if any(id.xy >= size) {
        return;
    }
    let texel = vec2<i32>(id.xy);
    let inv_size = 1.0 / vec2<f32>(size);
    let uv = (vec2<f32>(id.xy) + 0.5) * inv_size;
    let centre = textureLoad(half_tex, texel, 0);
    let limit = lens.range.z * 0.5;

    var far = vec4<f32>(0.0);
    let far_radius = min(centre.a, limit);
    if far_radius > MIN_RADIUS {
        let rings = ring_count(far_radius);
        let gap = far_radius / (rings + 0.5);
        let level = tap_level(gap);
        let middle = textureSampleLevel(half_tex, linear_clamp, uv, level);
        far = vec4<f32>(middle.rgb, 1.0);
        var count = 1.0;
        for (var ring = 1.0; ring <= rings; ring += 1.0) {
            let around = ring * 6.0;
            let away = ring * gap;
            for (var k = 0.0; k < around; k += 1.0) {
                let angle = (k + 0.5 * ring) * TAU / around;
                let offset = vec2<f32>(cos(angle), sin(angle)) * away;
                let tap = textureSampleLevel(half_tex, linear_clamp, uv + offset * inv_size, level);
                // A tap counts when its own blur disc covers this pixel.
                var w = clamp(tap.a - away + 1.0, 0.0, 1.0);
                // Something much blurrier than this pixel is behind it: it must not show through.
                if tap.a > far_radius {
                    w *= clamp(1.6 * far_radius / tap.a - 0.3, 0.0, 1.0);
                }
                far += vec4<f32>(tap.rgb, 1.0) * w;
            }
            count += around;
        }
        far /= count;
    }

    // The widest foreground blur that can reach this pixel.
    let near_radius = min(textureSampleLevel(tiles_tex, linear_clamp, uv, 0.0).g, limit);

    var near = vec4<f32>(0.0);
    if near_radius > MIN_RADIUS {
        let rings = ring_count(near_radius);
        let gap = near_radius / (rings + 0.5);
        let level = tap_level(gap);
        let whole_level = u32(level + 0.5);
        let own = clamp(-centre.a, 0.0, 1.0);
        // One tap's share of the disc that a point with this blur makes. The disc of taps is as
        // big as the widest blur around, which can be wider than that of the tap.
        let widest = near_radius * near_radius;
        near = vec4<f32>(centre.rgb, 1.0) * own * tap_share(centre.a, widest);
        var behind = vec4<f32>(0.0);
        var count = 1.0;
        for (var ring = 1.0; ring <= rings; ring += 1.0) {
            let around = ring * 6.0;
            let away = ring * gap;
            for (var k = 0.0; k < around; k += 1.0) {
                let angle = (k + 0.5 * ring) * TAU / around;
                let offset = vec2<f32>(cos(angle), sin(angle)) * away;
                let at = uv + offset * inv_size;
                let tap = vec4<f32>(textureSampleLevel(half_tex, linear_clamp, at, level).rgb, 1.0);
                let blur = tap_blur(at, whole_level);
                let reaches = clamp(-blur - away + 1.0, 0.0, 1.0) * clamp(-blur * 2.0, 0.0, 1.0);
                near += tap * reaches * tap_share(blur, widest);
                behind += tap * clamp(blur - centre.a - 1.0, 0.0, 1.0);
            }
            count += around;
        }
        near /= count;
        near /= max(near.a, 1.0);
        // Pixels of the foreground itself have no picture of what is behind them. Their
        // neighbours lend theirs, so the edge fades evenly on both sides of the outline. Without
        // such neighbours, as on the floor in front of the car, the pixel is all foreground.
        let known = clamp(behind.a / (0.1 * count), 0.0, 1.0);
        let fill = mix(near.rgb / max(near.a, 1.0e-3), behind.rgb / max(behind.a, 1.0e-3), known);
        near += vec4<f32>(fill, 1.0) * own * (1.0 - near.a);
    }
    textureStore(far_out, texel, far);
    textureStore(near_out, texel, near);
}

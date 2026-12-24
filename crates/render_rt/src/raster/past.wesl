// How a block of four pixels finds itself again in the last frame. The filter (`half.wesl`) asks for the light
// it had there, the rays of the hybrid mode (`hybrid/trace.wesl`) for how long it has been in the picture: what
// is new gets more of them.
//
// A block remembers four numbers: its distance, 0 where there is nothing, which way it faces, as an octahedron
// from -1 to 1, and its age in frames. The age has a minus unless the block came out from behind something close
// to it, see `came_out`.

import bevy_pbr::deferred::types::unpack_24bit_normal;
import bevy_render::utils::octahedral_decode;

/// So many blocks of the last frame are searched at most.
const PLACES = 20;
/// Rays into the surroundings of a block see this far, in units: what the grid of baked light (8 units) is too
/// coarse for.
const NEAR_RANGE = 18.0;

fn octahedral_normal(p: vec2<f32>) -> vec3<f32> {
    var n = vec3(p, 1.0 - abs(p.x) - abs(p.y));
    let t = saturate(-n.z);
    n = vec3(n.xy + select(vec2(t), vec2(-t), n.xy >= vec2(0.0)), n.z);
    return normalize(n);
}

/// Which way a block faces: all of its pixels together that lie on one surface with the one it stands for, which
/// has this `depth`. A single pixel of the rug is a fibre that points anywhere. When a block went by a
/// different one of them every time, half of the rug never found itself again and stayed as grainy as on
/// its first frame.
fn block_normal(gbuffer: texture_2d<u32>, depth_picture: texture_depth_2d, block: vec2<u32>, depth: f32, internal: vec2<f32>) -> vec3<f32> {
    let a = block * 2u;
    let b = min(a + 1u, vec2<u32>(internal) - 1u);
    let depths = vec4(
        textureLoad(depth_picture, a, 0), textureLoad(depth_picture, vec2(b.x, a.y), 0),
        textureLoad(depth_picture, vec2(a.x, b.y), 0), textureLoad(depth_picture, b, 0),
    );
    let normals = vec4(
        textureLoad(gbuffer, a, 0).a, textureLoad(gbuffer, vec2(b.x, a.y), 0).a,
        textureLoad(gbuffer, vec2(a.x, b.y), 0).a, textureLoad(gbuffer, b, 0).a,
    );
    let same = step(abs(depths - depth), vec4(0.03 * depth));
    // Never quite nothing, not even if they all look at each other.
    return normalize(
        octahedral_decode(unpack_24bit_normal(normals.x)) * same.x + octahedral_decode(unpack_24bit_normal(normals.y)) * same.y
            + octahedral_decode(unpack_24bit_normal(normals.z)) * same.z + octahedral_decode(unpack_24bit_normal(normals.w)) * same.w
            + vec3(1e-4)
    );
}

/// Whether a block of the last frame showed the same surface: about as far away and facing about the same way.
fn same_surface(old: vec4<f32>, far: f32, normal: vec3<f32>) -> bool {
    return old.x > 0.0 && abs(old.x - far) <= 0.06 * far && dot(octahedral_normal(old.yz), normal) >= 0.75;
}

/// Whether a block that is new in the picture came out from behind something close to it, like the floor behind a
/// car: `cover` is how far away the thing was that the last frame showed in its place. Light and shade of such a
/// thing need many rays. What a ramp right before the camera had covered is far from the ramp, and what
/// comes in over the edge of the picture had no cover at all.
fn came_out(cover: f32, far: f32) -> bool {
    return cover > 0.0 && cover < 0.99 * far && far - cover < NEAR_RANGE;
}

/// Where to look, as steps from the upper left one of the four blocks next to a place: these four first. Along an
/// edge they may all have stood for the other side of it, and then those around them help out.
fn neighbour(i: i32) -> vec2<i32> {
    return select(vec2((i - 4) & 3, (i - 4) >> 2u) - 1, vec2(i & 1, i >> 1u), i < 4);
}

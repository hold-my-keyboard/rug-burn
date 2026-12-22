//! Writes Bevy's deferred G-buffer with our two extra bytes: material class, and what belongs to the
//! class (thickness, or the roughness of the clear coat). `docs/RENDERING.md` describes the layout.

import bevy_pbr::deferred::types::{pack_24bit_normal_and_flags, pack_unorm4x8_, DEFERRED_MESH_FLAGS_SHADOW_RECEIVER_BIT};
import bevy_pbr::render::rgb9e5::vec3_to_rgb9e5_;
import bevy_render::utils::octahedral_encode;

const CLASS_STANDARD: u32 = 0u;
const CLASS_COAT: u32 = 1u;
const CLASS_GLOW_THROUGH: u32 = 2u;
const CLASS_CLOTH: u32 = 3u;
const CLASS_GLASS: u32 = 4u;

/// Brightest emission the shared-exponent format holds.
const MAX_NITS: f32 = 65000.0;
/// Mirrors below this roughness only make fireflies.
const MIN_ROUGHNESS: f32 = 0.02;

/// Everything the lighting needs to know about a pixel.
struct Pixel {
    color: vec3<f32>,
    roughness: f32,
    metallic: f32,
    reflectance: f32,
    clearcoat: f32,
    kind: u32,
    /// Light that comes through from behind: scattered for glow-through and cloth, clear for glass.
    thickness: f32,
    /// Roughness of the clear coat. Only for coated surfaces.
    gloss: f32,
    /// Nits.
    emission: vec3<f32>,
    /// World space.
    normal: vec3<f32>,
}

fn pack(p: Pixel) -> vec4<u32> {
    let coat = u32(round(saturate(p.clearcoat) * 15.0));
    let last = f32((p.kind << 4u) | coat) / 255.0;
    let own = select(p.thickness, clamp(p.gloss, MIN_ROUGHNESS, 1.0), p.kind == CLASS_COAT);
    return vec4(
        pack_unorm4x8_(vec4(pow(saturate(p.color), vec3(1.0 / 2.2)), clamp(p.roughness, MIN_ROUGHNESS, 1.0))),
        vec3_to_rgb9e5_(min(max(p.emission, vec3(0.0)), vec3(MAX_NITS))),
        pack_unorm4x8_(vec4(p.reflectance, p.metallic, own, last)),
        pack_24bit_normal_and_flags(octahedral_encode(p.normal), DEFERRED_MESH_FLAGS_SHADOW_RECEIVER_BIT),
    );
}

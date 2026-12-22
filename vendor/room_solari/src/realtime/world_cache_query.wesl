// The world cache: light collected in small cells on all surfaces rays have hit, kept from frame to
// frame. A bounce ends by reading it instead of tracing on, which gives endless bounces for free.

import constants::WORLD_CACHE_SIZE;
import bevy_render::maths::orthonormalize;
import package::realtime::bindings::{constants, view, world_cache};
import package::scene::random::{random_1, random_2};

enable wgpu_ray_query;

/// Maximum amount of frames a cell can live for without being queried. Grooves and the edges of boards are
/// hit now and then only. With a shorter life their cells start again and again from nothing.
const WORLD_CACHE_CELL_LIFETIME: u32 = 24u;
/// Maximum amount of attempts to find a cache entry after a hash collision
const WORLD_CACHE_MAX_SEARCH_STEPS: u32 = 3u;

/// Marker value for an empty cell
const WORLD_CACHE_EMPTY_CELL: u32 = 0u;

/// What a cell knows, in lux on its surface.
struct CachedLight {
    /// False for a cell without any samples yet.
    known: bool,
    light: vec3<f32>,
    /// The part of `light` that was reflected at least once.
    indirect: vec3<f32>,
}

@if(!WORLD_CACHE_NON_ATOMIC_LIFE_BUFFER)
fn query_world_cache(world_position_in: vec3<f32>, world_normal: vec3<f32>, cell_lifetime: u32, rng: ptr<function, u32>) -> CachedLight {
    var world_position = world_position_in;
    var cell_size = get_cell_size(world_position, rng);

    // Jitter query point, which essentially blurs the cache a bit so it's not so grid-like
    // https://tomclabault.github.io/blog/2025/regir, jitter_world_position_tangent_plane
    let TBN = orthonormalize(world_normal);
    let offset = (random_2(rng) * 2.0 - 1.0) * cell_size * 0.5;
    world_position += offset.x * TBN[0] + offset.y * TBN[1];
    cell_size = get_cell_size(world_position, rng);

    let world_position_quantized = bitcast<vec3<u32>>(quantize_position(world_position, cell_size));
    let world_normal_quantized = bitcast<vec3<u32>>(quantize_normal(world_normal));
    // The size belongs to the identity of a cell. Without it, a place twice as far away with cells
    // twice as large is the same cell, and a sun patch shows up a second time.
    let size_bits = bitcast<u32>(cell_size);
    var key = compute_key(world_position_quantized, world_normal_quantized, size_bits);
    let checksum = compute_checksum(world_position_quantized, world_normal_quantized, size_bits);

    for (var i = 0u; i < WORLD_CACHE_MAX_SEARCH_STEPS; i++) {
        let cas = atomicCompareExchangeWeak(&world_cache.checksums[key], WORLD_CACHE_EMPTY_CELL, checksum);
        let existing_checksum = cas.old_value;

        // Cell already exists or is empty - reset lifetime
        if existing_checksum == checksum || existing_checksum == WORLD_CACHE_EMPTY_CELL {
            let life = atomicMax(&world_cache.life[key], cell_lifetime);
            // The first ray of a frame that hits a cell says where in the cell the next light sample
            // is taken: the hit itself, not the jittered point, which may lie inside the next wall.
            // So a cell averages the light over its area, and moving things take their cells along.
            if life < cell_lifetime {
                world_cache.geometry_data[key].world_position = world_position_in;
                world_cache.geometry_data[key].world_normal = world_normal;
            }
        }

        if existing_checksum == checksum {
            let light = world_cache.light[key];
            return CachedLight(light.a > 0.0, light.rgb, world_cache.indirect[key].rgb);
        } else if existing_checksum == WORLD_CACHE_EMPTY_CELL && cas.exchanged {
            return CachedLight(false, vec3(0.0), vec3(0.0));
        } else {
            // Collision - linear probe to next entry
            key = wrap_key(key + 1u);
        }
    }

    return CachedLight(false, vec3(0.0), vec3(0.0));
}

/// Cells grow with the distance to the camera. The change from one size to the next is dithered.
fn get_cell_size(world_position: vec3<f32>, rng: ptr<function, u32>) -> f32 {
    let camera_distance = distance(view.world_position, world_position) / constants.world_cache_position_lod_scale;
    let lod_f = log2(1.0 + camera_distance);
    let lod_fract = fract(lod_f);
    let lod = floor(lod_f) + select(0.0, 1.0, random_1(rng) < lod_fract * lod_fract * lod_fract);
    return constants.world_cache_position_base_cell_size * exp2(lod);
}

/// Diagonal of the cells around a point. Whatever is closer together than this may share one.
fn cell_diagonal(world_position: vec3<f32>) -> f32 {
    let camera_distance = distance(view.world_position, world_position) / constants.world_cache_position_lod_scale;
    return 1.732 * constants.world_cache_position_base_cell_size * (1.0 + camera_distance);
}

fn quantize_position(world_position: vec3<f32>, quantization_factor: f32) -> vec3<f32> {
    return floor(world_position / quantization_factor + 0.0001);
}

/// One of 26 directions. Walls and floors sit in the middle of theirs, so a slight tilt changes nothing.
fn quantize_normal(world_normal: vec3<f32>) -> vec3<f32> {
    return round(world_normal);
}

fn compute_key(world_position: vec3<u32>, world_normal: vec3<u32>, size_bits: u32) -> u32 {
    var key = pcg_hash(world_position.x + pcg_hash(size_bits));
    key = pcg_hash(key + world_position.y);
    key = pcg_hash(key + world_position.z);
    key = pcg_hash(key + world_normal.x);
    key = pcg_hash(key + world_normal.y);
    key = pcg_hash(key + world_normal.z);
    return wrap_key(key);
}

fn compute_checksum(world_position: vec3<u32>, world_normal: vec3<u32>, size_bits: u32) -> u32 {
    var key = iqint_hash(world_position.x + iqint_hash(size_bits));
    key = iqint_hash(key + world_position.y);
    key = iqint_hash(key + world_position.z);
    key = iqint_hash(key + world_normal.x);
    key = iqint_hash(key + world_normal.y);
    key = iqint_hash(key + world_normal.z);
    return max(key, 1u); // 0u is reserved for WORLD_CACHE_EMPTY_CELL
}

fn pcg_hash(input: u32) -> u32 {
    let state = input * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn iqint_hash(input: u32) -> u32 {
    let n = (input << 13u) ^ input;
    return n * (n * n * 15731u + 789221u) + 1376312589u;
}

fn wrap_key(key: u32) -> u32 {
    return key & (u32(WORLD_CACHE_SIZE) - 1u);
}

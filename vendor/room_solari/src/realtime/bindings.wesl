import bevy_render::view::View;

@group(1) @binding(0) var view_output: texture_storage_2d<rgba16float, read_write>;
@group(1) @binding(1) var gbuffer: texture_2d<u32>;
@group(1) @binding(2) var depth_buffer: texture_depth_2d;
@group(1) @binding(3) var<uniform> view: View;
@group(1) @binding(4) var<uniform> constants: SolariLightingSettings;
@group(1) @binding(5) var<storage, read_write> world_cache: WorldCache;
@group(1) @binding(6) var<storage, read_write> light_grid: array<LightCell>;
@group(1) @binding(7) var diffuse_output: texture_storage_2d<rgba16float, write>;
@group(1) @binding(8) var specular_output: texture_storage_2d<rgba16float, write>;
@group(1) @binding(9) var blue_noise_texture: texture_2d_array<f32>;

/// User-configurable settings from the `SolariLighting` component, plus per-frame
/// state. Field order and types must match `SolariLightingUniforms` in `prepare.rs`.
struct SolariLightingSettings {
    light_samples: u32,
    max_bounces: u32,
    frame: u32,
    reset: u32,
    world_cache_max_temporal_samples: f32,
    world_cache_light_samples: u32,
    world_cache_max_gi_ray_distance: f32,
    world_cache_cell_updates_soft_target: u32,
    world_cache_position_base_cell_size: f32,
    world_cache_position_lod_scale: f32,
    split_output: u32,
    /// Angle between two neighbouring pixels, in radians.
    pixel_angle: f32,
    /// Rays per pixel that look for bounced light, next to those of mirrors.
    bounce_samples: u32,
}

/// Lights of one cell that are looked at every time.
const STRONG_LIGHTS = 8u;
/// Samples of the other lights of the cell.
const WEAK_LIGHTS = 16u;
const NO_LIGHT = 0xFFFFFFFFu;

/// The lights that matter in one cell of the light grid. Keep in sync with `prepare.rs`.
struct LightCell {
    strong: array<u32, STRONG_LIGHTS>,
    /// Drawn at random from all others that reach the cell, anew every frame. Each pixel looks at a
    /// few of them.
    weak: array<u32, WEAK_LIGHTS>,
    /// How many lights each of them stands for.
    weak_weight: array<f32, WEAK_LIGHTS>,
}

struct WorldCacheGeometryData {
    world_position: vec3<f32>,
    padding_a: u32,
    world_normal: vec3<f32>,
    padding_b: u32,
}

/// Keep in sync with the packed world-cache layout constants in `prepare.rs`.
struct WorldCache {
    checksums: array<atomic<u32>, constants::WORLD_CACHE_SIZE>,
    @if(WORLD_CACHE_NON_ATOMIC_LIFE_BUFFER)
    life: array<u32, constants::WORLD_CACHE_SIZE>,
    @if(!WORLD_CACHE_NON_ATOMIC_LIFE_BUFFER)
    life: array<atomic<u32>, constants::WORLD_CACHE_SIZE>,
    /// Lux from all sides, and the number of samples in it.
    light: array<vec4<f32>, constants::WORLD_CACHE_SIZE>,
    /// The part of it that was reflected at least once, and how fast the light changes.
    indirect: array<vec4<f32>, constants::WORLD_CACHE_SIZE>,
    geometry_data: array<WorldCacheGeometryData, constants::WORLD_CACHE_SIZE>,
    a: array<u32, constants::WORLD_CACHE_SIZE>,
    active_cell_indices: array<u32, constants::WORLD_CACHE_SIZE>,
    b: array<u32, 1024u>,
    active_cells_count: u32,
}

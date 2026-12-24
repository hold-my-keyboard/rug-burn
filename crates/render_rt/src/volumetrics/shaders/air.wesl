// Light in the air: the numbers of the frame and small helpers.

const MAX_VOLUMES: u32 = 8u;
const MAX_LAMPS: u32 = 24u;

struct AirVolume {
    /// Rows of the matrix from the world to the box, which is -1 to 1.
    row_x: vec4<f32>,
    row_y: vec4<f32>,
    row_z: vec4<f32>,
    /// Extra density, width of the fade at the sides in box units.
    density: vec4<f32>,
}

struct AirLamp {
    position: vec3<f32>,
    range: f32,
    candela: vec3<f32>,
    radius: f32,
    direction: vec3<f32>,
    /// Cosine of the outer angle of the cone, -1 for a point light.
    cos_outer: f32,
    /// Scale and offset of the soft edge of the cone.
    edge: vec2<f32>,
    padding: vec2<f32>,
}

struct Air {
    /// World to the light space of the window: (u, v) where the sun ray crosses it, -1 to 1, and
    /// the way the light travelled from there.
    light_from_world: mat4x4<f32>,
    previous_clip_from_world: mat4x4<f32>,
    portal_origin: vec4<f32>,
    portal_right: vec4<f32>,
    portal_up: vec4<f32>,
    /// Where the light travels to.
    sun_direction: vec4<f32>,
    /// Lux times scattering per unit of length.
    sun_scatter: vec4<f32>,
    /// How far (u, v) moves for a ray to the rim of the sun, per unit of way, in two directions.
    penumbra: vec4<f32>,
    /// Size of the small picture and of the internal picture.
    sizes: vec4<f32>,
    /// Border between light in front of the action and behind it, farthest distance, share of a
    /// new frame, scattering per unit of length.
    range: vec4<f32>,
    /// Offset of the dust pattern, one over its world size.
    drift: vec4<f32>,
    dust_colour: vec4<f32>,
    /// Boxes, lamps, frame number, texels of the sun map.
    counts: vec4<u32>,
    volumes: array<AirVolume, 8>,
    lamps: array<AirLamp, 24>,
}

const PI: f32 = 3.14159265;

/// Two well spread random numbers for a pixel that change from frame to frame.
fn pixel_noise(pixel: vec2<f32>, frame: u32) -> vec2<f32> {
    let still = fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
    let other = fract(52.9829189 * fract(dot(pixel + 47.0, vec2<f32>(0.00583715, 0.06711056))));
    let turn = f32(frame % 1024u);
    return fract(vec2<f32>(still, other) + turn * vec2<f32>(0.61803399, 0.75487767));
}

/// How dust sends light on: mostly forward, a good part everywhere. `c` is the cosine between the
/// way of the light and the way to the eye. Relative to scattering the same everywhere.
fn phase(c: f32) -> f32 {
    const G: f32 = 0.60;
    let forward = (1.0 - G * G) / (1.0 + G * G - 2.0 * G * c);
    return mix(1.0, forward / sqrt(1.0 + G * G - 2.0 * G * c), 0.30);
}

/// Shafts across the window (cycles of the pattern) and how much they change along their way.
const SHAFTS: vec3<f32> = vec3<f32>(0.62, 0.62, 0.0011);

/// The light does not come through the window evenly: leaves outside, dirt on the glass and bent
/// slats make shafts of their own. `light` is a point in the light space of the window.
fn shafts(pattern: texture_3d<f32>, repeat: sampler, light: vec3<f32>, drift: f32) -> f32 {
    let at = light * SHAFTS + vec3<f32>(0.0, 0.0, 0.5 * drift);
    let wide = textureSampleLevel(pattern, repeat, at, 0.0).r;
    let narrow = textureSampleLevel(pattern, repeat, at * 1.9 + 0.47, 0.0).r;
    // 1 on average, darker between the shafts.
    return 0.45 + 1.75 * wide * wide * mix(0.7, 1.3, narrow);
}

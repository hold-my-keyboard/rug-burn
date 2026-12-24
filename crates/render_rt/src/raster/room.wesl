// The baked light of the room, and what the raster and hybrid passes know about the frame.
// The bindings are the same for every pass that imports this: group 2.

import bevy_render::maths::PI;

const MAX_PROBES = 8u;
const MAX_WINDOWS = 4u;
/// How far a point of the grid looks along the axes, in cells. Same as in `bake/volume.rs`.
const REACH_CELLS = 2.5;
/// How much a reflection picture is doubted, per distance between its camera and what it shows.
const PICTURE_DOUBT = 0.35;

/// An opening the sun can come through.
struct Window {
    center: vec3<f32>,
    /// Points into the room.
    inward: vec3<f32>,
    /// Along the edges, one over the half length long.
    across: vec3<f32>,
    up: vec3<f32>,
}

struct Room {
    /// Corner of the grid of ambient light.
    min: vec3<f32>,
    /// 1 when the baked light is there.
    ready: f32,
    /// Size of one cell.
    cell: vec3<f32>,
    probe_count: u32,
    size: vec3<f32>,
    /// 1 when the previous picture can be used.
    history: f32,
    /// Internal resolution of this frame and the last one.
    internal: vec2<f32>,
    previous_internal: vec2<f32>,
    frame: u32,
    reflections_on_screen: u32,
    /// Strength of small shadows traced on the screen.
    contact_shadows: f32,
    ambient: f32,
    places: array<vec4<f32>, MAX_PROBES>,
    windows: array<Window, MAX_WINDOWS>,
    window_count: u32,
    /// Hybrid mode: how many pixels of every block of four send out rays. 0: one, and the blocks take
    /// turns with those rays that cost the most.
    rays: u32,
}

@group(2) @binding(0) var<uniform> room: Room;
@group(2) @binding(1) var room_light: texture_3d<f32>;
@group(2) @binding(2) var room_reach: texture_3d<u32>;
@group(2) @binding(3) var room_probes: texture_cube_array<f32>;
@group(2) @binding(4) var smooth_sampler: sampler;

/// Whether a ray leaves the room through a window. In a room without windows light comes from
/// everywhere; in others not even a gap between two walls lets the sun in.
fn through_window(position: vec3<f32>, direction: vec3<f32>) -> bool {
    if room.window_count == 0u { return true; }
    for (var i = 0u; i < room.window_count; i++) {
        let window = &room.windows[i];
        let outward = -dot(direction, (*window).inward);
        if outward < 1e-5 { continue; }
        let far = dot(position - (*window).center, (*window).inward) / outward;
        let at = position + direction * far - (*window).center;
        if far >= 0.0 && abs(dot(at, (*window).across)) <= 1.0 && abs(dot(at, (*window).up)) <= 1.0 { return true; }
    }
    return false;
}

/// The six numbers of an ambient cube that a direction needs: one per axis, for the side it faces.
fn ambient_cube(cell: vec3<i32>, normal: vec3<f32>) -> vec3<f32> {
    let size = vec3<i32>(room.size);
    let negative = vec3<i32>(normal < vec3(0.0));
    let x = textureLoad(room_light, cell + vec3(0, negative.x * size.y, 0), 0).rgb;
    let y = textureLoad(room_light, cell + vec3(0, negative.y * size.y, size.z), 0).rgb;
    let z = textureLoad(room_light, cell + vec3(0, negative.z * size.y, 2 * size.z), 0).rgb;
    let share = normal * normal;
    return x * share.x + y * share.y + z * share.z;
}

/// Ambient light on a surface, divided by pi, in nits. Points of the grid that cannot see the
/// surface do not count, so light does not come through walls, shelves and the bed.
fn room_ambient(position: vec3<f32>, normal: vec3<f32>, flat_normal: vec3<f32>) -> vec3<f32> {
    // A little in front of the surface.
    let origin = position + flat_normal * 0.3 * room.cell;
    let at = (origin - room.min) / room.cell - 0.5;
    let base = floor(at);
    let part = at - base;
    let last = room.size - 1.0;
    let cell_size = max(room.cell.x, max(room.cell.y, room.cell.z));
    var sum = vec3(0.0);
    var total = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let corner = vec3<f32>(f32(i & 1u), f32((i >> 1u) & 1u), f32((i >> 2u) & 1u));
        let blend = mix(1.0 - part, part, corner);
        var weight = max(blend.x * blend.y * blend.z, 0.0005);
        let cell = vec3<i32>(clamp(base + corner, vec3(0.0), last));
        let packed = textureLoad(room_reach, cell, 0).rg;

        // How far this point sees towards the surface, from the three axes that point there.
        let to_surface = origin - (room.min + (vec3<f32>(cell) + 0.5) * room.cell);
        let far = length(to_surface);
        let direction = to_surface / max(far, 0.001);
        let a = unpack4x8unorm(packed.x);
        let b = unpack4x8unorm(packed.y);
        let free = vec3(
            select(a.x, a.y, direction.x < 0.0),
            select(a.z, a.w, direction.y < 0.0),
            select(b.x, b.y, direction.z < 0.0),
        ) * REACH_CELLS * cell_size;
        // Distance to the walls along the axes, turned into a distance along the direction.
        let slabs = free / max(abs(direction), vec3(0.05));
        let sees = min(slabs.x, min(slabs.y, slabs.z));
        weight *= mix(0.002, 1.0, saturate((sees - far) / (0.35 * cell_size) + 1.0));
        // Inside of something: only borrowed light in there.
        weight *= select(1.0, 0.0005, (packed.y & 0x00ff0000u) != 0u);
        // Points behind the surface know little about its front.
        let facing = 0.5 + 0.5 * dot(-direction, flat_normal);
        weight *= facing * facing + 0.05;

        sum += ambient_cube(cell, normal) * weight;
        total += weight;
    }
    return sum / max(total, 1e-6);
}

/// The same light, blended by the texture unit: cheap, for things that need no care about walls.
fn room_ambient_rough(position: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let atlas = room.size * vec3(1.0, 2.0, 3.0);
    let at = clamp((position - room.min) / room.cell, vec3(0.5), room.size - 0.5);
    let negative = vec3<f32>(normal < vec3(0.0)) * room.size.y;
    let x = textureSampleLevel(room_light, smooth_sampler, (at + vec3(0.0, negative.x, 0.0)) / atlas, 0.0).rgb;
    let y = textureSampleLevel(room_light, smooth_sampler, (at + vec3(0.0, negative.y, room.size.z)) / atlas, 0.0).rgb;
    let z = textureSampleLevel(room_light, smooth_sampler, (at + vec3(0.0, negative.z, 2.0 * room.size.z)) / atlas, 0.0).rgb;
    let share = normal * normal;
    return x * share.x + y * share.y + z * share.z;
}

fn brightness(color: vec3<f32>) -> f32 {
    return dot(color, vec3(0.2126, 0.7152, 0.0722));
}

/// What a surface at `position` sees in the direction `ray`, blurred by its roughness, in nits.
/// The two nearest pictures of the room, seen through the box of the room, with their brightness
/// corrected to the light at this place: under the bed even chrome is dark.
fn room_reflection(position: vec3<f32>, flat_normal: vec3<f32>, ray: vec3<f32>, perceptual_roughness: f32) -> vec3<f32> {
    if room.probe_count == 0u {
        return vec3(room.ambient);
    }
    var near = 0u;
    var second = 0u;
    var near_gap = 1e12;
    var second_gap = 1e12;
    for (var i = 0u; i < room.probe_count; i++) {
        let to_place = (room.places[i].xyz - position) * vec3(1.0, 1.8, 1.0);
        let gap = dot(to_place, to_place);
        if gap < near_gap {
            second = near;
            second_gap = near_gap;
            near = i;
            near_gap = gap;
        } else if gap < second_gap {
            second = i;
            second_gap = gap;
        }
    }
    // Where the ray leaves the room.
    let far_corner = room.min + room.cell * room.size;
    let safe_ray = select(ray, vec3(1e-4), abs(ray) < vec3(1e-4));
    let exits = (select(room.min, far_corner, safe_ray > vec3(0.0)) - position) / safe_ray;
    let leaves = position + ray * max(min(exits.x, min(exits.y, exits.z)), 1.0);

    let level = perceptual_roughness * f32(textureNumLevels(room_probes) - 1u);
    var light = one_probe(near, leaves, level);
    // The second one fades in where both are equally far.
    let share = 0.5 * smoothstep(0.35, 1.0, near_gap / max(second_gap, 0.001));
    if share > 0.01 && room.probe_count > 1u {
        light = mix(light, one_probe(second, leaves, level), share);
    }
    let rough = room_ambient_rough(position + flat_normal * 0.6 * room.cell, ray);
    let picture = light.rgb * clamp(brightness(rough) / max(light.a, 0.001), 0.0, 1.6);
    // A picture taken far away does not show the floor right under a bumper: the closer the thing
    // that is mirrored, and the rougher the mirror, the more the light around this place counts.
    let way = distance(leaves, position);
    let detour = distance(leaves, room.places[near].xyz) * (PICTURE_DOUBT + perceptual_roughness * perceptual_roughness);
    return mix(rough, picture, way / (way + detour));
}

/// Light from one picture and how bright the room is around it in that direction.
fn one_probe(index: u32, leaves: vec3<f32>, level: f32) -> vec4<f32> {
    let from_probe = normalize(leaves - room.places[index].xyz);
    let light = textureSampleLevel(room_probes, smooth_sampler, from_probe * vec3(1.0, 1.0, -1.0), index, level).rgb;
    let around = brightness(room_ambient_rough(room.places[index].xyz, from_probe));
    return vec4(light, around);
}

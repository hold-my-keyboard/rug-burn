import bevy_pbr::render::pbr_functions::calculate_tbn_mikktspace;
import bevy_render::maths::affine3_to_square;
import package::realtime::surface::{CLASS_COATED, CLASS_GLASS, CLASS_GLOW_THROUGH, CLASS_STANDARD, Surface};

enable wgpu_ray_query;
enable wgpu_binding_array;

struct InstanceGeometryIds {
    vertex_buffer_id: u32,
    vertex_buffer_offset: u32,
    index_buffer_id: u32,
    index_buffer_offset: u32,
    triangle_count: u32,
}

struct VertexBuffer { vertices: array<PackedVertex> }

struct IndexBuffer { indices: array<u32> }

struct PackedVertex {
    a: vec4<f32>,
    b: vec4<f32>,
    tangent: vec4<f32>,
}

struct Vertex {
    position: vec3<f32>,
    normal: vec3<f32>,
    uv: vec2<f32>,
    tangent: vec4<f32>,
}

fn unpack_vertex(packed: PackedVertex) -> Vertex {
    var vertex: Vertex;
    vertex.position = packed.a.xyz;
    vertex.normal = vec3(packed.a.w, packed.b.xy);
    vertex.uv = packed.b.zw;
    vertex.tangent = packed.tangent;
    return vertex;
}

/// Field order must match `GpuMaterial` in `binder/assets.rs`.
struct Material {
    normal_map_texture_id: u32,
    base_color_texture_id: u32,
    emissive_texture_id: u32,
    metallic_roughness_texture_id: u32,

    base_color: vec3<f32>,
    perceptual_roughness: f32,
    emissive: vec3<f32>,
    metallic: f32,
    /// The two columns of the texture coordinate transform, and its offset.
    uv_x: vec2<f32>,
    uv_y: vec2<f32>,
    uv_offset: vec2<f32>,
    reflectance: f32,
    clearcoat: f32,
    /// Share of the light from behind that comes out in front.
    thickness: f32,
    coat_roughness: f32,
    /// Glass: share of the light that goes straight through.
    transmission: f32,
    padding: f32,
}

const TEXTURE_MAP_NONE = 0xFFFFFFFFu;

/// A light far away, seen under a small angle: the sun.
struct Sun {
    /// Points from the scene to the sun.
    direction: vec3<f32>,
    /// Half the angle the disc covers, in radians.
    angular_radius: f32,
    /// Lux on a surface that faces the sun.
    illuminance: vec3<f32>,
    padding: f32,
}

/// A window: the sky and the sun reach a closed room only through these rectangles.
struct Portal {
    center: vec3<f32>,
    /// One over the squared length of `half_u`.
    inverse_u: f32,
    half_u: vec3<f32>,
    inverse_v: f32,
    half_v: vec3<f32>,
    area: f32,
    /// Points into the room.
    normal: vec3<f32>,
    padding: f32,
    /// What the sky outside looks like, in nits: overhead, at the horizon, and the ground.
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    ground: vec4<f32>,
}

const LIGHT_LAMP = 0u;
const LIGHT_MESH = 1u;
const LIGHT_PORTAL = 2u;

/// Anything that is worth aiming a shadow ray at. Field order must match `GpuLight` in `lights.rs`.
struct Light {
    /// Middle of the light.
    position: vec3<f32>,
    /// Lamps: radius of the bulb. Everything else: radius of a sphere around it.
    radius: f32,
    /// Light that arrives at distance 1 and a surface facing it. Lamps: candela. Glowing meshes and
    /// portals: nits times the area they show on average.
    intensity: vec3<f32>,
    kind: u32,
    /// Axis of a spot light.
    direction: vec3<f32>,
    inverse_range_squared: f32,
    spot_scale: f32,
    spot_offset: f32,
    /// Meshes: instance slot. Portals: index into `lights.portals`. Lamps: radius of the glowing lens
    /// or bulb that rays can see (bits of a float), 0 if there is none.
    slot: u32,
    /// Meshes: number of triangles.
    triangle_count: u32,
}

const MAX_SUNS = 2u;
const MAX_PORTALS = 8u;

/// Field order must match `GpuLightHeader` in `lights.rs`.
struct Lights {
    sun_count: u32,
    portal_count: u32,
    /// Entries of `list`.
    light_count: u32,
    padding: u32,
    suns: array<Sun, MAX_SUNS>,
    portals: array<Portal, MAX_PORTALS>,
    list: array<Light>,
}

struct EnvironmentMapLight {
    light_from_world: mat3x3<f32>,
    intensity: f32,
}

@group(0) @binding(0) var<storage> vertex_buffers: binding_array<VertexBuffer>;
@group(0) @binding(1) var<storage> index_buffers: binding_array<IndexBuffer>;
@group(0) @binding(2) var textures: binding_array<texture_2d<f32>>;
@group(0) @binding(3) var samplers: binding_array<sampler>;
@group(0) @binding(4) var<storage> materials: array<Material>;
@group(0) @binding(5) var tlas: acceleration_structure;
@group(0) @binding(6) var<storage> transforms: array<mat3x4<f32>>;
@group(0) @binding(7) var<storage> geometry_ids: array<InstanceGeometryIds>;
@group(0) @binding(8) var<storage> material_ids: array<u32>;
/// The low byte is the ray mask, then come the `INSTANCE_` flags. The upper half is the radius of an
/// instance that is a light, see `light_radius`.
@group(0) @binding(9) var<storage> instance_flags: array<u32>;
@group(0) @binding(10) var<storage> lights: Lights;
@group(0) @binding(11) var environment_map: texture_cube<f32>;
@group(0) @binding(12) var environment_map_sampler: sampler;
@group(0) @binding(13) var<storage> environment_map_light: EnvironmentMapLight;

/// The instance is an entry of `lights.list`: rough surfaces get its light from shadow rays.
const INSTANCE_LISTED_LIGHT = 0x100u;
/// The instance is the glowing part of a lamp that lights the scene itself.
const INSTANCE_LAMP_LENS = 0x200u;

/// Radius of a light that a ray hit, from its flags.
fn light_radius(flags: u32) -> f32 {
    return f32(flags >> 16u) / 128.0;
}

const RAY_T_MAX = 100000.0f;

/// Ray masks: what stops light on its way from a lamp, and what can be seen.
const RAY_MASK_SHADOW = 1u;
const RAY_MASK_VISIBLE = 2u;
/// Everything there is to see, panes of glass included. Only for sharp reflections: other rays pass
/// through glass, or it would be dark behind it.
const RAY_MASK_WITH_GLASS = 6u;

/// What a ray sees. Invisible to it: hidden entities and glass.
fn trace_ray(ray_origin: vec3<f32>, ray_direction: vec3<f32>, ray_t_min: f32, ray_t_max: f32, ray_flag: u32) -> RayIntersection {
    let ray = RayDesc(ray_flag, RAY_MASK_VISIBLE, ray_t_min, ray_t_max, ray_origin, ray_direction);
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, ray);
    rayQueryProceed(&rq);
    return rayQueryGetCommittedIntersection(&rq);
}

/// The first thing in the way of a ray that belongs to `mask`, one of the `RAY_MASK_` constants.
fn trace_masked_ray(ray_origin: vec3<f32>, ray_direction: vec3<f32>, mask: u32) -> RayIntersection {
    let ray = RayDesc(RAY_FLAG_NONE, mask, 0.0, RAY_T_MAX, ray_origin, ray_direction);
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, ray);
    rayQueryProceed(&rq);
    return rayQueryGetCommittedIntersection(&rq);
}

/// 1 if light can travel this far along the ray, 0 if something is in the way.
fn trace_shadow_ray(ray_origin: vec3<f32>, ray_direction: vec3<f32>, ray_t_max: f32) -> f32 {
    if ray_t_max <= 0.0 { return 1.0; }
    let ray = RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, RAY_MASK_SHADOW, 0.0, ray_t_max, ray_origin, ray_direction);
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, ray);
    rayQueryProceed(&rq);
    return f32(rayQueryGetCommittedIntersection(&rq).kind == RAY_QUERY_INTERSECTION_NONE);
}

/// How far a ray starts above the surface it leaves. Parts are down to 0.03 units thin, and
/// positions get less exact with the distance to the camera.
fn ray_offset(camera_distance: f32) -> f32 {
    return 0.002 + 0.0001 * camera_distance;
}

/// `footprint` is the size of the area to average over, in texture coordinates.
fn sample_texture(id: u32, uv: vec2<f32>, footprint: f32) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(textures[id]));
    let level = log2(max(footprint * max(size.x, size.y), 1.0));
    return textureSampleLevel(textures[id], samplers[id], uv, level);
}

/// Where a ray ended.
struct RayHit {
    world_position: vec3<f32>,
    /// Normal of the triangle itself, on the side the ray came from.
    geometric_normal: vec3<f32>,
    /// Whether the ray came from the outside. Glowing surfaces shine only there.
    front: bool,
    /// Distance from the start of the ray.
    distance: f32,
    /// The entry of `instance_flags`.
    flags: u32,
    surface: Surface,
}

/// `cone_width` is the diameter of the area the ray stands for where it hits. It picks the texture
/// detail, so distant reflections neither flicker nor cost cache misses.
fn resolve_ray_hit(ray_hit: RayIntersection, ray_direction: vec3<f32>, cone_width: f32) -> RayHit {
    let barycentrics = vec3(1.0 - ray_hit.barycentrics.x - ray_hit.barycentrics.y, ray_hit.barycentrics);
    let slot = ray_hit.instance_custom_data;
    let material = materials[material_ids[slot]];
    let transform = affine3_to_square(transforms[slot]);
    let vertices = load_vertices(geometry_ids[slot], ray_hit.primitive_index);
    let world_vertices = transform_positions(transform, vertices);

    let edge_a = world_vertices[1] - world_vertices[0];
    let edge_b = world_vertices[2] - world_vertices[0];
    let area_normal = cross(edge_a, edge_b);
    var world_normal = world_shading_normal(transform, vertices, barycentrics);
    var geometric_normal = area_normal / max(length(area_normal), 1e-12);
    // Triangle order can be either way around in mirrored parts, the vertex normals decide.
    if dot(geometric_normal, world_normal) < 0.0 { geometric_normal = -geometric_normal; }
    let front = dot(geometric_normal, ray_direction) < 0.0;

    let vertex_uv = mat3x2(vertices[0].uv, vertices[1].uv, vertices[2].uv);
    let plain_uv = vertex_uv * barycentrics;
    let uv_transform = mat2x2(material.uv_x, material.uv_y);
    let uv = uv_transform * plain_uv + material.uv_offset;
    // How much texture one unit of surface shows.
    let uv_a = uv_transform * (vertices[1].uv - vertices[0].uv);
    let uv_b = uv_transform * (vertices[2].uv - vertices[0].uv);
    let uv_area = abs(uv_a.x * uv_b.y - uv_a.y * uv_b.x);
    let uv_per_unit = sqrt(uv_area / max(length(area_normal), 1e-12));
    let slant = max(abs(dot(geometric_normal, ray_direction)), 0.2);
    let footprint = cone_width * uv_per_unit / slant;

    if material.normal_map_texture_id != TEXTURE_MAP_NONE {
        let tangent = mat3x3(vertices[0].tangent.xyz, vertices[1].tangent.xyz, vertices[2].tangent.xyz) * barycentrics;
        let world_tangent = (transform * vec4(tangent, 0.0)).xyz;
        if dot(world_tangent, world_tangent) > 1e-12 {
            let mirrored = select(1.0, -1.0, determinant(mat3x3(transform[0].xyz, transform[1].xyz, transform[2].xyz)) < 0.0);
            let TBN = calculate_tbn_mikktspace(world_normal, vec4(normalize(world_tangent), vertices[0].tangent.w * mirrored));
            var local = sample_texture(material.normal_map_texture_id, uv, footprint).rgb * 2.0 - 1.0;
            // Two-channel normal maps leave z out.
            local.z = sqrt(max(1.0 - dot(local.xy, local.xy), 0.0));
            world_normal = normalize(local.x * TBN[0] + local.y * TBN[1] + local.z * TBN[2]);
        }
    }
    if !front {
        geometric_normal = -geometric_normal;
        world_normal = -world_normal;
    }
    // A bumped normal must not point away from where the ray came from.
    let facing = dot(world_normal, -ray_direction);
    if facing < 0.05 {
        world_normal = normalize(world_normal - ray_direction * (0.05 - facing));
    }

    var hit: RayHit;
    hit.world_position = mat3x3(world_vertices[0], world_vertices[1], world_vertices[2]) * barycentrics;
    hit.geometric_normal = geometric_normal;
    hit.front = front;
    hit.distance = ray_hit.t;
    hit.flags = instance_flags[slot];
    hit.surface = resolve_material(material, uv, footprint, world_normal);
    return hit;
}

fn resolve_material(material: Material, uv: vec2<f32>, footprint: f32, world_normal: vec3<f32>) -> Surface {
    var surface: Surface;
    surface.normal = world_normal;
    surface.base_color = material.base_color;
    if material.base_color_texture_id != TEXTURE_MAP_NONE {
        // The alpha of our own textures says how much of the tint a spot takes: dust, print and bare wood
        // keep the colour they have. As in the G-buffer. Every other texture is opaque.
        let texel = sample_texture(material.base_color_texture_id, uv, footprint);
        surface.base_color = texel.rgb * mix(vec3(1.0), material.base_color, texel.a);
    }
    surface.emissive = material.emissive;
    if material.emissive_texture_id != TEXTURE_MAP_NONE {
        surface.emissive *= sample_texture(material.emissive_texture_id, uv, footprint).rgb;
    }
    surface.perceptual_roughness = material.perceptual_roughness;
    surface.metallic = material.metallic;
    if material.metallic_roughness_texture_id != TEXTURE_MAP_NONE {
        let metallic_roughness = sample_texture(material.metallic_roughness_texture_id, uv, footprint);
        surface.perceptual_roughness *= metallic_roughness.g;
        surface.metallic *= metallic_roughness.b;
    }
    surface.reflectance = material.reflectance;
    surface.clearcoat = material.clearcoat;
    surface.coat_roughness = material.coat_roughness;
    surface.thickness = material.thickness;
    surface.transmission = material.transmission;
    surface.kind = CLASS_STANDARD;
    if material.thickness > 0.0 { surface.kind = CLASS_GLOW_THROUGH; }
    if material.transmission > 0.0 { surface.kind = CLASS_GLASS; }
    if material.clearcoat > 0.0 {
        surface.kind = CLASS_COATED;
        surface.thickness = 0.0;
    }
    return surface;
}

fn load_vertices(ids: InstanceGeometryIds, triangle_id: u32) -> array<Vertex, 3> {
    let index_buffer = &index_buffers[ids.index_buffer_id].indices;
    let vertex_buffer = &vertex_buffers[ids.vertex_buffer_id].vertices;

    let indices_i = (triangle_id * 3u) + vec3(0u, 1u, 2u) + ids.index_buffer_offset;
    let indices = vec3((*index_buffer)[indices_i.x], (*index_buffer)[indices_i.y], (*index_buffer)[indices_i.z]) + ids.vertex_buffer_offset;

    return array<Vertex, 3>(
        unpack_vertex((*vertex_buffer)[indices.x]),
        unpack_vertex((*vertex_buffer)[indices.y]),
        unpack_vertex((*vertex_buffer)[indices.z])
    );
}

fn transform_positions(transform: mat4x4<f32>, vertices: array<Vertex, 3>) -> array<vec3<f32>, 3> {
    return array<vec3<f32>, 3>(
        (transform * vec4(vertices[0].position, 1.0)).xyz,
        (transform * vec4(vertices[1].position, 1.0)).xyz,
        (transform * vec4(vertices[2].position, 1.0)).xyz
    );
}

/// The vertex normals blended and turned into the world, right for stretched and mirrored parts too.
fn world_shading_normal(transform: mat4x4<f32>, vertices: array<Vertex, 3>, barycentrics: vec3<f32>) -> vec3<f32> {
    let m = mat3x3(transform[0].xyz, transform[1].xyz, transform[2].xyz);
    let cofactor = mat3x3(cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1]));
    let mirrored = select(1.0, -1.0, dot(m[0], cofactor[0]) < 0.0);
    let local_normal = mat3x3(vertices[0].normal, vertices[1].normal, vertices[2].normal) * barycentrics;
    return normalize(mirrored * (cofactor * local_normal));
}

/// A point on a glowing mesh.
struct GlowingPoint {
    world_position: vec3<f32>,
    world_normal: vec3<f32>,
    emissive: vec3<f32>,
    /// Area of the triangle it lies in.
    triangle_area: f32,
}

fn resolve_glowing_point(slot: u32, triangle_id: u32, barycentrics: vec3<f32>) -> GlowingPoint {
    let material = materials[material_ids[slot]];
    let transform = affine3_to_square(transforms[slot]);
    let vertices = load_vertices(geometry_ids[slot], triangle_id);
    let world_vertices = transform_positions(transform, vertices);
    let area_normal = cross(world_vertices[1] - world_vertices[0], world_vertices[2] - world_vertices[0]);
    let double_area = length(area_normal);

    var emissive = material.emissive;
    if material.emissive_texture_id != TEXTURE_MAP_NONE {
        let uv = mat3x2(vertices[0].uv, vertices[1].uv, vertices[2].uv) * barycentrics;
        emissive *= sample_texture(material.emissive_texture_id, mat2x2(material.uv_x, material.uv_y) * uv + material.uv_offset, 0.0).rgb;
    }
    return GlowingPoint(
        mat3x3(world_vertices[0], world_vertices[1], world_vertices[2]) * barycentrics,
        world_shading_normal(transform, vertices, barycentrics),
        emissive,
        double_area * 0.5,
    );
}

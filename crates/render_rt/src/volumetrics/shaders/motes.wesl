// Dust motes: tiny flakes that hang in the air and flash when a beam catches them. There is no
// list of motes. Each one has its place in a cube that repeats through the room and follows the
// camera, so they stay where they are while the camera moves.
//
// They are drawn into a layer of their own at half the output resolution, which the lens adds at
// the very end: a mote brings its own blur, which has nothing to do with the thing behind it.
import bevy_render::view::View;
import package::lens::shaders::base::Lens;
import package::volumetrics::shaders::air::{Air, PI, phase, shafts};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> air: Air;
@group(0) @binding(2) var<uniform> lens: Lens;
@group(0) @binding(3) var sun_map: texture_2d<f32>;
@group(0) @binding(4) var pattern: texture_3d<f32>;
@group(0) @binding(5) var repeat: sampler;
@group(0) @binding(6) var depth_tex: texture_depth_2d;

/// Edge of the cube the motes repeat in, world units.
const CUBE: f32 = 84.0;
/// Radius of a mote, smallest and largest, world units.
const SIZE: vec2<f32> = vec2<f32>(0.005, 0.016);
/// Light a mote sends back, as a share of what falls on it, dim side and flash.
const ALBEDO: vec2<f32> = vec2<f32>(0.10, 2.6);
/// Smallest radius on the screen in half resolution pixels, so that motes do not flicker.
const SMALLEST: f32 = 0.75;
/// Share of the frame the shutter is open: motes that rush by become short strokes.
const SHUTTER: f32 = 0.45;

struct Mote {
    @builtin(position) position: vec4<f32>,
    /// Place in the sprite in pixels, along and across the stroke.
    @location(0) place: vec2<f32>,
    /// Half length of the stroke and radius, in pixels.
    @location(1) @interpolate(flat) shape: vec2<f32>,
    @location(2) @interpolate(flat) light: vec3<f32>,
}

fn random(seed: u32) -> vec4<f32> {
    var v = vec4<u32>(seed, seed ^ 0x9e3779b9u, seed * 0x85ebca6bu, seed + 0xc2b2ae35u);
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.w;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v.w += v.y * v.z;
    v = v ^ (v >> vec4<u32>(16u));
    v.x += v.y * v.w;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v.w += v.y * v.z;
    return vec4<f32>(v >> vec4<u32>(8u)) / 16777216.0;
}

/// Sunlight at a point, in lux.
fn sun_at(p: vec3<f32>) -> f32 {
    let light = (air.light_from_world * vec4<f32>(p, 1.0)).xyz;
    if air.sun_scatter.x <= 0.0 || light.z < 0.0 || any(abs(light.xy) >= vec2<f32>(1.0)) {
        return 0.0;
    }
    let texel = vec2<i32>((light.xy * 0.5 + 0.5) * f32(air.counts.w));
    let lit = f32(textureLoad(sun_map, texel, 0).r + 0.4 > light.z);
    return lit * shafts(pattern, repeat, light, air.drift.x);
}

/// Light of the lamps at a point, in lux, weighted by how much of it goes on to the eye.
fn lamps_at(p: vec3<f32>, to_eye: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < air.counts.y; i += 1u) {
        let lamp = &air.lamps[i];
        let way = p - (*lamp).position;
        let far = max(length(way), 0.5);
        let l = way / far;
        let edge = saturate(dot(l, (*lamp).direction) * (*lamp).edge.x + (*lamp).edge.y);
        let fade = saturate(1.0 - pow(far / max((*lamp).range, 1.0e-3), 4.0));
        sum += (*lamp).candela * (edge * edge * fade * fade * phase(dot(l, to_eye)) / (far * far));
    }
    return sum;
}

fn hidden() -> Mote {
    return Mote(vec4<f32>(2.0, 2.0, 0.0, 1.0), vec2<f32>(0.0), vec2<f32>(0.0), vec3<f32>(0.0));
}

@vertex
fn place(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Mote {
    let r = random(index);
    let q = random(index + 77777u);
    let time = lens.timing.w;
    // The cube repeats, the camera is always in its middle.
    let eye = view.world_position;
    let cell = fract(r.xyz + air.drift.xyz / (air.drift.w * CUBE) - eye / CUBE) - 0.5;
    let sway = sin(time * mix(vec3<f32>(0.23), vec3<f32>(0.9), q.xyz) + 6.2831853 * q.yzw);
    let p = eye + cell * CUBE + sway * 0.9;
    let to_eye = normalize(eye - p);
    let clip = view.clip_from_world * vec4<f32>(p, 1.0);
    if clip.w < 1.2 || any(abs(clip.xy) > vec2<f32>(1.15 * clip.w)) {
        return hidden();
    }
    // Behind something?
    let uv = clip.xy / clip.w * vec2<f32>(0.5, -0.5) + 0.5;
    let texel = vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(0.9999)) * lens.sizes.zw);
    if textureLoad(depth_tex, texel, 0) > clip.z / clip.w {
        return hidden();
    }

    // A tumbling flake: mostly dim, a flash when it turns its face the right way.
    let turn = abs(sin(time * mix(0.35, 1.9, q.x) + 6.2831853 * q.y));
    let sent = ALBEDO.x + ALBEDO.y * pow(turn, 24.0);
    let sun = sun_at(p) * phase(dot(air.sun_direction.xyz, to_eye)) * air.sun_scatter.rgb
        / air.range.w;
    let fallen = sun + lamps_at(p, to_eye);
    // Soft ends of the cube: motes come and go unseen.
    let border = 1.0 - smoothstep(0.36, 0.5, max(max(abs(cell.x), abs(cell.y)), abs(cell.z)));
    var light = fallen * air.dust_colour.rgb * (view.exposure * sent * border / PI);
    if max(light.r, max(light.g, light.b)) < 1.0e-3 {
        return hidden();
    }

    // Size on the screen in half resolution pixels, and the blur of the lens on top.
    let size = 0.5 * lens.sizes.xy;
    let real = mix(SIZE.x, SIZE.y, r.w * r.w) * 0.5 * size.y * view.clip_from_view[1][1] / clip.w;
    var blur = 0.0;
    if (lens.flags.x & 1u) != 0u {
        let front = clamp(lens.range.x / clip.w - 1.0, 0.0, 1.0);
        let behind = max(1.0 - lens.range.y / clip.w, 0.0);
        blur = 0.5 * lens.range.z * max(front, behind);
    }
    let radius = max(sqrt(real * real + blur * blur), SMALLEST);
    let old = air.previous_clip_from_world * vec4<f32>(p, 1.0);
    var motion = vec2<f32>(0.0);
    if old.w > 0.5 && air.range.z < 1.0 {
        motion = (clip.xy / clip.w - old.xy / old.w) * vec2<f32>(0.5, -0.5) * size * SHUTTER;
    }
    let half_length = min(0.5 * length(motion), 60.0);
    // The same light on a larger area.
    light *= PI * real * real / (PI * radius * radius + 4.0 * radius * half_length);

    let along = select(vec2<f32>(1.0, 0.0), normalize(motion + 1.0e-6), half_length > 0.05);
    let across = vec2<f32>(-along.y, along.x);
    let corner = vec2<f32>(f32((0x1cu >> vertex) & 1u), f32((0x32u >> vertex) & 1u)) * 2.0 - 1.0;
    let place = corner * vec2<f32>(half_length + radius + 1.0, radius + 1.0);
    let offset = (along * place.x + across * place.y) / size * vec2<f32>(2.0, -2.0);
    return Mote(
        vec4<f32>(clip.xy / clip.w + offset, 0.5, 1.0),
        place,
        vec2<f32>(half_length, radius),
        light,
    );
}

@fragment
fn draw(in: Mote) -> @location(0) vec4<f32> {
    // Distance from a stroke with round ends.
    let along = max(abs(in.place.x) - in.shape.x, 0.0);
    let far = length(vec2<f32>(along, in.place.y));
    let cover = saturate(in.shape.y + 0.5 - far);
    // Out of focus, a lens draws discs that are a little brighter at the rim.
    let rim = mix(1.0, 0.75 + 0.5 * pow(far / in.shape.y, 4.0), saturate(in.shape.y * 0.2 - 0.5));
    return vec4<f32>(in.light * (cover * rim), 0.0);
}

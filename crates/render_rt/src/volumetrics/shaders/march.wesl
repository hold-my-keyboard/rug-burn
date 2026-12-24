// Light in the air along the view ray of every pixel of the small picture: the sun behind the
// window, and the lamps, looked at a few times where they can add most.
import package::volumetrics::shaders::air::{PI, phase, pixel_noise, shafts};
import package::volumetrics::shaders::bindings::{air, linear_repeat, view};
@if(RAYS) import room_solari::scene::bindings::trace_shadow_ray;

@if(RAYS) enable wgpu_ray_query;

@group(2) @binding(0) var depth_tex: texture_depth_2d;
@group(2) @binding(1) var sun_map: texture_2d<f32>;
@group(2) @binding(2) var pattern: texture_3d<f32>;
@group(2) @binding(3) var light_out: texture_storage_2d<rgba16float, write>;
@group(2) @binding(4) var distance_out: texture_storage_2d<rg16float, write>;

/// Steps through the sunny part of the room.
const STEPS: u32 = 28u;
/// Looks into the light of the lamps.
const LOOKS: u32 = 4u;
/// Things cast no shadow on the air this close to themselves: hides the texels of the sun map.
const SHADOW_BIAS: f32 = 0.4;
/// How strongly the pattern of the dust shows, big and fine shapes. More of it looks like fog that
/// drifts through the room.
const SWIRL: vec2<f32> = vec2<f32>(0.18, 0.10);

/// Dust at a point, 1 on average in the middle of the room.
fn density(p: vec3<f32>) -> f32 {
    let at = p * air.drift.w - air.drift.xyz;
    let big = textureSampleLevel(pattern, linear_repeat, at, 0.0).r;
    let fine = textureSampleLevel(pattern, linear_repeat, at * 2.7 + 0.31, 0.0).g;
    let swirl = (1.0 + SWIRL.x * (2.0 * big - 1.0)) * (1.0 + SWIRL.y * (2.0 * fine - 1.0));
    var dust = 1.0;
    for (var i = 0u; i < air.counts.x; i += 1u) {
        let box = &air.volumes[i];
        let q = vec4<f32>(p, 1.0);
        let local = abs(vec3<f32>(dot((*box).row_x, q), dot((*box).row_y, q), dot((*box).row_z, q)));
        let inside = saturate((1.0 - local) / (*box).density.yzw);
        dust += (*box).density.x * inside.x * inside.y * inside.z;
    }
    return dust * swirl;
}

/// Part of the ray 0..far inside the box the sun can reach, in light space.
fn sunny_part(origin: vec3<f32>, along: vec3<f32>, far: f32) -> vec2<f32> {
    let safe = select(along, vec3<f32>(1.0e-7), abs(along) < vec3<f32>(1.0e-7));
    let a = (vec3<f32>(-1.0, -1.0, 0.0) - origin) / safe;
    let b = (vec3<f32>(1.0, 1.0, 1.0e4) - origin) / safe;
    let enter = min(a, b);
    let leave = max(a, b);
    return vec2<f32>(
        max(max(enter.x, enter.y), max(enter.z, 0.0)),
        min(min(leave.x, leave.y), min(leave.z, far)),
    );
}

struct Scattered {
    colour: vec3<f32>,
    /// Sums for the share in front of the action and the mean distance.
    front: f32,
    way: f32,
    total: f32,
}

fn sunlight(eye: vec3<f32>, dir: vec3<f32>, far: f32, noise: vec2<f32>) -> Scattered {
    let origin = (air.light_from_world * vec4<f32>(eye, 1.0)).xyz;
    let along = (air.light_from_world * vec4<f32>(dir, 0.0)).xyz;
    let part = sunny_part(origin, along, far);
    var result = Scattered(vec3<f32>(0.0), 0.0, 0.0, 0.0);
    if part.y <= part.x {
        return result;
    }
    let step_length = (part.y - part.x) / f32(STEPS);
    let map_size = f32(air.counts.w);
    // One point on the disc of the sun per step, spread evenly over the steps.
    var angle = noise.y * 2.0 * PI;
    for (var i = 0u; i < STEPS; i += 1u) {
        let t = part.x + (f32(i) + noise.x) * step_length;
        let light = origin + along * t;
        angle += 2.39996323;
        let radius = sqrt(fract(noise.y + f32(i) * 0.61803399));
        let rim = radius * vec2<f32>(cos(angle), sin(angle));
        let uv = light.xy + light.z * (rim.x * air.penumbra.xy + rim.y * air.penumbra.zw);
        let texel = vec2<i32>((uv * 0.5 + 0.5) * map_size);
        if any(texel < vec2<i32>(0)) || any(texel >= vec2<i32>(i32(map_size))) {
            continue;
        }
        if textureLoad(sun_map, texel, 0).r + SHADOW_BIAS < light.z {
            continue;
        }
        let dust = density(eye + dir * t) * shafts(pattern, linear_repeat, light, air.drift.x) * step_length;
        result.total += dust;
        result.way += dust * t;
        result.front += dust * f32(t < air.range.x);
    }
    let towards = phase(dot(air.sun_direction.xyz, -dir));
    result.colour = air.sun_scatter.rgb * (result.total * towards / (4.0 * PI));
    return result;
}

/// Part of the ray 0..far inside the cone of a lamp.
fn lit_part(lamp: u32, from_lamp: vec3<f32>, dir: vec3<f32>, far: f32) -> vec2<f32> {
    let light = &air.lamps[lamp];
    // The ball the lamp reaches.
    let b = dot(from_lamp, dir);
    let reach = b * b - dot(from_lamp, from_lamp) + (*light).range * (*light).range;
    if reach <= 0.0 {
        return vec2<f32>(0.0);
    }
    var part = vec2<f32>(max(-b - sqrt(reach), 0.0), min(-b + sqrt(reach), far));
    let c = (*light).cos_outer;
    if c < 0.0 {
        return part;
    }
    let da = dot(dir, (*light).direction);
    let oa = dot(from_lamp, (*light).direction);
    let qa = da * da - c * c;
    let qb = da * oa - c * c * b;
    let qc = oa * oa - c * c * dot(from_lamp, from_lamp);
    let root = qb * qb - qa * qc;
    if root <= 0.0 || abs(qa) < 1.0e-6 {
        return select(vec2<f32>(0.0), part, qa > 0.0 && oa + da * part.x > 0.0);
    }
    let s = sqrt(root);
    let low = min((-qb - s) / qa, (-qb + s) / qa);
    let high = max((-qb - s) / qa, (-qb + s) / qa);
    if qa < 0.0 {
        // Between the two crossings, if they are on the bright side of the lamp.
        if oa + da * 0.5 * (low + high) <= 0.0 {
            return vec2<f32>(0.0);
        }
        return vec2<f32>(max(part.x, low), min(part.y, high));
    }
    // Along the cone: the open end that points the way of the light.
    if da > 0.0 {
        part.x = max(part.x, high);
    } else {
        part.y = min(part.y, low);
    }
    return part;
}

@if(RAYS)
fn reaches(p: vec3<f32>, lamp: u32) -> bool {
    let light = &air.lamps[lamp];
    let way = (*light).position - p;
    let far = length(way);
    // Stop short of the lamp: its housing does not shade it, nor the air right in front of it.
    let checked = far - max(1.5 * (*light).radius, 0.6);
    if checked < 0.01 {
        return true;
    }
    return trace_shadow_ray(p, way / far, checked) > 0.5;
}

@if(!RAYS)
fn reaches(p: vec3<f32>, lamp: u32) -> bool {
    return true;
}

/// The light of all lamps along the ray. `noise` holds three random numbers.
fn lamplight(eye: vec3<f32>, dir: vec3<f32>, far: f32, noise: vec3<f32>) -> Scattered {
    var result = Scattered(vec3<f32>(0.0), 0.0, 0.0, 0.0);
    // Without dust and shadows, the light a lamp adds along a ray has an exact answer: the angle
    // under which the lamp sees the lit part, over its distance from the ray.
    var weights: array<f32, 24>;
    var spans: array<vec4<f32>, 24>;
    var sum = 0.0;
    for (var i = 0u; i < air.counts.y; i += 1u) {
        let light = &air.lamps[i];
        let from_lamp = eye - (*light).position;
        let part = lit_part(i, from_lamp, dir, far);
        if part.y <= part.x {
            continue;
        }
        let nearest = -dot(from_lamp, dir);
        let h = max(length(from_lamp + dir * nearest), max((*light).radius, 0.3));
        let a = atan((part.x - nearest) / h);
        let b = atan((part.y - nearest) / h);
        let bright = max((*light).candela.r, max((*light).candela.g, (*light).candela.b));
        let weight = bright * (b - a) / h;
        weights[i] = weight;
        spans[i] = vec4<f32>(nearest, h, a, b);
        sum += weight;
    }
    if sum <= 0.0 {
        return result;
    }

    // Several looks make a calm picture. They are dealt out to the lamps by weight, so two
    // headlights that shine into each other get two each. A shadow costs a ray: only one look
    // asks for it, picked by how much light it found. On average that is the same.
    var lamp = 0u;
    var passed = weights[0];
    var strength = 0.0;
    var pick = noise.z;
    var chosen = 0u;
    var t = 0.0;
    for (var i = 0u; i < LOOKS; i += 1u) {
        let wanted = sum * (f32(i) + noise.x) / f32(LOOKS);
        while passed < wanted && lamp + 1u < air.counts.y {
            lamp += 1u;
            passed += weights[lamp];
        }
        if weights[lamp] <= 0.0 {
            continue;
        }
        let span = spans[lamp];
        let turn = mix(span.z, span.w, fract(noise.y + f32(i) * 0.61803399));
        let here = span.x + span.y * tan(turn);
        let p = eye + dir * here;
        let light = &air.lamps[lamp];
        let way = p - (*light).position;
        let l = way / max(length(way), 1.0e-3);
        let edge = saturate(dot(l, (*light).direction) * (*light).edge.x + (*light).edge.y);
        let fade = saturate(1.0 - pow(length(way) / max((*light).range, 1.0e-3), 4.0));
        let lit = edge * edge * fade * fade;
        if lit <= 1.0e-4 {
            continue;
        }
        let found = lit * density(p) * phase(dot(l, -dir));
        strength += found;
        let share = found / max(strength, 1.0e-9);
        if pick < share {
            pick /= share;
            chosen = lamp;
            t = here;
        } else {
            pick = (pick - share) / max(1.0 - share, 1.0e-6);
        }
    }
    if strength <= 0.0 || !reaches(eye + dir * t, chosen) {
        return result;
    }
    strength *= air.range.w * sum / (4.0 * PI * f32(LOOKS));
    let candela = air.lamps[chosen].candela;
    let bright = max(candela.r, max(candela.g, candela.b));
    result.colour = candela * (strength / max(bright, 1.0e-6));
    result.total = 1.0;
    result.way = t;
    result.front = f32(t < air.range.x);
    return result;
}

@compute @workgroup_size(8, 8, 1)
fn march(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = vec2<f32>(id.xy);
    if any(pixel >= air.sizes.xy) {
        return;
    }
    let uv = (pixel + 0.5) / air.sizes.xy;
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1.0, 1.0);
    let near = view.world_from_clip * ndc;
    let eye = view.world_position;
    let dir = normalize(near.xyz / near.w - eye);
    let forward = max(dot(dir, -view.world_from_view[2].xyz), 0.01);
    let texel = min(vec2<i32>(uv * air.sizes.zw), vec2<i32>(air.sizes.zw) - 1);
    let depth = textureLoad(depth_tex, texel, 0);
    let surface = min(view.clip_from_view[3][2] / max(depth, 1.0e-9) / forward, air.range.y);

    let noise = pixel_noise(pixel, air.counts.z);
    var sun = Scattered(vec3<f32>(0.0), 0.0, 0.0, 0.0);
    if air.sun_scatter.x > 0.0 {
        sun = sunlight(eye, dir, surface, noise);
    }
    var lamp = Scattered(vec3<f32>(0.0), 0.0, 0.0, 0.0);
    if air.counts.y > 0u {
        // The third number moves on by another step per frame, so it knows nothing of the others.
        let third = fract(noise.x + f32(air.counts.z % 1024u) * 0.5497005);
        lamp = lamplight(eye, dir, surface, vec3<f32>(noise.yx, third));
    }
    let sun_share = dot(sun.colour, vec3<f32>(1.0)) / max(sun.total, 1.0e-6);
    let lamp_share = dot(lamp.colour, vec3<f32>(1.0));
    let all = sun_share * sun.total + lamp_share;
    let front = (sun_share * sun.front + lamp_share * lamp.front) / max(all, 1.0e-9);
    let way = (sun_share * sun.way + lamp_share * lamp.way) / max(all, 1.0e-9);
    let light = (sun.colour + lamp.colour) * air.dust_colour.rgb * view.exposure;
    textureStore(light_out, id.xy, vec4<f32>(min(light, vec3<f32>(24.0)), front));
    // Where there is no light, steady the picture as if it lay on the surface.
    let steady = select(surface, way, all > 1.0e-9);
    textureStore(distance_out, id.xy, vec4<f32>(steady, surface, 0.0, 0.0));
}

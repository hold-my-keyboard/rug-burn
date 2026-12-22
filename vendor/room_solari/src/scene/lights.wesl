// The lights of the scene, one at a time: how much each could matter, and one ray's worth of its
// light. Which light a pixel looks at is decided elsewhere (`realtime/light_grid.wesl`).

import bevy_core_pipeline::tonemapping::tonemapping_luminance as luminance;
import bevy_render::maths::{PI_2, orthonormalize};
import package::scene::bindings::{
    environment_map, environment_map_light, environment_map_sampler, INSTANCE_LAMP_LENS, INSTANCE_LISTED_LIGHT,
    Light, LIGHT_LAMP, LIGHT_PORTAL, light_radius, lights, RAY_MASK_VISIBLE, RAY_MASK_WITH_GLASS, RAY_T_MAX,
    RayHit, resolve_glowing_point, resolve_ray_hit, trace_shadow_ray
};
import package::scene::brdf::{join, mirror_share, respond, Shading, SHARP_ROUGHNESS, Split};

enable wgpu_ray_query;

/// Nothing covers more than this solid angle. Points very close to a light would otherwise flash.
const MAX_SOLID_ANGLE = 6.0;

/// Rays through thin plastic and cloth start this far behind the surface, past the back of it.
const GLOW_THROUGH_DEPTH = 0.25;

/// A surface smoother than this that sends back more than this is a looking glass.
const LOOKING_GLASS_ROUGHNESS = 0.06;
const LOOKING_GLASS_REFLECTANCE = 0.5;

/// Light from one point of a light source, before anything gets in the way.
struct Incoming {
    direction: vec3<f32>,
    /// How far the way has to be clear.
    distance: f32,
    /// Lux on a surface that faces it.
    illuminance: vec3<f32>,
    /// Radius of the light over its distance.
    spread: f32,
    /// The same for what rays see of the light, 0 if they do not see it.
    visible_spread: f32,
}

/// Fades a lamp out towards its range, the same way Bevy does.
fn range_window(distance_squared: f32, inverse_range_squared: f32) -> f32 {
    let factor = distance_squared * inverse_range_squared;
    let window = saturate(1.0 - factor * factor);
    return window * window;
}

fn cone_window(light: Light, direction: vec3<f32>) -> f32 {
    let window = saturate(dot(-direction, light.direction) * light.spot_scale + light.spot_offset);
    return window * window;
}

/// What the sky looks like through a window.
fn portal_sky(portal: u32, direction: vec3<f32>) -> vec3<f32> {
    let p = &lights.portals[portal];
    let up = mix((*p).horizon.rgb, (*p).zenith.rgb, sqrt(saturate(direction.y)));
    return mix(up, (*p).ground.rgb, smoothstep(0.0, 0.08, -direction.y));
}

/// One point of a light, chosen at random.
fn sample_light(light: Light, position: vec3<f32>, random: vec3<f32>) -> Incoming {
    var incoming: Incoming;
    if light.kind == LIGHT_LAMP {
        let to_center = light.position - position;
        let distance_squared = dot(to_center, to_center);
        let center_distance = sqrt(distance_squared);
        let axis = to_center / max(center_distance, 1e-6);
        // A point on the disc the bulb shows.
        let ring = light.radius * sqrt(random.x);
        let phi = PI_2 * random.y;
        let to_point = to_center + orthonormalize(axis) * vec3(ring * cos(phi), ring * sin(phi), 0.0);
        let distance = length(to_point);
        incoming.direction = to_point / max(distance, 1e-6);
        // The bulb itself is no obstacle.
        incoming.distance = distance - light.radius;
        incoming.spread = light.radius / max(center_distance, light.radius);
        let falloff = range_window(distance_squared, light.inverse_range_squared) * cone_window(light, axis);
        incoming.illuminance = light.intensity * (falloff / max(distance_squared, light.radius * light.radius));
        incoming.visible_spread = bitcast<f32>(light.slot) / max(center_distance, 1e-3);
        return incoming;
    }

    var point: vec3<f32>;
    var normal: vec3<f32>;
    var area: f32;
    var glow: vec3<f32>;
    if light.kind == LIGHT_PORTAL {
        let portal = &lights.portals[light.slot];
        point = (*portal).center + (*portal).half_u * (random.x * 2.0 - 1.0) + (*portal).half_v * (random.y * 2.0 - 1.0);
        normal = (*portal).normal;
        area = (*portal).area;
    } else {
        let triangle_id = min(u32(random.z * f32(light.triangle_count)), light.triangle_count - 1u);
        let root = sqrt(random.x);
        let barycentrics = vec3(1.0 - root, root * (1.0 - random.y), root * random.y);
        let glowing = resolve_glowing_point(light.slot, triangle_id, barycentrics);
        point = glowing.world_position;
        normal = glowing.world_normal;
        area = glowing.triangle_area * f32(light.triangle_count);
        glow = glowing.emissive;
    }
    let to_point = point - position;
    let distance_squared = max(dot(to_point, to_point), 1e-8);
    let distance = sqrt(distance_squared);
    incoming.direction = to_point / distance;
    // Just short of the glowing surface.
    incoming.distance = distance * 0.999 - 0.002;
    incoming.visible_spread = light.radius / distance;
    incoming.spread = min(incoming.visible_spread, 1.0);
    if light.kind == LIGHT_PORTAL { glow = portal_sky(light.slot, incoming.direction); }
    let solid_angle = saturate(dot(-incoming.direction, normal)) * area / distance_squared;
    incoming.illuminance = glow * min(solid_angle, MAX_SOLID_ANGLE);
    return incoming;
}

/// Lux a light could give at most to a surface at a point. Cheap, and never zero for a light that
/// does reach it.
fn light_reach(light: Light, position: vec3<f32>, margin: f32) -> f32 {
    let to_light = light.position - position;
    let center_distance = length(to_light);
    let distance = max(center_distance - margin, max(light.radius, 0.5 * margin));
    var lux = luminance(light.intensity) / (distance * distance);
    if light.kind == LIGHT_LAMP {
        lux *= range_window(distance * distance, light.inverse_range_squared);
        if light.spot_scale > 0.0 {
            // The angle outside the cone, less the angle the margin covers.
            let slack = margin / max(center_distance, margin);
            let cosine = min(dot(-to_light, light.direction) / max(center_distance, 1e-6) + slack, 1.0);
            let window = saturate(cosine * light.spot_scale + light.spot_offset);
            lux *= window * window;
        }
    } else if light.kind == LIGHT_PORTAL {
        // Nothing behind the window gets light from it.
        let depth = dot(-to_light, light.direction) + margin;
        lux *= saturate(4.0 * depth / max(center_distance, 1e-6));
    }
    return lux;
}

/// How bright a light would make a surface if nothing were in the way, to choose among lights.
fn light_importance(light: Light, shading: Shading, position: vec3<f32>) -> f32 {
    let lux = light_reach(light, position, 0.0);
    if lux <= 0.0 { return 0.0; }
    let to_light = light.position - position;
    let distance = max(length(to_light), 1e-6);
    let spread = min(light.radius / distance, 1.0);
    // A large light may stand partly above the horizon even if its middle does not.
    var direction = to_light / distance;
    let below = 0.5 * spread - dot(direction, shading.surface.normal);
    if below > 0.0 && shading.surface.thickness == 0.0 {
        direction = normalize(direction + shading.surface.normal * below);
    }
    let visible_radius = select(light.radius, bitcast<f32>(light.slot), light.kind == LIGHT_LAMP);
    let response = respond(shading, direction, spread, visible_radius / distance);
    return lux * luminance(join(shading, response));
}

/// Light of a source at a surface, shadow included.
fn receive(shading: Shading, position: vec3<f32>, offset: f32, incoming: Incoming) -> Split {
    let response = respond(shading, incoming.direction, incoming.spread, incoming.visible_spread);
    let light = Split(response.diffuse * incoming.illuminance, response.specular * incoming.illuminance);
    if luminance(light.diffuse + light.specular) <= 0.0 { return Split(vec3(0.0), vec3(0.0)); }
    let origin = leave(shading, position, offset, dot(incoming.direction, shading.surface.normal) < 0.0);
    let clear = trace_shadow_ray(origin, incoming.direction, incoming.distance - offset);
    return Split(light.diffuse * clear, light.specular * clear);
}

/// Where a ray that leaves a surface starts, on the front or through the back.
fn leave(shading: Shading, position: vec3<f32>, offset: f32, through: bool) -> vec3<f32> {
    return position + shading.surface.normal * select(offset, -max(offset, GLOW_THROUGH_DEPTH), through);
}

/// What rays of a lobe can see: panes of glass only show in sharp reflections, or it would be dark
/// behind them.
fn mask_for(lobe_roughness: f32) -> u32 {
    return select(RAY_MASK_WITH_GLASS, RAY_MASK_VISIBLE, lobe_roughness > SHARP_ROUGHNESS);
}

/// A window a ray goes through.
struct Crossing {
    /// Distance along the ray, `RAY_T_MAX` if it meets none.
    distance: f32,
    portal: u32,
}

/// The first window a ray leaves the room through.
fn find_portal(origin: vec3<f32>, direction: vec3<f32>) -> Crossing {
    var crossing = Crossing(RAY_T_MAX, 0u);
    for (var i = 0u; i < lights.portal_count; i++) {
        let portal = &lights.portals[i];
        let outward = -dot(direction, (*portal).normal);
        if outward < 1e-5 { continue; }
        let distance = dot(origin - (*portal).center, (*portal).normal) / outward;
        if distance < 0.0 || distance >= crossing.distance { continue; }
        let at = origin + direction * distance - (*portal).center;
        let u = abs(dot(at, (*portal).half_u)) * (*portal).inverse_u;
        let v = abs(dot(at, (*portal).half_v)) * (*portal).inverse_v;
        if max(u, v) <= 1.0 { crossing = Crossing(distance, i); }
    }
    return crossing;
}

/// Light of the sun at a surface, shadow included. In a scene with windows the sun only comes in
/// through those, which decides most pixels without a ray.
fn receive_suns(shading: Shading, position: vec3<f32>, offset: f32, random: vec2<f32>) -> Split {
    var sum = Split(vec3(0.0), vec3(0.0));
    for (var i = 0u; i < lights.sun_count; i++) {
        let sun = lights.suns[i];
        let ring = tan(sun.angular_radius) * sqrt(random.x);
        let phi = PI_2 * random.y;
        var incoming: Incoming;
        incoming.direction = normalize(orthonormalize(sun.direction) * vec3(ring * cos(phi), ring * sin(phi), 1.0));
        incoming.distance = RAY_T_MAX;
        incoming.illuminance = sun.illuminance;
        incoming.spread = sun.angular_radius;
        // Rays never see the sun, so every lobe gets all of it here.
        incoming.visible_spread = 0.0;
        if lights.portal_count > 0u {
            let crossing = find_portal(position, incoming.direction);
            if crossing.distance >= RAY_T_MAX { continue; }
            incoming.distance = crossing.distance;
        }
        let light = receive(shading, position, offset, incoming);
        sum.diffuse += light.diffuse;
        sum.specular += light.specular;
    }
    return sum;
}

/// The sky a ray sees that hit nothing.
fn open_sky(direction: vec3<f32>) -> vec3<f32> {
    // A room with windows has no other openings, only gaps.
    if lights.portal_count > 0u || environment_map_light.intensity == 0.0 { return vec3(0.0); }
    var lookup = environment_map_light.light_from_world * direction;
    lookup.z = -lookup.z;
    return textureSampleLevel(environment_map, environment_map_sampler, lookup, 0.0).rgb * environment_map_light.intensity;
}

/// Share of the light behind a window that a ray of a lobe may bring in, see `mirror_share`.
fn window_share(window: Crossing, lobe_roughness: f32) -> f32 {
    let portal = &lights.portals[window.portal];
    return mirror_share(lobe_roughness, length((*portal).half_u + (*portal).half_v) / window.distance);
}

/// Whether a reflection is looked at like the thing itself. In paint, chrome and window panes it is a
/// highlight instead.
fn is_looking_glass(roughness: f32, reflectance: vec3<f32>) -> bool {
    return roughness < LOOKING_GLASS_ROUGHNESS && luminance(reflectance) > LOOKING_GLASS_REFLECTANCE;
}

/// What a ray of a lobe sees that leaves through a window. For a highlight that is the sky, as bright as
/// it really is. Somebody who looks out, `by_eye` or in a looking glass, sees the picture that stands
/// outside, if there is one: it is as dim as a photographer would make it, so that the clouds still show.
/// `ray` is the hit behind the window, if there is one.
fn view_outside(
    window: Crossing,
    ray: RayIntersection,
    direction: vec3<f32>,
    cone_width: f32,
    lobe_roughness: f32,
    by_eye: bool,
) -> vec3<f32> {
    let share = window_share(window, lobe_roughness);
    if share < 0.001 { return vec3(0.0); }
    if by_eye && ray.kind != RAY_QUERY_INTERSECTION_NONE {
        let backdrop = resolve_ray_hit(ray, direction, cone_width);
        if backdrop.front && any(backdrop.surface.emissive > vec3(0.0)) { return backdrop.surface.emissive * share; }
    }
    return portal_sky(window.portal, direction) * share;
}

/// The glow of a surface for a ray of a lobe. Part of the light of lamps and large glowing things
/// comes from shadow rays, see `mirror_share`.
fn glow_of(hit: RayHit, lobe_roughness: f32) -> vec3<f32> {
    if !hit.front { return vec3(0.0); }
    let aimed_at = (hit.flags & (INSTANCE_LISTED_LIGHT | INSTANCE_LAMP_LENS)) != 0u;
    return hit.surface.emissive * select(1.0, mirror_share(lobe_roughness, light_radius(hit.flags) / hit.distance), aimed_at);
}

// How the surfaces of the G-buffer answer to light, for the modes without a full ray tracer.
// Colours and energy follow `room_solari::realtime::surface`, which the ray traced mode uses.

import room_solari::realtime::surface::{CLASS_CLOTH, CLASS_COATED, environment_brdf, lobe_albedos, Surface};
import bevy_render::maths::{orthonormalize, PI, PI_2};

/// A clear pane, class 4 of `room_solari::realtime::surface`: reflects, and shows what is behind it.
const CLASS_GLASS = 4u;
/// How much of its colour a pane shows where nothing looks through it, as in `room_solari::scene::brdf`.
const DARK_PANE = 0.1;
/// Reflectance of lacquer at normal incidence.
const COAT_F0 = 0.04;
/// How much of the light that would be swallowed fabric throws back at grazing angles.
const CLOTH_SHEEN = 0.3;

/// A surface point with everything the light loop needs worked out once.
struct Shaded {
    position: vec3<f32>,
    /// Towards the camera.
    view: vec3<f32>,
    normal: vec3<f32>,
    /// Of the triangle, without bumps.
    flat_normal: vec3<f32>,
    n_dot_v: f32,
    alpha: f32,
    diffuse_color: vec3<f32>,
    f0: vec3<f32>,
    /// Share of even light from everywhere that the specular lobe sends back.
    reflected: vec3<f32>,
    /// Makes up for light that bounces between the facets.
    multiscatter: vec3<f32>,
    kind: u32,
    coat: f32,
    coat_roughness: f32,
    /// Share of even light that the coat sends to the camera.
    coat_reflected: f32,
    /// Share of the light from behind that comes out in front.
    see_through: f32,
    /// Share of the light that goes straight on through a pane of glass, with its tint.
    passes: vec3<f32>,
}

/// Light collected so far. `diffuse` has no surface colour yet and is divided by pi.
struct Light {
    diffuse: vec3<f32>,
    specular: vec3<f32>,
}

fn shade_setup(surface: Surface, position: vec3<f32>, view: vec3<f32>, flat_normal: vec3<f32>) -> Shaded {
    var s: Shaded;
    s.position = position;
    s.view = view;
    // Bumps may tilt the normal away from the camera; bring it back to the edge.
    let facing = dot(surface.normal, view);
    s.normal = normalize(surface.normal + view * max(0.02 - facing, 0.0));
    s.flat_normal = flat_normal;
    s.n_dot_v = clamp(dot(s.normal, view), 0.001, 1.0);
    s.alpha = max(surface.perceptual_roughness * surface.perceptual_roughness, 0.002);
    let ab = environment_brdf(surface.perceptual_roughness, s.n_dot_v);
    let bounces = 1.0 / max(ab.x + ab.y, 0.05) - 1.0;
    let f0_plain = 0.16 * surface.reflectance * surface.reflectance;
    let plain = (f0_plain * ab.x + ab.y) * (1.0 + f0_plain * bounces);
    s.f0 = mix(vec3(f0_plain), surface.base_color, surface.metallic);
    s.multiscatter = 1.0 + s.f0 * bounces;
    s.reflected = (s.f0 * ab.x + ab.y) * s.multiscatter;
    s.diffuse_color = (1.0 - surface.metallic) * (1.0 - plain) * surface.base_color;
    if surface.kind == CLASS_CLOTH {
        let edge = 1.0 - s.n_dot_v;
        s.diffuse_color += (1.0 - s.diffuse_color) * CLOTH_SHEEN * edge * edge * edge * edge;
    }
    s.kind = surface.kind;
    s.coat = select(0.0, surface.clearcoat, surface.kind == CLASS_COATED);
    // The roughness of whatever mirrors the most: of the lacquer where there is some.
    let lobes = lobe_albedos(surface, s.n_dot_v);
    s.coat_roughness = lobes.specular_roughness;
    let coat_ab = environment_brdf(s.coat_roughness, s.n_dot_v);
    s.coat_reflected = s.coat * saturate(COAT_F0 * coat_ab.x + coat_ab.y);
    s.see_through = surface.thickness;
    s.passes = vec3(0.0);
    if surface.kind == CLASS_GLASS {
        // Dust and scratches scatter a part; what they leave goes through.
        let scattered = min(lobes.diffuse, s.diffuse_color);
        s.passes = s.diffuse_color - scattered;
        s.diffuse_color = scattered;
    }
    return s;
}

fn fresnel(f0: vec3<f32>, l_dot_h: f32) -> vec3<f32> {
    let x = 1.0 - l_dot_h;
    let x2 = x * x;
    return f0 + (1.0 - f0) * (x2 * x2 * x);
}

fn microfacets(alpha: f32, n_dot_h: f32, n_dot_v: f32, n_dot_l: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = (n_dot_h * a2 - n_dot_h) * n_dot_h + 1.0;
    let distribution = a2 / (PI * d * d);
    let visibility = 0.5 / (n_dot_l * sqrt((n_dot_v - a2 * n_dot_v) * n_dot_v + a2)
        + n_dot_v * sqrt((n_dot_l - a2 * n_dot_l) * n_dot_l + a2));
    return distribution * visibility;
}

/// Adds light of strength `arriving` (on a surface facing it) from the direction `to_light`.
/// `size` is the radius of the light over its distance: a wide highlight for a near lamp.
fn add_light(s: ptr<function, Shaded>, sum: ptr<function, Light>, to_light: vec3<f32>, arriving: vec3<f32>, size: f32) {
    let n_dot_l = dot((*s).normal, to_light);
    // Light straight onto the front, and what comes through from the back.
    var front = saturate(n_dot_l);
    if (*s).kind == CLASS_CLOTH {
        // Fibres catch light a little past the edge.
        front = mix(front, saturate((n_dot_l + 0.25) / 1.25), 0.6);
    }
    let through = saturate(-n_dot_l) * (*s).see_through;
    (*sum).diffuse += arriving * (front + through) * (1.0 - (*s).coat_reflected) / PI;
    if n_dot_l <= 0.0 { return; }

    // The nearest point of the round light to the mirrored view ray (Karis 2013).
    let mirrored = reflect(-(*s).view, (*s).normal);
    let off = dot(to_light, mirrored) * mirrored - to_light;
    let shiny = normalize(to_light + off * saturate(size / max(length(off), 1e-4)));
    let half_way = normalize(shiny + (*s).view);
    let n_dot_s = max(dot((*s).normal, shiny), 0.001);
    let n_dot_h = saturate(dot((*s).normal, half_way));
    let l_dot_h = saturate(dot(shiny, half_way));
    let base_alpha = (*s).alpha;
    let wide = saturate(base_alpha + size * 0.5);
    let spread = base_alpha / wide;
    let base = microfacets(base_alpha, n_dot_h, (*s).n_dot_v, n_dot_s) * spread * spread;
    var specular = fresnel((*s).f0, l_dot_h) * (*s).multiscatter * base * (1.0 - (*s).coat_reflected);
    if (*s).coat > 0.0 {
        // Lacquer follows the shape, not the flakes below it.
        let coat_alpha = (*s).coat_roughness * (*s).coat_roughness;
        let coat_wide = saturate(coat_alpha + size * 0.5);
        let coat_spread = coat_alpha / coat_wide;
        let coat = microfacets(coat_alpha, n_dot_h, (*s).n_dot_v, n_dot_s) * coat_spread * coat_spread;
        specular += (*s).coat * fresnel(vec3(COAT_F0), l_dot_h) * coat;
    }
    (*sum).specular += arriving * specular * n_dot_s;
}

/// Share of the ambient light that is left for reflections in a corner (Lagarde 2014).
fn specular_occlusion(n_dot_v: f32, visibility: f32, alpha: f32) -> f32 {
    return saturate(pow(n_dot_v + visibility, exp2(-16.0 * alpha - 1.0)) - 1.0 + visibility);
}

/// The brighter a surface is, the more light it bounces into its own corners (Jimenez 2016).
fn colored_occlusion(visibility: f32, color: vec3<f32>) -> vec3<f32> {
    let a = 2.0404 * color - 0.3324;
    let b = -4.7951 * color + 0.6417;
    let c = 2.7552 * color + 0.6903;
    let x = vec3(visibility);
    return max(x, ((x * a + b) * x + c) * x);
}

/// One direction out of the reflection lobe of a rough surface (Heitz 2018, visible normals).
fn rough_ray(normal: vec3<f32>, view: vec3<f32>, perceptual_roughness: f32, noise: vec2<f32>) -> vec3<f32> {
    let alpha = perceptual_roughness * perceptual_roughness;
    let basis = orthonormalize(normal);
    let v = view * basis;
    let stretched = normalize(vec3(alpha * v.xy, max(v.z, 1e-3)));
    // Without the outer tenth of the lobe, which only makes sparks.
    let turn = PI_2 * noise.x;
    let z = 1.0 - 0.9 * noise.y * (1.0 + stretched.z);
    let ring = sqrt(saturate(1.0 - z * z));
    let h = vec3(ring * cos(turn), ring * sin(turn), z) + stretched;
    let half_way = basis * normalize(vec3(alpha * h.xy, max(h.z, 0.0)));
    return reflect(-view, half_way);
}

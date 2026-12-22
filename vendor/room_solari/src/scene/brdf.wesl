// How surfaces reflect: which share of the light from one direction leaves towards the viewer, and
// where to look for light.
//
// Everything is kept apart in two parts, the way the denoiser wants it (see `lobe_albedos`):
// `diffuse` and `specular` are always without the surface colour. Multiply them by
// `lobes.albedos` to get light.

import bevy_core_pipeline::tonemapping::tonemapping_luminance as luminance;
import bevy_render::maths::{PI, PI_2, orthonormalize};
import package::realtime::surface::{CLASS_COATED, CLASS_GLASS, CLASS_STANDARD, COAT_F0, Lobes, MIN_ROUGHNESS, Surface, surface_lobes};

/// The lobe that is as narrow as a light: this times its `alpha` is the apparent radius of the light.
/// Follows from the densities of the two ways to find a light, see `mirror_share`.
const LOBE_WIDTH = 2.8;

/// Rays of blurrier lobes than this see averages from the world cache, sharper ones the real thing: the
/// light on what they hit point by point, and panes of glass.
const SHARP_ROUGHNESS = 0.3;

/// Mirrors are at least this blurry for rays that are blurry themselves, see `blur_caustics`.
const BLURRY_ROUGHNESS = 0.35;

/// Refractive index of glass and clear plastic.
const GLASS_INDEX = 1.5;

/// How bright the inside looks behind glass that is seen in a reflection.
const DARK_PANE = 0.1;

/// Highlights of lights are not computed for anything sharper: single precision ends there.
const MIN_HIGHLIGHT_ALPHA = 0.01;

/// A surface together with the direction it is seen from.
struct Shading {
    surface: Surface,
    /// Towards the viewer.
    wo: vec3<f32>,
    NdotV: f32,
    lobes: Lobes,
}

fn shading_of(surface: Surface, wo: vec3<f32>) -> Shading {
    let NdotV = clamp(dot(surface.normal, wo), 0.0001, 1.0);
    return Shading(surface, wo, NdotV, surface_lobes(surface, NdotV));
}

/// Light in two parts, or factors for it, without the surface colour.
struct Split {
    diffuse: vec3<f32>,
    specular: vec3<f32>,
}

/// Both parts with the surface colour put back.
fn join(shading: Shading, split: Split) -> vec3<f32> {
    return split.diffuse * shading.lobes.albedos.diffuse + split.specular * shading.lobes.albedos.specular;
}

/// Light a surface reflects that arrives evenly from all sides, given in lux.
fn reflect_evenly(shading: Shading, lux: vec3<f32>) -> vec3<f32> {
    return (shading.lobes.albedos.diffuse + shading.lobes.albedos.specular) * lux / PI;
}

/// A lobe can find a light in two ways: a ray that follows the lobe hits it by chance, or a shadow ray
/// is aimed at it. The first is hopeless for a small lamp in a blurry reflection, the second for a
/// large window in a sharp one. Both are used, and this is the share of the first, close to 0 or 1
/// except where both work about equally well. `spread` is the apparent radius of the light: its radius
/// over the distance.
fn mirror_share(perceptual_roughness: f32, spread: f32) -> f32 {
    if perceptual_roughness >= 1.0 || spread <= 0.0 { return 0.0; }
    let lobe = LOBE_WIDTH * perceptual_roughness * perceptual_roughness / spread;
    let squared = lobe * lobe;
    return 1.0 / (1.0 + squared * squared);
}

/// A surface as a ray sees it that comes from a blurry reflection of `path_roughness`. No ray from
/// there would find the tiny reflection of a lamp in chrome, except once in a while, which gives
/// blinding dots. So mirrors count as brushed metal for such rays: they still pass on all the light,
/// only spread wider.
fn blur_caustics(surface: Surface, path_roughness: f32) -> Surface {
    var blurred = surface;
    if path_roughness > BLURRY_ROUGHNESS {
        blurred.perceptual_roughness = max(surface.perceptual_roughness, BLURRY_ROUGHNESS);
        if surface.kind == CLASS_COATED { blurred.kind = CLASS_STANDARD; }
    }
    return blurred;
}

/// Glass that is seen in a reflection: a dark pane. Looking through it there is not worth more rays.
fn dark_pane(surface: Surface) -> Surface {
    var pane = surface;
    if surface.kind == CLASS_GLASS {
        pane.kind = CLASS_STANDARD;
        pane.base_color *= mix(1.0, DARK_PANE, surface.transmission);
    }
    return pane;
}

/// Looking through a pane of glass.
struct Through {
    direction: vec3<f32>,
    /// What the light from there is to be multiplied by.
    tint: vec3<f32>,
}

/// Straight on, there is no visible bend in a thin pane. Rough ones blur what is behind them.
fn look_through_pane(shading: Shading, random: vec2<f32>) -> Through {
    let surface = shading.surface;
    let frame = orthonormalize(surface.normal);
    let wo = vec3(dot(shading.wo, frame[0]), dot(shading.wo, frame[1]), shading.NdotV);
    let facet = sample_visible_normal(wo, surface.perceptual_roughness * surface.perceptual_roughness, random);
    let bend = frame * vec3(facet.xy * (GLASS_INDEX - 1.0), 0.0);
    let tint = (1.0 - shading.lobes.specular) * surface.base_color * surface.transmission;
    return Through(normalize(bend - shading.wo), tint);
}

/// What the front of a surface scatters when a part goes through, see `Surface.thickness`.
fn front_share(thickness: f32) -> f32 {
    return 1.0 - 0.5 * thickness;
}

fn fresnel(f0: vec3<f32>, cosine: f32) -> vec3<f32> {
    let m = saturate(1.0 - cosine);
    let m2 = m * m;
    return f0 + (1.0 - f0) * (m2 * m2 * m);
}

/// Distribution and visibility of the GGX model. `alpha` is the squared perceptual roughness.
fn ggx(alpha: f32, NdotH: f32, NdotV: f32, NdotL: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = (NdotH * a2 - NdotH) * NdotH + 1.0;
    let v = NdotL * sqrt((NdotV - a2 * NdotV) * NdotV + a2);
    let l = NdotV * sqrt((NdotL - a2 * NdotL) * NdotL + a2);
    return a2 / (PI * d * d) * 0.5 / max(v + l, 1e-6);
}

/// Answer to light from `wi` that covers a small angle: multiply by its illuminance (lux on a
/// surface facing it).
///
/// `spread` is the radius of the light over its distance; it widens highlights that would be
/// smaller than the light itself. `visible_spread` is the same for the thing rays can hit, 0 if there is
/// none: that share of the light is left out, see `mirror_share`.
fn respond(shading: Shading, wi: vec3<f32>, spread: f32, visible_spread: f32) -> Split {
    let surface = shading.surface;
    let lobes = shading.lobes;
    let NdotL = dot(surface.normal, wi);
    if NdotL <= 0.0 {
        return Split(vec3(surface.thickness * -NdotL / PI), vec3(0.0));
    }
    let H = normalize(wi + shading.wo);
    let NdotH = saturate(dot(surface.normal, H));
    let LdotH = saturate(dot(wi, H));

    let roughness = surface.perceptual_roughness;
    let alpha = clamp(roughness * roughness + 0.5 * spread, MIN_HIGHLIGHT_ALPHA, 1.0);
    let share = 1.0 - mirror_share(roughness, visible_spread);
    let base = fresnel(lobes.f0, LdotH) * lobes.multiscatter * (ggx(alpha, NdotH, shading.NdotV, NdotL) * NdotL * share);
    let diffuse = front_share(surface.thickness) * NdotL / PI;
    if surface.kind != CLASS_COATED {
        return Split(vec3(diffuse), base / lobes.albedos.specular);
    }

    let coat_roughness = lobes.albedos.specular_roughness;
    let coat_alpha = clamp(coat_roughness * coat_roughness + 0.5 * spread, MIN_HIGHLIGHT_ALPHA, 1.0);
    let coat_share = 1.0 - mirror_share(coat_roughness, visible_spread);
    let coat = fresnel(vec3(COAT_F0), LdotH) * (surface.clearcoat * ggx(coat_alpha, NdotH, shading.NdotV, NdotL) * NdotL * coat_share);
    return Split(
        (lobes.diffuse * diffuse + base) * (1.0 - lobes.coat) / lobes.albedos.diffuse,
        coat / lobes.albedos.specular,
    );
}

const LOBE_DIFFUSE = 0u;
/// Metal, plastic, or the paint below a clear coat.
const LOBE_BASE = 1u;
const LOBE_COAT = 2u;

/// How likely each lobe should be looked at when there is one ray for all, in the order of the
/// `LOBE_` constants. Sums to 1.
fn lobe_chances(shading: Shading) -> vec3<f32> {
    let lobes = shading.lobes;
    let below = 1.0 - lobes.coat;
    var chances = vec3(luminance(lobes.diffuse) * below, luminance(lobes.specular) * below, lobes.coat);
    chances = max(chances, vec3(0.0));
    let sum = chances.x + chances.y + chances.z;
    if sum < 1e-5 { return vec3(1.0, 0.0, 0.0); }
    return chances / sum;
}

fn pick_lobe(chances: vec3<f32>, random: f32) -> u32 {
    if random < chances.x || chances.y + chances.z == 0.0 { return LOBE_DIFFUSE; }
    if random < chances.x + chances.y || chances.z == 0.0 { return LOBE_BASE; }
    return LOBE_COAT;
}

/// A direction to look for light in.
struct Bounce {
    direction: vec3<f32>,
    /// What the light from there is to be multiplied by. Zero if the direction leads nowhere.
    response: Split,
    /// Perceptual roughness of the lobe, 1 for diffuse.
    roughness: f32,
    /// The ray leaves through the back of the surface.
    through: bool,
}

/// Draws a direction from one lobe, in proportion to how much it reflects from there.
fn sample_lobe(shading: Shading, lobe: u32, random: vec3<f32>) -> Bounce {
    let surface = shading.surface;
    let lobes = shading.lobes;
    var bounce: Bounce;
    if lobe == LOBE_DIFFUSE {
        let front = front_share(surface.thickness);
        let sum = front + surface.thickness;
        bounce.through = random.z * sum >= front;
        let axis = select(surface.normal, -surface.normal, bounce.through);
        // Points on a sphere on top of the surface are cosine distributed directions.
        let height = 1.0 - 2.0 * random.x;
        let ring = sqrt(max(1.0 - height * height, 0.0));
        let phi = PI_2 * random.y;
        bounce.direction = normalize(axis * 1.0001 + vec3(ring * cos(phi), ring * sin(phi), height));
        bounce.roughness = 1.0;
        bounce.response.diffuse = vec3(sum);
        if surface.kind == CLASS_COATED {
            bounce.response.diffuse = lobes.diffuse * (1.0 - lobes.coat) / lobes.albedos.diffuse;
        }
        return bounce;
    }

    let coat = lobe == LOBE_COAT;
    bounce.roughness = select(max(surface.perceptual_roughness, MIN_ROUGHNESS), lobes.albedos.specular_roughness, coat);
    let alpha = bounce.roughness * bounce.roughness;
    let frame = orthonormalize(surface.normal);
    let wo = vec3(dot(shading.wo, frame[0]), dot(shading.wo, frame[1]), shading.NdotV);
    let h = sample_visible_normal(wo, alpha, random.xy);
    let wi = 2.0 * dot(wo, h) * h - wo;
    if wi.z <= 0.0 { return bounce; }
    bounce.direction = normalize(frame * wi);

    let masking = masking_ratio(alpha, shading.NdotV, wi.z);
    let VdotH = saturate(dot(wo, h));
    if coat {
        bounce.response.specular = fresnel(vec3(COAT_F0), VdotH) * (surface.clearcoat * masking) / lobes.albedos.specular;
        return bounce;
    }
    let base = fresnel(lobes.f0, VdotH) * lobes.multiscatter * masking;
    if surface.kind == CLASS_COATED {
        bounce.response.diffuse = base * (1.0 - lobes.coat) / lobes.albedos.diffuse;
    } else {
        bounce.response.specular = base / lobes.albedos.specular;
    }
    return bounce;
}

/// A facet normal as seen from `wo`, in tangent space. Dupuy and Benyoub, "Sampling Visible GGX
/// Normals with Spherical Caps".
fn sample_visible_normal(wo: vec3<f32>, alpha: f32, random: vec2<f32>) -> vec3<f32> {
    let stretched = normalize(vec3(wo.xy * alpha, wo.z));
    let phi = PI_2 * random.x;
    let z = (1.0 - random.y) * (1.0 + stretched.z) - stretched.z;
    let ring = sqrt(saturate(1.0 - z * z));
    let h = vec3(ring * cos(phi), ring * sin(phi), z) + stretched;
    return normalize(vec3(h.xy * alpha, max(h.z, 1e-6)));
}

/// Smith's masking and shadowing over masking alone: what is left of a visible-normal sample.
fn masking_ratio(alpha: f32, NdotV: f32, NdotL: f32) -> f32 {
    let a2 = alpha * alpha;
    let v = 2.0 * NdotV / (NdotV + sqrt(a2 + (1.0 - a2) * NdotV * NdotV));
    let l = 2.0 * NdotL / (NdotL + sqrt(a2 + (1.0 - a2) * NdotL * NdotL));
    return l / max(v + l - v * l, 1e-6);
}

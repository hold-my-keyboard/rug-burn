// What a pixel of the G-buffer means, for everybody who writes or reads one.
//
// This file has no bindings and needs no extensions on purpose, so any shader can import it:
// material shaders use `set_surface_extras`, the denoiser uses `unpack_surface` and
// `lobe_albedos` to put the surface colour back onto the light.

import bevy_pbr::deferred::types::unpack_24bit_normal;
import bevy_pbr::render::rgb9e5::rgb9e5_to_vec3_;
import bevy_render::utils::octahedral_decode;

/// Metal, plastic, wood: a diffuse and a specular lobe.
const CLASS_STANDARD = 0u;
/// A smooth clear coat over a metallic or solid base: paint, varnish.
const CLASS_COATED = 1u;
/// Part of the light from behind comes out in front: thin plastic, lamp shades.
const CLASS_GLOW_THROUGH = 2u;
/// Soft sheen at grazing angles: fabric, felt, fluff.
const CLASS_CLOTH = 3u;
/// A clear pane: reflects, and shows what is behind it.
const CLASS_GLASS = 4u;

/// The third word of the G-buffer, four bytes from low to high: reflectance, metallic, a byte whose
/// meaning depends on the class (`thickness`, `coat_roughness` or `transmission`), and clear coat
/// strength (low nibble) with the material class (high nibble).
struct SurfaceExtras {
    kind: u32,
    /// Strength of the clear coat, 0 to 1.
    clearcoat: f32,
    /// Perceptual roughness of the clear coat, for coated surfaces.
    coat_roughness: f32,
    /// How much of the light that reaches the back comes out in front, for glow-through and cloth.
    thickness: f32,
    /// How much of the light goes straight through, for glass. The base colour tints it.
    transmission: f32,
}

/// A clear coat whose material does not say how rough it is.
const DEFAULT_COAT_ROUGHNESS = 0.05;

/// Writes the class into the third G-buffer word a standard material produced, together with the
/// number that belongs to it: thickness (glow-through, cloth), roughness of the clear coat (coated) or
/// transmission (glass). The strength of the coat already sits where it belongs.
fn set_surface_extras(props: u32, kind: u32, extra: f32) -> u32 {
    let extra_byte = u32(round(saturate(extra) * 255.0));
    return (props & 0x0f00ffffu) | (extra_byte << 16u) | ((kind & 15u) << 28u);
}

/// Reads them back. A plain `StandardMaterial` has something else in the class nibble (15 by default)
/// and 1 in the byte: everything unknown counts as standard, or as coated when it has a coat.
fn surface_extras(props: u32) -> SurfaceExtras {
    let clearcoat = f32((props >> 24u) & 15u) / 15.0;
    var kind = props >> 28u;
    if kind > CLASS_GLASS { kind = CLASS_STANDARD; }
    if clearcoat > 0.0 { kind = CLASS_COATED; }
    let extra = f32((props >> 16u) & 255u) / 255.0;
    let coat_roughness = select(max(extra, MIN_ROUGHNESS), DEFAULT_COAT_ROUGHNESS, extra == 1.0);
    let lets_light_through = kind == CLASS_GLOW_THROUGH || kind == CLASS_CLOTH;
    let thickness = select(0.0, extra, lets_light_through);
    return SurfaceExtras(kind, clearcoat, coat_roughness, thickness, select(0.0, extra, kind == CLASS_GLASS));
}

/// A G-buffer pixel in plain numbers.
struct Surface {
    normal: vec3<f32>,
    base_color: vec3<f32>,
    /// Nits.
    emissive: vec3<f32>,
    perceptual_roughness: f32,
    metallic: f32,
    reflectance: f32,
    kind: u32,
    clearcoat: f32,
    coat_roughness: f32,
    thickness: f32,
    transmission: f32,
}

fn unpack_surface(gbuffer: vec4<u32>) -> Surface {
    let base_rough = unpack4x8unorm(gbuffer.r);
    let props = unpack4x8unorm(gbuffer.b);
    let extras = surface_extras(gbuffer.b);
    return Surface(
        octahedral_decode(unpack_24bit_normal(gbuffer.a)),
        pow(base_rough.rgb, vec3(2.2)),
        rgb9e5_to_vec3_(gbuffer.g),
        base_rough.a,
        props.g,
        props.r,
        extras.kind,
        extras.clearcoat,
        extras.coat_roughness,
        extras.thickness,
        extras.transmission,
    );
}

/// The colours the two textures of `SolariOutputs` are to be multiplied by:
/// `picture = diffuse_light * diffuse + specular_light * specular + emissive * view.exposure`.
struct LobeAlbedos {
    /// The diffuse lobe. For coated surfaces everything below the coat, metal flakes included.
    diffuse: vec3<f32>,
    /// The specular lobe. For coated surfaces the smooth coat alone. White for glass, whose specular
    /// light is reflection and view through it, already weighted.
    specular: vec3<f32>,
    /// Perceptual roughness of the light in the specular texture, for the denoiser's blur radius.
    specular_roughness: f32,
}

/// Smallest colour the light is divided by.
const MIN_LOBE_ALBEDO = 0.0001;

/// Smoothest surface the lighting handles, a perfect mirror to the eye.
const MIN_ROUGHNESS = 0.02;

/// Reflectance of a clear coat seen straight on (varnish, index of refraction 1.5).
const COAT_F0 = 0.04;

/// How much of the light that would be swallowed fabric throws back at grazing angles.
const CLOTH_SHEEN = 0.3;

/// Reflectance of a rough surface to light from everywhere, as scale and bias of its reflectance
/// at normal incidence. The fit by Karis, "Physically Based Shading on Mobile".
fn environment_brdf(perceptual_roughness: f32, NdotV: f32) -> vec2<f32> {
    let c0 = vec4(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4(1.0, 0.0425, 1.04, -0.04);
    let r = perceptual_roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * NdotV)) * r.x + r.y;
    return max(vec2(-1.04, 1.04) * a004 + r.zw, vec2(0.0));
}

/// A surface seen from one direction, taken apart into its lobes.
struct Lobes {
    albedos: LobeAlbedos,
    /// Colour of the diffuse lobe alone.
    diffuse: vec3<f32>,
    /// Reflectance of the base's specular lobe, and the same at normal incidence.
    specular: vec3<f32>,
    f0: vec3<f32>,
    /// Factor for light that bounces between the facets before it leaves.
    multiscatter: vec3<f32>,
    /// Share of the light the clear coat reflects. The rest reaches the base.
    coat: f32,
}

fn surface_lobes(surface: Surface, NdotV_in: f32) -> Lobes {
    let NdotV = clamp(NdotV_in, 0.0001, 1.0);
    let ab = environment_brdf(surface.perceptual_roughness, NdotV);
    let bounces = 1.0 / max(ab.x + ab.y, 0.05) - 1.0;
    let f0_dielectric = 0.16 * surface.reflectance * surface.reflectance;
    let dielectric = (f0_dielectric * ab.x + ab.y) * (1.0 + f0_dielectric * bounces);
    var lobes: Lobes;
    lobes.f0 = mix(vec3(f0_dielectric), surface.base_color, surface.metallic);
    lobes.multiscatter = 1.0 + lobes.f0 * bounces;
    lobes.specular = (lobes.f0 * ab.x + ab.y) * lobes.multiscatter;
    lobes.diffuse = (1.0 - surface.metallic) * (1.0 - dielectric) * surface.base_color;
    lobes.coat = 0.0;
    if surface.kind == CLASS_CLOTH {
        let edge = 1.0 - NdotV;
        lobes.diffuse += (1.0 - lobes.diffuse) * CLOTH_SHEEN * edge * edge * edge * edge;
    }
    var diffuse = lobes.diffuse;
    var specular = lobes.specular;
    var specular_roughness = max(surface.perceptual_roughness, MIN_ROUGHNESS);
    if surface.kind == CLASS_COATED {
        specular_roughness = surface.coat_roughness;
        let coat_ab = environment_brdf(specular_roughness, NdotV);
        lobes.coat = surface.clearcoat * saturate(COAT_F0 * coat_ab.x + coat_ab.y);
        diffuse = (lobes.diffuse + lobes.specular) * (1.0 - lobes.coat);
        specular = vec3(lobes.coat);
    }
    if surface.kind == CLASS_GLASS {
        // Dust, scratches and milky plastic scatter what does not go through.
        lobes.diffuse *= 1.0 - surface.transmission;
        diffuse = lobes.diffuse;
        specular = vec3(1.0);
    }
    lobes.albedos = LobeAlbedos(max(diffuse, vec3(MIN_LOBE_ALBEDO)), max(specular, vec3(MIN_LOBE_ALBEDO)), specular_roughness);
    return lobes;
}

/// The lighting pass divides its light by these colours, whoever composites multiplies by them.
/// `NdotV` is the cosine between the G-buffer normal and the direction to the camera.
fn lobe_albedos(surface: Surface, NdotV: f32) -> LobeAlbedos {
    return surface_lobes(surface, NdotV).albedos;
}

/// World position of the middle of a pixel. `view_size` is the internal resolution.
fn reconstruct_world_position(pixel_id: vec2<u32>, depth: f32, view_size: vec2<f32>, world_from_clip: mat4x4<f32>) -> vec3<f32> {
    let uv = (vec2<f32>(pixel_id) + 0.5) / view_size;
    let xy_ndc = (uv - vec2(0.5)) * vec2(2.0, -2.0);
    let world_pos = world_from_clip * vec4(xy_ndc, depth, 1.0);
    return world_pos.xyz / world_pos.w;
}

//! Last denoiser pass: puts the surface colours back onto the light and adds what glows by itself. The
//! player's own car gets a little light of its own where the room has none for it.

import package::denoise::common::{Params, luma, position_at, sanitize};
import room_solari::realtime::surface::{CLASS_CLOTH, CLASS_GLASS, Surface, lobe_albedos, unpack_surface};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var gbuffer: texture_2d<u32>;
@group(0) @binding(2) var depth_texture: texture_depth_2d;
@group(0) @binding(3) var diffuse_texture: texture_2d<f32>;
@group(0) @binding(4) var specular_texture: texture_2d<f32>;
/// What the lens keeps from frame to frame. First of all: by how many stops it changes the exposure.
@group(0) @binding(5) var<storage, read> lens_state: array<f32>;
@group(0) @binding(6) var view_output: texture_storage_2d<rgba16float, write>;

/// All of these are brightnesses on the screen, after the automatic exposure: the light must not grow when
/// the lens opens in the dark. White paper less bright than the first is in the dark, and above the
/// second it is lit well enough.
const DARK: f32 = 0.04;
const LIT: f32 = 0.20;
/// Soft light from above and from the camera, and the rim.
const FILL: f32 = 0.07;
const RIM: f32 = 0.30;
/// The rim is only seen where the surface almost turns away from the camera.
const RIM_POWER: f32 = 4.0;
/// Share of the rim that does not ask for the colour of the car: a black one needs it most.
const RIM_WHITE: f32 = 0.35;

/// What keeps the own car from being a hole in the picture. `position` is relative to the camera, `body`
/// the colour of the surface, `lit` the light that white paper would throw back there.
fn own_light(position: vec3<f32>, to_camera: vec3<f32>, surface: Surface, body: vec3<f32>, lit: f32) -> vec3<f32> {
    if all(params.own_y == vec4<f32>(0.0)) || surface.kind == CLASS_CLOTH { return vec3<f32>(0.0); }
    let p = vec4<f32>(position, 1.0);
    let inside = vec3<f32>(dot(params.own_x, p), dot(params.own_y, p), dot(params.own_z, p));
    if any(abs(inside) > vec3<f32>(1.0)) { return vec3<f32>(0.0); }
    // Not the floor between the wheels.
    let raised = smoothstep(-0.96, -0.88, inside.y);
    let lens_opens = exp2(clamp(lens_state[0], -4.0, 6.0));
    let dark = 1.0 - smoothstep(DARK, LIT, lit * lens_opens);
    let NdotV = saturate(dot(surface.normal, to_camera));
    let above = surface.normal.y * 0.5 + 0.5;
    let fill = FILL * mix(0.3, 1.0, above) * mix(0.5, 1.0, NdotV);
    let rim = RIM * pow(1.0 - NdotV, RIM_POWER) * mix(0.25, 1.0, above);
    let shine = mix(surface.base_color, vec3<f32>(1.0), RIM_WHITE);
    return (body * fill + shine * rim) * raised * dark / lens_opens;
}

@compute @workgroup_size(8, 8, 1)
fn composite(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(params.size)) { return; }
    let d = textureLoad(depth_texture, p, 0);
    let drawn = textureLoad(gbuffer, p, 0);
    // The sky, and things that are drawn without the G-buffer, come from the opaque pass.
    if d <= 0.0 || all(drawn == vec4<u32>(0u)) { return; }

    let uv = (vec2<f32>(p) + 0.5 + params.jitter) / params.size;
    let to_camera = -normalize(position_at(params, uv, 1.0));
    let surface = unpack_surface(drawn);
    let albedos = lobe_albedos(surface, dot(surface.normal, to_camera));
    let diffuse = textureLoad(diffuse_texture, p, 0).rgb;
    let specular = textureLoad(specular_texture, p, 0).rgb;
    var light = diffuse * albedos.diffuse + specular * albedos.specular + surface.emissive * params.camera_step.w;
    // Metal has no body colour, but it would mirror a soft light. A pane lets it through.
    let body = albedos.diffuse + select(albedos.specular * 0.5, vec3<f32>(0.0), surface.kind == CLASS_GLASS);
    let position = position_at(params, uv, params.right.w / d);
    light += own_light(position, to_camera, surface, body, max(luma(diffuse), luma(specular)));
    textureStore(view_output, p, vec4<f32>(sanitize(light), 1.0));
}

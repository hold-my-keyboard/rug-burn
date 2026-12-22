// Puts the two textures of `SolariOutputs` together again, without any denoising. A way to look at
// them, and the reference for what a denoiser's composite has to do.

import bevy_render::view::View;
import package::realtime::surface::{lobe_albedos, reconstruct_world_position, unpack_surface};

@group(0) @binding(0) var view_output: texture_storage_2d<rgba16float, read_write>;
@group(0) @binding(1) var diffuse_light: texture_2d<f32>;
@group(0) @binding(2) var specular_light: texture_2d<f32>;
@group(0) @binding(3) var gbuffer: texture_2d<u32>;
@group(0) @binding(4) var depth_buffer: texture_depth_2d;
@group(0) @binding(5) var<uniform> view: View;

/// Distances are shown on this scale: white is this far away.
const DISTANCE_SCALE = 200.0;

@compute @workgroup_size(8, 8, 1)
fn preview(@builtin(global_invocation_id) global_id: vec3<u32>) {
    if any(global_id.xy >= vec2u(view.main_pass_viewport.zw)) { return; }

    let depth = textureLoad(depth_buffer, global_id.xy, 0);
    if depth == 0.0 { return; }

    let diffuse = textureLoad(diffuse_light, global_id.xy, 0);
    let specular = textureLoad(specular_light, global_id.xy, 0);

    let surface = unpack_surface(textureLoad(gbuffer, global_id.xy, 0));
    let world_position = reconstruct_world_position(global_id.xy, depth, view.main_pass_viewport.zw, view.world_from_clip);
    let albedos = lobe_albedos(surface, dot(surface.normal, normalize(view.world_position - world_position)));

    var color = diffuse.rgb * albedos.diffuse + specular.rgb * albedos.specular + surface.emissive * view.exposure;
    @if(PREVIEW_DIFFUSE) { color = diffuse.rgb; }
    @if(PREVIEW_SPECULAR) { color = specular.rgb; }
    @if(PREVIEW_DIFFUSE_DISTANCE) { color = vec3(min(diffuse.a / DISTANCE_SCALE, 1.0)) * view.exposure * 600.0; }
    @if(PREVIEW_SPECULAR_DISTANCE) { color = vec3(min(specular.a / DISTANCE_SCALE, 1.0)) * view.exposure * 600.0; }
    textureStore(view_output, global_id.xy, vec4(color, 1.0));
}

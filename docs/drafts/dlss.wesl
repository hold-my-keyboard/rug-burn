// What NVIDIA's Ray Reconstruction wants to know about the surfaces, from the G-buffer. See `dlss.rs`.

import bevy_render::view::View;
import room_solari::realtime::surface::{lobe_albedos, reconstruct_world_position, unpack_surface};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var depth_picture: texture_depth_2d;
@group(0) @binding(2) var gbuffer: texture_2d<u32>;
@group(0) @binding(3) var motion: texture_2d<f32>;
@group(0) @binding(4) var diffuse_albedo: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(5) var specular_albedo: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(6) var normal_roughness: texture_storage_2d<rgba16float, write>;
@group(0) @binding(7) var depth_out: texture_storage_2d<r32float, write>;
@group(0) @binding(8) var specular_motion: texture_storage_2d<rg16float, write>;

@compute @workgroup_size(8, 8, 1)
fn guides(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = id.xy;
    if any(pixel >= vec2<u32>(view.main_pass_viewport.zw)) { return; }
    let depth = textureLoad(depth_picture, pixel, 0);
    textureStore(depth_out, pixel, vec4(depth, 0.0, 0.0, 0.0));
    // Reflections move with the surface they are seen in: right for everything but clean mirrors.
    textureStore(specular_motion, pixel, textureLoad(motion, pixel, 0));
    if depth <= 0.0 {
        textureStore(diffuse_albedo, pixel, vec4(0.0));
        textureStore(specular_albedo, pixel, vec4(0.5));
        textureStore(normal_roughness, pixel, vec4(0.0));
        return;
    }
    let surface = unpack_surface(textureLoad(gbuffer, pixel, 0));
    let position = reconstruct_world_position(pixel, depth, view.main_pass_viewport.zw, view.world_from_clip);
    let to_eye = normalize(view.world_position - position);
    let lobes = lobe_albedos(surface, max(dot(surface.normal, to_eye), 0.001));
    textureStore(diffuse_albedo, pixel, vec4(lobes.diffuse, 0.0));
    textureStore(specular_albedo, pixel, vec4(lobes.specular, 0.0));
    textureStore(normal_roughness, pixel, vec4(surface.normal, lobes.specular_roughness));
}

// Copies the part of the depth buffer that is really drawn, see `culling.rs`.

@group(0) @binding(0) var depth_picture: texture_depth_2d;

@fragment
fn corner(@builtin(position) at: vec4<f32>) -> @builtin(frag_depth) f32 {
    return textureLoad(depth_picture, vec2<u32>(at.xy), 0);
}

// One step down the pyramid of the half resolution picture, used to blur wide discs smoothly.
import package::lens::shaders::base::merge_blurred;

@group(1) @binding(0) var source: texture_2d<f32>;
@group(1) @binding(1) var dest: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn downsample(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(dest);
    if any(id.xy >= size) {
        return;
    }
    let last = vec2<i32>(textureDimensions(source)) - 1;
    let p = vec2<i32>(id.xy * 2u);
    textureStore(dest, vec2<i32>(id.xy), merge_blurred(
        textureLoad(source, min(p, last), 0),
        textureLoad(source, min(p + vec2<i32>(1, 0), last), 0),
        textureLoad(source, min(p + vec2<i32>(0, 1), last), 0),
        textureLoad(source, min(p + vec2<i32>(1, 1), last), 0),
    ));
}

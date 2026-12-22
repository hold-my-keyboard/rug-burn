// Largest blur radius in front of and behind the subject in every 16 x 16 block of half resolution
// pixels, and then in the neighbourhood of every block. A blurred foreground spills over its
// sharp surroundings, so the gather needs to know about neighbours that are not its own.
import package::lens::shaders::bindings::lens;

@group(1) @binding(0) var source: texture_2d<f32>;
@group(1) @binding(1) var dest: texture_storage_2d<rg16float, write>;

const TILE: f32 = 16.0;

var<workgroup> far_bits: atomic<u32>;
var<workgroup> near_bits: atomic<u32>;

@compute @workgroup_size(16, 16, 1)
fn tiles(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(workgroup_id) tile: vec3<u32>,
    @builtin(local_invocation_index) index: u32,
) {
    let size = textureDimensions(source);
    if all(id.xy < size) {
        let blur = textureLoad(source, vec2<i32>(id.xy), 0).a;
        // Positive floats order like their bits, so an integer max does the job (abs, because a
        // negative zero would beat them all).
        atomicMax(&far_bits, bitcast<u32>(abs(max(blur, 0.0))));
        atomicMax(&near_bits, bitcast<u32>(abs(max(-blur, 0.0))));
    }
    workgroupBarrier();
    if index == 0u {
        let far = bitcast<f32>(atomicLoad(&far_bits));
        let near = bitcast<f32>(atomicLoad(&near_bits));
        textureStore(dest, vec2<i32>(tile.xy), vec4<f32>(far, near, 0.0, 0.0));
    }
}

/// Every block gets the largest radius that can reach it, plus one block of margin: the gather
/// reads the result smoothly interpolated, so the blur has no steps at the block borders.
@compute @workgroup_size(8, 8, 1)
fn spread(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(source);
    if any(id.xy >= size) {
        return;
    }
    let last = vec2<i32>(size) - 1;
    let reach = clamp(i32(ceil(lens.range.z * 0.5 / TILE)), 1, 3) + 1;
    var largest = vec2<f32>(0.0);
    for (var dy = -reach; dy <= reach; dy += 1) {
        for (var dx = -reach; dx <= reach; dx += 1) {
            let t = clamp(vec2<i32>(id.xy) + vec2<i32>(dx, dy), vec2<i32>(0), last);
            largest = max(largest, textureLoad(source, t, 0).rg);
        }
    }
    textureStore(dest, vec2<i32>(id.xy), vec4<f32>(largest, 0.0, 0.0));
}

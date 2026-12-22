// Bakes the dust pattern once: soft swirls in a cube that repeats without a seam. Red has the big
// shapes, green the fine ones.

@group(1) @binding(0) var pattern: texture_storage_3d<rgba8unorm, write>;

fn hash(p: vec3<i32>, period: i32) -> f32 {
    let q = vec3<u32>(((p % period) + period) % period);
    var h = q.x * 374761393u + q.y * 668265263u + q.z * 2147483647u + u32(period) * 1274126177u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = (h ^ (h >> 16u)) * 2654435769u;
    return f32((h ^ (h >> 15u)) & 0xffffffu) / 16777215.0;
}

/// Smooth noise with `period` cells along each side of the cube.
fn smooth_noise(at: vec3<f32>, period: i32) -> f32 {
    let p = at * f32(period);
    let cell = vec3<i32>(floor(p));
    let f = fract(p);
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var sum = 0.0;
    for (var i = 0; i < 8; i += 1) {
        let corner = vec3<i32>(i & 1, (i >> 1) & 1, (i >> 2) & 1);
        let near = mix(1.0 - w, w, vec3<f32>(corner));
        sum += near.x * near.y * near.z * hash(cell + corner, period);
    }
    return sum;
}

fn swirls(at: vec3<f32>, period: i32) -> f32 {
    return smooth_noise(at, period) * 0.55 + smooth_noise(at + 0.37, period * 2) * 0.28
        + smooth_noise(at + 0.71, period * 4) * 0.17;
}

@compute @workgroup_size(4, 4, 4)
fn bake(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = (vec3<f32>(id) + 0.5) / vec3<f32>(textureDimensions(pattern));
    // Pull the pattern with itself, so it looks like slow air and not like clouds of cotton.
    let pull = vec3<f32>(swirls(at + 0.13, 3), swirls(at + 0.53, 3), swirls(at + 0.83, 3)) - 0.5;
    let big = smoothstep(0.28, 0.72, swirls(at + 0.35 * pull, 3));
    let fine = smoothstep(0.25, 0.75, swirls(at + 0.2 * pull, 9));
    textureStore(pattern, id, vec4<f32>(big, fine, 0.0, 1.0));
}

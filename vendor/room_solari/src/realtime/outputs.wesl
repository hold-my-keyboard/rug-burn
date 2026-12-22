// Where the lighting pass puts its result: straight into the view target, or, with
// `SolariLighting::split_output`, into the two light textures of `SolariOutputs`.

import package::realtime::bindings::{constants, view, view_output, diffuse_output, specular_output};
import package::scene::brdf::{join, Shading, Split};

/// Just below the largest value a half float holds. Brighter light is clamped so it does not turn
/// into infinity.
const HALF_FLOAT_LIMIT = 60000.0;

/// What a ray distance is when the ray left the room.
const HIT_DISTANCE_SKY = 60000.0;

/// Zero for not-a-number, otherwise between 0 and the half float limit.
fn finite_component(value: f32) -> f32 {
    if (bitcast<u32>(value) & 0x7fffffffu) > 0x7f800000u { return 0.0; }
    return clamp(value, 0.0, HALF_FLOAT_LIMIT);
}

fn finite(value: vec3<f32>) -> vec3<f32> {
    return vec3(finite_component(value.x), finite_component(value.y), finite_component(value.z));
}

/// A pixel without a surface: the sky. The view target was cleared, the split textures are reused
/// from earlier frames and must be emptied.
fn store_no_surface(pixel_id: vec2<u32>) {
    if constants.split_output != 0u {
        textureStore(diffuse_output, pixel_id, vec4(0.0));
        textureStore(specular_output, pixel_id, vec4(0.0));
    }
}

/// Writes the light of a pixel. The distances are how far the light of each part travelled.
fn store_light(pixel_id: vec2<u32>, shading: Shading, light: Split, diffuse_distance: f32, specular_distance: f32) {
    if constants.split_output != 0u {
        textureStore(diffuse_output, pixel_id, vec4(finite(light.diffuse * view.exposure), finite_component(diffuse_distance)));
        textureStore(specular_output, pixel_id, vec4(finite(light.specular * view.exposure), finite_component(specular_distance)));
    } else {
        let color = join(shading, light) + shading.surface.emissive;
        textureStore(view_output, pixel_id, vec4(finite(color * view.exposure), 1.0));
    }
}

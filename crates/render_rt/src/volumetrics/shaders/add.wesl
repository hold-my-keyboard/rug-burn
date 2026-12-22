// Adds the light in the air to the picture. The small picture is spread to the pixels of the big
// one by distance, so beams end cleanly at the outline of a car.
//
// All of it goes onto the finished opaque picture and leaves alpha at 0. Smoke, flames and glass
// drawn after that raise alpha by what they cover. The second pass puts back what they covered of
// the light in front of them: exact, and pixels without smoke do not change, so the upscaler does
// not take the beams for something transparent.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import package::volumetrics::shaders::bindings::{air, view};

@group(2) @binding(0) var light: texture_2d<f32>;
@group(2) @binding(1) var distance_tex: texture_2d<f32>;
@group(2) @binding(2) var depth_tex: texture_depth_2d;

@fragment
fn add(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = in.position.xy;
    let uv = pixel / air.sizes.zw;
    let depth = textureLoad(depth_tex, vec2<i32>(pixel), 0);
    let slope = (vec2<f32>(uv.x, 1.0 - uv.y) * 2.0 - 1.0)
        / vec2<f32>(view.clip_from_view[0][0], view.clip_from_view[1][1]);
    let ray = length(vec3<f32>(slope, 1.0));
    let surface = min(view.clip_from_view[3][2] / max(depth, 1.0e-9) * ray, air.range.y);

    let at = uv * air.sizes.xy - 0.5;
    let corner = floor(at);
    let f = at - corner;
    let last = vec2<i32>(air.sizes.xy) - 1;
    var sum = vec4<f32>(0.0);
    var weights = 0.0;
    for (var i = 0; i < 4; i += 1) {
        let step_to = vec2<i32>(i & 1, i >> 1);
        let texel = clamp(vec2<i32>(corner) + step_to, vec2<i32>(0), last);
        let share = mix(1.0 - f, f, vec2<f32>(step_to));
        let far = abs(textureLoad(distance_tex, texel, 0).g - surface) / surface;
        let w = (share.x * share.y + 1.0e-3) / (1.0e-3 + far);
        sum += textureLoad(light, texel, 0) * w;
        weights += w;
    }
    let air_light = max(sum / weights, vec4<f32>(0.0));
    @if(OVER_SMOKE) {
        // The blend state multiplies this by alpha.
        return vec4<f32>(air_light.rgb * saturate(air_light.a), 1.0);
    }
    @else {
        return vec4<f32>(air_light.rgb, 0.0);
    }
}

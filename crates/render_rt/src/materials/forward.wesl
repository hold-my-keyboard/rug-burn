//! Window panes, drawn over the lit picture. Rays do not know them: sun and lamps pass through, the
//! pane only adds its own faint reflection, streaks and dust.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import package::materials::bindings::{slot_of, toy_at};
import package::materials::noise::{fbm3, noise3, visible};

/// Brightness of the room as the pane mirrors it, in nits.
const ROOM_LOW: f32 = 90.0;
const ROOM_HIGH: f32 = 420.0;
/// Brightness of dust on the glass with daylight behind it.
const DUST_LIGHT: f32 = 900.0;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let toy = toy_at(slot_of(in.instance_index));
    let to_eye = normalize(view.world_position - in.world_position.xyz);
    let n = normalize(in.world_normal);
@if(PANE) {
    let facing = abs(dot(n, to_eye));
    let grazing = pow(1.0 - facing, 5.0);
    // Two surfaces mirror nearly twice as much as one.
    let mirrored = min(0.08 + 0.92 * grazing, 1.0);
    let r = reflect(-to_eye, n);
    let wave = noise3(in.world_position.xyz / 23.0).x * 0.06;
    let room = mix(ROOM_LOW, ROOM_HIGH, smoothstep(-0.5, 0.7, r.y + wave));
    let pixel = length(fwidth(in.world_position.xyz));
    // Rain left streaks, dust settled between them.
    let streaks = noise3(in.world_position.xyz * vec3(0.9, 0.06, 0.9)).x;
    let cloud = fbm3(in.world_position.xyz / 6.0).x;
    let speck = smoothstep(0.55, 0.8, noise3(in.world_position.xyz / 0.12).x) * visible(0.12, pixel);
    let dirt = saturate(0.012 + 0.02 * streaks + 0.022 * cloud + 0.10 * speck) * toy.marks.z;
    let cover = mirrored + dirt;
    let light = vec3(0.92, 0.97, 1.0) * room * mirrored + vec3(1.0, 0.97, 0.92) * DUST_LIGHT * dirt;
    return vec4(light * view.exposure, cover);
}
@else {
    // Only reached when the camera has no deferred pass: plain, but not black.
    let day = 0.35 + 0.65 * saturate(n.y * 0.5 + 0.5);
    return vec4(toy.tint.rgb * (900.0 * day + toy.optics.y) * view.exposure, 1.0);
}
}

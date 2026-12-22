// What every pass of the light in the air can see. Group 0 is Solari's scene, or empty.
import bevy_render::view::View;
import package::volumetrics::shaders::air::Air;

@group(1) @binding(0) var<uniform> view: View;
@group(1) @binding(1) var<uniform> air: Air;
@group(1) @binding(2) var linear_clamp: sampler;
@group(1) @binding(3) var linear_repeat: sampler;

// The bind group every lens kernel shares (group 0). Each kernel adds its own textures in group 1.
import bevy_render::view::View;
import package::lens::shaders::base::{Lens, ExposureState};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> lens: Lens;
@group(0) @binding(2) var linear_clamp: sampler;
@group(0) @binding(3) var point_clamp: sampler;
@group(0) @binding(4) var<storage, read_write> exposure_state: ExposureState;
@group(0) @binding(5) var<storage, read_write> histogram: array<atomic<u32>, 64>;

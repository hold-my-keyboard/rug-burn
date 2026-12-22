// Automatic exposure, the way a photographer does it: for the lit part of the picture, and
// without burning out the highlights. A centre weighted histogram of the log luminance gives the
// mean of its brighter half and the level that only a few percent of the picture exceed; the
// exposure follows them slowly and never further than the limits in `Lens`. A sudden glare is
// answered at once by a reflex on top, and a cut to another camera starts from the right value.
import package::lens::shaders::bindings::{exposure_state, histogram, lens};
import package::lens::shaders::base::{FLAG_CUT, luma};

@group(1) @binding(0) var half_in: texture_2d<f32>;

const BINS: u32 = 64u;
const LOG_MIN: f32 = -14.0;
const LOG_MAX: f32 = 6.0;
/// Brightness the lit part of the picture is moved to, before the tone curve.
const TARGET: f32 = 0.42;
/// Darkest and brightest share of the pixels that do not count.
const IGNORE_DARK: f32 = 0.30;
const IGNORE_BRIGHT: f32 = 0.12;
/// Brightness the highlights may have after exposure: a sunlit patch keeps its colour, even when
/// the rest of the picture is dark. The local exposure (`local_light.wesl`) takes such a patch
/// down to 1.36 and what is smaller and brighter (the sky in the window) to about 2.
const HIGHLIGHT: f32 = 1.9;
/// Share of the picture around the car that may be brighter than that.
const BURNT: f32 = 0.08;
/// Every n-th half resolution pixel is measured: plenty for a meter, and cheap at 8K.
const STRIDE: u32 = 3u;
/// A picture that is too bright by more than this many stops dazzles. The reflex takes what is
/// above that away, up to a limit, within two or three frames, and lets go of it again in a third
/// of a second (rates: 1 / seconds). So a blast next to the camera never costs the whole picture.
const DAZZLES: f32 = 0.8;
const STRONGEST_REFLEX: f32 = 2.0;
const REFLEX_IN: f32 = 45.0;
const REFLEX_OUT: f32 = 7.0;
/// Without the reflex, the exposure closes by no more stops per second than this, however far it
/// has to go. A blast is over before it has gone far, so the dark under the bed can be seen again
/// at once; into the sun, the reflex bridges the way.
const CLOSES_AT_MOST: f32 = 3.0;

var<workgroup> local_histogram: array<atomic<u32>, 64>;

@compute @workgroup_size(16, 16, 1)
fn collect(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(local_invocation_index) index: u32,
) {
    let size = textureDimensions(half_in);
    let pixel = id.xy * STRIDE + 1u;
    if all(pixel < size) {
        let c = textureLoad(half_in, vec2<i32>(pixel), 0).rgb;
        let l = max(luma(c), 1.0e-6);
        let bin = u32(clamp((log2(l) - LOG_MIN) / (LOG_MAX - LOG_MIN), 0.0, 0.9999) * f32(BINS));
        // The lower middle of the picture is where the game happens.
        let away = (vec2<f32>(pixel) + 0.5) / vec2<f32>(size) - vec2<f32>(0.5, 0.66);
        let near = clamp(1.0 - 5.0 * dot(away * vec2<f32>(1.35, 1.0), away * vec2<f32>(1.35, 1.0)), 0.0, 1.0);
        let weight = mix(0.03, 1.0, near * near);
        atomicAdd(&local_histogram[bin], u32(weight * 64.0 + 0.5));
    }
    workgroupBarrier();
    if index < BINS {
        atomicAdd(&histogram[index], atomicLoad(&local_histogram[index]));
    }
}

@compute @workgroup_size(1, 1, 1)
fn resolve() {
    var cumulative: array<u32, 64>;
    var total = 0u;
    for (var i = 0u; i < BINS; i += 1u) {
        total += atomicLoad(&histogram[i]);
        cumulative[i] = total;
        atomicStore(&histogram[i], 0u);
    }
    if total == 0u {
        return;
    }
    let first = f32(total) * IGNORE_DARK;
    let last = f32(total) * (1.0 - IGNORE_BRIGHT);
    let unburnt_share = f32(total) * (1.0 - BURNT);
    var weighted = 0.0;
    var counted = 0.0;
    var below = 0.0;
    var highlight_log = LOG_MIN;
    for (var i = 0u; i < BINS; i += 1u) {
        let upto = f32(cumulative[i]);
        let inside = clamp(upto, first, last) - clamp(below, first, last);
        let step = (LOG_MAX - LOG_MIN) / f32(BINS);
        let start = LOG_MIN + f32(i) * step;
        weighted += inside * (start + 0.5 * step);
        counted += inside;
        if below < unburnt_share && upto >= unburnt_share {
            // Where in the bin the limit lies, so the exposure glides instead of jumping.
            highlight_log = start + step * (unburnt_share - below) / max(upto - below, 1.0);
        }
        below = upto;
    }
    let mean_log = select(LOG_MIN, weighted / counted, counted > 0.0);
    // The eye only follows part of the way: a dark room stays dark.
    let wanted = lens.exposure.w * (log2(TARGET) - mean_log) + lens.exposure.z;
    let unburnt = log2(HIGHLIGHT) - highlight_log;
    let target_ev = clamp(min(wanted, unburnt), lens.exposure.x, lens.exposure.y);

    var used_to = target_ev;
    var reflex = 0.0;
    if exposure_state.ready != 0u && (lens.flags.x & FLAG_CUT) == 0u {
        // Eyes and cameras close quickly and open slowly.
        let before = exposure_state.ev - exposure_state.reflex;
        let rate = select(lens.timing.x, lens.timing.y, target_ev > before);
        used_to = mix(before, target_ev, 1.0 - exp(-rate * lens.timing.z));
        used_to = max(used_to, before - CLOSES_AT_MOST * lens.timing.z);
        let glare = clamp(target_ev - used_to + DAZZLES, -STRONGEST_REFLEX, 0.0);
        let haste = select(REFLEX_OUT, REFLEX_IN, glare < exposure_state.reflex);
        reflex = mix(exposure_state.reflex, glare, 1.0 - exp(-haste * lens.timing.z));
    }
    exposure_state.ev = used_to + reflex;
    exposure_state.reflex = reflex;
    exposure_state.mean_log = mean_log;
    exposure_state.ready = 1u;
}

//! Upscaler pass 1, at internal resolution. For every pixel it finds out
//!
//! * the way back to last frame: its own, or that of the thing in front that begins right beside it;
//! * whether the same thing was seen there, so that its history can be trusted;
//! * what the transparent pass painted over the opaque picture (the reactive mask);
//! * whether it shows a feature thinner than a pixel, which the jitter makes come and go.

import package::upscale::common::{Params, compress, to_ycocg, sanitize, linear_depth, max3, still_before, SKY_DEPTH};

@group(0) @binding(0) var depth_texture: texture_depth_2d;
@group(0) @binding(1) var motion_texture: texture_2d<f32>;
@group(0) @binding(2) var color_texture: texture_2d<f32>;
@group(0) @binding(3) var opaque_texture: texture_2d<f32>;
// What this pass wrote to `out_surface` last frame.
@group(0) @binding(4) var previous_surface_texture: texture_2d<f32>;
// The picture as the accumulation wants it: squeezed, in YCoCg (rgb), and the reactive mask (a).
@group(0) @binding(5) var out_picture: texture_storage_2d<rgba16float, write>;
// Way since last frame as a share of the picture (xy), trust in the history there (z), thin feature (w).
@group(0) @binding(6) var out_path: texture_storage_2d<rgba16float, write>;
// For the next frame: how far away the pixel is (x) and how it moved by itself (yz).
@group(0) @binding(7) var out_surface: texture_storage_2d<rgba16float, write>;
@group(0) @binding(8) var<uniform> params: Params;

/// A relative colour change below this is not the transparent pass but a change of the picture.
const REACTIVE_FLOOR: f32 = 0.12;
const REACTIVE_GAIN: f32 = 2.0;
/// Brightness and colour (0..1, squeezed) within this of the middle pixel count as the same thing.
const RIDGE_SIMILAR: f32 = 0.035;
/// A thin thing is nearer than what is behind it by this share of the distance.
const RIDGE_DEPTH: f32 = 0.02;
/// How much nearer (share of the distance) a neighbour must be to take a pixel along. Less is the
/// surface's own relief: in the pile of a rug every pixel ends at another depth and moves accordingly.
const IN_FRONT: f32 = 0.05;
/// What moves by itself counts as this much nearer than it is. A tyre stands on the floor, there is no
/// distance between the two, and still the pixels of its outline have to go with the tyre.
const MOVING_FIRST: f32 = 0.93;
/// Depth tolerance of the history test for things that stand still, as a share of the depth. The ground
/// right behind a car's bumper is only a tenth farther away: with more tolerance than this, cars drag a
/// ghost of themselves along.
const DEPTH_TOLERANCE: f32 = 0.02;
const DEPTH_FALLOFF: f32 = 0.04;
/// The same for things that move by themselves. How far they were is not known, only that a car comes no
/// more than so many units closer in a frame, or in the distance this share of the depth.
const MOVING_DEPTH_STEP: f32 = 4.0;
const MOVING_DEPTH_SHARE: f32 = 0.08;
/// A pixel stands still if its motion vector is off by no more than this from what the camera alone
/// would do: in pixels, and as a share of the motion, for the vectors are rounded.
const STILL_PIXELS: f32 = 0.3;
const STILL_SHARE: f32 = 0.004;
/// Two pixels whose own movements differ by more than this many pixels show different things.
const SAME_MOVEMENT: f32 = 3.0;
/// A thing that moves by itself at this many pixels a frame gets no help for thin features any more: the
/// detail on it is noise and passes by too fast to be held.
const TOO_FAST_TO_HOLD: f32 = 4.0;

/// What one pixel shows: its distance, its way over the picture since last frame, and the part of that way
/// which is not the camera's doing (zero for everything that stands still).
struct Surface {
    depth: f32,
    motion: vec2<f32>,
    own: vec2<f32>,
}

/// The place in the picture (0..1) whose light a pixel holds.
fn place_of(pixel: vec2<i32>) -> vec2<f32> {
    return (vec2<f32>(pixel) + 0.5 + params.jitter) / params.internal_size;
}

fn surface_at(pixel: vec2<i32>) -> Surface {
    let depth = linear_depth(textureLoad(depth_texture, pixel, 0), params.depth_near);
    let motion = textureLoad(motion_texture, pixel, 0).xy;
    let place = place_of(pixel);
    let own = motion - (place - still_before(params, place, depth).xy);
    let rounding = STILL_PIXELS + STILL_SHARE * length(motion * params.internal_size);
    let stands = length(own * params.internal_size) <= rounding;
    return Surface(depth, motion, select(own, vec2<f32>(0.0), stands));
}

fn moves_by_itself(surface: Surface) -> bool {
    return any(surface.own != vec2<f32>(0.0));
}

/// The distance by which it is decided what is in front.
fn order_of(surface: Surface) -> f32 {
    return surface.depth * select(1.0, MOVING_FIRST, moves_by_itself(surface));
}

/// True when the marked neighbours fill one of the four 2x2 blocks around the middle: then the middle
/// belongs to something at least two pixels wide. Bits follow the 3x3 block row by row.
fn fills_block(bits: u32) -> bool {
    return (bits & 0x00bu) == 0x00bu || (bits & 0x026u) == 0x026u
        || (bits & 0x0c8u) == 0x0c8u || (bits & 0x1a0u) == 0x1a0u;
}

/// How far the history of `surface`, seen at `place`, can be trusted: 1 if it was there last frame, 0 if
/// something else was.
fn trust_in(surface: Surface, place: vec2<f32>) -> f32 {
    // Counted in last frame's pixels, which were jittered in their own way.
    let before = (place - surface.motion) * params.previous_internal_size - 0.5 - params.previous_jitter;
    let inside = all(before > vec2<f32>(-0.5)) && all(before < params.previous_internal_size - 0.5);
    if params.history_valid < 0.5 || !inside { return 0.0; }

    // A thing that stands still was exactly as far away as the camera's movement says. The road comes
    // closer, and what was the bumper's distance a moment ago is the road's now: only this tells them
    // apart. A thing that moves was about as far away as it is now.
    let moves = moves_by_itself(surface);
    let own = surface.own * params.internal_size;
    let resting = still_before(params, place, surface.depth).z;
    let expected = select(resting, surface.depth, moves || surface.depth >= SKY_DEPTH);
    let slack = select(
        surface.depth * DEPTH_TOLERANCE,
        max(MOVING_DEPTH_STEP, surface.depth * MOVING_DEPTH_SHARE),
        moves,
    );

    let last = vec2<i32>(params.previous_internal_size) - vec2<i32>(1);
    let corner = vec2<i32>(floor(before));
    let closest = vec2<i32>(round(before));
    var nearest = 1.0e9;
    var farthest = 0.0;
    for (var i = 0; i < 9; i++) {
        let q = closest + vec2<i32>(i % 3 - 1, i / 3 - 1);
        if any(q < vec2<i32>(0)) || any(q > last) { continue; }
        let seen = textureLoad(previous_surface_texture, q, 0).xyz;
        let seen_own = seen.yz * params.internal_size;
        // The tread of a spinning wheel turns into another direction within a frame, so what moves may
        // change its movement by as much as it moves. What stands still may not.
        let change = select(0.0, max(length(own), length(seen_own)), moves);
        if length(seen_own - own) <= SAME_MOVEMENT + change {
            // Only the four pixels around the place itself say what was there.
            if all(q >= corner) && all(q <= corner + vec2<i32>(1)) {
                nearest = min(nearest, seen.x);
                farthest = max(farthest, seen.x);
            }
        } else if seen.x < surface.depth * (1.0 - IN_FRONT) {
            // Something in front that has gone on since. The colours of its outline are in the history of
            // the pixels beside it: they would stay behind as a second outline on the ground.
            return 0.0;
        }
    }
    let miss = max(max(nearest - expected, expected - farthest) - slack, 0.0);
    return 1.0 - saturate(miss / (surface.depth * DEPTH_FALLOFF));
}

@compute @workgroup_size(8, 8, 1)
fn prepare(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(params.internal_size);
    let p = vec2<i32>(id.xy);
    if any(p >= size) { return; }
    let last = size - vec2<i32>(1);

    let post = sanitize(textureLoad(color_texture, p, 0).rgb);
    let picture = to_ycocg(compress(post));
    let here = surface_at(p);

    var front = here;
    var front_pixel = p;
    var front_order = order_of(here);
    var similar = 0u;
    var level = 0u;
    // By how much the middle stands out above and below everything that is unlike it, in brightness and in
    // both directions of colour. A line that is only another colour than the wall is a line too.
    var above = vec3<f32>(1.0);
    var below = vec3<f32>(1.0);
    for (var i = 0; i < 9; i++) {
        if i == 4 { continue; }
        let q = clamp(p + vec2<i32>(i % 3 - 1, i / 3 - 1), vec2<i32>(0), last);
        let neighbour = surface_at(q);
        let order = order_of(neighbour);
        if order < front_order {
            front = neighbour;
            front_pixel = q;
            front_order = order;
        }
        let color = to_ycocg(compress(sanitize(textureLoad(color_texture, q, 0).rgb)));
        let difference = picture - color;
        if max3(abs(difference)) < RIDGE_SIMILAR {
            similar |= 1u << u32(i);
        } else {
            above = min(above, difference);
            below = min(below, -difference);
        }
        if neighbour.depth - here.depth < here.depth * RIDGE_DEPTH {
            level |= 1u << u32(i);
        }
    }
    // Unlike everywhere means a lone speck: noise, most likely.
    let line = countOneBits(similar) >= 1u && !fills_block(similar);
    let stands_out = max(max3(above), max3(below));
    let thin_bright = select(0.0, saturate(stands_out * 8.0), line);
    let thin_solid = select(0.0, 1.0, !fills_block(level) && countOneBits(level) >= 1u);
    let speed = length(here.own * params.internal_size);
    let hold = select(0.0, 1.0 - speed / TOO_FAST_TO_HOLD, speed < TOO_FAST_TO_HOLD);
    let thin = max(thin_bright, thin_solid) * hold;

    let pre = sanitize(textureLoad(opaque_texture, p, 0).rgb);
    let change = max3(abs(post - pre)) / (max3(post) + 0.02);
    let reactive = saturate((change - REACTIVE_FLOOR) * REACTIVE_GAIN);

    // The pixels of an outline show two things. All of them go with the one in front, also those that
    // happen to hold the ground in this frame: with every jitter it is others.
    if front_order * (1.0 + IN_FRONT) >= order_of(here) {
        front = here;
        front_pixel = p;
    }
    let trust = trust_in(front, place_of(front_pixel));

    textureStore(out_picture, p, vec4<f32>(picture, reactive));
    textureStore(out_path, p, vec4<f32>(front.motion, trust, thin));
    textureStore(out_surface, p, vec4<f32>(here.depth, here.own, 0.0));
}

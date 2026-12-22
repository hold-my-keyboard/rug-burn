// Every shape of the HUD: boxes, rings and distance field tiles (letters and icons).
//
// All lengths are design pixels. Each shape computes `depth`, the distance to its outline, positive
// inside. From that follow the smooth edge, the ink rim around it and any blur.

const KIND_BOX: u32 = 0;
const KIND_ARC: u32 = 1;
const KIND_TILE: u32 = 2;
const KIND_MAP: u32 = 3;

const TAU: f32 = 6.2831853;

struct Sheet {
    // Size of the window in design pixels.
    size: vec2f,
    // Real pixels per design pixel.
    scale: f32,
    padding: f32,
}

// Same layout as `Prim` in mod.rs, where the fields are explained.
struct Prim {
    center: vec2f,
    half_size: vec2f,
    turn: vec2f,
    lean: f32,
    rim: f32,
    shape: vec4f,
    uv: vec4f,
    fill: u32,
    end: u32,
    rim_color: u32,
    kind: u32,
    extra: vec4f,
}

@group(0) @binding(0) var<uniform> sheet: Sheet;
@group(0) @binding(1) var<storage, read> prims: array<Prim>;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var atlas_sampler: sampler;
@group(0) @binding(4) var chart: texture_2d_array<u32>;

// The chart, see chart.rs: texels per unit, floors per texel, and how heights are stored.
const CHART_FINE: f32 = 2.0;
const CHART_FLOORS: i32 = 8;
const CHART_STEPS: f32 = 16.0;
const CHART_BASEMENT: f32 = 1.0;
const RUG: u32 = 1u;
const CLOTH: u32 = 2u;
const TRACK: u32 = 3u;
const RUG_TINT: vec4f = vec4f(0.62, 0.86, 1.25, 1.0);
const CLOTH_TINT: vec4f = vec4f(1.15, 0.75, 0.95, 1.0);
const NOWHERE: f32 = -1000.0;
// Floors this close to the car's height are its own level; from the second number on they are not.
const SAME_LEVEL: vec2f = vec2f(2.5, 9.0);
// A jump in height that gets an outline.
const LEDGE: f32 = 3.0;
// Floors this far below are as dark as it gets.
const DEEP: f32 = 90.0;

struct Ink {
    @builtin(position) position: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) index: u32,
    @location(2) @interpolate(flat) fill: vec4f,
    @location(3) @interpolate(flat) end: vec4f,
    @location(4) @interpolate(flat) rim: vec4f,
}

// Depth, and where between its two colours the shape is.
struct Field {
    depth: f32,
    blend: f32,
}

fn linear_color(packed: u32) -> vec4f {
    let color = unpack4x8unorm(packed);
    let low = color.rgb / 12.92;
    let high = pow((color.rgb + 0.055) / 1.055, vec3f(2.4));
    return vec4f(select(high, low, color.rgb <= vec3f(0.04045)), color.a);
}

@vertex
fn vertex(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Ink {
    var corners = array(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
        vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    );
    let prim = prims[index];
    // Room for the rim and the smooth edge. Tiles bring theirs along.
    let margin = prim.rim + 1.0 / sheet.scale;
    var reach = prim.half_size;
    if prim.kind != KIND_TILE {
        reach += margin;
        reach.x += abs(prim.lean) * reach.y;
    }
    let local = corners[vertex] * reach;
    // A map turns inside its frame, not with it.
    let turn = select(prim.turn, vec2f(1.0, 0.0), prim.kind == KIND_MAP);
    let turned = vec2f(
        local.x * turn.x - local.y * turn.y,
        local.x * turn.y + local.y * turn.x,
    );
    let at = (prim.center + turned) / sheet.size;

    var out: Ink;
    out.position = vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
    out.local = local;
    out.index = index;
    out.fill = linear_color(prim.fill);
    out.end = linear_color(prim.end);
    out.rim = linear_color(prim.rim_color);
    return out;
}

fn box_depth(p: vec2f, half_size: vec2f, corner: f32) -> f32 {
    let q = abs(p) - half_size + corner;
    return corner - length(max(q, vec2f(0.0))) - min(max(q.x, q.y), 0.0);
}

// A box that may lean to the right, may be cut into cells, and may be shown only in part.
fn box_field(prim: Prim, local: vec2f, pixel: f32) -> Field {
    let steep = 1.0 / sqrt(1.0 + prim.lean * prim.lean);
    let p = vec2f(local.x + prim.lean * local.y, local.y);
    var half_size = prim.half_size;
    var middle = 0.0;
    let cells = prim.extra.x;
    if cells > 0.0 {
        let gap = prim.extra.y;
        let pitch = (2.0 * half_size.x + gap) / cells;
        let cell = clamp(floor((p.x + half_size.x + gap * 0.5) / pitch), 0.0, cells - 1.0);
        middle = (cell + 0.5) * pitch - gap * 0.5 - half_size.x;
        half_size.x = (pitch - gap) * 0.5;
    }
    let corner = min(prim.shape.x, min(half_size.x * steep, half_size.y));
    var field: Field;
    field.depth = box_depth(
        vec2f((p.x - middle) * steep, p.y),
        vec2f(half_size.x * steep, half_size.y),
        corner,
    );
    let share = prim.extra.z;
    if share < 1.0 {
        let end = prim.half_size.x * (2.0 * share - 1.0);
        field.depth = min(field.depth, (end - p.x) * steep);
    }
    let stripe = prim.shape.y;
    if stripe > 0.0 {
        let along = (local.x + local.y) * 0.70710678 / (2.0 * stripe) + prim.shape.z;
        let wave = abs(fract(along) - 0.5) - 0.25;
        field.blend = clamp(wave * 2.0 * stripe / pixel + 0.5, 0.0, 1.0);
    } else {
        field.blend = clamp(p.y / (2.0 * half_size.y) + 0.5, 0.0, 1.0);
    }
    return field;
}

// Part of a ring: a box in polar coordinates.
fn arc_field(prim: Prim, local: vec2f) -> Field {
    let radius = prim.shape.x;
    let half_width = prim.shape.y;
    let sweep = prim.shape.w;
    let distance = length(local);
    let across = distance - radius;
    // Angle from the start of the arc; it jumps opposite the arc's middle.
    let from_middle = atan2(local.x, -local.y) - prim.shape.z - sweep * 0.5;
    let along = from_middle - TAU * round(from_middle / TAU) + sweep * 0.5;
    let full = prim.uv.x;
    let cells = prim.extra.x;
    var field: Field;
    field.blend = clamp(along / full, 0.0, 1.0);
    if cells < 1.0 && sweep > TAU - 0.001 {
        field.depth = half_width - abs(across);
        return field;
    }
    var from_angle = 0.0;
    var to_angle = sweep;
    if cells > 0.0 {
        let pitch = full / cells;
        let gap = prim.extra.y / radius;
        let last = max(ceil(sweep / pitch - 0.001) - 1.0, 0.0);
        let cell = clamp(floor(along / pitch), 0.0, last);
        from_angle = cell * pitch + gap * 0.5;
        to_angle = min((cell + 1.0) * pitch - gap * 0.5, sweep);
    }
    let half_size = vec2f((to_angle - from_angle) * 0.5 * distance, half_width);
    let p = vec2f((along - (from_angle + to_angle) * 0.5) * distance, across);
    field.depth = box_depth(p, half_size, min(prim.extra.z, half_width));
    return field;
}

fn tile_field(prim: Prim, local: vec2f) -> Field {
    let place = local / prim.half_size * 0.5 + 0.5;
    // Half a texel inside, or the filter mixes in whatever lies next to the tile.
    let texel = clamp(mix(prim.uv.xy, prim.uv.zw, place), prim.uv.xy + 0.5, prim.uv.zw - 0.5);
    let size = vec2f(textureDimensions(atlas));
    var field: Field;
    field.depth = textureSampleLevel(atlas, atlas_sampler, texel / size, 0.0).r * prim.shape.x;
    field.blend = place.y;
    return field;
}

// What a car at this height sees of one spot of the room.
struct Spot {
    // The highest floor that is not over its head.
    height: f32,
    ground: u32,
    // There is another floor above, and what it is made of.
    covered: bool,
    cover: u32,
}

fn spot_at(place: vec2f, corner: vec2f, limit: f32) -> Spot {
    var spot = Spot(NOWHERE, 0u, false, 0u);
    let texel = vec2i(floor((place - corner) * CHART_FINE));
    if any(texel < vec2i(0)) || any(texel >= vec2i(textureDimensions(chart))) {
        return spot;
    }
    for (var floor = 0; floor < CHART_FLOORS; floor++) {
        let value = textureLoad(chart, texel, floor, 0).r;
        if value == 0u {
            break;
        }
        let height = f32(value >> 4u) / CHART_STEPS - CHART_BASEMENT;
        if height <= limit {
            spot.height = height;
            spot.ground = value & 15u;
            break;
        }
        spot.covered = true;
        spot.cover = value & 15u;
    }
    return spot;
}

// The arena around the car, cut open above its head. `turn` is the direction that points up,
// `shape` the middle, the zoom and the radius, `uv` the height of the car, the height of the cut and
// the corner of the chart, `extra` the capture zone.
fn map_color(prim: Prim, local: vec2f, own: vec4f, low: vec4f, zone: vec4f, pixel: f32) -> vec4f {
    let ahead = prim.turn;
    let zoom = prim.shape.z;
    let feet = prim.uv.x;
    // Half a texel or two thirds of a pixel, whichever is more: that smooths the steps.
    let reach = max(0.5 / CHART_FINE, 0.66 * pixel * zoom);
    var offsets = array(
        vec2f(0.0), vec2f(0.38, 0.92), vec2f(-0.92, 0.38), vec2f(-0.38, -0.92), vec2f(0.92, -0.38),
    );
    var sum = vec4f(0.0);
    var lowest = 1.0e9;
    var highest = -1.0e9;
    var nearest = 1.0e9;
    let middle = prim.shape.xy + vec2f(-ahead.y, ahead.x) * local.x * zoom - ahead * local.y * zoom;
    for (var i = 0; i < 5; i++) {
        let spot = spot_at(middle + offsets[i] * reach, prim.uv.zw, prim.uv.y);
        lowest = min(lowest, spot.height);
        highest = max(highest, spot.height);
        var color = vec4f(0.0);
        if spot.height > NOWHERE {
            let below = feet - spot.height;
            nearest = min(nearest, abs(below));
            let level = 1.0 - smoothstep(SAME_LEVEL.x, SAME_LEVEL.y, abs(below));
            let depth = sqrt(clamp(below / DEEP, 0.0, 1.0));
            color = mix(low * (1.0 - 0.6 * depth), own, level);
            // The rug and everything soft tell places apart, quietly.
            color *= select(vec4f(1.0), RUG_TINT, spot.ground == RUG);
            color *= select(vec4f(1.0), CLOTH_TINT, spot.ground == CLOTH);
            if spot.ground == TRACK {
                color = mix(color, vec4f(0.85, 0.22, 0.02, 1.0), 0.35 + 0.4 * level);
            }
            color.a = 1.0;
        }
        if spot.covered {
            // The track overhead stays in sight, everything else throws a shadow.
            if spot.cover == TRACK {
                color = mix(color, vec4f(0.85, 0.22, 0.02, 1.0), 0.42);
            } else {
                color = vec4f(color.rgb * 0.62, color.a);
            }
        }
        sum += color / 5.0;
    }
    // Outlines where the level ends, strong ones only around the car's own.
    let ledge = smoothstep(LEDGE, LEDGE * 1.6, highest - lowest);
    let own_level = 1.0 - smoothstep(SAME_LEVEL.x, SAME_LEVEL.y, nearest);
    sum = mix(sum, vec4f(1.0, 0.87, 0.63, 1.0), ledge * mix(0.1, 0.62, own_level));
    if prim.extra.z > 0.0 {
        let away = (prim.extra.z - distance(middle, prim.extra.xy)) / zoom;
        let inside = clamp(away / pixel + 0.5, 0.0, 1.0);
        let ring = clamp((2.0 - abs(away - 2.0)) / pixel + 0.5, 0.0, 1.0);
        sum = mix(sum, vec4f(zone.rgb, 1.0), max(inside * 0.32, ring) * zone.a);
    }
    return sum;
}

fn cover(depth: f32, pixel: f32) -> f32 {
    return clamp(depth / pixel + 0.5, 0.0, 1.0);
}

@fragment
fn fragment(in: Ink) -> @location(0) vec4f {
    let prim = prims[in.index];
    let pixel = 1.0 / sheet.scale;
    if prim.kind == KIND_MAP {
        let edge = clamp((prim.shape.w - length(in.local)) / pixel + 0.5, 0.0, 1.0);
        let color = map_color(prim, in.local, in.fill, in.end, in.rim, pixel);
        // `fill` carries how opaque the whole map is.
        let alpha = color.a * edge * in.fill.a;
        return vec4f(color.rgb * alpha, alpha);
    }
    var field: Field;
    switch prim.kind {
        case KIND_ARC: { field = arc_field(prim, in.local); }
        case KIND_TILE: { field = tile_field(prim, in.local); }
        default: { field = box_field(prim, in.local, pixel); }
    }
    let inside = cover(field.depth, pixel);
    var rim = 0.0;
    if prim.rim > 0.0 {
        rim = cover(field.depth + prim.rim, pixel) - inside;
    }
    let paint = mix(in.fill, in.end, field.blend);
    // Premultiplied: the rim lies around the shape, never behind it.
    let alpha = paint.a * inside + in.rim.a * rim;
    return vec4f(paint.rgb * paint.a * inside + in.rim.rgb * in.rim.a * rim, alpha);
}

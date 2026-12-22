// Which lights matter where. The space around the camera is divided into cells; every frame each
// cell gets a short list: the lights that could be strongest there, and a few random ones out of the
// rest. Pixels, bounces and the world cache then compare only those for their exact spot and
// surface, and aim one ray at one of them.
//
// Four grids of 16 x 16 x 16 cells, each three times as coarse as the one before, around the camera.

import package::realtime::bindings::{LightCell, light_grid, NO_LIGHT, STRONG_LIGHTS, view, WEAK_LIGHTS};
import package::realtime::random::{seed};
import package::scene::bindings::lights;
import package::scene::brdf::{Shading, Split};
import package::scene::lights::{light_importance, light_reach, receive, sample_light};
import package::scene::random::{next_u32, random_1, random_3};

enable wgpu_ray_query;

/// Keep in sync with `prepare.rs`.
const CASCADES = 4u;
const CELLS_PER_SIDE = 16u;
/// Edge of a cell of the finest grid.
const FINEST_CELL = 5.0;
const CASCADE_STEP = 3.0;

fn cell_size(cascade: u32) -> f32 {
    return FINEST_CELL * pow(CASCADE_STEP, f32(cascade));
}

/// Lowest corner of a grid. It moves in whole cells, so cells keep their place in the world.
fn grid_corner(cascade: u32) -> vec3<f32> {
    let size = cell_size(cascade);
    return (floor(view.world_position / size) - f32(CELLS_PER_SIDE / 2u)) * size;
}

@compute @workgroup_size(64, 1, 1)
fn build_light_grid(@builtin(global_invocation_id) id: vec3<u32>) {
    let cells = CELLS_PER_SIDE * CELLS_PER_SIDE * CELLS_PER_SIDE;
    let index = id.x + id.y * 64u * 256u;
    if index >= cells * CASCADES { return; }
    let cascade = index / cells;
    let in_grid = index % cells;
    let coordinates = vec3(in_grid % CELLS_PER_SIDE, (in_grid / CELLS_PER_SIDE) % CELLS_PER_SIDE, in_grid / (CELLS_PER_SIDE * CELLS_PER_SIDE));
    let size = cell_size(cascade);
    let center = grid_corner(cascade) + (vec3<f32>(coordinates) + 0.5) * size;
    // The diagonal of the cell: half of it to its corners, half for the dither of the lookup.
    let margin = 1.732 * size;

    var cell: LightCell;
    var strong_reach: array<f32, STRONG_LIGHTS>;
    for (var i = 0u; i < STRONG_LIGHTS; i++) { cell.strong[i] = NO_LIGHT; }
    for (var i = 0u; i < WEAK_LIGHTS; i++) { cell.weak[i] = NO_LIGHT; }
    var weakest = 0u;
    var sum = 0.0;
    for (var i = 0u; i < lights.light_count; i++) {
        let reach = light_reach(lights.list[i], center, margin);
        sum += reach;
        if reach <= strong_reach[weakest] { continue; }
        cell.strong[weakest] = i;
        strong_reach[weakest] = reach;
        for (var j = 0u; j < STRONG_LIGHTS; j++) {
            if strong_reach[j] < strong_reach[weakest] { weakest = j; }
        }
    }

    // The rest share the slots in proportion to their strength. The marks are spread evenly over
    // the running sum, so a light that deserves a slot gets one.
    var weak_sum = sum;
    for (var i = 0u; i < STRONG_LIGHTS; i++) { weak_sum -= strong_reach[i]; }
    if lights.light_count > STRONG_LIGHTS && weak_sum > sum * 1e-5 {
        var rng = seed(index);
        let step = weak_sum / f32(WEAK_LIGHTS);
        var mark = random_1(&rng) * step;
        var slot = 0u;
        var running = 0.0;
        for (var i = 0u; i < lights.light_count; i++) {
            let reach = light_reach(lights.list[i], center, margin);
            if reach <= 0.0 || is_strong(&cell, i) { continue; }
            running += reach;
            while slot < WEAK_LIGHTS && mark < running {
                cell.weak[slot] = i;
                cell.weak_weight[slot] = step / reach;
                slot++;
                mark += step;
            }
        }
    }
    light_grid[index] = cell;
}

fn is_strong(cell: ptr<function, LightCell>, light: u32) -> bool {
    for (var i = 0u; i < STRONG_LIGHTS; i++) {
        if (*cell).strong[i] == light { return true; }
    }
    return false;
}

/// The cell for a point, with a dither as wide as a cell: borders between cells and the random picks
/// of a cell turn into fine noise.
fn find_cell(position: vec3<f32>, rng: ptr<function, u32>) -> u32 {
    let cells = CELLS_PER_SIDE * CELLS_PER_SIDE * CELLS_PER_SIDE;
    let dither = random_3(rng) - 0.5;
    var cascade = 0u;
    var at = vec3(0.0);
    for (; cascade < CASCADES; cascade++) {
        at = (position - grid_corner(cascade)) / cell_size(cascade) + dither;
        if all(at >= vec3(0.0)) && all(at < vec3(f32(CELLS_PER_SIDE))) { break; }
    }
    cascade = min(cascade, CASCADES - 1u);
    let c = vec3<u32>(clamp(at, vec3(0.0), vec3(f32(CELLS_PER_SIDE - 1u))));
    return cascade * cells + c.x + (c.y + c.z * CELLS_PER_SIDE) * CELLS_PER_SIDE;
}

/// A light a pixel considers, and how many lights it stands for.
struct Candidate {
    light: u32,
    weight: f32,
}

/// How many of the weak lights of a cell one pixel looks at.
const WEAK_LOOKS = 4u;

fn candidate(cell: u32, index: u32, first_weak: u32) -> Candidate {
    if index < STRONG_LIGHTS { return Candidate(light_grid[cell].strong[index], 1.0); }
    // Slots far apart hold different lights.
    let slot = (first_weak + (index - STRONG_LIGHTS) * (WEAK_LIGHTS / WEAK_LOOKS)) % WEAK_LIGHTS;
    return Candidate(light_grid[cell].weak[slot], light_grid[cell].weak_weight[slot] * f32(WEAK_LIGHTS / WEAK_LOOKS));
}

/// Light of everything but the sun at a surface, from one shadow ray. `pick` chooses the light,
/// `point` the spot on it.
fn receive_one_light(shading: Shading, position: vec3<f32>, offset: f32, pick: f32, point: vec3<f32>, rng: ptr<function, u32>) -> Split {
    let nothing = Split(vec3(0.0), vec3(0.0));
    let cell = find_cell(position, rng);
    let first_weak = next_u32(rng) % WEAK_LIGHTS;
    var importance: array<f32, STRONG_LIGHTS + WEAK_LOOKS>;
    var sum = 0.0;
    for (var i = 0u; i < STRONG_LIGHTS + WEAK_LOOKS; i++) {
        let considered = candidate(cell, i, first_weak);
        if considered.light == NO_LIGHT { continue; }
        importance[i] = light_importance(lights.list[considered.light], shading, position) * considered.weight;
        sum += importance[i];
    }
    if sum <= 0.0 { return nothing; }

    var left = pick * sum;
    var chosen = 0u;
    for (var i = 0u; i < STRONG_LIGHTS + WEAK_LOOKS; i++) {
        if importance[i] <= 0.0 { continue; }
        chosen = i;
        left -= importance[i];
        if left < 0.0 { break; }
    }
    let winner = candidate(cell, chosen, first_weak);
    let light = receive(shading, position, offset, sample_light(lights.list[winner.light], position, point));
    let factor = winner.weight * sum / importance[chosen];
    return Split(light.diffuse * factor, light.specular * factor);
}

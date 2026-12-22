//! The light at every place in the room: a grid of points that each know how much light arrives
//! from six directions (ambient cubes), solved by letting rays bounce.

use super::patches;
use super::trace::{BakeScene, Tracer, mix, parallel, sphere_directions, unit};
use bevy::math::{Quat, UVec3, Vec3};

/// The six faces of an ambient cube.
pub const FACES: [Vec3; 6] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::Z,
    Vec3::NEG_Z,
];

/// Rays per point and round. The rounds add up: the last ones are averaged.
const RAYS: usize = 96;
/// Each round adds one bounce. Light walls need many: they send back three quarters of the light.
const ROUNDS: usize = 8;
/// How often neighbours are blended at the end.
const SMOOTHING: usize = 3;
/// How far a point looks along the axes to know what it can see, in cells.
pub const REACH_CELLS: f32 = 2.5;
/// A point whose rays mostly see the backs of surfaces is inside something.
const INSIDE_SHARE: f32 = 0.35;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightVolume {
    /// Corner of the grid; points sit in the middle of their cells.
    pub min: Vec3,
    pub cell: Vec3,
    pub size: UVec3,
    /// Light arriving on a surface that faces each way, divided by pi, in nits.
    pub light: Vec<[Vec3; 6]>,
    /// Free distance along each axis, 255 is [`REACH_CELLS`] cells.
    pub reach: Vec<[u8; 6]>,
    /// Points inside walls and furniture.
    pub solid: Vec<bool>,
}

impl LightVolume {
    pub fn new(min: Vec3, max: Vec3, cell: f32) -> Self {
        let extent = (max - min).max(Vec3::splat(cell));
        let size = (extent / cell).round().max(Vec3::splat(2.0)).as_uvec3();
        let count = (size.x * size.y * size.z) as usize;
        Self {
            min,
            cell: extent / size.as_vec3(),
            size,
            light: vec![[Vec3::ZERO; 6]; count],
            reach: vec![[255; 6]; count],
            solid: vec![false; count],
        }
    }

    pub fn index(&self, c: UVec3) -> usize {
        (c.x + self.size.x * (c.y + self.size.y * c.z)) as usize
    }

    pub fn coordinate(&self, index: usize) -> UVec3 {
        let i = index as u32;
        UVec3::new(
            i % self.size.x,
            i / self.size.x % self.size.y,
            i / (self.size.x * self.size.y),
        )
    }

    pub fn center(&self, c: UVec3) -> Vec3 {
        self.min + (c.as_vec3() + 0.5) * self.cell
    }

    /// Light on a surface at `position` that faces `normal`, divided by pi.
    pub fn sample(&self, position: Vec3, normal: Vec3) -> Vec3 {
        // Half a cell in front of the surface, so points behind it count less.
        let at = (position + normal * self.cell * 0.5 - self.min) / self.cell - 0.5;
        let base = at.floor();
        let part = at - base;
        let last = self.size.as_vec3() - 1.0;
        let mut sum = Vec3::ZERO;
        let mut total = 0.0;
        for i in 0..8u32 {
            let corner = Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2 & 1) as f32);
            let weight = (1.0 - corner - part).abs().element_product().max(1e-4);
            let c = (base + corner).clamp(Vec3::ZERO, last).as_uvec3();
            let index = self.index(c);
            // Solid points hold borrowed light; they only count when nothing else is near.
            let weight = if self.solid[index] {
                weight * 1e-3
            } else {
                weight
            };
            sum += cube(&self.light[index], normal) * weight;
            total += weight;
        }
        sum / total
    }
}

/// An ambient cube seen by a surface that faces `normal`.
pub fn cube(faces: &[Vec3; 6], normal: Vec3) -> Vec3 {
    let share = normal * normal;
    let pick = |axis: usize, value: f32| faces[axis * 2 + usize::from(value < 0.0)];
    pick(0, normal.x) * share.x + pick(1, normal.y) * share.y + pick(2, normal.z) * share.z
}

/// Light a ray brings back: `as_seen` everything, with the sun on the floor and glowing things,
/// otherwise only what the [`patches`] do not cover already.
pub fn outgoing(
    tracer: &Tracer,
    volume: &LightVolume,
    from: Vec3,
    direction: Vec3,
    as_seen: bool,
) -> Vec3 {
    let window = tracer.window(from, direction);
    let end = window.map_or(5000.0, |(distance, _)| distance);
    let Some(hit) = tracer.nearest(from, direction, end) else {
        // The patches bring the light of the windows.
        return if as_seen || window.is_none() {
            tracer.outdoors(window.map(|(_, w)| w), direction)
        } else {
            Vec3::ZERO
        };
    };
    if hit.from_inside {
        return Vec3::ZERO;
    }
    let straight = if as_seen {
        tracer.direct(hit.position, hit.normal)
    } else {
        tracer.lamps_by_chance(hit.position, hit.normal)
    };
    let light = hit.surface.albedo * (straight + volume.sample(hit.position, hit.normal));
    if as_seen {
        light + hit.surface.emission
    } else {
        light
    }
}

/// Lets light bounce until it has settled.
pub fn solve(scene: &BakeScene, tracer: &Tracer, cell: f32) -> LightVolume {
    let mut volume = LightVolume::new(scene.min, scene.max, cell);
    let directions = sphere_directions(RAYS);
    let row = volume.size.x as usize;
    let rows = volume.light.len() / row;

    // What every point can see. Points inside solids get no rays.
    let reach = REACH_CELLS * volume.cell.max_element();
    let looked: Vec<Vec<([u8; 6], bool)>> = parallel(rows, |r| {
        (0..row)
            .map(|x| {
                let index = r * row + x;
                let at = volume.center(volume.coordinate(index));
                let mut free = [255u8; 6];
                let mut backs = 0;
                for (face, free) in FACES.iter().zip(&mut free) {
                    if let Some(hit) = tracer.nearest(at, *face, 5000.0) {
                        backs += usize::from(hit.from_inside);
                        *free = (hit.distance / reach * 255.0).min(255.0) as u8;
                    }
                }
                let turn = turn(index as u32, 77);
                for direction in directions.iter().step_by(4) {
                    let hit = tracer.nearest(at, turn * *direction, 5000.0);
                    backs += usize::from(hit.is_some_and(|h| h.from_inside));
                }
                let rays = FACES.len() + directions.len().div_ceil(4);
                (free, backs as f32 > INSIDE_SHARE * rays as f32)
            })
            .collect()
    });
    for (index, (free, solid)) in looked.into_iter().flatten().enumerate() {
        volume.reach[index] = free;
        volume.solid[index] = solid;
    }

    // Straight from the bright spots, the same for every round.
    let free: Vec<Vec3> = (0..volume.light.len())
        .filter(|&i| !volume.solid[i])
        .map(|i| volume.center(volume.coordinate(i)))
        .collect();
    let bright = patches::find(scene, tracer, &free);
    let straight: Vec<Vec<[Vec3; 6]>> = parallel(rows, |r| {
        (0..row)
            .map(|x| {
                let index = r * row + x;
                let mut faces = [Vec3::ZERO; 6];
                if volume.solid[index] {
                    return faces;
                }
                let at = volume.center(volume.coordinate(index));
                for (direction, distance, light) in bright.iter().filter_map(|p| p.reaching(at)) {
                    if light.max_element() > 0.0 && tracer.clear(at, direction, distance - 0.05) {
                        for (face, sum) in FACES.iter().zip(&mut faces) {
                            *sum += light * face.dot(direction).max(0.0);
                        }
                    }
                }
                faces
            })
            .collect()
    });
    let straight = straight.concat();
    volume.light.clone_from(&straight);
    spread_into_solids(&mut volume);

    for round in 0..ROUNDS {
        let before = &volume;
        let next: Vec<Vec<[Vec3; 6]>> = parallel(rows, |r| {
            (0..row)
                .map(|x| {
                    let index = r * row + x;
                    let mut faces = [Vec3::ZERO; 6];
                    if before.solid[index] {
                        return faces;
                    }
                    let at = before.center(before.coordinate(index));
                    let turn = turn(index as u32, round as u32);
                    for direction in &directions {
                        let direction = turn * *direction;
                        let light = outgoing(tracer, before, at, direction, false);
                        for (face, sum) in FACES.iter().zip(&mut faces) {
                            *sum += light * face.dot(direction).max(0.0);
                        }
                    }
                    std::array::from_fn(|f| straight[index][f] + faces[f] * 4.0 / RAYS as f32)
                })
                .collect()
        });
        // The last rounds add little light: averaging them takes out noise.
        let keep = if round >= ROUNDS - 3 { 0.4 } else { 0.0 };
        for (old, new) in volume.light.iter_mut().zip(next.into_iter().flatten()) {
            for (old, new) in old.iter_mut().zip(new) {
                *old = *old * keep + new * (1.0 - keep);
            }
        }
        spread_into_solids(&mut volume);
    }
    for _ in 0..SMOOTHING {
        smooth(&mut volume);
    }
    spread_into_solids(&mut volume);
    volume
}

/// A random rotation that depends on nothing but the point and the round.
fn turn(index: u32, round: u32) -> Quat {
    let seed = mix(index ^ mix(round.wrapping_add(1)));
    let axis = Vec3::new(
        unit(seed) - 0.5,
        unit(seed.wrapping_add(1)) - 0.5,
        unit(seed.wrapping_add(2)) - 0.5,
    );
    Quat::from_axis_angle(
        axis.try_normalize().unwrap_or(Vec3::Y),
        unit(seed.wrapping_add(3)) * std::f32::consts::TAU,
    )
}

fn neighbours(volume: &LightVolume, index: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
    let c = volume.coordinate(index).as_ivec3();
    let last = volume.size.as_ivec3() - 1;
    FACES.iter().enumerate().filter_map(move |(face, step)| {
        let n = c + step.as_ivec3();
        (n.cmpge(bevy::math::IVec3::ZERO).all() && n.cmple(last).all())
            .then(|| (face, volume.index(n.as_uvec3())))
    })
}

/// Points inside walls borrow light from the nearest free points, so blending with them (which
/// texture filtering does) does not draw dark seams along every surface.
fn spread_into_solids(volume: &mut LightVolume) {
    let mut known: Vec<bool> = volume.solid.iter().map(|s| !s).collect();
    for _ in 0..3 {
        let mut filled = Vec::new();
        for index in 0..known.len() {
            if known[index] {
                continue;
            }
            let mut sum = [Vec3::ZERO; 6];
            let mut count = 0.0;
            for (_, near) in neighbours(volume, index) {
                if known[near] {
                    for (sum, light) in sum.iter_mut().zip(&volume.light[near]) {
                        *sum += *light;
                    }
                    count += 1.0;
                }
            }
            if count > 0.0 {
                filled.push((index, sum.map(|s| s / count)));
            }
        }
        if filled.is_empty() {
            return;
        }
        for (index, light) in filled {
            volume.light[index] = light;
            known[index] = true;
        }
    }
}

/// Blends every point with the neighbours it can see: takes out what is left of the ray noise
/// without letting light through walls.
fn smooth(volume: &mut LightVolume) {
    let one_cell = (255.0 / REACH_CELLS) as u8;
    let smoothed: Vec<[Vec3; 6]> = (0..volume.light.len())
        .map(|index| {
            let mut sum = volume.light[index].map(|l| l * 2.0);
            let mut total = 2.0;
            if !volume.solid[index] {
                for (face, near) in neighbours(volume, index) {
                    if volume.reach[index][face] > one_cell && !volume.solid[near] {
                        for (sum, light) in sum.iter_mut().zip(&volume.light[near]) {
                            *sum += *light;
                        }
                        total += 1.0;
                    }
                }
            }
            sum.map(|s| s / total)
        })
        .collect();
    volume.light = smoothed;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::bake::trace::{BakeLamp, BakeSurface};

    /// A closed box of one colour seen from inside, 40 units wide.
    fn box_room(albedo: f32, emission: f32) -> BakeScene {
        let (lo, hi) = (Vec3::splat(-20.0), Vec3::splat(20.0));
        let mut triangles = Vec::new();
        for axis in 0..3 {
            for side in [lo[axis], hi[axis]] {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let corner = |a: f32, b: f32| {
                    let mut p = Vec3::ZERO;
                    p[axis] = side;
                    p[u] = a;
                    p[v] = b;
                    p
                };
                let quad = [
                    corner(-20.0, -20.0),
                    corner(20.0, -20.0),
                    corner(20.0, 20.0),
                    corner(-20.0, 20.0),
                ];
                // Facing inwards.
                if side < 0.0 {
                    triangles.push([quad[0], quad[1], quad[2]]);
                    triangles.push([quad[0], quad[2], quad[3]]);
                } else {
                    triangles.push([quad[2], quad[1], quad[0]]);
                    triangles.push([quad[3], quad[2], quad[0]]);
                }
            }
        }
        BakeScene {
            surface_of: vec![0; triangles.len()],
            triangles,
            surfaces: vec![BakeSurface {
                albedo: Vec3::splat(albedo),
                emission: Vec3::splat(emission),
                lights_room: true,
            }],
            min: lo,
            max: hi,
            ..Default::default()
        }
    }

    #[test]
    fn a_glowing_closed_room_reaches_the_known_brightness() {
        // In a closed room whose walls all glow with E and reflect a, light settles at E / (1 - a).
        let scene = box_room(0.5, 100.0);
        let volume = solve(&scene, &Tracer::new(&scene), 10.0);
        let middle = volume.sample(Vec3::ZERO, Vec3::Y).x;
        assert!((190.0..206.0).contains(&middle), "{middle}");
        assert!(volume.solid.iter().all(|s| !s));
    }

    #[test]
    fn a_wall_keeps_light_out_and_solids_are_found() {
        // A lamp on one side of a thick wall through the middle of the room.
        let mut scene = box_room(0.0, 0.0);
        let wall = box_room(0.0, 0.0);
        for t in &wall.triangles {
            // Turned inside out it is a solid block, thin in x.
            scene
                .triangles
                .push([t[0], t[2], t[1]].map(|p| p * Vec3::new(0.3, 1.0, 1.0)));
            scene.surface_of.push(0);
        }
        scene.surfaces[0].albedo = Vec3::splat(0.6);
        scene.lamps.push(BakeLamp {
            position: Vec3::new(-14.0, 0.0, 0.0),
            intensity: Vec3::splat(20_000.0),
            range: 200.0,
            cone: None,
        });
        let volume = solve(&scene, &Tracer::new(&scene), 5.0);
        let lit = volume.sample(Vec3::new(-16.0, 0.0, 0.0), Vec3::Y).x;
        let dark = volume.sample(Vec3::new(16.0, 0.0, 0.0), Vec3::Y).x;
        assert!(lit > 1.0, "{lit}");
        assert!(dark < lit * 0.01, "light leaked: {dark} of {lit}");
        assert!(volume.solid.iter().any(|s| *s), "the wall is solid inside");
    }

    #[test]
    fn a_cube_gives_back_the_light_of_the_side_it_faces() {
        let mut faces = [Vec3::ZERO; 6];
        faces[2] = Vec3::ONE;
        assert_eq!(cube(&faces, Vec3::Y), Vec3::ONE);
        assert_eq!(cube(&faces, Vec3::NEG_Y), Vec3::ZERO);
        let slanted = cube(&faces, Vec3::new(0.0, 0.8, 0.6));
        assert!((slanted.x - 0.64).abs() < 1e-5);
    }
}

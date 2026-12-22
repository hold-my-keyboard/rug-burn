//! A patch of sun on the rug and the sky behind the blinds light a room more than everything else
//! together, but they are small: rays in random directions rarely find them, and the light they
//! give would be blotchy. So they are cut into pieces, and every point of the grid asks each piece
//! directly.

use super::trace::{BakeScene, BakeWindow, Tracer, mix, parallel, unit};
use bevy::math::Vec3;

/// A small piece of a bright surface.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub position: Vec3,
    pub normal: Vec3,
    /// Light it sends out in front, in nits.
    pub light: Vec3,
    pub area: f32,
    /// A piece of this window: the light is that of the sky behind it.
    pub window: Option<BakeWindow>,
}

/// Pieces of a window along each edge. Enough to see through the gaps of a blind.
const WINDOW_GRID: usize = 12;
/// Pieces per kind of light at most.
const PATCHES: usize = 384;
/// Candidates on glowing surfaces before the hidden ones are thrown out.
const GLOW_CANDIDATES: usize = 6144;
/// Sun rays per edge of the square that covers the room.
const SUN_GRID: usize = 256;
/// Places that vote on whether a piece can be seen at all.
const WITNESSES: usize = 96;
/// Off the surface, so a piece does not hide behind itself.
const LIFT: f32 = 0.05;

impl Patch {
    /// Light that arrives at `at` from this piece, without looking for things in between: the
    /// direction towards it, and light times solid angle over pi.
    pub fn reaching(&self, at: Vec3) -> Option<(Vec3, f32, Vec3)> {
        let to_patch = self.position + self.normal * LIFT - at;
        let squared = to_patch.length_squared().max(1e-4);
        let distance = squared.sqrt();
        let direction = to_patch / distance;
        let facing = -direction.dot(self.normal);
        if facing <= 0.0 {
            return None;
        }
        // Like a small disk: right from far away, and never more than a full half circle.
        let angle = self.area * facing / (squared + self.area / std::f32::consts::PI);
        let light = self.window.map_or(self.light, |w| w.sky(direction));
        Some((direction, distance, light * angle / std::f32::consts::PI))
    }
}

/// All pieces that somebody in the room can see. `free` are places in the open.
pub fn find(scene: &BakeScene, tracer: &Tracer, free: &[Vec3]) -> Vec<Patch> {
    let witnesses: Vec<Vec3> = (0..WITNESSES.min(free.len()))
        .map(|i| free[mix(i as u32 + 11) as usize % free.len()])
        .collect();
    let mut patches = thin_out(glowing(scene), tracer, &witnesses);
    patches.extend(tracer.windows.iter().flat_map(sky_of));
    patches.extend(thin_out(sunlit(scene, tracer), tracer, &witnesses));
    patches
}

/// A window cut into pieces, one at a random place in each.
fn sky_of(window: &BakeWindow) -> impl Iterator<Item = Patch> {
    let window = *window;
    let step = 2.0 / WINDOW_GRID as f32;
    let area = 4.0 * window.half_u.length() * window.half_v.length();
    (0..WINDOW_GRID * WINDOW_GRID).map(move |i| {
        let seed = mix(i as u32 + 3);
        let u = ((i % WINDOW_GRID) as f32 + unit(seed)) * step - 1.0;
        let v = ((i / WINDOW_GRID) as f32 + unit(seed ^ 0x9e37)) * step - 1.0;
        Patch {
            position: window.center + window.half_u * u + window.half_v * v,
            normal: window.inward,
            light: window.horizon,
            area: area / (WINDOW_GRID * WINDOW_GRID) as f32,
            window: Some(window),
        }
    })
}

/// Points spread over everything that glows, by how much light it gives.
fn glowing(scene: &BakeScene) -> Vec<Patch> {
    let mut power = Vec::new();
    let mut total = 0.0;
    for (index, (t, surface)) in scene.triangles.iter().zip(&scene.surface_of).enumerate() {
        let surface = &scene.surfaces[*surface as usize];
        if surface.lights_room {
            let area = (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5;
            total += f64::from(area * surface.emission.element_sum());
            power.push((index, area, total));
        }
    }
    if total <= 0.0 {
        return Vec::new();
    }
    let step = total / GLOW_CANDIDATES as f64;
    let mut at = 0;
    (0..GLOW_CANDIDATES)
        .filter_map(|i| {
            let target = (i as f64 + 0.5) * step;
            while power[at].2 < target {
                at += 1;
            }
            let t = scene.triangles[power[at].0];
            let light = scene.surfaces[scene.surface_of[power[at].0] as usize].emission;
            // Evenly spread points of a triangle (Roberts' sequence, folded).
            let (mut u, mut v) = (
                (i as f32 * 0.754_877_7).fract(),
                (i as f32 * 0.569_840_3).fract(),
            );
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            Some(Patch {
                position: t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v,
                normal: (t[1] - t[0]).cross(t[2] - t[0]).try_normalize()?,
                light,
                area: step as f32 / light.element_sum(),
                window: None,
            })
        })
        .collect()
}

/// Where a bundle of parallel sun rays comes to rest: one bundle per window, or one for the whole
/// room if there is none.
fn sunlit(scene: &BakeScene, tracer: &Tracer) -> Vec<Patch> {
    let middle = (scene.min + scene.max) * 0.5;
    let half = (scene.max - scene.min) * 0.5;
    let mut patches = Vec::new();
    for sun in &tracer.suns {
        // A flat piece of space the rays start from, and which way it faces.
        let mut openings: Vec<(Vec3, Vec3, Vec3, f32)> = tracer
            .windows
            .iter()
            .map(|w| (w.center, w.half_u, w.half_v, w.inward.dot(-sun.to_sun)))
            .filter(|(.., facing)| *facing > 1e-3)
            .collect();
        if tracer.windows.is_empty() {
            let (u, v) = sun.to_sun.any_orthonormal_pair();
            // How far the box of the room reaches along a direction.
            let extent = |d: Vec3| (half * d.abs()).element_sum();
            openings.push((middle, u * extent(u), v * extent(v), 1.0));
        }
        for (center, u, v, slant) in openings {
            let cell = 4.0 * u.length() * v.length() * slant / (SUN_GRID * SUN_GRID) as f32;
            let step = 2.0 / SUN_GRID as f32;
            let rows = parallel(SUN_GRID, |y| {
                (0..SUN_GRID)
                    .filter_map(|x| {
                        let seed = (y * SUN_GRID + x) as u32;
                        let across = (x as f32 + unit(seed)) * step - 1.0;
                        let up = (y as f32 + unit(seed ^ 0x5bd1)) * step - 1.0;
                        let mut start = center + u * across + v * up;
                        if tracer.windows.is_empty() {
                            start += sun.to_sun * tracer.way_out(start, sun.to_sun);
                        }
                        let hit = tracer.nearest(start, -sun.to_sun, 5000.0)?;
                        let facing = hit.normal.dot(sun.to_sun);
                        if hit.from_inside || facing < 1e-3 {
                            return None;
                        }
                        let arriving = sun.illuminance * facing / std::f32::consts::PI;
                        Some(Patch {
                            position: hit.position,
                            normal: hit.normal,
                            light: hit.surface.albedo * arriving,
                            area: cell / facing,
                            window: None,
                        })
                    })
                    .collect::<Vec<_>>()
            });
            patches.extend(rows.into_iter().flatten());
        }
    }
    patches
}

/// Drops pieces nobody sees (the outside of the house) and joins neighbours until few are left.
fn thin_out(patches: Vec<Patch>, tracer: &Tracer, witnesses: &[Vec3]) -> Vec<Patch> {
    let seen = parallel(patches.len().div_ceil(256), |chunk| {
        patches[chunk * 256..patches.len().min(chunk * 256 + 256)]
            .iter()
            .filter(|p| {
                witnesses.iter().any(|w| {
                    p.reaching(*w).is_some_and(|(direction, distance, _)| {
                        tracer.clear(*w, direction, distance - LIFT)
                    })
                })
            })
            .copied()
            .collect::<Vec<_>>()
    });
    let mut seen: Vec<Patch> = seen.into_iter().flatten().collect();
    if seen.len() <= PATCHES {
        return seen;
    }
    // Along a curve that keeps neighbours together, every run of pieces becomes one of them.
    seen.sort_by_cached_key(|p| curve(p.position, p.normal));
    let total = seen.len();
    (0..PATCHES)
        .filter_map(|i| {
            let run = &seen[i * total / PATCHES..(i + 1) * total / PATCHES];
            let area: f32 = run.iter().map(|p| p.area).sum();
            let light = run.iter().map(|p| p.light * p.area).sum::<Vec3>() / area;
            let middle = run.iter().map(|p| p.position).sum::<Vec3>() / run.len() as f32;
            let nearest = run.iter().min_by(|a, b| {
                let gap = |p: &Patch| p.position.distance_squared(middle);
                gap(a).total_cmp(&gap(b))
            })?;
            Some(Patch {
                light,
                area,
                ..*nearest
            })
        })
        .collect()
}

/// Morton order in steps of 2 units, one curve per side a surface faces.
fn curve(position: Vec3, normal: Vec3) -> u64 {
    let axis = normal.abs().max_position() as u64 * 2 + u64::from(normal.element_sum() < 0.0);
    let cell = (position * 0.5 + 512.0)
        .clamp(Vec3::ZERO, Vec3::splat(1023.0))
        .as_uvec3();
    let spread = |v: u32| (0..10).fold(0u64, |sum, bit| sum | u64::from(v >> bit & 1) << (3 * bit));
    axis << 60 | spread(cell.x) | spread(cell.y) << 1 | spread(cell.z) << 2
}

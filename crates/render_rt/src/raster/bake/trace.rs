//! A still copy of the room for tracing rays on the CPU: triangles, what they look like, the sun
//! and the lamps that stay where they are.

use bevy::math::Vec3;
use glam_for_bvh::Vec3A as BvhVec;
use obvhs::BvhBuildParams;
use obvhs::cwbvh::CwBvh;
use obvhs::cwbvh::builder::build_cwbvh_from_tris;
use obvhs::ray::{Ray, RayHit};
use obvhs::triangle::Triangle;
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// How one kind of surface treats light. Textures are averaged.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BakeSurface {
    pub albedo: Vec3,
    /// Light it gives off, in nits.
    pub emission: Vec3,
    /// False when a lamp entity already stands for this light: the bulb glows in reflections, but
    /// its light on the room is not counted twice.
    pub lights_room: bool,
}

/// A lamp that does not move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BakeLamp {
    pub position: Vec3,
    /// Colour times luminous intensity, in Bevy's units (lumens over 4 pi).
    pub intensity: Vec3,
    pub range: f32,
    /// Direction and the cosines of the inner and outer cone angle.
    pub cone: Option<(Vec3, f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BakeSun {
    pub to_sun: Vec3,
    /// Colour times lux.
    pub illuminance: Vec3,
}

/// An opening through which sky and sun come in (`room_solari`'s `SkyPortal`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BakeWindow {
    pub center: Vec3,
    pub half_u: Vec3,
    pub half_v: Vec3,
    /// Points into the room.
    pub inward: Vec3,
    /// The sky overhead, at the horizon, and the ground, in nits.
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub ground: Vec3,
}

impl BakeWindow {
    /// What the outdoors look like in a direction. The same as `portal_sky` in `room_solari`.
    pub fn sky(&self, direction: Vec3) -> Vec3 {
        let up = self
            .horizon
            .lerp(self.zenith, direction.y.clamp(0.0, 1.0).sqrt());
        let t = (-direction.y / 0.08).clamp(0.0, 1.0);
        up.lerp(self.ground, t * t * (3.0 - 2.0 * t))
    }

    /// How far a ray goes until it leaves through this window.
    pub fn crossing(&self, from: Vec3, direction: Vec3) -> Option<f32> {
        let outward = -direction.dot(self.inward);
        if outward < 1e-5 {
            return None;
        }
        let distance = (from - self.center).dot(self.inward) / outward;
        let at = from + direction * distance - self.center;
        let inside = |half: Vec3| at.dot(half).abs() <= half.length_squared();
        (distance >= 0.0 && inside(self.half_u) && inside(self.half_v)).then_some(distance)
    }
}

/// Everything the bake depends on, in world space.
#[derive(Clone, Debug, Default)]
pub struct BakeScene {
    pub triangles: Vec<[Vec3; 3]>,
    /// Index into `surfaces` for every triangle.
    pub surface_of: Vec<u32>,
    pub surfaces: Vec<BakeSurface>,
    pub lamps: Vec<BakeLamp>,
    pub suns: Vec<BakeSun>,
    /// With a window in the scene, sky and sun come in through windows only.
    pub windows: Vec<BakeWindow>,
    /// What a ray sees that leaves a room without windows, in nits.
    pub sky: Vec3,
    /// The part of the world that gets light data.
    pub min: Vec3,
    pub max: Vec3,
}

pub struct Hit {
    pub distance: f32,
    pub position: Vec3,
    /// Of the side that was hit.
    pub normal: Vec3,
    pub surface: BakeSurface,
    /// The ray came out of a solid: it started inside one.
    pub from_inside: bool,
}

/// Rays start this far off a surface so they do not hit it again.
const LIFT: f32 = 0.04;
/// Things this far outside the room still shade the sun: walls, window frame, blinds. What is
/// farther away belongs to the sky, and the sky does not shade the sun.
const OUTSIDE: f32 = 14.0;

pub struct Tracer {
    bvh: Option<CwBvh>,
    /// In the order of the leaves.
    triangles: Vec<Triangle>,
    surface_of: Vec<u32>,
    surfaces: Vec<BakeSurface>,
    lamps: Vec<BakeLamp>,
    pub suns: Vec<BakeSun>,
    pub windows: Vec<BakeWindow>,
    sky: Vec3,
    /// The room and what is close around it.
    low: Vec3,
    high: Vec3,
}

fn to_bvh(v: Vec3) -> BvhVec {
    BvhVec::new(v.x, v.y, v.z)
}

fn from_bvh(v: BvhVec) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

impl Tracer {
    pub fn new(scene: &BakeScene) -> Self {
        let source: Vec<Triangle> = scene
            .triangles
            .iter()
            .map(|t| Triangle {
                v0: to_bvh(t[0]),
                v1: to_bvh(t[1]),
                v2: to_bvh(t[2]),
            })
            .collect();
        // The builder needs at least one triangle.
        let bvh = (!source.is_empty()).then(|| {
            build_cwbvh_from_tris(
                &source,
                BvhBuildParams::medium_build(),
                &mut Duration::default(),
            )
        });
        let order = bvh
            .as_ref()
            .map_or(&[][..], |b| b.primitive_indices.as_slice());
        Self {
            triangles: order.iter().map(|&i| source[i as usize]).collect(),
            surface_of: order
                .iter()
                .map(|&i| scene.surface_of[i as usize])
                .collect(),
            bvh,
            surfaces: scene.surfaces.clone(),
            lamps: scene.lamps.clone(),
            suns: scene.suns.clone(),
            windows: scene.windows.clone(),
            sky: if scene.windows.is_empty() {
                scene.sky
            } else {
                Vec3::ZERO
            },
            low: scene.min - OUTSIDE,
            high: scene.max + OUTSIDE,
        }
    }

    /// How far a ray goes until it has left the room and what is close around it.
    pub fn way_out(&self, from: Vec3, direction: Vec3) -> f32 {
        let exit = |axis: usize| {
            let d = direction[axis];
            if d.abs() < 1e-6 {
                return f32::MAX;
            }
            let end = if d > 0.0 { self.high } else { self.low };
            (end[axis] - from[axis]) / d
        };
        exit(0).min(exit(1)).min(exit(2)).max(0.0)
    }

    /// How far a ray towards the sun has to be clear, if the sun can come in from there at all.
    pub fn way_to_sun(&self, from: Vec3, to_sun: Vec3) -> Option<f32> {
        if self.windows.is_empty() {
            return Some(self.way_out(from, to_sun));
        }
        self.window(from, to_sun).map(|(distance, _)| distance)
    }

    /// The first window a ray leaves through.
    pub fn window(&self, from: Vec3, direction: Vec3) -> Option<(f32, &BakeWindow)> {
        self.windows
            .iter()
            .filter_map(|w| Some((w.crossing(from, direction)?, w)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// What a ray sees that hits nothing in the room.
    pub fn outdoors(&self, window: Option<&BakeWindow>, direction: Vec3) -> Vec3 {
        window.map_or(self.sky, |w| w.sky(direction))
    }

    /// The first thing a ray hits.
    pub fn nearest(&self, from: Vec3, direction: Vec3, max: f32) -> Option<Hit> {
        let bvh = self.bvh.as_ref()?;
        let ray = Ray::new(to_bvh(from), to_bvh(direction), 0.0, max);
        let mut hit = RayHit::none();
        if !bvh.ray_traverse(ray, &mut hit, |ray, id| self.triangles[id].intersect(ray)) {
            return None;
        }
        let id = hit.primitive_id as usize;
        let normal = from_bvh(self.triangles[id].compute_normal());
        let from_inside = normal.dot(direction) > 0.0;
        Some(Hit {
            distance: hit.t,
            position: from + direction * hit.t,
            normal: if from_inside { -normal } else { normal },
            surface: self.surfaces[self.surface_of[id] as usize],
            from_inside,
        })
    }

    /// True if nothing is in the way.
    pub fn clear(&self, from: Vec3, direction: Vec3, max: f32) -> bool {
        self.bvh.as_ref().is_none_or(|bvh| {
            let ray = Ray::new(to_bvh(from), to_bvh(direction), 0.0, max);
            bvh.ray_traverse_miss(ray, |ray, id| self.triangles[id].intersect(ray))
        })
    }

    /// Light that arrives straight from the sun and the lamps, divided by pi: what a camera sees.
    pub fn direct(&self, position: Vec3, normal: Vec3) -> Vec3 {
        let from = position + normal * LIFT;
        let mut sum = Vec3::ZERO;
        for sun in &self.suns {
            let cos = normal.dot(sun.to_sun);
            let lit = || {
                self.way_to_sun(from, sun.to_sun)
                    .is_some_and(|way| self.clear(from, sun.to_sun, way))
            };
            if cos > 0.0 && lit() {
                sum += sun.illuminance * cos;
            }
        }
        for lamp in &self.lamps {
            let ray = lamp.ray_from(from, normal);
            if self.reaches(from, &ray) {
                sum += ray.light;
            }
        }
        sum / PI
    }

    /// The light of the lamps alone, by two rays for all of them: one goes to the lamp that would
    /// bring the most, the other to one of the rest, picked by how much each would bring, and that
    /// one stands for all the rest. Right on average, which is all that light on its next bounce
    /// needs. A ray for each of the fifty lamps of a room at every bounce would take most of the time
    /// of the whole bake.
    pub fn lamps_by_chance(&self, position: Vec3, normal: Vec3) -> Vec3 {
        let from = position + normal * LIFT;
        let mut dice = from
            .to_array()
            .iter()
            .fold(0, |seed, v| mix(seed ^ v.to_bits()));
        let mut strongest = LampRay::default();
        let mut picked = LampRay::default();
        // What all the lamps bring together that had to stand back behind a stronger one.
        let mut rest = 0.0;
        for lamp in &self.lamps {
            let mut ray = lamp.ray_from(from, normal);
            if ray.strength() > strongest.strength() {
                std::mem::swap(&mut ray, &mut strongest);
            }
            let weight = ray.strength();
            if weight <= 0.0 {
                continue;
            }
            rest += weight;
            dice = mix(dice);
            if unit(dice) * rest < weight {
                picked = ray;
            }
        }
        let mut sum = Vec3::ZERO;
        if self.reaches(from, &strongest) {
            sum += strongest.light;
        }
        if self.reaches(from, &picked) {
            sum += picked.light * (rest / picked.strength());
        }
        sum / PI
    }

    /// Whether the lamp at the end of the way lights the surface at its start.
    fn reaches(&self, from: Vec3, ray: &LampRay) -> bool {
        ray.strength() > 0.0 && self.clear(from, ray.direction, ray.distance - 2.0 * LIFT)
    }
}

/// The way from a surface to a lamp.
#[derive(Default)]
struct LampRay {
    direction: Vec3,
    distance: f32,
    /// Light that arrives on the surface with nothing in the way. Zero for a lamp behind it.
    light: Vec3,
}

impl LampRay {
    fn strength(&self) -> f32 {
        self.light.max_element()
    }
}

impl BakeLamp {
    fn ray_from(&self, from: Vec3, normal: Vec3) -> LampRay {
        let to_lamp = self.position - from;
        let distance = to_lamp.length();
        let direction = to_lamp / distance.max(1e-4);
        LampRay {
            direction,
            distance,
            light: self.reaching(distance, direction) * normal.dot(direction).max(0.0),
        }
    }

    /// Light per area facing the lamp, with nothing in the way. Bevy's falloff.
    fn reaching(&self, distance: f32, to_lamp: Vec3) -> Vec3 {
        let squared = (distance * distance).max(1e-4);
        let factor = squared / (self.range * self.range);
        let window = (1.0 - factor * factor).clamp(0.0, 1.0);
        let cone = self.cone.map_or(1.0, |(direction, inner, outer)| {
            let cos = direction.dot(-to_lamp);
            let t = ((cos - outer) / (inner - outer).max(1e-4)).clamp(0.0, 1.0);
            t * t
        });
        self.intensity * (window * window * cone / squared)
    }
}

/// Threads that go on while somebody plays. The others rest, and look now and then whether it is over.
const QUIET_THREADS: usize = 2;
const REST: Duration = Duration::from_millis(50);
static QUIET: AtomicBool = AtomicBool::new(false);

/// Says whether somebody plays, so that the work on this light has to stay in the background. Counts
/// at once, also for work that is going on already.
pub fn keep_quiet(quiet: bool) {
    QUIET.store(quiet, Ordering::Relaxed);
}

/// Runs `job` for every index on several threads and returns the results in order.
pub fn parallel<T: Send>(count: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    // Half the machine: loading goes on while this runs.
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(1, 12));
    let next = &AtomicUsize::new(0);
    let job = &job;
    let mut parts: Vec<(usize, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|number| {
                scope.spawn(move || {
                    let mut mine = Vec::new();
                    loop {
                        while number >= QUIET_THREADS
                            && QUIET.load(Ordering::Relaxed)
                            && next.load(Ordering::Relaxed) < count
                        {
                            std::thread::sleep(REST);
                        }
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= count {
                            return mine;
                        }
                        mine.push((i, job(i)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap_or_default())
            .collect()
    });
    parts.sort_by_key(|(i, _)| *i);
    parts.into_iter().map(|(_, value)| value).collect()
}

/// Directions spread evenly over the sphere.
pub fn sphere_directions(count: usize) -> Vec<Vec3> {
    let golden = PI * (3.0 - 5f32.sqrt());
    (0..count)
        .map(|i| {
            let y = 1.0 - (2.0 * i as f32 + 1.0) / count as f32;
            let radius = (1.0 - y * y).max(0.0).sqrt();
            let angle = golden * i as f32;
            Vec3::new(angle.cos() * radius, y, angle.sin() * radius)
        })
        .collect()
}

/// A well mixed number from an index: enough randomness for turning ray patterns.
pub fn mix(mut x: u32) -> u32 {
    x = x.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

pub fn unit(x: u32) -> f32 {
    (mix(x) >> 8) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sun_and_sky_come_in_through_the_window_only() {
        let window = BakeWindow {
            center: Vec3::new(0.0, 10.0, 20.0),
            half_u: Vec3::X * 4.0,
            half_v: Vec3::Y * 3.0,
            inward: Vec3::NEG_Z,
            zenith: Vec3::splat(300.0),
            horizon: Vec3::splat(100.0),
            ground: Vec3::splat(10.0),
        };
        let to_sun = Vec3::new(0.0, 1.0, 2.0).normalize();
        let tracer = Tracer::new(&BakeScene {
            suns: vec![BakeSun {
                to_sun,
                illuminance: Vec3::splat(1000.0),
            }],
            windows: vec![window],
            sky: Vec3::splat(77.0),
            max: Vec3::splat(20.0),
            min: Vec3::new(-20.0, 0.0, -20.0),
            ..Default::default()
        });
        // Straight below the way through the middle of the window, and beside it.
        let lit = window.center - to_sun * 15.0;
        assert!(tracer.direct(lit, Vec3::Y).x > 100.0);
        assert_eq!(tracer.direct(lit + Vec3::X * 9.0, Vec3::Y).x, 0.0);
        assert_eq!(tracer.lamps_by_chance(lit, Vec3::Y).x, 0.0);

        let (distance, seen) = tracer.window(lit, to_sun).unwrap();
        assert!((distance - 15.0).abs() < 1e-3);
        assert!(tracer.window(lit, -to_sun).is_none());
        let high = tracer.outdoors(Some(seen), Vec3::Y).x;
        let level = tracer.outdoors(Some(seen), Vec3::Z).x;
        let low = tracer
            .outdoors(Some(seen), Vec3::new(0.0, -0.5, 1.0).normalize())
            .x;
        assert_eq!((high, level, low), (300.0, 100.0, 10.0));
        // The even sky of a scene without windows does not come through the seams.
        assert_eq!(tracer.outdoors(None, Vec3::Y).x, 0.0);
    }

    #[test]
    fn quiet_work_gets_done_too() {
        keep_quiet(true);
        let squares = parallel(500, |i| i * i);
        keep_quiet(false);
        assert_eq!(squares, (0..500).map(|i| i * i).collect::<Vec<_>>());
    }

    /// Two rays for all lamps are only allowed because they come to the same on average.
    #[test]
    fn one_lamp_stands_for_the_weaker_ones() {
        let lamp = |x: f32, intensity: f32| BakeLamp {
            position: Vec3::new(x, 20.0, 0.0),
            intensity: Vec3::splat(intensity),
            range: 200.0,
            cone: None,
        };
        let tracer = Tracer::new(&BakeScene {
            // A small roof keeps the light of the lamp in the middle away.
            triangles: vec![
                [
                    Vec3::new(-6.0, 15.0, -6.0),
                    Vec3::new(-6.0, 15.0, 6.0),
                    Vec3::new(6.0, 15.0, 6.0),
                ],
                [
                    Vec3::new(-6.0, 15.0, -6.0),
                    Vec3::new(6.0, 15.0, 6.0),
                    Vec3::new(6.0, 15.0, -6.0),
                ],
            ],
            surface_of: vec![0, 0],
            surfaces: vec![BakeSurface::default()],
            lamps: vec![lamp(0.0, 400.0), lamp(-60.0, 9_000.0), lamp(55.0, 14_000.0)],
            min: Vec3::splat(-80.0),
            max: Vec3::splat(80.0),
            ..Default::default()
        });
        let count = 4_000;
        let (mut exact, mut by_chance) = (0.0, 0.0);
        for i in 0..count {
            // All in the shade of the roof, a hair apart.
            let at = Vec3::new(unit(2 * i) - 0.5, 0.0, unit(2 * i + 1) - 0.5);
            exact += tracer.direct(at, Vec3::Y).x;
            by_chance += tracer.lamps_by_chance(at, Vec3::Y).x;
        }
        assert!(exact > 0.0);
        let ratio = by_chance / exact;
        assert!((ratio - 1.0).abs() < 0.06, "{ratio}");
    }
}

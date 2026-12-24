//! Questions about the finished static room without starting a physics world: how high is the
//! ground here, is this spot free, can a car roll from A to B in a straight line.
//!
//! The level builder uses it to lay the navigation graph on the ground, the tests to check that
//! spawns, pads and gates stand on something.

use super::crown;
use crate::plan::Span;
use asset_gen::prelude::*;
use avian3d::collision::collider::contact_query;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::collections::BTreeMap;

/// What looks up at least this much carries what lies on it. From anything steeper things slide off.
const CARRIES: f32 = 0.85;

/// A collision shape for one solid of the room, or `None` if its data cannot make one.
pub fn solid_collider(solid: &Solid) -> Option<Collider> {
    // Only what looks up is made to lie on. The sides are for cars, which glance off them as they are.
    collider(&solid.shape, |normal| {
        (solid.transform.rotation * normal).y > CARRIES
    })
}

/// The same for a part of something loose, which can come to lie on any side.
pub fn loose_collider(solid: &Solid) -> Option<Collider> {
    collider(&solid.shape, |_| true)
}

fn collider(shape: &SolidShape, carries: impl Fn(Vec3) -> bool) -> Option<Collider> {
    Some(match shape {
        SolidShape::Box { half } => Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0),
        SolidShape::Cylinder { radius, height } => Collider::cylinder(*radius, *height),
        SolidShape::Sphere { radius } => Collider::sphere(*radius),
        SolidShape::Hull { points } => crown::hull(points, carries)?,
        SolidShape::Mesh {
            positions,
            triangles,
            // Cars would catch on the seams between the triangles and stop dead, on rails, rulers and cloth
            // alike. The cure needs meshes that face outward: a car falls through one that does not.
        } => Collider::try_trimesh_with_config(
            positions.clone(),
            triangles.clone(),
            TrimeshFlags::FIX_INTERNAL_EDGES,
        )
        .ok()?,
    })
}

/// The same shape for the questions of this module. A skin comes without the preparation for driving
/// over it: that gives a mesh an inside, and a marble below the quilt would count as stuck in it.
fn query_collider(solid: &Solid) -> Option<Collider> {
    match &solid.shape {
        SolidShape::Mesh {
            positions,
            triangles,
        } => Collider::try_trimesh(positions.clone(), triangles.clone()).ok(),
        _ => solid_collider(solid),
    }
}

struct Shape {
    collider: Collider,
    /// A skin without an inside, like the quilt. What lies below it is not in it.
    skin: bool,
    transform: Transform,
    ground: GroundSurface,
    lo: Vec3,
    hi: Vec3,
}

/// All static solids of the room, ready for queries.
#[derive(Default)]
pub struct StaticWorld {
    shapes: Vec<Shape>,
    /// Shapes by floor tile, so that a query looks at a handful instead of a thousand.
    tiles: BTreeMap<(i32, i32), Vec<u32>>,
    /// Solids of the level's list that are in here.
    seen: usize,
}

/// Edge of a tile of the lookup table.
const TILE: f32 = 24.0;
/// Heights above the ground at which a car body is tested.
const BODY_HEIGHTS: [f32; 3] = [1.1, 2.6, 4.6];
/// Steepest rise between two samples of a line, in units up per unit along.
const MAX_GRADE: f32 = 0.7;
/// Highest kerb between two samples side by side that a low car still gets over.
const KERB: f32 = 0.32;
const KERB_STEP: f32 = 0.6;
/// Subdivisions of round shapes that are scaled unevenly, the same as in the physics.
const ROUND: u32 = 10;

fn tile(v: f32) -> i32 {
    (v / TILE).floor() as i32
}

impl StaticWorld {
    pub fn new(solids: &[Solid]) -> Self {
        let mut world = Self::default();
        world.catch_up(solids);
        world
    }

    /// Takes in what was added to the end of a growing list of solids since the last call.
    pub fn catch_up(&mut self, solids: &[Solid]) {
        for solid in solids.iter().skip(self.seen) {
            let Some(mut collider) = query_collider(solid) else {
                continue;
            };
            // The physics scales shapes by itself, for things put down smaller than their model.
            collider.set_scale(solid.transform.scale, ROUND);
            let aabb = collider.aabb(solid.transform.translation, solid.transform.rotation, 0.0);
            let index = self.shapes.len() as u32;
            for x in tile(aabb.min.x)..=tile(aabb.max.x) {
                for z in tile(aabb.min.z)..=tile(aabb.max.z) {
                    self.tiles.entry((x, z)).or_default().push(index);
                }
            }
            self.shapes.push(Shape {
                collider,
                skin: matches!(solid.shape, SolidShape::Mesh { .. }),
                transform: solid.transform,
                ground: solid.ground,
                lo: aabb.min,
                hi: aabb.max,
            });
        }
        self.seen = self.seen.max(solids.len());
    }

    pub fn len(&self) -> usize {
        self.shapes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }

    /// Every shape whose box touches the box from `lo` to `hi`, each once.
    fn near(&self, lo: Vec3, hi: Vec3) -> Vec<&Shape> {
        let mut found: Vec<u32> = Vec::new();
        for x in tile(lo.x)..=tile(hi.x) {
            for z in tile(lo.z)..=tile(hi.z) {
                found.extend(self.tiles.get(&(x, z)).into_iter().flatten());
            }
        }
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .map(|i| &self.shapes[i as usize])
            .filter(|s| s.lo.cmple(hi).all() && s.hi.cmpge(lo).all())
            .collect()
    }

    /// The first thing a ray meets: distance and surface.
    pub fn cast(&self, from: Vec3, direction: Vec3, max: f32) -> Option<(f32, GroundSurface)> {
        let direction = direction.normalize_or(Vec3::NEG_Y);
        let end = from + direction * max;
        self.near(from.min(end), from.max(end))
            .into_iter()
            .filter_map(|s| {
                let (t, r) = (s.transform.translation, s.transform.rotation);
                s.collider
                    .cast_ray(t, r, from, direction, max, !s.skin)
                    .map(|(distance, _)| (distance, s.ground))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Height of the highest ground below `from_y` at this spot, and what it is made of. A spot
    /// inside something solid gives `from_y` itself.
    pub fn ground(&self, x: f32, z: f32, from_y: f32) -> Option<(f32, GroundSurface)> {
        self.cast(Vec3::new(x, from_y, z), Vec3::NEG_Y, from_y + 20.0)
            .map(|(d, surface)| (from_y - d, surface))
    }

    /// The same spot, exactly on the ground, if there is ground within `reach` above or below.
    pub fn settled(&self, p: Vec3, reach: f32) -> Option<Vec3> {
        let (y, _) = self.ground(p.x, p.z, p.y + reach)?;
        ((y - p.y).abs() < reach - 0.01).then_some(p.with_y(y))
    }

    /// The highest ground anywhere in this area, no higher than the area itself.
    pub fn highest(&self, area: Span) -> Option<f32> {
        let size = area.size();
        let (columns, rows) = (size.x.ceil() as i32, size.z.ceil() as i32);
        (0..=columns)
            .flat_map(|i| (0..=rows).map(move |k| (i, k)))
            .filter_map(|(i, k)| {
                let x = area.min.x + size.x * i as f32 / columns.max(1) as f32;
                let z = area.min.z + size.z * k as f32 / rows.max(1) as f32;
                self.ground(x, z, area.max.y).map(|(y, _)| y)
            })
            .max_by(f32::total_cmp)
    }

    /// Whether a thing at this place would stick in something solid.
    pub fn touches(&self, thing: &Collider, at: Transform) -> bool {
        let (p, turn) = (at.translation, at.rotation);
        let aabb = thing.aabb(p, turn, 0.0);
        self.near(aabb.min, aabb.max).into_iter().any(|s| {
            let (t, r) = (s.transform.translation, s.transform.rotation);
            contact_query::intersection_test(&s.collider, t, r, thing, p, turn).unwrap_or(false)
        })
    }

    /// Whether something solid stands within `radius` of this spot at car height. The ground the
    /// car stands on does not count, only what is beside it.
    pub fn blocked(&self, at: Vec3, radius: f32) -> bool {
        let pad = Vec3::new(radius, 0.0, radius);
        let near = self.near(
            at + Vec3::Y * BODY_HEIGHTS[0] - pad,
            at + Vec3::Y * BODY_HEIGHTS[2] + pad,
        );
        BODY_HEIGHTS.iter().any(|h| {
            let p = at + Vec3::Y * *h;
            near.iter().any(|s| {
                let (t, r) = (s.transform.translation, s.transform.rotation);
                !s.skin && s.collider.contains_point(t, r, p)
                    || (0..12).any(|i| {
                        let a = i as f32 / 12.0 * std::f32::consts::TAU;
                        let d = Vec3::new(a.cos(), 0.0, a.sin());
                        let inside = !s.skin;
                        s.collider.cast_ray(t, r, p, d, radius, inside).is_some()
                    })
            })
        })
    }

    /// Whether the ground is even all round a spot: no edge of a rug or a cloth below the wheels.
    pub fn even(&self, at: Vec3, radius: f32) -> bool {
        (0..8).all(|i| {
            let angle = i as f32 * std::f32::consts::FRAC_PI_4;
            let p = at + Vec3::new(angle.cos(), 0.0, angle.sin()) * radius;
            self.ground(p.x, p.z, at.y + 3.0)
                .is_some_and(|(y, _)| (y - at.y).abs() <= KERB)
        })
    }

    /// Whether the ground has a step across the lane: the side of a ramp, the edge of a plate.
    fn kerb(&self, at: Vec3, side: Vec3, radius: f32) -> bool {
        let reach = (radius / KERB_STEP) as i32;
        let height = |k: i32| {
            let p = at + side * k as f32 * KERB_STEP;
            self.ground(p.x, p.z, at.y + 3.0).map_or(f32::MIN, |g| g.0)
        };
        let mut last = height(-reach);
        (1 - reach..=reach).any(|k| {
            let y = height(k);
            let step = (y - last).abs() > KERB;
            last = y;
            step
        })
    }

    /// Whether a car of this half width can roll along the straight line from `a` to `b`: ground
    /// all the way, no steep steps, nothing in the way.
    pub fn clear_line(&self, a: Vec3, b: Vec3, radius: f32) -> bool {
        let length = (b - a).with_y(0.0).length();
        let steps = (length / 2.0).ceil().max(1.0) as usize;
        let side = (b - a).cross(Vec3::Y).normalize_or(Vec3::X);
        let mut last = a.y;
        for i in 0..=steps {
            let p = a.lerp(b, i as f32 / steps as f32);
            let Some((y, _)) = self.ground(p.x, p.z, last + 3.0) else {
                return false;
            };
            if i > 0 && (y - last).abs() > MAX_GRADE * length / steps as f32 + 0.25 {
                return false;
            }
            last = y;
            let here = Vec3::new(p.x, y, p.z);
            if self.blocked(here, radius) || self.kerb(here, side, radius) {
                return false;
            }
        }
        (last - b.y).abs() < 1.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat piece of cloth at height 10, like the quilt that slid off the bed.
    fn cloth() -> Solid {
        let corner = |x: f32, z: f32| Vec3::new(20.0 * x, 10.0, 20.0 * z);
        Solid {
            shape: SolidShape::Mesh {
                positions: vec![
                    corner(-1.0, -1.0),
                    corner(-1.0, 1.0),
                    corner(1.0, 1.0),
                    corner(1.0, -1.0),
                ],
                triangles: vec![[0, 1, 2], [0, 2, 3]],
            },
            transform: Transform::IDENTITY,
            ground: GroundSurface::Fabric,
        }
    }

    /// Marbles found no room under the quilt, because all of the space below it counted as its inside.
    #[test]
    fn only_what_reaches_a_cloth_touches_it() {
        let world = StaticWorld::new(&[cloth()]);
        let ball = Collider::sphere(1.5);
        let touches = |y: f32| world.touches(&ball, Transform::from_xyz(3.0, y, -4.0));
        assert!(!touches(1.7), "on the floor below");
        assert!(touches(9.0), "from below");
        assert!(touches(11.0), "from above");
        assert!(!touches(12.0), "in the air");
    }
}

//! What the recipes are made with.

use super::dice::Dice;
use super::lights::{Flash, Flashes};
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use core_sim::layers::sight_filter;
use core_sim::prelude::*;
use render_rt::prelude::*;
use std::ops::{Deref, DerefMut};

/// How far down a floor is looked for.
const FLOOR_REACH: f32 = 60.0;
/// A ceiling lower than this (a bed, a shelf) keeps the light of the room out.
const ROOF_REACH: f32 = 45.0;
/// How much of the room's light is left right under a low roof.
const LIGHT_UNDER_ROOF: f32 = 0.12;

/// What is around the spot where something happens.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: Vec3,
    /// Height of the ground below.
    pub floor: f32,
    pub ground: GroundSurface,
    /// Sunlight and light of the room, 0 to 1. See [`Puff::light`].
    pub light: [f32; 2],
}

/// How much daylight [`Spot::light`] stands for: 1 in the sun, next to nothing under a bed.
pub fn daylight(light: [f32; 2]) -> f32 {
    (0.55 * light[0] + 0.45 * light[1]).clamp(0.0, 1.0)
}

/// Light that looks equally strong everywhere: weak in the dark, where the eye is wide open, and
/// strong in the sun. The pair holds its values for a [`daylight`] of 0 and of 1.
pub fn to_the_eye([dark, bright]: [f32; 2], daylight: f32) -> f32 {
    dark * (bright / dark).powf(daylight.clamp(0.0, 1.0))
}

/// Tools of an effect: particles, lights, dice, and a look at the surroundings.
#[derive(SystemParam)]
pub struct Fx<'w, 's> {
    pub particles: ResMut<'w, Particles>,
    pub flashes: ResMut<'w, Flashes>,
    pub marks: ResMut<'w, Marks>,
    pub dice: ResMut<'w, FxDice>,
    space: SpatialQuery<'w, 's>,
    grounds: Query<'w, 's, &'static GroundSurface>,
    suns: Query<'w, 's, &'static GlobalTransform, With<DirectionalLight>>,
}

/// The dice of all effects.
#[derive(Resource, Default)]
pub struct FxDice(Dice);

impl Deref for FxDice {
    type Target = Dice;
    fn deref(&self) -> &Dice {
        &self.0
    }
}

impl DerefMut for FxDice {
    fn deref_mut(&mut self) -> &mut Dice {
        &mut self.0
    }
}

impl Fx<'_, '_> {
    /// Looks around: floor, sun, roof.
    pub fn spot(&self, at: Vec3) -> Spot {
        let filter = sight_filter();
        // Start a little above, so a point that lies on the ground finds that ground.
        let from = at + Vec3::Y * 0.4;
        let down = self
            .space
            .cast_ray(from, Dir3::NEG_Y, FLOOR_REACH, true, &filter);
        let (floor, ground) = match down {
            Some(hit) => (from.y - hit.distance, self.ground_of(hit.entity)),
            None => (at.y - FLOOR_REACH, GroundSurface::default()),
        };
        Spot {
            at,
            floor,
            ground,
            light: self.light_at(at),
        }
    }

    /// Sunlight and light of the room that reach a point, 0 to 1.
    pub fn light_at(&self, at: Vec3) -> [f32; 2] {
        let filter = sight_filter();
        let from = at + Vec3::Y * 0.4;
        let sun = match self.suns.iter().next() {
            Some(sun) => match self.space.cast_ray(from, sun.back(), 900.0, true, &filter) {
                Some(_) => 0.0,
                None => 1.0,
            },
            None => 0.0,
        };
        let room = match self
            .space
            .cast_ray(from, Dir3::Y, ROOF_REACH, true, &filter)
        {
            Some(hit) => LIGHT_UNDER_ROOF.max(hit.distance / ROOF_REACH),
            None => 1.0,
        };
        [sun, room]
    }

    fn ground_of(&self, collider: Entity) -> GroundSurface {
        self.grounds.get(collider).copied().unwrap_or_default()
    }

    /// What the surface at a hit point is made of.
    pub fn surface_at(&self, point: Vec3, normal: Vec3) -> GroundSurface {
        let Ok(into) = Dir3::new(-normal) else {
            return GroundSurface::default();
        };
        self.space
            .cast_ray(point + normal * 0.5, into, 1.5, true, &sight_filter())
            .map(|hit| self.ground_of(hit.entity))
            .unwrap_or_default()
    }

    /// Distance and normal of the first solid thing in a direction.
    pub fn ray(
        &self,
        from: Vec3,
        direction: Vec3,
        reach: f32,
        filter: &SpatialQueryFilter,
    ) -> Option<(f32, Vec3)> {
        let direction = Dir3::new(direction).ok()?;
        self.space
            .cast_ray(from, direction, reach, true, filter)
            .map(|hit| (hit.distance, hit.normal))
    }

    pub fn puff(&mut self, puff: Puff) {
        self.particles.puff(puff);
    }

    pub fn spark(&mut self, spark: Spark) {
        self.particles.spark(spark);
    }

    pub fn flash(&mut self, flash: Flash) {
        self.flashes.add(flash);
    }

    /// Number of particles for `wanted` at this place, see [`Particles::count`].
    pub fn count(&mut self, at: Vec3, wanted: f32) -> u32 {
        self.particles.count(at, wanted)
    }
}

/// A round mark on the scenery.
#[derive(Clone, Copy, Debug)]
pub struct Stain {
    pub kind: MarkKind,
    pub radius: f32,
    pub strength: f32,
    pub tint: LinearRgba,
    pub life: f32,
}

impl Default for Stain {
    fn default() -> Self {
        Self {
            kind: MarkKind::Scorch,
            radius: 3.0,
            strength: 0.8,
            tint: LinearRgba::rgb(0.05, 0.042, 0.036),
            life: 60.0,
        }
    }
}

impl Fx<'_, '_> {
    /// Leaves a stain on the surface at a point.
    pub fn stain(&mut self, at: Vec3, normal: Vec3, ground: GroundSurface, stain: Stain) {
        let turn = self.dice.range(0.0, std::f32::consts::TAU);
        // Pile stands higher than what shots and wheels touch.
        let (lift, reach) = match ground {
            GroundSurface::Carpet => (0.30, 0.40),
            GroundSurface::Fabric => (0.08, 0.35),
            _ => (0.02, 0.16),
        };
        self.marks.add(Mark {
            strength: [stain.strength; 2],
            tint: stain.tint,
            life: stain.life,
            lift,
            reach,
            ..Mark::round(stain.kind, at, normal, stain.radius, turn)
        });
    }
}

/// A burst of glowing bits that bounce off the floor.
#[derive(Clone, Copy, Debug)]
pub struct SparkBurst {
    pub count: f32,
    /// Main direction and half angle of the spray.
    pub axis: Vec3,
    pub angle: f32,
    pub speed: [f32; 2],
    pub life: [f32; 2],
    /// Half width.
    pub size: f32,
    pub kelvin: f32,
    pub nits: f32,
    pub drag: f32,
    pub stretch: f32,
}

impl Default for SparkBurst {
    fn default() -> Self {
        Self {
            count: 10.0,
            axis: Vec3::Y,
            angle: 1.0,
            speed: [15.0, 60.0],
            life: [0.12, 0.45],
            size: 0.04,
            kelvin: 2500.0,
            nits: 60_000.0,
            drag: 1.8,
            stretch: 0.022,
        }
    }
}

impl Fx<'_, '_> {
    pub fn spark_burst(&mut self, spot: Spot, burst: SparkBurst) {
        for _ in 0..self.count(spot.at, burst.count) {
            let speed = self.dice.range(burst.speed[0], burst.speed[1]);
            let warmth = self.dice.range(0.82, 1.12);
            let brightness = self.dice.range(0.4, 1.2);
            let thickness = self.dice.range(0.6, 1.25);
            let velocity = self.dice.cone(burst.axis, burst.angle) * speed;
            let life = self.dice.range(burst.life[0], burst.life[1]);
            self.spark(Spark {
                position: spot.at,
                velocity,
                life,
                size: [burst.size * thickness, burst.size * thickness * 0.3],
                drag: burst.drag,
                stretch: burst.stretch,
                color: glow(burst.kelvin * warmth, burst.nits * brightness),
                fade: 1.3,
                floor: spot.floor,
                ..default()
            });
        }
    }

    /// Round light that is gone after a moment.
    pub fn glow_at(&mut self, at: Vec3, size: f32, life: f32, color: LinearRgba) {
        self.spark(Spark {
            shape: SparkShape::Glow,
            position: at,
            life,
            size: [size, size * 0.7],
            lift: 0.0,
            color,
            fade: 1.0,
            ..default()
        });
    }
}

/// A thin circle of light that grows or shrinks. Colours stay colours below some 3000 nits; brighter
/// ones turn white in the picture.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: Vec3,
    pub velocity: Vec3,
    /// Normal of its plane.
    pub axis: Vec3,
    /// Radius at birth and at the end.
    pub size: [f32; 2],
    /// Share of the radius.
    pub thickness: f32,
    pub delay: f32,
    pub life: f32,
    pub color: LinearRgba,
}

impl Default for Ring {
    fn default() -> Self {
        Self {
            at: Vec3::ZERO,
            velocity: Vec3::ZERO,
            axis: Vec3::Y,
            size: [0.5, 4.0],
            thickness: 0.04,
            delay: 0.0,
            life: 0.3,
            color: LinearRgba::WHITE,
        }
    }
}

impl Fx<'_, '_> {
    pub fn ring(&mut self, ring: Ring) {
        self.spark(Spark {
            shape: SparkShape::Ring,
            position: ring.at,
            velocity: ring.velocity,
            axis: ring.axis,
            size: ring.size,
            stretch: ring.thickness,
            delay: ring.delay,
            life: ring.life,
            color: ring.color,
            drag: 0.0,
            lift: 0.0,
            fade: 1.2,
            ..default()
        });
    }
}

/// Surface colour from sRGB bytes, as a paint chart shows it.
pub fn paint(r: u8, g: u8, b: u8) -> LinearRgba {
    Color::srgb_u8(r, g, b).to_linear()
}

/// The same colour, lighter or darker.
pub fn shade(color: LinearRgba, by: f32) -> LinearRgba {
    LinearRgba::rgb(color.red * by, color.green * by, color.blue * by)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dark_needs_much_less_light() {
        assert_eq!(daylight([1.0, 1.0]), 1.0);
        assert!(daylight([0.0, LIGHT_UNDER_ROOF]) < 0.1);
        let pair = [10.0, 1000.0];
        assert!((to_the_eye(pair, 0.0) - 10.0).abs() < 1e-3);
        assert!((to_the_eye(pair, 0.5) - 100.0).abs() < 0.1);
        assert!((to_the_eye(pair, 1.0) - 1000.0).abs() < 0.1);
    }
}

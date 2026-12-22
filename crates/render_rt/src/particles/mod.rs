//! Small things that live for a moment: smoke, fire, dust, sparks, tracers.
//!
//! Two layers, because they need opposite things from the renderer:
//!
//! * [`Puff`]s are **soft**: see-through, lit by the room, sorted back to front. They are drawn at the
//!   internal resolution before the upscaler, which treats them as fast-changing pixels.
//! * [`Spark`]s are **hot**: they only add light. They are drawn after the upscaler at the output
//!   resolution, so a streak that exists for a single frame is still sharp and leaves no ghost.
//!
//! A particle is described once, at birth. Where it is and how it looks later follows from its age
//! alone, computed in the vertex shader, so a thousand flying sparks cost the CPU nothing but their
//! birth. Both layers live in ring buffers of fixed size: when one is full, the oldest go first.
//!
//! ```ignore
//! fn boom(mut particles: ResMut<Particles>) {
//!     particles.puff(Puff { position, look: PuffLook::Blast, life: 0.6, ..default() });
//!     particles.spark(Spark { position, velocity, color: glow(2600.0, 40_000.0), ..default() });
//! }
//! ```

mod draw;
mod frame;
mod ring;

pub use draw::films_ready;
pub use frame::ParticleSun;

use crate::settings::RenderSettings;
use bevy::prelude::*;
use ring::GpuParticle;

/// The most puffs and sparks that exist at once.
pub const MAX_PUFFS: usize = 6144;
pub const MAX_SPARKS: usize = 12288;

/// When the particle layers are drawn, inside Bevy's `Core3d` schedule.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParticleSystems {
    /// Smoke and fire, in `Core3dSystems::MainPass` after the transparent pass.
    Soft,
    /// Sparks and flashes, after the upscaler and before the lens.
    Hot,
}

/// What a [`Puff`] looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum PuffLook {
    /// A billowing cloud that thins out: smoke and dust, depending on colour and opacity.
    #[default]
    Smoke = 0,
    /// A fireball that turns into smoke.
    Blast = 1,
    /// A licking tongue of fire.
    Flame = 2,

    // Flakes: thin, solid little things that tumble and settle on the floor.
    /// A short thin thread of carpet or plush: lint. The size is half its length.
    Fibre = 8,
    Feather = 9,
    Paper = 10,
    Splinter = 11,
    /// A chip of coloured plastic or paint.
    Shard = 12,
    Glass = 13,
    /// A speck of dust that hangs in the air and shines when the sun hits it.
    Mote = 14,
}

/// A lit, see-through sprite.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub look: PuffLook,
    pub position: Vec3,
    pub velocity: Vec3,
    /// Seconds until it appears.
    pub delay: f32,
    /// Seconds it exists.
    pub life: f32,
    /// Radius at birth and at the end. Growth is fast at first.
    pub size: [f32; 2],
    /// Air resistance: share of the speed lost per second.
    pub drag: f32,
    /// Upward acceleration in units/s². Negative falls.
    pub lift: f32,
    /// How far moving air carries it off its path over its life, in units.
    pub swirl: f32,
    /// Turns in radians per second.
    pub spin: f32,
    /// Linear surface colour.
    pub color: LinearRgba,
    /// 1 = as dense as the picture, less is thinner.
    pub opacity: f32,
    /// Fire only: brightness of the flames, 1 = a candle-like glow.
    pub heat: f32,
    /// Flames only: where they point. Zero: along their motion.
    pub axis: Vec3,
    /// Height of the ground below. Flakes come to rest there.
    pub floor: f32,
    /// How much sunlight and how much light from the room reaches it, 0 to 1.
    pub light: [f32; 2],
}

impl Default for Puff {
    fn default() -> Self {
        Self {
            look: PuffLook::Smoke,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            delay: 0.0,
            life: 1.0,
            size: [0.5, 1.5],
            drag: 2.0,
            lift: 0.0,
            swirl: 0.0,
            spin: 0.0,
            color: LinearRgba::rgb(0.6, 0.6, 0.6),
            opacity: 1.0,
            heat: 0.0,
            axis: Vec3::ZERO,
            floor: f32::NEG_INFINITY,
            light: [1.0, 1.0],
        }
    }
}

/// The shape of a [`Spark`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum SparkShape {
    /// A needle along its motion, bright at the front. The shader keeps it short and thin close to the
    /// lens.
    #[default]
    Streak = 0,
    /// A soft round light.
    Glow = 1,
    /// The jagged star of a muzzle flash.
    Flash = 2,
    /// A thin ring lying in the plane across `axis`, growing from the first size to the second.
    Ring = 3,
    /// A straight line of light from the position along the whole of `axis`.
    Beam = 4,
    /// A sparkle with four points that turns slowly.
    Glint = 5,
    /// A flame out of a pipe: like a beam, but it opens quickly and runs out into a point.
    Jet = 6,
}

/// A glowing shape. It adds light and never hides anything.
#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub shape: SparkShape,
    pub position: Vec3,
    pub velocity: Vec3,
    pub delay: f32,
    pub life: f32,
    /// Streaks, beams and jets: half width at birth and at the end. Others: radius.
    pub size: [f32; 2],
    pub drag: f32,
    /// Upward acceleration in units/s². Sparks fall with the world's gravity by default.
    pub lift: f32,
    /// Streaks: length, as seconds of motion. Rings: thickness, as a share of the radius.
    pub stretch: f32,
    /// Beams and jets: from one end to the other. Rings: the normal of their plane.
    pub axis: Vec3,
    /// Brightness and colour in nits at birth, see [`glow`].
    pub color: LinearRgba,
    /// How it dims: 0 = stays bright until the end, 1 = evenly, 2 and more = quickly at first.
    pub fade: f32,
    /// Share of the speed kept when it bounces off the floor. 0 = dies there.
    pub bounce: f32,
    /// Height of the floor it bounces on.
    pub floor: f32,
}

impl Default for Spark {
    fn default() -> Self {
        Self {
            shape: SparkShape::Streak,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            delay: 0.0,
            life: 0.4,
            size: [0.03, 0.01],
            drag: 1.0,
            lift: -core_sim::units::GRAVITY,
            stretch: 0.02,
            axis: Vec3::Y,
            color: glow(2400.0, 60_000.0),
            fade: 1.0,
            bounce: 0.35,
            floor: f32::NEG_INFINITY,
        }
    }
}

/// The colour of something this hot (in kelvin), at this brightness (in nits).
pub fn glow(kelvin: f32, nits: f32) -> LinearRgba {
    // Fit of the black-body colour by Tanner Helland, good from 1000 to 12000 K.
    let t = kelvin.clamp(1000.0, 12_000.0) / 100.0;
    let red = if t <= 66.0 {
        255.0
    } else {
        329.7 * (t - 60.0).powf(-0.1332)
    };
    let green = if t <= 66.0 {
        99.47 * t.ln() - 161.1
    } else {
        288.1 * (t - 60.0).powf(-0.0755)
    };
    let blue = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.5 * (t - 10.0).ln() - 305.0
    };
    let c = Color::srgb(
        (red / 255.0).clamp(0.0, 1.0),
        (green / 255.0).clamp(0.0, 1.0),
        (blue / 255.0).clamp(0.0, 1.0),
    )
    .to_linear();
    LinearRgba::rgb(c.red * nits, c.green * nits, c.blue * nits)
}

/// Where effects put new particles. Handed to the renderer once per frame.
#[derive(Resource, Default)]
pub struct Particles {
    puffs: Vec<GpuParticle>,
    sparks: Vec<GpuParticle>,
    /// Seconds on the particle clock, which stops while the game is paused.
    now: f64,
    /// Where the camera is: far things get by with fewer particles.
    viewer: Vec3,
    /// From the settings.
    amount: f32,
    seed: u32,
}

/// Distance from the camera up to which effects have all their particles.
const FULL_DETAIL: f32 = 65.0;

impl Particles {
    pub fn puff(&mut self, puff: Puff) {
        let seed = self.next_seed();
        if self.puffs.len() < MAX_PUFFS / 4 {
            self.puffs
                .push(GpuParticle::from_puff(&puff, self.now, seed));
        }
    }

    pub fn spark(&mut self, spark: Spark) {
        let seed = self.next_seed();
        if self.sparks.len() < MAX_SPARKS / 4 {
            self.sparks
                .push(GpuParticle::from_spark(&spark, self.now, seed));
        }
    }

    /// How many particles to use at `point` where a designer asked for `wanted`: follows the quality
    /// setting and thins out with distance. Fractions come out as chance, so 0.3 is one in three calls.
    pub fn count(&mut self, point: Vec3, wanted: f32) -> u32 {
        let distance = point.distance(self.viewer);
        let detail = (FULL_DETAIL / distance.max(FULL_DETAIL)).max(0.15);
        let exact = wanted * self.amount * detail;
        let chance = (self.next_seed() >> 8) as f32 / (1u32 << 24) as f32;
        (exact + chance) as u32
    }

    /// Distance from the camera.
    pub fn distance(&self, point: Vec3) -> f32 {
        point.distance(self.viewer)
    }

    /// Particles waiting to be handed to the renderer: `(puffs, sparks)`.
    pub fn waiting(&self) -> (usize, usize) {
        (self.puffs.len(), self.sparks.len())
    }

    fn next_seed(&mut self) -> u32 {
        // Weyl sequence through a mixer: every particle differs from its neighbours.
        self.seed = self.seed.wrapping_add(0x9E37_79B9);
        let mut x = self.seed;
        x = (x ^ (x >> 16)).wrapping_mul(0x21F0_AAAD);
        x = (x ^ (x >> 15)).wrapping_mul(0x735A_2D97);
        x ^ (x >> 15)
    }
}

/// Runs first in the frame, so effects of this frame are born at this frame's time.
fn tick(
    time: Res<Time<Virtual>>,
    settings: Res<RenderSettings>,
    camera: Query<&GlobalTransform, With<crate::camera::GameCamera>>,
    mut particles: ResMut<Particles>,
) {
    particles.now = time.elapsed_secs_f64();
    particles.amount = settings.particles;
    if let Ok(camera) = camera.single() {
        particles.viewer = camera.translation();
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Particles>()
        .init_resource::<ParticleSun>()
        .add_systems(First, tick.after(bevy::time::TimeSystems));
    frame::plugin(app);
    draw::plugin(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hot_things_go_from_red_to_white_to_blue() {
        let (ember, bulb, arc) = (glow(1200.0, 1.0), glow(3000.0, 1.0), glow(11_000.0, 1.0));
        assert!(ember.red > ember.green * 4.0 && ember.blue < 0.02);
        assert!(bulb.green > ember.green && bulb.blue > ember.blue);
        assert!(arc.blue > arc.red);
    }

    #[test]
    fn counts_follow_quality_and_distance() {
        let mut particles = Particles {
            amount: 1.0,
            ..default()
        };
        let mut mean = |distance: f32, wanted| {
            (0..2000)
                .map(|_| particles.count(Vec3::X * distance, wanted) as f32)
                .sum::<f32>()
                / 2000.0
        };
        assert!((mean(10.0, 0.3) - 0.3).abs() < 0.05);
        assert!((mean(10.0, 12.0) - 12.0).abs() < 0.2);
        assert!(mean(200.0, 12.0) < 4.0);
    }
}

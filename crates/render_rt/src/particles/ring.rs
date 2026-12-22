//! Particles in memory: how one looks to the GPU, and the ring buffer they live in.

use super::{Puff, PuffLook, Spark};
use bevy::prelude::*;
use bytemuck::{Pod, Zeroable};

/// One particle as the shaders read it. Same fields as `Particle` in `types.wesl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(super) struct GpuParticle {
    pub position: [f32; 3],
    /// On the particle clock.
    pub birth: f32,
    pub velocity: [f32; 3],
    pub life: f32,
    pub axis: [f32; 3],
    pub floor: f32,
    pub size: [f32; 2],
    pub drag: f32,
    pub lift: f32,
    /// Puffs: surface colour and opacity. Sparks: nits.
    pub color: [f32; 4],
    /// Puffs: swirl, spin, heat, unused. Sparks: stretch, bounce, fade, unused.
    pub params: [f32; 4],
    pub kind: u32,
    pub seed: u32,
    /// Puffs: shares of sunlight and room light as two 16-bit fractions.
    pub light: u32,
    pub pad: u32,
}

/// A floor that nothing ever reaches, but that shaders can still calculate with.
const NO_FLOOR: f32 = -1.0e6;

impl GpuParticle {
    /// `now` is the absolute clock; births are made relative when they reach the renderer.
    pub fn from_puff(puff: &Puff, now: f64, seed: u32) -> Self {
        let share = |x: f32| (x.clamp(0.0, 1.0) * 65535.0) as u32;
        Self {
            position: puff.position.to_array(),
            birth: (now % CLOCK_WRAP) as f32 + puff.delay,
            velocity: puff.velocity.to_array(),
            life: puff.life.max(0.01),
            axis: puff.axis.to_array(),
            floor: puff.floor.max(NO_FLOOR),
            size: puff.size,
            drag: puff.drag,
            lift: puff.lift,
            color: [
                puff.color.red,
                puff.color.green,
                puff.color.blue,
                puff.opacity,
            ],
            params: [puff.swirl, puff.spin, puff.heat, 0.0],
            kind: puff.look as u32,
            seed,
            light: share(puff.light[0]) | share(puff.light[1]) << 16,
            pad: 0,
        }
    }

    pub fn from_spark(spark: &Spark, now: f64, seed: u32) -> Self {
        Self {
            position: spark.position.to_array(),
            birth: (now % CLOCK_WRAP) as f32 + spark.delay,
            velocity: spark.velocity.to_array(),
            life: spark.life.max(0.01),
            axis: spark.axis.to_array(),
            floor: spark.floor.max(NO_FLOOR),
            size: spark.size,
            drag: spark.drag,
            lift: spark.lift,
            color: [spark.color.red, spark.color.green, spark.color.blue, 1.0],
            params: [spark.stretch, spark.bounce, spark.fade, 0.0],
            kind: spark.shape as u32,
            seed,
            light: 0,
            pad: 0,
        }
    }

    fn alive(&self, now: f32) -> bool {
        let age = clock_difference(now, self.birth);
        age < self.life
    }

    /// Where it is now, without the small detours (swirl, bounces).
    fn rough_position(&self, now: f32) -> Vec3 {
        let age = clock_difference(now, self.birth).max(0.0);
        fly(
            Vec3::from(self.position),
            Vec3::from(self.velocity),
            self.lift,
            self.drag,
            age,
        )
    }

    fn is_flake(&self) -> bool {
        self.kind >= PuffLook::Fibre as u32
    }
}

/// The particle clock starts over after this many seconds, so ages stay exact in 32 bits however long
/// the game runs. The shaders know the same number.
pub(super) const CLOCK_WRAP: f64 = 4096.0;

/// `now - birth` on the wrapping clock. Negative for a particle that is not born yet.
pub(super) fn clock_difference(now: f32, birth: f32) -> f32 {
    let wrap = CLOCK_WRAP as f32;
    let raw = now - birth;
    if raw < -wrap / 2.0 {
        raw + wrap
    } else if raw > wrap / 2.0 {
        raw - wrap
    } else {
        raw
    }
}

/// Free flight with air drag. The same formula as `fly` in `types.wesl`.
pub(super) fn fly(position: Vec3, velocity: Vec3, lift: f32, drag: f32, age: f32) -> Vec3 {
    let k = drag.max(1e-3);
    let slowed = (1.0 - (-k * age).exp()) / k;
    let fall = if k * age < 0.05 {
        0.5 * age * age
    } else {
        (age - slowed) / k
    };
    position + velocity * slowed + Vec3::Y * (lift * fall)
}

/// A ring buffer. New particles overwrite the oldest ones when it is full.
#[derive(Debug, Default)]
pub(super) struct Ring {
    data: Vec<GpuParticle>,
    /// Number of particles ever written. The next one goes to `written % capacity`.
    written: u64,
    /// Everything before this is dead.
    oldest: u64,
}

impl Ring {
    pub fn new(capacity: usize) -> Self {
        Self {
            data: vec![GpuParticle::zeroed(); capacity],
            written: 0,
            oldest: 0,
        }
    }

    /// Adds particles and returns the index ranges that changed: at most two, because the ring wraps.
    pub fn push(&mut self, new: &[GpuParticle]) -> [std::ops::Range<usize>; 2] {
        let capacity = self.data.len();
        let new = &new[new.len().saturating_sub(capacity)..];
        let start = (self.written % capacity as u64) as usize;
        let first = new.len().min(capacity - start);
        self.data[start..start + first].copy_from_slice(&new[..first]);
        self.data[..new.len() - first].copy_from_slice(&new[first..]);
        self.written += new.len() as u64;
        self.oldest = self
            .oldest
            .max(self.written.saturating_sub(capacity as u64));
        [start..start + first, 0..new.len() - first]
    }

    pub fn slice(&self, range: std::ops::Range<usize>) -> &[GpuParticle] {
        &self.data[range]
    }

    /// Slots of everything that is alive and born.
    pub fn living(&mut self, now: f32, out: &mut Vec<u32>) {
        out.clear();
        let capacity = self.data.len() as u64;
        while self.oldest < self.written && !self.data[(self.oldest % capacity) as usize].alive(now)
        {
            self.oldest += 1;
        }
        for index in self.oldest..self.written {
            let slot = (index % capacity) as usize;
            let particle = &self.data[slot];
            if particle.alive(now) && clock_difference(now, particle.birth) >= 0.0 {
                out.push(slot as u32);
            }
        }
    }

    /// Sorts slots from far to near, as see-through things must be drawn.
    pub fn sort_far_to_near(
        &self,
        slots: &mut Vec<u32>,
        keys: &mut Vec<(f32, u32)>,
        now: f32,
        eye: Vec3,
        forward: Vec3,
    ) {
        keys.clear();
        keys.extend(slots.iter().filter_map(|slot| {
            let particle = &self.data[*slot as usize];
            let depth = (particle.rough_position(now) - eye).dot(forward);
            let radius = particle.size[0].max(particle.size[1]);
            // Flakes have hard edges and look wrong behind smoke they are in front of.
            let nudge = if particle.is_flake() { 0.3 } else { 0.0 };
            (depth > -radius).then_some((depth - nudge, *slot))
        }));
        keys.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        slots.clear();
        slots.extend(keys.iter().map(|(_, slot)| *slot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(birth: f32, life: f32) -> GpuParticle {
        GpuParticle {
            birth,
            life,
            ..GpuParticle::zeroed()
        }
    }

    #[test]
    fn a_full_ring_forgets_the_oldest() {
        let mut ring = Ring::new(4);
        ring.push(&[at(0.0, 9.0), at(1.0, 9.0), at(2.0, 9.0)]);
        let changed = ring.push(&[at(3.0, 9.0), at(4.0, 9.0)]);
        assert_eq!(changed, [3..4, 0..1]);
        let mut slots = Vec::new();
        ring.living(5.0, &mut slots);
        slots.sort_unstable();
        assert_eq!(slots, [0, 1, 2, 3]);
        assert_eq!(ring.slice(0..1)[0].birth, 4.0);
    }

    #[test]
    fn dead_and_unborn_particles_are_left_out() {
        let mut ring = Ring::new(8);
        ring.push(&[at(0.0, 1.0), at(0.0, 5.0), at(3.0, 1.0)]);
        let mut slots = Vec::new();
        ring.living(2.0, &mut slots);
        assert_eq!(slots, [1]);
        ring.living(3.5, &mut slots);
        assert_eq!(slots, [1, 2]);
        ring.living(20.0, &mut slots);
        assert!(slots.is_empty());
        assert_eq!(ring.oldest, ring.written);
    }

    #[test]
    fn the_clock_wraps_without_anybody_noticing() {
        let now = 1.0;
        let birth = CLOCK_WRAP as f32 - 1.0;
        assert_eq!(clock_difference(now, birth), 2.0);
        assert_eq!(clock_difference(birth, now), -2.0);
    }

    #[test]
    fn drag_slows_and_gravity_reaches_a_final_speed() {
        let p = |t| fly(Vec3::ZERO, Vec3::X * 10.0, -50.0, 2.0, t);
        assert!((p(20.0).x - 5.0).abs() < 1e-3);
        let speed = p(20.0).y - p(21.0).y;
        assert!((speed - 25.0).abs() < 0.1, "{speed}");
        // Both formulas for the fall meet where one takes over from the other.
        let (a, b) = (
            fly(Vec3::ZERO, Vec3::ZERO, -50.0, 1.0, 0.0499),
            fly(Vec3::ZERO, Vec3::ZERO, -50.0, 1.0, 0.0501),
        );
        assert!((a.y - b.y).abs() < 2e-3);
    }

    #[test]
    fn far_puffs_are_drawn_first() {
        let mut ring = Ring::new(8);
        let mut particles = [at(0.0, 9.0); 3];
        for (particle, z) in particles.iter_mut().zip([-5.0, -50.0, -20.0]) {
            particle.position = [0.0, 0.0, z];
        }
        ring.push(&particles);
        let (mut slots, mut keys) = (Vec::new(), Vec::new());
        ring.living(1.0, &mut slots);
        ring.sort_far_to_near(&mut slots, &mut keys, 1.0, Vec3::ZERO, Vec3::NEG_Z);
        assert_eq!(slots, [1, 2, 0]);
        ring.living(1.0, &mut slots);
        ring.sort_far_to_near(&mut slots, &mut keys, 1.0, Vec3::ZERO, Vec3::Z);
        assert!(slots.is_empty(), "nothing behind the camera");
    }
}

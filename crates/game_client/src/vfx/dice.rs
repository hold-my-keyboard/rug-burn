//! Random numbers for effects. They need to be cheap and look random, nothing else.

use bevy::prelude::*;
use std::f32::consts::TAU;

/// A small PCG generator.
#[derive(Clone, Copy, Debug)]
pub struct Dice(u64);

impl Default for Dice {
    fn default() -> Self {
        Self(0x853C_49E6_748F_EA9B)
    }
}

impl Dice {
    fn next(&mut self) -> u32 {
        let old = self.0;
        self.0 = old
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(0xDA3E_39CB_94B9_5BDB);
        let x = (((old >> 18) ^ old) >> 27) as u32;
        x.rotate_right((old >> 59) as u32)
    }

    /// 0 to 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// Happens with this probability.
    pub fn chance(&mut self, share: f32) -> bool {
        self.unit() < share
    }

    /// Any direction, length 1.
    pub fn direction(&mut self) -> Vec3 {
        let y = self.range(-1.0, 1.0);
        let r = (1.0 - y * y).max(0.0).sqrt();
        let (s, c) = (self.unit() * TAU).sin_cos();
        Vec3::new(r * c, y, r * s)
    }

    /// A point inside a ball of radius 1.
    pub fn ball(&mut self) -> Vec3 {
        self.direction() * self.unit().cbrt()
    }

    /// A direction within `angle` radians of `axis`, more often near the middle.
    pub fn cone(&mut self, axis: Vec3, angle: f32) -> Vec3 {
        let (side, up) = axis.normalize_or(Vec3::Y).any_orthonormal_pair();
        let axis = axis.normalize_or(Vec3::Y);
        let tilt = angle * self.unit().powf(0.7);
        let (s, c) = (self.unit() * TAU).sin_cos();
        axis * tilt.cos() + (side * c + up * s) * tilt.sin()
    }

    /// A direction on the side of a surface that `normal` points to.
    pub fn away_from(&mut self, normal: Vec3) -> Vec3 {
        let d = self.direction();
        if d.dot(normal) < 0.0 {
            d.reflect(normal)
        } else {
            d
        }
    }

    /// A direction in the plane across `normal`.
    pub fn around(&mut self, normal: Vec3) -> Vec3 {
        let (side, up) = normal.normalize_or(Vec3::Y).any_orthonormal_pair();
        let (s, c) = (self.unit() * TAU).sin_cos();
        side * c + up * s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_cover_their_range() {
        let mut dice = Dice::default();
        let all: Vec<f32> = (0..4000).map(|_| dice.range(2.0, 4.0)).collect();
        let mean = all.iter().sum::<f32>() / all.len() as f32;
        assert!((mean - 3.0).abs() < 0.05);
        assert!(all.iter().all(|x| (2.0..4.0).contains(x)));
    }

    #[test]
    fn directions_keep_their_promise() {
        let mut dice = Dice::default();
        for _ in 0..500 {
            let axis = dice.direction();
            assert!((axis.length() - 1.0).abs() < 1e-4);
            assert!(dice.cone(axis, 0.3).angle_between(axis) <= 0.301);
            assert!(dice.away_from(axis).dot(axis) >= 0.0);
            assert!(dice.around(axis).dot(axis).abs() < 1e-3);
        }
    }
}

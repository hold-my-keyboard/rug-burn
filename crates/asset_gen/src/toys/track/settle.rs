//! What only a whole run can know, and no single segment: the lean builds up long before a curve begins, and the
//! tall wall of a curve goes on for a while behind it.
//!
//! A road leans around its middle, so beside the middle it goes up or down while it twists. Twisting within the
//! 9 units in which a curve begins would throw a car that drives 3 units beside the middle at 80 units/s with ten
//! times its weight, over 40 units it stays down by itself.

use super::route::{RAIL_HEIGHT, Run};
use super::walk::smooth;
use bevy::prelude::*;

/// The lean is averaged over this much road before and behind, twice.
const TWIST_REACH: f32 = 8.0;
/// The tall outer rail of a curve keeps its height for this long before and behind it, and comes down over the
/// second distance: who is too fast for the bend slides along it instead of leaving over the end of it.
const WALL_STAYS: f32 = 10.0;
const WALL_FALLS: f32 = 16.0;

impl Run {
    /// Lets the lean build up and fade gently. Pads, take-offs, loops and both ends stay as they were laid.
    pub(super) fn ease_lean(&mut self) {
        let length = self.length();
        let reach: Vec<f32> = self
            .samples
            .iter()
            .map(|here| {
                let free = self
                    .features
                    .iter()
                    .map(|f| (f.s0 - here.s).max(here.s - f.s1).max(0.0))
                    .fold(TWIST_REACH, f32::min);
                free.min(here.s).min(length - here.s).max(0.0)
            })
            .collect();
        let before: Vec<f32> = self.samples.iter().map(|s| s.bank()).collect();
        let mut lean = before.clone();
        for _ in 0..2 {
            let mut total: Vec<f32> = vec![0.0];
            let mut sum = 0.0;
            for bank in &lean {
                sum += *bank;
                total.push(sum);
            }
            lean = (0..lean.len())
                .map(|i| {
                    let s = self.samples[i].s;
                    let from = self.samples.partition_point(|p| p.s < s - reach[i]).min(i);
                    let to = self
                        .samples
                        .partition_point(|p| p.s <= s + reach[i])
                        .max(i + 1);
                    (total[to] - total[from]) / (to - from) as f32
                })
                .collect();
        }
        for (sample, (new, old)) in self.samples.iter_mut().zip(lean.iter().zip(&before)) {
            sample.up = Quat::from_axis_angle(sample.forward, new - old) * sample.up;
        }
    }

    /// Keeps the tall outer rails of curves up on the road before and behind them.
    pub(super) fn carry_walls_on(&mut self) {
        let extra: Vec<(f32, [f32; 2])> = self
            .samples
            .iter()
            .map(|s| (s.s, s.rails.map(|r| (r - RAIL_HEIGHT).max(0.0))))
            .collect();
        let far = WALL_STAYS + WALL_FALLS;
        for sample in &mut self.samples {
            let here = sample.s;
            let from = extra.partition_point(|(s, _)| *s < here - far);
            for (s, walls) in extra[from..].iter().take_while(|(s, _)| *s <= here + far) {
                let left = 1.0 - smooth(((*s - here).abs() - WALL_STAYS) / WALL_FALLS);
                for (rail, wall) in sample.rails.iter_mut().zip(walls) {
                    *rail = rail.max(RAIL_HEIGHT + wall * left);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Side, Walk};
    use super::*;
    use core_sim::units::GRAVITY;

    #[test]
    fn a_twisting_road_throws_nobody_who_drives_beside_its_middle() {
        const SPEED: f32 = 66.0;
        for radius in [32.0, 45.0, 64.0] {
            let route = Walk::new(Vec3::ZERO, 0.0)
                .straight(60.0)
                .left(radius, 150.0)
                .straight(60.0)
                .finish();
            let run = &route.runs[0];
            for x in [-3.0, 3.0] {
                let height = |s: f32| run.at(s).point(Vec3::X * x).y;
                for i in 1..run.length() as usize - 1 {
                    let s = i as f32;
                    let falls_away = 2.0 * height(s) - height(s - 1.0) - height(s + 1.0);
                    assert!(
                        falls_away * SPEED * SPEED < GRAVITY,
                        "radius {radius}, {x} beside the middle, at {s}: {falls_away}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_curve_keeps_its_lean_and_a_pad_stays_level() {
        let route = Walk::new(Vec3::ZERO, 0.0)
            .straight(20.0)
            .booster(110.0)
            .left(32.0, 180.0)
            .finish();
        let run = &route.runs[0];
        let pad = run.features[0];
        for sample in &run.samples {
            if sample.s >= pad.s0 && sample.s <= pad.s1 {
                assert!(sample.bank().abs() < 1e-3, "{sample:?}");
            }
        }
        let middle = run.at((pad.s1 + run.length()) / 2.0);
        assert!(middle.bank() < -0.5, "{}", middle.bank());
        assert!(run.start().bank().abs() < 1e-3 && run.end().bank().abs() < 1e-3);
    }

    #[test]
    fn the_tall_rail_goes_on_behind_the_curve_until_it_is_opened() {
        let route = Walk::new(Vec3::ZERO, 0.0)
            .straight(60.0)
            .left(38.0, 120.0)
            .straight(60.0)
            .finish();
        let run = &route.runs[0];
        let end = run.length() - 60.0;
        let outer = |s: f32| run.at(s).rails[Side::Right as usize];
        assert!(outer(end + 5.0) > RAIL_HEIGHT + 1.2, "{}", outer(end + 5.0));
        assert!((outer(end + 40.0) - RAIL_HEIGHT).abs() < 1e-3);
        let inner = |s: &super::super::Sample| s.rails[Side::Left as usize];
        assert!(run.samples.iter().all(|s| inner(s) == RAIL_HEIGHT));
        let opened = route.open_rail(0, Side::Right, end, end + 10.0);
        assert!(opened.runs[0].at(end + 5.0).rails[Side::Right as usize] < 0.1);
    }
}

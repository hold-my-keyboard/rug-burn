//! Laying track like a turtle: go straight, turn, climb, loop, jump.
//!
//! Every segment eases into its curve and out of it again (the steering wheel turns, it does not
//! snap), so cars feel no kink where segments meet.

use super::route::{
    Bank, DEFAULT_LANE, End, Feature, FeatureKind, LANE_RANGE, RAIL_HEIGHT, Route, Run, STEP,
    Sample, frame, rails,
};
use super::spline;
use bevy::prelude::*;

/// Distance over which a curve builds up and dies away.
const EASE: f32 = 9.0;
/// Distance over which the climb of a spiral builds up and dies away. Where a road levels out faster than it
/// would fall by itself, cars leave it: at 80 units/s the steepest spiral of the race still holds them.
const CLIMB_EASE: f32 = 52.0;
/// Free space between the two lanes at the foot of a loop.
const LOOP_GAP: f32 = 1.0;
/// Length of a booster pad.
pub const BOOSTER_LENGTH: f32 = 15.0;

/// Builds a [`Route`] segment by segment.
#[derive(Clone, Debug)]
pub struct Walk {
    done: Vec<Run>,
    run: Run,
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    width: f32,
    next_width: f32,
    bank: Bank,
}

/// One eased stretch. Angles in radians.
#[derive(Clone, Copy, Default)]
struct Stretch {
    length: f32,
    /// Heading change, positive to the left.
    turn: f32,
    /// Height gained on top of what the climb angle gives.
    rise: f32,
    /// Change of the climb angle.
    tilt: f32,
    /// Sideways drift to the left.
    shift: f32,
    /// Share of the length used to ease in, and again to ease out.
    ease: f32,
    /// The same for `rise`, where it needs more room than the curve. 0 takes `ease`.
    climb_ease: f32,
}

impl Walk {
    /// Starts on the surface of the road, heading `yaw` radians (0 faces `-Z`, positive is left).
    pub fn new(start: Vec3, yaw: f32) -> Self {
        Self {
            done: Vec::new(),
            run: Run::default(),
            pos: start,
            yaw,
            pitch: 0.0,
            width: DEFAULT_LANE,
            next_width: DEFAULT_LANE,
            bank: Bank::Auto,
        }
    }

    /// Lane width from here on; the road widens over the next segment.
    pub fn width(mut self, width: f32) -> Self {
        self.next_width = width.clamp(LANE_RANGE.0, LANE_RANGE.1);
        if self.run.samples.is_empty() {
            self.width = self.next_width;
        }
        self
    }

    /// How the following curves lean.
    pub fn bank(mut self, bank: Bank) -> Self {
        self.bank = bank;
        self
    }

    /// Finishes the start of the current run.
    pub fn starting(mut self, end: End) -> Self {
        self.run.ends[0] = end;
        self
    }

    /// Where the road is now.
    pub fn here(&self) -> Sample {
        let (forward, up) = frame(self.yaw, self.pitch, 0.0);
        Sample {
            pos: self.pos,
            forward,
            up,
            s: self.run.length(),
            width: self.width,
            rails: [RAIL_HEIGHT; 2],
        }
    }

    /// Goes on in the same direction, climbing if the road does.
    pub fn straight(self, length: f32) -> Self {
        self.stretch(Stretch {
            length,
            ease: 0.25,
            ..default()
        })
    }

    pub fn left(self, radius: f32, degrees: f32) -> Self {
        self.helix(radius, degrees, 0.0)
    }

    pub fn right(self, radius: f32, degrees: f32) -> Self {
        self.helix(radius, -degrees, 0.0)
    }

    /// A curve that climbs (or sinks) by `rise` on the way: spirals and ramps around corners.
    pub fn spiral_left(self, radius: f32, degrees: f32, rise: f32) -> Self {
        self.helix(radius, degrees, rise)
    }

    pub fn spiral_right(self, radius: f32, degrees: f32, rise: f32) -> Self {
        self.helix(radius, -degrees, rise)
    }

    fn helix(self, radius: f32, degrees: f32, rise: f32) -> Self {
        let turn = degrees.to_radians();
        let arc = turn.abs() * radius.max(1.0);
        // Short curves have no room for the full easing.
        let ease = EASE.min(arc * 0.6);
        let length = arc + ease;
        let climb = Stretch {
            length,
            turn,
            rise,
            ease: ease / length,
            climb_ease: (CLIMB_EASE / length).min(0.4),
            ..default()
        };
        self.stretch(climb)
    }

    /// Climbs (or sinks) by `height` over a distance, level at both ends.
    pub fn rise(self, height: f32, length: f32) -> Self {
        self.stretch(Stretch {
            length,
            rise: height,
            ease: 0.4,
            ..default()
        })
    }

    /// Bends the road up or down until it climbs at `degrees`. `radius` is that of the bend.
    pub fn climb_at(self, degrees: f32, radius: f32) -> Self {
        let tilt = degrees.to_radians() - self.pitch;
        let arc = tilt.abs() * radius.max(4.0);
        let ease = (arc * 0.5).min(5.0);
        self.stretch(Stretch {
            length: arc + ease,
            tilt,
            ease: ease / (arc + ease).max(1e-3),
            ..default()
        })
    }

    /// A crest (positive) or dip (negative) this high over a distance.
    pub fn hump(self, height: f32, length: f32) -> Self {
        self.rise(height, length / 2.0).rise(-height, length / 2.0)
    }

    /// Moves over sideways by `offset` (positive is left) in an S-bend.
    pub fn s_bend(self, offset: f32, length: f32) -> Self {
        // Two equal and opposite curves; the angle follows from the wanted offset.
        let half = length / 2.0;
        let angle = (offset / half).clamp(-1.2, 1.2).atan() * 0.98;
        let curve = |turn| Stretch {
            length: half,
            turn,
            ease: 0.45,
            ..default()
        };
        // The turtle walks along the road, so correct the angle until the offset fits.
        let mut angle = angle;
        for _ in 0..6 {
            let trial = self.clone().stretch(curve(angle)).stretch(curve(-angle));
            let left = self.here().left();
            let got = (trial.pos - self.pos).dot(left);
            if got.abs() < 1e-3 {
                break;
            }
            angle *= (offset / got).clamp(0.5, 2.0);
        }
        self.stretch(curve(angle)).stretch(curve(-angle))
    }

    /// A vertical loop. The way out lies beside the way in, to the left for a positive `side`.
    pub fn loop_the_loop(self, radius: f32, side: f32) -> Self {
        let turn = std::f32::consts::TAU;
        let arc = turn * radius;
        let ease = arc * 0.16;
        let shift = (self.width + 2.0 * super::section::OVERHANG + LOOP_GAP) * side.signum();
        let from = self.run.length();
        let mut out = self.stretch(Stretch {
            length: arc + ease,
            tilt: turn,
            shift,
            ease: ease / (arc + ease),
            ..default()
        });
        out.pitch -= turn;
        out.feature(FeatureKind::Loop, from);
        out
    }

    /// A straight stretch with rollers that bring cars to at least `speed`.
    pub fn booster(self, speed: f32) -> Self {
        let from = self.run.length();
        let mut out = self.straight(BOOSTER_LENGTH);
        out.feature(FeatureKind::Booster { speed }, from);
        out
    }

    /// Curves up to a take-off edge that points up by `degrees`.
    pub fn kicker(self, degrees: f32, radius: f32) -> Self {
        let from = self.run.length();
        let mut out = self.climb_at(degrees, radius);
        out.feature(FeatureKind::Launch, from);
        out
    }

    /// Ends the road here and starts again `gap` further on and `drop` lower, sloping down at
    /// `landing_degrees`.
    pub fn jump(mut self, gap: f32, drop: f32, landing_degrees: f32) -> Self {
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
        self.pos += ahead * gap - Vec3::Y * drop;
        self.pitch = -landing_degrees.to_radians();
        let run = std::mem::take(&mut self.run);
        if run.samples.len() > 1 {
            self.done.push(run);
        }
        self
    }

    /// Runs smoothly to a point on the road and arrives with a heading, level.
    pub fn to(self, target: Vec3, yaw: f32) -> Self {
        let end = frame(yaw, 0.0, 0.0).0;
        self.via(&[], target, end)
    }

    /// Like [`to`](Self::to), through more points on the way.
    pub fn via(mut self, points: &[Vec3], target: Vec3, arrive: Vec3) -> Self {
        let mut all = vec![self.pos];
        all.extend_from_slice(points);
        all.push(target);
        let widths = [self.width, self.next_width];
        let samples = spline::samples(
            &all,
            Some(self.here().forward),
            Some(arrive),
            widths,
            self.bank,
        );
        self.run.extend(samples);
        self.width = self.next_width;
        let end = self.run.end();
        self.pos = end.pos;
        self.yaw = end.yaw();
        self.pitch = end.pitch();
        self
    }

    pub fn finish(mut self) -> Route {
        if self.run.samples.len() > 1 {
            self.done.push(self.run);
        }
        for run in &mut self.done {
            run.ease_lean();
            run.carry_walls_on();
        }
        Route { runs: self.done }
    }

    fn feature(&mut self, kind: FeatureKind, from: f32) {
        self.run.features.push(Feature {
            kind,
            s0: from,
            s1: self.run.length(),
        });
    }

    fn stretch(mut self, st: Stretch) -> Self {
        if st.length < STEP {
            return self;
        }
        let steps = (st.length / STEP).ceil() as usize;
        let ds = st.length / steps as f32;
        let ease = st.ease.clamp(0.02, 0.5);
        let climb_ease = st.climb_ease.max(ease).min(0.5);
        let peak = st.turn / (st.length * (1.0 - ease));
        let lean = self.bank.lean(peak) * -st.turn.signum() * f32::from(st.turn != 0.0);
        let outer = rails(peak);
        let (yaw0, pitch0, width0, sin0) = (self.yaw, self.pitch, self.width, self.pitch.sin());
        let climb = |t: f32| {
            let sine = sin0 + st.rise / st.length * pulse(t, climb_ease) / (1.0 - climb_ease);
            if st.tilt == 0.0 && st.rise != 0.0 {
                sine.clamp(-0.95, 0.95).asin()
            } else {
                pitch0 + st.tilt * progress(t, ease)
            }
        };
        let mut positions = vec![self.pos];
        let left = Quat::from_rotation_y(yaw0) * Vec3::NEG_X;
        for i in 0..steps {
            let (t0, t1) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
            let mid = (t0 + t1) / 2.0;
            let (forward, _) = frame(yaw0 + st.turn * progress(mid, ease), climb(mid), 0.0);
            let drift = st.shift * (progress(t1, ease) - progress(t0, ease));
            let last = positions[positions.len() - 1];
            positions.push(last + forward * ds + left * drift);
        }
        let n = positions.len();
        let samples = (0..n).map(|i| {
            let t = i as f32 / steps as f32;
            let strength = pulse(t, ease);
            let (heading, up) = frame(
                yaw0 + st.turn * progress(t, ease),
                climb(t),
                lean * strength,
            );
            let forward = if st.shift == 0.0 {
                heading
            } else {
                (positions[(i + 1).min(n - 1)] - positions[i.saturating_sub(1)])
                    .normalize_or(heading)
            };
            Sample {
                pos: positions[i],
                forward,
                up: (up - forward * forward.dot(up)).normalize_or(up),
                s: 0.0,
                width: width0 + (self.next_width - width0) * smooth(t),
                rails: outer.map(|r| RAIL_HEIGHT + (r - RAIL_HEIGHT) * strength),
            }
        });
        self.run.extend(samples);
        self.pos = positions[n - 1];
        self.yaw += st.turn;
        self.pitch = climb(1.0);
        self.width = self.next_width;
        self
    }
}

pub(super) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 at both ends, 1 in the middle, easing over the first and last `ease` of the way.
fn pulse(t: f32, ease: f32) -> f32 {
    smooth(t.min(1.0 - t) / ease)
}

/// The running total of [`pulse`], scaled to go from 0 to 1.
fn progress(t: f32, ease: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let ramp = |x: f32| {
        let u = (x / ease).min(1.0);
        ease * (u.powi(3) - u.powi(4) / 2.0)
    };
    let total = 1.0 - ease;
    let area = if t < ease {
        ramp(t)
    } else if t <= 1.0 - ease {
        ease / 2.0 + (t - ease)
    } else {
        total - ramp(1.0 - t)
    };
    area / total
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::units::GRAVITY;

    fn assert_smooth(route: &Route) {
        for run in &route.runs {
            for pair in run.samples.windows(2) {
                let (a, b) = (&pair[0], &pair[1]);
                let step = b.s - a.s;
                assert!(step > 0.05 && step < 0.4, "step {step}");
                assert!((a.forward.length() - 1.0).abs() < 1e-3);
                assert!(a.up.dot(a.forward).abs() < 1e-3);
                // No kink sharper than a 6 unit radius.
                let turn = a.forward.angle_between(b.forward);
                assert!(turn < step / 6.0, "turn {turn} over {step} at {}", a.s);
                assert!((b.pos - a.pos).normalize().dot(a.forward) > 0.995);
            }
        }
    }

    #[test]
    fn a_quarter_turn_ends_where_it_should() {
        let route = Walk::new(Vec3::ZERO, 0.0).left(30.0, 90.0).finish();
        let end = route.end();
        assert!(
            end.forward.abs_diff_eq(Vec3::NEG_X, 1e-3),
            "{}",
            end.forward
        );
        // An eased curve ends a little further out than a plain arc.
        assert!((end.pos.x - end.pos.z).abs() < 0.2, "{}", end.pos);
        assert!(end.pos.z < -30.0 && end.pos.z > -36.0);
        assert!(end.bank().abs() < 1e-3);
        // It leans to the inside: the right side is higher in a left turn.
        assert!(route.runs[0].at(route.length() / 2.0).bank() < -0.3);
        assert_smooth(&route);
    }

    #[test]
    fn climbing_gains_the_asked_height_and_ends_level() {
        let route = Walk::new(Vec3::Y * 5.0, 1.0).rise(12.0, 60.0).finish();
        let end = route.end();
        assert!((end.pos.y - 17.0).abs() < 0.05, "{}", end.pos.y);
        assert!(end.pitch().abs() < 1e-3);
        assert_smooth(&route);
        let spiral = Walk::new(Vec3::ZERO, 0.0)
            .spiral_right(28.0, 720.0, -40.0)
            .finish();
        assert!((spiral.end().pos.y + 40.0).abs() < 0.1);
        assert_smooth(&spiral);
    }

    #[test]
    fn nobody_takes_off_at_the_top_of_a_spiral() {
        const SPEED: f32 = 66.0;
        // The spiral up the bookshelf, and one round of the same.
        for (degrees, rise) in [(540.0, 75.0), (360.0, 50.0), (180.0, 20.0)] {
            let route = Walk::new(Vec3::ZERO, 0.0)
                .straight(20.0)
                .spiral_right(38.0, degrees, rise)
                .straight(20.0)
                .finish();
            assert!((route.end().pos.y - rise).abs() < 0.1);
            let run = &route.runs[0];
            let grade = |s: f32| (run.at(s + 1.0).pos.y - run.at(s - 1.0).pos.y) / 2.0;
            for i in 3..run.length() as usize - 3 {
                let s = i as f32;
                let falls_away = (grade(s - 1.0) - grade(s + 1.0)) / 2.0 * SPEED * SPEED;
                assert!(falls_away < GRAVITY, "{degrees}: {falls_away} at {s}");
            }
        }
    }

    #[test]
    fn a_loop_comes_back_beside_itself() {
        let route = Walk::new(Vec3::ZERO, 0.0)
            .straight(10.0)
            .loop_the_loop(14.0, 1.0)
            .straight(10.0)
            .finish();
        assert_smooth(&route);
        let run = &route.runs[0];
        let top = run
            .samples
            .iter()
            .max_by(|a, b| a.pos.y.total_cmp(&b.pos.y))
            .unwrap();
        assert!(top.up.y < -0.95 && top.pos.y > 26.0, "{top:?}");
        let end = route.end();
        assert!(end.pos.y.abs() < 0.3 && end.pos.x < -11.0, "{}", end.pos);
        assert!(end.up.y > 0.999 && end.forward.z < -0.99);
    }

    #[test]
    fn an_s_bend_shifts_by_the_offset() {
        let route = Walk::new(Vec3::ZERO, 0.0).s_bend(16.0, 60.0).finish();
        let end = route.end();
        assert!((end.pos.x + 16.0).abs() < 0.1, "{}", end.pos);
        assert!(end.forward.abs_diff_eq(Vec3::NEG_Z, 1e-3));
        assert_smooth(&route);
    }

    #[test]
    fn jumps_split_the_track_and_can_be_made() {
        let route = Walk::new(Vec3::Y * 20.0, 0.0)
            .straight(20.0)
            .kicker(18.0, 40.0)
            .jump(30.0, 4.0, 14.0)
            .straight(10.0)
            .climb_at(0.0, 40.0)
            .finish();
        assert_eq!(route.runs.len(), 2);
        assert!((route.runs[0].end().pitch().to_degrees() - 18.0).abs() < 0.1);
        let speed = route.jump_speed(0).unwrap();
        assert!((30.0..60.0).contains(&speed), "{speed}");
    }

    #[test]
    fn to_arrives_at_the_target_and_heading() {
        let target = Vec3::new(-60.0, 12.0, -80.0);
        let route = Walk::new(Vec3::ZERO, 0.0).to(target, 1.2).finish();
        let end = route.end();
        assert!(end.pos.distance(target) < 0.05);
        assert!((end.yaw() - 1.2).abs() < 0.02);
        assert!(end.bank().abs() < 0.02);
        assert_smooth(&route);
    }
}

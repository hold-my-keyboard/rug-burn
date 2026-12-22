//! What this client knows about one loose toy, and where that puts it. No systems in here; see
//! [`props`](super::props).

use super::picture::{Pose, TELEPORT};
use crate::protocol::pose::hermite;
use crate::protocol::props::{PropNews, PropPose};
use bevy::prelude::*;
use core_sim::prelude::*;
use std::collections::VecDeque;

/// Ticks of its own past that a toy in our time remembers.
const TRAIL: usize = 64;
/// More news than this about one toy is not worth keeping.
const NEWS: usize = 32;
/// The server talks about a moving toy every four ticks. After a longer silence it lay still.
const NEWS_TICKS: u32 = 4;
const SILENCE: u32 = 12;
/// Without news a moving toy flies on for this long, in seconds.
const FLY_ON: f32 = 0.15;

/// Where a toy is and how it moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Moment {
    pub pose: Pose,
    pub velocity: Vec3,
    pub spin: Vec3,
}

/// What this client knows about a toy.
#[derive(Component, Debug, Default)]
pub(super) struct Toy {
    /// Where the server has it lying, or had it last.
    pub truth: Pose,
    /// Broken or lost.
    pub gone: bool,
    /// What the server said and the picture has not reached yet, oldest first.
    pub news: VecDeque<(u32, PropNews)>,
    /// It has been put where the server has it lying, and may doze off there.
    pub settled: bool,
    /// The tick of the last touch, while it lives in our time.
    pub touched: Option<u32>,
    /// The news up to this tick have been compared with our time.
    pub compared: u32,
    /// Where it was in our time, by tick, oldest first.
    pub trail: VecDeque<(u32, Moment)>,
    pub before_replay: Option<Moment>,
}

/// Whether tick `a` is later than tick `b`. Works across the point where they start from zero again.
pub(super) fn later(a: u32, b: u32) -> bool {
    a.wrapping_sub(b) as i32 > 0
}

pub(super) fn pose_of(pose: &PropPose) -> Pose {
    Pose::new(pose.position, pose.rotation)
}

impl Toy {
    pub fn is_ours(&self) -> bool {
        self.touched.is_some()
    }

    /// Our car has touched it or holds it: from now on it lives in our time. `body` is where it was
    /// until then.
    pub fn touch(&mut self, now: u32, body: Pose) {
        if !self.is_ours() {
            let before = now.wrapping_sub(1);
            self.trail.clear();
            self.compared = before;
            self.remember(
                before,
                Moment {
                    pose: body,
                    ..Moment::default()
                },
            );
        }
        self.touched = Some(now);
    }

    pub fn hear(&mut self, tick: u32, news: PropNews) {
        // What must arrive may come later than what may get lost.
        let at = self
            .news
            .iter()
            .rposition(|(t, _)| !later(*t, tick))
            .map_or(0, |i| i + 1);
        self.news.insert(at, (tick, news));
        while self.news.len() > NEWS {
            self.news.pop_front();
        }
    }

    /// Where it was at the end of a tick in our time. Before the first touch it lay where the first
    /// entry has it.
    pub fn then(&self, tick: u32) -> Option<Moment> {
        let first = self.trail.front()?;
        self.trail
            .iter()
            .rev()
            .find(|(t, _)| !later(*t, tick))
            .or(Some(first))
            .map(|(_, moment)| *moment)
    }

    pub fn remember(&mut self, tick: u32, now: Moment) {
        // In a replay the future is written again.
        while self.trail.back().is_some_and(|(t, _)| !later(tick, *t)) {
            self.trail.pop_back();
        }
        self.trail.push_back((tick, now));
        while self.trail.len() > TRAIL {
            self.trail.pop_front();
        }
    }

    /// Follows the server's time up to a tick. Returns where the toy is then, or nothing when it is
    /// gone.
    pub fn follow(&mut self, tick: u32, part: f32) -> Option<Moment> {
        while let Some((t, news)) = self.news.front()
            && !later(*t, tick)
        {
            // The one that is still needed for blending or flying on stays.
            let last_of_a_flight = matches!(news, PropNews::Moving(_))
                && self.news.get(1).is_none_or(|(next, _)| later(*next, tick));
            self.gone = matches!(news, PropNews::Gone);
            if let PropNews::Moving(pose) | PropNews::Resting(pose) = news {
                self.truth = pose_of(pose);
            }
            if last_of_a_flight {
                break;
            }
            self.news.pop_front();
        }
        if self.gone {
            return None;
        }
        let still = |pose: Pose| Moment {
            pose,
            ..Moment::default()
        };
        let resting = PropPose {
            position: self.truth.position,
            rotation: self.truth.rotation,
            velocity: Vec3::ZERO,
        };
        // The flight we are in: from the news before to the news after.
        let (from_tick, from, next) = match self.news.front() {
            Some((t, PropNews::Moving(pose))) if !later(*t, tick) => (*t, *pose, self.news.get(1)),
            first => (tick, resting, first),
        };
        let Some((to_tick, to)) = next else {
            if from.velocity == Vec3::ZERO {
                return Some(still(pose_of(&from)));
            }
            let late = ((tick.wrapping_sub(from_tick) as f32 + part) * TICK).min(FLY_ON);
            return Some(Moment {
                pose: Pose::new(from.position + from.velocity * late, from.rotation),
                velocity: from.velocity,
                spin: Vec3::ZERO,
            });
        };
        let (PropNews::Moving(to) | PropNews::Resting(to)) = to else {
            return Some(still(pose_of(&from)));
        };
        let gap = to_tick.wrapping_sub(from_tick);
        let from_tick = if from.velocity == Vec3::ZERO || gap > SILENCE {
            to_tick.wrapping_sub(NEWS_TICKS)
        } else {
            from_tick
        };
        if later(from_tick, tick) {
            return Some(still(pose_of(&from)));
        }
        let span = to_tick.wrapping_sub(from_tick).max(1) as f32;
        let seconds = span * TICK;
        // The server has put it somewhere else, like a marble that starts its run again. It is there
        // when the time comes, and nobody sees it fly.
        let fastest = from.velocity.length().max(to.velocity.length());
        if from.position.distance(to.position) > TELEPORT + fastest * seconds {
            return Some(still(pose_of(&from)));
        }
        let t = ((tick.wrapping_sub(from_tick) as f32 + part) / span).clamp(0.0, 1.0);
        let position = hermite(
            from.position,
            from.velocity * seconds,
            to.position,
            to.velocity * seconds,
            t,
        );
        let velocity = from.velocity.lerp(to.velocity, t);
        Some(Moment {
            pose: Pose::new(position, from.rotation.slerp(to.rotation, t)),
            velocity,
            spin: Vec3::ZERO,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moving(x: f32, speed: f32) -> PropNews {
        PropNews::Moving(PropPose {
            position: Vec3::X * x,
            rotation: Quat::IDENTITY,
            velocity: Vec3::X * speed,
        })
    }

    fn resting(x: f32) -> PropNews {
        PropNews::Resting(PropPose {
            position: Vec3::X * x,
            ..default()
        })
    }

    fn x(toy: &mut Toy, tick: u32) -> f32 {
        toy.follow(tick, 0.0).unwrap().pose.position.x
    }

    #[test]
    fn a_toy_follows_the_server_from_rest_to_rest() {
        let speed = 30.0;
        let mut toy = Toy::default();
        toy.hear(104, moving(1.0, speed));
        toy.hear(108, moving(3.0, speed));
        assert_eq!(x(&mut toy, 90), 0.0, "nobody has pushed it yet");
        let half = x(&mut toy, 102);
        assert!(half > 0.0 && half < 1.0, "{half}");
        assert!((x(&mut toy, 106) - 2.0).abs() < 0.05);
        // The next message is late: it flies on, but not for ever.
        assert!((x(&mut toy, 112) - 5.0).abs() < 1e-3);
        assert!((x(&mut toy, 300) - (3.0 + speed * FLY_ON)).abs() < 1e-3);
        toy.hear(112, resting(4.0));
        assert_eq!(x(&mut toy, 301), 4.0);
        assert!(toy.news.is_empty());
        assert_eq!(toy.follow(400, 0.0).unwrap().velocity, Vec3::ZERO);
    }

    #[test]
    fn a_broken_toy_is_gone_until_the_server_brings_it_back() {
        let mut toy = Toy::default();
        toy.hear(10, PropNews::Gone);
        assert!(toy.follow(5, 0.0).is_some() && toy.follow(10, 0.0).is_none());
        toy.hear(500, resting(7.0));
        assert!(toy.follow(400, 0.0).is_none());
        assert_eq!(x(&mut toy, 500), 7.0);
    }

    #[test]
    fn a_marble_starts_again_without_flying_back() {
        let mut toy = Toy::default();
        toy.hear(100, resting(80.0));
        assert_eq!(x(&mut toy, 100), 80.0);
        toy.hear(200, moving(0.0, 20.0));
        assert_eq!(x(&mut toy, 199), 80.0);
        assert!(x(&mut toy, 200).abs() < 1e-3);
    }

    #[test]
    fn the_first_touch_remembers_where_it_lay() {
        let mut toy = Toy::default();
        let lay = Pose::new(Vec3::X * 5.0, Quat::IDENTITY);
        toy.touch(100, lay);
        assert!(toy.is_ours() && toy.compared == 99);
        assert_eq!(toy.then(100).unwrap().pose, lay);
        // The second touch changes nothing about that.
        toy.touch(104, Pose::new(Vec3::X * 9.0, Quat::IDENTITY));
        assert_eq!((toy.touched, toy.trail.len()), (Some(104), 1));
    }

    #[test]
    fn late_news_finds_its_place() {
        let mut toy = Toy::default();
        toy.hear(20, moving(2.0, 1.0));
        toy.hear(10, resting(1.0));
        let ticks: Vec<_> = toy.news.iter().map(|(t, _)| *t).collect();
        assert_eq!(ticks, [10, 20]);
        for tick in 0..200 {
            toy.hear(tick, resting(0.0));
        }
        assert_eq!(toy.news.len(), NEWS);
    }

    #[test]
    fn a_replay_writes_the_past_again() {
        let mut toy = Toy::default();
        let at = |x: f32| Moment {
            pose: Pose::new(Vec3::X * x, Quat::IDENTITY),
            ..default()
        };
        for tick in 5..10 {
            toy.remember(tick, at(tick as f32));
        }
        toy.remember(7, at(70.0));
        assert_eq!(toy.trail.len(), 3);
        assert_eq!(toy.then(7), Some(at(70.0)));
        assert_eq!(toy.then(6), Some(at(6.0)));
        assert_eq!(toy.then(1), Some(at(5.0)), "before the first touch");
    }
}

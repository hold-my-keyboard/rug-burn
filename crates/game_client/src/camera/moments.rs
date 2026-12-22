//! What the camera shows at which moment of the match.
//!
//! [`Director`] picks a [`View`] every frame. It knows nothing about lenses: it only looks at the
//! match, the seats and the last wreck.

use super::math::ease;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Seconds the camera stays with the remains of the player's car before it shows who did it.
const WRECK_TIME: f32 = 1.5;
/// A look at the one who did it lasts at least this long, or it is only a flicker.
const LEAST_LOOK: f32 = 0.9;
/// Seconds without a car after which the player counts as a spectator. Longer than a respawn takes.
const WAITING_TIME: f32 = 4.5;
/// Seconds the picture stays when the car in it is wrecked, to watch it burn.
const LINGER: f32 = 1.6;
/// The flight to the car is over this many seconds before the green light.
const ARRIVED: f32 = 0.35;
/// The countdown on the screen may differ by this much from the one in the match before the flight
/// jumps.
const CLOCK_SLACK: f32 = 0.35;

/// Whose picture this is.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Resource)]
pub enum View {
    /// The camera belongs to somebody else: a menu, the garage, the podium, or the command line.
    #[default]
    Off,
    /// Flying to the player's car during the countdown.
    Arrival,
    /// Behind the player's car.
    Drive,
    /// Circling what is left of the player's car.
    Wreck,
    /// Behind the one who wrecked the player.
    Killer(SlotId),
    /// Behind somebody else, because the player has no car.
    Spectate(SlotId),
    /// Circling the player's car after the final whistle.
    Finale,
    /// Flying freely with the keys, to take pictures. The whole interface should be hidden.
    Free,
}

impl View {
    /// The player looks over the roof of the own car and aims.
    pub fn is_driving(self) -> bool {
        self == Self::Drive
    }

    /// The seat behind whose car the camera is, when it is not the player's own.
    pub fn watched(self) -> Option<SlotId> {
        match self {
            Self::Killer(slot) | Self::Spectate(slot) => Some(slot),
            _ => None,
        }
    }
}

/// How the player lost the last car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loss {
    pub point: Vec3,
    pub by: Option<SlotId>,
    age: f32,
}

/// What there is to show.
#[derive(Clone, Copy, Debug)]
pub struct Stage<'a> {
    /// The player has a car.
    pub own_car: bool,
    pub phase: MatchPhase,
    /// Seconds left of the countdown.
    pub clock: f32,
    /// Seconds until the player gets the next car.
    pub next_car: f32,
    /// Everybody else who has a car, the best first.
    pub cars: &'a [SlotId],
}

/// Picks the view.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Director {
    loss: Option<Loss>,
    /// Seconds without a car.
    waited: f32,
    /// Seconds since the car of somebody we watch was wrecked.
    lingered: f32,
    /// The countdown, smooth on fast screens, and how long it was when the flight began.
    clock: f32,
    flight: f32,
}

impl Director {
    /// The player's car is gone.
    pub fn lose(&mut self, point: Vec3, by: Option<SlotId>) {
        self.loss = Some(Loss {
            point,
            by,
            age: 0.0,
        });
    }

    /// Where the player's last car ended, and how many seconds ago.
    pub fn wreck(&self) -> Option<(Vec3, f32)> {
        self.loss.map(|l| (l.point, l.age))
    }

    /// Share of the flight to the car that is still ahead: 1 at its start, 0 when it is over.
    pub fn flight_left(&self) -> f32 {
        ((self.clock - ARRIVED) / (self.flight - ARRIVED).max(0.1)).clamp(0.0, 1.0)
    }

    /// The view for this frame. `now` is the last one, `step` says how many cars further the player
    /// wants to look while watching others.
    pub fn choose(&mut self, stage: &Stage, now: View, step: i32, dt: f32) -> View {
        if stage.own_car {
            self.loss = None;
            self.waited = 0.0;
            return match stage.phase {
                MatchPhase::Countdown if self.count_down(stage.clock, now, dt) => View::Arrival,
                MatchPhase::Over => View::Finale,
                _ => View::Drive,
            };
        }
        self.waited += dt;
        if let Some(loss) = &mut self.loss
            && self.waited < WAITING_TIME
        {
            loss.age += dt;
            let Some(by) = loss.by else {
                return View::Wreck;
            };
            let turn = loss.age >= WRECK_TIME && stage.next_car > LEAST_LOOK;
            // Once there the picture stays, even when somebody gets him in turn.
            let there = now == View::Killer(by);
            return if there || (turn && stage.cars.contains(&by)) {
                View::Killer(by)
            } else {
                View::Wreck
            };
        }
        self.spectate(stage.cars, now, step, dt)
    }

    /// Who did it, while the player looks at the remains.
    pub fn culprit(&self) -> Option<SlotId> {
        self.loss.and_then(|l| l.by)
    }

    /// Runs the clock of the flight. False when there is no time left to fly.
    fn count_down(&mut self, clock: f32, now: View, dt: f32) -> bool {
        if now != View::Arrival {
            // The player drives already, or the countdown is nearly over: too late to begin.
            if now == View::Drive || clock < 2.0 * ARRIVED {
                return false;
            }
            self.flight = clock;
            self.clock = clock;
        }
        self.clock -= dt;
        let error = clock - self.clock;
        self.clock += if error.abs() > CLOCK_SLACK {
            error
        } else {
            error * ease(3.0, dt)
        };
        self.clock > ARRIVED
    }

    fn spectate(&mut self, cars: &[SlotId], now: View, step: i32, dt: f32) -> View {
        let Some(best) = cars.first() else {
            // Nobody left to look at: keep the picture.
            return now;
        };
        let place = now
            .watched()
            .and_then(|slot| cars.iter().position(|c| *c == slot));
        let Some(place) = place else {
            self.lingered += dt;
            if now.watched().is_some() && step == 0 && self.lingered < LINGER {
                return now;
            }
            return View::Spectate(*best);
        };
        self.lingered = 0.0;
        let next = (place as i32 + step).rem_euclid(cars.len() as i32) as usize;
        View::Spectate(cars[next])
    }
}

/// Where the camera is on its way to the car, compared to its place behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    /// Radians around the car, and up.
    pub turn: f32,
    pub pitch: f32,
    /// How many times further away.
    pub stretch: f32,
}

impl Flight {
    /// The camera comes from high up in front of the car, passes its side and settles behind it.
    /// `side` is 1 or -1.
    pub fn at(left: f32, side: f32) -> Self {
        let u = 1.0 - left.clamp(0.0, 1.0);
        // Starts and ends at rest, and spends most of the time close to the car.
        let done = u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
        let rest = 1.0 - done;
        Self {
            turn: side * 2.5 * rest,
            pitch: -0.40 * rest,
            stretch: 1.0 + 4.2 * rest * rest,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const CARS: [SlotId; 3] = [SlotId(4), SlotId(2), SlotId(7)];

    fn stage(own_car: bool, phase: MatchPhase, clock: f32) -> Stage<'static> {
        Stage {
            own_car,
            phase,
            clock,
            next_car: 3.0,
            cars: &CARS,
        }
    }

    /// Runs for some seconds and lists the views in the order they came.
    fn run(director: &mut Director, view: &mut View, stage: &Stage, seconds: f32) -> Vec<View> {
        let mut seen = vec![*view];
        for _ in 0..(seconds / DT).round() as usize {
            *view = director.choose(stage, *view, 0, DT);
            if seen.last() != Some(view) {
                seen.push(*view);
            }
        }
        seen
    }

    #[test]
    fn a_match_from_the_countdown_to_the_whistle() {
        let mut director = Director::default();
        let mut view = View::Off;
        let mut left = Vec::new();
        for i in 0..180 {
            let clock = 3.0 - i as f32 * DT;
            view = director.choose(&stage(true, MatchPhase::Countdown, clock), view, 0, DT);
            left.push(director.flight_left());
            // Give or take a few frames, because the flight has a clock of its own.
            if (clock - ARRIVED).abs() > 0.05 {
                assert_eq!(view == View::Drive, clock < ARRIVED, "{clock}");
            }
        }
        assert!(left[0] > 0.98 && left.windows(2).all(|w| w[1] <= w[0]));
        assert_eq!(*left.last().unwrap(), 0.0);
        let live = stage(true, MatchPhase::Live, 100.0);
        assert_eq!(run(&mut director, &mut view, &live, 1.0), [View::Drive]);

        // Wrecked by number 2: first the remains, then the one who did it, then a new car.
        director.lose(Vec3::X, Some(SlotId(2)));
        let gone = stage(false, MatchPhase::Live, 100.0);
        assert_eq!(
            run(&mut director, &mut view, &gone, 2.0),
            [View::Drive, View::Wreck, View::Killer(SlotId(2))]
        );
        // Somebody gets him in turn: that is worth watching.
        let avenged = Stage {
            cars: &CARS[..1],
            ..gone
        };
        assert_eq!(
            run(&mut director, &mut view, &avenged, 1.0),
            [View::Killer(SlotId(2))]
        );
        assert_eq!(
            run(&mut director, &mut view, &live, 0.5).last(),
            Some(&View::Drive)
        );
        let over = stage(true, MatchPhase::Over, 0.0);
        assert_eq!(
            run(&mut director, &mut view, &over, 0.5).last(),
            Some(&View::Finale)
        );
    }

    #[test]
    fn falling_out_of_the_room_blames_nobody() {
        let mut director = Director::default();
        let mut view = View::Drive;
        director.lose(Vec3::ZERO, None);
        let gone = stage(false, MatchPhase::Live, 100.0);
        assert_eq!(
            run(&mut director, &mut view, &gone, 3.0),
            [View::Drive, View::Wreck]
        );
        // Whoever is out for good watches the leader.
        run(&mut director, &mut view, &gone, 3.0);
        assert_eq!(view, View::Spectate(SlotId(4)));
    }

    #[test]
    fn a_quick_respawn_leaves_no_time_to_look_at_the_culprit() {
        let mut director = Director::default();
        let mut view = View::Drive;
        director.lose(Vec3::ZERO, Some(SlotId(2)));
        let mut race = stage(false, MatchPhase::Live, 100.0);
        for i in 0..120 {
            race.next_car = 2.0 - i as f32 * DT;
            view = director.choose(&race, view, 0, DT);
            assert_eq!(view, View::Wreck);
        }
    }

    #[test]
    fn spectators_step_through_the_cars() {
        let mut director = Director::default();
        let live = stage(false, MatchPhase::Live, 100.0);
        let mut view = director.choose(&live, View::Off, 0, DT);
        assert_eq!(view, View::Spectate(SlotId(4)));
        for (step, slot) in [(1, 2), (1, 7), (1, 4), (-1, 7)] {
            view = director.choose(&live, view, step, DT);
            assert_eq!(view, View::Spectate(SlotId(slot)));
        }
        // The one we look at is wrecked: a last look, then on to the leader.
        let rest = Stage {
            cars: &CARS[..2],
            ..live
        };
        assert_eq!(run(&mut director, &mut view, &rest, 1.0).len(), 1);
        run(&mut director, &mut view, &rest, 1.0);
        assert_eq!(view, View::Spectate(SlotId(4)));
        // Unless the player is in a hurry.
        let rest = Stage {
            cars: &CARS[1..],
            ..live
        };
        view = director.choose(&rest, view, 1, DT);
        assert_eq!(view, View::Spectate(SlotId(2)));
        // Nobody left: the picture stays.
        let empty = Stage { cars: &[], ..live };
        assert_eq!(director.choose(&empty, view, 1, DT), view);
    }

    #[test]
    fn the_flight_ends_exactly_behind_the_car() {
        let start = Flight::at(1.0, 1.0);
        assert!(start.stretch > 4.0 && start.turn > 2.0 && start.pitch < -0.3);
        let end = Flight::at(0.0, -1.0);
        assert!(end.turn.abs() < 1e-5 && end.pitch.abs() < 1e-5);
        assert!((end.stretch - 1.0).abs() < 1e-5);
    }
}

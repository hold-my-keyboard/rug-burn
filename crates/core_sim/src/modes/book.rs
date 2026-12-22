//! The authority's private memory of a match. Nothing in here is replicated: clients see the result
//! through [`MatchState`](super::MatchState) and [`Score`](super::Score).

use super::course::Course;
use super::state::StartMatch;
use crate::rng::SimRng;
use crate::vehicle::{MAX_SLOTS, SlotId};
use bevy::prelude::*;
use smallvec::SmallVec;

/// Seconds between two resets of the same car.
const RESET_PAUSE: f32 = 3.0;

/// Damage one rival has done to the current car of a seat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitRecord {
    pub by: SlotId,
    pub damage: f32,
    /// Match time of the latest hit.
    pub last: f32,
}

/// What the match remembers about one seat between ticks. Goes away with the seat.
#[derive(Component, Clone, Debug, Default)]
pub struct SeatBook {
    /// Cars this seat has had. 0 = the first one is still to come.
    pub cars: u16,
    /// Place on the starting grid of a race, 0 = pole.
    pub grid: u8,
    /// Seconds a car has been due while there was no room for it.
    pub waiting: f32,

    /// Where the car was last tick. Empty after a new start, so a jump is not taken for driving.
    pub last_pos: Option<Vec3>,
    /// Where the last car was wrecked.
    pub died_at: Option<Vec3>,
    /// Who hurt the current car.
    pub hits: SmallVec<[HitRecord; 4]>,
    /// How often this seat has wrecked every other seat.
    pub victims: [u16; MAX_SLOTS],

    /// Where the car was when the clock for "going nowhere" started.
    pub anchor: Vec3,
    /// Seconds the driver has been trying to move without getting anywhere.
    pub stuck: f32,
    /// Seconds spent on the roof or a side.
    pub tipped: f32,
    /// Seconds the reset button has been held.
    pub reset_held: f32,
    /// Seconds until the car may be put back again.
    pub reset_pause: f32,
    /// The car is to be put back on the floor or the course.
    pub rescue: bool,
    /// Race: how often the car was wrecked or put back since the last gate.
    pub setbacks: u8,
    /// Race: how far from the last gate towards the next one it has come, setbacks or not.
    pub reached: f32,
    /// Seconds the car has been standing still.
    pub idle: f32,

    /// Seconds in the air without a break.
    pub airborne: f32,

    /// Race: units along the course since the start, laps included.
    pub progress: f32,
    /// Race: went through a later gate without this one. Counts as the wrong way until it turns back.
    pub missed_gate: bool,
    /// Race: seconds of driving the wrong way, or of driving the right way again.
    pub turning: f32,
    /// Race: seconds spent somewhere below the course.
    pub fallen: f32,
}

impl SeatBook {
    /// Forget everything about the last car: a new one is here, or the same one in a new place.
    pub fn moved(&mut self, to: Vec3) {
        self.waiting = 0.0;
        self.last_pos = None;
        self.anchor = to;
        self.stuck = 0.0;
        self.tipped = 0.0;
        self.reset_held = 0.0;
        self.reset_pause = RESET_PAUSE;
        self.rescue = false;
        self.idle = 0.0;
        self.airborne = 0.0;
        self.missed_gate = false;
        self.turning = 0.0;
        self.fallen = 0.0;
    }

    /// Remembers a hit, for assists.
    pub fn note_hit(&mut self, by: SlotId, damage: f32, now: f32) {
        match self.hits.iter_mut().find(|h| h.by == by) {
            Some(record) => {
                record.damage += damage;
                record.last = now;
            }
            None => self.hits.push(HitRecord {
                by,
                damage,
                last: now,
            }),
        }
    }
}

/// Book-keeping of the match as a whole.
#[derive(Resource, Debug)]
pub struct Ledger {
    /// The match flow's own random numbers. Seeded with the match but never shared with weapons, so
    /// a stray shot does not change who spawns where.
    pub rng: SimRng,
    /// A match that waits for the arena to be ready.
    pub request: Option<StartMatch>,
    pub first_wreck: bool,
    /// Who was alone in front when somebody last was.
    pub leader: Option<SlotId>,
    pub leading_team: Option<u8>,
    /// Match time each spawn point was last used, by index into the arena's spawn points.
    pub spawn_used: Vec<f32>,

    /// Seconds each team has held the capture zone.
    pub team_seconds: [f32; 2],
    /// Who holds the zone, or held it last, and for how many seconds without a break.
    pub zone_holder: Option<ZoneHolder>,
    pub zone_held: f32,
    /// The holder that was announced last.
    pub zone_called: Option<ZoneHolder>,

    /// The line the race follows. Empty in every other mode.
    pub course: Course,
    /// Match time at which the first racer passed each gate, counted through all laps.
    pub pace: Vec<f32>,
    /// Racers who have crossed the finish line.
    pub finished: u8,
    pub fastest_lap: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneHolder {
    Seat(SlotId),
    Team(u8),
}

impl Ledger {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: SimRng::seeded(seed ^ MODES_SALT),
            request: None,
            first_wreck: false,
            leader: None,
            leading_team: None,
            spawn_used: Vec::new(),
            team_seconds: [0.0; 2],
            zone_holder: None,
            zone_held: 0.0,
            zone_called: None,
            course: Course::default(),
            pace: Vec::new(),
            finished: 0,
            fastest_lap: 0.0,
        }
    }
}

impl Default for Ledger {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Mixed into the seed so the match flow does not replay the weapons' random numbers.
const MODES_SALT: u64 = 0x5EA7_C0DE_D00D_F00D;

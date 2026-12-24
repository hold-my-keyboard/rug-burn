//! Follows every car and writes down what it does.

use avian3d::prelude::*;
use bevy::prelude::*;
use bot_ai::field::Field;
use bot_ai::roads::RoadMap;
use bot_ai::{Brain, Goal, Mood};
use core_sim::modes::SeatStats;
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;
use std::collections::{BTreeMap, VecDeque};
use std::time::Instant;

/// A car that wants to drive but gets no farther than this in [`WINDOW`] seconds is stuck.
const STUCK_WITHIN: f32 = 3.0;
const WINDOW: f32 = 3.0;
/// Slower wishes than this are no wish to drive.
const WANTS_TO_DRIVE: f32 = 3.0;
/// Positions kept per second.
const SAMPLES: f32 = 10.0;

/// Tries and arrivals on one road.
#[derive(Clone, Copy, Debug, Default)]
pub struct RoadUse {
    pub tries: u32,
    pub done: u32,
}

#[derive(Clone, Debug)]
pub struct CarLog {
    pub shell: Shell,
    pub primary: PrimaryWeapon,
    pub skill: BotSkill,
    pub temper: bot_ai::temper::Temper,
    pub driven: f32,
    pub alive: f32,
    pub stuck: f32,
    pub flipped: f32,
    pub air: f32,
    pub goals: BTreeMap<&'static str, f32>,
    pub zones: BTreeMap<usize, f32>,
    pub score: Score,
    pub damage: f32,
    pub taken: f32,
    pub shots: u32,
    pub hits: u32,
    pub pickups: BTreeMap<String, u32>,
    /// Times the game had to put it back on the road, and times it fell out of the course.
    pub resets: u32,
    pub falls: u32,
    /// Falls that are already on the list of places.
    fallen: u16,
    recent: VecDeque<(Vec3, bool)>,
    road: Option<(u32, f32)>,
}

impl CarLog {
    fn new(shell: Shell, primary: PrimaryWeapon, brain: &Brain) -> Self {
        Self {
            shell,
            primary,
            skill: brain.skill,
            temper: brain.character.temper,
            driven: 0.0,
            alive: 0.0,
            stuck: 0.0,
            flipped: 0.0,
            air: 0.0,
            goals: BTreeMap::new(),
            zones: BTreeMap::new(),
            score: Score::default(),
            damage: 0.0,
            taken: 0.0,
            shots: 0,
            hits: 0,
            pickups: BTreeMap::new(),
            resets: 0,
            falls: 0,
            recent: VecDeque::new(),
            road: None,
            fallen: 0,
        }
    }
}

/// A place where something went wrong.
#[derive(Clone, Copy, Debug)]
pub struct Trouble {
    pub at: Vec3,
    pub shell: Shell,
    pub goal: Goal,
    pub flipped: bool,
}

#[derive(Resource, Default)]
pub struct Log {
    pub watch: Option<u8>,
    /// Print every few ticks, with the pedals.
    pub fine: bool,
    pub cars: [Option<CarLog>; MAX_SLOTS],
    pub roads: BTreeMap<u32, RoadUse>,
    /// Kind, from, to and class of every road that was tried and did not lead where it should.
    pub road_names: BTreeMap<u32, (LinkKind, Vec3, Vec3)>,
    /// How many roads of each kind the arena has.
    pub road_counts: BTreeMap<String, u32>,
    pub road_failures: BTreeMap<(u32, &'static str), u32>,
    /// Weapon, class of the winner, class of the loser.
    pub wrecks: Vec<(DamageSource, Option<Shell>, Shell)>,
    pub troubles: Vec<Trouble>,
    /// Where cars fell off the course: the last place where they still were up there.
    pub falls: Vec<(Vec3, Shell)>,
    pub tracks: Vec<(Vec3, bool)>,
    /// Milliseconds the bots needed per tick.
    pub costs: Vec<f32>,
    pub live: f32,
    pub winner: Option<SlotId>,
    pub winning_team: Option<u8>,
    clock: Option<Instant>,
    ticks: u32,
}

impl Log {
    /// The final scores.
    pub fn finish(&mut self, world: &mut World) {
        let mut seats = world.query::<(&Combatant, &Score, Option<&SeatStats>)>();
        for (seat, score, stats) in seats.iter(world) {
            if let Some(car) = &mut self.cars[seat.slot.0 as usize % MAX_SLOTS] {
                car.score = *score;
                if let Some(stats) = stats {
                    car.resets = u32::from(stats.resets);
                    car.falls = u32::from(stats.falls);
                }
            }
        }
        let state = world.resource::<MatchState>();
        self.winner = state.winner;
        self.winning_team = state.winning_team;
        let map = world.resource::<RoadMap>();
        for road in &map.roads {
            *self.road_counts.entry(kind_name(road.kind)).or_default() += 1;
        }
        for id in self.roads.keys() {
            if let Some(road) = map.roads.get(*id as usize) {
                let (from, to) = (map.node(road.from).position, map.node(road.to).position);
                self.road_names.insert(*id, (road.kind, from, to));
            }
        }
    }
}

/// The kind of a road without its numbers.
pub fn kind_name(kind: LinkKind) -> String {
    match kind {
        LinkKind::Jump { .. } => "Jump".to_owned(),
        other => format!("{other:?}"),
    }
}

pub fn start_clock(mut log: ResMut<Log>) {
    log.clock = Some(Instant::now());
}

pub fn stop_clock(mut log: ResMut<Log>, state: Res<MatchState>) {
    if let (Some(start), MatchPhase::Live) = (log.clock.take(), state.phase) {
        log.costs.push(start.elapsed().as_secs_f32() * 1000.0);
    }
}

pub fn watch(
    mut log: ResMut<Log>,
    state: Res<MatchState>,
    map: Res<RoadMap>,
    field: Res<Field>,
    seats: Query<(&Combatant, &Brain, &Mood, Option<&SeatStats>)>,
    vehicles: Query<(
        &Vehicle,
        &Position,
        &Rotation,
        &LinearVelocity,
        &VehicleState,
        &Health,
        &DriveInput,
        &Loadout,
    )>,
    mut cues: MessageReader<FxCue>,
) {
    let log = &mut *log;
    let shell_of = |slot: SlotId| field.car(slot).map(|c| c.shell);
    for cue in cues.read() {
        match *cue {
            FxCue::Wrecked {
                slot, by, source, ..
            } => {
                if let Some(shell) = shell_of(slot) {
                    log.wrecks.push((source, by.and_then(shell_of), shell));
                }
            }
            FxCue::PickedUp { slot, kind, .. } => {
                if let Some(car) = &mut log.cars[slot.0 as usize % MAX_SLOTS] {
                    *car.pickups.entry(format!("{kind:?}")).or_default() += 1;
                }
            }
            FxCue::Fired {
                slot,
                weapon: DamageSource::Primary(_),
                ..
            } => {
                if let Some(car) = &mut log.cars[slot.0 as usize % MAX_SLOTS] {
                    car.shots += 1;
                }
            }
            FxCue::Hit {
                victim,
                by,
                source,
                amount,
                ..
            } => {
                if let Some(car) = &mut log.cars[victim.0 as usize % MAX_SLOTS] {
                    car.taken += amount;
                }
                if let Some(by) = by
                    && by != victim
                    && let Some(car) = &mut log.cars[by.0 as usize % MAX_SLOTS]
                {
                    car.damage += amount;
                    if matches!(source, DamageSource::Primary(_)) {
                        car.hits += 1;
                    }
                }
            }
            _ => {}
        }
    }
    if state.phase != MatchPhase::Live {
        return;
    }
    log.live += TICK;
    log.ticks += 1;
    let sample = log.ticks.is_multiple_of((TICK_HZ as f32 / SAMPLES) as u32);
    for (seat, brain, mood, stats) in &seats {
        let slot = seat.slot.0 as usize % MAX_SLOTS;
        let car = vehicles.iter().find(|(v, ..)| v.slot == seat.slot);
        let Some((vehicle, at, turn, velocity, motion, health, input, build)) = car else {
            if let Some(car) = &mut log.cars[slot] {
                car.recent.clear();
                car.road = None;
            }
            continue;
        };
        if !health.alive() {
            continue;
        }
        let entry =
            log.cars[slot].get_or_insert_with(|| CarLog::new(vehicle.shell, build.primary, brain));
        entry.alive += TICK;
        entry.driven += velocity.0.length() * TICK;
        entry.air += if motion.grounded == 0 { TICK } else { 0.0 };
        *entry.goals.entry(mood.goal.label()).or_default() += TICK;
        if let Some(node) = map.nearest(at.0) {
            let zone = bot_ai::roads::zone_index(map.node(node).zone);
            *entry.zones.entry(zone).or_default() += TICK;
        }
        let flipped = (turn.0 * Vec3::Y).y < 0.25;
        if flipped {
            entry.flipped += TICK;
        }

        let falls = stats.map_or(0, |s| s.falls);
        if falls > entry.fallen {
            entry.fallen = falls;
            // Newest first. The car lies a good deal below the edge by now, or stands on the course again.
            let mut before = entry.recent.iter().map(|(p, _)| *p);
            let low = before.next().map_or(at.0.y, |p| p.y.min(at.0.y));
            if let Some(edge) = before.find(|p| p.y > low + 5.0) {
                log.falls.push((edge, vehicle.shell));
            }
        }

        // Did the last road lead where it should?
        let now = mood.road;
        if entry.road.map(|(road, _)| Some(road)) != Some(now) {
            if let Some((road, since)) = entry.road
                && let Some(end) = map.roads.get(road as usize)
                && since > 0.3
            {
                let end = map.node(end.to);
                let there = end.position.distance(at.0) < end.radius + 12.0;
                let usage = log.roads.entry(road).or_default();
                usage.tries += 1;
                if there {
                    usage.done += 1;
                } else if mood.stuck_for > 0.8 || end.position.y > at.0.y + 6.0 {
                    *log.road_failures
                        .entry((road, vehicle.shell.spec().name))
                        .or_default() += 1;
                }
            }
            entry.road = now.map(|road| (road, 0.0));
        } else if let Some((_, since)) = &mut entry.road {
            *since += TICK;
        }

        if sample {
            entry.recent.push_front((at.0, mood.wants > WANTS_TO_DRIVE));
            entry.recent.truncate((WINDOW * SAMPLES) as usize);
            let wanted = entry.recent.iter().all(|(_, wants)| *wants);
            let full = entry.recent.len() >= (WINDOW * SAMPLES) as usize;
            let still = entry
                .recent
                .iter()
                .all(|(p, _)| p.distance(at.0) < STUCK_WITHIN);
            let stuck = wanted && full && still;
            if stuck {
                entry.stuck += 1.0 / SAMPLES;
            }
            log.tracks.push((at.0, stuck || flipped));
            if (stuck || flipped) && log.ticks.is_multiple_of(60) {
                log.troubles.push(Trouble {
                    at: at.0,
                    shell: vehicle.shell,
                    goal: mood.goal,
                    flipped,
                });
            }
        }
        let pause = if log.fine { 6 } else { 30 };
        if log.watch == Some(seat.slot.0) && log.ticks.is_multiple_of(pause) {
            let p = at.0;
            println!(
                "{:6.1} {:<10} ({:6.1} {:5.1} {:6.1}) v {:5.1} want {:5.1} hp {:3.0}% stuck {:3.1} \
                 {:?} target {:?} road {:?} to {:?}",
                state.elapsed.max(log.live),
                vehicle.shell.spec().name,
                p.x,
                p.y,
                p.z,
                velocity.0.length(),
                mood.wants,
                health.share() * 100.0,
                mood.stuck_for,
                mood.goal,
                mood.target.map(|s| s.0),
                mood.road
                    .and_then(|r| map.roads.get(r as usize))
                    .map(|r| r.kind),
                mood.destination.map(|d| d.round().to_array()),
            );
            if log.fine {
                let nose = turn.0 * Vec3::NEG_Z;
                println!(
                    "       nose {:4.0} deg, speed {:5.1}, gas {:4.1} steer {:4.1} strafe {:4.1}{}{}{}{} \
                     wheels {} up {:4.2}",
                    nose.x.atan2(-nose.z).to_degrees(),
                    motion.speed,
                    input.throttle,
                    input.steer,
                    input.strafe,
                    if input.handbrake { " HANDBRAKE" } else { "" },
                    if input.boost { " BOOST" } else { "" },
                    if input.action { " ACTION" } else { "" },
                    if input.flip { " FLIP" } else { "" },
                    motion.grounded,
                    (turn.0 * Vec3::Y).y,
                );
            }
        }
    }
}

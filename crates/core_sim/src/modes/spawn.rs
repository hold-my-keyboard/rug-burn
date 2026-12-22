//! Where cars appear: clear of everything solid, away from enemies, never two in one place.

use super::book::{Ledger, SeatBook};
use super::config::{GameMode, MatchConfig};
use super::ground::{EYES, Field, Footprint, Pose, Start};
use super::state::{
    Combatant, LocalPlayer, MatchEntity, MatchPhase, MatchState, RespawnTimer, Score,
};
use crate::arena::SpawnPoint;
use crate::combat::Status;
use crate::fx::FxCue;
use crate::loadout::Loadout;
use crate::shells::Shell;
use crate::units::TICK;
use crate::vehicle::{LocalVehicle, Simulated, SlotId, vehicle_bundle};
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;

/// Seconds a new car cannot be hurt. Firing ends it early. In a race it lasts until the car is up to
/// speed again.
const SPAWN_SHIELD: f32 = 2.0;
const RACE_SHIELD: f32 = 3.5;

/// The first look of a person into the room. The arena names its finest places first; one of the
/// first so many is theirs, in the default match the very first one.
const FINEST: usize = 3;
/// Marks that lift these places above all others, and what each is worth more than the next.
const FINE: f32 = 1000.0;
const FINER: f32 = 100.0;
/// A start that sees this far ahead is a good one. One that looks at a wall loses this many marks.
const GOOD_VIEW: f32 = 80.0;
const BLIND: f32 = 300.0;

/// How good a respawn point is. All in the same points: 100 is "nobody anywhere near".
mod weight {
    /// An enemy further away than this does not matter.
    pub const FAR: f32 = 220.0;
    pub const DISTANCE: f32 = 100.0;
    /// For each enemy who can see the place, less with distance.
    pub const SEEN: f32 = 40.0;
    pub const SIGHT: f32 = 320.0;
    /// Somebody else has just appeared there.
    pub const USED: f32 = 45.0;
    pub const USED_SECONDS: f32 = 10.0;
    /// Close to where the last car was wrecked.
    pub const GRAVE: f32 = 25.0;
    pub const GRAVE_ROOM: f32 = 50.0;
    /// For each team mate in reach, two at most.
    pub const ALLY: f32 = 12.0;
    pub const ALLY_REACH: f32 = 140.0;
    /// The other team's half of the room.
    pub const FOREIGN: f32 = 80.0;
    /// Inside the capture zone, or closer to it than this.
    pub const ZONE: f32 = 120.0;
    pub const ZONE_ROOM: f32 = 15.0;
    /// For each unit further from the zone than a short drive. The enemies of whoever holds it sit
    /// in the middle of it, so without this the ones who are behind would always start far away.
    pub const ZONE_DRIVE: f32 = 110.0;
    pub const ZONE_DISTANCE: f32 = 0.45;
    pub const LUCK: f32 = 15.0;
    /// The free places with the best marks that are checked for enemies in sight.
    pub const LOOKS: usize = 6;
}

/// Race grid behind the start line, for arenas that do not mark one: first row, rows, half lane.
const GRID_FIRST: f32 = 9.0;
const GRID_ROW: f32 = 14.0;
const GRID_LANE: f32 = 4.5;
const GRID_ROWS: usize = 12;

/// Another car, as seen by somebody who needs a place to start.
#[derive(Clone, Copy, Debug)]
struct Other {
    position: Vec3,
    ally: bool,
}

/// Marks for a respawn point without looking for enemies in sight, which costs time.
fn marks(
    spawn: &SpawnPoint,
    team: Option<u8>,
    others: &[Other],
    grave: Option<Vec3>,
    unused_for: f32,
    zone: Option<(Vec3, f32)>,
) -> f32 {
    let here = spawn.position;
    let nearest_enemy = others
        .iter()
        .filter(|o| !o.ally)
        .map(|o| o.position.distance(here))
        .fold(weight::FAR, f32::min);
    let allies = others
        .iter()
        .filter(|o| o.ally && o.position.distance(here) < weight::ALLY_REACH)
        .count()
        .min(2);
    let mut marks = nearest_enemy / weight::FAR * weight::DISTANCE;
    marks += allies as f32 * weight::ALLY;
    marks -= weight::USED * (1.0 - unused_for / weight::USED_SECONDS).clamp(0.0, 1.0);
    if grave.is_some_and(|g| g.distance(here) < weight::GRAVE_ROOM) {
        marks -= weight::GRAVE;
    }
    if let (Some(mine), Some(owner)) = (team, spawn.team)
        && mine != owner
    {
        marks -= weight::FOREIGN;
    }
    if let Some((center, radius)) = zone {
        let distance = center.distance(here);
        if distance < radius + weight::ZONE_ROOM {
            marks -= weight::ZONE;
        }
        marks -= (distance - weight::ZONE_DRIVE).max(0.0) * weight::ZONE_DISTANCE;
    }
    marks
}

/// What the seat that needs a car brings along.
struct Request<'a> {
    seat: &'a Combatant,
    shell: Shell,
    score: &'a Score,
    book: &'a SeatBook,
}

/// Extra marks of the arena's free places number `order` for a person who starts there. The seed
/// decides which of the finest comes first.
fn finest(order: usize, seed: u64) -> f32 {
    if order >= FINEST {
        return 0.0;
    }
    let first = (seed ^ MatchConfig::default().seed) as usize % FINEST;
    FINE - FINER * ((order + FINEST - first) % FINEST) as f32
}

/// Finds the place for the next car of a seat.
fn choose(
    field: &Field,
    request: &Request,
    config: &MatchConfig,
    state: &MatchState,
    ledger: &mut Ledger,
    others: &[Other],
    taken: &[Footprint],
) -> Option<Start> {
    let (shell, book) = (request.shell, request.book);
    if config.mode == GameMode::RaceToKill && !ledger.course.is_empty() {
        let start = if book.cars == 0 {
            on_the_grid(field, shell, ledger, book.grid, taken).map(Start::standing)
        } else {
            let gate = request.score.gate as usize;
            field.on_course(shell, ledger, book, gate, taken, None)
        };
        if start.is_some() {
            return start;
        }
    }
    let team = config.has_teams().then_some(request.seat.team);
    // Bots do not care for the view.
    let first_look = book.cars == 0 && team.is_none() && request.seat.bot.is_none();
    let spawns = &field.arena.spawns;
    let open = |s: &SpawnPoint| s.grid.is_none();
    let marked = |s: &SpawnPoint| team.is_some() && s.team == team;
    let mut options: Vec<(f32, usize)> = if book.cars == 0 {
        // The start: teams on their own side, everybody else as far apart as it goes.
        let own_side = team.is_some() && spawns.iter().any(marked);
        let half = side_of_the_room(spawns);
        spawns
            .iter()
            .enumerate()
            .filter(|(i, s)| match team {
                Some(_) if own_side => marked(s),
                Some(team) => half[*i] == team,
                None => open(s) && s.team.is_none(),
            })
            .enumerate()
            .map(|(order, (i, s))| {
                let room = taken
                    .iter()
                    .map(|t| t.pose.position.distance(s.position))
                    .fold(400.0, f32::min);
                let togetherness = if team.is_some() { -0.2 } else { 1.0 };
                let fine = if first_look {
                    finest(order, config.seed)
                } else {
                    0.0
                };
                (room * togetherness + ledger.rng.range(0.0, 40.0) + fine, i)
            })
            .collect()
    } else {
        let zone = (config.mode == GameMode::KingOfTheDresser)
            .then(|| field.arena.zones.get(state.zone as usize))
            .flatten()
            .map(|z| (z.position, z.radius));
        spawns
            .iter()
            .enumerate()
            .filter(|(_, s)| open(s))
            .map(|(i, s)| {
                let used = ledger.spawn_used.get(i).copied().unwrap_or(f32::MIN);
                let unused_for = state.elapsed - used;
                let marks = marks(s, team, others, book.died_at, unused_for, zone);
                (marks + ledger.rng.range(0.0, weight::LUCK), i)
            })
            .collect()
    };
    if options.is_empty() {
        options = (0..spawns.len()).map(|i| (0.0, i)).collect();
    }
    options.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));

    let mut best: Option<(f32, usize, Pose)> = None;
    let mut looks = 0;
    for (marks, index) in &options {
        // Looking around can only take marks away.
        if looks == weight::LOOKS || best.as_ref().is_some_and(|(b, ..)| b >= marks) {
            break;
        }
        let spawn = &spawns[*index];
        let pose = field.settle(spawn.position, spawn.yaw).unwrap_or(Pose {
            position: spawn.position + Vec3::Y * 0.6,
            rotation: Quat::from_rotation_y(spawn.yaw),
        });
        if !field.is_clear(shell, pose, taken, None) {
            continue;
        }
        looks += 1;
        let eyes = pose.position + Vec3::Y * EYES;
        let seen: f32 = if first_look {
            BLIND * (1.0 - field.view(pose, GOOD_VIEW) / GOOD_VIEW)
        } else if book.cars == 0 {
            0.0
        } else {
            others
                .iter()
                .filter(|o| !o.ally)
                .map(|o| (o.position + Vec3::Y * EYES, o.position.distance(eyes)))
                .filter(|(from, distance)| *distance < weight::SIGHT && field.sees(*from, eyes))
                .map(|(_, distance)| weight::SEEN * (1.0 - distance / weight::SIGHT).max(0.2))
                .sum()
        };
        let marks = marks - seen;
        if best.as_ref().is_none_or(|(b, ..)| marks > *b) {
            best = Some((marks, *index, pose));
        }
    }
    if let Some((_, index, pose)) = best {
        if let Some(used) = ledger.spawn_used.get_mut(index) {
            *used = state.elapsed;
        }
        return Some(Start::standing(pose));
    }
    // Every marked place is occupied: try next to them.
    options.iter().find_map(|(_, i)| {
        let spawn = &spawns[*i];
        field
            .near(shell, spawn.position, spawn.yaw, taken, None)
            .map(Start::standing)
    })
}

/// The race starting grid: the marked place, or rows of two behind the line.
fn on_the_grid(
    field: &Field,
    shell: Shell,
    ledger: &Ledger,
    place: u8,
    taken: &[Footprint],
) -> Option<Pose> {
    let marked = field
        .arena
        .spawns
        .iter()
        .find(|s| s.grid == Some(place))
        .and_then(|s| field.settle(s.position, s.yaw))
        .filter(|pose| field.is_clear(shell, *pose, taken, None));
    if marked.is_some() {
        return marked;
    }
    let half_width = ledger.course.gates[0].half_width;
    let lane = GRID_LANE
        .min(half_width - shell.spec().size.x / 2.0)
        .max(0.0);
    let first = place as usize;
    (first..first + GRID_ROWS * 2).find_map(|n| {
        let spot = ledger
            .course
            .place_before(0, GRID_FIRST + GRID_ROW * (n / 2) as f32);
        let forward = spot.forward.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let side = if n % 2 == 0 { -lane } else { lane };
        // The second car of a row stands half a length back.
        let back = if n % 2 == 0 { 0.0 } else { GRID_ROW / 2.0 };
        let point = spot.point + forward.cross(Vec3::Y) * side - forward * back;
        field
            .settle(point, (-forward.x).atan2(-forward.z))
            .filter(|pose| field.is_clear(shell, *pose, taken, None))
    })
}

/// Splits the spawn points into two halves of the room, for arenas that do not mark team starts.
fn side_of_the_room(spawns: &[SpawnPoint]) -> Vec<u8> {
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for spawn in spawns {
        lo = lo.min(spawn.position);
        hi = hi.max(spawn.position);
    }
    let size = hi - lo;
    let along = |s: &SpawnPoint| {
        if size.x >= size.z {
            s.position.x
        } else {
            s.position.z
        }
    };
    let mut order: Vec<usize> = (0..spawns.len()).collect();
    order.sort_by(|a, b| along(&spawns[*a]).total_cmp(&along(&spawns[*b])));
    let mut half = vec![1; spawns.len()];
    for index in &order[..spawns.len() / 2] {
        half[*index] = 0;
    }
    half
}

type Waiting<'a> = (
    &'a Combatant,
    &'a Loadout,
    &'a Score,
    &'a mut RespawnTimer,
    &'a mut SeatBook,
    Has<LocalPlayer>,
);

/// Gives a car to every seat that has none and has waited long enough.
pub(super) fn place_cars(
    mut commands: Commands,
    field: Field,
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    mut ledger: ResMut<Ledger>,
    mut seats: Query<Waiting>,
    mut fx: MessageWriter<FxCue>,
) {
    if !matches!(state.phase, MatchPhase::Countdown | MatchPhase::Live) {
        return;
    }
    let driving: Vec<SlotId> = field.cars.iter().map(|(_, v, ..)| v.slot).collect();
    let mut taken: Option<Vec<Footprint>> = None;
    let teams: Vec<(SlotId, u8)> = seats.iter().map(|s| (s.0.slot, s.0.team)).collect();

    // In the order of the slots, so that the result does not depend on how the seats are stored.
    let mut waiting: Vec<_> = seats
        .iter_mut()
        .filter(|s| !driving.contains(&s.0.slot))
        .collect();
    waiting.sort_by_key(|s| s.0.slot);
    for (seat, loadout, score, mut timer, mut book, local) in waiting {
        if timer.0 > 0.0 {
            timer.0 = (timer.0 - TICK).max(0.0);
            if timer.0 > 0.0 {
                continue;
            }
        }
        let taken = taken.get_or_insert_with(|| field.footprints(None));
        let others: Vec<Other> = field
            .cars
            .iter()
            .filter(|(_, _, _, _, health, ghost)| health.alive() && !ghost)
            .map(|(_, vehicle, position, ..)| Other {
                position: position.0,
                ally: config.has_teams()
                    && teams
                        .iter()
                        .any(|(slot, team)| *slot == vehicle.slot && *team == seat.team),
            })
            .collect();
        let request = Request {
            seat,
            shell: loadout.shell,
            score,
            book: &book,
        };
        let Some(start) = choose(
            &field,
            &request,
            &config,
            &state,
            &mut ledger,
            &others,
            taken,
        ) else {
            // No room anywhere. Somebody will move.
            book.waiting += TICK;
            if book.waiting > 5.0 && book.waiting - TICK <= 5.0 {
                warn!("no room for the car of seat {} for 5 seconds", seat.slot.0);
            }
            continue;
        };
        let pose = start.pose;
        taken.push(Footprint::new(loadout.shell, pose));
        let shield = match (state.phase, config.mode) {
            (MatchPhase::Countdown, _) => state.clock + SPAWN_SHIELD,
            (_, GameMode::RaceToKill) => RACE_SHIELD,
            _ => SPAWN_SHIELD,
        };
        let mut car = commands.spawn((
            vehicle_bundle(seat.slot, loadout.clone(), pose.position, pose.rotation),
            Status {
                shielded: shield,
                ..default()
            },
            Simulated,
            MatchEntity,
        ));
        if local {
            car.insert(LocalVehicle);
        }
        if start.speed > 0.0 {
            car.insert((
                LinearVelocity(start.velocity()),
                start.wheels(loadout.shell),
            ));
        }
        if book.cars > 0 {
            book.setbacks = book.setbacks.saturating_add(1);
        }
        book.cars += 1;
        book.moved(pose.position);
        book.hits.clear();
        fx.write(FxCue::Spawned {
            slot: seat.slot,
            point: pose.position,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_prefer_quiet_places() {
        let spawn = SpawnPoint {
            position: Vec3::ZERO,
            yaw: 0.0,
            team: Some(1),
            grid: None,
        };
        let enemy = |x: f32| Other {
            position: Vec3::X * x,
            ally: false,
        };
        let ally = Other {
            position: Vec3::X * 60.0,
            ally: true,
        };
        let score = |others: &[Other]| marks(&spawn, None, others, None, 100.0, None);
        assert!(score(&[enemy(200.0)]) > score(&[enemy(40.0)]));
        assert!(score(&[ally]) > score(&[]));
        assert!(
            marks(&spawn, Some(1), &[], None, 100.0, None)
                > marks(&spawn, Some(0), &[], None, 100.0, None)
        );
        assert!(
            score(&[]) > marks(&spawn, None, &[], None, 1.0, None),
            "just used"
        );
        assert!(
            score(&[]) > marks(&spawn, None, &[], Some(Vec3::X), 100.0, None),
            "died here"
        );
        let with_zone = |x: f32, enemy: &Other| {
            let zone = Some((Vec3::X * x, 20.0));
            marks(&spawn, None, &[*enemy], None, 100.0, zone)
        };
        let far = enemy(400.0);
        assert!(
            with_zone(90.0, &far) > with_zone(10.0, &far) + 100.0,
            "in the zone"
        );
        // A short drive from a zone full of enemies beats the other end of the room.
        assert!(with_zone(100.0, &enemy(100.0)) > with_zone(330.0, &enemy(330.0)));
    }

    #[test]
    fn the_default_match_begins_at_the_finest_place() {
        let best = |seed: u64| {
            (0..14)
                .max_by(|a, b| finest(*a, seed).total_cmp(&finest(*b, seed)))
                .unwrap()
        };
        assert_eq!(best(MatchConfig::default().seed), 0);
        let others: Vec<usize> = (0..40).map(best).collect();
        assert!(others.iter().all(|i| *i < FINEST), "{others:?}");
        assert!((0..FINEST).all(|i| others.contains(&i)), "{others:?}");
        // However far away everybody else is, and whatever the dice say.
        let least = (0..FINEST).map(|i| finest(i, 64)).fold(FINE, f32::min);
        assert!(least > 440.0 && finest(FINEST, 64) == 0.0);
    }

    #[test]
    fn unmarked_spawns_are_split_into_two_halves() {
        let spawns: Vec<SpawnPoint> = (0..8)
            .map(|i| SpawnPoint {
                position: Vec3::new(
                    [30.0, -80.0, 10.0, -5.0, 90.0, -40.0, 60.0, -70.0][i],
                    0.0,
                    0.0,
                ),
                yaw: 0.0,
                team: None,
                grid: None,
            })
            .collect();
        assert_eq!(side_of_the_room(&spawns), [1, 0, 1, 0, 1, 0, 1, 0]);
    }
}

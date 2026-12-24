//! Loose things: letter blocks, brick walls, marbles, dominoes. Cars push them around and shoot them to
//! pieces; after a while they stand in their place again.
//!
//! Server and clients build the same props with the same numbers. Whether a prop is there or gone is
//! told by `PropHome::returns_in` alone: the authority sets it, every role shows it.
//!
//! What stands together comes back together, so that no block ever returns to a tower that is not there.

use crate::level::world::loose_collider;
use crate::level::{Level, Rolls, ToyDef};
use crate::scenes::{self, Body};
use avian3d::dynamics::solver::islands::SleepBody;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::arena::{ArenaClock, PropHome, ResetArena};
use core_sim::combat::{Blast, DamageSource};
use core_sim::prelude::*;

/// Seconds until a broken cluster is whole again, and until one that was only pushed over is.
const REPAIRED_AFTER: f32 = 25.0;
const TIDIED_AFTER: f32 = 45.0;
/// After this long things go home although somebody looks.
const PATIENCE: f32 = 80.0;
/// Within this distance somebody looks, and within this one somebody stands in the way.
const LOOKING: f32 = 45.0;
const STANDING: f32 = 10.0;
/// Moved or turned (in radians) by less than this is still in its place.
const NUDGED: f32 = 1.5;
const TILTED: f32 = 0.35;
/// Ticks a thing is held in its place before it falls asleep there. Contacts need two ticks.
const HELD: u8 = 3;
/// What `returns_in` says while nobody knows when.
const LATER: f32 = 1000.0;
/// Keeps marbles slow enough to stay between the rails.
const ROLLING_DRAG: f32 = 0.36;
/// What rolls about loose rolls out in the end. This takes hold of the spin alone, so a ball flies and bounces as far
/// as ever and only then becomes slower, by a quarter every second.
const ROLLING_OUT: f32 = 1.0;
/// A thing slower than this falls asleep: 1 unit per second, 20 degrees per second.
const STILL: SleepThreshold = SleepThreshold {
    linear: 0.2,
    angular: 0.35,
};

/// What a soda can under pressure does when it is hit once too often.
const FIZZ_RADIUS: f32 = 22.0;
const FIZZ_DAMAGE: f32 = 18.0;
const FIZZ_KICK: f32 = 1.6;

/// What a prop is worth when it is whole.
#[derive(Component, Clone, Copy, Debug)]
struct Toughness(f32);

/// Which cluster a prop belongs to.
#[derive(Component, Clone, Copy, Debug)]
struct Member(usize);

/// Ticks left in which a prop is held in its place.
#[derive(Component, Clone, Copy, Debug)]
struct Held(u8);

/// For how many seconds each cluster has not been as it should be.
#[derive(Resource, Clone, Debug, Default)]
struct Mess(Vec<f32>);

pub fn plugin(app: &mut App) {
    app.init_resource::<Mess>().add_systems(
        FixedUpdate,
        (
            (tidy_for_a_new_match, break_down, mend, roll)
                .chain()
                .run_if(is_authority),
            in_or_out,
            hold,
        )
            .chain()
            .in_set(SimSet::Hazards),
    );
}

/// How bouncy and how slippery a kind of thing is.
fn touch(kind: PropKind) -> (Restitution, Friction) {
    let (bounce, grip) = match kind {
        PropKind::Ball => (0.72, 0.5),
        PropKind::Marble => (0.45, 0.12),
        PropKind::Brick | PropKind::Domino => (0.1, 0.35),
        PropKind::SodaCan => (0.25, 0.3),
        PropKind::Pencil => (0.2, 0.3),
        PropKind::LetterBlock | PropKind::Book | PropKind::Cardboard => (0.08, 0.5),
    };
    (Restitution::new(bounce), Friction::new(grip))
}

/// One collision shape for everything a toy is made of.
pub fn toy_collider(def: &ToyDef) -> Option<Collider> {
    let solids = &def.toy.piece.solids;
    let mut parts: Vec<(Position, Rotation, Collider)> = solids
        .iter()
        .filter_map(|s| {
            let at = (s.transform.translation.into(), s.transform.rotation.into());
            loose_collider(s).map(|c| (at.0, at.1, c))
        })
        .collect();
    match parts.len() {
        0 => None,
        1 if parts[0].0.0 == Vec3::ZERO && parts[0].1.0 == Quat::IDENTITY => {
            parts.pop().map(|p| p.2)
        }
        _ => Some(Collider::compound(parts)),
    }
}

/// Spawns every prop of the level. Their numbers are their places in the list. Returns the entities
/// of each kind of toy.
pub fn spawn(commands: &mut Commands, level: &Level) -> Vec<Vec<Entity>> {
    let shapes: Vec<Option<(Collider, ColliderDensity)>> = level
        .toys
        .iter()
        .map(|def| {
            let shape = toy_collider(def)?;
            let volume = shape.mass_properties(1.0).mass.max(0.01);
            Some((shape, ColliderDensity(def.toy.mass.max(0.05) / volume)))
        })
        .collect();
    let mut out = vec![Vec::new(); level.toys.len()];
    let clusters = level.props.iter().map(|p| p.cluster + 1).max().unwrap_or(0);
    commands.insert_resource(Mess(vec![0.0; clusters]));
    for (index, prop) in level.props.iter().enumerate() {
        let def = &level.toys[prop.toy];
        let Some((shape, density)) = shapes[prop.toy].clone() else {
            continue;
        };
        let ground = def
            .toy
            .piece
            .solids
            .first()
            .map_or_else(default, |s| s.ground);
        let (bounce, grip) = touch(def.toy.kind);
        let body = Body {
            shape,
            density,
            bounce,
            grip,
            ground,
            still: STILL,
        };
        // Marbles wait for their turn.
        let returns_in = if prop.rolls.is_some() { LATER } else { 0.0 };
        let id = PropId(index as u16);
        let mut entity = commands.spawn_scene(scenes::prop(
            def.name,
            id,
            def.toy.kind,
            prop.home,
            returns_in,
            body,
        ));
        entity.insert(Member(prop.cluster));
        if def.toy.hit_points > 0.0 {
            let hit_points = def.toy.hit_points;
            entity.insert((Destructible { hit_points }, Toughness(hit_points)));
        }
        match prop.rolls {
            Some(rolls) => entity.insert((rolls, LinearDamping(ROLLING_DRAG))),
            None => entity.insert(Held(HELD)),
        };
        let round = matches!(def.toy.kind, PropKind::Ball | PropKind::Marble);
        if round && prop.rolls.is_none() {
            entity.insert(AngularDamping(ROLLING_OUT));
        }
        out[prop.toy].push(entity.id());
    }
    out
}

/// How a prop lies and moves.
type Pose<'a> = (
    &'a mut Position,
    &'a mut Rotation,
    &'a mut LinearVelocity,
    &'a mut AngularVelocity,
);

type Whole<'a> = (Option<&'a mut Destructible>, Option<&'a Toughness>);

/// Everything is whole and in its place when a match begins. `core_sim` puts the props home, this
/// does the rest.
fn tidy_for_a_new_match(
    mut requests: MessageReader<ResetArena>,
    mut commands: Commands,
    mut mess: ResMut<Mess>,
    mut props: Query<(Entity, &mut PropHome, Whole, Has<Rolls>), With<Member>>,
) {
    if requests.read().last().is_none() {
        return;
    }
    mess.0.fill(0.0);
    for (prop, mut home, (state, full), rolls) in &mut props {
        if let (Some(mut state), Some(full)) = (state, full) {
            state.hit_points = full.0;
        }
        home.returns_in = if rolls { LATER } else { 0.0 };
        if !rolls {
            commands.entity(prop).insert(Held(HELD));
        }
    }
}

type Broken<'a> = (
    &'a Destructible,
    &'a PropKind,
    &'a Position,
    &'a mut PropHome,
);

/// Whatever has no hit points left is gone for a while. A can under pressure goes with a bang.
fn break_down(mut props: Query<Broken, Changed<Destructible>>, mut blasts: MessageWriter<Blast>) {
    for (state, kind, at, mut home) in &mut props {
        if state.hit_points > 0.0 || home.returns_in > 0.0 {
            continue;
        }
        home.returns_in = LATER;
        if *kind == PropKind::SodaCan {
            blasts.write(Blast {
                point: at.0,
                radius: FIZZ_RADIUS,
                damage: FIZZ_DAMAGE,
                source: DamageSource::Hazard,
                from: None,
                kick: FIZZ_KICK,
                ignite: false,
                direct: None,
            });
        }
    }
}

/// What one look over a cluster finds.
#[derive(Clone, Copy, Debug, Default)]
struct Glance {
    disturbed: bool,
    broken: bool,
    /// A car stands where something has to return to.
    occupied: bool,
    /// Somebody is close enough to see things vanish or appear.
    watched: bool,
}

impl Glance {
    fn may_be_tidied(self, age: f32) -> bool {
        let wait = if self.broken {
            REPAIRED_AFTER
        } else {
            TIDIED_AFTER
        };
        let unseen = !self.watched || age > PATIENCE;
        self.disturbed && !self.occupied && unseen && age > wait
    }
}

type Tidied<'a> = (Entity, &'a Member, &'a mut PropHome, Pose<'a>, Whole<'a>);

/// Looks after clusters that somebody broke or pushed over, and rebuilds each as a whole.
fn mend(
    mut commands: Commands,
    info: Res<ArenaInfo>,
    mut mess: ResMut<Mess>,
    mut props: Query<Tidied, Without<Rolls>>,
    cars: Query<&Position, (With<Vehicle>, Without<PropHome>)>,
) {
    let cars: Vec<Vec3> = cars.iter().map(|c| c.0).collect();
    let near = |p: Vec3, reach: f32| cars.iter().any(|c| c.distance(p) < reach);
    let mut found = vec![Glance::default(); mess.0.len()];
    for (_, member, home, (at, turn, ..), _) in &props {
        let Some(glance) = found.get_mut(member.0) else {
            continue;
        };
        let gone = home.returns_in > 0.0;
        let outside = !at.cmpge(info.bounds_min).all() || !at.cmple(info.bounds_max).all();
        glance.broken |= gone || outside;
        glance.disturbed |= gone
            || at.distance(home.position) > NUDGED
            || turn.0.angle_between(home.rotation) > TILTED;
        glance.occupied |= near(home.position, STANDING);
        glance.watched |= near(home.position, LOOKING) || (!gone && near(at.0, LOOKING));
    }
    let mut ready = vec![false; found.len()];
    for ((age, glance), ready) in mess.0.iter_mut().zip(&found).zip(&mut ready) {
        *age = if glance.disturbed { *age + TICK } else { 0.0 };
        *ready = glance.may_be_tidied(*age);
    }
    for (prop, member, mut home, pose, (state, full)) in &mut props {
        if !ready.get(member.0).is_some_and(|r| *r) {
            continue;
        }
        let (mut at, mut turn, mut speed, mut spin) = pose;
        (at.0, turn.0) = (home.position, home.rotation);
        (speed.0, spin.0) = (Vec3::ZERO, Vec3::ZERO);
        home.returns_in = 0.0;
        if let (Some(mut state), Some(full)) = (state, full) {
            state.hit_points = full.0;
        }
        commands.entity(prop).insert(Held(HELD));
    }
}

type Rolling<'a> = (&'a Rolls, &'a mut PropHome, Pose<'a>, Whole<'a>);

/// Marbles on a run start again and again from the top.
fn roll(clock: Res<ArenaClock>, mut props: Query<Rolling>) {
    for (rolls, mut home, (mut at, mut turn, mut speed, mut spin), (state, full)) in &mut props {
        let into = clock.0 - rolls.phase;
        if into < 0.0 || into % rolls.every >= TICK {
            continue;
        }
        (at.0, turn.0) = (home.position, home.rotation);
        (speed.0, spin.0) = (rolls.push, Vec3::ZERO);
        home.returns_in = 0.0;
        if let (Some(mut state), Some(full)) = (state, full) {
            state.hit_points = full.0;
        }
    }
}

/// Takes what is gone out of the physics and puts it back, in every role.
fn in_or_out(
    mut commands: Commands,
    props: Query<(Entity, &PropHome, Has<RigidBodyDisabled>), With<Member>>,
) {
    for (prop, home, out) in &props {
        let gone = home.returns_in > 0.0;
        if gone && !out {
            commands
                .entity(prop)
                .insert((RigidBodyDisabled, ColliderDisabled));
        } else if out && !gone {
            commands
                .entity(prop)
                .remove::<(RigidBodyDisabled, ColliderDisabled, Sleeping)>();
        }
    }
}

type Holding<'a> = (Entity, &'a PropHome, &'a mut Held, Pose<'a>);

/// Holds a thing in its place until its contacts are known, then lets it sleep. Towers would
/// otherwise creep a little before they come to rest, every time.
///
/// In the tick in which it falls asleep nothing is written: the physics wakes whatever was touched
/// since its last step, even by the same numbers, and a tower that is woken at once creeps again.
fn hold(mut commands: Commands, mut props: Query<Holding>) {
    for (prop, home, mut held, (mut at, mut turn, mut speed, mut spin)) in &mut props {
        if held.0 == 0 {
            commands.entity(prop).remove::<Held>();
            commands.queue_silenced(SleepBody(prop));
            continue;
        }
        held.0 -= 1;
        (at.0, turn.0) = (home.position, home.rotation);
        (speed.0, spin.0) = (Vec3::ZERO, Vec3::ZERO);
    }
}

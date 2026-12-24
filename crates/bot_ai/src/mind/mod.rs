//! One bot: what it is after, and how it goes about it.
//!
//! Every tick a bot updates its senses, carries on with its current goal, aims and shoots. A few
//! times per second it weighs all goals again. All of its memory is in [`Brain`], on the seat, so
//! it outlives the vehicle.

mod caution;
mod duel;
mod moves;
mod options;
mod places;
mod race;
mod ram;
mod situation;
mod stand;
mod zone;

pub use options::Goal;

use crate::Autopilot;
use crate::field::{Car, Event, Field, Plan};
use crate::guns::{Arms, Gunner, Tactical, tactical};
use crate::pilot::Pilot;
use crate::roads::{Mobility, RoadMap, Taste, ZONES, zone_index};
use crate::route::Route;
use crate::senses::Senses;
use crate::skill::SkillProfile;
use crate::temper::{Character, scramble};
use bevy::prelude::*;
use caution::Dodge;
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;
use situation::Situation;

/// A car that stays within this distance has not moved.
const SAME_PLACE: f32 = 7.0;

/// Everything one bot remembers. Lives on the seat.
#[derive(Component)]
pub struct Brain {
    pub skill: BotSkill,
    pub character: Character,
    /// Its own dice, so one bot's luck never changes another's.
    rng: SimRng,
    /// The car these memories are about, and the numbers its driving was worked out for.
    vehicle: Option<Entity>,
    fitted: Option<VehicleStats>,
    senses: Senses,
    pilot: Pilot,
    gunner: Gunner,
    tactical: Tactical,

    goal: Goal,
    goal_age: f32,
    think_in: f32,

    taste: Option<Taste>,
    route: Route,
    /// Where the route leads, and which edition of the map it was made for.
    heading_for: Option<(Vec3, u32)>,
    plan_in: f32,

    /// Which way round to circle a target, and until when to keep it.
    side: f32,
    side_for: f32,
    dodge: Option<Dodge>,
    /// Seconds spent holding the current spot, and how tired the bot is of holding any.
    held: f32,
    bored: f32,
    /// Where the car has been standing, and for how long.
    rest: (Vec3, f32),
    /// The next place to shoot from, and the seconds left to get there.
    shift: Option<(Vec3, f32)>,
    /// When each part of the room was last visited.
    visited: [f32; ZONES],
    /// Roads to drive instead of playing, see [`Brain::send`].
    errand: Option<Vec<u32>>,
    /// How fast it would like to be this tick.
    wants: f32,
    /// What to press this tick.
    output: DriveInput,
}

/// What a bot is doing, for debugging, spectators and tests.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Component)]
pub struct Mood {
    pub goal: Goal,
    /// Who it is shooting at.
    pub target: Option<SlotId>,
    /// Where it is driving.
    pub destination: Option<Vec3>,
    /// The special road (jump, drop, booster, ramp) or plain road it is on, as an index into the
    /// links sorted by start and end.
    pub road: Option<u32>,
    /// How fast it would like to be, in units/s.
    pub wants: f32,
    pub stuck_for: f32,
}

impl Brain {
    pub fn new(seat: &Combatant, skill: BotSkill, seed: u64) -> Self {
        let own = scramble(seed ^ (u64::from(seat.slot.0) + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut rng = SimRng::seeded(own);
        Self {
            skill,
            character: Character::of(&seat.name, seed),
            vehicle: None,
            fitted: None,
            senses: Senses::default(),
            pilot: Pilot::default(),
            gunner: Gunner::default(),
            tactical: Tactical::default(),
            goal: Goal::default(),
            goal_age: 0.0,
            // Spreads the decisions of all bots over the ticks.
            think_in: f32::from(seat.slot.0) * TICK * 1.7,
            taste: None,
            route: Route::default(),
            heading_for: None,
            plan_in: 0.0,
            side: if rng.unit() < 0.5 { -1.0 } else { 1.0 },
            side_for: 0.0,
            dodge: None,
            held: 0.0,
            bored: 0.0,
            rest: (Vec3::ZERO, 0.0),
            shift: None,
            visited: [-60.0; ZONES],
            errand: None,
            wants: 0.0,
            output: DriveInput::default(),
            rng,
        }
    }

    pub fn goal(&self) -> Goal {
        self.goal
    }

    /// Makes this bot drive the given roads and do nothing else. For trying out a level: does every
    /// car get up this ramp and over this gap?
    pub fn send(&mut self, roads: Vec<u32>) {
        self.errand = Some(roads);
        self.goal = Goal::Errand;
        self.pilot = Pilot::default();
        self.dodge = None;
        self.heading_for = None;
        self.route = Route::default();
        self.plan_in = 0.0;
    }

    /// A new car: the mind stays, the hands start over.
    fn climb_in(&mut self, me: &Car, mobility: Mobility) {
        self.vehicle = Some(me.entity);
        self.senses.forget();
        self.pilot = Pilot::default();
        self.gunner = Gunner::looking(me.forward());
        self.tactical = Tactical::default();
        self.goal = Goal::default();
        self.goal_age = 0.0;
        self.think_in = self.think_in.min(0.1);
        self.route = Route::default();
        self.heading_for = None;
        self.dodge = None;
        self.held = 0.0;
        self.shift = None;
        let rng = &mut self.rng;
        let mut taste = Taste::plain(mobility);
        taste.whims = std::array::from_fn(|_| rng.range(0.8, 1.3));
        taste.fear = 3.5 / self.character.nerve.max(0.3) * SkillProfile::of(self.skill).caution;
        self.taste = Some(taste);
    }
}

/// Gives every bot seat a brain and takes it away when a person takes over. The bots of somebody
/// else's match think on the server.
pub fn assign(
    mut commands: Commands,
    config: Res<MatchConfig>,
    role: Res<SimRole>,
    mut seats: Query<(Entity, &Combatant, Option<&Autopilot>, Option<&mut Brain>)>,
) {
    for (entity, seat, autopilot, brain) in &mut seats {
        let skill = seat
            .bot
            .filter(|_| *role == SimRole::Authority)
            .or(autopilot.map(|a| a.0));
        match (skill, brain) {
            (Some(skill), None) => {
                commands
                    .entity(entity)
                    .insert((Brain::new(seat, skill, config.seed), Mood::default()));
            }
            (Some(skill), Some(mut brain)) => {
                if brain.skill != skill {
                    brain.skill = skill;
                }
            }
            (None, Some(_)) => {
                commands.entity(entity).remove::<(Brain, Mood)>();
            }
            (None, None) => {}
        }
    }
}

/// The parts of a car only its driver looks at.
type Controls<'a> = (
    &'a Vehicle,
    &'a Loadout,
    &'a VehicleStats,
    &'a VehicleState,
    &'a Turret,
    &'a PrimaryState,
    &'a SecondaryState,
);

/// All bots think at the same time, each on its own memory; what they press is written afterwards.
pub fn think(
    mut seats: Query<(&Combatant, &Score, &mut Brain)>,
    cars: Query<Controls>,
    field: Res<Field>,
    map: Res<RoadMap>,
    arena: Res<ArenaInfo>,
    state: Res<MatchState>,
    space: Space,
) {
    seats.par_iter_mut().for_each(|(seat, score, mut brain)| {
        let brain = &mut *brain;
        let Some(me) = field.car(seat.slot).copied() else {
            brain.vehicle = None;
            // Out of the game for a moment; grudges are kept.
            for event in &field.events {
                brain.take_note(seat.slot, event);
            }
            return;
        };
        let Ok((vehicle, loadout, stats, motion, turret, primary, item)) = cars.get(me.entity)
        else {
            return;
        };
        if brain.vehicle != Some(me.entity) || brain.taste.is_none() {
            let mobility = Mobility::of(me.shell, loadout.drivetrain, stats);
            brain.climb_in(&me, mobility);
            brain.fitted = Some(*stats);
        } else if brain.fitted != Some(*stats)
            && let Some(taste) = &mut brain.taste
        {
            // Somebody moved a slider: the same car drives differently now.
            taste.refit(Mobility::of(me.shell, loadout.drivetrain, stats));
            brain.fitted = Some(*stats);
        }
        if field.phase != MatchPhase::Live {
            // Look around, hands off.
            brain.output = DriveInput {
                aim_yaw: brain.output.aim_yaw,
                aim_pitch: brain.output.aim_pitch,
                ..default()
            };
            brain.output.look_along(me.forward());
            return;
        }
        let arms = Arms {
            turret,
            primary,
            item,
            motion,
            stats,
        };
        let world = World {
            field: &field,
            map: &map,
            arena: &arena,
            state: &state,
            space: &space,
            score,
        };
        brain.tick(&me, vehicle, arms, &world);
    });
}

/// What bots can look at.
pub struct World<'a, 'w, 's> {
    pub field: &'a Field,
    pub map: &'a RoadMap,
    pub arena: &'a ArenaInfo,
    pub state: &'a MatchState,
    pub space: &'a Space<'w, 's>,
    pub score: &'a Score,
}

impl World<'_, '_, '_> {
    /// Whether a place is inside the capture zone of the moment.
    pub fn in_zone(&self, place: Vec3) -> bool {
        let spot = self.arena.zones.get(self.state.zone as usize);
        self.field.mode == GameMode::KingOfTheDresser
            && spot.is_some_and(|zone| {
                let offset = place - zone.position;
                offset.xz().length() < zone.radius && offset.y.abs() < 5.0
            })
    }
}

impl Brain {
    fn tick(&mut self, me: &Car, vehicle: &Vehicle, arms: Arms, world: &World) {
        let skill = SkillProfile::of(self.skill);
        let field = world.field;
        self.goal_age += TICK;
        self.plan_in -= TICK;
        self.side_for -= TICK;
        self.bored = (self.bored - TICK * 0.05).max(0.0);
        self.rest.1 += TICK;
        if self.rest.0.distance(me.position) > SAME_PLACE {
            self.rest = (me.position, 0.0);
        }

        let focus = self.goal.quarry().or(self.gunner.target);
        self.senses.update(
            me,
            self.gunner.look,
            focus,
            skill,
            field,
            world.space,
            &mut self.rng,
        );
        if let Some(node) = world.map.nearest(me.position) {
            self.visited[zone_index(world.map.node(node).zone)] = field.time;
        }

        self.think_in -= TICK;
        let hunted_is_gone = self
            .goal
            .quarry()
            .is_some_and(|slot| field.car(slot).is_none());
        if self.errand.is_some() {
            self.goal = Goal::Errand;
        } else if self.think_in <= 0.0 || hunted_is_gone {
            self.think_in = skill.think * self.rng.range(0.9, 1.1);
            self.decide(me, arms.motion, arms.item, world, skill);
        }

        let mut wish = self.pursue(me, arms.motion, world, skill);
        if self.errand.is_none() {
            self.dodge(me, &mut wish, world, skill);
        }
        wish.action = false;
        self.wants = wish.speed;

        let obstacles = self.obstacles(me, field, skill);
        let mobility = self.mobility().on(me.ground);
        let mut input = self.output;
        self.pilot.drive(
            me,
            arms.motion,
            &mobility,
            &wish,
            &obstacles,
            skill,
            field,
            world.space,
            &mut input,
        );
        if self.pilot.gave_up() {
            self.blame_road(field.time);
        }

        if self.errand.is_some() {
            input.fire_primary = false;
            input.fire_secondary = false;
            self.output = input;
            return;
        }

        let anger = self.character.grudge;
        self.gunner.shoot(
            me,
            arms,
            vehicle,
            self.goal.quarry(),
            anger,
            &self.senses,
            skill,
            field,
            world.space,
            &mut self.rng,
            &mut input,
        );
        let moment = crate::guns::Moment {
            me,
            item: arms.item,
            trap_here: matches!(self.goal, Goal::Trap(node)
                if world.map.nodes.get(node as usize)
                    .is_some_and(|n| n.position.distance(me.position) < 9.0)),
            on_prized_ground: self.goal == Goal::Capture && world.in_zone(me.position),
            ramming: matches!(self.goal, Goal::Ram(_)),
        };
        input.fire_secondary = tactical(
            &mut self.tactical,
            &moment,
            &self.senses,
            skill,
            field,
            world.space,
            &mut self.rng,
        );
        self.output = input;
    }

    fn mobility(&self) -> Mobility {
        self.taste.as_ref().map(|t| t.mobility).unwrap_or_else(|| {
            let build = Loadout::stock(Shell::default());
            Mobility::of(
                build.shell,
                build.drivetrain,
                &VehicleStats::from_loadout(&build),
            )
        })
    }

    /// Weighs all goals and keeps or changes the current one.
    fn decide(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        item: &SecondaryState,
        world: &World,
        skill: &SkillProfile,
    ) {
        // A jump or a drop is finished first.
        if self.route.committed() && !me.grounded {
            return;
        }
        let Some(taste) = self.taste.as_mut() else {
            return;
        };
        taste.learn(world.map);
        taste.danger = situation::danger(world, me, &self.senses, self.character.care, skill);
        let starts = world.map.entries(me.position, me.forward(), |a, b| {
            situation::wall_between(world.space, a, b)
        });
        let starts: Vec<(NodeId, f32)> = starts
            .iter()
            .map(|(n, d)| (*n, d / (taste.mobility.top_speed * 0.5)))
            .collect();
        let reach = crate::roads::reach(world.map, &starts, taste, world.field.time);
        let situation = Situation {
            me,
            motion,
            item,
            world,
            senses: &self.senses,
            skill,
            character: &self.character,
            mobility: taste.mobility,
            reach,
            since_visit: self.visited.map(|t| world.field.time - t),
            bored: self.bored,
            cooling: self.gunner.cooling(),
        };
        let next = options::decide(&situation, self.goal, self.goal_age, &mut self.rng);
        if !next.same_idea(self.goal) {
            self.goal_age = 0.0;
            self.held = 0.0;
            self.plan_in = 0.0;
            self.shift = None;
        }
        self.goal = next;
    }

    /// The road being driven turned out not to work; look for another one.
    fn blame_road(&mut self, now: f32) {
        let road = self.route.ahead().first().and_then(|p| p.road);
        if let (Some(road), Some(taste)) = (road, self.taste.as_mut()) {
            taste.blame(road, now + 35.0);
        }
        self.heading_for = None;
        self.plan_in = 0.0;
    }

    fn take_note(&mut self, slot: SlotId, event: &Event) {
        if let Event::Wrecked {
            victim,
            by: Some(by),
        } = *event
            && victim == slot
            && by != slot
        {
            self.senses.contacts[by.0 as usize % MAX_SLOTS].grudge = 1.0;
        }
    }
}

/// Presses the buttons and tells the others what everybody is up to.
pub fn act(
    seats: Query<(Entity, &Combatant, &Brain)>,
    mut moods: Query<&mut Mood>,
    mut field: ResMut<Field>,
    mut inputs: Query<&mut DriveInput>,
) {
    field.plans = [Plan::default(); MAX_SLOTS];
    for (entity, seat, brain) in &seats {
        let Some(vehicle) = brain.vehicle else {
            continue;
        };
        if let Ok(mut input) = inputs.get_mut(vehicle) {
            *input = brain.output;
        }
        field.plans[seat.slot.0 as usize % MAX_SLOTS] = Plan {
            hunts: brain.goal.quarry(),
            fetches: brain.goal.pad(),
        };
        if let Ok(mut mood) = moods.get_mut(entity) {
            mood.set_if_neq(Mood {
                goal: brain.goal,
                target: brain.gunner.target,
                destination: brain.route.end(),
                road: brain.route.ahead().first().and_then(|p| p.road),
                wants: brain.wants,
                stuck_for: brain.pilot.stuck_for(),
            });
        }
    }
}

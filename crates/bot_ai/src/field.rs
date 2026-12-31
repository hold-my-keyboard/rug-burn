//! One snapshot of the battlefield per tick, shared by all bots, with a short memory so a bot can be
//! made to see things as late as a person would.

use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::combat::{Sentry, secondary_works};
use core_sim::modes::Combatant;
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;
use std::collections::VecDeque;

/// Ticks of movement that are remembered: longer than the slowest reaction.
const MEMORY: usize = 60;
/// Slower props are scenery, not danger, in units/s.
const ROLLING: f32 = 5.5;
/// Ticks between two notes of where everybody is, and seconds for which these are kept.
const PASSAGE_TICKS: u32 = 90;
const PASSAGE_MEMORY: f32 = 30.0;
/// Seconds for which a hit calls for help.
const ASSAULT_MEMORY: f32 = 2.5;

/// A vehicle as anybody in the room could see it.
#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub entity: Entity,
    pub slot: SlotId,
    pub team: u8,
    pub shell: Shell,
    pub primary: PrimaryWeapon,
    pub secondary: SecondaryWeapon,
    /// On the ground under the middle of the car.
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub mass: f32,
    pub top_speed: f32,
    /// The numbers of its build. What a crash does follows from them.
    pub stats: VehicleStats,
    /// Hit points left, and as a share of a full bar.
    pub life: f32,
    pub health: f32,
    pub shielded: bool,
    pub stunned: bool,
    pub overcharged: bool,
    /// The main weapon is still on the car, and so is the tactical item. Anybody can see that.
    pub armed: bool,
    pub equipped: bool,
    /// World direction the main weapon points.
    pub gun: Vec3,
    pub grounded: bool,
    /// What it stands or stood on last.
    pub ground: GroundSurface,
    /// Finished the race: touches nobody and cannot be hurt.
    pub ghost: bool,
}

impl Car {
    pub fn class(&self) -> VehicleClass {
        self.shell.class()
    }

    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    pub fn right(&self) -> Vec3 {
        self.rotation * Vec3::X
    }

    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }

    /// Middle of the body: what one aims at.
    pub fn middle(&self) -> Vec3 {
        self.position + self.up() * self.shell.spec().size.y * 0.5
    }

    /// Radius of a circle around the car, seen from above.
    pub fn reach(&self) -> f32 {
        let size = self.shell.spec().size;
        (size.x * size.x + size.z * size.z).sqrt() * 0.5
    }

    pub fn speed(&self) -> f32 {
        self.velocity.length()
    }
}

/// A missile, shell, blade, mine or glob.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub kind: ProjectileKind,
    pub owner: SlotId,
    pub target: Option<SlotId>,
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    /// Mines: it goes off when somebody comes near.
    pub armed: bool,
}

/// A trailer somebody left behind to shoot on its own.
#[derive(Clone, Copy, Debug)]
pub struct Guard {
    pub entity: Entity,
    pub owner: SlotId,
    pub team: u8,
    pub position: Vec3,
    pub health: f32,
    /// Its electronics are out.
    pub dead: bool,
}

/// Something round on the floor to stay out of: a puddle, a fire.
#[derive(Clone, Copy, Debug)]
pub struct Puddle {
    pub surface: GroundSurface,
    pub owner: SlotId,
    pub position: Vec3,
    pub radius: f32,
    pub burning: bool,
}

/// A pickup pad.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub index: u16,
    pub kind: PickupKind,
    pub position: Vec3,
    /// Seconds until it is back, 0 = ready.
    pub ready_in: f32,
}

/// A marble, can or ball on the move.
#[derive(Clone, Copy, Debug)]
pub struct Roller {
    pub kind: PropKind,
    pub position: Vec3,
    pub velocity: Vec3,
}

/// Where a car was a moment ago.
#[derive(Clone, Copy, Debug)]
pub struct Trace {
    pub entity: Entity,
    pub position: Vec3,
    pub velocity: Vec3,
}

/// Where a car was at some moment of the last half minute. Where there is traffic, there is work
/// for a gun.
#[derive(Clone, Copy, Debug)]
pub struct Passage {
    pub slot: SlotId,
    pub team: u8,
    pub position: Vec3,
    /// [`Field::time`] at that moment.
    pub at: f32,
}

/// Somebody was hit a moment ago.
#[derive(Clone, Copy, Debug)]
pub struct Assault {
    pub victim: SlotId,
    pub by: SlotId,
    /// [`Field::time`] of the last hit.
    pub at: f32,
}

/// What a bot is up to, published so others can avoid doing the same.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plan {
    pub hunts: Option<SlotId>,
    pub fetches: Option<u16>,
}

/// Something that happened since the last tick and that people nearby would have noticed.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    Hit {
        victim: SlotId,
        by: SlotId,
        amount: f32,
    },
    Wrecked {
        victim: SlotId,
        by: Option<SlotId>,
    },
    /// A heavy gun went off.
    Boom {
        by: SlotId,
        from: Vec3,
        along: Vec3,
    },
}

#[derive(Resource, Default)]
pub struct Field {
    pub tick: u32,
    /// Seconds since the app started, counted in ticks.
    pub time: f32,
    pub mode: GameMode,
    pub phase: MatchPhase,
    pub teams: bool,
    /// Living cars, by slot.
    pub cars: Vec<Car>,
    pub shots: Vec<Shot>,
    pub guards: Vec<Guard>,
    pub puddles: Vec<Puddle>,
    pub pads: Vec<Pad>,
    pub rollers: Vec<Roller>,
    pub events: Vec<Event>,
    /// Who was after whom in the last seconds.
    pub assaults: Vec<Assault>,
    /// Where everybody has been lately, newest first.
    pub traffic: VecDeque<Passage>,
    pub plans: [Plan; MAX_SLOTS],
    /// Newest first.
    past: VecDeque<[Option<Trace>; MAX_SLOTS]>,
}

impl Field {
    pub fn car(&self, slot: SlotId) -> Option<&Car> {
        self.cars.iter().find(|c| c.slot == slot)
    }

    /// Whether two seats fight each other.
    pub fn enemies(&self, a: &Car, b: &Car) -> bool {
        a.slot != b.slot && !a.ghost && !b.ghost && !(self.teams && a.team == b.team)
    }

    /// Whether a dropped trailer shoots at this car.
    pub fn hostile(&self, guard: &Guard, me: &Car) -> bool {
        guard.owner != me.slot && !me.ghost && !(self.teams && guard.team == me.team)
    }

    /// Whether it was an enemy who passed there.
    pub fn was_enemy(&self, passage: &Passage, me: &Car) -> bool {
        passage.slot != me.slot && !(self.teams && passage.team == me.team)
    }

    /// Where a car was `delay` seconds ago. Nothing if it was not the same car then.
    pub fn earlier(&self, car: &Car, delay: f32) -> Option<Trace> {
        let ticks = (delay * TICK_HZ as f32) as usize;
        self.past
            .get(ticks.min(MEMORY - 1))
            .and_then(|slots| slots[car.slot.0 as usize % MAX_SLOTS])
            .filter(|t| t.entity == car.entity)
    }

    /// How many others are after this seat.
    pub fn hunters(&self, prey: SlotId, except: SlotId) -> usize {
        self.plans
            .iter()
            .enumerate()
            .filter(|(i, p)| *i != except.0 as usize && p.hunts == Some(prey))
            .count()
    }

    fn remember(&mut self) {
        let mut now = [None; MAX_SLOTS];
        for car in &self.cars {
            now[car.slot.0 as usize % MAX_SLOTS] = Some(Trace {
                entity: car.entity,
                position: car.position,
                velocity: car.velocity,
            });
        }
        self.past.push_front(now);
        self.past.truncate(MEMORY);

        let time = self.time;
        self.assaults.retain(|a| time - a.at < ASSAULT_MEMORY);
        if self.phase != MatchPhase::Live {
            // Another match, other roads.
            self.assaults.clear();
            self.traffic.clear();
            return;
        }
        if self.tick.is_multiple_of(PASSAGE_TICKS) {
            for car in self.cars.iter().filter(|car| !car.ghost) {
                self.traffic.push_front(Passage {
                    slot: car.slot,
                    team: car.team,
                    position: car.position,
                    at: time,
                });
            }
        }
        while self
            .traffic
            .back()
            .is_some_and(|p| time - p.at > PASSAGE_MEMORY)
        {
            self.traffic.pop_back();
        }
    }

    /// Remembers for a moment who is shooting at whom.
    fn note_assault(&mut self, victim: SlotId, by: SlotId) {
        let at = self.time;
        match self
            .assaults
            .iter_mut()
            .find(|a| a.victim == victim && a.by == by)
        {
            Some(assault) => assault.at = at,
            None => self.assaults.push(Assault { victim, by, at }),
        }
    }
}

type CarParts<'a> = (
    Entity,
    &'a Vehicle,
    &'a Loadout,
    &'a VehicleStats,
    &'a Position,
    &'a Rotation,
    &'a LinearVelocity,
    &'a AngularVelocity,
    &'a Health,
    &'a Status,
    &'a VehicleState,
    &'a Turret,
    (&'a Parts, &'a Wheels),
);

pub fn observe(
    mut field: ResMut<Field>,
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    seats: Query<&Combatant>,
    vehicles: Query<CarParts>,
    shots: Query<(&Projectile, &Position, Option<&LinearVelocity>)>,
    patches: Query<(&GroundPatch, &Position)>,
    sentries: Query<(Entity, &Sentry, &Position, &Health), Without<Vehicle>>,
    ghosts: Query<(), With<Ghost>>,
    pads: Query<(&Pickup, &GlobalTransform)>,
    props: Query<(&PropKind, &Position, &LinearVelocity), Without<Vehicle>>,
    mut cues: MessageReader<FxCue>,
) {
    let field = &mut *field;
    field.tick = field.tick.wrapping_add(1);
    field.time += TICK;
    field.mode = config.mode;
    field.phase = state.phase;
    field.teams = config.has_teams();

    let team_of = |slot: SlotId| seats.iter().find(|c| c.slot == slot).map_or(0, |c| c.team);
    field.cars.clear();
    for (
        entity,
        vehicle,
        loadout,
        stats,
        at,
        turn,
        velocity,
        spin,
        health,
        status,
        motion,
        gun,
        (parts, wheels),
    ) in &vehicles
    {
        if !health.alive() || !at.0.is_finite() || !turn.0.is_finite() {
            continue;
        }
        let ghost = ghosts.contains(entity);
        let team = team_of(vehicle.slot);
        field.cars.push(Car {
            entity,
            slot: vehicle.slot,
            team,
            shell: vehicle.shell,
            primary: loadout.primary,
            secondary: loadout.secondary,
            position: at.0,
            rotation: turn.0,
            velocity: velocity.0,
            spin: spin.0,
            mass: stats.mass,
            top_speed: stats.top_speed,
            stats: *stats,
            life: health.current,
            health: health.share(),
            shielded: status.shielded > 0.0,
            stunned: status.emp > 0.0,
            overcharged: status.overcharge > 0.0,
            armed: !parts.is_lost(PartId::Primary),
            equipped: secondary_works(parts),
            gun: turn.0 * gun.local_rotation() * Vec3::NEG_Z,
            grounded: motion.grounded > 0,
            ground: wheels.each[0].surface,
            ghost,
        });
    }
    // Query order depends on how entities were created; bots must not.
    field.cars.sort_by_key(|c| c.slot);

    field.shots.clear();
    field
        .shots
        .extend(shots.iter().map(|(shot, at, velocity)| Shot {
            kind: shot.kind,
            owner: shot.owner,
            target: shot.target,
            position: at.0,
            velocity: velocity.map_or(Vec3::ZERO, |v| v.0),
            age: shot.age,
            armed: shot.armed,
        }));
    sort_by_place(&mut field.shots, |s| s.position);

    field.guards.clear();
    field.guards.extend(
        sentries
            .iter()
            .filter(|(_, _, _, health)| health.alive())
            .map(|(entity, sentry, at, health)| Guard {
                entity,
                owner: sentry.owner,
                team: team_of(sentry.owner),
                position: at.0,
                health: health.share(),
                dead: sentry.disabled > 0.0,
            }),
    );
    sort_by_place(&mut field.guards, |g| g.position);

    field.puddles.clear();
    field
        .puddles
        .extend(patches.iter().map(|(patch, at)| Puddle {
            surface: patch.surface,
            owner: patch.owner,
            position: at.0,
            radius: patch.radius,
            burning: patch.burning > 0.0,
        }));
    sort_by_place(&mut field.puddles, |p| p.position);

    field.pads.clear();
    field.pads.extend(
        pads.iter()
            .filter(|(pad, _)| !pad.air && pad.kind != PickupKind::Fuel)
            .map(|(pad, at)| Pad {
                index: pad.pad,
                kind: pad.kind,
                position: at.translation(),
                ready_in: pad.cooldown,
            }),
    );
    field.pads.sort_by_key(|p| p.index);

    field.rollers.clear();
    field.rollers.extend(
        props
            .iter()
            .filter(|(_, _, v)| v.0.length_squared() > ROLLING * ROLLING)
            .map(|(kind, at, velocity)| Roller {
                kind: *kind,
                position: at.0,
                velocity: velocity.0,
            }),
    );
    sort_by_place(&mut field.rollers, |r| r.position);

    field.events.clear();
    for cue in cues.read() {
        match *cue {
            FxCue::Hit {
                victim,
                by: Some(by),
                amount,
                ..
            } => {
                field.events.push(Event::Hit { victim, by, amount });
                field.note_assault(victim, by);
            }
            FxCue::Wrecked { slot, by, .. } => {
                field.events.push(Event::Wrecked { victim: slot, by });
            }
            FxCue::Fired {
                slot,
                weapon: DamageSource::Primary(PrimaryWeapon::Mortar | PrimaryWeapon::SawLauncher),
                muzzle,
                direction,
            } => field.events.push(Event::Boom {
                by: slot,
                from: muzzle,
                along: direction,
            }),
            _ => {}
        }
    }
    field.remember();
}

/// Entities come in no particular order; the same match must replay the same way.
fn sort_by_place<T>(things: &mut [T], place: impl Fn(&T) -> Vec3) {
    things.sort_by(|a, b| {
        let (a, b) = (place(a), place(b));
        a.x.total_cmp(&b.x)
            .then(a.z.total_cmp(&b.z))
            .then(a.y.total_cmp(&b.y))
    });
}

//! Everything a bot could be up to, and what each of it is worth right now.

use super::places::{away_from, cover, hold, retreat, roam, trap};
use super::ram;
use super::situation::{Foe, Situation};
use crate::field::Assault;
use crate::temper::Temper;
use crate::utility::{Curve, Momentum, Score, choose};
use bevy::prelude::*;
use core_sim::arena::ArenaInfo;
use core_sim::combat::CRUSH_RATIO;
use core_sim::prelude::*;

/// Bots finish what they started unless something is this much better.
const MOMENTUM: Momentum = Momentum {
    bonus: 0.5,
    half_life: 6.0,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
pub enum Goal {
    /// Nothing yet.
    #[default]
    Idle,
    /// Look for trouble at this node.
    Roam(NodeId),
    /// Duel, at the distance and in the style of the class.
    Fight(SlotId),
    /// Come at them from behind, by way of this node.
    Flank(SlotId, NodeId),
    /// Line up and drive into, or over, them.
    Ram(SlotId),
    /// Get away from something that would flatten this car.
    Flee(SlotId, NodeId),
    /// Go somewhere quiet until things look better.
    Retreat(NodeId),
    /// Slip out of sight while the gun cools down.
    Cover(NodeId),
    /// Get what lies on this pad.
    Fetch(u16),
    /// Sit on a high place and shoot.
    Hold(NodeId),
    /// Be inside the capture zone.
    Capture,
    /// Drive the course.
    Race,
    /// Shoot whoever is after a team mate.
    Help(SlotId),
    /// Leave mines or a puddle where others have to pass.
    Trap(NodeId),
    /// Drive the roads given to [`Brain::send`](super::Brain::send).
    Errand,
}

impl Goal {
    /// The enemy this goal is about.
    pub fn quarry(self) -> Option<SlotId> {
        match self {
            Self::Fight(slot) | Self::Flank(slot, _) | Self::Ram(slot) | Self::Help(slot) => {
                Some(slot)
            }
            _ => None,
        }
    }

    pub fn pad(self) -> Option<u16> {
        match self {
            Self::Fetch(pad) => Some(pad),
            _ => None,
        }
    }

    /// Short name for tests and statistics.
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Roam(_) => "roam",
            Self::Fight(_) => "fight",
            Self::Flank(..) => "flank",
            Self::Ram(_) => "ram",
            Self::Flee(..) => "flee",
            Self::Retreat(_) => "retreat",
            Self::Cover(_) => "cover",
            Self::Fetch(_) => "fetch",
            Self::Hold(_) => "hold",
            Self::Capture => "capture",
            Self::Race => "race",
            Self::Help(_) => "help",
            Self::Trap(_) => "trap",
            Self::Errand => "errand",
        }
    }

    /// The same plan, even if the exact spot has moved.
    pub fn same_idea(self, other: Self) -> bool {
        match (self, other) {
            (Self::Flee(a, _), Self::Flee(b, _)) | (Self::Flank(a, _), Self::Flank(b, _)) => a == b,
            (Self::Retreat(_), Self::Retreat(_)) | (Self::Cover(_), Self::Cover(_)) => true,
            (a, b) => a == b,
        }
    }
}

pub fn decide(s: &Situation, current: Goal, age: f32, rng: &mut SimRng) -> Goal {
    let mut options: Vec<(Goal, f32)> = Vec::with_capacity(48);
    let mut add = |goal: Goal, score: Score| {
        let total = score.total();
        if total > 0.0 {
            options.push((goal, total));
        }
    };

    if let Some(gate) = next_gate(s) {
        // In a race nothing counts but the next gate, and what lies on the way there. Whoever stops
        // to fight loses more time than a wreck costs the other; the guns work on the move.
        add(Goal::Race, Score::new(2.2));
        for pad in &s.world.field.pads {
            if on_the_way(s.me.position, s.me.forward(), gate, pad.position) {
                let score = fetch(s, pad.index, pad.kind, pad.position, pad.ready_in);
                add(Goal::Fetch(pad.index), score);
            }
        }
        return best_of(&options, current, age);
    }
    for foe in s.foes() {
        add(Goal::Fight(foe.car.slot), fight(s, &foe));
        add(Goal::Ram(foe.car.slot), ram::worth(s, &foe));
        if let Some((node, score)) = flank(s, &foe) {
            add(Goal::Flank(foe.car.slot, node), score);
        }
        if let Some((node, score)) = flee(s, &foe) {
            add(Goal::Flee(foe.car.slot, node), score);
        }
    }
    for pad in &s.world.field.pads {
        add(
            Goal::Fetch(pad.index),
            fetch(s, pad.index, pad.kind, pad.position, pad.ready_in),
        );
    }
    if s.world.field.mode == GameMode::KingOfTheDresser {
        add(Goal::Capture, capture(s));
    }
    if s.world.field.teams {
        for (foe, score) in help(s) {
            add(Goal::Help(foe), score);
        }
    }
    if let Some((node, score)) = hold(s, current) {
        add(Goal::Hold(node), score);
    }
    if let Some((node, score)) = retreat(s, current) {
        add(Goal::Retreat(node), score);
    }
    if let Some((node, score)) = cover(s, current) {
        add(Goal::Cover(node), score);
    }
    if let Some((node, score)) = trap(s, current) {
        add(Goal::Trap(node), score);
    }
    if let Some((node, score)) = roam(s, current, rng) {
        add(Goal::Roam(node), score);
    }
    best_of(&options, current, age)
}

/// The best option, with a head start for the one that is already running.
fn best_of(options: &[(Goal, f32)], current: Goal, age: f32) -> Goal {
    let running = options
        .iter()
        .position(|(goal, _)| goal.same_idea(current))
        .map(|index| (index, age));
    let scores: Vec<f32> = options.iter().map(|(_, score)| *score).collect();
    choose(&scores, running, MOMENTUM).map_or(current, |best| options[best].0)
}

/// Where a racer has to go next. Nothing in every other mode.
fn next_gate(s: &Situation) -> Option<Vec3> {
    let gates = &s.world.arena.checkpoints;
    if s.world.field.mode != GameMode::RaceToKill || gates.is_empty() {
        return None;
    }
    Some(gates[s.world.score.gate as usize % gates.len()].position)
}

/// Whether a pickup lies ahead, on this level, and costs hardly a detour on the way to a gate.
fn on_the_way(me: Vec3, nose: Vec3, gate: Vec3, pad: Vec3) -> bool {
    let offset = pad - me;
    let detour = offset.length() + pad.distance(gate) - me.distance(gate);
    offset.dot(nose) > 0.0 && offset.y.abs() < 5.0 && detour < 4.0 + me.distance(gate) * 0.08
}

/// Hurt drivers fight less, by temper.
pub(super) fn fit_to_fight(s: &Situation) -> f32 {
    if s.me.shielded {
        // Now or never.
        return 1.0;
    }
    let floor = (0.32 * s.character.care).clamp(0.05, 0.6);
    Curve::Line {
        from: floor * 0.4,
        to: floor + 0.3,
    }
    .at(s.me.health)
    .max(0.25)
        * if s.me.armed { 1.0 } else { 0.45 }
}

/// Too many hunters spoil the fun for the hunted.
fn room_for_another(s: &Situation, prey: SlotId) -> f32 {
    let hunters = s.world.field.hunters(prey, s.me.slot);
    if hunters < s.skill.gang as usize {
        1.0
    } else {
        0.45
    }
}

fn fight(s: &Situation, foe: &Foe) -> Score {
    let grudge = (foe.contact.harm / 50.0 + foe.contact.grudge).min(1.5);
    let weakened = 1.0 + 0.5 * (1.0 - foe.car.health) * s.character.greed;
    Score::new(1.0)
        .favour(s.skill.aggression * s.character.nerve.sqrt())
        .favour(if s.me.overcharged { 1.35 } else { 1.0 })
        .favour(1.0 + 0.45 * grudge * s.character.grudge.min(2.0))
        .favour(weakened)
        .when(
            foe.seconds,
            Curve::Bent {
                from: 24.0,
                to: 0.75,
                power: 0.8,
            },
        )
        .when(
            s.odds(foe.car),
            Curve::Line {
                from: -0.6,
                to: 1.2,
            },
        )
        .times(if foe.seen {
            1.0
        } else if foe.contact.fresh() {
            0.8
        } else {
            0.6
        })
        .times(if foe.car.shielded { 0.35 } else { 1.0 })
        .times(room_for_another(s, foe.car.slot))
        .times(fit_to_fight(s))
}

/// Light and quick cars come from behind when the other is looking.
fn flank(s: &Situation, foe: &Foe) -> Option<(NodeId, Score)> {
    let quick = match s.me.class() {
        VehicleClass::Buggy => 1.0,
        VehicleClass::Muscle => 0.75,
        VehicleClass::Loader => 0.6,
        _ => return None,
    };
    if !foe.contact.fresh() || foe.distance < 25.0 || foe.distance > 170.0 {
        return None;
    }
    let to_me = (s.me.position - foe.contact.position).normalize_or_zero();
    // Only worth it while the gun looks this way.
    let watched = foe.car.gun.dot(to_me);
    if watched < 0.3 {
        return None;
    }
    let behind = foe.contact.position - foe.car.gun.with_y(0.0).normalize_or_zero() * 28.0;
    let node = s.world.map.nearest(behind)?;
    let place = s.world.map.node(node);
    let there = (place.position - foe.contact.position).normalize_or_zero();
    if foe.car.gun.dot(there) > 0.1 {
        return None;
    }
    let score = Score::new(0.95)
        .favour(quick * s.skill.aggression)
        .when(watched, Curve::Line { from: 0.2, to: 0.9 })
        .when(
            s.reach.seconds(node),
            Curve::Line {
                from: 13.0,
                to: 1.5,
            },
        )
        .when(
            foe.car.mass,
            Curve::Line {
                from: 20.0,
                to: 160.0,
            },
        )
        .times(room_for_another(s, foe.car.slot))
        .times(fit_to_fight(s));
    Some((node, score))
}

/// Being run over is the worst way to go.
fn flee(s: &Situation, foe: &Foe) -> Option<(NodeId, Score)> {
    let ratio = foe.car.mass / s.me.mass;
    if ratio < CRUSH_RATIO || !foe.contact.clear || foe.distance > 48.0 || s.me.shielded {
        return None;
    }
    let to_me = (s.me.position - foe.car.position).normalize_or_zero();
    let closing = foe.car.velocity.dot(to_me);
    let node = away_from(s, foe.car.position + foe.car.velocity * 0.6)?;
    let score = Score::new(1.5)
        .favour(s.character.care.sqrt() * s.skill.caution.max(0.4))
        .when(
            closing,
            Curve::Line {
                from: 5.0,
                to: 27.0,
            },
        )
        // A rig starts its run from far away. It is no use to wait until it is here.
        .when(
            foe.distance,
            Curve::Line {
                from: 48.0,
                to: 17.0,
            },
        );
    Some((node, score))
}

fn fetch(s: &Situation, index: u16, kind: PickupKind, at: Vec3, ready_in: f32) -> Score {
    let seconds = s.seconds_to(at);
    // Good drivers know when an item comes back; others have to see it.
    let near = at.distance(s.me.position) < 60.0;
    let knows = near || s.skill.hazard_sense > 0.8;
    let there = !knows || ready_in <= seconds + 0.5;
    let missing = 1.0 - s.me.health;
    let motion = s.motion;
    let need = match kind {
        PickupKind::Repair => {
            Curve::Bent {
                from: 0.12,
                to: 0.85,
                power: 0.8,
            }
            .at(missing)
                * 1.5
                // Repairs put lost parts back on.
                + if s.me.armed { 0.0 } else { 0.8 }
        }
        PickupKind::Ammo => {
            let empty = 1.0 - f32::from(s.item.ammo) / f32::from(s.item.max_ammo.max(1));
            Curve::Line { from: 0.3, to: 1.0 }.at(empty) * 0.75
        }
        PickupKind::Boost => {
            let light = matches!(s.me.class(), VehicleClass::Buggy | VehicleClass::Muscle);
            (1.0 - motion.boost) * if light { 0.7 } else { 0.4 }
                + if motion.overheated { 0.5 } else { 0.0 }
        }
        PickupKind::Overcharge => 0.95,
        PickupKind::SuperGun | PickupKind::SuperItem => 1.2,
        PickupKind::Fuel => 0.0,
        PickupKind::Shield => 0.65 + 0.5 * missing,
    };
    // Somebody nearer will have taken it by the time this bot arrives.
    let field = s.world.field;
    let contested = field.plans.iter().enumerate().any(|(slot, plan)| {
        slot != s.me.slot.0 as usize
            && plan.fetches == Some(index)
            && field
                .car(SlotId(slot as u8))
                .is_some_and(|c| c.position.distance(at) < s.me.position.distance(at) * 0.8)
    });
    let errand: f32 = match s.me.class() {
        VehicleClass::Buggy => 1.25,
        VehicleClass::Tank => 0.65,
        VehicleClass::BigRig => 0.8,
        _ => 1.0,
    };
    let race = field.mode == GameMode::RaceToKill;
    let patience = if race { 2.4 } else { 13.5 };
    let care = if kind == PickupKind::Repair {
        s.character.care.sqrt()
    } else {
        1.0
    };
    Score::new(1.0)
        .only_if(there && need > 0.05)
        .favour(need * errand * s.character.greed.sqrt() * care * if race { 3.0 } else { 1.0 })
        .when(
            seconds,
            Curve::Bent {
                from: patience,
                to: 0.0,
                power: 0.7,
            },
        )
        .times(if contested { 0.4 } else { 1.0 })
}

/// The zone to go for: this one, or the next when this one moves before the car gets there.
/// `trip` is how many seconds that takes. The next zone is public from the warning on.
pub fn zone_to_hold(arena: &ArenaInfo, state: &MatchState, trip: f32) -> usize {
    let count = arena.zones.len().max(1);
    let (now, next) = (
        state.zone as usize % count,
        state.next_zone as usize % count,
    );
    if state.zone_warning() && state.zone_clock < trip {
        next
    } else {
        now
    }
}

fn capture(s: &Situation) -> Score {
    let arena = s.world.arena;
    if arena.zones.is_empty() {
        return Score::new(0.0);
    }
    let here = zone_to_hold(arena, s.world.state, 0.0);
    let seconds = s.seconds_to(arena.zones[here].position);
    Score::new(1.5)
        .favour(if s.character.temper == Temper::Greedy {
            1.1
        } else {
            1.0
        })
        .when(
            seconds,
            Curve::Bent {
                from: 45.0,
                to: 0.0,
                power: 0.5,
            },
        )
        .when(
            s.me.health,
            Curve::Line {
                from: -0.1,
                to: 0.35,
            },
        )
}

fn help(s: &Situation) -> Vec<(SlotId, Score)> {
    let field = s.world.field;
    let mut found = Vec::new();
    for &Assault { victim, by, .. } in &field.assaults {
        let (Some(mate), Some(foe)) = (field.car(victim), field.car(by)) else {
            continue;
        };
        if victim == s.me.slot || field.enemies(s.me, mate) || !field.enemies(s.me, foe) {
            continue;
        }
        let seconds = s.seconds_to(foe.position);
        let score = Score::new(1.05)
            .favour(s.skill.aggression)
            .when(
                seconds,
                Curve::Line {
                    from: 12.0,
                    to: 0.75,
                },
            )
            .when(mate.health, Curve::Line { from: 1.3, to: 0.2 })
            .times(fit_to_fight(s));
        found.push((by, score));
    }
    found
}

//! The loose toys: blocks that fall over, marbles that roll away, a can that clatters off the desk.

use super::ears::{Ears, Place};
use super::hits::Met;
use super::stage::{Hold, LoopKey, Shot, Stage};
use avian3d::prelude::*;
use bevy::ecs::entity::EntityHashMap;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::prelude::*;
use sound_gen::bank::Sfx;
use sound_gen::dsp::{clamp01, inverse_lerp, lerp};
use sound_gen::live::{Controls, Patch, TextureControls, TextureId};
use sound_gen::mix::Group;

/// Further away nobody hears a pencil.
const EARSHOT: f32 = 150.0;
/// Change of speed in one tick, in units/s, that makes a tick and that makes a crash. Lying still
/// costs about one, because gravity has to be held up.
const KNOCK: (f32, f32) = (4.0, 70.0);
/// Seconds a knock keeps weaker ones of the same toy quiet.
const REST: f32 = 0.25;
/// Rolling speeds in units/s that begin to be heard and that are as loud as it gets.
const ROLL: (f32, f32) = (6.0, 90.0);
/// Masses of a domino and of a heavy book.
const MASS: (f32, f32) = (0.5, 40.0);

/// Knocks of one kind within about [`HEAP_TIME`] seconds that are heard as a heap coming down, and how
/// far the single knocks step back while the recording of the heap plays.
const HEAP: f32 = 4.0;
const HEAP_TIME: f32 = 0.45;
const HEAP_LASTS: f32 = 1.6;
const BEHIND_HEAP: f32 = -7.0;

/// What the toys did in the last moments.
#[derive(Default)]
pub struct Knocks {
    /// The last knock of a toy: how hard, and when.
    toys: EntityHashMap<(f32, f32)>,
    heaps: HashMap<Sfx, Heap>,
}

/// Toys of one kind that knock at about the same time.
#[derive(Default)]
struct Heap {
    /// Recent knocks; fades with [`HEAP_TIME`].
    knocks: f32,
    /// When the last one fell, and until when the heap itself is heard.
    at: f32,
    until: f32,
}

impl Heap {
    /// Counts a knock. True when this one brings the heap down.
    fn knock(&mut self, now: f32) -> bool {
        self.knocks = 1.0 + self.knocks * (-(now - self.at) / HEAP_TIME).exp();
        self.at = now;
        let falls = self.knocks > HEAP && now > self.until;
        if falls {
            self.until = now + HEAP_LASTS;
        }
        falls
    }
}

/// Many of a kind at once.
fn heap_of(kind: PropKind) -> Option<Sfx> {
    match kind {
        PropKind::LetterBlock => Some(Sfx::BlocksTumble),
        PropKind::Brick => Some(Sfx::BricksTumble),
        PropKind::Domino => Some(Sfx::DominoRun),
        _ => None,
    }
}

/// What it sounds like on its way across the floor. Blocks and books only slide.
fn rolling_of(kind: PropKind) -> Option<TextureId> {
    match kind {
        PropKind::Marble => Some(TextureId::MarbleRoll),
        PropKind::Pencil => Some(TextureId::WoodRoll),
        PropKind::SodaCan => Some(TextureId::CanRoll),
        PropKind::Ball => Some(TextureId::BallRoll),
        PropKind::LetterBlock
        | PropKind::Brick
        | PropKind::Book
        | PropKind::Domino
        | PropKind::Cardboard => None,
    }
}

type Toy = (
    &'static PropKind,
    &'static GlobalTransform,
    &'static LinearVelocity,
    &'static ComputedMass,
);

pub fn toys(
    time: Res<Time>,
    ears: Res<Ears>,
    contacts: Collisions,
    toys: Query<Toy>,
    surfaces: Query<&GroundSurface>,
    mut stage: ResMut<Stage>,
    mut knocks: Local<Knocks>,
) {
    let now = time.elapsed_secs();
    knocks.toys.retain(|_, (_, at)| now - *at < 4.0 * REST);
    let mut touching: EntityHashMap<f32> = EntityHashMap::default();
    for pair in contacts.graph().iter_active_touching() {
        let impulse = pair.max_normal_impulse_magnitude();
        for (body, other, collider) in [
            (pair.body1, pair.body2, pair.collider2),
            (pair.body2, pair.body1, pair.collider1),
        ] {
            let Some((entity, (kind, at, velocity, mass))) =
                body.and_then(|e| Some((e, toys.get(e).ok()?)))
            else {
                continue;
            };
            let point = at.translation();
            if point.distance_squared(ears.point) > EARSHOT * EARSHOT {
                continue;
            }
            let soft = surfaces.get(collider).is_ok_and(|s| {
                matches!(
                    s,
                    GroundSurface::Carpet | GroundSurface::Fabric | GroundSurface::Rubber
                )
            });
            if rolling_of(*kind).is_some() {
                touching.insert(entity, if soft { 0.35 } else { 1.0 });
            }
            // Of two toys only the first speaks: the other one would say the same.
            if other.is_some_and(|o| o < entity && toys.contains(o)) {
                continue;
            }
            let jolt = impulse / mass.value().max(1e-3);
            let last = knocks.toys.get(&entity).copied().unwrap_or((0.0, -1.0));
            let felt = last.0 * (-(now - last.1) / REST).exp();
            if jolt < KNOCK.0 || jolt < 1.6 * felt {
                continue;
            }
            knocks.toys.insert(entity, (jolt, now));
            let hard = inverse_lerp(KNOCK.0.ln(), KNOCK.1.ln(), jolt.ln());
            let size = inverse_lerp(MASS.0.ln(), MASS.1.ln(), mass.value().max(1e-3).ln());
            let (light, heavy) = Met::Toy(*kind).voice();
            let place = Place::At {
                point,
                velocity: velocity.0,
            };
            let mut behind = 0.0;
            if let Some(sfx) = heap_of(*kind) {
                let heap = knocks.heaps.entry(sfx).or_default();
                if heap.knock(now) {
                    stage.play(Shot::new(sfx, place));
                }
                behind = if now < heap.until { BEHIND_HEAP } else { 0.0 };
            }
            let (sfx, level) = if hard > 0.62 {
                (heavy, lerp(-10.0, 0.0, (hard - 0.62) / 0.38))
            } else {
                (light, lerp(-12.0, 6.0, hard / 0.62))
            };
            let muffled = if soft { -8.0 } else { 0.0 };
            stage.play(
                Shot::new(sfx, place)
                    .level(level + muffled + behind + lerp(-3.0, 3.0, size))
                    .pitch(lerp(1.15, 0.85, size)),
            );
        }
    }
    for (entity, hardness) in touching {
        let Ok((kind, at, velocity, _)) = toys.get(entity) else {
            continue;
        };
        let speed = velocity.length();
        let pace = inverse_lerp(ROLL.0, ROLL.1, speed);
        let (Some(id), true) = (rolling_of(*kind), pace > 0.0) else {
            continue;
        };
        let mut hold = Hold::new(
            LoopKey::Thing(entity, 0),
            Patch::Texture(id),
            Controls::Texture(TextureControls {
                intensity: clamp01(pace.sqrt() * hardness),
                pitch: lerp(0.6, 1.7, pace),
            }),
            Group::Sfx,
            Place::At {
                point: at.translation(),
                velocity: velocity.0,
            },
        );
        hold.level = -2.0;
        hold.reach = 16.0;
        hold.priority = 1;
        stage.hold(hold);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tower_that_falls_is_one_sound_and_two_blocks_are_not() {
        let mut heap = Heap::default();
        assert!(!heap.knock(10.0) && !heap.knock(10.1));
        // A dozen blocks within half a second: the heap falls once.
        let falls = (0..12).filter(|i| heap.knock(20.0 + 0.04 * *i as f32));
        assert_eq!(falls.count(), 1);
        // Later the next one can fall.
        let falls = (0..12).filter(|i| heap.knock(30.0 + 0.04 * *i as f32));
        assert_eq!(falls.count(), 1);
    }
}

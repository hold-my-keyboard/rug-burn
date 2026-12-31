//! Things that happened, one after the other: [`FxCue`]s become sounds.

use super::alarm::{About, Nags, quieter};
use super::cars::{Heard, HeardItem, engine_of, floor_under, plastic, weight_of};
use super::ears::{Ears, Place};
use super::hits::{self, Met, Rammed};
use super::stage::{Shot, Stage};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::layers::sight_filter;
use core_sim::prelude::*;
use sound_gen::bank::Sfx;
use sound_gen::dsp::{Rng, inverse_lerp, lerp};
use sound_gen::live::EngineId;

/// Everybody else's shots are this much quieter than the player's, in dB.
const OTHERS: f32 = -2.0;
/// A shot that passes the ears closer than this whistles.
const NEAR_MISS: f32 = 16.0;
/// Something in the room further than this from the point of a crash was not hit.
const TOUCHING: f32 = 4.0;
/// A shot this close to a car with a shield hits the shield.
const SHIELD: f32 = 5.0;
/// Damage of one hit that is worth the big hit marker.
const BIG_HIT: f32 = 16.0;

/// Seconds a hard knock keeps weaker ones after it quiet. Bodies that push against each other report
/// contact every tick; only the first and every harder one is a hit, the rest is scraping.
const PUSHING: f32 = 0.4;

/// What a cue needs to know about a car.
#[derive(Clone, Copy, Default)]
struct Car {
    point: Vec3,
    velocity: Vec3,
    /// 0 = a buggy, 1 = the big tank.
    weight: f32,
    /// A body of plastic instead of sheet metal.
    plastic: bool,
    shielded: bool,
    floor: Option<GroundSurface>,
    engine: Option<EngineId>,
}

impl Car {
    fn of(car: &HeardItem) -> Self {
        Self {
            point: car.body.translation(),
            velocity: car.velocity.0,
            weight: weight_of(car.stats.mass),
            plastic: plastic(car.vehicle.shell),
            shielded: car.status.shielded > 0.0,
            floor: floor_under(car),
            engine: Some(engine_of(car.vehicle.shell)),
        }
    }
}

/// What a cue needs to know beyond itself.
#[derive(Default)]
struct Scene {
    own: Option<SlotId>,
    cars: HashMap<SlotId, Car>,
}

/// Who is pressed against whom: strength and time of the last hit.
#[derive(Default)]
pub struct Contacts(HashMap<(SlotId, Option<SlotId>), (f32, f32)>);

impl Contacts {
    /// Whether this contact is a new hit.
    fn is_hit(&mut self, a: SlotId, b: Option<SlotId>, strength: f32, now: f32) -> bool {
        let last = self.0.entry((a, b)).or_insert((0.0, now));
        let felt = last.0 * (-(now - last.1) / PUSHING).exp();
        let hit = strength > 1.5 * felt + 24.0;
        *last = (strength.max(felt), now);
        hit
    }
}

impl Scene {
    /// On the player's own car a sound is right here; everybody else is somewhere in the room.
    fn at(&self, slot: SlotId, point: Vec3) -> Place {
        if self.own == Some(slot) {
            Place::Own
        } else {
            let velocity = self.car(slot).velocity;
            Place::At { point, velocity }
        }
    }

    fn car(&self, slot: SlotId) -> Car {
        self.cars.get(&slot).copied().unwrap_or_default()
    }

    fn others(&self, slot: SlotId) -> f32 {
        if self.own == Some(slot) { 0.0 } else { OTHERS }
    }

    /// Whether a point lies on a car that cannot be hurt.
    fn on_shield(&self, point: Vec3) -> bool {
        self.cars
            .values()
            .any(|c| c.shielded && c.point.distance(point) < SHIELD)
    }
}

pub fn cues(
    mut cues: MessageReader<FxCue>,
    cars: Query<Heard>,
    room: Space,
    surfaces: Query<&GroundSurface>,
    toys: Query<&PropKind>,
    ears: Res<Ears>,
    time: Res<Time>,
    mut stage: ResMut<Stage>,
    mut contacts: Local<Contacts>,
    mut nags: Local<Nags>,
    mut chance: Local<Option<Rng>>,
) {
    if cues.is_empty() {
        return;
    }
    let scene = Scene {
        own: cars.iter().find(|c| c.local).map(|c| c.vehicle.slot),
        cars: cars.iter().map(|c| (c.vehicle.slot, Car::of(&c))).collect(),
    };
    // What stands at a point of the room.
    let filter = sight_filter();
    let met = |point: Vec3| {
        let thing = room.project_point(point, true, &filter)?;
        if thing.point.distance(point) > TOUCHING {
            return None;
        }
        let toy = toys.get(thing.entity).map(|k| Met::Toy(*k));
        toy.or_else(|_| surfaces.get(thing.entity).map(|s| Met::Surface(*s)))
            .ok()
    };
    let rng = chance.get_or_insert_with(|| Rng::named("cues", 0));
    let now = time.elapsed_secs();
    let mut play = |shot| stage.play(shot);
    for cue in cues.read() {
        if let FxCue::Ram {
            a,
            b,
            point,
            strength,
            ..
        } = *cue
        {
            if contacts.is_hit(a, b, strength, now) {
                ram(&scene, a, b, point, strength, &met, &mut play);
            }
        } else {
            translate(cue, &scene, &ears, now, &mut nags, rng, &mut play);
        }
    }
}

/// Two cars, or a car and something in the room, run into each other.
fn ram(
    scene: &Scene,
    a: SlotId,
    b: Option<SlotId>,
    point: Vec3,
    strength: f32,
    met: &dyn Fn(Vec3) -> Option<Met>,
    play: &mut dyn FnMut(Shot),
) {
    let own = scene.own.is_some() && (scene.own == Some(a) || scene.own == b);
    let level = if own { 0.0 } else { OTHERS };
    let car = scene.car(a);
    let (weight, met) = match b.map(|b| scene.car(b)) {
        Some(other) => (
            car.weight.max(other.weight),
            Rammed::Car {
                plastic: other.plastic,
            },
        ),
        None => (
            car.weight,
            Rammed::Thing(met(point).unwrap_or(Met::Surface(GroundSurface::Hardwood))),
        ),
    };
    // Close to the ears either way, but where exactly is worth hearing.
    let place = Place::fixed(point);
    hits::ram(place, strength, weight, car.plastic, met, &mut |shot| {
        play(shot.level(shot.level + level).mine(own));
    });
}

/// One cue, as many sounds as it takes.
fn translate(
    cue: &FxCue,
    scene: &Scene,
    ears: &Ears,
    now: f32,
    nags: &mut Nags,
    rng: &mut Rng,
    play: &mut dyn FnMut(Shot),
) {
    match *cue {
        FxCue::Fired {
            slot,
            weapon,
            muzzle,
            ..
        } => fired(scene, slot, weapon, muzzle, rng, play),
        FxCue::Tracer { weapon, from, to } => {
            // The player's own shots start right at the ears; those do not whistle past.
            let along = to - from;
            let t =
                ((ears.point - from).dot(along) / along.length_squared().max(1e-3)).clamp(0.0, 1.0);
            let nearest = from + along * t;
            if t > 0.12 && t < 0.98 && nearest.distance(ears.point) < NEAR_MISS && rng.chance(0.6) {
                let sfx = if weapon == DamageSource::Primary(PrimaryWeapon::RailZapper) {
                    Sfx::RailArc
                } else {
                    Sfx::Ricochet
                };
                play(Shot::new(sfx, Place::fixed(nearest)).level(4.0));
            }
        }
        FxCue::Impact {
            weapon,
            point,
            material,
            ..
        } => {
            let shield = material == HitMaterial::Vehicle && scene.on_shield(point);
            hits::impact(weapon, Place::fixed(point), material, shield, rng, play);
        }
        FxCue::Explosion {
            source,
            point,
            radius,
        } => explosion(source, point, radius, rng, play),
        FxCue::EmpPulse { slot, point, .. } => {
            play(Shot::new(Sfx::EmpPulse, scene.at(slot, point)));
        }
        FxCue::Crushed { victim, point, .. } => {
            play(Shot::new(Sfx::Crush, scene.at(victim, point)));
        }
        FxCue::Tool { slot, act, point } => {
            // The fork is heard by what it carries, see `changes`. The claw has sounds of its own.
            let claw = scene.car(slot).engine == Some(EngineId::HoverFans);
            let sounds: &[Sfx] = match act {
                ToolAct::Grab if claw => &[Sfx::ClawFire, Sfx::ClawCatch],
                ToolAct::Swing if claw => &[Sfx::ClawFire],
                ToolAct::Throw | ToolAct::LetGo if claw => &[Sfx::ClawRelease],
                ToolAct::Swing => &[Sfx::LiftStop],
                _ => &[],
            };
            for (k, sound) in sounds.iter().enumerate() {
                // The claw flies before it bites.
                let shot = Shot::new(*sound, scene.at(slot, point)).delay(0.09 * k as f32);
                play(shot.level(scene.others(slot)));
            }
        }
        FxCue::PartLost {
            point, velocity, ..
        } => {
            play(Shot::new(Sfx::PartTear, Place::fixed(point)));
            // Where it comes down.
            let time = rng.range(0.35, 0.6);
            let place = Place::fixed(point + velocity * time * Vec3::new(0.7, 0.0, 0.7));
            play(Shot::new(Sfx::PartBounce, place).delay(time));
        }
        FxCue::Wrecked { slot, point, .. } => {
            play(Shot::new(Sfx::Wreck, scene.at(slot, point)));
            // What rains down afterwards.
            for (sfx, chance, wait) in [
                (Sfx::WreckGlass, 0.8, (0.05, 0.2)),
                (Sfx::Screws, 0.8, (0.35, 0.7)),
                (Sfx::Hubcap, 0.6, (0.5, 1.0)),
            ] {
                if rng.chance(chance) {
                    let place = Place::fixed(point + scatter(rng, 9.0));
                    play(Shot::new(sfx, place).delay(rng.range(wait.0, wait.1)));
                }
            }
        }
        FxCue::Spawned { slot, point } => {
            let (place, level) = (scene.at(slot, point), scene.others(slot) * 2.0);
            play(Shot::new(Sfx::Spawn, place).level(level));
            if let Some(engine) = scene.car(slot).engine {
                play(
                    Shot::new(Sfx::EngineStart, place)
                        .level(level)
                        .take(engine as usize),
                );
            }
        }
        FxCue::PutBack { slot, point, .. } => {
            play(Shot::new(Sfx::PutBack, scene.at(slot, point)));
        }
        FxCue::Landed { slot, point, speed } => {
            let car = scene.car(slot);
            let floor = car.floor.unwrap_or(GroundSurface::Hardwood);
            let level = scene.others(slot);
            hits::landing(scene.at(slot, point), speed, car.weight, floor, level, play);
        }
        FxCue::PickedUp { slot, kind, point } => {
            let sfx = match kind {
                PickupKind::Repair => Sfx::PickupRepair,
                PickupKind::Ammo => Sfx::PickupAmmo,
                PickupKind::Boost | PickupKind::Fuel => Sfx::PickupBoost,
                PickupKind::Overcharge | PickupKind::SuperGun | PickupKind::SuperItem => {
                    Sfx::PickupOvercharge
                }
                PickupKind::Shield => Sfx::PickupShield,
            };
            let small = if kind == PickupKind::Fuel { -5.0 } else { 0.0 };
            play(Shot::new(sfx, scene.at(slot, point)).level(scene.others(slot) * 3.0 + small));
        }
        FxCue::Trick { slot, point, .. } => {
            play(Shot::new(Sfx::PickupBoost, scene.at(slot, point)).level(scene.others(slot)));
        }
        FxCue::Boosted { slot, point } => {
            play(Shot::new(Sfx::Booster, scene.at(slot, point)).level(scene.others(slot)));
        }
        FxCue::TirePopped { slot, point, .. } => {
            play(Shot::new(Sfx::TirePop, scene.at(slot, point)));
        }
        FxCue::PropBroken { kind, point, .. } => {
            play(Shot::new(hits::breaking(kind), Place::fixed(point)));
        }
        FxCue::Hit {
            victim,
            by,
            source,
            amount,
            killed,
            ..
        } => {
            // Flames are heard as fire, not as ten hits a second.
            let ticking = matches!(
                source,
                DamageSource::Fire | DamageSource::Primary(PrimaryWeapon::Torch)
            );
            if by.is_some() && by == scene.own && Some(victim) != scene.own {
                if killed {
                    play(Shot::new(Sfx::HitKill, Place::Flat));
                } else if !ticking {
                    let level = lerp(-3.0, 4.0, inverse_lerp(2.0, 60.0, amount));
                    let sfx = if amount >= BIG_HIT {
                        Sfx::HitMarkerHeavy
                    } else {
                        Sfx::HitMarker
                    };
                    play(Shot::new(sfx, Place::Flat).level(level));
                }
            }
            if Some(victim) == scene.own && !ticking {
                let level = lerp(-5.0, 6.0, inverse_lerp(2.0, 60.0, amount));
                play(Shot::new(Sfx::ArmorDull, Place::Own).level(level));
            }
        }
        FxCue::Ignited { slot, point, .. } => {
            play(Shot::new(Sfx::Ignite, scene.at(slot, point)));
        }
        FxCue::LockOn { by, target } => {
            // A target that passes a table leg is lost and found again several times a second. That
            // is still the same lock, for the hunter and for the hunted.
            let hunter = Some(by) == scene.own;
            if (hunter || Some(target) == scene.own) && nags.age(About::Locked(target), now) == 0.0
            {
                let pips = Shot::new(Sfx::MissileLock, Place::Flat);
                play(if hunter {
                    pips
                } else {
                    pips.pitch(0.72).level(3.0)
                });
            }
        }
        FxCue::MineArmed { point } => play(Shot::new(Sfx::MineArm, Place::fixed(point))),
        FxCue::MineBeep { point } => {
            // Somebody who parks next to a mine knows about it after a few beeps.
            let mine = About::Mine(point.round().as_ivec3());
            if let Some(level) = quieter(nags.age(mine, now)) {
                play(Shot::new(Sfx::MineBeep, Place::fixed(point)).level(level));
            }
        }
        FxCue::PatchLaid { surface, point, .. } => {
            let sfx = if surface == GroundSurface::Glue {
                Sfx::GlueSplat
            } else {
                Sfx::OilSplat
            };
            play(Shot::new(sfx, Place::fixed(point)));
        }
        FxCue::PatchIgnited { point, .. } => play(Shot::new(Sfx::OilIgnite, Place::fixed(point))),
        FxCue::SentryDropped { point, .. } => {
            play(Shot::new(Sfx::Hitch, Place::fixed(point)));
            play(Shot::new(Sfx::SentryUnfold, Place::fixed(point)).delay(0.12));
        }
        FxCue::PickupReady { point, .. } => play(Shot::new(Sfx::PadReady, Place::fixed(point))),
        // Somebody else's business: `ram`, which needs the room, and `announcer`.
        FxCue::Ram { .. } | FxCue::Assist { .. } | FxCue::Announce(_) => {}
    }
}

fn fired(
    scene: &Scene,
    slot: SlotId,
    weapon: DamageSource,
    muzzle: Vec3,
    rng: &mut Rng,
    play: &mut dyn FnMut(Shot),
) {
    let place = scene.at(slot, muzzle);
    let own = scene.own == Some(slot);
    let level = scene.others(slot);
    let sfx = match weapon {
        DamageSource::Primary(PrimaryWeapon::NailGatling) => {
            if rng.chance(0.3) {
                let time = rng.range(0.22, 0.4);
                play(Shot::new(Sfx::Casing, Place::fixed(muzzle)).delay(time));
            }
            Sfx::GatlingShot
        }
        DamageSource::Primary(PrimaryWeapon::Mortar) => {
            if own {
                play(Shot::new(Sfx::CannonReload, place).delay(0.62));
            }
            // The room answers.
            play(Shot::new(Sfx::CannonTail, place).level(level).delay(0.07));
            Sfx::CannonShot
        }
        DamageSource::Primary(PrimaryWeapon::RailZapper) => {
            play(Shot::new(Sfx::RailArc, place).level(level).delay(0.14));
            Sfx::RailShot
        }
        // Burns as a loop, see `arms`.
        DamageSource::Primary(PrimaryWeapon::Torch) => return,
        DamageSource::Primary(PrimaryWeapon::SawLauncher) => Sfx::SawShot,
        DamageSource::Secondary(item) => match item {
            SecondaryWeapon::HomingMissiles => Sfx::MissileLaunch,
            SecondaryWeapon::CapMines => Sfx::MineDrop,
            SecondaryWeapon::GlueDispenser => Sfx::GlueShot,
            SecondaryWeapon::OilDispenser => Sfx::OilShot,
            SecondaryWeapon::EmpShock => Sfx::EmpCharge,
            SecondaryWeapon::RamPlow => Sfx::PlowThrust,
            SecondaryWeapon::SentryTrailer => Sfx::SentryShot,
        },
        DamageSource::Ram
        | DamageSource::Crush
        | DamageSource::Fire
        | DamageSource::Hazard
        | DamageSource::Fall => return,
    };
    // The trailer shoots from where it stands, not from the car that dropped it.
    let place = if sfx == Sfx::SentryShot {
        Place::fixed(muzzle)
    } else {
        place
    };
    play(Shot::new(sfx, place).level(level));
}

fn explosion(
    source: DamageSource,
    point: Vec3,
    radius: f32,
    rng: &mut Rng,
    play: &mut dyn FnMut(Shot),
) {
    let place = Place::fixed(point);
    let big = radius >= 14.0;
    let sfx = match source {
        DamageSource::Secondary(SecondaryWeapon::HomingMissiles) => Sfx::MissileBang,
        DamageSource::Secondary(SecondaryWeapon::CapMines) => Sfx::MineBang,
        _ if radius < 6.5 => Sfx::ExplosionSmall,
        _ if big => Sfx::ExplosionLarge,
        _ => Sfx::ExplosionMedium,
    };
    play(Shot::new(sfx, place));
    if radius >= 6.5 {
        let level = if big { 0.0 } else { -4.0 };
        play(Shot::new(Sfx::ExplosionSub, place).level(level));
        play(
            Shot::new(
                Sfx::Debris,
                Place::fixed(point + scatter(rng, 0.6 * radius)),
            )
            .level(level)
            .delay(rng.range(0.2, 0.45)),
        );
    }
}

/// Somewhere around a point, on the floor.
fn scatter(rng: &mut Rng, radius: f32) -> Vec3 {
    Vec3::new(radius * rng.signed(), 0.0, radius * rng.signed())
}

#[cfg(test)]
mod tests;

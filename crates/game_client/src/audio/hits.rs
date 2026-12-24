//! What things sound like when they meet: shots on a sofa, a bumper on a book, tyres on the floor
//! after a jump.

use super::ears::Place;
use super::stage::Shot;
use core_sim::prelude::*;
use sound_gen::bank::Sfx;
use sound_gen::dsp::{Rng, inverse_lerp, lerp};

/// Contact strengths (mass times speed) of a nudge and of a head-on crash of two heavy cars.
const RAM: (f32, f32) = (140.0, 5000.0);
/// Share of that range where a knock becomes a crash.
const CRASH: f32 = 0.38;
/// Downward speeds of a hop and of a fall from the desk, units/s.
const FALL: (f32, f32) = (6.0, 50.0);
/// From here the springs hit their stops.
const BOTTOM_OUT: f32 = 32.0;

/// What a car ran into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rammed {
    Car { plastic: bool },
    Thing(Met),
}

/// Something a car, a wheel or a shot can meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Met {
    Surface(GroundSurface),
    Toy(PropKind),
}

impl Met {
    /// The light and the heavy sound of it.
    pub fn voice(self) -> (Sfx, Sfx) {
        match self {
            Self::Surface(surface) => match surface {
                GroundSurface::Hardwood
                | GroundSurface::Soda
                | GroundSurface::Oil
                | GroundSurface::Glue => (Sfx::WoodLight, Sfx::WoodHeavy),
                GroundSurface::Carpet | GroundSurface::Fabric | GroundSurface::Rubber => {
                    (Sfx::FabricLight, Sfx::FabricHeavy)
                }
                GroundSurface::PlasticTrack | GroundSurface::HardPlastic => {
                    (Sfx::PlasticLight, Sfx::PlasticHeavy)
                }
                GroundSurface::Cardboard => (Sfx::CardboardLight, Sfx::CardboardHeavy),
                GroundSurface::Paper => (Sfx::BookLight, Sfx::BookHeavy),
                GroundSurface::Metal => (Sfx::TinLight, Sfx::TinHeavy),
                GroundSurface::Glass => (Sfx::GlassLight, Sfx::GlassHeavy),
            },
            Self::Toy(kind) => match kind {
                PropKind::LetterBlock => (Sfx::BlockLight, Sfx::WoodHeavy),
                PropKind::Brick => (Sfx::BrickLight, Sfx::BrickHeavy),
                PropKind::Marble => (Sfx::GlassLight, Sfx::GlassHeavy),
                PropKind::Pencil => (Sfx::PencilLight, Sfx::PencilLight),
                PropKind::Book => (Sfx::BookLight, Sfx::BookHeavy),
                PropKind::SodaCan => (Sfx::TinLight, Sfx::TinHeavy),
                PropKind::Domino => (Sfx::DominoLight, Sfx::DominoLight),
                PropKind::Cardboard => (Sfx::CardboardLight, Sfx::CardboardHeavy),
                PropKind::Ball => (Sfx::BallLight, Sfx::FabricHeavy),
            },
        }
    }
}

/// The end of a toy.
pub fn breaking(kind: PropKind) -> Sfx {
    match kind {
        PropKind::LetterBlock => Sfx::BlockBreak,
        PropKind::Brick => Sfx::BrickBreak,
        PropKind::Marble => Sfx::MarbleBreak,
        PropKind::Pencil => Sfx::PencilBreak,
        PropKind::Book => Sfx::BookBreak,
        PropKind::SodaCan => Sfx::CanBreak,
        PropKind::Domino => Sfx::DominoBreak,
        PropKind::Cardboard => Sfx::BoxBreak,
        PropKind::Ball => Sfx::BallBreak,
    }
}

/// A shot lands. `shield`: on a car that cannot be hurt.
pub fn impact(
    weapon: DamageSource,
    place: Place,
    material: HitMaterial,
    shield: bool,
    rng: &mut Rng,
    play: &mut dyn FnMut(Shot),
) {
    if shield {
        play(Shot::new(Sfx::ShieldHit, place));
        return;
    }
    let (nail, light, heavy) = match material {
        HitMaterial::Hard => (Sfx::NailHard, Sfx::WoodLight, Sfx::WoodHeavy),
        HitMaterial::Soft => (Sfx::NailSoft, Sfx::FabricLight, Sfx::FabricHeavy),
        HitMaterial::Plastic => (Sfx::NailPlastic, Sfx::PlasticLight, Sfx::PlasticHeavy),
        HitMaterial::Vehicle => (Sfx::NailVehicle, Sfx::MetalLight, Sfx::MetalHeavy),
    };
    match weapon {
        DamageSource::Primary(PrimaryWeapon::NailGatling)
        | DamageSource::Secondary(SecondaryWeapon::SentryTrailer) => {
            play(Shot::new(nail, place));
            if material != HitMaterial::Soft && rng.chance(0.12) {
                play(Shot::new(Sfx::Ricochet, place).delay(0.01));
            }
        }
        DamageSource::Primary(PrimaryWeapon::RailZapper) => {
            play(Shot::new(heavy, place).level(-5.0));
            play(Shot::new(Sfx::RailImpact, place));
        }
        DamageSource::Primary(PrimaryWeapon::SawLauncher) => match material {
            HitMaterial::Vehicle => play(Shot::new(Sfx::SawBite, place)),
            HitMaterial::Soft => play(Shot::new(heavy, place).level(-8.0)),
            _ => play(Shot::new(Sfx::SawBounce, place)),
        },
        DamageSource::Primary(PrimaryWeapon::Torch) => {
            if material == HitMaterial::Vehicle {
                play(Shot::new(Sfx::TorchSizzle, place));
            }
        }
        DamageSource::Secondary(SecondaryWeapon::RamPlow) => {
            play(Shot::new(Sfx::PlowSlam, place));
        }
        // Their explosion or splash follows in the same moment.
        DamageSource::Primary(PrimaryWeapon::Mortar)
        | DamageSource::Secondary(
            SecondaryWeapon::HomingMissiles
            | SecondaryWeapon::CapMines
            | SecondaryWeapon::GlueDispenser
            | SecondaryWeapon::OilDispenser
            | SecondaryWeapon::EmpShock,
        ) => play(Shot::new(light, place)),
        DamageSource::Ram
        | DamageSource::Crush
        | DamageSource::Fire
        | DamageSource::Hazard
        | DamageSource::Fall => {}
    }
}

/// The light and the heavy sound of a car body: a tin toy crunches, a plastic one clatters.
fn body(plastic: bool) -> (Sfx, Sfx) {
    if plastic {
        (Sfx::PlasticLight, Sfx::PlasticHeavy)
    } else {
        (Sfx::MetalLight, Sfx::MetalHeavy)
    }
}

/// A car hits another car or something in the room. `weight` is that of the heavier one, 0..1,
/// `plastic` what its body is made of.
pub fn ram(
    place: Place,
    strength: f32,
    weight: f32,
    plastic: bool,
    met: Rammed,
    play: &mut dyn FnMut(Shot),
) {
    let force = inverse_lerp(RAM.0.ln(), RAM.1.ln(), strength.max(1.0).ln());
    let pitch = lerp(1.18, 0.82, weight);
    let crash = force > CRASH;
    let level = if crash {
        lerp(-9.0, 2.5, inverse_lerp(CRASH, 1.0, force))
    } else {
        lerp(-9.0, 5.0, force / CRASH)
    };
    let mut hit = |(light, heavy): (Sfx, Sfx), level: f32| {
        let shot = Shot::new(if crash { heavy } else { light }, place);
        play(shot.level(level).pitch(pitch));
    };
    match met {
        Rammed::Car { plastic: other } => {
            // Two bodies of the same kind are one sound, two kinds are heard next to each other.
            hit(body(plastic && other), level);
            if plastic != other {
                hit(body(true), level - 3.0);
            }
        }
        Rammed::Thing(met) => {
            // The thing speaks first, the car answers a little quieter: a pillow swallows most of it.
            let soft = matches!(met.voice().1, Sfx::FabricHeavy);
            hit(met.voice(), level);
            hit(body(plastic), level - if soft { 14.0 } else { 5.0 });
        }
    }
}

/// Wheels back on the ground.
pub fn landing(
    place: Place,
    speed: f32,
    weight: f32,
    floor: GroundSurface,
    level: f32,
    play: &mut dyn FnMut(Shot),
) {
    let hard = inverse_lerp(FALL.0, FALL.1, speed);
    let heavy = hard * (0.45 + 0.75 * weight);
    let (light_sound, heavy_sound) = match floor {
        GroundSurface::Carpet | GroundSurface::Fabric | GroundSurface::Rubber => {
            (Sfx::LandSoftLight, Sfx::LandSoftHeavy)
        }
        GroundSurface::PlasticTrack | GroundSurface::HardPlastic => {
            (Sfx::LandPlasticLight, Sfx::LandPlasticHeavy)
        }
        _ => (Sfx::LandLight, Sfx::LandHeavy),
    };
    let (sfx, loud) = if heavy > 0.34 {
        (heavy_sound, lerp(-9.0, 2.0, heavy.min(1.0)))
    } else {
        (light_sound, lerp(-10.0, 5.0, hard))
    };
    let pitch = lerp(1.2, 0.8, weight);
    play(Shot::new(sfx, place).level(level + loud).pitch(pitch));
    if speed > BOTTOM_OUT {
        play(
            Shot::new(Sfx::LandBottom, place)
                .level(level + lerp(-6.0, 0.0, hard))
                .pitch(pitch)
                .delay(0.03),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::Vec3;

    const HERE: Place = Place::At {
        point: Vec3::ZERO,
        velocity: Vec3::ZERO,
    };

    fn rams(strength: f32, plastic: bool, met: Rammed) -> Vec<Shot> {
        let mut shots = Vec::new();
        ram(HERE, strength, 0.5, plastic, met, &mut |s| shots.push(s));
        shots
    }

    /// Two cars of sheet metal.
    fn crash(strength: f32) -> Shot {
        rams(strength, false, Rammed::Car { plastic: false })[0]
    }

    #[test]
    fn a_crash_is_louder_than_a_nudge() {
        assert_eq!(crash(170.0).sfx, Sfx::MetalLight);
        assert_eq!(crash(4500.0).sfx, Sfx::MetalHeavy);
        assert!(crash(4500.0).level > crash(1400.0).level);
    }

    #[test]
    fn plastic_clatters_and_metal_crunches() {
        let heard = |one, other| -> Vec<Sfx> {
            let shots = rams(4500.0, one, Rammed::Car { plastic: other });
            shots.iter().map(|s| s.sfx).collect()
        };
        assert_eq!(heard(false, false), [Sfx::MetalHeavy]);
        assert_eq!(heard(true, true), [Sfx::PlasticHeavy]);
        assert_eq!(heard(true, false), [Sfx::MetalHeavy, Sfx::PlasticHeavy]);
        assert_eq!(heard(true, false), heard(false, true));
    }

    #[test]
    fn furniture_answers_with_its_own_voice() {
        let on = |met| rams(2800.0, false, Rammed::Thing(met));
        let sofa = on(Met::Surface(GroundSurface::Fabric));
        assert_eq!(sofa[0].sfx, Sfx::FabricHeavy);
        // The body is hardly heard behind a cushion, and clearly on a book.
        let book = on(Met::Toy(PropKind::Book));
        assert_eq!(book[0].sfx, Sfx::BookHeavy);
        assert!(sofa[1].level < book[1].level);
    }

    #[test]
    fn landings_know_the_floor_and_the_weight() {
        let land = |speed, weight, floor| {
            let mut shots = Vec::new();
            landing(HERE, speed, weight, floor, 0.0, &mut |s| shots.push(s));
            shots
        };
        let on = |floor| land(40.0, 0.8, floor)[0].sfx;
        assert_eq!(on(GroundSurface::Carpet), Sfx::LandSoftHeavy);
        assert_eq!(on(GroundSurface::PlasticTrack), Sfx::LandPlasticHeavy);
        assert_eq!(on(GroundSurface::Hardwood), Sfx::LandHeavy);
        let buggy = land(13.0, 0.0, GroundSurface::Hardwood);
        assert_eq!((buggy.len(), buggy[0].sfx), (1, Sfx::LandLight));
    }

    #[test]
    fn a_shield_rings_instead_of_the_body() {
        let mut shots = Vec::new();
        impact(
            DamageSource::Primary(PrimaryWeapon::NailGatling),
            HERE,
            HitMaterial::Vehicle,
            true,
            &mut Rng::new(1),
            &mut |s| shots.push(s.sfx),
        );
        assert_eq!(shots, [Sfx::ShieldHit]);
    }
}

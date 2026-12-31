//! Cues without a match: which sounds come out for one thing that happened.

use super::*;

fn heard(cue: FxCue) -> Vec<Shot> {
    let car = |x: f32, weight: f32, shielded: bool| Car {
        point: Vec3::X * x,
        weight,
        shielded,
        ..Default::default()
    };
    let scene = Scene {
        own: Some(SlotId(0)),
        cars: [
            (SlotId(0), car(0.0, 0.3, false)),
            (SlotId(1), car(40.0, 0.8, true)),
        ]
        .into_iter()
        .collect(),
    };
    let mut shots = Vec::new();
    let (mut nags, mut rng) = (Nags::default(), Rng::new(3));
    translate(
        &cue,
        &scene,
        &Ears::default(),
        0.0,
        &mut nags,
        &mut rng,
        &mut |s| shots.push(s),
    );
    shots
}

#[test]
fn a_lock_that_flickers_is_heard_once() {
    let scene = Scene {
        own: Some(SlotId(0)),
        ..Default::default()
    };
    let (mut nags, mut rng) = (Nags::default(), Rng::new(3));
    let mut heard = |by: u8, target: u8, now: f32| {
        let cue = FxCue::LockOn {
            by: SlotId(by),
            target: SlotId(target),
        };
        let mut count = 0;
        let ears = Ears::default();
        translate(&cue, &scene, &ears, now, &mut nags, &mut rng, &mut |_| {
            count += 1;
        });
        count
    };
    assert_eq!(heard(0, 3, 10.0), 1);
    assert_eq!(heard(0, 3, 10.2), 0);
    // Another target is news, and so is somebody who aims at the player.
    assert_eq!(heard(0, 4, 10.4), 1);
    assert_eq!(heard(5, 0, 10.6), 1);
    assert_eq!(heard(6, 0, 12.0), 0);
    // What the others do to each other is their business.
    assert_eq!(heard(5, 6, 13.0), 0);
    assert_eq!(heard(0, 3, 30.0), 1);
}

#[test]
fn every_weapon_makes_a_sound_when_it_fires() {
    for weapon in PrimaryWeapon::ALL {
        let shots = heard(FxCue::Fired {
            slot: SlotId(1),
            weapon: DamageSource::Primary(weapon),
            muzzle: Vec3::X * 40.0,
            direction: Vec3::X,
        });
        assert_eq!(
            shots.is_empty(),
            weapon == PrimaryWeapon::Torch,
            "{weapon:?}"
        );
    }
    for weapon in SecondaryWeapon::ALL {
        let shots = heard(FxCue::Fired {
            slot: SlotId(1),
            weapon: DamageSource::Secondary(weapon),
            muzzle: Vec3::X * 40.0,
            direction: Vec3::X,
        });
        assert!(!shots.is_empty(), "{weapon:?}");
    }
}

#[test]
fn a_shot_on_a_shielded_car_rings() {
    let shot = |x| {
        heard(FxCue::Impact {
            weapon: DamageSource::Primary(PrimaryWeapon::NailGatling),
            point: Vec3::X * x,
            normal: Vec3::Y,
            material: HitMaterial::Vehicle,
        })[0]
            .sfx
    };
    assert_eq!(shot(41.0), Sfx::ShieldHit);
    assert_eq!(shot(1.0), Sfx::NailVehicle);
}

#[test]
fn bigger_blasts_have_more_below() {
    let blast = |radius| {
        heard(FxCue::Explosion {
            source: DamageSource::Hazard,
            point: Vec3::ZERO,
            radius,
        })
    };
    assert_eq!(blast(4.0).len(), 1);
    assert!(blast(20.0).iter().any(|s| s.sfx == Sfx::ExplosionSub));
}

#[test]
fn pushing_is_one_hit_until_it_gets_harder() {
    let mut contacts = Contacts::default();
    let mut hit = |strength, now| contacts.is_hit(SlotId(0), Some(SlotId(1)), strength, now);
    assert!(hit(900.0, 0.0));
    assert!(!hit(800.0, 0.02));
    assert!(!hit(700.0, 0.04));
    assert!(hit(4000.0, 0.06));
    assert!(!hit(900.0, 0.1));
    assert!(hit(900.0, 3.0));
}

#[test]
fn only_the_shooter_hears_the_hit_marker() {
    let hit = |by, victim| {
        heard(FxCue::Hit {
            victim: SlotId(victim),
            by: Some(SlotId(by)),
            source: DamageSource::Primary(PrimaryWeapon::Mortar),
            amount: 20.0,
            point: Vec3::ZERO,
            part: PartId::Hood,
            killed: false,
        })
    };
    assert_eq!(hit(0, 1)[0].sfx, Sfx::HitMarkerHeavy);
    assert_eq!(hit(1, 0)[0].sfx, Sfx::ArmorDull);
    assert!(hit(1, 1).is_empty());
}

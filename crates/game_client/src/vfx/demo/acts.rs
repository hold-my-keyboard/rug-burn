//! The acts: one function per cue, called once per tick with the tick inside the loop.

use super::{Act, ME, Play, Stage};
use bevy::prelude::*;
use core_sim::combat::SHELL_GRAVITY;
use core_sim::prelude::*;

const GATLING: DamageSource = DamageSource::Primary(PrimaryWeapon::NailGatling);
const CANNON: DamageSource = DamageSource::Primary(PrimaryWeapon::Mortar);
const RAIL: DamageSource = DamageSource::Primary(PrimaryWeapon::RailZapper);
const SAW: DamageSource = DamageSource::Primary(PrimaryWeapon::SawLauncher);
const MISSILE: DamageSource = DamageSource::Secondary(SecondaryWeapon::HomingMissiles);

/// Nails into the wall, sixteen of them.
fn gatling(s: &mut Stage, t: u32) {
    if t < 64 && t.is_multiple_of(4) {
        let from = s.at(-9.0, 2.2, 6.0);
        let to = s.at(5.0, 3.0, -7.0) + s.dice.ball() * 1.2;
        let to = to.with_z(s.origin.z - 7.0);
        s.fire(GATLING, from, to);
        s.cue(FxCue::Tracer {
            weapon: GATLING,
            from,
            to,
        });
        let material = s.material();
        s.hit(GATLING, to, Vec3::Z, material);
    }
}

fn cannon(s: &mut Stage, t: u32) {
    let (from, velocity) = (s.at(-12.0, 2.4, 9.0), Vec3::new(98.0, 14.0, -66.0));
    if t == 0 {
        s.fire(CANNON, from, from + velocity);
        s.throw(ProjectileKind::Shell, from, velocity, SHELL_GRAVITY, 0.2);
    }
    if t == 12 {
        let at = s.at(7.0, 0.3, -4.0);
        s.boom(at, 13.0);
    }
}

/// A car goes up between the player and the camera: the picture must not turn white.
fn blast_near(s: &mut Stage, t: u32) {
    if t == 30 {
        let at = s.at(-3.0, 1.2, 12.0);
        s.boom(at, 9.0);
    }
}

fn rail(s: &mut Stage, t: u32) {
    if t == 0 {
        let (from, to) = (s.at(-12.0, 2.4, 8.0), s.at(8.0, 3.0, -7.0));
        s.fire(RAIL, from, to);
        s.cue(FxCue::Tracer {
            weapon: RAIL,
            from,
            to,
        });
        let material = s.material();
        s.hit(RAIL, to, Vec3::Z, material);
    }
}

fn saw(s: &mut Stage, t: u32) {
    if t == 0 {
        let from = s.at(-13.0, 0.9, 6.0);
        s.fire(SAW, from, from + Vec3::X);
        s.throw(
            ProjectileKind::Saw,
            from,
            Vec3::new(75.0, 0.0, -12.0),
            0.0,
            0.35,
        );
    }
    if t == 21 {
        let at = s.at(12.5, 0.9, 2.0);
        s.hit(SAW, at, Vec3::NEG_X, HitMaterial::Vehicle);
    }
}

fn missile(s: &mut Stage, t: u32) {
    if t == 0 {
        let from = s.at(-14.0, 3.0, 7.0);
        s.fire(MISSILE, from, from + Vec3::new(1.0, 0.45, -0.4));
        s.throw(
            ProjectileKind::Missile,
            from,
            Vec3::new(56.0, 24.0, -20.0),
            48.0,
            0.42,
        );
    }
    if t == 26 {
        let at = s.at(9.0, 6.5, -1.5);
        s.boom(at, 8.0);
    }
}

fn mine(s: &mut Stage, t: u32) {
    let at = s.at(0.0, 0.2, 0.0);
    match t {
        0 | 12 | 20 | 26 => s.cue(FxCue::MineBeep { point: at }),
        32 => s.boom(at, 10.0),
        _ => {}
    }
}

fn glob(
    s: &mut Stage,
    t: u32,
    weapon: SecondaryWeapon,
    kind: ProjectileKind,
    surface: GroundSurface,
) {
    if t == 0 {
        let from = s.at(-10.0, 2.0, 5.0);
        let velocity = Vec3::new(34.0, 14.0, -17.0);
        s.fire(DamageSource::Secondary(weapon), from, from + velocity);
        s.throw(kind, from, velocity, SHELL_GRAVITY, 0.6);
    }
    if t == 36 {
        let point = s.at(8.0, 0.1, -4.0);
        s.cue(FxCue::PatchLaid {
            surface,
            point,
            radius: 8.5,
        });
        let ignites = if surface == GroundSurface::Oil {
            0.9
        } else {
            0.0
        };
        s.pour(surface, point.with_y(s.origin.y), 8.5, 1.45, ignites);
    }
}

fn glue(s: &mut Stage, t: u32) {
    glob(
        s,
        t,
        SecondaryWeapon::GlueDispenser,
        ProjectileKind::GlueGlob,
        GroundSurface::Glue,
    );
}

fn oil(s: &mut Stage, t: u32) {
    glob(
        s,
        t,
        SecondaryWeapon::OilDispenser,
        ProjectileKind::OilGlob,
        GroundSurface::Oil,
    );
    if t == 70 {
        let point = s.at(8.0, 0.1, -4.0);
        s.cue(FxCue::PatchIgnited { point, radius: 8.5 });
    }
}

fn emp(s: &mut Stage, t: u32) {
    if t == 0 {
        let point = s.at(0.0, 2.0, 0.0);
        s.cue(FxCue::EmpPulse {
            slot: ME,
            point,
            radius: 32.0,
        });
    }
}

/// One shot of every weapon into this surface, wall and floor.
fn hits(s: &mut Stage, t: u32) {
    let material = s.material();
    let shots = [
        (0, GATLING, -9.0),
        (10, GATLING, -7.0),
        (20, GATLING, -8.0),
        (40, SAW, -1.0),
        (70, CANNON, 7.0),
    ];
    for (tick, weapon, x) in shots {
        if t == tick {
            let wall = s.at(x, 3.5, -7.0);
            s.hit(weapon, wall, Vec3::Z, material);
            let floor = s.at(x, 0.0, 2.0);
            s.hit(weapon, floor, Vec3::Y, material);
        }
    }
}

fn hits_on_cars(s: &mut Stage, t: u32) {
    for (tick, weapon, x) in [
        (0, GATLING, -9.0),
        (15, GATLING, -8.0),
        (40, SAW, 0.0),
        (70, CANNON, 8.0),
    ] {
        if t == tick {
            let at = s.at(x, 2.0, 0.0);
            s.hit(weapon, at, Vec3::new(0.2, 0.4, 0.9), HitMaterial::Vehicle);
        }
    }
}

fn ram(s: &mut Stage, t: u32) {
    for (tick, x, strength) in [(0, -9.0, 700.0), (30, 0.0, 2300.0), (60, 9.0, 5000.0)] {
        if t == tick {
            let point = s.at(x, 1.4, 0.0);
            s.cue(FxCue::Ram {
                a: ME,
                b: Some(SlotId(1)),
                point,
                normal: Vec3::X,
                strength,
            });
        }
    }
}

fn crush(s: &mut Stage, t: u32) {
    if t == 0 {
        let point = s.at(0.0, 1.0, 0.0);
        s.cue(FxCue::Crushed {
            victim: ME,
            by: None,
            point,
        });
    }
}

fn wreck(s: &mut Stage, t: u32) {
    if t == 0 {
        let point = s.at(0.0, 1.5, 0.0);
        s.cue(FxCue::Wrecked {
            slot: ME,
            by: None,
            source: DamageSource::Ram,
            point,
        });
    }
}

fn landing(s: &mut Stage, t: u32) {
    for (tick, x, speed) in [(0, -9.0, 12.0), (30, 0.0, 20.0), (60, 9.0, 36.0)] {
        if t == tick {
            let point = s.at(x, 0.0, 0.0);
            s.cue(FxCue::Landed {
                slot: ME,
                point,
                speed,
            });
        }
    }
}

fn spawning(s: &mut Stage, t: u32) {
    let point = s.at(0.0, 0.0, 0.0);
    if t == 0 {
        s.cue(FxCue::Spawned { slot: ME, point });
    }
    if t == 70 {
        s.cue(FxCue::Boosted { slot: ME, point });
    }
}

fn pickups(s: &mut Stage, t: u32) {
    let kinds = [
        PickupKind::Repair,
        PickupKind::Ammo,
        PickupKind::Boost,
        PickupKind::Overcharge,
        PickupKind::Shield,
    ];
    if t < 100 && t.is_multiple_of(20) {
        let i = (t / 20) as usize;
        let point = s.at(i as f32 * 5.5 - 11.0, 2.0, 0.0);
        s.cue(FxCue::PickedUp {
            slot: ME,
            kind: kinds[i],
            point,
        });
    }
    if t == 100 {
        let point = s.at(0.0, 1.0, 6.0);
        s.cue(FxCue::PickupReady {
            kind: PickupKind::Boost,
            point,
        });
    }
}

fn props(s: &mut Stage, t: u32) {
    let kinds = [
        PropKind::LetterBlock,
        PropKind::Brick,
        PropKind::Marble,
        PropKind::Book,
        PropKind::SodaCan,
    ];
    if t < 100 && t.is_multiple_of(20) {
        let i = (t / 20) as usize;
        let point = s.at(i as f32 * 6.0 - 12.0, 1.5, 0.0);
        s.cue(FxCue::PropBroken {
            kind: kinds[i],
            point,
            direction: Vec3::new(0.3, 0.2, -1.0),
        });
    }
}

fn parts(s: &mut Stage, t: u32) {
    if t == 0 {
        let point = s.at(-6.0, 2.0, 0.0);
        s.cue(FxCue::PartLost {
            slot: ME,
            part: PartId::Hood,
            point,
            velocity: Vec3::new(20.0, 30.0, 5.0),
        });
    }
    if t == 40 {
        let point = s.at(6.0, 0.4, 0.0);
        s.cue(FxCue::TirePopped {
            slot: ME,
            wheel: 0,
            point,
        });
    }
}

pub const ACTS: &[Act] = {
    use GroundSurface as G;
    const fn act(name: &'static str, ground: GroundSurface, play: fn(&mut Stage, u32)) -> Act {
        Act {
            name,
            ground,
            play: Play::Cues(play),
        }
    }
    &[
        act("gatling", G::Hardwood, gatling),
        act("cannon", G::Hardwood, cannon),
        act("blast-near", G::Hardwood, blast_near),
        act("blast-dark", G::Hardwood, blast_near),
        act("rail", G::Hardwood, rail),
        act("saw", G::Hardwood, saw),
        act("missile", G::Hardwood, missile),
        act("mine", G::Hardwood, mine),
        act("emp", G::Hardwood, emp),
        act("glue", G::Hardwood, glue),
        act("oil", G::Hardwood, oil),
        act("ram", G::Hardwood, ram),
        act("crush", G::Hardwood, crush),
        act("wreck", G::Hardwood, wreck),
        act("landing", G::Hardwood, landing),
        act("landing-rug", G::Carpet, landing),
        act("hits-wood", G::Hardwood, hits),
        act("hits-rug", G::Carpet, hits),
        act("hits-bed", G::Fabric, hits),
        act("hits-track", G::PlasticTrack, hits),
        act("hits-paper", G::Paper, hits),
        act("hits-metal", G::Metal, hits),
        act("hits-glass", G::Glass, hits),
        act("hits-car", G::Hardwood, hits_on_cars),
        act("cannon-rug", G::Carpet, cannon),
        act("spawn", G::Hardwood, spawning),
        act("pickups", G::Hardwood, pickups),
        act("props", G::Hardwood, props),
        act("parts", G::Hardwood, parts),
    ]
};

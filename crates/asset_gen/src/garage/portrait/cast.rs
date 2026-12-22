//! What stands in front of the painter: every part, dressed and turned to its best side.

use super::{Angle, Subject};
use crate::garage::core;
use crate::model::load_glb;
use crate::tactical;
use crate::wheels::{Anchor, GearPart, RunningGear, rim_style, running_gear};
use bevy::prelude::*;
use core_sim::loadout::{Drivetrain, Loadout, PowerCore, PrimaryWeapon, SecondaryWeapon};
use core_sim::shells::Shell;
use core_sim::vehicle::Wheels;

/// A shell in its factory paint, on the wheels it comes with.
pub fn shell(shell: Shell) -> (Subject, Angle) {
    let stock = Loadout::stock(shell);
    let mut subject = Subject::default();
    add_file(&mut subject, &format!("vehicles/{}.glb", shell.slug()));
    let gear = running_gear(shell, stock.drivetrain, rim_style(shell, &stock.paint));
    add_gear(&mut subject, &gear, |_| true);
    let angle = Angle {
        yaw: 0.72,
        pitch: 0.24,
    };
    (subject.painted(stock.paint.base, stock.paint.accent), angle)
}

/// A whole car as somebody built it, armed and in its own paint.
pub fn car(build: &Loadout) -> (Subject, Angle) {
    let spec = build.shell.spec();
    let mut subject = Subject::default();
    add_file(&mut subject, &format!("vehicles/{}.glb", spec.slug));
    let rims = rim_style(build.shell, &build.paint);
    let gear = running_gear(build.shell, build.drivetrain, rims);
    add_gear(&mut subject, &gear, |_| true);
    let mount = |at| Transform::from_translation(at).with_scale(Vec3::splat(spec.mount_scale));
    for (file, at) in [
        (build.primary.slug(), spec.primary_mount),
        (
            tactical::slug(build.secondary, build.shell),
            build.secondary.mount(build.shell),
        ),
    ] {
        add_file_at(&mut subject, &format!("weapons/{file}.glb"), mount(at));
    }
    let angle = Angle {
        yaw: 0.86,
        pitch: 0.22,
    };
    (subject.painted(build.paint.base, build.paint.accent), angle)
}

/// One wheel, track or pad, on a shell it looks good on.
pub fn drivetrain(drivetrain: Drivetrain) -> (Subject, Angle) {
    let shell = match drivetrain {
        Drivetrain::Slick | Drivetrain::Treads => Shell::Brickhouse,
        Drivetrain::Knobby => Shell::Ridgeback,
        Drivetrain::HoverPads => Shell::Skiff,
    };
    let paint = Loadout::stock(shell).paint;
    let gear = running_gear(shell, drivetrain, rim_style(shell, &paint));
    let right = shell.spec().wheels.iter().position(|w| w.pos.x > 0.0);
    let mut subject = Subject::default();
    add_gear(&mut subject, &gear, |part| match part.anchor {
        Anchor::Wheel(index) => Some(index) == right,
        Anchor::Track(side) => side.sign() > 0.0,
    });
    let angle = Angle {
        yaw: 0.95,
        pitch: 0.2,
    };
    (subject.painted(paint.base, paint.accent), angle)
}

pub fn primary(weapon: PrimaryWeapon) -> (Subject, Angle) {
    let mut subject = Subject::default();
    add_file(&mut subject, &format!("weapons/{}.glb", weapon.slug()));
    let angle = Angle {
        yaw: 0.95,
        pitch: 0.3,
    };
    (subject, angle)
}

pub fn secondary(weapon: SecondaryWeapon) -> (Subject, Angle) {
    let mut subject = Subject::default();
    add_file(&mut subject, &format!("weapons/{}.glb", weapon.slug()));
    // Things that hang on the tail show their back.
    let behind = matches!(
        weapon,
        SecondaryWeapon::CapMines | SecondaryWeapon::GlueDispenser | SecondaryWeapon::OilDispenser
    );
    let angle = Angle {
        yaw: if behind { 2.4 } else { 0.7 },
        pitch: 0.35,
    };
    (subject, angle)
}

pub fn power_core(kind: PowerCore) -> (Subject, Angle) {
    let mut subject = Subject::default();
    subject.add_piece(&core(kind));
    let angle = Angle {
        yaw: std::f32::consts::PI + 0.4,
        pitch: 0.4,
    };
    (subject, angle)
}

fn add_file(subject: &mut Subject, file: &str) {
    add_file_at(subject, file, Transform::IDENTITY);
}

fn add_file_at(subject: &mut Subject, file: &str, place: Transform) {
    let path = crate::assets_dir().join("models").join(file);
    match load_glb(&path) {
        Ok(model) => subject.add_model(&model, place, |_| true),
        // A model that is not built yet: the card shows what there is.
        Err(err) => debug!("no picture of {file}: {err}"),
    }
}

fn add_gear(subject: &mut Subject, gear: &RunningGear, wanted: impl Fn(&GearPart) -> bool) {
    let still = Wheels::default();
    for part in gear.parts.iter().filter(|p| p.shows(false) && wanted(p)) {
        let Some(shape) = part.shapes.first() else {
            continue;
        };
        if let Some(mesh) = shape.lods.get(1).or(shape.lods.first()) {
            let at = gear.anchor_pose(part.anchor, &still, 0) * part.pose(0.0, 0.0);
            subject.add(mesh, at, part.surface);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_has_something_to_draw() {
        // Shells whose model is not built yet still have their wheels.
        for s in Shell::ALL {
            assert!(!shell(s).0.is_empty(), "{s:?}");
        }
        for d in Drivetrain::ALL {
            assert!(!drivetrain(d).0.is_empty(), "{d:?}");
        }
        for w in PrimaryWeapon::ALL {
            assert!(!primary(w).0.is_empty(), "{w:?}");
        }
        for w in SecondaryWeapon::ALL {
            assert!(!secondary(w).0.is_empty(), "{w:?}");
        }
        for c in PowerCore::ALL {
            assert!(!power_core(c).0.is_empty(), "{c:?}");
        }
        for s in Shell::ALL {
            assert!(!car(&Loadout::stock(s)).0.is_empty(), "{s:?}");
        }
    }
}

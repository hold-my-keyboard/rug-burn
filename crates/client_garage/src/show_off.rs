//! What is new shows what it can do: the gun looks about and spins up, the rack opens its lids, the
//! motor turns its fans, a loader lifts its fork. Nothing is fired on the workbench.

use super::Cue;
use super::parts::Slot;
use bevy::prelude::*;
use client_cars::vehicles::VehicleModel;
use core_sim::prelude::*;
use std::f32::consts::{PI, TAU};

/// Seconds each part shows off for.
const GUN: f32 = 2.8;
const GADGET: f32 = 1.8;
const MOTOR: f32 = 2.4;
const TOOL: f32 = 2.8;
/// How far the gun looks to the side and up, in radians.
const LOOK: Vec2 = Vec2::new(0.8, 0.16);
/// How far a fork or a claw goes, of its whole way.
const LIFT: f32 = 0.7;
/// A part that is done.
const DONE: f32 = 100.0;

/// Seconds since every part began. Negative while it still waits for its turn. Sits on the display
/// car, next to the states of a vehicle that its models follow.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(
    VehicleState,
    PrimaryState,
    Turret,
    SecondaryState = SecondaryState::loaded(SecondaryWeapon::default())
)]
pub struct ShowOff {
    gun: f32,
    gadget: f32,
    motor: f32,
    tool: f32,
}

impl Default for ShowOff {
    fn default() -> Self {
        Self {
            gun: DONE,
            gadget: DONE,
            motor: DONE,
            tool: DONE,
        }
    }
}

/// Up to 1 and back, without a jerk at either end. Exactly 0 before and after.
fn hill(seconds: f32, length: f32) -> f32 {
    let t = seconds / length;
    if (0.0..1.0).contains(&t) {
        (t * PI).sin().powi(2)
    } else {
        0.0
    }
}

impl ShowOff {
    /// Whatever has just landed takes its turn. A whole car shows one thing after the other.
    fn start(&mut self, slot: Slot) {
        match slot {
            Slot::Shell => {
                *self = Self {
                    motor: 0.0,
                    tool: -0.3,
                    gun: -0.5,
                    gadget: -1.5,
                };
            }
            Slot::Primary => self.gun = -0.12,
            Slot::Secondary => self.gadget = -0.12,
            Slot::Core => self.motor = 0.0,
            Slot::Drivetrain => {}
        }
    }

    fn step(&mut self, dt: f32) {
        for clock in [
            &mut self.gun,
            &mut self.gadget,
            &mut self.motor,
            &mut self.tool,
        ] {
            *clock = (*clock + dt).min(DONE);
        }
    }

    fn turret(&self) -> Turret {
        let t = self.gun / GUN;
        if !(0.0..1.0).contains(&t) {
            return Turret::default();
        }
        Turret {
            // To one side, to the other, and back to the middle.
            yaw: LOOK.x * (t * TAU).sin() * (t * PI).sin(),
            pitch: LOOK.y * hill(self.gun, GUN),
        }
    }

    /// Spin-up of a gatling, charge of a rail gun.
    fn charge(&self) -> f32 {
        hill(self.gun - 0.4, GUN - 0.6)
    }

    fn is_gadget_open(&self) -> bool {
        (0.0..GADGET * 0.6).contains(&self.gadget)
    }

    fn rpm(&self) -> f32 {
        hill(self.motor, MOTOR)
    }

    fn lift(&self) -> f32 {
        LIFT * hill(self.tool, TOOL)
    }
}

fn show_off(
    time: Res<Time<Real>>,
    mut cues: MessageReader<Cue>,
    mut cars: Query<(
        &VehicleModel,
        &mut ShowOff,
        &mut Turret,
        &mut PrimaryState,
        &mut SecondaryState,
        &mut VehicleState,
    )>,
) {
    let landed: Vec<Slot> = cues
        .read()
        .filter_map(|cue| match cue {
            Cue::PartLanded(slot) => Some(*slot),
            _ => None,
        })
        .collect();
    for (model, mut show, mut turret, mut primary, mut secondary, mut state) in &mut cars {
        // A rack on the bench is always full.
        let full = SecondaryState::loaded(model.0.secondary);
        if secondary.max_ammo != full.max_ammo {
            *secondary = full;
        }
        let mut now = *show;
        for slot in &landed {
            now.start(*slot);
        }
        now.step(time.delta_secs().min(0.05));
        if !show.set_if_neq(now) {
            continue;
        }
        turret.set_if_neq(now.turret());
        primary.charge = now.charge();
        secondary.active = f32::from(now.is_gadget_open());
        state.rpm = now.rpm();
        state.lift = now.lift();
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        show_off
            .after(super::drop::move_parts)
            .before(client_cars::vehicles::VehicleVisuals)
            .run_if(super::open),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_moves_once_and_comes_back_to_rest() {
        let mut show = ShowOff::default();
        assert_eq!(show.turret(), Turret::default());
        assert!(!show.is_gadget_open());
        show.start(Slot::Shell);
        let (mut left, mut right, mut charge, mut lift, mut rpm) = (0f32, 0f32, 0f32, 0f32, 0f32);
        let mut opened = 0.0;
        let mut before = show;
        for _ in 0..400 {
            show.step(1.0 / 60.0);
            let yaw = show.turret().yaw;
            assert!((yaw - before.turret().yaw).abs() < 0.05, "no jerks");
            left = left.max(yaw);
            right = right.min(yaw);
            charge = charge.max(show.charge());
            lift = lift.max(show.lift());
            rpm = rpm.max(show.rpm());
            opened += f32::from(show.is_gadget_open()) / 60.0;
            before = show;
        }
        assert!(left > 0.3 && right < -0.3, "{left} {right}");
        assert!(charge > 0.95 && lift > 0.6 && rpm > 0.95);
        assert!((0.8..1.4).contains(&opened), "{opened}");
        assert!(show.turret().yaw.abs() < 1e-3 && show.charge() < 1e-3);
        assert!(show.lift() < 1e-3 && show.rpm() < 1e-3 && !show.is_gadget_open());
    }

    #[test]
    fn a_new_gun_leaves_the_rest_alone() {
        let mut show = ShowOff::default();
        show.start(Slot::Primary);
        show.step(1.0);
        assert!(show.turret().yaw.abs() > 0.05);
        assert_eq!(show.rpm(), 0.0);
        assert_eq!(show.lift(), 0.0);
        show.start(Slot::Drivetrain);
        assert_eq!(show.rpm(), 0.0);
    }
}

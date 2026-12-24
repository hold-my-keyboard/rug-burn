//! Keyboard, mouse and gamepad: from what the player's hands do to [`DriveInput`].
//!
//! * [`Bindings`] says which key does what. Everything in here becomes an [`Action`]; read those
//!   from the [`Controls`] entity, never the raw keys, so that rebinding works everywhere.
//! * [`Grip`] knows whether the car or a menu has the input, and hides the pointer to match.
//! * [`LookInput`] is how far the view turns; the camera uses it, and the gun follows the camera.
//! * [`ActivePad`] is the gamepad in use, for rumble and for the glyphs of hints.

mod bindings;
mod curves;
mod grip;
mod look;
mod pads;
mod rumble;

use crate::camera::Sights;
use crate::prefs::{ControlPrefs, DrivePrefs};
use avian3d::prelude::{LinearVelocity, Position, Rotation};
use bevy::input::InputSystems;
use bevy::prelude::*;
use core_sim::prelude::*;
use leafwing_input_manager::plugin::InputManagerSystem;
use leafwing_input_manager::prelude::*;

pub use bindings::{BindGroup, Bindings, Control, Device, Listening, Rebound};
pub use grip::Grip;
pub use look::LookInput;
pub use pads::ActivePad;

/// What the player can do. Sticks arrive raw; dead zones and curves are applied where they are
/// used.
#[derive(Actionlike, Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect)]
pub enum Action {
    /// Steering keys: -1 left, 1 right.
    #[actionlike(Axis)]
    Steer,
    /// Left stick. Only its x steers: the triggers are the pedals.
    #[actionlike(DualAxis)]
    DriveStick,
    /// Pedals: 1 forward, -1 brake and reverse.
    #[actionlike(Axis)]
    Throttle,
    /// Sideways, for loaders and hover craft: -1 left, 1 right.
    #[actionlike(Axis)]
    Strafe,
    /// Mouse, in counts.
    #[actionlike(DualAxis)]
    Look,
    /// Right stick.
    #[actionlike(DualAxis)]
    LookStick,
    FirePrimary,
    FireSecondary,
    Boost,
    Handbrake,
    Special,
    Flip,
    LookBack,
    Headlights,
    Scoreboard,
    Telemetry,
    FreeCamera,
    Pause,
}

/// The person at this computer. Lives as long as the app, with the [`InputMap`] and the
/// [`ActionState`] of every [`Action`].
#[derive(Component)]
pub struct Controls;

fn apply_bindings(bindings: Res<Bindings>, mut maps: Query<&mut InputMap<Action>, With<Controls>>) {
    if bindings.is_changed() {
        for mut map in &mut maps {
            let pad = map.gamepad();
            *map = bindings.input_map();
            if let Some(pad) = pad {
                map.set_gamepad(pad);
            }
        }
    }
}

/// What the hands ask of the car, without the aim.
fn pedals(
    actions: &ActionState<Action>,
    grip: &Grip,
    dead_zone: f32,
    drive: DriveKind,
) -> DriveInput {
    let stick = actions.axis_pair(&Action::DriveStick);
    let steer = actions.clamped_value(&Action::Steer) + curves::steering(stick.x, dead_zone);
    let mut input = DriveInput {
        throttle: actions.clamped_value(&Action::Throttle),
        steer: steer.clamp(-1.0, 1.0),
        strafe: actions.clamped_value(&Action::Strafe),
        handbrake: grip.pressed(actions, Action::Handbrake),
        boost: grip.pressed(actions, Action::Boost),
        fire_primary: grip.pressed(actions, Action::FirePrimary),
        fire_secondary: grip.pressed(actions, Action::FireSecondary),
        action: grip.pressed(actions, Action::Special),
        flip: grip.pressed(actions, Action::Flip),
        ..default()
    };
    // Shells that can go sideways do so while the handbrake is held: a thumb cannot reach the d-pad
    // and the stick at once.
    let sideways = matches!(drive, DriveKind::Mecanum | DriveKind::Hover);
    if sideways && input.handbrake && input.steer != 0.0 {
        input.strafe = (input.strafe + input.steer).clamp(-1.0, 1.0);
        input.steer = 0.0;
        input.handbrake = false;
    }
    input
}

type Driven<'a> = (
    Entity,
    &'a Vehicle,
    &'a Position,
    &'a Rotation,
    &'a LinearVelocity,
    &'a mut DriveInput,
);

/// The help along the tracks, and the car it belongs to.
#[derive(Default)]
struct Helped {
    car: Option<Entity>,
    lanes: LaneHelp,
}

/// Writes the player's wishes into the car every tick.
fn drive(
    controls: Query<&ActionState<Action>, With<Controls>>,
    grip: Res<Grip>,
    (prefs, help): (Res<ControlPrefs>, Res<DrivePrefs>),
    (state, arena): (Res<MatchState>, Res<ArenaInfo>),
    sights: Sights,
    mut vehicles: Query<Driven, With<LocalVehicle>>,
    piloted: Query<&Combatant, With<bot_ai::Autopilot>>,
    mut helped: Local<Helped>,
) {
    let Ok(actions) = controls.single() else {
        return;
    };
    for (entity, vehicle, position, rotation, velocity, mut input) in &mut vehicles {
        if piloted.iter().any(|c| c.slot == vehicle.slot) {
            continue;
        }
        let spec = vehicle.spec();
        let driving = state.phase == MatchPhase::Live && grip.is_held() && sights.on_own_car();
        let mut next = if driving {
            pedals(actions, &grip, prefs.dead_zone, spec.drive)
        } else {
            DriveInput::default()
        };
        if !driving || helped.car != Some(entity) {
            *helped = Helped {
                car: Some(entity),
                ..default()
            };
        }
        if driving {
            // Whoever pulls the handbrake or drives sideways has plans of their own.
            let free = next.handbrake || next.strafe != 0.0;
            let going = Going {
                at: position.0,
                forward: rotation.0 * Vec3::NEG_Z,
                velocity: velocity.0,
            };
            let strength = if free { 0.0 } else { help.lane_help };
            next.steer = helped
                .lanes
                .steer(&arena.lanes, &going, next.steer, strength, TICK);
        }
        match sights.gun_direction(entity, vehicle.shell, position.0, rotation.0) {
            Some(direction) => next.look_along(direction),
            None => (next.aim_yaw, next.aim_pitch) = (input.aim_yaw, input.aim_pitch),
        }
        input.set_if_neq(next);
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(InputManagerPlugin::<Action>::default())
        .init_resource::<Bindings>()
        .init_resource::<Listening>()
        .init_resource::<Grip>()
        .init_resource::<LookInput>()
        .init_resource::<ActivePad>()
        .register_type::<Bindings>()
        .register_type::<Grip>()
        .register_type::<LookInput>()
        .register_type::<ActivePad>()
        .add_message::<Rebound>()
        .add_systems(
            Startup,
            |mut commands: Commands, bindings: Res<Bindings>| {
                commands.spawn((Name::new("Controls"), Controls, bindings.input_map()));
            },
        )
        .add_systems(
            PreUpdate,
            (
                (
                    grip::let_go,
                    bindings::listen,
                    apply_bindings,
                    pads::find_active,
                )
                    .chain()
                    .after(InputSystems)
                    .before(InputManagerSystem::Unify),
                (grip::update, look::gather, grip::hold_pointer)
                    .chain()
                    .in_set(GatherInput)
                    .after(InputManagerSystem::Update),
            ),
        )
        // Before the network layer packs the input of this tick, or it would be sent one tick late.
        .add_systems(
            FixedPreUpdate,
            drive
                .in_set(net_sync::LocalInputSystems::WriteClientInputs)
                .run_if(not(net_sync::replaying)),
        )
        .add_systems(PostUpdate, (rumble::rumble, rumble::hush));
}

/// In `PreUpdate`: afterwards [`Grip`] and [`LookInput`] are those of this frame.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GatherInput;

#[cfg(test)]
mod tests {
    use super::*;

    fn hands(set: impl FnOnce(&mut ActionState<Action>)) -> ActionState<Action> {
        let mut actions = ActionState::default();
        set(&mut actions);
        actions
    }

    #[test]
    fn keys_and_stick_steer_together() {
        let grip = Grip::default();
        let actions = hands(|a| {
            a.set_value(&Action::Steer, 1.0);
            a.set_axis_pair(&Action::DriveStick, Vec2::new(0.9, 1.0));
            a.set_value(&Action::Throttle, 2.0);
        });
        let input = pedals(&actions, &grip, 0.12, DriveKind::Wheeled);
        assert_eq!(input.steer, 1.0);
        assert_eq!(input.throttle, 1.0, "two keys are not faster than one");
        // Pushing the stick up is not a pedal.
        let actions = hands(|a| a.set_axis_pair(&Action::DriveStick, Vec2::Y));
        let input = pedals(&actions, &grip, 0.12, DriveKind::Wheeled);
        assert_eq!((input.throttle, input.steer), (0.0, 0.0));
    }

    #[test]
    fn the_handbrake_slides_sideways_only_where_the_wheels_can() {
        let mut grip = Grip::default();
        grip.hold_for_test();
        let actions = hands(|a| {
            a.press(&Action::Handbrake);
            a.set_axis_pair(&Action::DriveStick, Vec2::X);
        });
        let loader = pedals(&actions, &grip, 0.12, DriveKind::Mecanum);
        assert_eq!((loader.strafe, loader.steer), (1.0, 0.0));
        assert!(!loader.handbrake);
        let car = pedals(&actions, &grip, 0.12, DriveKind::Wheeled);
        assert_eq!((car.strafe, car.steer), (0.0, 1.0));
        assert!(car.handbrake);
    }
}

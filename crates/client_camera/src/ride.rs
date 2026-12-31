//! Test drives with the whole chain, without a window: keys and mouse in, simulation, physics with
//! interpolation, camera out, at frame rates that are not a multiple of the 60 Hz of the simulation.

use super::math::wrap;
use super::*;
use avian3d::prelude::*;
use bevy::input::gamepad::*;
use bevy::input::keyboard::KeyboardFocusLost;
use bevy::input::mouse::MouseMotion;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowFocused};
use client_base::flow::Playing;
use client_base::input::{self, Action, Controls};
use client_base::prefs::{ControlPrefs, DrivePrefs};
use client_base::state::{AppState, LoadPhase, PauseState};
use core_sim::arena::SpawnPoint;
use core_sim::combat::aim::barrel;
use core_sim::layers::world_layers;
use core_sim::prelude::*;
use leafwing_input_manager::prelude::*;
use render_rt::prelude::RenderSettings;
use std::time::Duration;

/// Length of the floor. Much larger and the physics gets contacts wrong now and then.
const FLOOR: f32 = 3200.0;

/// A player alone at the end of a long floor.
struct Ride {
    app: App,
    rng: u32,
}

/// One frame, as it would be on the screen.
#[derive(Clone, Copy, Debug)]
struct Frame {
    dt: f32,
    car: Vec3,
    eye: Vec3,
    /// The car as the lens sees it.
    seen: Vec3,
    yaw: f32,
}

impl Ride {
    fn new(shell: Shell) -> Self {
        Self::with(Loadout::stock(shell))
    }

    fn with(loadout: Loadout) -> Self {
        assert!(loadout.is_legal(), "the match would replace {loadout:?}");
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            bevy::asset::AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            bevy::state::app::StatesPlugin,
            bevy::input::InputPlugin,
            bevy::window::WindowPlugin {
                primary_window: None,
                exit_condition: bevy::window::ExitCondition::DontExit,
                ..default()
            },
            PhysicsPlugins::default().set(PhysicsInterpolationPlugin::interpolate_all()),
            CoreSimPlugin,
        ));
        let args = <Args as argh::FromArgs>::from_args(&["game"], &["--offscreen"]).unwrap();
        app.insert_resource(args)
            .init_resource::<ControlPrefs>()
            .init_resource::<DrivePrefs>()
            .init_resource::<RenderSettings>()
            .init_resource::<Playing>()
            .init_state::<AppState>()
            .add_sub_state::<MatchView>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<LoadPhase>()
            .add_plugins((input::plugin, super::plugin));
        app.insert_resource(ArenaInfo {
            bounds_min: Vec3::splat(-FLOOR),
            bounds_max: Vec3::splat(FLOOR),
            spawns: vec![SpawnPoint {
                position: Vec3::new(0.0, 0.3, FLOOR * 0.45),
                yaw: 0.0,
                team: None,
                grid: None,
            }],
            ..default()
        });
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(FLOOR, 10.0, FLOOR),
            Transform::from_xyz(0.0, -5.0, 0.0),
            world_layers(),
        ));
        app.finish();
        app.cleanup();
        let mut ride = Self { app, rng: 7 };
        ride.app
            .world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Match);
        ride.app.world_mut().write_message(StartMatch {
            config: MatchConfig {
                combatants: 1,
                ..default()
            },
            seats: vec![Seat {
                name: "Test".into(),
                loadout,
                bot: None,
                local: true,
            }],
        });
        // The car arrives a few frames after the start. Nobody waits for the whole countdown.
        for i in 0..60 {
            if i == 10 {
                ride.app.world_mut().resource_mut::<MatchState>().clock = 0.2;
            }
            ride.step(1.0 / 60.0);
        }
        assert_eq!(
            ride.app.world().resource::<MatchState>().phase,
            MatchPhase::Live
        );
        assert_eq!(*ride.app.world().resource::<View>(), View::Drive);
        ride
    }

    fn wall(&mut self, center: Vec3, size: Vec3) {
        self.app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(size.x, size.y, size.z),
            Transform::from_translation(center),
            world_layers(),
        ));
    }

    fn hold(&mut self, keys: &[KeyCode]) {
        let mut input = self.app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.release_all();
        for key in keys {
            input.press(*key);
        }
    }

    /// Plugs in something that says it is a gamepad.
    fn plug_in(&mut self, name: &str, vendor: u16) -> Entity {
        let world = self.app.world_mut();
        let pad = world.spawn_empty().id();
        let connected = GamepadConnection::Connected {
            name: name.into(),
            vendor_id: Some(vendor),
            product_id: None,
        };
        world.write_message(GamepadConnectionEvent::new(pad, connected));
        self.run(60.0, 0.1);
        assert!(self.app.world().get::<Gamepad>(pad).is_some());
        pad
    }

    fn lean(&mut self, pad: Entity, axis: GamepadAxis, value: f32) {
        let change = RawGamepadAxisChangedEvent::new(pad, axis, value);
        self.app
            .world_mut()
            .write_message(RawGamepadEvent::Axis(change));
    }

    fn squeeze(&mut self, pad: Entity, button: GamepadButton, value: f32) {
        let change = RawGamepadButtonChangedEvent::new(pad, button, value);
        self.app
            .world_mut()
            .write_message(RawGamepadEvent::Button(change));
    }

    fn mouse(&mut self, delta: Vec2) {
        self.app.world_mut().write_message(MouseMotion { delta });
    }

    fn step(&mut self, dt: f32) {
        let dt = Duration::from_secs_f32(dt);
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(dt));
        self.app.update();
    }

    fn frame(&mut self, dt: f32) -> Frame {
        self.step(dt);
        let world = self.app.world_mut();
        let car = *world
            .query_filtered::<&Transform, With<LocalVehicle>>()
            .single(world)
            .unwrap();
        let lens = *world
            .query_filtered::<&Transform, With<GameCamera>>()
            .single(world)
            .unwrap();
        Frame {
            dt,
            car: car.translation,
            eye: lens.translation,
            seen: lens.rotation.inverse() * (car.translation - lens.translation),
            yaw: world.resource::<CameraRig>().yaw,
        }
    }

    /// Runs for some seconds with frames that take up to a third longer or shorter than they
    /// should, as they do in real life.
    fn run(&mut self, fps: f32, seconds: f32) -> Vec<Frame> {
        let mut frames = Vec::new();
        let mut left = seconds;
        while left > 0.0 {
            self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let luck = (self.rng >> 16) as f32 / 65_535.0;
            let dt = (0.67 + 0.66 * luck) / fps;
            left -= dt;
            frames.push(self.frame(dt));
        }
        frames
    }

    fn own<C: Component + Copy>(&mut self) -> C {
        let world = self.app.world_mut();
        *world
            .query_filtered::<&C, With<LocalVehicle>>()
            .single(world)
            .unwrap()
    }
}

/// The most the car moves in the picture from one frame to the next, beyond what it moves on
/// average.
fn jitter(frames: &[Frame]) -> f32 {
    frames
        .windows(3)
        .map(|w| {
            let before = (w[1].seen - w[0].seen) / w[1].dt;
            let after = (w[2].seen - w[1].seen) / w[2].dt;
            (after - before).length() * w[2].dt
        })
        .fold(0.0, f32::max)
}

#[test]
fn the_car_stands_still_in_the_picture_at_every_frame_rate() {
    let mut ride = Ride::new(Shell::Brickhouse);
    ride.hold(&[KeyCode::KeyW]);
    ride.run(60.0, 6.0);
    assert!(ride.own::<LinearVelocity>().length() > 28.0);
    for fps in [30.0, 47.0, 60.0, 75.0, 144.0, 240.0] {
        let frames = ride.run(fps, 1.5);
        let jitter = jitter(&frames);
        println!("{fps:5} fps: the car jitters by {jitter:.4} units");
        // One pixel on a 1080p screen is a hundredth of a unit at this distance.
        assert!(jitter < 0.01, "{fps} fps: {jitter}");
        // The picture moves on with the car in every single frame.
        for pair in frames.windows(2) {
            let (car, eye) = (
                (pair[1].car - pair[0].car).length(),
                (pair[1].eye - pair[0].eye).length(),
            );
            assert!((car - eye).abs() < 0.03, "{fps} fps: {car} {eye}");
        }
    }
}

#[test]
fn a_slalom_looks_the_same_at_every_frame_rate() {
    let slalom = |fps: f32| {
        let mut ride = Ride::new(Shell::Nightshift);
        let mut end = Vec::new();
        for (key, seconds) in [
            (KeyCode::KeyW, 2.5),
            (KeyCode::KeyA, 0.6),
            (KeyCode::KeyD, 0.9),
            (KeyCode::KeyA, 0.4),
        ] {
            ride.hold(&[KeyCode::KeyW, key]);
            let frames = ride.run(fps, seconds);
            let steps = frames.windows(2);
            let fastest = steps
                .map(|w| wrap(w[1].yaw - w[0].yaw).abs() / w[1].dt)
                .fold(0.0, f32::max);
            assert!(fastest < 4.0, "the view whips around at {fastest} rad/s");
            end.push(*frames.last().unwrap());
        }
        end
    };
    let (slow, fast) = (slalom(30.0), slalom(144.0));
    for (a, b) in slow.iter().zip(&fast) {
        // Uneven frames end at slightly different times, so the cars are not at the same place.
        assert!(a.seen.distance(b.seen) < 1.2, "{a:?} {b:?}");
        assert!(wrap(a.yaw - b.yaw).abs() < 0.15, "{a:?} {b:?}");
    }
}

#[test]
fn the_gun_hits_what_the_crosshair_shows() {
    for shell in [Shell::Brickhouse, Shell::Bulwark, Shell::BigGulch] {
        let mut ride = Ride::new(shell);
        let front = ride.own::<Transform>().translation;
        ride.wall(
            front + Vec3::new(0.0, 40.0, -70.0),
            Vec3::new(400.0, 80.0, 4.0),
        );
        ride.mouse(Vec2::new(90.0, -25.0));
        ride.run(75.0, 1.2);
        let aim = *ride.app.world().resource::<Aim>();
        let name = shell.spec().name;
        assert!(aim.active && aim.settled, "{name}: {aim:?}");
        assert_eq!(aim.blocked, None);
        assert!(aim.point.x > front.x + 5.0, "{name}: looks to the right");
        let miss = aim.point.distance(aim.gun_point);
        println!("{name}: the gun points {miss:.2} beside the crosshair");
        assert!(miss < 0.8, "{name}: {aim:?}");
    }
}

#[test]
fn a_low_wall_stops_a_straight_shot_but_not_a_shell() {
    /// Height of the way from `a` to `b` where it passes this z.
    fn height(a: Vec3, b: Vec3, z: f32) -> f32 {
        a.y + (b.y - a.y) * (z - a.z) / (b.z - a.z)
    }
    for weapon in [PrimaryWeapon::NailGatling, PrimaryWeapon::Mortar] {
        let shell = Shell::Brickhouse;
        let mut ride = Ride::with(Loadout {
            primary: weapon,
            ..Loadout::stock(shell)
        });
        let car = ride.own::<Transform>();
        let far = car.translation + Vec3::new(0.0, 40.0, -90.0);
        ride.wall(far, Vec3::new(400.0, 80.0, 4.0));
        // Off the floor and onto the wall at the far end.
        ride.mouse(Vec2::new(0.0, -30.0));
        let eye = ride.run(60.0, 1.0).last().unwrap().eye;
        let aim = *ride.app.world().resource::<Aim>();
        assert_eq!(aim.blocked, None, "{weapon:?}: nothing in the way yet");
        assert!(aim.distance > 60.0, "{weapon:?}: {aim:?}");

        // A wall that the camera looks over and a straight shot just does not clear.
        let gun = barrel(shell, &ride.own(), car.translation, car.rotation).pivot;
        let z = car.translation.z - 9.0;
        let (fire, sight) = (height(gun, aim.point, z), height(eye, aim.point, z));
        let top = fire + 0.5;
        assert!(sight > top + 0.5, "{weapon:?}: {sight} over {top}");
        let middle = Vec3::new(car.translation.x, top / 2.0, z);
        ride.wall(middle, Vec3::new(40.0, top, 1.0));
        ride.run(60.0, 0.3);
        let aim = *ride.app.world().resource::<Aim>();
        assert!(aim.distance > 60.0, "{weapon:?} still sees far: {aim:?}");
        if weapon == PrimaryWeapon::Mortar {
            assert_eq!(aim.blocked, None, "the shell flies over it");
        } else {
            let blocked = aim.blocked.expect("the wall is in the way");
            assert!((blocked.z - z - 0.5).abs() < 0.2, "{aim:?}");
        }
    }
}

#[test]
fn a_wall_behind_the_car_never_gets_behind_the_lens() {
    for shell in Shell::ALL {
        let mut ride = Ride::new(shell);
        let at = ride.own::<Transform>().translation;
        let back = at.z + shell.spec().size.z / 2.0 + 1.5;
        ride.wall(
            Vec3::new(0.0, 40.0, back + 5.0),
            Vec3::new(400.0, 80.0, 10.0),
        );
        ride.run(60.0, 0.5);
        // Look all around, up and down.
        for i in 0..240 {
            ride.mouse(Vec2::new(28.0, 26.0 * (i as f32 * 0.09).sin()));
            let frame = ride.frame(1.0 / 60.0);
            let name = shell.spec().name;
            assert!(
                frame.eye.z < back - 0.15,
                "{name}: in the wall at {}",
                frame.eye
            );
            assert!(frame.eye.y > 0.15, "{name}: in the floor at {}", frame.eye);
            let own = ride.own::<Transform>();
            let from_car = own.rotation.inverse() * (frame.eye - own.translation);
            let half = shell.spec().size * Vec3::new(0.5, 1.0, 0.5);
            let inside = from_car.abs().cmplt(half).all();
            assert!(!inside, "{name}: in the car at {from_car}");
        }
    }
}

#[test]
fn with_a_wall_at_its_bumper_the_car_is_seen_from_above() {
    let spec = Shell::Brickhouse.spec();
    let mut ride = Ride::new(Shell::Brickhouse);
    let at = ride.own::<Transform>().translation;
    let back = at.z + spec.size.z / 2.0 + 0.5;
    ride.wall(
        Vec3::new(0.0, 40.0, back + 5.0),
        Vec3::new(400.0, 80.0, 10.0),
    );
    let eye = ride.run(60.0, 2.5).last().unwrap().eye;
    assert!(eye.z < back - 0.3, "in the wall at {eye}");
    let over_roof = eye.y - at.y - spec.size.y;
    assert!(over_roof > 3.0, "{over_roof} over the roof");
    let rig = ride.app.world().resource::<CameraRig>();
    assert!(rig.pitch < -0.13, "it looks down on the car: {}", rig.pitch);
}

#[test]
fn the_player_drives_only_while_the_car_has_the_keys() {
    let mut ride = Ride::new(Shell::Zipline);
    ride.hold(&[KeyCode::KeyW, KeyCode::ShiftLeft]);
    ride.run(60.0, 0.3);
    let input = ride.own::<DriveInput>();
    assert!(input.throttle == 1.0 && input.boost);
    ride.app
        .world_mut()
        .resource_mut::<NextState<PauseState>>()
        .set(PauseState::Paused);
    ride.run(60.0, 0.1);
    let input = ride.own::<DriveInput>();
    assert!(input.throttle == 0.0 && !input.boost, "{input:?}");
    // F8 lets go of the car, and gives it back.
    ride.app
        .world_mut()
        .resource_mut::<NextState<PauseState>>()
        .set(PauseState::Running);
    ride.run(60.0, 0.1);
    let press = |ride: &mut Ride| {
        ride.hold(&[KeyCode::KeyW, KeyCode::F8]);
        ride.run(60.0, 0.1);
        ride.hold(&[KeyCode::KeyW]);
        ride.run(60.0, 0.1);
    };
    press(&mut ride);
    assert_eq!(*ride.app.world().resource::<View>(), View::Free);
    assert_eq!(ride.own::<DriveInput>().throttle, 0.0);
    press(&mut ride);
    assert_eq!(*ride.app.world().resource::<View>(), View::Drive);
    assert_eq!(ride.own::<DriveInput>().throttle, 1.0);
    let world = ride.app.world_mut();
    let actions = world
        .query_filtered::<&ActionState<Action>, With<Controls>>()
        .single(world)
        .unwrap();
    assert!(!actions.pressed(&Action::FreeCamera));
}

#[test]
fn another_window_takes_the_keys_and_the_pointer_away() {
    let mut ride = Ride::new(Shell::Zipline);
    let window = Window {
        focused: true,
        ..default()
    };
    let window = ride.app.world_mut().spawn((window, PrimaryWindow)).id();
    let trigger = |ride: &mut Ride| {
        let mut mouse = ride
            .app
            .world_mut()
            .resource_mut::<ButtonInput<MouseButton>>();
        mouse.press(MouseButton::Left);
    };
    let pointer = |ride: &Ride| {
        let cursor = ride.app.world().get::<CursorOptions>(window).unwrap();
        (cursor.grab_mode != CursorGrabMode::None, cursor.visible)
    };
    ride.hold(&[KeyCode::KeyW]);
    trigger(&mut ride);
    ride.run(60.0, 0.6);
    let input = ride.own::<DriveInput>();
    assert!(input.throttle == 1.0 && input.fire_primary, "{input:?}");
    assert_eq!(pointer(&ride), (true, false), "caught and hidden");

    // Alt and tab: what is released from now on, we never hear of.
    let world = ride.app.world_mut();
    world.get_mut::<Window>(window).unwrap().focused = false;
    world.write_message(WindowFocused {
        window,
        focused: false,
    });
    world.write_message(KeyboardFocusLost);
    ride.run(60.0, 0.2);
    let input = ride.own::<DriveInput>();
    assert!(input.throttle == 0.0 && !input.fire_primary, "{input:?}");
    assert_eq!(pointer(&ride), (false, true), "free and visible");

    let world = ride.app.world_mut();
    world.get_mut::<Window>(window).unwrap().focused = true;
    world.write_message(WindowFocused {
        window,
        focused: true,
    });
    // The click that brings the window back is not a shot.
    trigger(&mut ride);
    ride.run(60.0, 0.6);
    let input = ride.own::<DriveInput>();
    assert!(input.throttle == 0.0 && !input.fire_primary, "{input:?}");
    assert_eq!(pointer(&ride), (true, false), "caught again");
}

#[test]
fn a_gamepad_drives_and_a_keyboard_that_says_it_is_one_does_not() {
    let mut ride = Ride::new(Shell::Brickhouse);
    let fake = ride.plug_in("Keychron K2", 0x3434);
    let pad = ride.plug_in("Pad", 0x045e);
    ride.lean(fake, GamepadAxis::LeftStickX, -1.0);
    ride.squeeze(fake, GamepadButton::RightTrigger2, 1.0);
    ride.run(60.0, 0.2);
    assert_eq!(ride.own::<DriveInput>().throttle, 0.0);

    ride.squeeze(pad, GamepadButton::RightTrigger2, 0.6);
    ride.lean(pad, GamepadAxis::LeftStickX, 0.7);
    let frames = ride.run(60.0, 0.3);
    let input = ride.own::<DriveInput>();
    assert!((0.4..0.8).contains(&input.throttle), "{input:?}");
    assert!((0.2..0.7).contains(&input.steer), "gently: {input:?}");

    // The right stick looks to the left, and the view swings back when it is let go.
    ride.lean(pad, GamepadAxis::LeftStickX, 0.0);
    ride.lean(pad, GamepadAxis::RightStickX, -1.0);
    let before = frames.last().unwrap().yaw;
    let turned = wrap(ride.run(60.0, 0.6).last().unwrap().yaw - before);
    assert!((0.6..3.0).contains(&turned), "{turned}");
    ride.lean(pad, GamepadAxis::RightStickX, 0.0);
    let end = *ride.run(60.0, 4.0).last().unwrap();
    let nose = super::math::yaw_of(ride.own::<Transform>().rotation * Vec3::NEG_Z);
    assert!(wrap(end.yaw - nose).abs() < 0.1, "behind the car again");
}

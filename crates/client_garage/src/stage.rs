//! The workbench in 3D: the car on its turntable, and the camera that looks at it.

use super::choreography::{ChoreoStepInput, ChoreographySet, ChoreographyState};
use super::drop::{Drops, move_parts};
use super::paint::{Brush, sticker_face};
use super::parts::Slot;
use super::set::Bench;
use super::show_off::ShowOff;
use super::{Section, draft::Draft};
use asset_gen::garage::{CORE_PAD, TABLE_HEIGHT};
use bevy::picking::events::{PointerDrag, PointerPress, PointerScroll};
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use client_base::bench::Turntable;
use client_base::cli::Args;
use client_base::input::ActivePad;
use client_base::music::GaragePlayback;
use client_base::state::AppState;
use client_cars::vehicles::{PartOffsets, VehicleModel};
use client_ui::{ViewMetrics, typing};
use core_sim::loadout::DecalFace;
use core_sim::prelude::*;
use render_rt::lens::Studio;
use render_rt::prelude::*;
use std::f32::consts::{PI, TAU};

/// The middle of the turntable's top, in the world. The bench stands far outside the bedroom, so
/// neither sees the other's light.
pub const HOME: Vec3 = Vec3::new(2000.0, 0.0, 0.0);
/// The camera looks along the bench's `-Z`. Turned like this the sun of the bedroom comes in through
/// the window on the right, see [`TO_SUN`](asset_gen::garage::TO_SUN): it shows the shape of the car
/// and leaves the air in front of it dark.
const FACING: f32 = 70.0 * PI / 180.0;
/// The light on the turntable is always the same, so the camera is set by hand: the paint in the sun
/// keeps its colour, and the dust is only a hint behind the car.
const STUDIO: Studio = Studio {
    ev: -0.7,
    glow: 0.7,
    haze: 0.25,
};
/// A long lens keeps the toy a toy.
const LENS: f32 = 22.0;
/// A side of the car that is looked at straight on is turned this much further into the sun, or it
/// would be the darkest thing in the picture.
const INTO_SUN: f32 = 0.08 * PI;
/// How far the camera may tilt, in radians.
const TILT: (f32, f32) = (0.05, 1.15);
/// How far the player may go in and out, as a share of the distance the pose asks for.
const ZOOM: (f32, f32) = (0.45, 1.6);
/// With a stick or a key held down: radians and e-folds per second.
const TURN_SPEED: f32 = 2.6;
const TILT_SPEED: f32 = 1.3;
const ZOOM_SPEED: f32 = 1.2;
/// Sticks and triggers never rest at zero exactly.
const STICK_REST: f32 = 0.14;

/// The car being built.
#[derive(Component)]
pub struct DisplayCar;

/// Camera and turntable: where they are and where they are going.
#[derive(Resource, Clone, Debug)]
pub struct Rig {
    /// Angle of the turntable.
    turn: f32,
    /// Its speed after letting go, in radians per second.
    spin: f32,
    tilt: f32,
    distance: f32,
    /// Point on the car the camera looks at, in the car's own space.
    aim: Vec3,
    /// 1 = the camera looks at the motor on its pad instead.
    pad: f32,
    /// The pose for the open section. `None` once the player has taken over.
    goal: Option<Pose>,
    /// The player's zoom, on top of the pose.
    zoom: f32,
    /// How far the pointer has gone from where it was pressed.
    dragged: f32,
}

impl Rig {
    /// How far the press that ends now has gone, in pixels.
    pub fn take_drag(&mut self) -> f32 {
        std::mem::take(&mut self.dragged)
    }
}

#[derive(Clone, Copy, Debug)]
struct Pose {
    turn: f32,
    tilt: f32,
    distance: f32,
    aim: Vec3,
    /// Look at the pad beside the turntable.
    pad: bool,
}

impl Default for Rig {
    fn default() -> Self {
        Self {
            turn: 2.4,
            spin: 0.0,
            tilt: 0.24,
            distance: 60.0,
            aim: Vec3::Y * 1.5,
            pad: 0.0,
            goal: None,
            zoom: 1.0,
            dragged: 0.0,
        }
    }
}

/// The best view of a place on this car.
fn pose_for(section: Section, build: &Loadout) -> Pose {
    let spec = build.shell.spec();
    let size = spec.size;
    // Far enough for the whole car between the two panels at any turn.
    let reach = size.z.max(size.x).max(size.y * 1.8);
    let full = 7.0 + reach * 3.7;
    let front = 0.72 * PI;
    let whole = Pose {
        turn: front,
        tilt: 0.22,
        distance: full,
        aim: Vec3::Y * size.y * 0.42,
        pad: false,
    };
    match section.slot() {
        Some(Slot::Shell) | None => whole,
        Some(Slot::Drivetrain) => {
            // The first wheel is on the left, the side the camera sees: the focus lies there.
            let wheel = spec.wheels[0].pos;
            Pose {
                turn: 0.60 * PI,
                tilt: 0.10,
                distance: full * 0.74,
                aim: Vec3::new(wheel.x * 0.6, wheel.y, wheel.z * 0.35),
                pad: false,
            }
        }
        Some(Slot::Primary) => Pose {
            turn: 0.70 * PI,
            tilt: 0.34,
            distance: full * 0.62,
            aim: spec.primary_mount + Vec3::Y * 0.3,
            pad: false,
        },
        Some(Slot::Secondary) => {
            let mount = build.secondary.mount(build.shell);
            // Things at the back are looked at from the back.
            let turn = if mount.z > 0.0 { 0.22 * PI } else { 0.80 * PI };
            Pose {
                turn,
                tilt: 0.30,
                distance: full * 0.68,
                aim: Vec3::new(0.0, mount.y, mount.z * 0.7),
                pad: false,
            }
        }
        // The motor stands beside the car; both are in the picture.
        Some(Slot::Core) => Pose {
            tilt: 0.30,
            distance: 30.0,
            pad: true,
            ..whole
        },
    }
}

fn set_up(
    mut commands: Commands,
    build: Res<Draft>,
    section: Res<Section>,
    cameras: Query<Entity, With<GameCamera>>,
) {
    for camera in &cameras {
        commands.entity(camera).insert(STUDIO);
    }
    let pose = pose_for(*section, build.build());
    commands.insert_resource(Rig {
        turn: pose.turn - 0.7,
        tilt: pose.tilt + 0.1,
        distance: pose.distance * 1.25,
        aim: pose.aim,
        pad: if pose.pad { 1.0 } else { 0.0 },
        goal: Some(pose),
        ..default()
    });
    commands
        .spawn((
            Name::new("Workbench"),
            Bench,
            DespawnOnExit(AppState::Garage),
            Transform::from_translation(HOME - Vec3::Y * TABLE_HEIGHT)
                .with_rotation(Quat::from_rotation_y(FACING)),
            Visibility::default(),
        ))
        .with_children(|bench| {
            bench
                .spawn((
                    Name::new("Turntable"),
                    Turntable,
                    Transform::default(),
                    Visibility::default(),
                ))
                .with_child((
                    Name::new("Display car"),
                    DisplayCar,
                    VehicleModel(build.build().clone()),
                    PartOffsets::default(),
                    Wheels::default(),
                    ShowOff::default(),
                    Transform::from_xyz(0.0, TABLE_HEIGHT, 0.0),
                ));
        });
}

/// An invisible layer behind the panels that takes drags and the wheel.
pub fn touch_area() -> impl Bundle {
    (
        Name::new("Stage"),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            ..default()
        },
        bevy::ui_widgets::observe(take_hold),
        bevy::ui_widgets::observe(drag),
        bevy::ui_widgets::observe(scroll),
        bevy::ui_widgets::observe(super::touch::press),
    )
}

/// A new press starts to count from zero: the last one may have ended on a panel, where it brings no
/// click that takes the distance.
fn take_hold(_: On<PointerPress>, mut rig: ResMut<Rig>) {
    rig.dragged = 0.0;
}

fn drag(
    ev: On<PointerDrag>,
    mut rig: ResMut<Rig>,
    view: Res<ViewMetrics>,
    scale: Res<UiScale>,
    time: Res<Time<Real>>,
    mut choreo: Option<ResMut<ChoreographyState>>,
) {
    // A drag across the height of the window is half a turn, on every screen.
    let step = ev.delta / (view.size.y * scale.0).max(1.0);
    rig.dragged = rig.dragged.max(ev.distance.length());
    let turn = step.x * PI;
    rig.turn += turn;
    rig.tilt = (rig.tilt + step.y * 1.6).clamp(TILT.0, TILT.1);
    rig.spin = rig.spin.lerp(turn / time.delta_secs().max(1e-3), 0.35);
    hand_over(&mut rig);
    if let Some(choreo) = choreo.as_deref_mut() {
        choreo.note_manual_input();
    }
}

fn scroll(
    ev: On<PointerScroll>,
    mut rig: ResMut<Rig>,
    mut choreo: Option<ResMut<ChoreographyState>>,
) {
    let notches = match ev.unit {
        bevy::input::mouse::MouseScrollUnit::Line => ev.y,
        bevy::input::mouse::MouseScrollUnit::Pixel => ev.y / 60.0,
    };
    rig.zoom = (rig.zoom * (-0.12 * notches).exp()).clamp(ZOOM.0, ZOOM.1);
    if let Some(choreo) = choreo.as_deref_mut() {
        choreo.note_manual_input();
    }
}

/// The right stick and the letters WASD turn the car, the triggers and the letters Q and E zoom.
fn hold_and_turn(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    active: Res<ActivePad>,
    mut rig: ResMut<Rig>,
    mut choreo: Option<ResMut<ChoreographyState>>,
) {
    let pair = |more, less| f32::from(keys.pressed(more)) - f32::from(keys.pressed(less));
    let mut turn = pair(KeyCode::KeyD, KeyCode::KeyA);
    let mut tilt = pair(KeyCode::KeyW, KeyCode::KeyS);
    let mut nearer = pair(KeyCode::KeyE, KeyCode::KeyQ);
    if let Some(pad) = active.in_use().and_then(|pad| pads.get(pad).ok()) {
        let stick = pad.right_stick();
        if stick.length() > STICK_REST {
            turn += stick.x;
            tilt += stick.y;
        }
        let pull = |button| pad.get(button).unwrap_or(0.0);
        nearer += pull(GamepadButton::RightTrigger2) - pull(GamepadButton::LeftTrigger2);
    }
    let dt = time.delta_secs().min(0.05);
    let mut manual = keys.any_pressed([
        KeyCode::KeyW,
        KeyCode::KeyA,
        KeyCode::KeyS,
        KeyCode::KeyD,
        KeyCode::KeyQ,
        KeyCode::KeyE,
    ]);
    if turn != 0.0 || tilt != 0.0 {
        rig.turn += turn * TURN_SPEED * dt;
        rig.tilt = (rig.tilt + tilt * TILT_SPEED * dt).clamp(TILT.0, TILT.1);
        rig.spin = 0.0;
        hand_over(&mut rig);
        manual = true;
    }
    if nearer.abs() > STICK_REST {
        rig.zoom = (rig.zoom * (-nearer * ZOOM_SPEED * dt).exp()).clamp(ZOOM.0, ZOOM.1);
        manual = true;
    }
    if manual && let Some(choreo) = choreo.as_deref_mut() {
        choreo.note_manual_input();
    }
}

/// The player has the turntable now: keep the distance and the point, forget the angles.
fn hand_over(rig: &mut Rig) {
    if let Some(goal) = rig.goal.as_mut() {
        goal.turn = rig.turn;
        goal.tilt = rig.tilt;
    }
}

/// The best view of one side of the car.
fn pose_for_face(face: DecalFace, build: &Loadout) -> Pose {
    let whole = pose_for(Section::Paint, build);
    let (turn, tilt) = match face {
        DecalFace::Sides => (0.5 * PI + INTO_SUN, 0.12),
        DecalFace::Top => (0.5 * PI, 1.0),
        DecalFace::Front => (PI + INTO_SUN, 0.18),
        DecalFace::Rear => (INTO_SUN, 0.18),
    };
    Pose {
        turn,
        tilt,
        distance: whole.distance * 0.86,
        ..whole
    }
}

/// Another section, another shell or a sticker on another side: the camera goes there.
fn plan_move(
    section: Res<Section>,
    draft: Res<Draft>,
    brush: Res<Brush>,
    mut last: Local<Option<(Shell, SecondaryWeapon, Option<DecalFace>)>>,
    mut rig: ResMut<Rig>,
) {
    let build = draft.build();
    let face = sticker_face(&brush, build).filter(|_| *section == Section::Paint);
    let subject = (build.shell, build.secondary, face);
    if section.is_changed() || last.is_some_and(|l| l != subject) {
        rig.goal = Some(match face {
            Some(face) => pose_for_face(face, build),
            None => pose_for(*section, build),
        });
        rig.spin = 0.0;
        if section.is_changed() {
            rig.zoom = 1.0;
        }
    }
    *last = Some(subject);
}

fn choreograph(
    time: Res<Time<Real>>,
    args: Option<Res<Args>>,
    section: Res<Section>,
    draft: Res<Draft>,
    brush: Option<Res<Brush>>,
    playback: Option<Res<GaragePlayback>>,
    mut rig: ResMut<Rig>,
    mut choreo: Option<ResMut<ChoreographyState>>,
) {
    let Some(choreo) = choreo.as_deref_mut() else {
        return;
    };
    let build = draft.build();
    let face = brush
        .as_deref()
        .and_then(|b| sticker_face(b, build))
        .filter(|_| *section == Section::Paint);
    let pose = pose_for(*section, build);
    let locked_framing = pose.pad || face.is_some();
    let fixed_camera = args.as_deref().is_some_and(|a| a.camera.is_some());
    let dt = time.delta_secs().min(0.05);
    if let Some(shot_pose) = choreo.step(ChoreoStepInput {
        dt,
        section: *section,
        build,
        locked_framing,
        fixed_camera,
        rig_spin: rig.spin,
        playback: playback.as_deref(),
    }) {
        rig.goal = Some(Pose {
            turn: shot_pose.turn,
            tilt: shot_pose.tilt,
            distance: shot_pose.distance,
            aim: shot_pose.aim,
            pad: false,
        });
        let ease = 1.0 - (-2.5 * dt).exp();
        rig.zoom += (1.0 - rig.zoom) * ease;
    }
}

/// Applies subtle beat-synced chassis bounce directly from the rest pose while parts are at rest.
fn animate_chassis(
    args: Option<Res<Args>>,
    drops: Option<Res<Drops>>,
    choreo: Option<Res<ChoreographyState>>,
    mut cars: Query<&mut Transform, With<DisplayCar>>,
) {
    if drops.as_deref().is_some_and(|d| !d.is_still()) {
        return;
    }
    let fixed_camera = args.as_deref().is_some_and(|a| a.camera.is_some());
    let rest = Transform::from_xyz(0.0, TABLE_HEIGHT, 0.0);
    let target = match choreo.as_deref() {
        Some(c) if c.playback_active && !fixed_camera => {
            Transform::from_translation(rest.translation + c.chassis_offset)
                .with_rotation(c.chassis_rotation)
        }
        _ => rest,
    };
    for mut at in &mut cars {
        at.set_if_neq(target);
    }
}

fn move_rig(
    time: Res<Time<Real>>,
    args: Res<Args>,
    choreo: Option<Res<ChoreographyState>>,
    mut rig: ResMut<Rig>,
    mut table: Query<&mut Transform, With<Turntable>>,
    mut camera: Query<
        (&mut Transform, &mut Projection, &mut LensFocus),
        (With<GameCamera>, Without<Turntable>),
    >,
) {
    let dt = time.delta_secs().min(0.05);
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    let driving = choreo.as_deref().is_some_and(|c| c.driving_camera);
    let (turn_rate, dist_rate, aim_rate) = if driving {
        let g = choreo.as_deref().map_or(4.0, |c| c.glide_rate);
        (g, (g * 1.15).max(3.0), (g * 1.1).max(3.0))
    } else {
        (4.0, 5.0, 4.5)
    };
    if let Some(goal) = rig.goal {
        let away = (goal.turn - rig.turn + PI).rem_euclid(TAU) - PI;
        rig.turn += away * ease(turn_rate);
        rig.tilt += (goal.tilt - rig.tilt) * ease(turn_rate);
        let distance = goal.distance * rig.zoom;
        rig.distance += (distance - rig.distance) * ease(dist_rate);
        rig.aim = rig.aim.lerp(goal.aim, ease(aim_rate));
        let pad = if goal.pad { 1.0 } else { 0.0 };
        rig.pad += (pad - rig.pad) * ease(aim_rate);
    }
    if rig.spin.abs() > 1e-3 {
        // Let go of, the platter runs on for a moment.
        let step = rig.spin * dt;
        rig.turn += step;
        if let Some(goal) = rig.goal.as_mut() {
            goal.turn += step;
        }
        rig.spin *= (-2.4 * dt).exp();
    }
    for mut table in &mut table {
        table.rotation = Quat::from_rotation_y(rig.turn);
    }
    if args.camera.is_some() {
        return;
    }
    let bench = Quat::from_rotation_y(FACING);
    let on_car = Quat::from_rotation_y(rig.turn) * rig.aim;
    let on_pad = CORE_PAD + Vec3::new(-0.6, 1.4 - TABLE_HEIGHT, 0.0);
    let aim = HOME + bench * on_car.lerp(on_pad, rig.pad);
    let back = bench * Quat::from_rotation_x(-rig.tilt) * Vec3::Z;
    for (mut eye, mut projection, mut lens) in &mut camera {
        eye.translation = aim + back * rig.distance;
        eye.look_at(aim, Vec3::Y);
        if let Projection::Perspective(lens) = &mut *projection {
            lens.fov = LENS.to_radians();
        }
        *lens = LensFocus {
            distance: rig.distance,
            // From bumper to bumper when the whole car is in the picture, less from close by.
            range: rig.distance * 0.12,
            strength: 1.0,
            tilt: 0.0,
        };
    }
}

/// Gives the camera back the way it was found.
fn leave(
    mut commands: Commands,
    mut cameras: Query<(Entity, &mut Projection, &mut LensFocus), With<GameCamera>>,
) {
    for (camera, mut projection, mut lens) in &mut cameras {
        commands.entity(camera).remove::<Studio>();
        if let Projection::Perspective(view) = &mut *projection {
            view.fov = 55f32.to_radians();
        }
        *lens = LensFocus::default();
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Rig>()
        .add_systems(OnEnter(AppState::Garage), set_up.after(super::enter))
        .add_systems(OnExit(AppState::Garage), leave)
        .add_systems(
            Update,
            (
                (
                    hold_and_turn.run_if(not(typing)),
                    plan_move,
                    choreograph.in_set(ChoreographySet),
                )
                    .chain(),
                animate_chassis
                    .after(move_parts)
                    .after(ChoreographySet)
                    .before(client_cars::vehicles::VehicleVisuals),
            )
                .run_if(super::open),
        )
        .add_systems(
            PostUpdate,
            move_rig
                .run_if(super::open)
                .before(TransformSystems::Propagate),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_gen::garage::TO_SUN;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn the_bench_has_the_sun_of_the_bedroom() {
        let sun = Quat::from_rotation_y(FACING) * TO_SUN.normalize();
        let bedroom = -arena_bedroom::plan::SUN_DIRECTION.normalize();
        assert!(sun.distance(bedroom) < 1e-3, "{sun} is not {bedroom}");
    }

    #[test]
    fn a_side_that_gets_a_sticker_is_turned_into_the_sun() {
        let build = Loadout::stock(Shell::Longhaul);
        for (face, outwards) in [
            (DecalFace::Sides, Vec3::NEG_X),
            (DecalFace::Front, Vec3::NEG_Z),
            (DecalFace::Rear, Vec3::Z),
        ] {
            let turn = Quat::from_rotation_y(pose_for_face(face, &build).turn);
            let side = turn * outwards;
            // The camera stands at +Z, 14 degrees off the straight line.
            assert!((side.z - 0.969).abs() < 1e-3, "{face:?} {side}");
            assert!(side.dot(TO_SUN.normalize()) > 0.3, "{face:?} {side}");
        }
    }

    #[test]
    fn the_camera_is_set_by_hand_only_in_here() {
        let mut world = World::new();
        world.insert_resource(Draft::new(Loadout::stock(Shell::Dustmite)));
        world.insert_resource(Section::default());
        let camera = world
            .spawn((GameCamera, Projection::default(), LensFocus::default()))
            .id();
        world.run_system_once(set_up).expect("the bench is set up");
        assert_eq!(world.get::<Studio>(camera), Some(&STUDIO));
        world.run_system_once(leave).expect("the garage is left");
        assert_eq!(world.get::<Studio>(camera), None);
    }

    #[test]
    fn chassis_micro_motion_resets_to_rest_pose_and_respects_drops() {
        let mut world = World::new();
        let car = world
            .spawn((DisplayCar, Transform::from_xyz(0.0, TABLE_HEIGHT, 0.0)))
            .id();
        let drops = Drops::default();
        assert!(!drops.is_still());
        world.insert_resource(drops);
        let mut state = ChoreographyState::default();
        state.playback_active = true;
        state.chassis_offset = Vec3::new(0.0, 0.03, 0.0);
        state.chassis_rotation = Quat::from_rotation_x(0.01);
        world.insert_resource(state);

        // While drops is not still, animate_chassis must not overwrite DisplayCar's Transform.
        world
            .run_system_once(animate_chassis)
            .expect("animate_chassis runs");
        assert_eq!(
            world.get::<Transform>(car).copied(),
            Some(Transform::from_xyz(0.0, TABLE_HEIGHT, 0.0))
        );

        // Once drops is settled/removed and playback is active, micro-motion applies from rest pose.
        world.remove_resource::<Drops>();
        world
            .run_system_once(animate_chassis)
            .expect("animate_chassis runs");
        let moved = world.get::<Transform>(car).expect("car has transform");
        assert!((moved.translation.y - (TABLE_HEIGHT + 0.03)).abs() < 1e-6);

        // When playback stops, animate_chassis resets cleanly back to exact rest pose.
        world.resource_mut::<ChoreographyState>().playback_active = false;
        world
            .run_system_once(animate_chassis)
            .expect("animate_chassis runs");
        assert_eq!(
            world.get::<Transform>(car).copied(),
            Some(Transform::from_xyz(0.0, TABLE_HEIGHT, 0.0))
        );
    }

    #[test]
    fn choreograph_respects_fixed_camera_and_locked_framing() {
        let mut world = World::new();
        world.init_resource::<Time<Real>>();
        world.insert_resource(Draft::new(Loadout::stock(Shell::Brickhouse)));
        world.insert_resource(Section::Core);
        world.insert_resource(Rig::default());
        world.insert_resource(ChoreographyState::default());
        let tl = sound_files::Timeline::synthetic(8, 16.0);
        let snap = tl.snapshot_at(4.0);
        world.insert_resource(GaragePlayback {
            active: true,
            class: Some(VehicleClass::Muscle),
            position_secs: snap.loop_secs,
            position_frames: snap.sample_frame,
            duration_secs: tl.duration_secs,
            timeline: None,
            snapshot: Some(snap),
        });

        // Core section has pose.pad == true -> locked_framing == true -> goal stays None.
        world
            .run_system_once(choreograph)
            .expect("choreograph runs");
        assert!(world.resource::<Rig>().goal.is_none());

        // Switch to Shell with fixed CLI --camera -> still does not overwrite Rig.goal.
        *world.resource_mut::<Section>() = Section::Shell;
        let fixed_args =
            <Args as argh::FromArgs>::from_args(&["rug_burn"], &["--camera", "0,1,2,0,0,0"])
                .expect("valid camera arg");
        world.insert_resource(fixed_args);
        world
            .run_system_once(choreograph)
            .expect("choreograph runs");
        assert!(world.resource::<Rig>().goal.is_none());

        // Clear fixed --camera -> choreography writes Rig.goal.
        world.remove_resource::<Args>();
        world
            .run_system_once(choreograph)
            .expect("choreograph runs");
        assert!(world.resource::<Rig>().goal.is_some());
    }
}

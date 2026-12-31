//! Puts the parts of the camera together: view, springs, arm, lens.

use super::aim::Aim;
use super::assist::Assist;
use super::boom::{Boom, SKIN, Surroundings, over_cars};
use super::cover::landmarks;
use super::framing::Taste;
use super::free::FreeCamera;
use super::math::{direction, ease, smooth, wrap, yaw_of};
use super::moments::{Director, Flight, Stage, View};
use super::optics::{Optics, Scene};
use super::rig::{CIRCLE_PITCH, CameraRig, Look, Subject, orbit};
use super::shake::Shake;
use avian3d::prelude::*;
use bevy::prelude::*;
use client_base::cli::Args;
use client_base::input::{Action, Controls, Grip, LookInput};
use client_base::prefs::{ControlPrefs, DrivePrefs};
use client_cars::vehicles::{self, VehicleModel};
use core_sim::prelude::*;
use leafwing_input_manager::prelude::*;
use render_rt::prelude::*;
use render_rt::upscale::Upscaler;
use std::f32::consts::TAU;

/// Seconds without a movement of mouse or stick before the view swings back behind the car. A
/// mouse rests where its owner wants to look, a stick springs back by itself.
const MOUSE_PATIENCE: f32 = 2.0;
const STICK_PATIENCE: f32 = 0.9;
/// Distance from the remains of a car, and how high above them the camera looks.
const REMAINS_DISTANCE: f32 = 19.0;
const REMAINS_HEIGHT: f32 = 1.6;
/// When the lens moves further than this between two frames, nothing in the last picture helps
/// with the new one.
const NEW_PICTURE: f32 = 3.0;
/// Seconds by which the ages of the blast and of the wreck may differ.
const SAME_BLAST: f32 = 0.3;
/// The camera keeps further away when another car stands in the remains: it is completely near and
/// not there at all at these distances.
const CROWD: (f32, f32) = (5.0, 15.0);
/// How much further away the camera circles the car after the final whistle.
const FINALE_STRETCH: f32 = 1.25;
/// Rate at which the lens rises over the roof of another car, and the most it rises.
const LIFT_RATE: f32 = 9.0;
const LIFT_LIMIT: f32 = 12.0;
/// With a wall right behind the car the lens would hang at the rear window and see nothing but roof.
/// It rises over the car instead: completely when it has only the first share of its distance, not
/// at all from the second one on.
const SQUEEZED: (f32, f32) = (0.22, 0.5);
const SQUEEZE_RISE: f32 = 2.2;
const SQUEEZE_RATE: f32 = 5.0;
/// The sentry trailer reaches this much further back than the truck that tows it.
const TRAILER: f32 = 4.5;
/// Around a wreck the camera wants this share of its distance. After so many seconds with less it
/// looks for a better side, and then stays there for a while at least.
const ROOMY: f32 = 0.5;
const CRAMPED_TIME: f32 = 0.35;
const SETTLED_TIME: f32 = 1.5;
/// The sides it tries: directions around the wreck, and pitches.
const SIDES: u8 = 12;
const HEIGHTS: [f32; 3] = [CIRCLE_PITCH, -0.65, -1.05];
/// A cut has to win so many units of room. A turn by one radian and a look that is one radian steeper
/// cost so many of them: of two good sides the one that changes less is better.
const WORTH_A_CUT: f32 = 3.0;
const TURN_COST: f32 = 0.5;
const STEEP_COST: f32 = 4.0;

/// The parts that belong to one camera and nobody else needs.
#[derive(Resource, Default)]
pub struct Machinery {
    boom: Boom,
    pub optics: Optics,
    pub shake: Shake,
    /// Rise over the roofs of other cars, smoothed.
    lift: f32,
    /// The side on which the camera passes the car when it flies in.
    side: f32,
    /// How much the lens hangs over the car because of a wall behind it, 0 to 1, smoothed.
    squeeze: f32,
    /// Seconds without room around a wreck; below zero after a cut, so that the next one waits.
    cramped: f32,
    /// The yaw of the side with more room that the camera has cut to.
    stay: Option<f32>,
    /// The lens before shake.
    lens: Transform,
}

impl Machinery {
    /// Between things the way around a wreck leads nowhere, and the lens ends up in the wreck. Then
    /// the camera cuts to the side with the most room and stays there.
    fn find_room(&mut self, world: Surroundings, rig: &mut CameraRig, dt: f32) {
        let (pivot, reach, from) = (rig.pivot, rig.reach(), rig.yaw);
        let room = |arm: Vec3| world.leave(pivot, arm, reach);
        let here = room(rig.arm(from, rig.pitch));
        self.cramped += dt;
        if here > ROOMY * reach {
            self.cramped = self.cramped.min(0.0);
            return;
        }
        if self.cramped < CRAMPED_TIME && !rig.cut {
            return;
        }
        self.cramped = -SETTLED_TIME;
        let mut best = (here + WORTH_A_CUT, None);
        for pitch in HEIGHTS {
            for side in 0..SIDES {
                let turn = wrap(TAU * f32::from(side) / f32::from(SIDES));
                let cost = TURN_COST * turn.abs() + STEEP_COST * (CIRCLE_PITCH - pitch);
                let worth = room(orbit(from + turn, pitch, 0.0)) - cost;
                if worth > best.0 {
                    best = (worth, Some((from + turn, pitch)));
                }
            }
        }
        if let Some((yaw, pitch)) = best.1 {
            rig.circle_from(yaw, pitch);
            self.stay = Some(rig.yaw);
        }
    }
}

/// A place far beyond a wreck. The circle keeps it in the picture, and so stops where it is.
fn beyond(wreck: Vec3, yaw: f32) -> Vec3 {
    wreck + direction(yaw, 0.0) * 50.0
}

/// Remains lie as they fell. To the lens they are as big as the car was, standing in their place.
fn as_it_stood(at: &Transform, spec: &ShellSpec) -> Transform {
    let half = Vec3::Y * (spec.size.y / 2.0);
    let yaw = yaw_of(at.forward().into());
    Transform::from_translation(at.translation + at.rotation * half - half)
        .with_rotation(Quat::from_rotation_y(yaw))
}

/// Turns the view, before the simulation reads where the player aims.
pub(super) fn turn_view(
    time: Res<Time>,
    look: Res<LookInput>,
    prefs: Res<ControlPrefs>,
    assist: Res<Assist>,
    view: Res<View>,
    mut rig: ResMut<CameraRig>,
) {
    if *view == View::Free {
        return;
    }
    let stick = if prefs.aim_assist {
        assist.turn(look.stick)
    } else {
        look.stick
    };
    let turn = look.mouse + stick * time.delta_secs();
    if turn != Vec2::ZERO {
        rig.aim_by(turn);
    }
}

/// Decides what to show.
pub(super) fn choose_view(
    time: Res<Time>,
    args: Res<Args>,
    state: Res<MatchState>,
    free: Res<FreeCamera>,
    grip: Res<Grip>,
    controls: Query<&ActionState<Action>, With<Controls>>,
    own: Query<(), With<LocalVehicle>>,
    seat: Query<(&Combatant, &RespawnTimer), With<LocalPlayer>>,
    seats: Query<(&Combatant, &Score)>,
    cars: Query<&Vehicle, Without<LocalVehicle>>,
    mut cues: MessageReader<FxCue>,
    mut director: ResMut<Director>,
    mut rig: ResMut<CameraRig>,
    mut view: ResMut<View>,
) {
    let (slot, next_car) = seat
        .single()
        .map_or((None, 0.0), |(seat, respawn)| (Some(seat.slot), respawn.0));
    for cue in cues.read() {
        match *cue {
            FxCue::Wrecked {
                slot: lost,
                by,
                point,
                ..
            } if Some(lost) == slot => director.lose(point, by.filter(|by| *by != lost)),
            // The same car somewhere else: do not fly there.
            FxCue::PutBack { slot: moved, .. } if Some(moved) == view.watched().or(slot) => {
                rig.release();
            }
            _ => {}
        }
    }
    let own_car = !own.is_empty();
    let mut ranked = Vec::new();
    if !own_car {
        ranked.extend(cars.iter().map(|car| {
            let rank = seats
                .iter()
                .find(|(seat, _)| seat.slot == car.slot)
                .map_or(u8::MAX, |(_, score)| score.rank);
            (rank, car.slot)
        }));
        ranked.sort_unstable();
    }
    let others: Vec<SlotId> = ranked.into_iter().map(|(_, slot)| slot).collect();
    let step = controls.single().map_or(0, |actions| {
        let on = |action| i32::from(grip.just_pressed(actions, action));
        on(Action::FirePrimary) - on(Action::FireSecondary)
    });
    let stage = Stage {
        own_car,
        phase: state.phase,
        clock: state.clock,
        next_car,
        cars: &others,
    };
    // The director keeps counting while the player flies around.
    let chosen = director.choose(&stage, *view, step, time.delta_secs());
    let now = if args.camera.is_some() || state.phase == MatchPhase::Idle {
        View::Off
    } else if free.is_on() {
        View::Free
    } else {
        chosen
    };
    if *view != now {
        // Coming back from somewhere else, the springs know nothing of the way.
        if matches!(*view, View::Off | View::Free) {
            rig.release();
        }
        *view = now;
    }
}

pub(super) fn leave(
    mut view: ResMut<View>,
    mut rig: ResMut<CameraRig>,
    mut free: ResMut<FreeCamera>,
    mut director: ResMut<Director>,
    mut machinery: ResMut<Machinery>,
    mut aim: ResMut<Aim>,
    mut screens: Query<&mut ScreenFx, With<GameCamera>>,
) {
    *view = View::Off;
    *aim = Aim::default();
    *director = Director::default();
    *machinery = Machinery::default();
    rig.release();
    free.stop();
    for mut screen in &mut screens {
        *screen = ScreenFx::default();
    }
}

type Car<'a> = (
    Entity,
    &'a Vehicle,
    &'a VehicleState,
    &'a VehicleStats,
    &'a Transform,
    &'a LinearVelocity,
    Has<LocalVehicle>,
    Option<&'a VehicleModel>,
    Option<&'a SecondaryState>,
    &'a DriveInput,
);

fn subject_of(
    car: &<Car<'_> as bevy::ecs::query::QueryData>::Item<'_, '_>,
    taste: Taste,
) -> Subject {
    let (entity, vehicle, state, stats, body, velocity, own, model, item, input) = *car;
    let sentry = model.is_some_and(|m| m.0.secondary == SecondaryWeapon::SentryTrailer);
    Subject {
        entity,
        shell: vehicle.shell,
        position: body.translation,
        rotation: body.rotation,
        velocity: velocity.0,
        air_time: state.air_time,
        boosting: state.boosting,
        guided: own && input.guide && state.leap.flying && state.grounded == 0,
        top_speed: stats.top_speed,
        trailer: sentry && item.is_some_and(|i| i.ammo > 0),
        taste,
    }
}

/// Moves the camera with what it shows.
pub(super) fn follow(
    time: Res<Time>,
    space: Space,
    grip: Res<Grip>,
    look: Res<LookInput>,
    drive: Res<DrivePrefs>,
    view: Res<View>,
    aim: Res<Aim>,
    director: Res<Director>,
    controls: Query<&ActionState<Action>, With<Controls>>,
    seat: Query<&Combatant, With<LocalPlayer>>,
    cars: Query<Car, Without<GameCamera>>,
    wrecks: Query<(&vehicles::Wreck, &Transform, &VehicleModel), Without<GameCamera>>,
    mut rig: ResMut<CameraRig>,
    mut machinery: ResMut<Machinery>,
) {
    let shown = cars.iter().find(|car| match view.watched() {
        Some(slot) => car.1.slot == slot,
        None => car.6,
    });
    let taste = Taste::from(&*drive);
    let subject = shown.as_ref().map(|car| subject_of(car, taste));
    let dt = time.delta_secs();
    let world = Surroundings { space: &space };
    // A point inside of what is shown, from where the sweeps begin.
    let inside;
    let mut aiming = false;
    match (*view, &subject) {
        (View::Off | View::Free, _) => return,
        (View::Wreck, _) => {
            let Some((point, age)) = director.wreck() else {
                return;
            };
            // The burning shell flies and tumbles on. One that is older is from another life.
            let shell = seat.single().ok().and_then(|me| {
                let mine = wrecks.iter().filter(|(wreck, ..)| wreck.slot == me.slot);
                let fresh = mine.filter(|(wreck, ..)| wreck.age <= age + SAME_BLAST);
                fresh.min_by(|a, b| a.0.age.total_cmp(&b.0.age))
            });
            let point = shell.map_or(point, |(_, at, _)| at.translation);
            inside = point + Vec3::Y * REMAINS_HEIGHT;
            let away = |car: &Vec3| car.distance_squared(point);
            let place = |slot| cars.iter().find(|c| c.1.slot == slot);
            let culprit = director.culprit().and_then(place);
            // Nobody to blame, or gone already: whoever is around makes a better picture than none.
            let behind = culprit.map(|c| c.4.translation).or_else(|| {
                let all = cars.iter().map(|c| c.4.translation);
                all.min_by(|a, b| away(a).total_cmp(&away(b)))
            });
            let crowd = cars.iter().map(|car| {
                let near = 1.0 - smooth(CROWD.0, CROWD.1, away(&car.4.translation).sqrt());
                car.1.spec().size.z * near
            });
            let distance = REMAINS_DISTANCE + crowd.fold(0.0, f32::max);
            let side = machinery.stay.map(|yaw| beyond(inside, yaw));
            rig.circle(inside, distance, side.or(behind), dt);
        }
        (View::Finale, Some(car)) => {
            let frame = car.framing();
            inside = car.position + Vec3::Y * frame.height * 0.7;
            let side = machinery.stay.map(|yaw| beyond(inside, yaw));
            rig.circle(inside, frame.distance * FINALE_STRETCH, side, dt);
        }
        (_, Some(car)) => {
            let pressed = |action| controls.single().is_ok_and(|a| grip.pressed(a, action));
            let own = !matches!(*view, View::Killer(_) | View::Spectate(_));
            let wish = Look {
                holding: own && (pressed(Action::FirePrimary) || pressed(Action::FireSecondary)),
                back: pressed(Action::LookBack),
                free: pressed(Action::Handbrake),
                patience: if look.by_stick {
                    STICK_PATIENCE
                } else {
                    MOUSE_PATIENCE
                },
            };
            rig.update(car, &wish, dt);
            aiming = own && (rig.chase < 0.5 || wish.holding);
            let middle = Vec3::Y * car.shell.spec().size.y * 0.5;
            inside = car.position + car.rotation * middle;
        }
        // Whoever we look at has just gone: the picture stays.
        (_, None) => {
            rig.cut = false;
            return;
        }
    }

    let parts = &mut *machinery;
    rig.pivot = world.clear_pivot(inside, rig.pivot);
    let circling = matches!(*view, View::Wreck | View::Finale);
    if circling {
        parts.find_room(world, &mut rig, dt);
    } else {
        parts.cramped = 0.0;
        parts.stay = None;
    }
    let (mut yaw, mut pitch, mut reach) = (rig.yaw, rig.pitch, rig.reach());
    if *view == View::Arrival {
        if rig.cut {
            parts.side = freer_side(world, &rig);
        }
        let flight = Flight::at(director.flight_left(), parts.side);
        yaw += flight.turn;
        pitch += flight.pitch;
        reach *= flight.stretch;
    }
    let car = subject.map(|s| landmarks(s.shell.spec(), s.position, s.rotation));
    let points = car.as_ref().map_or(std::slice::from_ref(&inside), |p| p);
    let arm = (rig.pivot, rig.arm(yaw, pitch), reach);
    let before = parts.boom.length;
    let back = parts.boom.update(world, points, arm, rig.cut, dt);
    // Past a post in one step: that is a new picture.
    rig.cut |= (parts.boom.length - before).abs() > NEW_PICTURE;
    let mut eye = rig.pivot + back * parts.boom.length;

    let followed = subject.map(|s| s.entity);
    let remains: Vec<(Transform, &'static ShellSpec)> = wrecks
        .iter()
        .filter(|(wreck, ..)| !wreck.flat)
        .map(|(_, at, model)| (as_it_stood(at, model.0.shell.spec()), model.0.shell.spec()))
        .collect();
    let others = cars
        .iter()
        .filter(|car| Some(car.0) != followed)
        .map(|car| (car.4, car.1.spec()))
        .chain(remains.iter().map(|(at, spec)| (at, *spec)));
    let over = over_cars(eye, others).min(LIFT_LIMIT);
    let shut_in = if circling || *view == View::Arrival {
        0.0
    } else {
        1.0 - smooth(SQUEEZED.0, SQUEEZED.1, parts.boom.length / reach.max(1.0))
    };
    let cut = rig.cut;
    let share = |rate| if cut { 1.0 } else { ease(rate, dt) };
    parts.squeeze += (shut_in - parts.squeeze) * share(SQUEEZE_RATE);
    let wish = over.max(SQUEEZE_RISE * parts.squeeze);
    let highest = wish.max(parts.lift);
    // The lens may touch the wall behind it. A sweep that begins there would end there.
    let free = if highest > 0.01 {
        world.leave(eye - back * SKIN, Vec3::Y, highest)
    } else {
        0.0
    };
    let rise = wish.min(free);
    parts.lift = (parts.lift + (rise - parts.lift) * share(LIFT_RATE)).min(free);
    rig.squeeze = parts.squeeze * (rise / SQUEEZE_RISE).min(1.0);
    eye.y += parts.lift;
    rig.eye = eye;
    parts.lens = Transform {
        translation: eye,
        rotation: rig.lens(yaw, pitch),
        ..default()
    };

    let car = eye.distance(subject.map_or(inside, |s| s.position));
    // A new picture starts further away than it has to: that is not a lack of room.
    let at_rest = subject.map_or(f32::MAX, |s| s.framing().distance);
    let scene = Scene {
        car,
        half_car: subject.map_or(4.0, |s| {
            let trailer = if s.trailer { TRAILER } else { 0.0 };
            s.shell.spec().size.z / 2.0 + trailer
        }),
        target: if aim.active { aim.distance + car } else { car },
        aiming,
        room: parts.boom.length / rig.reach().min(at_rest).max(1.0),
    };
    parts.optics.update(subject.as_ref(), &scene, rig.cut, dt);
}

/// The side of the car on which the flight from the front has more room: 1 is the left.
fn freer_side(world: Surroundings, rig: &CameraRig) -> f32 {
    let room = |side: f32| -> f32 {
        (1..=8)
            .map(|i| {
                let flight = Flight::at(i as f32 / 8.0, side);
                let along = rig.arm(rig.yaw + flight.turn, rig.pitch + flight.pitch);
                let length = rig.reach() * flight.stretch;
                world.free(rig.pivot, along, length) / length
            })
            .sum()
    };
    if room(1.0) >= room(-1.0) { 1.0 } else { -1.0 }
}

/// Shows it: the lens with shake, field of view and focus.
pub(super) fn place(
    view: Res<View>,
    prefs: Res<ControlPrefs>,
    picture: Res<RenderSettings>,
    rig: Res<CameraRig>,
    machinery: Res<Machinery>,
    mut camera: Query<
        (
            &Camera,
            &mut Transform,
            &mut Projection,
            &mut LensFocus,
            Option<&mut Upscaler>,
        ),
        With<GameCamera>,
    >,
) {
    if matches!(*view, View::Off | View::Free) {
        return;
    }
    let Ok((camera, mut lens, mut projection, mut focus, upscaler)) = camera.single_mut() else {
        return;
    };
    // The renderer blends every picture with the ones before. After a cut they show something else.
    if rig.cut
        && let Some(mut upscaler) = upscaler
    {
        upscaler.reset = true;
    }
    let (shift, twist) = machinery.shake.offset(prefs.shake);
    let still = machinery.lens;
    lens.translation = still.translation + still.rotation * shift;
    lens.rotation = still.rotation * twist;

    let size = camera
        .logical_viewport_size()
        .unwrap_or(Vec2::new(16.0, 9.0));
    let fov = machinery.optics.field_of_view(size.x / size.y.max(1.0));
    if let Projection::Perspective(lens) = &mut *projection
        && (lens.fov - fov).abs() > 1e-5
    {
        lens.fov = fov;
    }
    *focus = machinery.optics.focus(picture.lens_blur_driving);
}

#[cfg(test)]
mod tests {
    use super::super::boom::tests::world;
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use std::f32::consts::PI;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn remains_between_walls_are_seen_from_the_open_side() {
        let wall =
            |x: f32, z: f32, size: Vec2| (Vec3::new(x, 20.0, z), Vec3::new(size.x, 40.0, size.y));
        let long = Vec2::new(2.0, 60.0);
        // Open to the north. The camera begins in the south, with the third wall in its back.
        let mut app = world(&[
            wall(-7.0, 0.0, long),
            wall(7.0, 0.0, long),
            wall(0.0, 7.0, long.yx()),
        ]);
        let free = app
            .world_mut()
            .run_system_once(|space: Space| {
                let world = Surroundings { space: &space };
                let wreck = Vec3::Y * REMAINS_HEIGHT;
                let (mut parts, mut rig) = (Machinery::default(), CameraRig::default());
                rig.release();
                rig.circle(wreck, REMAINS_DISTANCE, None, DT);
                parts.find_room(world, &mut rig, DT);
                assert!(rig.cut && wrap(rig.yaw - PI).abs() < 0.01, "{}", rig.yaw);
                for _ in 0..240 {
                    let side = parts.stay.map(|yaw| beyond(wreck, yaw));
                    rig.circle(wreck, REMAINS_DISTANCE, side, DT);
                    parts.find_room(world, &mut rig, DT);
                    assert!(!rig.cut, "one cut is enough");
                }
                let back = orbit(rig.yaw, rig.pitch, 0.0);
                world.leave(rig.pivot, back, REMAINS_DISTANCE)
            })
            .unwrap();
        assert!(free > 0.8 * REMAINS_DISTANCE, "{free}");
    }

    #[test]
    fn a_wreck_on_its_roof_is_as_tall_as_on_its_wheels() {
        let spec = Shell::Brickhouse.spec();
        let turned = Quat::from_rotation_y(1.0) * Quat::from_rotation_z(PI);
        let at = Transform::from_xyz(3.0, spec.size.y, 5.0).with_rotation(turned);
        let there = as_it_stood(&at, spec);
        let ground = Vec3::new(3.0, 0.0, 5.0);
        assert!(there.translation.distance(ground) < 1e-3, "{there:?}");
        assert!((yaw_of(there.forward().into()) - 1.0).abs() < 1e-3);
    }
}

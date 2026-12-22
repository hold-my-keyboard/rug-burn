//! The house around the match: a garden behind the window, somebody mowing the lawn, the fan, the
//! alarm clock, footsteps upstairs. All of it is quiet; it is there when nobody shoots.

use super::bank::Bank;
use super::ears::Place;
use super::stage::{Hold, LoopKey, RoomSound, Shot, Stage};
use crate::state::AppState;
use arena_bedroom::plan;
use bevy::prelude::*;
use core_sim::prelude::*;
use sound_gen::bank::Sfx;
use sound_gen::dsp::{Rng, clamp01, lerp, smoothstep};
use sound_gen::live::{Controls, EngineControls, EngineId, Patch, TextureControls, TextureId};
use sound_gen::mix::Group;

/// Seconds between two things that happen in the house.
const HOUSE: (f32, f32) = (17.0, 48.0);
/// Seconds between two birds. Over the recorded garden, which has birds of its own, a few more keep its
/// loop from being noticed.
const BIRDS: (f32, f32) = (1.6, 6.5);
const EXTRA_BIRDS: (f32, f32) = (7.0, 22.0);
/// The neighbour mows for a while, then rests.
const MOWING: f32 = 46.0;
const RESTING: f32 = 24.0;

fn hum(key: RoomSound, id: TextureId, place: Place, reach: f32) -> Hold {
    let how = TextureControls {
        intensity: 1.0,
        pitch: 1.0,
    };
    let mut hold = Hold::new(
        LoopKey::Room(key),
        Patch::Texture(id),
        Controls::Texture(how),
        Group::Ambience,
        place,
    );
    hold.reach = reach;
    hold.priority = 1;
    hold.fade = 0.6;
    hold
}

/// What goes on all the time.
pub fn hums(
    time: Res<Time>,
    clock: Res<ArenaClock>,
    bank: Res<Bank>,
    volumes: Query<(Entity, &Volume, &GlobalTransform)>,
    pads: Query<(Entity, &Pickup, &GlobalTransform)>,
    ears: Res<super::ears::Ears>,
    mut stage: ResMut<Stage>,
) {
    let window = plan::WINDOW.center();
    let mut garden = hum(
        RoomSound::Garden,
        TextureId::Garden,
        Place::fixed(window),
        70.0,
    );
    // Birds are for the menu. Here is a war on.
    garden.level -= 6.0;
    stage.hold(garden);
    if !bank.has_loop("place/room") {
        // The recorded room has a mower in it already.
        let round = time.elapsed_secs() % (MOWING + RESTING);
        if round < MOWING {
            // Turning at the end of the lawn, and up and down with the grass.
            let grass = (0.31 * round).sin() * (0.83 * round).sin();
            let mut hold = Hold::new(
                LoopKey::Room(RoomSound::Mower),
                Patch::Engine(EngineId::Mower),
                Controls::Engine(EngineControls {
                    rpm: 0.72 + 0.08 * grass,
                    load: 0.55 - 0.3 * grass,
                    ..Default::default()
                }),
                Group::Ambience,
                Place::fixed(window + Vec3::new(140.0 * (0.12 * round).sin(), -60.0, -130.0)),
            );
            hold.level = -13.0;
            hold.reach = 60.0;
            hold.priority = 1;
            hold.fade = 2.0;
            stage.hold(hold);
        }
    }
    let alarm = plan::NIGHTSTAND
        .center()
        .with_y(plan::NIGHTSTAND.max.y + 4.0);
    stage.hold(hum(
        RoomSound::Clock,
        TextureId::Clock,
        Place::fixed(alarm),
        20.0,
    ));

    for (entity, volume, at) in &volumes {
        match volume.effect {
            VolumeEffect::Wind { sway, period, .. } => {
                // The fan stands where the wind begins and turns its head.
                let turn = sway * (std::f32::consts::TAU * clock.0 / period.max(0.1)).sin();
                let blows = at.rotation() * Quat::from_rotation_y(turn) * Vec3::NEG_Z;
                let point = at.translation() - at.rotation() * Vec3::NEG_Z * volume.half.z;
                let facing = blows.dot((ears.point - point).normalize_or_zero());
                let mut hold = hum(
                    RoomSound::Garden,
                    TextureId::DeskFan,
                    Place::fixed(point),
                    30.0,
                );
                hold.key = LoopKey::Thing(entity, 0);
                hold.controls = Controls::Texture(TextureControls {
                    intensity: lerp(0.72, 1.0, clamp01(facing)),
                    pitch: 1.0,
                });
                hold.priority = 2;
                stage.hold(hold);
            }
            VolumeEffect::Booster { .. } => {
                let mut hold = hum(
                    RoomSound::Garden,
                    TextureId::BoosterHum,
                    Place::fixed(at.translation()),
                    10.0,
                );
                hold.key = LoopKey::Thing(entity, 0);
                stage.hold(hold);
            }
            VolumeEffect::Drag { .. } => {}
        }
    }
    for (entity, pad, at) in &pads {
        if pad.cooldown <= 0.0 {
            let mut hold = hum(
                RoomSound::Garden,
                TextureId::PadHum,
                Place::fixed(at.translation() + Vec3::Y * 4.0),
                7.0,
            );
            hold.key = LoopKey::Thing(entity, 0);
            hold.priority = 0;
            stage.hold(hold);
        }
    }
}

/// Seconds until the house and the birds are heard again.
#[derive(Default)]
pub struct Waiting {
    house: f32,
    bird: f32,
    chance: Option<Rng>,
}

/// What happens now and then.
pub fn moments(
    time: Res<Time>,
    bank: Res<Bank>,
    mut waiting: Local<Waiting>,
    mut stage: ResMut<Stage>,
) {
    let Waiting {
        house,
        bird,
        chance,
    } = &mut *waiting;
    let rng = chance.get_or_insert_with(|| Rng::named("house", 0));
    let window = plan::WINDOW.center();
    *house -= time.delta_secs();
    if *house <= 0.0 {
        // The first time only sets the clock: nothing creaks at the very start of a match.
        let first = *house > -time.delta_secs() * 1.5 && *house <= -time.delta_secs() + 1e-6;
        *house = rng.range(HOUSE.0, HOUSE.1);
        if !first {
            let ceiling = Vec3::new(
                rng.range(-150.0, 150.0),
                plan::ROOM.max.y,
                rng.range(-150.0, 150.0),
            );
            let (sfx, point) = match rng.index(8) {
                0 | 1 => (Sfx::Dog, window),
                2 => (Sfx::HouseCar, window),
                3 => (Sfx::HouseKnock, plan::DOOR.center()),
                _ => (Sfx::HouseCreak, ceiling),
            };
            stage.play(Shot::new(sfx, Place::fixed(point)));
        }
    }
    *bird -= time.delta_secs();
    if *bird <= 0.0 {
        let wait = if bank.has_loop("place/garden") {
            EXTRA_BIRDS
        } else {
            BIRDS
        };
        *bird = rng.range(wait.0, wait.1);
        let tree = window
            + Vec3::new(
                rng.range(-60.0, 60.0),
                rng.range(-20.0, 40.0),
                rng.range(-80.0, -20.0),
            );
        let sfx = if rng.chance(0.12) {
            Sfx::Pigeon
        } else {
            Sfx::Bird
        };
        let near = smoothstep(-80.0, -20.0, tree.z - window.z);
        stage.play(Shot::new(sfx, Place::fixed(tree)).level(lerp(-6.0, 0.0, near)));
    }
}

/// Menu and garage: the same garden and room, from nowhere in particular. On the workbench stand a
/// lamp that buzzes and a clock.
pub fn behind_the_menu(app: Res<State<AppState>>, mut stage: ResMut<Stage>) {
    let house = [
        (
            RoomSound::Tone(TextureId::RoomTone),
            TextureId::RoomTone,
            -2.0,
        ),
        (RoomSound::Garden, TextureId::Garden, -10.0),
    ];
    let bench = [
        (RoomSound::Tone(TextureId::Lamp), TextureId::Lamp, 0.0),
        (RoomSound::Clock, TextureId::Clock, -4.0),
    ];
    let at_the_bench = *app.get() == AppState::Garage;
    let bench = bench.into_iter().filter(|_| at_the_bench);
    for (key, id, level) in house.into_iter().chain(bench) {
        let mut hold = hum(key, id, Place::Flat, 20.0);
        hold.level = level;
        hold.fade = 1.5;
        stage.hold(hold);
    }
}

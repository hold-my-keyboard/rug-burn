//! The same seed has to give the same match, or replays, bug reports and network play fall apart.

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bot_ai::BotPlugin;
use core_sim::prelude::*;
use std::time::Duration;

/// Where everybody is after some seconds of a match, bit by bit.
fn play(seed: u64, seconds: f32) -> Vec<(u8, [u32; 3], u32)> {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        bevy::state::app::StatesPlugin,
        PhysicsPlugins::default(),
        CoreSimPlugin,
        arena_bedroom::ArenaPlugin,
        BotPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ,
    )));
    app.finish();
    app.cleanup();
    for _ in 0..600 {
        app.update();
        if !app.world().resource::<ArenaInfo>().spawns.is_empty() {
            break;
        }
    }
    app.world_mut().write_message(StartMatch {
        config: MatchConfig { seed, ..default() },
        seats: Vec::new(),
    });
    for _ in 0..(seconds * TICK_HZ as f32) as u32 {
        app.update();
    }
    let mut cars = app.world_mut().query::<(&Vehicle, &Position, &Health)>();
    let mut places: Vec<_> = cars
        .iter(app.world())
        .map(|(vehicle, at, health)| {
            (
                vehicle.slot.0,
                at.0.to_array().map(f32::to_bits),
                health.current.to_bits(),
            )
        })
        .collect();
    places.sort_unstable();
    places
}

#[test]
fn the_same_seed_gives_the_same_match() {
    let first = play(7, 14.0);
    assert!(!first.is_empty());
    assert_eq!(first, play(7, 14.0));
    assert_ne!(first, play(8, 14.0));
}

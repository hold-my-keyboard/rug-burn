//! Parts of the room that move by themselves: the fan, the rollers of the boosters. The arena clock
//! drives them, so they stand the same way on every computer.

use crate::level::{Level, Motion, MoverDef};
use crate::scenes;
use bevy::prelude::*;
use core_sim::arena::ArenaClock;

/// Moves an entity around its home.
#[derive(Component, Clone, Copy, Debug)]
pub struct Mover {
    pub home: Transform,
    pub motion: Motion,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, turn);
}

fn turn(clock: Res<ArenaClock>, mut movers: Query<(&Mover, &mut Transform)>) {
    for (mover, mut at) in &mut movers {
        at.rotation = mover.home.rotation * mover.motion.turn(clock.0);
    }
}

/// Spawns everything that moves by itself and returns the entities, what carries before what is
/// carried.
pub fn spawn(commands: &mut Commands, level: &Level) -> Vec<Entity> {
    let mut out = Vec::new();
    for def in &level.movers {
        mount(commands, None, def, &mut out);
    }
    out
}

fn mount(commands: &mut Commands, on: Option<Entity>, def: &MoverDef, out: &mut Vec<Entity>) {
    let mover = Mover {
        home: def.home,
        motion: def.motion,
    };
    let mut entity = commands.spawn_scene(scenes::mover(def.name, mover));
    if let Some(on) = on {
        entity.insert(ChildOf(on));
    }
    let id = entity.id();
    out.push(id);
    if let Some(carried) = &def.carries {
        mount(commands, Some(id), carried, out);
    }
}

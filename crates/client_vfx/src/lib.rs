//! Sparks, smoke, fire, debris, skid marks, tracers. Reads [`FxCue`](core_sim::fx::FxCue)s and the
//! state of vehicles, and never changes the simulation.
//!
//! * [`cues`] turns one-shot cues into recipes from [`weapons`], [`impacts`], [`blasts`], [`world`].
//! * [`shots`] follows things that fly, [`cars`] everything that drives: [`wheels`], [`engine`],
//!   [`torch`], [`harm`], [`tracks`]. [`scrapes`] watches bodies grind along the world.
//! * [`debris`], [`remains`] of props and [`casings`] are solid things that fly and come to rest,
//!   [`puddles`] lie there. [`cable`] is the line of the Skiff's claw.
//! * [`room`] is what goes on by itself: dust in the sun, wind, pads, the capture zone.
//! * [`kit`] is what recipes are made with: particles from `render_rt::particles`, a pool of
//!   [`lights`], [`dice`], and a look at the surroundings (floor, sun, roof).
//! * [`demo`] plays every cue on a stage: `--scene viewer --model vfx` (or `vfx:cannon`).

mod blasts;
mod cable;
mod cars;
mod casings;
mod cues;
mod debris;
mod demo;
mod dice;
mod engine;
mod harm;
mod impacts;
mod kit;
mod lights;
mod palette;
mod puddles;
mod remains;
mod room;
mod scrapes;
mod shots;
mod torch;
mod tracks;
mod weapons;
mod wheels;
mod world;

use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.init_resource::<kit::FxDice>()
        .add_plugins((
            lights::plugin,
            demo::plugin,
            cable::plugin,
            casings::plugin,
            debris::plugin,
            puddles::plugin,
            remains::plugin,
            room::plugin,
        ))
        .add_systems(
            PostUpdate,
            (
                cues::play,
                shots::trails,
                cars::follow,
                harm::smoulder,
                scrapes::grind,
            )
                .chain()
                .before(lights::shine)
                .before(TransformSystems::Propagate),
        );
}

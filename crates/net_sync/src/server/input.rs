//! From the packets of a driver to the [`DriveInput`] of their car.

use super::mirror::Mirror;
use crate::protocol::input::{DriveCmd, allowed};
use crate::traffic::Traffic;
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::input::native::prelude::{ActionState, NativeBuffer, NativeStateSequence};
use lightyear::prelude::input::server::{InputValidationAppExt, authorize_controlled_targets};
use lightyear::prelude::*;

/// Nothing heard from a driver for so many ticks, half a second: the car rolls out instead of racing
/// on until the connection is given up.
const SILENCE: i32 = 30;

/// Hands every remote driver's wish for this tick to the car. Lightyear has already picked the
/// input that was meant for this tick, or repeated the last one if it got lost.
fn drive(
    tick: Res<LocalTimeline>,
    state: Res<MatchState>,
    drivers: Query<(
        &Mirror,
        &ActionState<DriveCmd>,
        Option<&NativeBuffer<DriveCmd>>,
    )>,
    mut cars: Query<&mut DriveInput>,
    mut links: Query<&mut Traffic>,
) {
    let now = tick.tick().0;
    for (mirror, wish, heard) in &drivers {
        let Some(link) = mirror.owner else {
            continue;
        };
        let Ok(mut input) = cars.get_mut(mirror.of) else {
            continue;
        };
        let last = heard.and_then(|h| h.last_remote_tick);
        let behind = last.map_or(0, |last| now.wrapping_sub(last.0) as i32);
        if behind > 0
            && let Ok(mut traffic) = links.get_mut(link)
        {
            traffic.guessed += 1;
        }
        *input = if behind > SILENCE {
            DriveInput::default()
        } else {
            allowed(wish.0.into(), state.phase)
        };
    }
}

pub(super) fn plugin(app: &mut App) {
    // Input for a car that somebody else drives is dropped before anything looks at it.
    app.add_input_validator(authorize_controlled_targets::<NativeStateSequence<DriveCmd>>)
        .add_systems(
            FixedUpdate,
            drive.in_set(SimSet::Input).run_if(super::serving),
        );
}

//! What the music tells the rest of the client, and what the garage asks of it.

use bevy::prelude::*;
use core_sim::prelude::VehicleClass;
use sound_files::{Timeline, TimelineSnapshot};
use std::sync::Arc;

/// Which vehicle class's theme the garage requests while in [`AppState::Garage`](crate::state::AppState::Garage).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GarageClass(pub Option<VehicleClass>);

/// Real-time playback & timeline state of the garage song currently coming out of the mixer.
#[derive(Resource, Clone, Debug, Default)]
pub struct GaragePlayback {
    pub active: bool,
    pub class: Option<VehicleClass>,
    pub position_secs: f64,
    pub position_frames: u64,
    pub duration_secs: f64,
    pub timeline: Option<Arc<Timeline>>,
    pub snapshot: Option<TimelineSnapshot>,
}

/// How many bars the title song has that comes with the game.
pub const TITLE_BARS: f32 = 96.0;

/// Which bar of the title song is heard, counted from 0. `None` while there is something else to hear, also a title song
/// of another length: the picture of the title screen is cut to this one.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct TitleBar(pub Option<f32>);

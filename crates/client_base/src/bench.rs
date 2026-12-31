//! What the workbench of the garage tells the rest of the client.

use crate::parts::Slot;
use bevy::prelude::*;

/// Things that happen on the bench: for sounds, and for the parts that drop onto the car.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// A new part is on its way down.
    PartDropped(Slot),
    /// It hit the car.
    PartLanded(Slot),
    /// This part does not go there.
    Rejected,
    /// A colour, a finish or stripes went on.
    Painted,
    /// A sticker went on.
    Stuck,
    /// A build went onto the shelf.
    Saved,
    /// A build went into the bin.
    Deleted,
}

/// The platter. The car is its child.
#[derive(Component)]
pub struct Turntable;

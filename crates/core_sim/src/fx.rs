//! One-shot things that happened, for eyes and ears.
//!
//! The simulation writes [`FxCue`]s and never reads them. Particles, sound, camera shake, debris and
//! the kill feed read them and never change the simulation. The server forwards them to clients,
//! which write them into the same message queue, so presentation code does not know the difference.

use crate::arena::PropKind;
use crate::combat::{DamageSource, PartId};
use crate::pickups::PickupKind;
use crate::surface::GroundSurface;
use crate::vehicle::SlotId;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Message, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FxCue {
    /// A weapon went off.
    Fired {
        slot: SlotId,
        weapon: DamageSource,
        muzzle: Vec3,
        direction: Vec3,
    },
    /// Path of an instant shot.
    Tracer {
        weapon: DamageSource,
        from: Vec3,
        to: Vec3,
    },
    /// A shot hit something.
    Impact {
        weapon: DamageSource,
        point: Vec3,
        normal: Vec3,
        material: HitMaterial,
    },
    Explosion {
        source: DamageSource,
        point: Vec3,
        radius: f32,
    },
    EmpPulse {
        slot: SlotId,
        point: Vec3,
        radius: f32,
    },
    /// Two bodies met hard. `strength` is the contact impulse; `b` is empty for scenery.
    Ram {
        a: SlotId,
        b: Option<SlotId>,
        point: Vec3,
        normal: Vec3,
        strength: f32,
    },
    Crushed {
        victim: SlotId,
        by: Option<SlotId>,
        point: Vec3,
    },
    /// A part came off and should fly as debris.
    PartLost {
        slot: SlotId,
        part: PartId,
        point: Vec3,
        velocity: Vec3,
    },
    /// Destroyed. Also feeds the kill feed.
    Wrecked {
        slot: SlotId,
        by: Option<SlotId>,
        source: DamageSource,
        point: Vec3,
    },
    /// `slot` helped to wreck `victim` without landing the last hit. Follows the `Wrecked` of the
    /// victim in the same tick. Feeds the kill feed.
    Assist {
        slot: SlotId,
        victim: SlotId,
    },
    Spawned {
        slot: SlotId,
        point: Vec3,
    },
    /// The same car in a new place: back on the course after a fall, or lifted out of a corner it was
    /// stuck in. Cameras should cut and trails should break.
    PutBack {
        slot: SlotId,
        from: Vec3,
        point: Vec3,
    },
    /// Wheels back on the ground after a jump. `speed` is the downward speed.
    Landed {
        slot: SlotId,
        point: Vec3,
        speed: f32,
    },
    PickedUp {
        slot: SlotId,
        kind: PickupKind,
        point: Vec3,
    },
    /// Turned over in the air and landed on the wheels.
    Trick {
        slot: SlotId,
        /// Whole flips and rolls.
        turns: u8,
        point: Vec3,
    },
    /// Went over a booster pad.
    Boosted {
        slot: SlotId,
        point: Vec3,
    },
    TirePopped {
        slot: SlotId,
        wheel: u8,
        point: Vec3,
    },
    /// A destructible prop broke.
    PropBroken {
        kind: PropKind,
        point: Vec3,
        direction: Vec3,
    },
    /// Damage landed on a vehicle, after armour. Feeds hit markers, the damage direction
    /// indicator, assists and the match statistics. Burning ticks arrive here too, ten per second.
    Hit {
        victim: SlotId,
        by: Option<SlotId>,
        source: DamageSource,
        amount: f32,
        point: Vec3,
        part: PartId,
        killed: bool,
    },
    /// A vehicle caught fire.
    Ignited {
        slot: SlotId,
        by: Option<SlotId>,
        point: Vec3,
    },
    /// A missile seeker locked on. Tells the shooter, and warns the target.
    LockOn {
        by: SlotId,
        target: SlotId,
    },
    /// A mine finished arming.
    MineArmed {
        point: Vec3,
    },
    /// One beep of a mine's fuse.
    MineBeep {
        point: Vec3,
    },
    /// Glue or oil hit the ground and left a puddle.
    PatchLaid {
        surface: GroundSurface,
        point: Vec3,
        radius: f32,
    },
    /// An oil puddle caught fire.
    PatchIgnited {
        point: Vec3,
        radius: f32,
    },
    /// A trailer was dropped and now shoots on its own.
    SentryDropped {
        owner: SlotId,
        point: Vec3,
    },
    /// A pickup pad has its item back.
    PickupReady {
        kind: PickupKind,
        point: Vec3,
    },
    /// A loader worked its fork (Forkful) or its claw (Skiff). `point` is where the cargo is.
    Tool {
        slot: SlotId,
        act: ToolAct,
        point: Vec3,
    },
    Announce(Announcement),
}

/// What a loader did with its tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub enum ToolAct {
    /// The fork swings up, or the claw shoots out and bites into nothing.
    Swing,
    Grab,
    Throw,
    /// Put down, slipped off, or the line was let go.
    LetGo,
}

/// What a shot landed on, for sparks, splinters and sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub enum HitMaterial {
    /// Furniture and floor.
    #[default]
    Hard,
    Soft,
    Plastic,
    Vehicle,
}

/// Match events for the announcer line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub enum Announcement {
    Countdown(u8),
    Go,
    FirstWreck {
        by: SlotId,
    },
    Streak {
        by: SlotId,
        count: u8,
    },
    LeadTaken {
        by: SlotId,
    },
    /// The capture zone is about to move, see `MatchState::zone_clock` and `next_zone`.
    ZoneMoving,
    /// A team took the zone. Only in the team variant.
    ZoneTaken {
        team: u8,
    },
    /// A racer starts another lap: 2 is the second one. Said for everybody, so a client shows its own
    /// driver's in full and the others' at most in the feed.
    Lap {
        by: SlotId,
        lap: u8,
    },
    /// Instead of `Lap` when the lap that begins is the last one. Also said for everybody.
    FinalLap {
        by: SlotId,
    },
    /// In Team Demolition wrecks pay double from here on.
    OneMinuteLeft,
    MatchOver {
        winner: Option<SlotId>,
        team: Option<u8>,
    },
    /// Time is up and the front runners are level: the next one to pull ahead wins.
    SuddenDeath,
    /// The capture zone has moved to this spot (index into the arena's zones).
    ZoneMoved {
        spot: u8,
    },
    /// Somebody took the zone. Not in the team variant.
    ZoneCaptured {
        by: SlotId,
    },
    /// The lead changed hands in a team match.
    TeamLeadTaken {
        team: u8,
    },
    /// Somebody with a streak was wrecked.
    StreakEnded {
        of: SlotId,
        by: Option<SlotId>,
        count: u8,
    },
    /// The fastest lap of the race so far. Not called for the first lap.
    FastestLap {
        by: SlotId,
    },
    /// Crossed the finish line. Place 1 starts the last countdown for everybody else.
    Finished {
        by: SlotId,
        place: u8,
    },
    /// A person took this seat over from a bot, or a new one.
    Joined {
        slot: SlotId,
    },
    /// The person in this seat left. `Combatant::name` is the bot's by now.
    Left {
        slot: SlotId,
    },
}

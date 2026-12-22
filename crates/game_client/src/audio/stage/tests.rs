//! The stage alone: no room, no sound card, no recordings.

use super::places::{MOST_ALIKE, MOST_LOOPS, MOST_MOTORS, MOST_ROOM};
use super::*;
use crate::audio::ears::NEAR;
use core_sim::prelude::SlotId;
use sound_gen::live::{EngineControls, EngineId, TextureControls, TextureId};
use sound_gen::mix::{Mixer, channel};

const TICK: f32 = 1.0 / 60.0;

/// The fan, this far away.
fn fan(distance: f32) -> Hold {
    Hold::new(
        LoopKey::Room(RoomSound::Garden),
        Patch::Texture(TextureId::DeskFan),
        Controls::Texture(TextureControls {
            intensity: 1.0,
            pitch: 1.0,
        }),
        Group::Ambience,
        Place::fixed(Vec3::new(0.0, 0.0, -distance)),
    )
}

/// How often the fan is started in this many seconds, with so much furniture in front of it.
fn starts(distance: f32, blocked: f32, seconds: f32) -> u32 {
    let (handle, _feed) = channel();
    let mut stage = Stage::new(handle);
    stage.tally = Some(Tally::default());
    let (ears, bank) = (Ears::default(), Bank::empty());
    for _ in 0..(seconds / TICK) as u32 {
        stage.hold(fan(distance));
        stage.settle(&ears, &bank, TICK, &mut |_| blocked);
    }
    let tally = stage.tally.unwrap_or_default();
    tally.loops.values().sum()
}

/// A distance at which a sound is just loud enough when nothing stands in the way.
fn far() -> f32 {
    0.8 * NEAR / db(TOO_FAR)
}

#[test]
fn a_sound_that_furniture_makes_too_quiet_never_starts() {
    assert_eq!(starts(far(), 1.0, 5.0), 0);
}

#[test]
fn a_sound_that_goes_on_is_started_once() {
    assert_eq!(starts(far(), 0.0, 5.0), 1);
    assert_eq!(starts(60.0, 1.0, 5.0), 1);
}

/// The motor of something in this seat, this far away.
fn motor(group: Group, seat: u8, distance: f32) -> Hold {
    let mut hold = Hold::new(
        LoopKey::Car(SlotId(seat), CarSound::Engine),
        Patch::Engine(EngineId::MuscleV8),
        Controls::Engine(EngineControls::default()),
        group,
        Place::fixed(Vec3::new(distance, 0.0, 0.0)),
    );
    hold.priority = 4;
    hold
}

/// Thirty of them circle, so each is the farthest at times. Gives how many were started in ten
/// seconds, and how many played at most.
fn crowd(group: Group) -> (u32, usize) {
    let (handle, feed) = channel();
    // Somebody has to read the commands, or the queue is full after a second.
    let mut mixer = Mixer::new(48_000.0, Some(feed));
    let mut stage = Stage::new(handle);
    stage.tally = Some(Tally::default());
    let (ears, bank) = (Ears::default(), Bank::empty());
    let mut most = 0;
    for frame in 0..600 {
        for seat in 0..30 {
            let angle = frame as f32 * 0.05 + f32::from(seat);
            stage.hold(motor(group, seat, 60.0 + 12.0 * angle.sin()));
        }
        stage.hold(fan(150.0));
        stage.settle(&ears, &bank, TICK, &mut |_| 0.0);
        mixer.render(&mut [[0.0; 2]; 16]);
        most = most.max(stage.held.len());
        // The room is heard all the time, whatever the others do.
        assert!(stage.held.contains_key(&fan(150.0).key));
    }
    let started = stage.tally.unwrap_or_default().loops.values().sum();
    (started, most)
}

#[test]
fn a_crowd_does_not_switch_anything_on_and_off() {
    let (started, most) = crowd(Group::Sfx);
    assert!(most <= MOST_LOOPS + MOST_ROOM);
    assert_eq!(started as usize, MOST_LOOPS + 1);
}

#[test]
fn only_a_few_rivals_are_heard_and_always_the_same_ones() {
    let (started, most) = crowd(Group::Cars);
    assert_eq!((started as usize, most), (MOST_MOTORS + 1, MOST_MOTORS + 1));
}

#[test]
fn many_of_the_same_texture_are_a_few() {
    let scrape = |seat: u8| Hold {
        key: LoopKey::Car(SlotId(seat), CarSound::Scrape),
        patch: Patch::Texture(TextureId::Scrape),
        group: Group::Sfx,
        ..fan(30.0 + f32::from(seat))
    };
    let (handle, _feed) = channel();
    let mut stage = Stage::new(handle);
    for seat in 0..10 {
        stage.hold(scrape(seat));
    }
    stage.settle(&Ears::default(), &Bank::empty(), TICK, &mut |_| 0.0);
    assert_eq!(stage.held.len(), MOST_ALIKE);
    // The nearest ones.
    assert!((0..4).all(|seat| stage.held.contains_key(&scrape(seat).key)));
}

#[test]
fn a_hum_across_the_room_gets_no_voice() {
    let pad = Hold {
        patch: Patch::Texture(TextureId::PadHum),
        ..fan(0.0)
    };
    // It is as loud as in its table up to a distance of 7 units.
    assert!(worth_a_voice(&pad, to_db(7.0 / 40.0)));
    assert!(!worth_a_voice(&pad, to_db(7.0 / 200.0)));
}

#[test]
fn a_sound_nobody_asks_for_any_more_is_let_go() {
    let (handle, _feed) = channel();
    let mut stage = Stage::new(handle);
    let (ears, bank) = (Ears::default(), Bank::empty());
    stage.hold(fan(40.0));
    stage.settle(&ears, &bank, TICK, &mut |_| 0.0);
    assert_eq!(stage.held.len(), 1);
    stage.settle(&ears, &bank, TICK, &mut |_| 0.0);
    assert!(stage.held.is_empty());
}

/// A wrench runs down two nuts, one after the other, and all of it is asked for in one frame.
#[test]
fn the_same_sound_is_an_echo_only_at_the_same_moment() {
    let (handle, _feed) = channel();
    let mut stage = Stage::new(handle);
    let voice = stage.new_voice();
    stage.playing.push(Playing {
        voice,
        sfx: Sfx::Ratchet,
        started: 0.0,
        due: 0.17,
        ends: 0.9,
        point: None,
        score: 0.0,
    });
    assert!(stage.is_echo(Sfx::Ratchet, 0.2, 0.0, None));
    assert!(!stage.is_echo(Sfx::Ratchet, 0.62, 0.0, None));
    assert!(!stage.is_echo(Sfx::PartOn, 0.2, 0.0, None));
    assert!(!stage.is_echo(Sfx::Ratchet, 0.2, 10.0, None), "much louder");
}

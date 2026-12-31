//! Effects from the server, shown at the right moment and only once.
//!
//! Everybody else is shown a little in the past, so an effect waits until the picture has reached
//! the tick it happened in. What concerns our own car is shown at once, because our own car is not
//! in the past. And what our own trigger does was shown when it was pulled, so the server's news about
//! that is dropped.

use super::connect::Session;
use super::{Show, joined};
use crate::protocol::cues::decode_batch;
use crate::protocol::messages::CueBatch;
use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// A cue is never held back for longer than this many ticks.
const LONGEST_WAIT: i32 = 60;
/// Our own weapon was shown here if this app fired it itself so many seconds ago or less.
const FIRED_HERE: f32 = 2.0;
/// More cues than this are not worth keeping. Nobody could see them all.
const MOST_WAITING: usize = 2000;

#[derive(Resource, Default)]
struct Waiting {
    cues: Vec<(u32, FxCue)>,
    /// What our trigger has shown in this app itself, and when.
    fired_here: Vec<(Trigger, f32)>,
    /// Reads what the simulation of this app writes.
    local: MessageCursor<FxCue>,
}

/// What a trigger shows at once, before the server knows of it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Trigger {
    Shot(DamageSource),
    /// The flash around an EMP coil.
    Pulse,
    /// A trailer comes off its hitch.
    Trailer,
}

/// Whose trigger caused a cue, and what it was.
fn trigger_of(cue: &FxCue) -> Option<(SlotId, Trigger)> {
    match cue {
        FxCue::Fired { slot, weapon, .. } => Some((*slot, Trigger::Shot(*weapon))),
        FxCue::EmpPulse { slot, .. } => Some((*slot, Trigger::Pulse)),
        FxCue::SentryDropped { owner, .. } => Some((*owner, Trigger::Trailer)),
        _ => None,
    }
}

/// Whether a cue is about our own car.
fn concerns(cue: &FxCue, us: SlotId) -> bool {
    match cue {
        FxCue::Fired { slot, .. }
        | FxCue::EmpPulse { slot, .. }
        | FxCue::PartLost { slot, .. }
        | FxCue::Spawned { slot, .. }
        | FxCue::PutBack { slot, .. }
        | FxCue::Landed { slot, .. }
        | FxCue::PickedUp { slot, .. }
        | FxCue::Boosted { slot, .. }
        | FxCue::Trick { slot, .. }
        | FxCue::TirePopped { slot, .. }
        | FxCue::Ignited { slot, .. }
        | FxCue::Tool { slot, .. }
        | FxCue::Assist { slot, .. } => *slot == us,
        FxCue::Wrecked { slot, by, .. } => *slot == us || *by == Some(us),
        FxCue::Hit { victim, by, .. } => *victim == us || *by == Some(us),
        FxCue::Crushed { victim, by, .. } => *victim == us || *by == Some(us),
        FxCue::Ram { a, b, .. } => *a == us || *b == Some(us),
        FxCue::LockOn { by, target } => *by == us || *target == us,
        FxCue::SentryDropped { owner, .. } => *owner == us,
        FxCue::Announce(_) => true,
        _ => false,
    }
}

/// Leaves out what our trigger has already shown: the shot with the tracers and impacts that follow it
/// in the same tick, the flash of the coil, the trailer.
fn without_own_shots(
    cues: Vec<FxCue>,
    us: Option<SlotId>,
    fired_here: &[(Trigger, f32)],
) -> Vec<FxCue> {
    let mut own: Option<DamageSource> = None;
    cues.into_iter()
        .filter(|cue| {
            if let FxCue::Tracer { weapon, .. } | FxCue::Impact { weapon, .. } = cue {
                return own != Some(*weapon);
            }
            let shown = trigger_of(cue).filter(|(slot, trigger)| {
                Some(*slot) == us && fired_here.iter().any(|(t, _)| t == trigger)
            });
            own = match shown {
                Some((_, Trigger::Shot(weapon))) => Some(weapon),
                _ => None,
            };
            shown.is_none()
        })
        .collect()
}

fn receive(
    mut links: Query<&mut MessageReceiver<CueBatch>>,
    session: Option<Res<Session>>,
    mut waiting: ResMut<Waiting>,
) {
    let us = session.and_then(|s| s.slot());
    let waiting = &mut *waiting;
    for mut link in &mut links {
        for batch in link.receive() {
            let cues = without_own_shots(decode_batch(&batch.bytes), us, &waiting.fired_here);
            waiting
                .cues
                .extend(cues.into_iter().map(|cue| (batch.tick, cue)));
        }
    }
    let excess = waiting.cues.len().saturating_sub(MOST_WAITING);
    waiting.cues.drain(..excess);
}

/// Our own shots of this frame, fired by the simulation of this app.
fn note_local_shots(
    time: Res<Time<Real>>,
    session: Option<Res<Session>>,
    cues: Res<Messages<FxCue>>,
    mut waiting: ResMut<Waiting>,
) {
    let us = session.and_then(|s| s.slot());
    let now = time.elapsed_secs();
    let waiting = &mut *waiting;
    for cue in waiting.local.read(&cues) {
        if let Some((slot, trigger)) = trigger_of(cue)
            && Some(slot) == us
        {
            match waiting.fired_here.iter_mut().find(|(t, _)| *t == trigger) {
                Some((_, when)) => *when = now,
                None => waiting.fired_here.push((trigger, now)),
            }
        }
    }
    waiting
        .fired_here
        .retain(|(_, when)| now - when < FIRED_HERE);
}

fn release(
    view: Res<InterpolationTimeline>,
    session: Option<Res<Session>>,
    mut waiting: ResMut<Waiting>,
    mut cues: ResMut<Messages<FxCue>>,
) {
    let us = session.and_then(|s| s.slot());
    let shown = view.now().tick().0;
    let synced = view.is_synced();
    let waiting = &mut *waiting;
    waiting.cues.retain(|(tick, cue)| {
        let ahead = tick.wrapping_sub(shown) as i32;
        let due =
            !synced || ahead <= 0 || ahead > LONGEST_WAIT || us.is_some_and(|us| concerns(cue, us));
        if due {
            cues.write(*cue);
        }
        !due
    });
    // These are not our own shots.
    waiting.local.clear(&cues);
}

fn forget(mut waiting: ResMut<Waiting>) {
    if !waiting.cues.is_empty() || !waiting.fired_here.is_empty() {
        waiting.cues.clear();
        waiting.fired_here.clear();
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Waiting>()
        .add_systems(PreUpdate, receive.after(super::Converse).run_if(joined))
        .add_systems(
            Update,
            (
                (note_local_shots, release).chain().in_set(Show::Follow),
                forget.run_if(not(joined)),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAILS: DamageSource = DamageSource::Primary(PrimaryWeapon::NailGatling);

    fn shot(slot: u8) -> [FxCue; 3] {
        [
            FxCue::Fired {
                slot: SlotId(slot),
                weapon: NAILS,
                muzzle: Vec3::ZERO,
                direction: Vec3::X,
            },
            FxCue::Tracer {
                weapon: NAILS,
                from: Vec3::ZERO,
                to: Vec3::X * f32::from(slot),
            },
            FxCue::Impact {
                weapon: NAILS,
                point: Vec3::X * f32::from(slot),
                normal: Vec3::Y,
                material: HitMaterial::Hard,
            },
        ]
    }

    #[test]
    fn our_own_shots_are_shown_once() {
        let wreck = FxCue::Wrecked {
            slot: SlotId(2),
            by: Some(SlotId(1)),
            source: NAILS,
            point: Vec3::ZERO,
        };
        let cues: Vec<FxCue> = shot(0)
            .into_iter()
            .chain(shot(1))
            .chain(shot(2))
            .chain([wreck])
            .collect();
        let us = Some(SlotId(1));
        let here = [(Trigger::Shot(NAILS), 0.0)];
        let left = without_own_shots(cues.clone(), us, &here);
        let expected: Vec<FxCue> = shot(0).into_iter().chain(shot(2)).chain([wreck]).collect();
        assert_eq!(left, expected);
        // This app has not fired anything itself: then the server's news is all there is.
        assert_eq!(without_own_shots(cues.clone(), us, &[]), cues);
        assert_eq!(without_own_shots(cues.clone(), None, &here), cues);
    }

    #[test]
    fn our_own_pulse_and_trailer_are_shown_once() {
        let pulse = |slot: u8| FxCue::EmpPulse {
            slot: SlotId(slot),
            point: Vec3::ZERO,
            radius: 30.0,
        };
        let trailer = |owner: u8| FxCue::SentryDropped {
            owner: SlotId(owner),
            point: Vec3::ZERO,
        };
        let us = Some(SlotId(1));
        let cues = vec![pulse(1), pulse(2), trailer(1), trailer(2)];
        let here = [(Trigger::Pulse, 0.0), (Trigger::Trailer, 0.0)];
        let left = without_own_shots(cues.clone(), us, &here);
        assert_eq!(left, [pulse(2), trailer(2)]);
        // The server's news about a trailer that this app did not drop is all there is.
        let left = without_own_shots(cues, us, &here[..1]);
        assert_eq!(left, [pulse(2), trailer(1), trailer(2)]);
    }

    #[test]
    fn what_happens_to_us_is_ours() {
        let us = SlotId(1);
        let [ours, tracer, _] = shot(1);
        assert!(concerns(&ours, us) && !concerns(&shot(2)[0], us) && !concerns(&tracer, us));
        assert!(concerns(&FxCue::Announce(Announcement::Go), us));
    }
}

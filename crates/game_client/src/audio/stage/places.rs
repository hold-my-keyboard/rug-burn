//! Which of the continuous sounds get a voice.
//!
//! With twelve cars there are always more than fit. Whoever stands at the end of the queue must not be
//! switched on and off in turn with the next one, so what plays has an advantage, and the room has
//! places of its own: a fight at the window does not silence the garden.

use super::Hold;
use crate::audio::ears::Heard;
use bevy::platform::collections::HashMap;
use sound_gen::live::Patch;
use sound_gen::mix::Group;

/// Most continuous sounds of cars, weapons and things at once.
pub const MOST_LOOPS: usize = 21;
/// Most continuous sounds of the room at once: the air, the garden, the clock, the fan, a pad.
pub const MOST_ROOM: usize = 5;
/// Most of the same texture at once. The fifth body that scrapes along something adds nothing.
pub const MOST_ALIKE: usize = 4;
/// Quieter than this at the ears, in dB relative to its own table level, a sound is not worth a
/// voice.
pub const TOO_FAR: f32 = -34.0;
/// The same for what really arrives, in dB: nobody hears a pad hum from the other side of the bed.
const UNHEARD: f32 = -56.0;
/// Advantage in dB of a sound that plays over one that wants its place: a whole step of priority.
pub const KEEP: f32 = 6.0;

/// Somebody who wants a voice: what, how it arrives, and how much it matters.
pub type Candidate = (Hold, Heard, f32);

/// Whether a sound that arrives `near` dB below its table level can be heard at all.
pub fn worth_a_voice(hold: &Hold, near: f32) -> bool {
    near > TOO_FAR && near + hold.level + hold.patch.loudness() > UNHEARD
}

/// The ones that are heard, most important first.
pub fn seated(mut wanted: Vec<Candidate>) -> Vec<Candidate> {
    wanted.sort_by(|a, b| b.2.total_cmp(&a.2));
    let (mut room, mut things) = (0, 0);
    let mut alike: HashMap<Patch, usize> = HashMap::default();
    wanted.retain(|(hold, ..)| {
        let (taken, most) = if hold.group == Group::Ambience {
            (&mut room, MOST_ROOM)
        } else {
            (&mut things, MOST_LOOPS)
        };
        if *taken >= most {
            return false;
        }
        if matches!(hold.patch, Patch::Texture(_)) {
            let same = alike.entry(hold.patch).or_default();
            if *same >= MOST_ALIKE {
                return false;
            }
            *same += 1;
        }
        *taken += 1;
        true
    });
    wanted
}

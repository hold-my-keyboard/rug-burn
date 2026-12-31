//! The sound machine of the game: it plays recordings ([`live`], [`bank`]) and mixes them ([`mix`]). Nothing that you hear
//! is computed here, only bent, filtered and balanced ([`dsp`]).
//!
//! It knows nothing about the game, about Bevy or about the sound card. The same code makes the
//! sounds for the game, for the tests, and for `examples/lab.rs`, which mixes scripted scenes into
//! WAV files so they can be measured: whoever works on this computer must not hear them.
//!
//! * [`live`]: recordings that follow what a car does: engines, tyres, tank tracks, fire, wind.
//! * [`bank`]: the table of all short sounds with their loudness and importance.
//! * [`mix`]: voices, groups, ducking, the room, the limiter.

pub mod bank;
pub mod dsp;
pub mod live;
pub mod mix;
pub mod wav;

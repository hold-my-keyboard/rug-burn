//! Signal processing: [`live`] runs on the audio thread, the rest makes sounds ahead of time into
//! plain `f32` buffers at [`SR`].

pub mod buf;
pub mod delay;
pub mod env;
pub mod filter;
pub mod live;
pub mod loudness;
pub mod rng;

pub use rng::Rng;

/// Sample rate of everything the synthesisers make. The mixer converts to the device rate.
pub const SR: f32 = 48_000.0;
/// Full turn in radians.
pub const TAU: f32 = std::f32::consts::TAU;

/// Number of samples in a time.
pub fn secs(seconds: f32) -> usize {
    (seconds.max(0.0) * SR).round() as usize
}

/// Amplitude of a level in decibels.
pub fn db(level: f32) -> f32 {
    10f32.powf(level / 20.0)
}

/// Level in decibels of an amplitude, floored at -120.
pub fn to_db(amplitude: f32) -> f32 {
    20.0 * amplitude.abs().max(1e-6).log10()
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// 0 below `edge0`, 1 above `edge1`, smooth in between.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = clamp01((x - edge0) / (edge1 - edge0).max(1e-9));
    t * t * (3.0 - 2.0 * t)
}

/// Where `x` lies between `a` and `b`, clamped to 0..1.
pub fn inverse_lerp(a: f32, b: f32, x: f32) -> f32 {
    clamp01((x - a) / (b - a).max(1e-9))
}

/// Playback speed ratio for a number of semitones.
pub fn semitones(n: f32) -> f32 {
    2f32.powf(n / 12.0)
}

/// Frequency of a MIDI note number.
pub fn midi_hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

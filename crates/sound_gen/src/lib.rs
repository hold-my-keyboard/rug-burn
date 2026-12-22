//! The sound machine of the game: synthesis ([`dsp`], [`live`], [`bank`]) and the mixer ([`mix`]).
//!
//! It knows nothing about the game, about Bevy or about the sound card. The same code makes the
//! sounds for the game, for the tests, and for `examples/lab.rs`, which mixes scripted scenes into
//! WAV files so they can be measured: whoever works on this computer must not hear them.
//!
//! * [`live`]: instruments that play in real time and follow what a car does: engines, tyres, tank
//!   tracks, fire, wind.
//! * [`bank`]: the table of all short sounds with their loudness and importance, and their recipes.
//! * [`mix`]: voices, groups, ducking, the room, the limiter.

pub mod bank;
pub mod dsp;
pub mod live;
pub mod mix;
pub mod wav;

/// Changes whenever a recipe does, so that nobody hears an old sound from the cache.
pub const RECIPES: u64 = {
    const SOURCES: [&[u8]; 23] = [
        include_bytes!("bank/mod.rs"),
        include_bytes!("bank/kit.rs"),
        include_bytes!("bank/blasts.rs"),
        include_bytes!("bank/knocks.rs"),
        include_bytes!("bank/signals.rs"),
        include_bytes!("bank/nature.rs"),
        include_bytes!("bank/band/mod.rs"),
        include_bytes!("bank/band/chase.rs"),
        include_bytes!("bank/band/garage.rs"),
        include_bytes!("bank/band/menu.rs"),
        include_bytes!("bank/band/players.rs"),
        include_bytes!("dsp/mod.rs"),
        include_bytes!("dsp/buf.rs"),
        include_bytes!("dsp/env.rs"),
        include_bytes!("dsp/filter.rs"),
        include_bytes!("dsp/rng.rs"),
        include_bytes!("dsp/loudness.rs"),
        include_bytes!("dsp/live.rs"),
        include_bytes!("live/combustion.rs"),
        include_bytes!("live/electric.rs"),
        include_bytes!("live/engines.rs"),
        include_bytes!("live/levels.rs"),
        include_bytes!("live/windup.rs"),
    ];
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut file = 0;
    while file < SOURCES.len() {
        let (mut rest, _) = SOURCES[file].as_chunks::<8>();
        while let [word, more @ ..] = rest {
            hash = (hash ^ u64::from_le_bytes(*word)).wrapping_mul(0x0000_0100_0000_01b3);
            hash ^= hash >> 29;
            rest = more;
        }
        file += 1;
    }
    hash
};

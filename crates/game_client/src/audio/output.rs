//! Where the mix goes: to the sound card through `bevy_kira_audio`, or into a WAV file.
//!
//! The whole mixer is one effect on one Kira track. Kira opens the device, finds a new one when the
//! headphones are pulled out, and calls us for every buffer; nothing is ever played on the track
//! itself. For a file the mixer is asked for exactly as much sound as the frame lasted, so a
//! recording made with `--fixed-step` is the same on every computer, however slowly it renders.

use super::stage::{Stage, Tally};
use bevy::prelude::*;
use bevy_kira_audio::prelude::*;
use sound_gen::mix::{BLOCK, Group, Mixer, MixerFeed, Tap};
use sound_gen::wav::Wav;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

/// Frames mixed per call.
const CHUNK: usize = 128;
const FILE_RATE: u32 = 48_000;

/// The Kira channel the mixer sits on.
#[derive(Resource)]
struct Studio;

struct Console(MixerFeed);

impl AudioEffect for Console {
    type Handle = ();

    fn build_effect(self) -> (Box<dyn Effect>, ()) {
        let mixer = Mixer::new(48_000.0, Some(self.0)).finished();
        (Box::new(Speaker { mixer, load: 0.0 }), ())
    }
}

struct Speaker {
    mixer: Mixer,
    load: f32,
}

impl Effect for Speaker {
    fn init(&mut self, sample_rate: u32, _buffer: usize) {
        self.mixer.set_rate(sample_rate as f32);
    }

    fn on_change_sample_rate(&mut self, sample_rate: u32) {
        self.mixer.set_rate(sample_rate as f32);
    }

    fn process(&mut self, input: &mut [Frame], dt: f64, _info: &Info) {
        let started = Instant::now();
        for chunk in input.chunks_mut(CHUNK) {
            let mut out = [[0.0f32; 2]; CHUNK];
            let out = &mut out[..chunk.len()];
            self.mixer.render(out);
            for (frame, [left, right]) in chunk.iter_mut().zip(out) {
                frame.left += *left;
                frame.right += *right;
            }
        }
        let available = input.len() as f32 * dt as f32;
        if available > 0.0 {
            let share = started.elapsed().as_secs_f32() / available;
            self.load += (share - self.load) * 0.02;
            self.mixer.set_load(self.load);
        }
    }
}

/// Plays through the default sound card. Without one the game stays silent and works.
pub fn to_speakers(app: &mut App, feed: MixerFeed) {
    let mut track = AudioTrack::new();
    track.add_effect(Console(feed));
    app.add_plugins(AudioPlugin)
        .add_audio_channel_with_track::<Studio>(track);
}

/// Behind a lock only because the mixer cannot be looked at from two threads; nobody else has it.
#[derive(Resource)]
struct Recorder(Mutex<Tape>);

struct Tape {
    mixer: Mixer,
    wav: Wav,
    /// Part of a sample left over from the last frame.
    owed: f64,
    /// The busiest moment: continuous sounds, one-shots, voices in the mixer, gain reduction in dB.
    most: (usize, usize, u32, f32),
    /// Seconds spent mixing.
    spent: f32,
    tally: Tally,
}

/// How many sounds are named at the end of a recording.
const LOUDEST: usize = 14;

/// Says at the end what the recording was like.
impl Drop for Tape {
    fn drop(&mut self) {
        let (loops, shots, voices, reduction) = self.most;
        let seconds = self.wav.seconds();
        info!(
            "recorded {seconds:.1} s of sound; at most {loops} loops, {shots} one-shots, {voices} \
             voices, limiter {reduction:.1} dB; {} blasts made softer; mixing took {:.1} % of one core",
            self.mixer.softened(),
            100.0 * self.spent / seconds.max(0.1)
        );
        let levels = self.mixer.take_levels();
        let levels: Vec<String> = Group::ALL
            .iter()
            .zip(levels)
            .map(|(group, level)| format!("{group:?} {level:.1}"))
            .collect();
        info!("average levels in dB: {}", levels.join(", "));
        let mut loops: Vec<_> = self.tally.loops.iter().collect();
        loops.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
        let all: u32 = loops.iter().map(|(_, count)| **count).sum();
        let loops: Vec<String> = loops
            .into_iter()
            .take(LOUDEST)
            .map(|(patch, count)| format!("{patch:?} {count}"))
            .collect();
        info!(
            "continuous sounds started {all} times: {}",
            loops.join("; ")
        );
        let mut shots: Vec<_> = self.tally.shots.iter().collect();
        shots.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
        let shots: Vec<String> = shots
            .into_iter()
            .take(LOUDEST)
            .map(|(sfx, (count, energy))| {
                let level = 10.0 * (energy / seconds.max(0.1)).max(1e-12).log10();
                format!("{} {count} x, {level:.1}", sfx.card().name)
            })
            .collect();
        info!("one-shots with the most energy: {}", shots.join("; "));
    }
}

/// Writes every group into a file of its own: `match.wav` gets `match.music.wav`, `match.cars.wav`...
fn stems(path: &Path) -> std::io::Result<Tap> {
    let names = Group::ALL.iter().map(|group| format!("{group:?}"));
    let mut files = names
        .chain(["Echo".to_owned()])
        .map(|name| {
            let end = format!("{}.wav", name.to_lowercase());
            Wav::create(&path.with_extension(end), FILE_RATE)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Box::new(move |part, left, right| {
        let mut frames = [[0.0f32; 2]; BLOCK];
        for (frame, (l, r)) in frames.iter_mut().zip(left.iter().zip(right)) {
            *frame = [*l, *r];
        }
        if let Err(error) = files[part].write(&frames[..left.len()]) {
            error!("recording a group stopped: {error}");
        }
    }))
}

/// Records into a file instead of playing, and `apart` every group into one of its own.
pub fn to_file(app: &mut App, feed: MixerFeed, path: &Path, apart: bool) {
    let mut mixer = Mixer::new(FILE_RATE as f32, Some(feed)).finished();
    if apart {
        match stems(path) {
            Ok(tap) => mixer = mixer.tapped(tap),
            Err(error) => error!("cannot record the groups apart: {error}"),
        }
    }
    match Wav::create(path, FILE_RATE) {
        Ok(wav) => {
            app.insert_resource(Recorder(Mutex::new(Tape {
                mixer,
                wav,
                owed: 0.0,
                most: (0, 0, 0, 0.0),
                spent: 0.0,
                tally: Tally::default(),
            })))
            .add_systems(Last, record);
        }
        Err(error) => error!("cannot record sound to {}: {error}", path.display()),
    }
}

fn record(time: Res<Time<Real>>, mut stage: ResMut<Stage>, mut recorder: ResMut<Recorder>) {
    let Ok(tape) = recorder.0.get_mut() else {
        return;
    };
    tape.owed += time.delta_secs_f64() * f64::from(FILE_RATE);
    let mut left = tape.owed as usize;
    tape.owed -= left as f64;
    let started = Instant::now();
    while left > 0 {
        let n = left.min(CHUNK);
        let mut out = [[0.0f32; 2]; CHUNK];
        tape.mixer.render(&mut out[..n]);
        if let Err(error) = tape.wav.write(&out[..n]) {
            error!("recording stopped: {error}");
            return;
        }
        left -= n;
    }
    tape.spent += started.elapsed().as_secs_f32();
    tape.tally.clone_from(stage.tally.get_or_insert_default());
    let (loops, shots) = stage.count();
    let stats = stage.stats();
    tape.most.0 = tape.most.0.max(loops);
    tape.most.1 = tape.most.1.max(shots);
    tape.most.2 = tape.most.2.max(stats.voices());
    tape.most.3 = tape.most.3.max(stats.reduction_db());
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::backend::mock::{MockBackend, MockBackendSettings};
    use kira::track::TrackBuilder;
    use kira::{AudioManager, AudioManagerSettings};
    use sound_gen::mix::{
        Blast, Command, PlayCmd, Sample, Source, Start, VoiceId, VoiceParams, channel,
    };
    use std::sync::Arc;

    const RATE: u32 = 44_100;

    /// The way a sound takes in the game, with a sound card that does not exist.
    #[test]
    fn voices_start_on_a_sound_card_and_are_freed() {
        let (handle, feed) = channel();
        let mut card = AudioManager::<MockBackend>::new(AudioManagerSettings {
            backend_settings: MockBackendSettings { sample_rate: RATE },
            ..default()
        })
        .unwrap();
        let mut track = TrackBuilder::new();
        track.add_built_effect(Console(feed).build_effect().0);
        let _track = card.add_sub_track(track).unwrap();
        // Buffers of 128 frames, as many as `seconds` need.
        let mut listen = |seconds: f32| {
            for _ in 0..(seconds * RATE as f32 / 128.0) as usize {
                card.backend_mut().on_start_processing();
                card.backend_mut().process();
            }
        };
        let beep: Vec<f32> = (0..9600).map(|i| 0.1 * (i as f32 * 0.05).sin()).collect();
        let beep = Arc::new(Sample::pack(&beep, false, 48_000.0));
        let play = |id: u32, looped: bool| {
            handle.send(Command::Play(PlayCmd {
                id: VoiceId(id),
                source: Source::Sample(beep.clone()),
                group: Group::Sfx,
                params: VoiceParams::default(),
                looped,
                start: Start::Beginning,
                flat: false,
                fade_in: 0.0,
                delay: 0.0,
                priority: 5,
                blast: Blast::No,
            }))
        };
        assert!((0..20).all(|id| play(id, false)) && (20..24).all(|id| play(id, true)));
        listen(0.05);
        assert_eq!(handle.stats.voices(), 24);
        // The beeps last 0.2 s, the loops go on.
        listen(0.3);
        assert_eq!(handle.stats.voices(), 4);
        for id in 20..24 {
            handle.send(Command::Stop {
                id: VoiceId(id),
                fade: 0.05,
            });
        }
        listen(0.2);
        assert_eq!(handle.stats.voices(), 0);
        let mut ended = Vec::new();
        handle.drain_ended(|id| ended.push(id.0));
        ended.sort_unstable();
        assert_eq!(ended, Vec::from_iter(0..24));
    }
}

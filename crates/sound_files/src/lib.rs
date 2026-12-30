//! The recorded sounds: what lies in `assets/audio`, as told by its `manifest.ron`. The songs that come with the game
//! lie in `assets/songs`, with a manifest of the same kind.
//!
//! `tools/audio` cuts the files and writes the manifest. This crate describes, decodes and checks them. It knows
//! nothing about the game; how sounds are chosen and mixed is the business of the client.
//!
//! ```no_run
//! let library = sound_files::Library::open("assets").unwrap();
//! let shot = library.get("weapon/cannon_shot").unwrap();
//! let wave = library.decode(&shot.takes[0]).unwrap();
//! assert_eq!(wave.channels, 1);
//! ```

mod check;
mod decode;
mod pack;
mod timeline;

pub use check::problems;
pub use decode::Wave;
pub use pack::write as write_pack;
pub use timeline::{
    SignatureEvent, TempoEvent, Timeline, TimelineBar, TimelineCue, TimelineMarker,
    TimelineSnapshot,
};

use pack::{MANIFEST, Pack};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Everything is recorded at this rate.
pub const SAMPLE_RATE: u32 = 48_000;

/// Which part of the mix a sound belongs to. Loops, speech and music of a group have the same loudness in the file.
/// Short hits stay below it, up to 14 dB, because their peaks are at the limit already: level them by your own meter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, Serialize)]
pub enum Group {
    Engine,
    /// Tyres and landings.
    Ground,
    /// Hits, props, wreckage, explosions, fire.
    Impact,
    Weapon,
    /// Pickups, pads, countdown, zones, laps.
    Game,
    /// Menus and garage.
    Interface,
    /// Rooms and things that hum in them.
    Place,
    /// The announcer.
    Voice,
    Music,
}

/// One recording of a sound.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Take {
    /// Path below the folder of the library.
    pub file: String,
    pub seconds: f32,
    /// The exact length in samples per channel. Endless sounds repeat after exactly this many.
    pub frames: u32,
    /// 1 for everything that has a place in the world, 2 for rooms and music.
    pub channels: u8,
    /// LUFS: over the whole length for endless sounds, music and speech, the loudest 0.4 s for all others.
    pub loudness: f32,
    /// Highest point of the wave in dBTP.
    pub peak: f32,
    /// Engines only: the note that rises with the motor speed, in Hz. The firing frequency, or the whine of an
    /// electric motor. Play the loop at `wanted / hz` to get a motor that fires `wanted` times a second.
    #[serde(default)]
    pub hz: Option<f32>,
    /// Motors that climb only: the same note at some moments of the recording, (second, Hz). Between
    /// two of them it glides.
    #[serde(default)]
    pub notes: Vec<(f32, f32)>,
    /// Endless music only: how many bars it has, so that the game can change it on a bar line. 0 for
    /// everything else.
    #[serde(default)]
    pub bars: u32,
    /// Announcer only: the words, for captions.
    #[serde(default)]
    pub text: Option<String>,
    /// Where it came from, for the licence: the service, its model, the day, the id of the generation it was cut
    /// from, and what was asked for. In the id `#2` stands for the second event of a take, `@1.5` for the line at
    /// that second, `~0.88` for a changed speed, and ` + ` joins several takes.
    pub maker: String,
    pub model: String,
    pub date: String,
    pub generation: String,
    pub prompt: String,
}

/// A sound and its variations. Pick any take, but not the same one twice in a row.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sound {
    /// `folder/thing`, like `weapon/gatling_shot`.
    pub name: String,
    pub group: Group,
    /// Endless: the end fits the start.
    #[serde(rename = "loop")]
    pub looped: bool,
    /// How much louder or quieter than its group it is meant to be, in dB. A suggestion for the mixer; the files
    /// themselves are not turned down.
    pub level: f32,
    pub takes: Vec<Take>,
}

/// All recorded sounds by name.
#[derive(Clone, Debug, Default)]
pub struct Library {
    folder: PathBuf,
    /// A release has all files in one instead of the folder.
    pack: Option<Pack>,
    sounds: BTreeMap<String, Sound>,
}

impl Library {
    /// Opens the recordings of the game: the folder `audio` in its assets while it is being made,
    /// the file `audio.pack` in a release. The error says what is wrong, for the log.
    pub fn open(assets: impl AsRef<Path>) -> Result<Self, String> {
        let folder = assets.as_ref().join("audio");
        if folder.join(MANIFEST).exists() {
            return Self::load(folder);
        }
        let path = folder.with_extension("pack");
        let wrong = |e: String| format!("{}: {e}", path.display());
        let pack = Pack::open(&path).map_err(|e| wrong(e.to_string()))?;
        let bytes = pack.read(MANIFEST).map_err(|e| wrong(e.to_string()))?;
        Ok(Self {
            folder,
            sounds: sounds(&String::from_utf8_lossy(&bytes)).map_err(wrong)?,
            pack: Some(pack),
        })
    }

    /// Opens the songs that come with the game. They lie open in a release too, where the recordings of
    /// [`Library::open`] are one file.
    pub fn songs(assets: impl AsRef<Path>) -> Result<Self, String> {
        Self::load(assets.as_ref().join("songs"))
    }

    /// Reads the manifest of a folder. The error says what is wrong, for the log.
    pub fn load(folder: impl AsRef<Path>) -> Result<Self, String> {
        let folder = folder.as_ref().to_path_buf();
        let path = folder.join(MANIFEST);
        let wrong = |e: String| format!("{}: {e}", path.display());
        let text = std::fs::read_to_string(&path).map_err(|e| wrong(e.to_string()))?;
        Ok(Self {
            folder,
            sounds: sounds(&text).map_err(wrong)?,
            pack: None,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The full path of a take.
    pub fn path(&self, take: &Take) -> PathBuf {
        self.folder.join(&take.file)
    }

    pub fn decode(&self, take: &Take) -> Result<Wave, String> {
        let Some(pack) = &self.pack else {
            let path = self.path(take);
            return Wave::read(&path).map_err(|e| format!("{}: {e}", path.display()));
        };
        let wrong = |e: String| format!("{} in {}: {e}", take.file, pack.path().display());
        let bytes = pack.read(&take.file).map_err(|e| wrong(e.to_string()))?;
        Wave::from_bytes(bytes).map_err(wrong)
    }

    /// Reads the `.timeline.json` sidecar next to `take` when reading from a folder library.
    /// Returns `None` when reading from a packed `audio.pack` or when no sidecar file exists.
    pub fn timeline(&self, take: &Take) -> Option<Result<Timeline, String>> {
        if self.pack.is_some() {
            return None;
        }
        let path = self.path(take).with_extension("timeline.json");
        if !path.exists() {
            return None;
        }
        let wrong = |e: String| format!("{}: {e}", path.display());
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => return Some(Err(wrong(err.to_string()))),
        };
        Some(Timeline::from_json_str(&text).map_err(wrong))
    }

    pub fn get(&self, name: &str) -> Option<&Sound> {
        self.sounds.get(name)
    }

    /// All sounds in the order of their names.
    pub fn iter(&self) -> impl Iterator<Item = &Sound> {
        self.sounds.values()
    }

    pub fn len(&self) -> usize {
        self.sounds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sounds.is_empty()
    }
}

/// The sounds of a manifest by name.
fn sounds(manifest: &str) -> Result<BTreeMap<String, Sound>, String> {
    let list: Vec<Sound> = ron::from_str(manifest).map_err(|e| e.to_string())?;
    let mut sounds = BTreeMap::new();
    for sound in list {
        if let Some(twice) = sounds.insert(sound.name.clone(), sound) {
            return Err(format!("{} appears twice", twice.name));
        }
    }
    Ok(sounds)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_take(file: &str) -> Take {
        Take {
            file: file.to_string(),
            seconds: 4.0,
            frames: 192_000,
            channels: 2,
            loudness: -20.0,
            peak: -1.5,
            hz: None,
            notes: Vec::new(),
            bars: 2,
            text: None,
            maker: String::new(),
            model: String::new(),
            date: String::new(),
            generation: String::new(),
            prompt: String::new(),
        }
    }

    #[test]
    fn library_timeline_returns_none_when_missing_or_packed() {
        let bare = Library::default();
        assert!(bare.timeline(&dummy_take("does_not_exist.ogg")).is_none());

        let songs = Library::songs(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")).unwrap();
        let title = songs.get("music/menu").unwrap();
        assert!(songs.timeline(&title.takes[0]).is_none());
    }
}

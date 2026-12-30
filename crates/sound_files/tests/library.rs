//! Every file in `assets/audio` must be playable just as the manifest says.

use rayon::prelude::*;
use sound_files::{Library, problems};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

/// The whole folder, so the game stays quick to download.
const FOLDER_LIMIT: u64 = 60_000_000;

/// Whose files may lie open in a public repository, see LICENCES.md. Those of ElevenLabs and Suno may not.
const MAKERS: [&str; 1] = ["Faber Studio"];

fn library() -> Library {
    Library::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/audio")).unwrap()
}

#[test]
fn every_file_may_be_published() {
    let songs = Library::songs(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")).unwrap();
    for sound in library().iter().chain(songs.iter()) {
        for take in &sound.takes {
            assert!(
                MAKERS.contains(&take.maker.as_str()),
                "{} is by {:?}: keep it out of the repository, docs/notes/sounds.md says how",
                take.file,
                take.maker
            );
        }
    }
}

/// Decodes everything the way the game does.
#[test]
fn every_file_exists_decodes_and_keeps_its_limits() {
    let library = library();
    let takes: Vec<_> = library
        .iter()
        .flat_map(|s| s.takes.iter().map(move |t| (s, t)))
        .collect();
    let found: Vec<String> = takes
        .par_iter()
        .flat_map_iter(|(sound, take)| {
            problems(&library, sound, take)
                .into_iter()
                .map(|p| format!("{}: {p}", take.file))
        })
        .collect();
    assert!(
        found.is_empty(),
        "{} problems in {} files:\n{}",
        found.len(),
        takes.len(),
        found.join("\n")
    );
}

#[test]
fn every_file_is_listed_and_the_folder_stays_small() {
    let library = library();
    let listed: HashSet<PathBuf> = library
        .iter()
        .flat_map(|s| &s.takes)
        .map(|t| library.path(t))
        .collect();
    let mut size = 0;
    let mut folders = vec![library.folder().to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "ogg") {
                size += entry.metadata().unwrap().len();
                assert!(
                    listed.contains(&path),
                    "{} is not in the manifest",
                    path.display()
                );
            }
        }
    }
    assert!(size < FOLDER_LIMIT, "{} MB of sound", size / 1_000_000);
}

#[test]
fn every_sound_has_a_take() {
    for sound in library().iter() {
        assert!(!sound.takes.is_empty(), "{} has no file", sound.name);
        let files: HashSet<_> = sound.takes.iter().map(|t| &t.file).collect();
        assert_eq!(
            files.len(),
            sound.takes.len(),
            "{} lists a file twice",
            sound.name
        );
    }
}

/// The mixer moves between the four loops of a motor, so their notes must be known and rise.
#[test]
fn engine_notes_rise_with_the_speed() {
    const SPEEDS: [&str; 4] = ["idle", "low", "mid", "high"];
    let library = library();
    let mut engines: BTreeMap<&str, [Option<f32>; 4]> = BTreeMap::new();
    for sound in library.iter() {
        let parts: Vec<&str> = sound.name.split('/').collect();
        if let ["engine", shell, speed] = parts[..]
            && let Some(i) = SPEEDS.iter().position(|s| *s == speed)
        {
            engines.entry(shell).or_default()[i] = Some(sound.takes[0].hz.unwrap_or(0.0));
        }
    }
    for (shell, notes) in engines {
        let notes: Vec<f32> = notes.into_iter().map(|n| n.expect(shell)).collect();
        assert!(notes[0] > 4.0, "{shell}: {notes:?}");
        assert!(
            notes.windows(2).all(|w| w[1] > w[0] * 1.15),
            "{shell}: {notes:?}"
        );
    }
}

/// The songs that come with the game are always there, also in a public copy.
#[test]
fn the_songs_of_the_game_can_be_played() {
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
    let songs = Library::songs(assets).unwrap();
    let title = songs.get("music/menu").expect("a title song");
    assert!(title.looped && title.takes[0].bars > 0);
    for sound in songs.iter() {
        for take in &sound.takes {
            let found = problems(&songs, sound, take);
            assert!(found.is_empty(), "{}: {found:?}", take.file);
        }
    }
}

#[test]
fn garage_themes_are_registered_and_have_valid_timelines() {
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
    let songs = Library::songs(assets).unwrap();
    for name in [
        "music/garage_buggy",
        "music/garage_muscle",
        "music/garage_crawler",
        "music/garage_big_rig",
        "music/garage_tank",
        "music/garage_loader",
    ] {
        let sound = songs
            .get(name)
            .unwrap_or_else(|| panic!("missing {name} in assets/songs/manifest.ron"));
        assert!(sound.looped, "{name} must loop seamlessly");
        let take = sound
            .takes
            .first()
            .unwrap_or_else(|| panic!("{name} has no take"));
        assert!(take.bars > 0, "{name} must declare bars");
        let found = problems(&songs, sound, take);
        assert!(found.is_empty(), "{name} ({}): {found:?}", take.file);

        let timeline = songs
            .timeline(take)
            .unwrap_or_else(|| panic!("{name} missing .timeline.json sidecar"))
            .unwrap_or_else(|e| panic!("{name} invalid .timeline.json: {e}"));
        assert_eq!(timeline.sample_rate, 48_000, "{name} sample_rate");
        assert_eq!(
            timeline.total_frames,
            u64::from(take.frames),
            "{name} total_frames vs take.frames"
        );
        assert!(!timeline.bars.is_empty(), "{name} bars must not be empty");
        assert!(
            timeline.sections.len() >= 4,
            "{name} must have >= 4 sections, got {}",
            timeline.sections.len()
        );
        assert!(!timeline.cues.is_empty(), "{name} cues must not be empty");
        for cue in &timeline.cues {
            assert!(!cue.name.is_empty(), "{name} cue has empty name");
            assert!(
                cue.secs.is_finite() && cue.secs >= 0.0 && cue.secs < timeline.duration_secs,
                "{name} cue '{}' secs {} out of [0, {})",
                cue.name,
                cue.secs,
                timeline.duration_secs
            );
            assert!(
                cue.sample_frame <= timeline.total_frames,
                "{name} cue '{}' sample_frame {} > total_frames {}",
                cue.name,
                cue.sample_frame,
                timeline.total_frames
            );
        }

        let section_markers: Vec<_> = timeline
            .sections
            .iter()
            .filter(|s| s.tags.iter().any(|t| t == "section"))
            .collect();
        assert!(
            section_markers.len() >= 4,
            "{name} must have >= 4 section-tagged markers, got {}",
            section_markers.len()
        );
        for (idx, marker) in section_markers.iter().enumerate() {
            let snap = timeline.snapshot_at(marker.secs + 0.01);
            assert_eq!(
                snap.section_index,
                idx,
                "{name} section '{}' index mismatch at {} s",
                marker.name,
                marker.secs + 0.01
            );
            assert_eq!(
                snap.section_name,
                marker.name,
                "{name} section shadowed at {} s",
                marker.secs + 0.01
            );
            assert!(
                snap.section_tags.iter().any(|t| t == "section"),
                "{name} snapshot at {} s missing \"section\" tag: {:?}",
                marker.secs + 0.01,
                snap.section_tags
            );
        }
    }
}

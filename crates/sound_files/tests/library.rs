//! Every file in `assets/audio` must be playable just as the manifest says.

use rayon::prelude::*;
use sound_files::{Library, problems};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// The whole folder, so the game stays quick to download.
const FOLDER_LIMIT: u64 = 60_000_000;

/// Nothing in a public copy of the repository: the recordings may not lie there, see LICENCES.md. The
/// tests have nothing to check then.
fn library() -> Library {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/audio");
    if !Path::new(folder).exists() {
        println!("no recorded sounds here");
        return Library::default();
    }
    Library::load(folder).unwrap()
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
    let mut folders = Vec::new();
    if !library.is_empty() {
        folders.push(library.folder().to_path_buf());
    }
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

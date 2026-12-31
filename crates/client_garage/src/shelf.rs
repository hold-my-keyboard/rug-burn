//! The shelf of saved builds: one RON file per build in the user's data folder.
//!
//! ```text
//! <data>/builds/*.ron       named builds
//! <data>/share/*.json       exported builds, and the place imports are looked for
//! ```
//!
//! The build the player drives right now is not here but in [`PlayerBuild`](client_base::prefs::PlayerBuild).
//!
//! A file that cannot be read stays where it is and shows up as damaged, with the reason. Nothing is
//! ever overwritten except by saving the same build again.

use core_sim::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// More files than this are ignored: somebody pointed the game at the wrong folder.
const MOST_FILES: usize = 500;
/// A build is about 1 kB. Bigger files are not builds.
const LARGEST_FILE: u64 = 64 * 1024;

/// `$GAME_DATA_DIR`, or a folder with the name of the game in the user's data folder.
pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("GAME_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|d| d.join(core_sim::brand::FOLDER)))
}

/// One file on the shelf.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedBuild {
    /// File name without the ending. Stays the same when the build is renamed.
    pub id: String,
    /// The build, or why the file cannot be read.
    pub content: Result<Loadout, String>,
    modified: SystemTime,
}

impl SavedBuild {
    /// The name to show in the list.
    pub fn label(&self) -> &str {
        match &self.content {
            Ok(build) => &build.name,
            Err(_) => &self.id,
        }
    }
}

/// All saved builds, newest first.
#[derive(bevy::prelude::Resource, Debug, Default)]
pub struct Shelf {
    /// `None` keeps everything in memory: scripted runs must not touch anybody's files.
    root: Option<PathBuf>,
    pub builds: Vec<SavedBuild>,
}

impl Shelf {
    pub fn open(root: Option<PathBuf>) -> Self {
        let mut shelf = Self {
            root,
            builds: Vec::new(),
        };
        shelf.reload();
        shelf
    }

    /// Reads the folder again. Also finds files somebody copied there by hand.
    pub fn reload(&mut self) {
        let Some(folder) = self.folder("builds") else {
            return;
        };
        self.builds = files_in(&folder, "ron")
            .into_iter()
            .filter_map(|(path, modified)| {
                Some(SavedBuild {
                    id: path.file_stem()?.to_str()?.to_owned(),
                    content: read_build(&path),
                    modified,
                })
            })
            .collect();
        self.sort();
    }

    fn sort(&mut self) {
        self.builds
            .sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.id.cmp(&b.id)));
    }

    pub fn get(&self, id: &str) -> Option<&SavedBuild> {
        self.builds.iter().find(|b| b.id == id)
    }

    /// Whether a saved build already has this name.
    pub fn has_name(&self, name: &str) -> bool {
        self.builds
            .iter()
            .any(|b| b.label().eq_ignore_ascii_case(name.trim()))
    }

    /// `Dustbuster`, or `Dustbuster 2` when that is taken.
    pub fn free_name(&self, name: &str) -> String {
        let name = name.trim();
        if !self.has_name(name) {
            return name.to_owned();
        }
        // Counting on from "Dustbuster 2" gives "Dustbuster 3", not "Dustbuster 2 2".
        let stem = name
            .rsplit_once(' ')
            .filter(|(_, n)| n.chars().all(|c| c.is_ascii_digit()))
            .map_or(name, |(stem, _)| stem);
        (2..)
            .map(|n| {
                let ending = format!(" {n}");
                let room = NAME_LENGTH - ending.len();
                format!("{}{ending}", stem.chars().take(room).collect::<String>())
            })
            .find(|candidate| !self.has_name(candidate))
            .unwrap_or_default()
    }

    /// Puts a build on the shelf as a new file and returns its id.
    pub fn save_new(&mut self, build: &Loadout) -> Result<String, String> {
        let stem = file_stem(&build.name);
        let taken = |id: &str| {
            self.get(id).is_some()
                || self
                    .folder("builds")
                    .is_some_and(|f| f.join(format!("{id}.ron")).exists())
        };
        let id = std::iter::once(stem.clone())
            .chain((2..).map(|n| format!("{stem}-{n}")))
            .find(|id| !taken(id))
            .unwrap_or(stem);
        self.save(&id, build)?;
        Ok(id)
    }

    /// Writes a build to the file `id`, new or not.
    pub fn save(&mut self, id: &str, build: &Loadout) -> Result<(), String> {
        if let Some(folder) = self.folder("builds") {
            write_file(&folder.join(format!("{id}.ron")), &build.to_ron())?;
        }
        self.builds.retain(|b| b.id != id);
        self.builds.push(SavedBuild {
            id: id.to_owned(),
            content: Ok(build.clone()),
            modified: SystemTime::now(),
        });
        self.sort();
        Ok(())
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        if let Some(folder) = self.folder("builds") {
            let path = folder.join(format!("{id}.ron"));
            match fs::remove_file(&path) {
                Ok(()) => {}
                // Somebody else deleted it first: that is what was wanted.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("Cannot delete {}: {e}", path.display())),
            }
        }
        self.builds.retain(|b| b.id != id);
        Ok(())
    }

    /// Writes a build as JSON into the share folder and returns where it is. Exporting the same
    /// name again replaces the older export.
    pub fn export(&self, build: &Loadout) -> Result<PathBuf, String> {
        let folder = self
            .folder("share")
            .ok_or("Files are switched off in this run")?;
        let path = folder.join(format!("{}.json", file_stem(&build.name)));
        write_file(&path, &build.to_json())?;
        Ok(path)
    }

    /// Files in the share folder that may be builds, newest first.
    pub fn importable(&self) -> Vec<PathBuf> {
        let Some(folder) = self.folder("share") else {
            return Vec::new();
        };
        let mut files = files_in(&folder, "json");
        files.extend(files_in(&folder, "ron"));
        files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        files.into_iter().map(|(path, _)| path).collect()
    }

    /// Where exports go and imports are looked for.
    pub fn share_folder(&self) -> Option<PathBuf> {
        self.folder("share")
    }

    fn folder(&self, name: &str) -> Option<PathBuf> {
        self.root.as_ref().map(|r| r.join(name))
    }
}

/// Longest name of a build, in characters. [`Loadout::sanitized`] cuts there.
pub const NAME_LENGTH: usize = 24;

/// Reads a build from a JSON or RON file.
pub fn read_build(path: &Path) -> Result<Loadout, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let size = fs::metadata(path)
        .map_err(|e| format!("Cannot open {name}: {e}"))?
        .len();
    if size > LARGEST_FILE {
        return Err(format!("{name} is too big to be a build"));
    }
    let text = fs::read_to_string(path).map_err(|e| format!("Cannot read {name}: {e}"))?;
    let build = if path.extension().is_some_and(|e| e == "json") {
        Loadout::from_json(&text)
    } else {
        Loadout::from_ron(&text)
    };
    build.map_err(|e| format!("{name} is damaged: {e}"))
}

/// Files with this ending and when they were changed.
fn files_in(folder: &Path, ending: &str) -> Vec<(PathBuf, SystemTime)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| (entry.path(), entry.metadata()))
        .filter(|(path, _)| path.extension().is_some_and(|e| e == ending))
        .take(MOST_FILES)
        .map(|(path, meta)| {
            let modified = meta
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            (path, modified)
        })
        .collect()
}

/// Writes next to the file and renames, so a crash or a full disk never leaves half a build.
fn write_file(path: &Path, text: &str) -> Result<(), String> {
    let problem = |e: std::io::Error| format!("Cannot write {}: {e}", path.display());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(problem)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|e| {
            let _ = fs::remove_file(&temporary);
            problem(e)
        })
}

/// A file name that every system accepts: `Käse & Co.` becomes `k-se-co`.
fn file_stem(name: &str) -> String {
    let mut stem = String::new();
    for c in name.chars().take(40) {
        if c.is_ascii_alphanumeric() {
            stem.push(c.to_ascii_lowercase());
        } else if !stem.is_empty() && !stem.ends_with('-') {
            stem.push('-');
        }
    }
    let stem = stem.trim_end_matches('-');
    // Windows keeps a few names for itself.
    let reserved = ["con", "prn", "aux", "nul"].contains(&stem)
        || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")));
    if stem.is_empty() || reserved {
        return format!("build{}{stem}", if stem.is_empty() { "" } else { "-" });
    }
    stem.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder that is deleted when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("game-shelf-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn named(name: &str, shell: Shell) -> Loadout {
        Loadout {
            name: name.into(),
            ..Loadout::stock(shell)
        }
    }

    #[test]
    fn builds_come_back_after_a_restart() {
        let folder = Folder::new("restart");
        let build = named("Crumb Cruiser", Shell::BigGulch);
        let mut shelf = Shelf::open(Some(folder.0.clone()));
        assert!(shelf.builds.is_empty());
        let id = shelf.save_new(&build).unwrap();

        let shelf = Shelf::open(Some(folder.0.clone()));
        assert_eq!(shelf.get(&id).unwrap().content, Ok(build));
    }

    #[test]
    fn equal_names_get_their_own_files_and_free_names_count_on() {
        let folder = Folder::new("names");
        let mut shelf = Shelf::open(Some(folder.0.clone()));
        let build = named("Sock Thief", Shell::Zipline);
        let first = shelf.save_new(&build).unwrap();
        let second = shelf.save_new(&build).unwrap();
        assert_ne!(first, second);
        assert_eq!(shelf.builds.len(), 2);
        assert_eq!(shelf.free_name("Sock Thief"), "Sock Thief 2");
        shelf
            .save_new(&named("Sock Thief 2", Shell::Zipline))
            .unwrap();
        assert_eq!(shelf.free_name("sock thief 2"), "sock thief 3");
        let long = "A very long name of a car";
        shelf.save_new(&named(long, Shell::Zipline)).unwrap();
        assert!(shelf.free_name(long).chars().count() <= NAME_LENGTH);
    }

    #[test]
    fn a_damaged_file_is_shown_and_can_be_deleted_but_is_never_overwritten() {
        let folder = Folder::new("damaged");
        let mut shelf = Shelf::open(Some(folder.0.clone()));
        shelf.save_new(&named("Good One", Shell::Thimble)).unwrap();
        let path = folder.0.join("builds/broken.ron");
        fs::write(&path, "(name: \"Broken\", shell: Hovercr").unwrap();
        fs::write(folder.0.join("builds/binary.ron"), [0xff, 0xfe, 0x00]).unwrap();
        shelf.reload();
        assert_eq!(shelf.builds.len(), 3);
        let broken = shelf.get("broken").unwrap();
        assert!(broken.content.as_ref().unwrap_err().contains("damaged"));
        assert_eq!(broken.label(), "broken");
        assert!(shelf.get("binary").unwrap().content.is_err());

        // A new build called Broken goes next to it.
        let id = shelf.save_new(&named("Broken", Shell::Skiff)).unwrap();
        assert_eq!(id, "broken-2");
        assert!(fs::read_to_string(&path).unwrap().contains("Hovercr"));
        shelf.delete("broken").unwrap();
        assert!(!path.exists() && shelf.get("broken").is_none());
        // Deleting twice is fine.
        shelf.delete("broken").unwrap();
    }

    #[test]
    fn json_export_can_be_imported_again() {
        let folder = Folder::new("export");
        let shelf = Shelf::open(Some(folder.0.clone()));
        let build = named("Käse & Co.", Shell::Forkful);
        let path = shelf.export(&build).unwrap();
        assert_eq!(path.file_name().unwrap(), "k-se-co.json");
        assert_eq!(shelf.importable(), vec![path.clone()]);
        assert_eq!(read_build(&path), Ok(build));
    }

    #[test]
    fn an_unusable_folder_gives_a_readable_error() {
        let folder = Folder::new("file");
        fs::write(&folder.0, "this is a file, not a folder").unwrap();
        let mut shelf = Shelf::open(Some(folder.0.clone()));
        let error = shelf.save_new(&Loadout::default()).unwrap_err();
        assert!(error.starts_with("Cannot write"), "{error}");
        assert!(shelf.builds.is_empty());
        fs::remove_file(&folder.0).unwrap();
    }

    #[test]
    fn scripted_runs_keep_builds_in_memory() {
        let mut shelf = Shelf::open(None);
        let id = shelf.save_new(&Loadout::default()).unwrap();
        assert!(shelf.get(&id).is_some());
        assert!(shelf.export(&Loadout::default()).is_err());
        shelf.delete(&id).unwrap();
        assert!(shelf.builds.is_empty());
    }

    #[test]
    fn file_names_are_safe_everywhere() {
        assert_eq!(file_stem("../../etc/passwd"), "etc-passwd");
        assert_eq!(file_stem("  "), "build");
        assert_eq!(file_stem("CON"), "build-con");
        assert_eq!(file_stem("Lint Trap #9!"), "lint-trap-9");
    }
}

//! Generated textures and meshes are kept on disk, so only the first start is slow. A finished game
//! brings a filled folder along, then not even that one is.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

/// Bump when the layout of stored bytes changes everywhere. Textures notice changed generators by
/// themselves (`textures::cache_key`).
pub const GENERATION: u32 = 2;

/// Files nobody has read for this long are left over from older versions and are removed.
const KEEP: Duration = Duration::from_secs(60 * 60 * 24 * 21);

/// Bytes of the checksum at the end of every file.
const SUM: usize = 32;

/// `$GAME_CACHE_DIR`, or a folder with the name of the game in the user's cache folder.
pub fn dir() -> PathBuf {
    std::env::var_os("GAME_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            dirs::cache_dir()
                .unwrap_or_else(std::env::temp_dir)
                .join(core_sim::brand::FOLDER)
        })
}

/// What a release brings along: the folder `cache` next to the program. It is only read.
fn shipped() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let folder = std::env::current_exe().ok()?.parent()?.join("cache");
            folder.is_dir().then_some(folder)
        })
        .as_deref()
}

/// Name of the file for a key.
fn name(key: &str) -> String {
    let hash = blake3::hash(format!("{GENERATION}:{key}").as_bytes());
    format!("{}.bin", &hash.to_hex()[..32])
}

/// Whether something is stored under a key, without reading it.
pub fn contains(key: &str) -> bool {
    let name = name(key);
    dir().join(&name).is_file() || shipped().is_some_and(|folder| folder.join(&name).is_file())
}

/// Bytes stored under a key. The key must name everything the result depends on.
pub fn load(key: &str) -> Option<Vec<u8>> {
    find(&name(key), &dir(), shipped())
}

/// Looks for a file in the player's own folder first and then in the one that came with the game.
fn find(name: &str, own: &Path, shipped: Option<&Path>) -> Option<Vec<u8>> {
    let path = own.join(name);
    if let Some(bytes) = read(&path) {
        mark_as_used(&path);
        return Some(bytes);
    }
    read(&shipped?.join(name))
}

/// The bytes of a file without their checksum, or `None` if they are not what was written.
fn read(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = std::fs::read(path).ok()?;
    let (body, sum) = bytes.split_at_checked(bytes.len().checked_sub(SUM)?)?;
    if blake3::hash(body).as_bytes() != sum {
        return None;
    }
    bytes.truncate(bytes.len() - SUM);
    Some(bytes)
}

/// Best effort: a full disk or read-only folder only means it is generated again next time.
pub fn store(key: &str, bytes: &[u8]) {
    write(&dir(), &name(key), bytes);
}

fn write(folder: &Path, name: &str, bytes: &[u8]) {
    if std::fs::create_dir_all(folder).is_err() {
        return;
    }
    let path = folder.join(name);
    // Write next to it and rename, so a crash or a second game never leaves half a file.
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let save = || -> std::io::Result<()> {
        use std::io::Write;
        let mut out = std::fs::File::create(&temporary)?;
        out.write_all(bytes)?;
        out.write_all(blake3::hash(bytes).as_bytes())
    };
    if save().is_ok() {
        let _ = std::fs::rename(&temporary, &path);
    } else {
        let _ = std::fs::remove_file(&temporary);
    }
}

/// Loads a value or makes and stores it.
pub fn cached(key: &str, make: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    load(key).unwrap_or_else(|| {
        let bytes = make();
        store(key, &bytes);
        bytes
    })
}

/// Deletes files that no version of the game has used for weeks. Call it once per start, from a
/// background thread.
pub fn sweep() {
    sweep_older_than(&dir(), KEEP);
}

fn sweep_older_than(folder: &Path, age: Duration) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let ours = path.extension().is_some_and(|e| e == "bin" || e == "tmp");
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|a| a > age);
        if ours && old {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Refreshes the time stamp of a file about once a day, for [`sweep`].
fn mark_as_used(path: &Path) {
    let day = Duration::from_secs(60 * 60 * 24);
    let stale = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|a| a > day);
    if stale && let Ok(file) = std::fs::File::options().append(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The player's own file comes first; one that is broken counts as missing.
    #[test]
    fn a_shipped_folder_helps_out() {
        let base = std::env::temp_dir().join(format!("game-shipped-{}", std::process::id()));
        let (own, shipped) = (base.join("own"), base.join("shipped"));
        write(&shipped, "a.bin", b"theirs");
        assert_eq!(find("a.bin", &own, None), None);
        assert_eq!(
            find("a.bin", &own, Some(&shipped)),
            Some(b"theirs".to_vec())
        );
        write(&own, "a.bin", b"mine");
        assert_eq!(find("a.bin", &own, Some(&shipped)), Some(b"mine".to_vec()));
        std::fs::write(own.join("a.bin"), b"half a file").unwrap();
        assert_eq!(
            find("a.bin", &own, Some(&shipped)),
            Some(b"theirs".to_vec())
        );
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn sweeping_removes_only_our_old_files() {
        let folder = std::env::temp_dir().join(format!("game-sweep-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let old = SystemTime::now() - Duration::from_secs(1000);
        for name in ["old.bin", "new.bin", "old.txt"] {
            let file = std::fs::File::create(folder.join(name)).unwrap();
            if name.starts_with("old") {
                file.set_modified(old).unwrap();
            }
        }
        sweep_older_than(&folder, Duration::from_secs(500));
        assert!(!folder.join("old.bin").exists());
        assert!(folder.join("new.bin").exists() && folder.join("old.txt").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

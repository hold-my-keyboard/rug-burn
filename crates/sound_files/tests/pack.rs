//! The packed file of a release must give the same sounds as the folder.

use sound_files::{Group, Library, write_pack};
use std::path::{Path, PathBuf};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// A public copy of the repository has no recordings, see docs/notes/sounds.md: nothing to pack.
fn nothing_recorded() -> bool {
    let nothing = !assets().join("audio").exists();
    if nothing {
        println!("no recorded sounds here");
    }
    nothing
}

/// A folder of a release: the pack and nothing else.
fn release(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_pack_holds_the_same_sounds_as_the_folder() {
    if nothing_recorded() {
        return;
    }
    let release = release("whole");
    write_pack(&assets().join("audio"), &release.join("audio.pack"), true).unwrap();
    let folder = Library::open(assets()).unwrap();
    let pack = Library::open(&release).unwrap();
    assert!(folder.iter().eq(pack.iter()));
    for sound in folder.iter().step_by(40) {
        let take = &sound.takes[0];
        assert_eq!(
            folder.decode(take).unwrap(),
            pack.decode(take).unwrap(),
            "{}",
            take.file
        );
    }
}

#[test]
fn a_release_can_leave_the_music_out() {
    if nothing_recorded() {
        return;
    }
    let release = release("quiet");
    let file = release.join("audio.pack");
    let size = write_pack(&assets().join("audio"), &file, false).unwrap();
    assert_eq!(size, std::fs::metadata(&file).unwrap().len());
    let folder = Library::open(assets()).unwrap();
    let pack = Library::open(&release).unwrap();
    assert!(pack.iter().all(|sound| sound.group != Group::Music));
    assert!(
        folder
            .iter()
            .filter(|sound| sound.group != Group::Music)
            .eq(pack.iter())
    );
    let shot = &pack.get("weapon/cannon_shot").unwrap().takes[0];
    assert_eq!(pack.decode(shot).unwrap(), folder.decode(shot).unwrap());
}

#[test]
fn a_damaged_pack_is_an_error_and_no_crash() {
    if nothing_recorded() {
        return;
    }
    let release = release("damaged");
    let file = release.join("audio.pack");
    write_pack(&assets().join("audio"), &file, true).unwrap();
    let whole = std::fs::read(&file).unwrap();
    for bytes in [&whole[..whole.len() / 2], b"TOYSOUND\x04\0\0", b"something"] {
        std::fs::write(&file, bytes).unwrap();
        assert!(Library::open(&release).is_err());
    }
}

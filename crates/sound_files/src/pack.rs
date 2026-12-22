//! All recordings in one file, for the finished game.
//!
//! The recordings may be shipped inside the game but not as loose files, so a release carries
//! `assets/audio.pack` instead of the folder `assets/audio`. Made by `tools/game pack-audio`.
//!
//! The file is a list of parts: a name, a length and the bytes, the manifest first. The music can be
//! left out, because its licence may not cover everything the owner wants to do with a release.

use crate::{Group, Library, Sound};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// First bytes of the file. The number changes when the layout does.
const MAGIC: &[u8; 8] = b"TOYSOUND";
pub const MANIFEST: &str = "manifest.ron";
/// Longest name of a part that is believed.
const LONGEST_NAME: u32 = 512;

/// Where the parts of a pack lie: start and length in bytes.
#[derive(Clone, Debug)]
pub struct Pack {
    path: PathBuf,
    parts: HashMap<String, (u64, u64)>,
}

impl Pack {
    /// Reads the list of parts, not the sounds.
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut file = BufReader::new(File::open(path)?);
        let size = file.get_ref().metadata()?.len();
        let mut magic = [0; MAGIC.len()];
        file.read_exact(&mut magic)?;
        if magic != *MAGIC {
            return Err(io::Error::other("not a sound pack"));
        }
        let mut parts = HashMap::new();
        let mut at = MAGIC.len() as u64;
        while at < size {
            let (mut name_length, mut length) = ([0; 4], [0; 8]);
            file.read_exact(&mut name_length)?;
            file.read_exact(&mut length)?;
            let name_length = u32::from_le_bytes(name_length);
            let length = u64::from_le_bytes(length);
            let start = at + 12 + u64::from(name_length);
            if name_length > LONGEST_NAME || start.saturating_add(length) > size {
                return Err(io::Error::other("the sound pack is damaged"));
            }
            let mut name = vec![0; name_length as usize];
            file.read_exact(&mut name)?;
            let name = String::from_utf8(name).map_err(io::Error::other)?;
            parts.insert(name, (start, length));
            at = start + length;
            file.seek(SeekFrom::Start(at))?;
        }
        Ok(Self {
            path: path.to_path_buf(),
            parts,
        })
    }

    pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        let missing = || io::Error::new(io::ErrorKind::NotFound, "not in the sound pack");
        let (start, length) = *self.parts.get(name).ok_or_else(missing)?;
        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = vec![0; length as usize];
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Puts a folder with recordings into one file, with or without the music. Gives the size of the file.
pub fn write(folder: &Path, out: &Path, music: bool) -> Result<u64, String> {
    let library = Library::load(folder)?;
    let sounds: Vec<&Sound> = library
        .iter()
        .filter(|sound| music || sound.group != Group::Music)
        .collect();
    // The manifest may only name what is in the file.
    let manifest = ron::to_string(&sounds).map_err(|e| e.to_string())?;

    let wrong = |e: io::Error| format!("{}: {e}", out.display());
    let mut file = BufWriter::new(File::create(out).map_err(wrong)?);
    file.write_all(MAGIC).map_err(wrong)?;
    let mut size = MAGIC.len() as u64;
    let mut add = |name: &str, bytes: &[u8]| -> Result<(), String> {
        let head = [
            &(name.len() as u32).to_le_bytes()[..],
            &(bytes.len() as u64).to_le_bytes()[..],
            name.as_bytes(),
        ]
        .concat();
        file.write_all(&head).map_err(wrong)?;
        file.write_all(bytes).map_err(wrong)?;
        size += (head.len() + bytes.len()) as u64;
        Ok(())
    };
    add(MANIFEST, manifest.as_bytes())?;
    for take in sounds.iter().flat_map(|sound| &sound.takes) {
        let path = folder.join(&take.file);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        add(&take.file, &bytes)?;
    }
    file.flush().map_err(wrong)?;
    Ok(size)
}

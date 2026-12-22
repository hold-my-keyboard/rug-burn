//! Writes stereo sound to a WAV file, for measuring what the mixer makes.

use std::fs::File;
use std::io::{BufWriter, Result, Seek, SeekFrom, Write};
use std::path::Path;

/// 32-bit float samples, so quiet scenes can be measured too.
const BYTES_PER_FRAME: u32 = 8;
const HEADER: u32 = 44;

pub struct Wav {
    file: BufWriter<File>,
    frames: u32,
    rate: u32,
}

impl Wav {
    pub fn create(path: &Path, rate: u32) -> Result<Self> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut wav = Self {
            file: BufWriter::new(File::create(path)?),
            frames: 0,
            rate,
        };
        wav.header()?;
        Ok(wav)
    }

    pub fn write(&mut self, frames: &[[f32; 2]]) -> Result<()> {
        for sample in frames.as_flattened() {
            self.file.write_all(&sample.to_le_bytes())?;
        }
        self.frames += frames.len() as u32;
        Ok(())
    }

    /// Seconds written so far.
    pub fn seconds(&self) -> f32 {
        self.frames as f32 / self.rate as f32
    }

    /// Writes the lengths into the header, so the file is complete.
    pub fn finish(&mut self) -> Result<()> {
        self.file.seek(SeekFrom::Start(0))?;
        self.header()?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.flush()
    }

    fn header(&mut self) -> Result<()> {
        let bytes = self.frames * BYTES_PER_FRAME;
        let mut head = Vec::with_capacity(HEADER as usize);
        head.extend_from_slice(b"RIFF");
        head.extend_from_slice(&(bytes + HEADER - 8).to_le_bytes());
        head.extend_from_slice(b"WAVEfmt ");
        head.extend_from_slice(&16u32.to_le_bytes());
        // Format 3 = float, two channels.
        head.extend_from_slice(&3u16.to_le_bytes());
        head.extend_from_slice(&2u16.to_le_bytes());
        head.extend_from_slice(&self.rate.to_le_bytes());
        head.extend_from_slice(&(self.rate * BYTES_PER_FRAME).to_le_bytes());
        head.extend_from_slice(&(BYTES_PER_FRAME as u16).to_le_bytes());
        head.extend_from_slice(&32u16.to_le_bytes());
        head.extend_from_slice(b"data");
        head.extend_from_slice(&bytes.to_le_bytes());
        self.file.write_all(&head)
    }
}

impl Drop for Wav {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

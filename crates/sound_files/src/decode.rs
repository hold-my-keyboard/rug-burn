//! Ogg Vorbis to samples.

use std::fs::File;
use std::io::Cursor;
use std::path::Path;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::TrackType;
use symphonia::core::io::{MediaSource, MediaSourceStream};

/// A decoded sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    pub rate: u32,
    pub channels: usize,
    /// Left, right, left, right... or just one after the other when there is one channel.
    pub samples: Vec<f32>,
}

impl Wave {
    pub fn read(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        Self::decode(Box::new(file)).map_err(|e| e.to_string())
    }

    /// The same from a file that is in memory already.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        Self::decode(Box::new(Cursor::new(bytes))).map_err(|e| e.to_string())
    }

    fn decode(source: Box<dyn MediaSource>) -> Result<Self, Error> {
        let stream = MediaSourceStream::new(source, Default::default());
        let mut reader = symphonia::default::get_probe().probe(
            &Default::default(),
            stream,
            Default::default(),
            Default::default(),
        )?;
        let track = reader
            .default_track(TrackType::Audio)
            .ok_or(Error::Unsupported("no sound in the file"))?;
        let id = track.id;
        let Some(CodecParameters::Audio(parameters)) = track.codec_params.as_ref() else {
            return Err(Error::Unsupported("no sound in the file"));
        };
        let mut decoder = symphonia::default::get_codecs()
            .make_audio_decoder(parameters, &AudioDecoderOptions::default())?;
        let mut wave = Self {
            rate: parameters.sample_rate.unwrap_or(0),
            channels: parameters.channels.as_ref().map_or(1, |c| c.count()),
            samples: Vec::new(),
        };
        let mut part = Vec::new();
        while let Some(packet) = reader.next_packet()? {
            if packet.track_id == id {
                decoder.decode(&packet)?.copy_to_vec_interleaved(&mut part);
                wave.samples.append(&mut part);
            }
        }
        Ok(wave)
    }

    /// Samples per channel.
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }

    /// All channels mixed into one.
    pub fn mono(&self) -> Vec<f32> {
        let share = 1.0 / self.channels.max(1) as f32;
        self.samples
            .chunks(self.channels.max(1))
            .map(|frame| frame.iter().sum::<f32>() * share)
            .collect()
    }
}

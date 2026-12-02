//! Audio decoding shared by import and playback.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek};
use std::path::Path;
use std::time::Duration;

use rmp3::{DecoderOwned, Frame, MAX_SAMPLES_PER_FRAME};
use rodio::{ChannelCount, Decoder, Sample, SampleRate, Source};

pub const AUDIO_EXTENSIONS: &[&str] = &["wav", "flac", "ogg", "mp3"];
// This backend keeps the compressed input in memory. PCM is decoded one frame at a time.
const MAX_MP3_BYTES: u64 = 128 * 1024 * 1024;

/// Opens a supported local recording by content.
///
/// # Errors
/// The file could not be opened, had no recognizable audio, or exceeded the MP3 size limit.
pub fn open_audio(path: &Path) -> io::Result<Box<dyn Source + Send>> {
    open_playback(path, false)
}

/// Opens a recording for one-shot or continuous playback without retaining decoded samples.
///
/// # Errors
/// The file could not be opened, had no recognizable audio, or exceeded the MP3 size limit.
pub fn open_playback(path: &Path, repeat: bool) -> io::Result<Box<dyn Source + Send>> {
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    let decoder = Decoder::builder()
        .with_data(BufReader::new(file))
        .with_byte_len(len)
        .with_seekable(true);
    let source: Result<Box<dyn Source + Send>, _> = if repeat {
        decoder.build_looped().map(|source| Box::new(source) as _)
    } else {
        decoder.build().map(|source| Box::new(source) as _)
    };
    match source {
        Ok(source) => Ok(source),
        Err(error) => {
            let mut file = File::open(path)?;
            let mut header = [0; 3];
            if file.read_exact(&mut header).is_ok()
                && (&header == b"ID3" || header[0] == 0xff && header[1] & 0xe0 == 0xe0)
            {
                file.rewind()?;
                return Ok(Box::new(Mp3::open(file, repeat)?));
            }
            Err(io::Error::new(io::ErrorKind::InvalidData, error))
        }
    }
}

struct Mp3 {
    input: DecoderOwned<Vec<u8>>,
    samples: [Sample; MAX_SAMPLES_PER_FRAME],
    channels: ChannelCount,
    rate: SampleRate,
    index: usize,
    count: usize,
    repeat: bool,
}

impl Mp3 {
    fn open(file: File, repeat: bool) -> io::Result<Self> {
        if file.metadata()?.len() > MAX_MP3_BYTES {
            return Err(io::Error::other("MP3 exceeds the 128 MiB limit"));
        }
        let mut bytes = Vec::new();
        file.take(MAX_MP3_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_MP3_BYTES {
            return Err(io::Error::other("MP3 exceeds the 128 MiB limit"));
        }
        let mut source = Self {
            input: DecoderOwned::new(bytes),
            samples: [0.0; MAX_SAMPLES_PER_FRAME],
            channels: ChannelCount::MIN,
            rate: SampleRate::MIN,
            index: 0,
            count: 0,
            repeat,
        };
        source.read_frame();
        if source.count == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "MP3 contains no audio frames",
            ));
        }
        Ok(source)
    }

    fn read_frame(&mut self) {
        self.index = 0;
        self.count = 0;
        while let Some(frame) = self.input.next() {
            let Frame::Audio(audio) = frame else { continue };
            let (Some(channels), Some(rate)) = (
                ChannelCount::new(audio.channels()),
                SampleRate::new(audio.sample_rate()),
            ) else {
                continue;
            };
            let samples = audio.samples();
            if samples.is_empty() {
                continue;
            }
            self.channels = channels;
            self.rate = rate;
            self.count = samples.len();
            self.samples[..self.count].copy_from_slice(samples);
            break;
        }
    }
}

impl Iterator for Mp3 {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if self.count == 0 {
            return None;
        }
        let sample = self.samples[self.index];
        self.index += 1;
        if self.index == self.count {
            self.read_frame();
            if self.count == 0 && self.repeat {
                let input = std::mem::replace(&mut self.input, DecoderOwned::new(Vec::new()));
                self.input = DecoderOwned::new(input.into_inner());
                self.read_frame();
            }
        }
        Some(sample)
    }
}

impl Source for Mp3 {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.count)
    }

    fn channels(&self) -> ChannelCount {
        self.channels
    }

    fn sample_rate(&self) -> SampleRate {
        self.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

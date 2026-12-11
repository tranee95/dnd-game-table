//! Files for the campaign's audio library, stored next to its versioned metadata.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rodio::source::UniformSourceIterator;
use tempfile::Builder;

use super::decode::open_import;
use super::{AudioTrack, TrackId};
use crate::campaign::Campaign;
use crate::store::{StoreError, save_campaign};

const COPY_PREFIX: &str = "track-";
const COPY_SUFFIX: &str = ".audio";

#[must_use]
pub fn audio_dir(dir: &Path, campaign_file: &str) -> PathBuf {
    dir.join(format!("{campaign_file}.audio"))
}

#[must_use]
pub fn audio_path(dir: &Path, campaign_file: &str, track: &AudioTrack) -> PathBuf {
    audio_dir(dir, campaign_file).join(track.file_name())
}

pub(super) fn valid_file_name(name: &str) -> bool {
    name.strip_prefix(COPY_PREFIX)
        .and_then(|name| name.strip_suffix(COPY_SUFFIX))
        .is_some_and(|key| key.len() == 12 && key.bytes().all(|byte| byte.is_ascii_alphanumeric()))
}

#[derive(Debug, Default)]
pub struct AudioImport {
    pub added: Vec<TrackId>,
    pub failed: Vec<AudioImportFailure>,
}

#[derive(Debug)]
pub struct AudioImportFailure {
    pub path: PathBuf,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct StagedAudio {
    copies: Vec<PendingAudio>,
    failed: Vec<AudioImportFailure>,
}

#[derive(Debug)]
struct PendingAudio {
    source: PathBuf,
    copy: tempfile::NamedTempFile,
    name: String,
    file: String,
    duration_ms: u64,
}

/// Copies and checks the selected files. Dropping the batch cleans up the copies.
#[must_use]
pub fn stage_audio(dir: &Path, campaign_file: &str, paths: &[PathBuf]) -> StagedAudio {
    let folder = audio_dir(dir, campaign_file);
    let mut batch = StagedAudio::default();
    for source in paths {
        match stage_one(&folder, source) {
            Ok(copy) => batch.copies.push(copy),
            Err(error) => batch.failed.push(AudioImportFailure {
                path: source.clone(),
                reason: error.to_string(),
            }),
        }
    }
    batch
}

impl StagedAudio {
    /// Saves the names and IDs after the verified files are in place.
    ///
    /// # Errors
    /// The batch could not be saved to the campaign. Its staged copies are removed.
    pub fn publish(
        self,
        dir: &Path,
        campaign_file: &str,
        campaign: &mut Campaign,
    ) -> Result<AudioImport, StoreError> {
        let folder = std::path::absolute(audio_dir(dir, campaign_file))?;
        let previous = campaign.audio().clone();
        let mut report = AudioImport {
            added: Vec::new(),
            failed: self.failed,
        };
        for pending in self.copies {
            let PendingAudio {
                source,
                copy,
                name,
                file,
                duration_ms,
            } = pending;
            let audio = campaign.audio_mut();
            // Check the counter before retaining the file. Advance it only on success.
            let result = audio
                .next_id
                .checked_add(1)
                .ok_or_else(|| io::Error::other("audio ID counter used up"))
                .and_then(|next_id| {
                    if std::path::absolute(copy.path())?.parent() != Some(folder.as_path()) {
                        return Err(io::Error::other(
                            "audio was staged for a different campaign",
                        ));
                    }
                    copy.keep().map_err(|error| error.error)?;
                    Ok(next_id)
                });
            match result {
                Ok(next_id) => {
                    audio.next_id = next_id;
                    let id = TrackId(next_id);
                    audio.tracks.push(AudioTrack {
                        id,
                        name,
                        file,
                        duration_ms,
                    });
                    report.added.push(id);
                }
                Err(error) => report.failed.push(AudioImportFailure {
                    path: source,
                    reason: error.to_string(),
                }),
            }
        }
        if !report.added.is_empty()
            && let Err(error) = save_campaign(dir, campaign_file, campaign)
        {
            for id in report.added {
                if let Some(track) = campaign.audio().track(id) {
                    let _ = fs::remove_file(audio_path(dir, campaign_file, track));
                }
            }
            *campaign.audio_mut() = previous;
            return Err(error);
        }
        Ok(report)
    }
}

/// Copies independent files, verifies the copies, and publishes successful entries together.
///
/// # Errors
/// The batch could not be saved to the campaign. Its staged copies are removed.
pub fn import_audio(
    dir: &Path,
    campaign_file: &str,
    campaign: &mut Campaign,
    paths: &[PathBuf],
) -> Result<AudioImport, StoreError> {
    stage_audio(dir, campaign_file, paths).publish(dir, campaign_file, campaign)
}

fn stage_one(folder: &Path, source: &Path) -> io::Result<PendingAudio> {
    let mut input = File::open(source)?;
    if !input.metadata()?.is_file() {
        return Err(io::Error::other("expected a regular audio file"));
    }
    fs::create_dir_all(folder)?;
    let mut copy = Builder::new()
        .prefix(COPY_PREFIX)
        .suffix(COPY_SUFFIX)
        .rand_bytes(12)
        .tempfile_in(folder)?;
    io::copy(&mut input, &mut copy)?;
    let duration_ms = std::panic::catch_unwind(|| measure(copy.path())).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "audio decoder rejected the file",
        )
    })??;
    copy.as_file().sync_all()?;
    let file = copy
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| valid_file_name(name))
        .ok_or_else(|| io::Error::other("could not create an audio file name"))?
        .to_owned();
    let name = source
        .file_stem()
        .map(|name| name.to_string_lossy().trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Audio".into());
    Ok(PendingAudio {
        source: source.to_owned(),
        copy,
        name,
        file,
        duration_ms,
    })
}

fn measure(path: &Path) -> io::Result<u64> {
    let source = open_import(path)?;
    let declared = source.total_duration();
    let channels = source.channels();
    let rate = source.sample_rate();
    let count = if declared.is_some() {
        source.count()
    } else {
        UniformSourceIterator::new(source, channels, rate).count()
    };
    if count == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "audio contains no samples",
        ));
    }
    #[allow(clippy::cast_precision_loss)]
    let seconds = count as f64 / (f64::from(rate.get()) * f64::from(channels.get()));
    let duration = Duration::from_secs_f64(seconds);
    if declared.is_some_and(|length| length.saturating_sub(duration) > Duration::from_micros(1)) {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "audio ends before its declared duration",
        ));
    }
    Ok(u64::try_from(duration.as_millis().max(1)).unwrap_or(u64::MAX))
}

/// Removes an unused record and its copy after the campaign metadata has been saved.
/// Reports false when the record is missing or still assigned to a scene.
///
/// # Errors
/// The metadata could not be saved, or the now-unreferenced copy could not be removed.
pub fn delete_audio(
    dir: &Path,
    campaign_file: &str,
    campaign: &mut Campaign,
    id: TrackId,
) -> Result<bool, StoreError> {
    let Some(track) = campaign.audio().track(id) else {
        return Ok(false);
    };
    let path = audio_path(dir, campaign_file, track);
    let previous = campaign.audio().clone();
    if !campaign.remove_audio(id) {
        return Ok(false);
    }
    if let Err(error) = save_campaign(dir, campaign_file, campaign) {
        *campaign.audio_mut() = previous;
        return Err(error);
    }
    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.into()),
    }
}

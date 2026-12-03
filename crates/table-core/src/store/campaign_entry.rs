//! Commit the campaign first and then move its staged registry entry without overwriting.
//! A surviving stage distinguishes an interrupted move from a completed publication.

use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    Loaded, LoadedCampaigns, StoreError, free_file_name, load_campaigns, load_registry,
    read_checked, scene_path,
};
use crate::campaign::{Campaign, CampaignSceneId};
use crate::files::{
    FileError, MAX_FILE_BYTES, atomic_write, campaign_from_ron, campaign_to_ron, scene_to_ron,
};
use crate::scene::Scene;

const JOURNAL: &str = ".campaign-entry";

#[derive(Serialize, Deserialize)]
struct Intent {
    campaign: String,
    registry: String,
    before: String,
    after: String,
}

pub(super) fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

pub(super) fn manifest_digest(path: &Path) -> io::Result<Option<String>> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    // Valid snapshots fit the limit. One extra byte also distinguishes an oversized replacement.
    let mut hash = Sha256::new();
    io::copy(&mut file.take(MAX_FILE_BYTES as u64 + 1), &mut hash)?;
    Ok(Some(format!("{:x}", hash.finalize())))
}

fn safe_stem(stem: &str) -> bool {
    let mut parts = Path::new(stem).components();
    matches!(parts.next(), Some(Component::Normal(_)))
        && parts.next().is_none()
        && !stem.contains([':', '/', '\\'])
}

fn exclusive_lock(path: &Path) -> Result<fs::File, StoreError> {
    let file = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.try_lock().map_err(std::io::Error::from)?;
    Ok(file)
}

pub(super) fn manifest_lock(campaigns: &Path, file: &str) -> Result<fs::File, StoreError> {
    if !safe_stem(file) {
        return Err(FileError::Invalid("invalid campaign filename".into()).into());
    }
    let locks = campaigns.join(".campaign-locks");
    fs::create_dir_all(&locks)?;
    exclusive_lock(&locks.join(format!("{file}.lock")))
}

fn forget(journal: &Path) -> Result<(), StoreError> {
    // The marker goes first: an interruption during cleanup cannot cause a second rollback.
    for name in ["intent", "stage", "before"] {
        if let Err(error) = fs::remove_file(journal.join(name))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(error.into());
        }
    }
    Ok(())
}

fn publish(stage: &Path, entry: &Path) -> Result<(), StoreError> {
    let mut pending = tempfile::TempPath::try_from_path(stage)?;
    pending.disable_cleanup(true);
    pending.persist_noclobber(entry).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(unix)]
fn published_link(stage: &Path, entry: &Path) -> Result<bool, StoreError> {
    use std::os::unix::fs::MetadataExt;
    if !entry.try_exists()? {
        return Ok(false);
    }
    let src = fs::symlink_metadata(stage)?;
    let dst = fs::symlink_metadata(entry)?;
    Ok(src.dev() == dst.dev() && src.ino() == dst.ino())
}

fn recover_locked(journal: &Path, registry: &Path, campaigns: &Path) -> Result<(), StoreError> {
    let marker = journal.join("intent");
    let stage = journal.join("stage");
    if !marker.try_exists()? || !stage.try_exists()? {
        return forget(journal);
    }
    let intent: Intent =
        ron::from_str(&read_checked(&marker)?).map_err(|e| FileError::Parse(e.to_string()))?;
    if !safe_stem(&intent.campaign) || !safe_stem(&intent.registry) {
        return Err(FileError::Invalid("invalid campaign entry filename".into()).into());
    }
    let _writer = manifest_lock(campaigns, &intent.campaign)?;
    reconcile(journal, registry, campaigns, &intent)
}

/// The caller holds both the journal lock and this manifest's writer lock.
fn reconcile(
    journal: &Path,
    registry: &Path,
    campaigns: &Path,
    intent: &Intent,
) -> Result<(), StoreError> {
    let stage = journal.join("stage");
    // On systems without rename-no-replace, tempfile can link and then unlink.
    // Both names after a crash mean the scene was published. Windows moves it directly.
    #[cfg(unix)]
    if published_link(&stage, &scene_path(registry, &intent.registry))? {
        return forget(journal);
    }
    let manifest = scene_path(campaigns, &intent.campaign);
    let current = manifest_digest(&manifest)?;
    if current.as_ref() == Some(&intent.after) {
        let backup = read_checked(&journal.join("before"))?;
        if digest(&backup) != intent.before {
            return Err(
                FileError::Invalid("campaign recovery backup checksum mismatch".into()).into(),
            );
        }
        atomic_write(&manifest, backup.as_bytes())?;
    } else if current.as_ref() != Some(&intent.before) {
        // The owner moved, replaced or edited the manifest. Keep it exactly as found.
        // Preserve the prepared scene under a free name and release the shared journal.
        let name = free_file_name(registry, &intent.registry);
        publish(&stage, &scene_path(registry, &name))?;
    }
    forget(journal)
}

/// Resolves an interrupted publication before reading the registry or choosing a new name.
///
/// # Errors
/// Reports unreadable journal files, invalid intent data or a transaction already in progress.
pub fn recover_campaign_entry(registry: &Path, campaigns: &Path) -> Result<(), StoreError> {
    read_lock(registry, campaigns).map(drop)
}

fn read_lock(registry: &Path, campaigns: &Path) -> Result<Option<fs::File>, StoreError> {
    let journal = registry.join(JOURNAL);
    let marker = journal.join("intent");
    match fs::File::open(journal.join("lock")) {
        Ok(file) => {
            file.try_lock_shared().map_err(std::io::Error::from)?;
            if !marker.try_exists()? {
                return Ok(Some(file));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if !marker.try_exists()? {
                return Ok(None);
            }
        }
        Err(error) => return Err(error.into()),
    }
    let writer = exclusive_lock(&journal.join("lock"))?;
    recover_locked(&journal, registry, campaigns)?;
    Ok(Some(writer))
}

/// Reads both sides of campaign additions consistently, including read-only libraries.
///
/// # Errors
/// Returns a locking or journal recovery error when a consistent snapshot is unavailable.
pub fn load_registry_and_campaigns(
    registry: &Path,
    campaigns: &Path,
) -> Result<(Loaded, LoadedCampaigns), StoreError> {
    let read = || (load_registry(registry), load_campaigns(campaigns));
    let guard = read_lock(registry, campaigns)?;
    let snapshot = read();
    // A first writer can create the lock while an untouched library is being scanned.
    if guard.is_none()
        && let Some(_guard) = read_lock(registry, campaigns)?
    {
        return Ok(read());
    }
    Ok(snapshot)
}

/// Adds a new registry file and independently editable campaign copy. A failed campaign
/// save leaves the caller's campaign unchanged. Recovery rolls back an interrupted save.
///
/// # Errors
/// Returns validation, filename collision, stale campaign, locking and filesystem errors.
pub fn add_registry_campaign_entry(
    registry: &Path,
    campaigns: &Path,
    campaign_file: &str,
    campaign: &mut Campaign,
    file: &str,
    scene: &Scene,
) -> Result<CampaignSceneId, StoreError> {
    if !safe_stem(file) || !safe_stem(campaign_file) {
        return Err(FileError::Invalid("invalid campaign entry filename".into()).into());
    }
    let journal = registry.join(JOURNAL);
    fs::create_dir_all(&journal)?;
    let _lock = exclusive_lock(&journal.join("lock"))?;
    recover_locked(&journal, registry, campaigns)?;
    let _writer = manifest_lock(campaigns, campaign_file)?;
    let manifest = scene_path(&campaigns.canonicalize()?, campaign_file);
    let original = read_checked(&manifest)?;
    let before = digest(&original);
    let manifest_changed = match campaign.saved_revision.expected_at(&manifest) {
        Some(expected) => expected != before,
        None => campaign_from_ron(&original)? != *campaign,
    };
    if manifest_changed {
        return Err(FileError::Invalid(
            "campaign changed on disk; reopen it before adding a scene".into(),
        )
        .into());
    }
    let entry = scene_path(registry, file);
    if entry.try_exists()? {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "registry filename already exists",
        )
        .into());
    }
    let mut updated = campaign.clone();
    let id = updated.add_scene_copy(scene, Some(file.to_owned()));
    let after = campaign_to_ron(&updated)?;
    let intent = Intent {
        campaign: campaign_file.to_owned(),
        registry: file.to_owned(),
        before,
        after: digest(&after),
    };
    let text = ron::to_string(&intent).map_err(|e| FileError::Invalid(e.to_string()))?;
    let stage = journal.join("stage");
    atomic_write(&stage, scene_to_ron(scene)?.as_bytes())?;
    atomic_write(&journal.join("before"), original.as_bytes())?;
    atomic_write(&journal.join("intent"), text.as_bytes())?;
    if let Err(error) = atomic_write(&manifest, after.as_bytes()) {
        forget(&journal)?;
        return Err(error.into());
    }
    if let Err(error) = publish(&stage, &entry) {
        reconcile(&journal, registry, campaigns, &intent)?;
        return Err(error);
    }
    updated.saved_revision.remember(manifest, intent.after);
    *campaign = updated;
    // A completed move already committed the pair. Cleanup is safe to repeat on startup.
    let _ = forget(&journal);
    Ok(id)
}

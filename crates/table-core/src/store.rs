//! The registry folder on disk: one `.ron` file per scene, deleted scenes moved to `trash`
//! inside it, scenes from other GMs copied in after a check.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::audio::audio_dir;
use crate::campaign::Campaign;
use crate::files::{
    FileError, MAX_FILE_BYTES, atomic_write, campaign_from_ron, campaign_to_ron, scene_from_ron,
    scene_to_ron,
};
use crate::registry::{SceneEntry, file_name_for};
use crate::scene::Scene;

mod campaign_entry;
pub use campaign_entry::{
    add_registry_campaign_entry, load_registry_and_campaigns, recover_campaign_entry,
};

/// Extension of scene files.
pub const SCENE_EXT: &str = "ron";
/// Folder inside the registry where deleted scenes wait.
pub const TRASH: &str = "trash";

/// Editors clone campaigns before making changes. Each clone keeps its own last-seen version.
#[derive(Debug, Default)]
pub(crate) struct SavedRevision(Mutex<Option<(PathBuf, String)>>);

impl SavedRevision {
    fn current(&self) -> std::sync::MutexGuard<'_, Option<(PathBuf, String)>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn remember(&self, path: PathBuf, digest: String) {
        *self.current() = Some((path, digest));
    }

    fn expected_at(&self, path: &Path) -> Option<String> {
        if let Some((source, expected)) = self.current().as_ref()
            && (source == path
                || source
                    .canonicalize()
                    .ok()
                    .zip(path.canonicalize().ok())
                    .is_some_and(|(source, target)| source == target))
        {
            return Some(expected.clone());
        }
        None
    }

    fn verify(&self, path: &Path) -> Result<(), StoreError> {
        if let Some(expected) = self.expected_at(path)
            && campaign_entry::manifest_digest(path)?.as_ref() != Some(&expected)
        {
            return Err(FileError::Invalid(
                "campaign changed on disk; reopen it before saving".into(),
            )
            .into());
        }
        Ok(())
    }
}

impl Clone for SavedRevision {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.current().clone()))
    }
}

// Campaign equality compares game data, including across serialization and migration.
impl PartialEq for SavedRevision {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for SavedRevision {}

/// Why a registry file could not be read or written.
#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    File(FileError),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::File(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<FileError> for StoreError {
    fn from(e: FileError) -> Self {
        Self::File(e)
    }
}

/// The scene files directly in a folder, by name without the extension.
fn scene_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(String, PathBuf)> = read
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == SCENE_EXT))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_owned(), p)))
        .collect();
    files.sort();
    files
}

/// A file name for `name` that no file of the folder has, readable or not: a damaged file or
/// one from a newer program must never be replaced by a new scene or campaign.
#[must_use]
pub fn free_file_name(dir: &Path, name: &str) -> String {
    let taken: Vec<String> = scene_files(dir).into_iter().map(|(n, _)| n).collect();
    file_name_for(name, &taken)
}

/// Reads a file's text, refusing one too large before reading it all.
fn read_checked(path: &Path) -> Result<String, StoreError> {
    let len = std::fs::metadata(path)?.len();
    if usize::try_from(len).map_or(true, |n| n > MAX_FILE_BYTES) {
        return Err(FileError::TooLarge {
            bytes: usize::try_from(len).unwrap_or(usize::MAX),
        }
        .into());
    }
    Ok(std::fs::read_to_string(path)?)
}

/// Reads a scene file, refusing one too large before reading it all.
///
/// # Errors
/// Returns an error for unreadable files, invalid scenes and unsupported formats.
pub fn read_scene(path: &Path) -> Result<Scene, StoreError> {
    Ok(scene_from_ron(&read_checked(path)?)?)
}

// A path may have been replaced by another version of the editor since load.
fn check_existing_format(path: &Path, supported: u32) -> Result<(), StoreError> {
    match read_checked(path) {
        Ok(text) => {
            let version = crate::files::read_format(&text, supported)?;
            if version == 0 || (supported == crate::files::SCENE_FORMAT && version == 6) {
                return Err(FileError::Invalid("unsupported existing file".into()).into());
            }
            Ok(())
        }
        Err(StoreError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Scenes read from a folder with their entries, and the files that failed with why.
pub type Loaded = (Vec<(SceneEntry, Scene)>, Vec<(String, StoreError)>);

/// Every scene in the registry folder, and the files that could not be read with why.
/// A missing folder is an empty registry.
#[must_use]
pub fn load_registry(dir: &Path) -> Loaded {
    let mut loaded = Vec::new();
    let mut errors = Vec::new();
    for (file, path) in scene_files(dir) {
        match read_scene(&path) {
            Ok(scene) => loaded.push((SceneEntry::of(file, &scene), scene)),
            Err(e) => errors.push((file, e)),
        }
    }
    (loaded, errors)
}

/// Writes a scene into the registry folder as `file.ron`, creating the folder if needed.
///
/// # Errors
/// Any I/O error; an old file of that name is then untouched.
pub fn save_scene(dir: &Path, file: &str, scene: &Scene) -> Result<(), StoreError> {
    std::fs::create_dir_all(dir)?;
    let text = scene_to_ron(scene)?;
    let path = scene_path(dir, file);
    check_existing_format(&path, crate::files::SCENE_FORMAT)?;
    atomic_write(&path, text.as_bytes())?;
    Ok(())
}

/// Publishes a complete registry entry only if the filename is still available.
///
/// # Errors
/// Returns an error for invalid scenes, filesystem failures and filename collisions.
pub fn create_scene(dir: &Path, file: &str, scene: &Scene) -> Result<(), StoreError> {
    let text = scene_to_ron(scene)?;
    create_manifest(dir, file, &text)
}

fn create_manifest(dir: &Path, file: &str, text: &str) -> Result<(), StoreError> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(text.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(scene_path(dir, file))
        .map_err(|e| e.error)?;
    Ok(())
}

/// Moves a scene to the trash folder. A scene already there under that name is kept: the
/// newcomer gets a number.
///
/// # Errors
/// Any I/O error.
pub fn trash_scene(dir: &Path, file: &str) -> Result<(), StoreError> {
    let bin = dir.join(TRASH);
    std::fs::create_dir_all(&bin)?;
    let taken: Vec<String> = scene_files(&bin).into_iter().map(|(n, _)| n).collect();
    let name = file_name_for(file, &taken);
    std::fs::rename(scene_path(dir, file), scene_path(&bin, &name))?;
    Ok(())
}

/// The names of the scenes in the trash.
#[must_use]
pub fn trashed(dir: &Path) -> Vec<String> {
    scene_files(&dir.join(TRASH))
        .into_iter()
        .map(|(n, _)| n)
        .collect()
}

/// Puts a scene back from the trash, under a free name; returns that name.
///
/// # Errors
/// Any I/O error, or no such scene in the trash.
pub fn restore_scene(dir: &Path, file: &str) -> Result<String, StoreError> {
    let from = scene_path(&dir.join(TRASH), file);
    if !from.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no such scene in the trash",
        )
        .into());
    }
    let taken: Vec<String> = scene_files(dir).into_iter().map(|(n, _)| n).collect();
    let name = file_name_for(file, &taken);
    std::fs::rename(from, scene_path(dir, &name))?;
    Ok(name)
}

/// Copies a scene file made by another GM into the registry after checking it whole; the
/// copy is named after the scene. Returns its file name.
///
/// # Errors
/// The file is too large, not a scene, from a newer program or broken; or an I/O error.
pub fn import_scene(dir: &Path, source: &Path) -> Result<String, StoreError> {
    let scene = read_scene(source)?;
    let name = free_file_name(dir, &scene.name);
    create_scene(dir, &name, &scene)?;
    Ok(name)
}

/// Campaigns read from a folder by file name, and the files that failed with why.
pub type LoadedCampaigns = (Vec<(String, Campaign)>, Vec<(String, StoreError)>);

/// Every campaign in the campaigns folder; a missing folder has none. A deleted campaign is
/// moved to its `trash` with [`trash_campaign`].
#[must_use]
pub fn load_campaigns(dir: &Path) -> LoadedCampaigns {
    let mut loaded = Vec::new();
    let mut errors = Vec::new();
    for (file, path) in scene_files(dir) {
        match read_checked(&path).and_then(|text| {
            let campaign = campaign_from_ron(&text)?;
            campaign
                .saved_revision
                .remember(path.canonicalize()?, campaign_entry::digest(&text));
            Ok(campaign)
        }) {
            Ok(campaign) => loaded.push((file, campaign)),
            Err(e) => errors.push((file, e)),
        }
    }
    (loaded, errors)
}

/// Moves a campaign and its audio directory to the campaign trash under the same stem.
///
/// # Errors
/// An I/O error. If moving the manifest fails, the audio directory is moved back.
pub fn trash_campaign(dir: &Path, file: &str) -> Result<(), StoreError> {
    let _writer = campaign_entry::manifest_lock(dir, file)?;
    let source = audio_dir(dir, file);
    if !source.try_exists()? {
        return trash_scene(dir, file);
    }
    let bin = dir.join(TRASH);
    std::fs::create_dir_all(&bin)?;
    let mut taken: Vec<String> = scene_files(&bin)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    taken.extend(
        std::fs::read_dir(&bin)?
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                (path.extension()? == "audio")
                    .then(|| path.file_stem()?.to_str().map(str::to_owned))
                    .flatten()
            }),
    );
    let name = file_name_for(file, &taken);
    let target = audio_dir(&bin, &name);
    std::fs::rename(&source, &target)?;
    if let Err(error) = std::fs::rename(scene_path(dir, file), scene_path(&bin, &name)) {
        if let Err(rollback) = std::fs::rename(&target, &source) {
            return Err(std::io::Error::other(format!(
                "Could not move the campaign ({error}). Could not move its audio back from {} ({rollback})",
                target.display()
            ))
            .into());
        }
        return Err(error.into());
    }
    Ok(())
}

/// Writes a campaign as `file.ron`, creating the folder if needed.
///
/// # Errors
/// I/O errors, a busy manifest or a campaign that another editor changed after loading.
pub fn save_campaign(dir: &Path, file: &str, campaign: &Campaign) -> Result<(), StoreError> {
    let _writer = campaign_entry::manifest_lock(dir, file)?;
    let path = scene_path(&dir.canonicalize()?, file);
    campaign.saved_revision.verify(&path)?;
    check_existing_format(&path, crate::files::CAMPAIGN_FORMAT)?;
    let text = campaign_to_ron(campaign)?;
    atomic_write(&path, text.as_bytes())?;
    campaign
        .saved_revision
        .remember(path, campaign_entry::digest(&text));
    Ok(())
}

/// Creates a new campaign under the filename previously chosen by its editor.
///
/// # Errors
/// Returns an error if the filename is taken, the manifest is busy, or saving fails.
pub fn create_campaign(dir: &Path, file: &str, campaign: &Campaign) -> Result<(), StoreError> {
    let _writer = campaign_entry::manifest_lock(dir, file)?;
    let path = scene_path(&dir.canonicalize()?, file);
    let text = campaign_to_ron(campaign)?;
    create_manifest(dir, file, &text)?;
    campaign
        .saved_revision
        .remember(path, campaign_entry::digest(&text));
    Ok(())
}

/// Path of a scene file in a folder.
#[must_use]
pub fn scene_path(dir: &Path, file: &str) -> PathBuf {
    dir.join(format!("{file}.{SCENE_EXT}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::scene_to_ron;
    use crate::grid::GridSize;
    use crate::scene::ThemeId;

    fn scene(name: &str) -> Scene {
        Scene::new(name, GridSize::new(8, 6).unwrap(), ThemeId(1))
    }

    #[test]
    fn saved_scenes_load_back_with_their_entries() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Сцены");
        save_scene(&root, "Таверна", &scene("Таверна")).unwrap();
        save_scene(&root, "Склеп", &scene("Склеп")).unwrap();
        let (mut loaded, errors) = load_registry(&root);
        assert!(errors.is_empty(), "{errors:?}");
        loaded.sort_by(|a, b| a.0.file.cmp(&b.0.file));
        let files: Vec<&str> = loaded.iter().map(|(e, _)| e.file.as_str()).collect();
        assert_eq!(files, ["Склеп", "Таверна"]);
        assert_eq!(loaded[1].1, scene("Таверна"));
    }

    #[test]
    fn a_new_name_never_takes_the_place_of_a_file_that_failed_to_load() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Новая сцена.ron"), "из новой версии").unwrap();
        assert_eq!(free_file_name(dir.path(), "Новая сцена"), "Новая сцена (2)");
        // Case does not matter on Windows.
        std::fs::write(dir.path().join("ТАВЕРНА.ron"), "битый").unwrap();
        assert_eq!(free_file_name(dir.path(), "таверна"), "таверна (2)");
        assert_eq!(free_file_name(dir.path(), "Склеп"), "Склеп");
    }

    #[test]
    fn a_missing_folder_is_an_empty_registry() {
        let dir = tempfile::tempdir().unwrap();
        let (loaded, errors) = load_registry(&dir.path().join("нет"));
        assert!(loaded.is_empty() && errors.is_empty());
    }

    #[test]
    fn broken_files_are_reported_and_others_still_load() {
        let dir = tempfile::tempdir().unwrap();
        save_scene(dir.path(), "good", &scene("Хорошая")).unwrap();
        std::fs::write(dir.path().join("bad.ron"), "не сцена").unwrap();
        std::fs::write(dir.path().join("notes.txt"), "не трогать").unwrap();
        let (loaded, errors) = load_registry(dir.path());
        assert_eq!(loaded.len(), 1);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].0, "bad");
    }

    #[test]
    fn deleted_scenes_wait_in_the_trash_and_come_back() {
        let dir = tempfile::tempdir().unwrap();
        save_scene(dir.path(), "Башня", &scene("Башня")).unwrap();
        trash_scene(dir.path(), "Башня").unwrap();
        assert!(
            load_registry(dir.path()).0.is_empty(),
            "not in the registry"
        );
        assert_eq!(trashed(dir.path()), ["Башня"]);
        // A second scene of that name deleted later does not overwrite the first.
        save_scene(dir.path(), "Башня", &scene("Башня 2")).unwrap();
        trash_scene(dir.path(), "Башня").unwrap();
        let mut bin = trashed(dir.path());
        bin.sort();
        assert_eq!(bin, ["Башня", "Башня (2)"]);
        let back = restore_scene(dir.path(), "Башня").unwrap();
        assert_eq!(back, "Башня");
        assert_eq!(load_registry(dir.path()).0.len(), 1);
        assert!(restore_scene(dir.path(), "нет такой").is_err());
    }

    #[test]
    fn campaigns_are_saved_loaded_and_trashed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Кампании");
        assert_eq!(load_campaigns(&root).0.len(), 0);
        let mut campaign = Campaign::new("Проклятие Страда");
        let id = campaign.add_scene_copy(&scene("Деревня"), Some("Деревня".into()));
        campaign.open_scene(id);
        save_campaign(&root, "Проклятие", &campaign).unwrap();
        std::fs::write(root.join("сломана.ron"), "(format: 1)").unwrap();
        let (loaded, errors) = load_campaigns(&root);
        assert_eq!(loaded, [("Проклятие".to_owned(), campaign)]);
        assert_eq!(errors.len(), 1);
        trash_scene(&root, "Проклятие").unwrap();
        assert_eq!(load_campaigns(&root).0.len(), 0);
        assert_eq!(trashed(&root), ["Проклятие"]);
    }

    #[test]
    fn imports_are_checked_and_named_after_the_scene() {
        let dir = tempfile::tempdir().unwrap();
        let reg = dir.path().join("reg");
        save_scene(&reg, "Пещера", &scene("Пещера")).unwrap();
        let incoming = dir.path().join("от друга.ron");
        std::fs::write(&incoming, scene_to_ron(&scene("Пещера")).unwrap()).unwrap();
        let name = import_scene(&reg, &incoming).unwrap();
        assert_eq!(name, "Пещера (2)", "the registry's own scene is kept");
        assert_eq!(load_registry(&reg).0.len(), 2);
        let junk = dir.path().join("junk.ron");
        std::fs::write(&junk, "(format: 1, scene: ())").unwrap();
        assert!(matches!(
            import_scene(&reg, &junk),
            Err(StoreError::File(_))
        ));
        assert_eq!(load_registry(&reg).0.len(), 2, "nothing written");
    }
}

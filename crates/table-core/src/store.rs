//! The registry folder on disk: one `.ron` file per scene, deleted scenes moved to `trash`
//! inside it, scenes from other GMs copied in after a check.

use std::path::{Path, PathBuf};

use crate::files::FileError;
use crate::registry::SceneEntry;
use crate::scene::Scene;

/// Extension of scene files.
pub const SCENE_EXT: &str = "ron";
/// Folder inside the registry where deleted scenes wait.
pub const TRASH: &str = "trash";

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

/// Every scene in the registry folder, and the files that could not be read with why.
/// A missing folder is an empty registry.
#[must_use]
pub fn load_registry(dir: &Path) -> (Vec<(SceneEntry, Scene)>, Vec<(String, StoreError)>) {
    let _ = dir;
    todo!()
}

/// Writes a scene into the registry folder as `file.ron`, creating the folder if needed.
///
/// # Errors
/// Any I/O error; an old file of that name is then untouched.
pub fn save_scene(dir: &Path, file: &str, scene: &Scene) -> Result<(), StoreError> {
    let _ = (dir, file, scene);
    todo!()
}

/// Moves a scene to the trash folder. A scene already there under that name is kept: the
/// newcomer gets a number.
///
/// # Errors
/// Any I/O error.
pub fn trash_scene(dir: &Path, file: &str) -> Result<(), StoreError> {
    let _ = (dir, file);
    todo!()
}

/// The names of the scenes in the trash.
#[must_use]
pub fn trashed(dir: &Path) -> Vec<String> {
    let _ = dir;
    todo!()
}

/// Puts a scene back from the trash, under a free name; returns that name.
///
/// # Errors
/// Any I/O error, or no such scene in the trash.
pub fn restore_scene(dir: &Path, file: &str) -> Result<String, StoreError> {
    let _ = (dir, file);
    todo!()
}

/// Copies a scene file made by another GM into the registry after checking it whole; the
/// copy is named after the scene. Returns its file name.
///
/// # Errors
/// The file is too large, not a scene, from a newer program or broken; or an I/O error.
pub fn import_scene(dir: &Path, source: &Path) -> Result<String, StoreError> {
    let _ = (dir, source);
    todo!()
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

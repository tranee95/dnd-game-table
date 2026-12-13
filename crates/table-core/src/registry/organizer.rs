//! Local organization of registry entries, independent of portable scene files.
use super::{SceneEntry, TileLayout, TileRect};
use crate::screens::{MARGIN, tiles_below_header};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::Path, time::UNIX_EPOCH};

#[derive(Debug, Default, PartialEq, Eq, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Organizer {
    pub folders: Vec<String>,
    membership: BTreeMap<String, String>,
    created: BTreeMap<String, u64>,
    pub last: Option<String>,
    pub by_name: bool,
    pub ascending: bool,
}

impl Organizer {
    /// Apply one edit to the current on-disk state while holding the registry writer lock.
    ///
    /// # Errors
    /// Reports lock, decoding and write failures without replacing unreadable state.
    pub fn edit(dir: &Path, change: impl FnOnce(&mut Self) -> io::Result<()>) -> io::Result<Self> {
        let dir = dir.join(".registry");
        fs::create_dir_all(&dir)?;
        let writer = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("lock"))?;
        writer.try_lock().map_err(io::Error::from)?;
        let path = dir.join("organization.ron");
        let mut state: Self = match fs::read_to_string(&path) {
            Ok(text) => ron::from_str(&text).map_err(io::Error::other)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(error) => return Err(error),
        };
        let before = state.clone();
        change(&mut state)?;
        if state != before {
            let text = ron::to_string(&state).map_err(io::Error::other)?;
            crate::files::atomic_write(&path, text.as_bytes())?;
        }
        Ok(state)
    }

    pub fn discover(&mut self, dir: &Path, entry: &SceneEntry) {
        if self.created.contains_key(&entry.file) {
            return;
        }
        if let Ok(meta) = fs::metadata(crate::store::scene_path(dir, &entry.file))
            && let Ok(date) = meta.created().or_else(|_| meta.modified())
            && let Ok(age) = date.duration_since(UNIX_EPOCH)
            && let Ok(ms) = u64::try_from(age.as_millis())
        {
            self.created.insert(entry.file.clone(), ms);
        }
    }

    /// # Errors
    /// Rejects empty and duplicate folder names.
    pub fn add_folder(&mut self, name: &str) -> io::Result<()> {
        let name = name.trim();
        self.validate_name(name, None)?;
        self.folders.push(name.to_owned());
        Ok(())
    }

    fn validate_name(&self, name: &str, original: Option<&str>) -> io::Result<()> {
        if name.is_empty()
            || self
                .folders
                .iter()
                .any(|f| Some(f.as_str()) != original && f.to_lowercase() == name.to_lowercase())
        {
            return Err(io::Error::other(crate::tr!(
                "Введите уникальное название папки",
                "Enter a unique folder name"
            )));
        }
        Ok(())
    }

    fn folder_index(&self, name: &str) -> io::Result<usize> {
        self.folders
            .iter()
            .position(|f| f == name)
            .ok_or_else(|| io::Error::other(crate::tr!("Папка не найдена", "Folder not found")))
    }

    /// # Errors
    /// Rejects missing source folders and empty or conflicting new names.
    pub fn rename_folder(&mut self, original: &str, name: &str) -> io::Result<()> {
        let index = self.folder_index(original)?;
        let name = name.trim();
        self.validate_name(name, Some(original))?;
        name.clone_into(&mut self.folders[index]);
        for folder in self
            .membership
            .values_mut()
            .filter(|folder| folder.as_str() == original)
        {
            name.clone_into(folder);
        }
        Ok(())
    }

    /// # Errors
    /// Returns an error if the folder no longer exists.
    pub fn delete_folder(&mut self, name: &str) -> io::Result<()> {
        let index = self.folder_index(name)?;
        self.folders.remove(index);
        self.membership.retain(|_, folder| folder != name);
        Ok(())
    }

    pub fn forget(&mut self, file: &str) {
        self.created.remove(file);
        self.membership.remove(file);
        if self.last.as_deref() == Some(file) {
            self.last = None;
        }
    }

    /// # Errors
    /// Reports a missing destination.
    pub fn move_to(&mut self, file: &str, folder: Option<&str>) -> io::Result<()> {
        if let Some(name) = folder {
            self.folder_index(name)?;
            self.membership.insert(file.into(), name.into());
        } else {
            self.membership.remove(file);
        }
        Ok(())
    }

    pub fn arrange(&self, entries: &mut Vec<&SceneEntry>, filter: Option<&str>) {
        if let Some(folder) = filter {
            entries.retain(|e| self.membership.get(&e.file).map_or("", String::as_str) == folder);
        }
        entries.sort_by_cached_key(|e| {
            (
                if self.by_name {
                    None
                } else {
                    self.created.get(&e.file).copied()
                },
                e.name.to_lowercase(),
                e.file.clone(),
            )
        });
        if !self.ascending {
            entries.reverse();
        }
    }

    #[must_use]
    pub fn date(&self, file: &str) -> Option<String> {
        self.date_with_offset(file, |instant| {
            time::UtcOffset::local_offset_at(instant).ok()
        })
    }

    fn date_with_offset(
        &self,
        file: &str,
        offset_at: impl FnOnce(time::OffsetDateTime) -> Option<time::UtcOffset>,
    ) -> Option<String> {
        let instant = time::OffsetDateTime::from_unix_timestamp_nanos(
            i128::from(*self.created.get(file)?) * 1_000_000,
        )
        .ok()?;
        let date = instant.checked_to_offset(offset_at(instant)?)?;
        Some(format!(
            "{:02}.{:02}.{}",
            date.day(),
            u8::from(date.month()),
            date.year()
        ))
    }
}

#[must_use]
pub fn sidebar(width: f32) -> f32 {
    (width * 0.30).min(184.0)
}
#[must_use]
pub fn extra_toolbar_height(width: f32) -> f32 {
    if width < 780.0 { 42.0 } else { 0.0 }
}
#[must_use]
pub fn search_field(width: f32, row: TileRect) -> TileRect {
    let extra = if width < 780.0 { 0.0 } else { 320.0 };
    TileRect {
        x: row.x + sidebar(width),
        w: row.w - sidebar(width) - extra,
        ..row
    }
}
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn folder_capacity(height: f32, search_y: f32) -> usize {
    ((height - 56.0 - search_y - 116.0 + 4.0) / 36.0)
        .floor()
        .max(0.0) as usize
}
pub const BANNER: f32 = 76.0;

#[must_use]
pub fn grid(width: f32, height: f32, count: usize, scroll: f32, top: f32) -> TileLayout {
    let mut layout = tiles_below_header(width - sidebar(width), height, count, scroll, top);
    layout.left += sidebar(width);
    layout
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    All,
    Unfiled,
    Create,
    Folder(usize),
    Resume,
    Sort,
    Direction,
    ByName(bool),
    Ascending(bool),
    Trash,
}

impl Control {
    #[must_use]
    pub fn label(self, state: &Organizer) -> &str {
        match self {
            Self::All => crate::tr!("Все сцены", "All scenes"),
            Self::Create => crate::tr!("Папки   +", "Folders   +"),
            Self::Unfiled => crate::tr!("Без папки", "Unfiled"),
            Self::Trash => crate::tr!("Корзина", "Trash"),
            Self::Resume => crate::tr!("Продолжить", "Continue"),
            Self::Folder(i) => state.folders.get(i).map_or("", String::as_str),
            Self::Sort => Self::ByName(state.by_name).label(state),
            Self::Direction => Self::Ascending(state.ascending).label(state),
            Self::ByName(true) => crate::tr!("По названию", "By name"),
            Self::ByName(false) => crate::tr!("По дате создания", "By creation date"),
            Self::Ascending(a) => match (state.by_name, a) {
                (true, true) => crate::tr!("А → Я", "A → Z"),
                (true, false) => crate::tr!("Я → А", "Z → A"),
                (false, true) => crate::tr!("Сначала старые", "Oldest first"),
                (false, false) => crate::tr!("Сначала новые", "Newest first"),
            },
        }
    }
}

#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn controls(
    width: f32,
    height: f32,
    search: TileRect,
    folders: usize,
    first: usize,
    resume: bool,
) -> Vec<(Control, TileRect)> {
    let row = |y| TileRect {
        x: MARGIN,
        y,
        w: sidebar(width) - 10.0,
        h: 32.0,
    };
    let mut result = vec![
        (Control::All, row(search.y)),
        (Control::Unfiled, row(search.y + 36.0)),
        (Control::Create, row(search.y + 80.0)),
        (Control::Trash, row(height - 50.0)),
    ];
    let capacity = folder_capacity(height, search.y);
    let first = first.min(folders.saturating_sub(capacity));
    for i in first..folders {
        let r = row(search.y + 116.0 + (i - first) as f32 * 36.0);
        if r.y + r.h > height - 56.0 {
            break;
        }
        result.push((Control::Folder(i), r));
    }
    let right = width - MARGIN;
    let sort_y = search.y + extra_toolbar_height(width);
    let controls_width = (right - MARGIN - sidebar(width)).min(310.0);
    let half = (controls_width - 6.0) / 2.0;
    result.push((
        Control::Sort,
        TileRect {
            x: right - controls_width,
            y: sort_y,
            w: half,
            h: search.h,
        },
    ));
    result.push((
        Control::Direction,
        TileRect {
            x: right - half,
            y: sort_y,
            w: half,
            h: search.h,
        },
    ));
    if resume {
        result.push((
            Control::Resume,
            TileRect {
                x: right - 146.0,
                y: search.y - 58.0,
                w: 146.0,
                h: 38.0,
            },
        ));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_date_crosses_midnight_in_both_directions() {
        let mut state = Organizer::default();
        for (ms, hours, expected) in [
            (1_767_225_599_999, 8, "01.01.2026"),
            (1_767_225_600_000, -5, "31.12.2025"),
        ] {
            state.created.insert("scene".into(), ms);
            let date = state.date_with_offset("scene", |instant| {
                assert_eq!(instant.unix_timestamp_nanos(), i128::from(ms) * 1_000_000);
                time::UtcOffset::from_hms(hours, 0, 0).ok()
            });
            assert_eq!(date.as_deref(), Some(expected));
        }
    }
}

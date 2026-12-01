//! Application preferences and display assignment, independent of the window backend.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::registry::TileRect;

#[must_use]
pub fn settings_gear(width: f32) -> TileRect {
    TileRect {
        x: width - 64.0,
        y: 16.0,
        w: 48.0,
        h: 44.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingButton {
    Back,
    Language(Language),
    Folder,
    DefaultFolder,
    Gm(Option<usize>),
    Table(Option<usize>),
    Previous,
    Next,
}

#[derive(Debug)]
pub struct SettingsLayout {
    pub left: f32,
    pub first: usize,
    pub rows: usize,
    pub buttons: Vec<(SettingButton, TileRect)>,
}

#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub fn settings_layout(width: f32, height: f32, count: usize, page: usize) -> SettingsLayout {
    use SettingButton::{
        Back, DefaultFolder, Folder, Gm, Language as SelectLanguage, Next, Previous, Table,
    };
    let w = (width - 32.0).clamp(380.0, 760.0);
    let left = (width - w) / 2.0;
    let roles = left + w - 208.0;
    let rows = ((height - 362.0) / 38.0).floor().clamp(1.0, 12.0) as usize;
    let last = count.saturating_sub(1) / rows;
    let page = page.min(last);
    let first = page * rows;
    let mut buttons = Vec::new();
    let mut button = |action, x, y, w| buttons.push((action, TileRect { x, y, w, h: 32.0 }));
    button(Back, left + w - 100.0, 22.0, 100.0);
    button(SelectLanguage(Language::Russian), left, 95.0, 108.0);
    button(SelectLanguage(Language::English), left + 116.0, 95.0, 108.0);
    button(Folder, left, 190.0, 148.0);
    button(DefaultFolder, left + 156.0, 190.0, 152.0);
    button(Gm(None), roles, 278.0, 100.0);
    button(Table(None), roles + 108.0, 278.0, 100.0);
    for (row, index) in (first..count.min(first + rows)).enumerate() {
        let y = 316.0 + row as f32 * 38.0;
        button(Gm(Some(index)), roles, y, 100.0);
        button(Table(Some(index)), roles + 108.0, y, 100.0);
    }
    let footer = 316.0 + rows as f32 * 38.0;
    if page > 0 {
        button(Previous, roles, footer, 100.0);
    }
    if page < last {
        button(Next, roles + 108.0, footer, 100.0);
    }
    SettingsLayout {
        left,
        first,
        rows,
        buttons,
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    Russian,
    English,
}

impl Language {
    #[must_use]
    pub const fn text<'a>(self, russian: &'a str, english: &'a str) -> &'a str {
        match self {
            Self::Russian => russian,
            Self::English => english,
        }
    }
}

// The desktop application has one interface language. Rules and saved values stay independent.
static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_language(language: Language) {
    ENGLISH.store(language == Language::English, Ordering::Relaxed);
}

#[must_use]
pub fn language() -> Language {
    if ENGLISH.load(Ordering::Relaxed) {
        Language::English
    } else {
        Language::Russian
    }
}

#[macro_export]
macro_rules! tr {
    ($russian:expr, $english:expr) => {
        $crate::preferences::language().text($russian, $english)
    };
}

#[macro_export]
macro_rules! tr_format {
    ($russian:literal, $english:literal $(, $arg:expr)* $(,)?) => {
        match $crate::preferences::language() {
            $crate::preferences::Language::Russian => format!($russian $(, $arg)*),
            $crate::preferences::Language::English => format!($english $(, $arg)*),
        }
    };
}

/// The display name can be duplicated or absent. Include its desktop position and size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayId {
    pub name: String,
    pub position: [i32; 2],
    pub size: [u32; 2],
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: Language,
    pub data_dir: Option<PathBuf>,
    pub gm_display: Option<DisplayId>,
    pub table_display: Option<DisplayId>,
}

impl Preferences {
    /// # Errors
    /// The preferences file could not be read or parsed.
    pub fn load(path: &Path) -> io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        ron::from_str(&text).map_err(io::Error::other)
    }
}

/// # Errors
/// The preferences could not be serialized or written to disk.
pub fn save_preferences(path: &Path, preferences: &Preferences) -> io::Result<()> {
    let text = ron::ser::to_string_pretty(preferences, ron::ser::PrettyConfig::default())
        .map_err(io::Error::other)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    crate::files::atomic_write(path, text.as_bytes())
}

/// Returns the indices of the GM and player displays. Both share one display when needed.
#[must_use]
pub fn choose_displays(
    displays: &[DisplayId],
    primary: Option<usize>,
    gm: Option<&DisplayId>,
    table: Option<&DisplayId>,
) -> Option<(usize, usize)> {
    match displays {
        [] => return None,
        [_] => return Some((0, 0)),
        _ => {}
    }
    let find = |id: Option<&DisplayId>| {
        let id = id?;
        displays.iter().position(|d| d == id).or_else(|| {
            let mut matches = displays
                .iter()
                .enumerate()
                .filter(|(_, d)| d.name == id.name);
            let (index, _) = matches.next()?;
            (!id.name.is_empty() && matches.next().is_none()).then_some(index)
        })
    };
    let other = |index: usize| usize::from(index == 0);
    let primary = primary.filter(|&i| i < displays.len()).unwrap_or(0);
    let table = find(table);
    let gm = find(gm).unwrap_or_else(|| {
        if table == Some(primary) {
            other(primary)
        } else {
            primary
        }
    });
    Some((gm, table.filter(|&i| i != gm).unwrap_or_else(|| other(gm))))
}

//! The scene registry: every scene the GM has made or imported, shown as tiles to pick from.
//! This module holds what the tiles show, how the search narrows them and where each tile
//! lies; reading and writing the files is in [`crate::store`].

pub mod organizer;
use crate::scene::{Scene, ThemeId};

/// What a registry tile needs to know about a scene without holding all of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneEntry {
    /// File name without the extension, unique in the registry folder.
    pub file: String,
    pub name: String,
    pub tags: Vec<String>,
    pub theme: ThemeId,
    pub cols: u32,
    pub rows: u32,
}

impl SceneEntry {
    #[must_use]
    pub fn of(file: impl Into<String>, scene: &Scene) -> Self {
        Self {
            file: file.into(),
            name: scene.name.clone(),
            tags: scene.tags.clone(),
            theme: scene.theme,
            cols: scene.grid().cols(),
            rows: scene.grid().rows(),
        }
    }
}

/// Every word of `text` must be found, ignoring case, in the scene's name, one of its tags
/// or its theme's name. A word starting with `#` must be a whole tag.
#[must_use]
pub fn matches(entry: &SceneEntry, text: &str, theme_names: &[String]) -> bool {
    let name = entry.name.to_lowercase();
    let tags: Vec<String> = entry.tags.iter().map(|t| t.to_lowercase()).collect();
    let theme = theme_names
        .get(usize::from(entry.theme.0))
        .map(|t| t.to_lowercase())
        .unwrap_or_default();
    text.split_whitespace().all(|word| {
        let word = word.to_lowercase();
        match word.strip_prefix('#') {
            Some(tag) => tags.iter().any(|t| t == tag),
            None => {
                name.contains(&word)
                    || theme.contains(&word)
                    || tags.iter().any(|t| t.contains(&word))
            }
        }
    })
}

/// The entries that match, sorted by name ignoring case.
#[must_use]
pub fn filtered<'a>(
    entries: &'a [SceneEntry],
    text: &str,
    theme_names: &[String],
) -> Vec<&'a SceneEntry> {
    let mut found: Vec<&SceneEntry> = entries
        .iter()
        .filter(|e| matches(e, text, theme_names))
        .collect();
    found.sort_by_cached_key(|e| (e.name.to_lowercase(), e.file.clone()));
    found
}

/// A file name for a scene called `name` that none of `taken` has (compared ignoring case,
/// as Windows does): characters Windows forbids become `_`, and a number is added if needed.
#[must_use]
pub fn file_name_for(name: &str, taken: &[String]) -> String {
    const MAX: usize = 60;
    const RESERVED: [&str; 26] = [
        "con", "prn", "aux", "nul", "conin$", "conout$", "com0", "com1", "com2", "com3", "com4",
        "com5", "com6", "com7", "com8", "com9", "lpt0", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5",
        "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .take(MAX)
        .collect();
    // Windows drops trailing dots and spaces; leading ones look odd in a folder.
    let mut base = cleaned
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_owned();
    if base.is_empty() {
        "Сцена".clone_into(&mut base);
    }
    // Windows treats `nul.txt` as the device too: only the part before the first dot counts.
    let stem = base.split('.').next().unwrap_or_default().to_lowercase();
    if RESERVED.contains(&stem.as_str()) {
        base.insert(0, '_');
    }
    let free = |candidate: &str| {
        let lower = candidate.to_lowercase();
        !taken.iter().any(|t| t.to_lowercase() == lower)
    };
    if free(&base) {
        return base;
    }
    // `taken` is finite, so a free number is found within its length plus one.
    (2..=taken.len() + 2)
        .map(|n| format!("{base} ({n})"))
        .find(|c| free(c))
        .unwrap_or(base)
}

/// Tags typed by the GM, separated by commas: trimmed, without empty ones or repeats.
#[must_use]
pub fn parse_tags(text: &str) -> Vec<String> {
    unique_names(text.split(','))
}

/// Trim names and preserve the first spelling of each distinct entry.
#[must_use]
pub fn unique_names<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in names.map(str::trim).filter(|t| !t.is_empty()) {
        if !tags.iter().any(|t| t.to_lowercase() == tag.to_lowercase()) {
            tags.push(tag.to_owned());
        }
    }
    tags
}

/// Side of a tile's preview and the space under it for the name and tags.
pub const TILE_WIDTH: f32 = 220.0;
pub const TILE_HEIGHT: f32 = 210.0;
pub const TILE_GAP: f32 = 16.0;

/// A rectangle in window pixels, top-left origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl TileRect {
    /// A fully visible rectangle, allowing for floating-point layout rounding.
    #[must_use]
    pub fn contains_rect(&self, other: Self) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.x + other.w <= self.x + self.w + 0.01
            && other.y + other.h <= self.y + self.h + 0.01
    }

    /// The point lies inside: left and top edges in, right and bottom out.
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// Where the tiles lie in an area of the window, row by row, scrolled by `scroll` pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileLayout {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub count: usize,
    pub scroll: f32,
}

impl TileLayout {
    /// How many tiles fit side by side; at least one.
    #[must_use]
    pub fn columns(&self) -> usize {
        // Whole tiles only; a narrow area still shows one column.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fit = ((self.width + TILE_GAP) / (TILE_WIDTH + TILE_GAP))
            .floor()
            .max(1.0) as usize;
        fit
    }

    fn rows(&self) -> usize {
        self.count.div_ceil(self.columns())
    }

    /// Where tile `i` is on screen, after scrolling.
    #[must_use]
    pub fn rect(&self, i: usize) -> TileRect {
        let cols = self.columns();
        #[allow(clippy::cast_precision_loss)]
        let (col, row) = ((i % cols) as f32, (i / cols) as f32);
        TileRect {
            x: self.left + col * (TILE_WIDTH + TILE_GAP),
            y: self.top + row * (TILE_HEIGHT + TILE_GAP) - self.scroll,
            w: TILE_WIDTH,
            h: TILE_HEIGHT,
        }
    }

    /// The tile under a point of the window, if it is on a tile and inside the area.
    #[must_use]
    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        let inside = x >= self.left
            && x < self.left + self.width
            && y >= self.top
            && y < self.top + self.height;
        if !inside {
            return None;
        }
        let (fx, fy) = (x - self.left, y - self.top + self.scroll);
        let (step_x, step_y) = (TILE_WIDTH + TILE_GAP, TILE_HEIGHT + TILE_GAP);
        if fx % step_x >= TILE_WIDTH || fy % step_y >= TILE_HEIGHT {
            return None;
        }
        // Both non-negative here.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (col, row) = ((fx / step_x) as usize, (fy / step_y) as usize);
        let i = row * self.columns() + col;
        (col < self.columns() && i < self.count).then_some(i)
    }

    /// How far the tiles can scroll: zero when they all fit.
    #[must_use]
    pub fn max_scroll(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let rows = self.rows() as f32;
        let content = (rows * (TILE_HEIGHT + TILE_GAP) - TILE_GAP).max(0.0);
        (content - self.height).max(0.0)
    }

    /// The same layout scrolled by `delta` pixels, kept between the top and the last row.
    #[must_use]
    pub fn scrolled(self, delta: f32) -> Self {
        let scroll = (self.scroll + delta).clamp(0.0, self.max_scroll());
        Self { scroll, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::GridSize;

    fn entry(file: &str, name: &str, tags: &[&str], theme: u16) -> SceneEntry {
        SceneEntry {
            file: file.to_owned(),
            name: name.to_owned(),
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            theme: ThemeId(theme),
            cols: 10,
            rows: 8,
        }
    }

    fn themes() -> Vec<String> {
        vec![
            "Светлая: таверна и дом".to_owned(),
            "Нейтральная: каменное подземелье".to_owned(),
            "Мрачная: склеп и пещера".to_owned(),
        ]
    }

    #[test]
    fn an_entry_shows_the_scene_name_tags_theme_and_size() {
        let mut s = Scene::new("Склеп", GridSize::new(30, 20).unwrap(), ThemeId(2));
        s.tags = vec!["нежить".to_owned()];
        let e = SceneEntry::of("sklep", &s);
        assert_eq!(e, entry("sklep", "Склеп", &["нежить"], 2).with_size(30, 20));
    }

    impl SceneEntry {
        fn with_size(mut self, cols: u32, rows: u32) -> Self {
            self.cols = cols;
            self.rows = rows;
            self
        }
    }

    #[test]
    fn search_finds_words_in_the_name_tags_and_theme() {
        let e = entry("a", "Таверна «Пони»", &["город", "ночь"], 0);
        let t = themes();
        assert!(matches(&e, "", &t), "an empty search shows everything");
        assert!(matches(&e, "пони", &t), "ignoring case");
        assert!(matches(&e, "ТАВЕРНА город", &t), "every word, anywhere");
        assert!(matches(&e, "светлая", &t), "the theme's name");
        assert!(matches(&e, "#ночь", &t), "a whole tag");
        assert!(!matches(&e, "#но", &t), "a tag word must be whole");
        assert!(!matches(&e, "пони склеп", &t), "every word must be found");
    }

    #[test]
    fn filtered_entries_come_sorted_by_name() {
        let all = vec![
            entry("c", "склеп", &[], 2),
            entry("a", "Башня", &[], 1),
            entry("b", "Арена", &["бой"], 1),
        ];
        let names: Vec<&str> = filtered(&all, "", &themes())
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(names, ["Арена", "Башня", "склеп"]);
        let found: Vec<&str> = filtered(&all, "нейтральная", &themes())
            .iter()
            .map(|e| e.file.as_str())
            .collect();
        assert_eq!(found, ["b", "a"]);
    }

    #[test]
    fn file_names_are_safe_for_windows_and_unique() {
        assert_eq!(file_name_for("Таверна", &[]), "Таверна");
        assert_eq!(
            file_name_for("Дом: 2/3 <старый>?", &[]),
            "Дом_ 2_3 _старый__"
        );
        assert_eq!(
            file_name_for("Таверна", &["таверна".to_owned()]),
            "Таверна (2)"
        );
        assert_eq!(
            file_name_for("Таверна", &["Таверна".to_owned(), "Таверна (2)".to_owned()]),
            "Таверна (3)"
        );
        assert_eq!(
            file_name_for("  ... ", &[]),
            "Сцена",
            "nothing left: a plain name"
        );
        assert_eq!(file_name_for("con", &[]), "_con", "a name Windows reserves");
        assert_eq!(
            file_name_for("nul.карта", &[]),
            "_nul.карта",
            "also before a dot"
        );
        assert_eq!(file_name_for("COM0", &[]), "_COM0");
        assert_eq!(file_name_for("conin$", &[]), "_conin$");
        let long = "Очень длинное название ".repeat(10);
        assert!(file_name_for(&long, &[]).chars().count() <= 60);
    }

    #[test]
    fn tags_are_trimmed_without_empty_ones_or_repeats() {
        assert_eq!(
            parse_tags(" город, ночь ,, Город,бой "),
            vec!["город".to_owned(), "ночь".to_owned(), "бой".to_owned()]
        );
        assert_eq!(parse_tags(" , "), Vec::<String>::new());
    }

    fn layout(count: usize) -> TileLayout {
        TileLayout {
            left: 20.0,
            top: 100.0,
            width: 1000.0,
            height: 500.0,
            count,
            scroll: 0.0,
        }
    }

    #[test]
    fn tiles_fill_rows_left_to_right() {
        let l = layout(10);
        // 1000 px wide: four tiles of 220 with gaps of 16.
        assert_eq!(l.columns(), 4);
        let first = l.rect(0);
        assert_eq!((first.x, first.y), (20.0, 100.0));
        assert_eq!((first.w, first.h), (TILE_WIDTH, TILE_HEIGHT));
        assert!((l.rect(1).x - (20.0 + TILE_WIDTH + TILE_GAP)).abs() < f32::EPSILON);
        assert!((l.rect(4).y - (100.0 + TILE_HEIGHT + TILE_GAP)).abs() < f32::EPSILON);
        assert!((l.rect(4).x - 20.0).abs() < f32::EPSILON);
        let narrow = TileLayout { width: 100.0, ..l };
        assert_eq!(narrow.columns(), 1, "always at least one column");
    }

    #[test]
    fn a_point_finds_its_tile_but_not_the_gaps_or_outside() {
        let l = layout(6);
        assert_eq!(l.at(30.0, 110.0), Some(0));
        let r = l.rect(5);
        assert_eq!(l.at(r.x + 5.0, r.y + 5.0), Some(5));
        assert_eq!(l.at(20.0 + TILE_WIDTH + 4.0, 110.0), None, "a gap");
        assert_eq!(l.at(r.x + 5.0, 99.0), None, "above the area");
        let past = l.rect(6);
        assert_eq!(l.at(past.x + 5.0, past.y + 5.0), None, "no tile there");
    }

    #[test]
    fn a_rect_holds_its_left_top_edge_but_not_its_right_bottom_one() {
        let r = TileRect {
            x: 10.0,
            y: 20.0,
            w: 30.0,
            h: 40.0,
        };
        assert!(r.contains(10.0, 20.0) && r.contains(39.0, 59.0));
        assert!(!r.contains(40.0, 30.0) && !r.contains(20.0, 60.0) && !r.contains(9.0, 30.0));
    }

    #[test]
    fn scrolling_stops_at_the_top_and_the_last_row() {
        let l = layout(20);
        // 5 rows of 226 = 1130 minus the gap, in 500 px.
        let rows = 5.0;
        let content = rows * (TILE_HEIGHT + TILE_GAP) - TILE_GAP;
        assert!((l.max_scroll() - (content - 500.0)).abs() < 1e-3);
        assert!(l.scrolled(-50.0).scroll.abs() < f32::EPSILON);
        assert!((l.scrolled(1e6).scroll - l.max_scroll()).abs() < 1e-3);
        let down = l.scrolled(100.0);
        assert!(
            down.rect(0).y.abs() < f32::EPSILON,
            "the first row moved up"
        );
        assert_eq!(
            down.at(30.0, 10.0),
            None,
            "a tile above the area is not hit"
        );
        assert!(
            layout(3).max_scroll().abs() < f32::EPSILON,
            "everything fits"
        );
    }
}

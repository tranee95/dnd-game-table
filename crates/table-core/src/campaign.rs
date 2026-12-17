//! A campaign keeps its own copies of scenes. Changes made during play stay in the copy and
//! never go back to the scene registry; registry edits never touch the copies.

use serde::{Deserialize, Serialize};

use crate::audio::{AudioGroup, AudioTransition, CampaignAudio, SceneSound, SoundId, TrackId};
use crate::handouts::{HandoutId, Handouts};
use crate::scene::Scene;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CampaignSceneId(pub u32);

/// A scene copy owned by the campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignScene {
    pub id: CampaignSceneId,
    /// Registry scene this copy came from, if any. Only a label: nothing is synced.
    pub source: Option<String>,
    pub scene: Scene,
}

/// The calendar date of a moment, as the journal writes it: "2026-11-28" (UTC).
#[must_use]
pub fn date_of(unix_secs: u64) -> String {
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let days = i64::try_from(unix_secs / 86_400).unwrap_or(0);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// One evening of play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    /// Date as the app writes it, for example "2026-11-28".
    pub date: String,
    /// Names of the scenes played, in order, without repeats.
    pub scenes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignCurtain {
    pub name: String,
    pub image: crate::image_board::ImageBoard,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Campaign {
    /// Last disk version seen by this editor, excluded from saved game data and equality.
    #[serde(skip)]
    pub(crate) saved_revision: crate::store::SavedRevision,
    pub name: String,
    pub players: Vec<String>,
    #[serde(default, rename = "curtain", skip_serializing)]
    legacy_curtain: Option<crate::image_board::ImageBoard>,
    #[serde(default)]
    pub curtains: Vec<CampaignCurtain>,
    #[serde(default)]
    pub active_curtain: Option<usize>,
    scenes: Vec<CampaignScene>,
    #[serde(default)]
    trash: Vec<CampaignScene>,
    journal: Vec<JournalEntry>,
    /// Scene that was open when play stopped; the next evening starts there.
    current: Option<CampaignSceneId>,
    #[serde(default)]
    previous: Option<CampaignSceneId>,
    #[serde(default)]
    today: Vec<CampaignSceneId>,
    next_id: u32,
    #[serde(default)]
    audio: CampaignAudio,
    #[serde(default)]
    handouts: Handouts,
}

/// A GM-only choice. A visit is recorded only when the choice is shown.
#[derive(Debug, Clone, Copy, Default)]
pub struct SceneSelection(Option<CampaignSceneId>);

impl SceneSelection {
    #[must_use]
    pub const fn selected(&self) -> Option<CampaignSceneId> {
        self.0
    }

    pub fn select(&mut self, campaign: &Campaign, id: CampaignSceneId) -> bool {
        if campaign.scene(id).is_none() {
            return false;
        }
        self.0 = Some(id);
        true
    }

    #[must_use]
    pub fn preview<'a>(&self, campaign: &'a Campaign) -> Option<&'a Scene> {
        campaign.scene(self.0?)
    }

    pub fn cancel(&mut self) {
        self.0 = None;
    }

    pub fn show(&mut self, campaign: &mut Campaign, date: impl Into<String>) -> bool {
        let Some(id) = self.0.take().filter(|&id| campaign.scene(id).is_some()) else {
            return false;
        };
        campaign.start_session(date);
        campaign.open_scene(id)
    }
}

impl Campaign {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            saved_revision: crate::store::SavedRevision::default(),
            name: name.into(),
            players: Vec::new(),
            legacy_curtain: None,
            curtains: Vec::new(),
            active_curtain: None,
            scenes: Vec::new(),
            trash: Vec::new(),
            journal: Vec::new(),
            current: None,
            previous: None,
            today: Vec::new(),
            next_id: 1,
            audio: CampaignAudio::default(),
            handouts: Handouts::default(),
        }
    }

    /// Adds an independent copy of `scene`. The same registry scene may be added many times.
    pub fn add_scene_copy(&mut self, scene: &Scene, source: Option<String>) -> CampaignSceneId {
        let id = CampaignSceneId(self.next_id);
        self.next_id += 1;
        self.scenes.push(CampaignScene {
            id,
            source,
            scene: scene.clone(),
        });
        id
    }

    #[must_use]
    pub fn scenes(&self) -> &[CampaignScene] {
        &self.scenes
    }

    #[must_use]
    pub fn scene(&self, id: CampaignSceneId) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id).map(|s| &s.scene)
    }

    pub(crate) fn saved_scenes_mut(&mut self) -> impl Iterator<Item = &mut Scene> {
        self.scenes
            .iter_mut()
            .chain(&mut self.trash)
            .map(|entry| &mut entry.scene)
    }

    pub fn scene_mut(&mut self, id: CampaignSceneId) -> Option<&mut Scene> {
        self.scenes
            .iter_mut()
            .find(|s| s.id == id)
            .map(|s| &mut s.scene)
    }

    #[must_use]
    pub const fn current(&self) -> Option<CampaignSceneId> {
        self.current
    }

    #[must_use]
    pub fn resume_scene(&self) -> Option<(CampaignSceneId, &Scene)> {
        let id = self.current?;
        Some((id, self.scene(id)?))
    }

    #[must_use]
    pub const fn previous(&self) -> Option<CampaignSceneId> {
        self.previous
    }

    #[must_use]
    pub fn today(&self) -> &[CampaignSceneId] {
        &self.today
    }

    pub fn search_scenes(&self, query: &str) -> impl Iterator<Item = &CampaignScene> {
        let query = query.trim().to_lowercase();
        self.scenes
            .iter()
            .filter(move |copy| query.is_empty() || copy.scene.name.to_lowercase().contains(&query))
    }

    pub fn add_today(&mut self, id: CampaignSceneId) -> bool {
        if self.scene(id).is_none() || self.today.contains(&id) {
            return false;
        }
        self.today.push(id);
        true
    }

    pub fn remove_today(&mut self, id: CampaignSceneId) -> bool {
        let before = self.today.len();
        self.today.retain(|&item| item != id);
        self.today.len() != before
    }

    /// Drops a prepared scene at the position currently occupied by another scene.
    pub fn move_today(&mut self, id: CampaignSceneId, target: CampaignSceneId) -> bool {
        let (Some(from), Some(to)) = (
            self.today.iter().position(|&item| item == id),
            self.today.iter().position(|&item| item == target),
        ) else {
            return false;
        };
        if from == to {
            return false;
        }
        self.today.remove(from);
        self.today.insert(to, id);
        true
    }

    /// Opens a scene for play and records it in today's journal entry.
    /// Returns false if the campaign has no such scene.
    pub fn open_scene(&mut self, id: CampaignSceneId) -> bool {
        let Some(name) = self.scene(id).map(|s| s.name.clone()) else {
            return false;
        };
        if self.current != Some(id) {
            self.previous = self.current;
            self.current = Some(id);
        }
        if let Some(entry) = self.journal.last_mut()
            && !entry.scenes.contains(&name)
        {
            entry.scenes.push(name);
        }
        true
    }

    /// Starts an evening. A second call with the same date continues that entry.
    pub fn start_session(&mut self, date: impl Into<String>) {
        let date = date.into();
        if self.journal.last().is_some_and(|e| e.date == date) {
            return;
        }
        self.journal.push(JournalEntry {
            date,
            scenes: Vec::new(),
        });
    }

    #[must_use]
    pub fn journal(&self) -> &[JournalEntry] {
        &self.journal
    }

    pub(crate) fn normalize_floor_stacks(&mut self) {
        for copy in self.scenes.iter_mut().chain(&mut self.trash) {
            copy.scene.normalize_floor_stack();
        }
    }

    #[must_use]
    pub fn trash(&self) -> &[CampaignScene] {
        &self.trash
    }

    pub fn trash_scene(&mut self, id: CampaignSceneId) -> bool {
        let Some(index) = self.scenes.iter().position(|copy| copy.id == id) else {
            return false;
        };
        self.trash.push(self.scenes.remove(index));
        self.clear_session_references(id);
        true
    }

    pub fn restore_scene(&mut self, id: CampaignSceneId) -> bool {
        let Some(index) = self.trash.iter().position(|copy| copy.id == id) else {
            return false;
        };
        self.scenes.push(self.trash.remove(index));
        true
    }

    /// Takes a scene copy out of the campaign; the next evening then has no scene to
    /// continue if it was the open one. Returns false if there is no such scene.
    pub fn remove_scene(&mut self, id: CampaignSceneId) -> bool {
        let Some(index) = self.scenes.iter().position(|copy| copy.id == id) else {
            return false;
        };
        self.scenes.remove(index);
        self.audio.remove_scene(id);
        self.handouts.remove_scene(id);
        self.clear_session_references(id);
        true
    }

    fn clear_session_references(&mut self, id: CampaignSceneId) {
        if self.current == Some(id) {
            self.current = None;
        }
        if self.previous == Some(id) {
            self.previous = None;
        }
        self.remove_today(id);
    }

    /// Renames a scene copy. Returns false if there is no such scene.
    pub fn rename_scene(&mut self, id: CampaignSceneId, name: impl Into<String>) -> bool {
        match self.scene_mut(id) {
            Some(scene) => {
                scene.name = name.into();
                true
            }
            None => false,
        }
    }

    #[must_use]
    pub const fn audio(&self) -> &CampaignAudio {
        &self.audio
    }

    pub const fn audio_mut(&mut self) -> &mut CampaignAudio {
        &mut self.audio
    }

    pub fn set_sound(
        &mut self,
        scene: CampaignSceneId,
        group: AudioGroup,
        sound: SceneSound,
    ) -> Option<SoundId> {
        self.scene(scene)?;
        self.audio.add_sound(scene, group, sound)
    }

    pub fn set_audio_transition(
        &mut self,
        scene: CampaignSceneId,
        group: AudioGroup,
        transition: AudioTransition,
    ) -> bool {
        self.scene(scene).is_some() && self.audio.set_transition(scene, group, transition)
    }

    #[must_use]
    pub fn audio_usage(&self, track: TrackId) -> Vec<(CampaignSceneId, &str)> {
        self.scenes
            .iter()
            .chain(&self.trash)
            .filter(|copy| self.audio.uses(copy.id, track))
            .map(|copy| (copy.id, copy.scene.name.as_str()))
            .collect()
    }

    pub fn remove_audio(&mut self, track: TrackId) -> bool {
        self.audio.remove_track(track)
    }

    #[must_use]
    pub const fn handouts(&self) -> &Handouts {
        &self.handouts
    }

    pub const fn handouts_mut(&mut self) -> &mut Handouts {
        &mut self.handouts
    }

    pub fn attach_handout(&mut self, scene: CampaignSceneId, id: HandoutId) -> bool {
        self.scene(scene).is_some() && self.handouts.attach(scene, id)
    }

    pub(crate) fn migrate_curtain(&mut self) {
        if let Some(image) = self.legacy_curtain.take() {
            self.active_curtain = Some(self.curtains.len());
            self.curtains.push(CampaignCurtain {
                name: self.name.clone(),
                image,
            });
        }
    }

    pub fn remove_curtain(&mut self, index: usize) {
        if index < self.curtains.len() {
            self.curtains.remove(index);
            self.active_curtain = self
                .active_curtain
                .and_then(|active| match active.cmp(&index) {
                    std::cmp::Ordering::Less => Some(active),
                    std::cmp::Ordering::Equal => None,
                    std::cmp::Ordering::Greater => Some(active - 1),
                });
        }
    }

    /// Checks a campaign that came from a file.
    ///
    /// # Errors
    /// A message when ids repeat, the current scene is missing, or a scene is invalid.
    pub fn validate(&self) -> Result<(), String> {
        if self
            .active_curtain
            .is_some_and(|i| i >= self.curtains.len())
            || self.legacy_curtain.is_some()
            || self
                .curtains
                .iter()
                .any(|c| !c.image.valid() || !c.image.markers().is_empty())
        {
            return Err("invalid campaign curtain image".into());
        }
        let active: std::collections::HashSet<_> = self.scenes.iter().map(|copy| copy.id).collect();
        let mut ids = active.clone();
        if ids.len() != self.scenes.len() || self.trash.iter().any(|copy| !ids.insert(copy.id)) {
            return Err("two campaign scenes share an id".into());
        }
        if ids.iter().any(|id| id.0 >= self.next_id) {
            return Err("next scene id is not above the used ids".into());
        }
        if self.next_id == u32::MAX {
            return Err("the scene id counter is used up".into());
        }
        if let Some(current) = self.current
            && !active.contains(&current)
        {
            return Err("current scene is missing".into());
        }
        if let Some(previous) = self.previous
            && (self.current == Some(previous) || !active.contains(&previous))
        {
            return Err("invalid previous scene".into());
        }
        let mut prepared = std::collections::HashSet::new();
        for id in &self.today {
            if !active.contains(id) || !prepared.insert(id) {
                return Err("invalid prepared scene".into());
            }
        }
        for s in self.scenes.iter().chain(&self.trash) {
            s.scene
                .validate()
                .map_err(|e| format!("scene «{}»: {e}", s.scene.name))?;
        }
        let known = |id| ids.contains(&id);
        self.audio.validate(known)?;
        self.handouts.validate(known)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{CellPos, GridSize};
    use crate::scene::{Cell, CellKind, ThemeId};

    #[test]
    fn resume_after_restart_uses_only_the_last_played_copy() {
        let mut campaign = Campaign::new("test");
        let played = campaign.add_scene_copy(&crypt(), None);
        let browsed = campaign.add_scene_copy(&crypt(), None);
        assert!(campaign.resume_scene().is_none());
        let mut selection = SceneSelection::default();
        assert!(selection.select(&campaign, played));
        assert!(selection.show(&mut campaign, "2026-12-03"));
        assert!(selection.select(&campaign, browsed));
        let saved = crate::files::campaign_to_ron(&campaign).unwrap();
        let mut loaded = crate::files::campaign_from_ron(&saved).unwrap();
        assert_eq!(loaded.resume_scene().unwrap().0, played);
        loaded.remove_scene(played);
        assert!(loaded.resume_scene().is_none());
    }

    fn crypt() -> Scene {
        Scene::new("Склеп", GridSize::new(8, 8).unwrap(), ThemeId(3))
    }

    #[test]
    fn copies_are_independent_of_the_registry_scene() {
        let mut registry_scene = crypt();
        let mut c = Campaign::new("Проклятие");
        let id = c.add_scene_copy(&registry_scene, Some("crypt-1".into()));
        let wall = Cell {
            kind: CellKind::Wall,
            theme: ThemeId(3),
            look: 0,
        };
        registry_scene.set_cell(CellPos::new(0, 0), wall).unwrap();
        assert_eq!(
            c.scene(id).unwrap().cell(CellPos::new(0, 0)),
            Some(Cell::default())
        );

        c.scene_mut(id)
            .unwrap()
            .set_cell(CellPos::new(1, 1), wall)
            .unwrap();
        assert_eq!(
            registry_scene.cell(CellPos::new(1, 1)),
            Some(Cell::default())
        );
    }

    #[test]
    fn same_scene_can_be_added_twice() {
        let mut c = Campaign::new("x");
        let a = c.add_scene_copy(&crypt(), None);
        let b = c.add_scene_copy(&crypt(), None);
        assert_ne!(a, b);
        assert_eq!(c.scenes().len(), 2);
    }

    #[test]
    fn campaign_trash_restores_the_same_copy_once() {
        let mut campaign = Campaign::new("test");
        let id = campaign.add_scene_copy(&crypt(), Some("crypt".into()));
        campaign.rename_scene(id, "edited");
        campaign.add_today(id);
        campaign.start_session("2026-12-03");
        campaign.open_scene(id);
        let other_campaign = campaign.clone();
        assert!(campaign.trash_scene(id));
        assert!(!campaign.trash_scene(id));
        assert!(campaign.scene(id).is_none());
        assert_eq!(campaign.trash().len(), 1);
        assert!(campaign.current().is_none());
        assert_eq!(campaign.today(), []);
        assert_eq!(campaign.journal(), other_campaign.journal());
        assert_eq!(other_campaign.trash(), []);
        assert_eq!(other_campaign.current(), Some(id));
        assert!(campaign.restore_scene(id));
        assert!(!campaign.restore_scene(id));
        assert_eq!(campaign.scene(id).unwrap().name, "edited");
        campaign.validate().unwrap();
    }

    #[test]
    fn unknown_scene_cannot_be_opened() {
        let mut c = Campaign::new("x");
        assert!(!c.open_scene(CampaignSceneId(42)));
        assert_eq!(c.current(), None);
        assert!(c.scene(CampaignSceneId(42)).is_none());
    }

    #[test]
    fn journal_records_evenings_and_scenes() {
        let mut c = Campaign::new("x");
        let crypt_id = c.add_scene_copy(&crypt(), None);
        let tavern = Scene::new("Таверна", GridSize::new(4, 4).unwrap(), ThemeId(1));
        let tavern_id = c.add_scene_copy(&tavern, None);

        c.start_session("2026-11-28");
        assert!(c.open_scene(tavern_id));
        assert!(c.open_scene(crypt_id));
        assert!(c.open_scene(tavern_id));
        c.start_session("2026-11-28");
        assert_eq!(c.current(), Some(tavern_id));

        c.start_session("2026-12-05");
        assert_eq!(
            c.current(),
            Some(tavern_id),
            "next evening continues where we stopped"
        );

        assert_eq!(
            c.journal(),
            &[
                JournalEntry {
                    date: "2026-11-28".into(),
                    scenes: vec!["Таверна".into(), "Склеп".into()],
                },
                JournalEntry {
                    date: "2026-12-05".into(),
                    scenes: vec![],
                },
            ]
        );
    }

    #[test]
    fn opening_before_a_session_starts_one_without_date() {
        let mut c = Campaign::new("x");
        let id = c.add_scene_copy(&crypt(), None);
        assert!(c.open_scene(id));
        assert_eq!(c.current(), Some(id));
        assert!(
            c.journal().is_empty(),
            "no evening started, nothing to record"
        );
    }

    #[test]
    fn dates_are_written_year_month_day() {
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(date_of(951_782_400), "2000-02-29");
        assert_eq!(date_of(1_795_910_399), "2026-11-28");
        assert_eq!(date_of(1_795_910_400), "2026-11-29");
        assert_eq!(date_of(4_107_542_400), "2100-03-01");
    }

    #[test]
    fn scene_copies_can_be_renamed_and_removed() {
        let mut c = Campaign::new("x");
        let a = c.add_scene_copy(&crypt(), None);
        let b = c.add_scene_copy(&crypt(), None);
        assert!(c.rename_scene(b, "Склеп, второй визит"));
        assert_eq!(c.scene(b).unwrap().name, "Склеп, второй визит");
        assert!(!c.rename_scene(CampaignSceneId(9), "нет"));
        c.open_scene(a);
        assert!(c.remove_scene(a));
        assert_eq!(c.current(), None, "the open scene is gone");
        assert_eq!(c.scenes().len(), 1);
        assert!(!c.remove_scene(a));
        assert_eq!(c.validate(), Ok(()));
        let next = c.add_scene_copy(&crypt(), None);
        assert!(next != a && next != b, "ids are never reused");
    }

    #[test]
    fn validation() {
        let mut c = Campaign::new("x");
        let id = c.add_scene_copy(&crypt(), None);
        c.open_scene(id);
        assert_eq!(c.validate(), Ok(()));

        let mut broken = c.clone();
        broken.current = Some(CampaignSceneId(99));
        assert!(broken.validate().is_err());

        let mut broken = c.clone();
        broken.scenes.push(broken.scenes[0].clone());
        assert!(broken.validate().is_err());

        let mut broken = c.clone();
        broken.next_id = 0;
        assert!(broken.validate().is_err());

        let mut broken = c.clone();
        broken.next_id = u32::MAX;
        assert!(broken.validate().is_err(), "the counter would wrap");
    }
}

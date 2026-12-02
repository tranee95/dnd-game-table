//! Campaign-owned audio metadata and the scene's sound buttons.

mod decode;
mod files;
mod live;

pub use live::{Cue, FADE_SECONDS, LiveAudio, PlaybackChannel};

pub use decode::{AUDIO_EXTENSIONS, open_audio, open_playback};

pub use files::{
    AudioImport, AudioImportFailure, StagedAudio, audio_dir, audio_path, delete_audio,
    import_audio, stage_audio,
};

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::campaign::CampaignSceneId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TrackId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SoundId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioGroup {
    Music,
    Ambience,
    Effects,
}

impl AudioGroup {
    pub const ALL: [Self; 3] = [Self::Music, Self::Ambience, Self::Effects];

    #[must_use]
    pub const fn repeats(self, sound: &SceneSound) -> bool {
        match self {
            Self::Music => sound.repeat_music,
            Self::Ambience => true,
            Self::Effects => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioTransition {
    #[default]
    Continue,
    Start(SoundId),
    FadeOut,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneSound {
    pub track: TrackId,
    pub label: String,
    /// Starting volume as a percentage, 0 to 100.
    pub volume: u8,
    pub repeat_music: bool,
}

impl SceneSound {
    #[must_use]
    pub fn new(track: &AudioTrack) -> Self {
        Self {
            track: track.id,
            label: track.name.clone(),
            volume: 100,
            repeat_music: false,
        }
    }

    fn valid(&self, group: AudioGroup) -> bool {
        !self.label.trim().is_empty()
            && self.volume <= 100
            && (group == AudioGroup::Music || !self.repeat_music)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioTrack {
    id: TrackId,
    name: String,
    file: String,
    duration_ms: u64,
}

impl AudioTrack {
    #[must_use]
    pub const fn id(&self) -> TrackId {
        self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn file_name(&self) -> &str {
        &self.file
    }

    #[must_use]
    pub const fn duration_ms(&self) -> u64 {
        self.duration_ms
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct ContinuousAudio {
    sounds: BTreeMap<SoundId, SceneSound>,
    transition: AudioTransition,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneAudio {
    music: ContinuousAudio,
    ambience: ContinuousAudio,
    effects: BTreeMap<SoundId, SceneSound>,
}

impl SceneAudio {
    #[must_use]
    pub fn sounds(&self, group: AudioGroup) -> &BTreeMap<SoundId, SceneSound> {
        match group {
            AudioGroup::Music => &self.music.sounds,
            AudioGroup::Ambience => &self.ambience.sounds,
            AudioGroup::Effects => &self.effects,
        }
    }

    fn sounds_mut(&mut self, group: AudioGroup) -> &mut BTreeMap<SoundId, SceneSound> {
        match group {
            AudioGroup::Music => &mut self.music.sounds,
            AudioGroup::Ambience => &mut self.ambience.sounds,
            AudioGroup::Effects => &mut self.effects,
        }
    }

    #[must_use]
    pub const fn transition(&self, group: AudioGroup) -> AudioTransition {
        match group {
            AudioGroup::Music => self.music.transition,
            AudioGroup::Ambience => self.ambience.transition,
            AudioGroup::Effects => AudioTransition::Continue,
        }
    }

    fn set_transition(&mut self, group: AudioGroup, transition: AudioTransition) -> bool {
        if let AudioTransition::Start(sound) = transition
            && !self.sounds(group).contains_key(&sound)
        {
            return false;
        }
        match group {
            AudioGroup::Music => self.music.transition = transition,
            AudioGroup::Ambience => self.ambience.transition = transition,
            AudioGroup::Effects => return false,
        }
        true
    }

    fn uses(&self, track: TrackId) -> bool {
        AudioGroup::ALL.into_iter().any(|group| {
            self.sounds(group)
                .values()
                .any(|sound| sound.track == track)
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignAudio {
    tracks: Vec<AudioTrack>,
    scenes: BTreeMap<CampaignSceneId, SceneAudio>,
    next_id: u64,
}

impl CampaignAudio {
    fn allocate(&mut self) -> Option<u64> {
        self.next_id = self.next_id.checked_add(1)?;
        Some(self.next_id)
    }

    #[must_use]
    pub fn track(&self, id: TrackId) -> Option<&AudioTrack> {
        self.tracks.iter().find(|track| track.id == id)
    }

    pub fn search(&self, query: &str) -> impl Iterator<Item = &AudioTrack> {
        let query = query.to_lowercase();
        self.tracks.iter().filter(move |track| {
            let name = track.name.to_lowercase();
            query.split_whitespace().all(|word| name.contains(word))
        })
    }

    pub fn rename(&mut self, id: TrackId, name: &str) -> bool {
        let name = name.trim();
        if let Some(track) = self.tracks.iter_mut().find(|track| track.id == id)
            && !name.is_empty()
        {
            name.clone_into(&mut track.name);
            return true;
        }
        false
    }

    #[must_use]
    pub fn scene(&self, scene: CampaignSceneId) -> Option<&SceneAudio> {
        self.scenes.get(&scene)
    }

    pub(crate) fn uses(&self, scene: CampaignSceneId, track: TrackId) -> bool {
        self.scene(scene).is_some_and(|audio| audio.uses(track))
    }

    pub(crate) fn remove_scene(&mut self, scene: CampaignSceneId) {
        self.scenes.remove(&scene);
    }

    pub(crate) fn remove_track(&mut self, id: TrackId) -> bool {
        if self.scenes.values().any(|scene| scene.uses(id)) {
            return false;
        }
        let before = self.tracks.len();
        self.tracks.retain(|track| track.id != id);
        before != self.tracks.len()
    }

    pub(crate) fn add_sound(
        &mut self,
        scene: CampaignSceneId,
        group: AudioGroup,
        sound: SceneSound,
    ) -> Option<SoundId> {
        if self.track(sound.track).is_none() || !sound.valid(group) {
            return None;
        }
        let id = SoundId(self.allocate()?);
        self.scenes
            .entry(scene)
            .or_default()
            .sounds_mut(group)
            .insert(id, sound);
        Some(id)
    }

    pub fn update_sound(
        &mut self,
        scene: CampaignSceneId,
        group: AudioGroup,
        id: SoundId,
        sound: SceneSound,
    ) -> bool {
        if !sound.valid(group) || self.track(sound.track).is_none() {
            return false;
        }
        let Some(old) = self
            .scenes
            .get_mut(&scene)
            .and_then(|s| s.sounds_mut(group).get_mut(&id))
        else {
            return false;
        };
        *old = sound;
        true
    }

    pub fn remove_sound(&mut self, scene: CampaignSceneId, id: SoundId) -> bool {
        let Some(audio) = self.scenes.get_mut(&scene) else {
            return false;
        };
        for group in AudioGroup::ALL {
            if audio.sounds_mut(group).remove(&id).is_some() {
                if audio.transition(group) == AudioTransition::Start(id) {
                    audio.set_transition(group, AudioTransition::Continue);
                }
                return true;
            }
        }
        false
    }

    pub(crate) fn set_transition(
        &mut self,
        scene: CampaignSceneId,
        group: AudioGroup,
        transition: AudioTransition,
    ) -> bool {
        if group == AudioGroup::Effects {
            return false;
        }
        if let Some(audio) = self.scenes.get_mut(&scene) {
            return audio.set_transition(group, transition);
        }
        match transition {
            AudioTransition::Continue => true,
            AudioTransition::FadeOut => self
                .scenes
                .entry(scene)
                .or_default()
                .set_transition(group, transition),
            AudioTransition::Start(_) => false,
        }
    }

    pub(crate) fn validate(
        &self,
        has_scene: impl Fn(CampaignSceneId) -> bool,
    ) -> Result<(), String> {
        let mut tracks = BTreeSet::new();
        let mut files = BTreeSet::new();
        for track in &self.tracks {
            if !(1..=self.next_id).contains(&track.id.0)
                || !tracks.insert(track.id)
                || !files.insert(track.file.to_ascii_lowercase())
                || track.name.trim().is_empty()
                || track.duration_ms == 0
                || !files::valid_file_name(&track.file)
            {
                return Err("invalid or duplicate campaign audio track".into());
            }
        }
        let mut buttons = BTreeSet::new();
        for (&scene, audio) in &self.scenes {
            if !has_scene(scene) {
                return Err("audio assigned to a missing campaign scene".into());
            }
            for group in AudioGroup::ALL {
                let sounds = audio.sounds(group);
                if let AudioTransition::Start(id) = audio.transition(group)
                    && !sounds.contains_key(&id)
                {
                    return Err("audio transition refers to a missing button".into());
                }
                for (id, sound) in sounds {
                    if !(1..=self.next_id).contains(&id.0)
                        || !buttons.insert(id)
                        || !tracks.contains(&sound.track)
                        || !sound.valid(group)
                    {
                        return Err("invalid or duplicate scene sound button".into());
                    }
                }
            }
        }
        Ok(())
    }
}

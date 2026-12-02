//! Transient GM playback state. The output keeps each continuous voice by its ID.

use super::{AudioGroup, AudioTransition, SceneAudio, SceneSound, SoundId, TrackId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackChannel {
    Music,
    Ambience,
}

impl PlaybackChannel {
    pub const ALL: [Self; 2] = [Self::Music, Self::Ambience];

    #[must_use]
    pub const fn group(self) -> AudioGroup {
        match self {
            Self::Music => AudioGroup::Music,
            Self::Ambience => AudioGroup::Ambience,
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Music => 0,
            Self::Ambience => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cue {
    pub id: u64,
    pub track: TrackId,
    pub assignment: Option<SoundId>,
    pub label: String,
    pub volume: u8,
    pub repeat: bool,
}

#[derive(Debug, Default)]
pub struct LiveAudio {
    channels: [Option<Cue>; 2],
    effects: Vec<Cue>,
    next_id: u64,
    silent: bool,
}

impl LiveAudio {
    #[must_use]
    pub const fn silent(&self) -> bool {
        self.silent
    }

    pub const fn toggle_silence(&mut self) {
        self.silent = !self.silent;
    }

    #[must_use]
    pub const fn current(&self, channel: PlaybackChannel) -> Option<&Cue> {
        self.channels[channel.index()].as_ref()
    }

    pub fn show_scene(&mut self, audio: Option<&SceneAudio>) {
        let Some(audio) = audio else { return };
        for channel in PlaybackChannel::ALL {
            let group = channel.group();
            match audio.transition(group) {
                AudioTransition::Continue => {}
                AudioTransition::FadeOut => self.stop(channel),
                AudioTransition::Start(id) => {
                    if let Some(sound) = audio.sounds(group).get(&id) {
                        if let Some(playing) = self.channels[channel.index()]
                            .as_mut()
                            .filter(|cue| cue.track == sound.track)
                        {
                            playing.assignment = Some(id);
                        } else {
                            self.trigger(group, sound, Some(id));
                        }
                    }
                }
            }
        }
    }

    pub fn trigger(&mut self, group: AudioGroup, sound: &SceneSound, assignment: Option<SoundId>) {
        let channel = match group {
            AudioGroup::Music => Some(PlaybackChannel::Music),
            AudioGroup::Ambience => Some(PlaybackChannel::Ambience),
            AudioGroup::Effects => None,
        };
        self.next_id += 1;
        let cue = Cue {
            id: self.next_id,
            track: sound.track,
            assignment,
            label: sound.label.clone(),
            volume: sound.volume.min(100),
            repeat: group.repeats(sound),
        };
        if let Some(channel) = channel {
            self.channels[channel.index()] = Some(cue);
        } else {
            self.effects.push(cue);
        }
    }

    pub fn adjust_volume(&mut self, channel: PlaybackChannel, delta: i8) {
        if let Some(cue) = &mut self.channels[channel.index()] {
            cue.volume = cue.volume.saturating_add_signed(delta).min(100);
        }
    }

    pub fn stop(&mut self, channel: PlaybackChannel) {
        self.channels[channel.index()] = None;
    }

    pub fn finished(&mut self, channel: PlaybackChannel, id: u64) {
        self.restore_after_failed_start(channel, id, None);
    }

    pub fn restore_after_failed_start(
        &mut self,
        channel: PlaybackChannel,
        id: u64,
        previous: Option<Cue>,
    ) {
        if self.current(channel).is_some_and(|cue| cue.id == id) {
            self.channels[channel.index()] = previous;
        }
    }

    pub fn take_effects(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.effects)
    }

    pub fn stop_all(&mut self) {
        self.channels = [None, None];
        self.effects.clear();
    }
}

/// Fade takes this long between full gain and silence.
pub const FADE_SECONDS: f32 = 0.8;

#![allow(clippy::unwrap_used)]

use std::fs;

use table_core::audio::{AudioGroup, AudioTransition, SceneSound, audio_dir, import_audio};
use table_core::campaign::Campaign;
use table_core::files::{CAMPAIGN_FORMAT, FileError, campaign_from_ron, campaign_to_ron};
use table_core::grid::GridSize;
use table_core::scene::{Scene, ThemeId};
use table_core::store::{load_campaigns, save_campaign, scene_path};

fn wav() -> Vec<u8> {
    let mut bytes = b"RIFF".to_vec();
    bytes.extend(16_036_u32.to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(8_000_u32.to_le_bytes());
    bytes.extend(16_000_u32.to_le_bytes());
    bytes.extend(2_u16.to_le_bytes());
    bytes.extend(16_u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(16_000_u32.to_le_bytes());
    bytes.resize(16_044, 0);
    bytes
}

#[test]
fn shared_audio_survives_saving_and_moving_a_campaign_without_the_original() {
    let workspace = tempfile::tempdir().unwrap();
    let source = workspace.path().join("Rain.wav");
    let broken = workspace.path().join("Broken.wav");
    let original_dir = workspace.path().join("campaigns");
    let moved_dir = workspace.path().join("other-computer");
    fs::write(&source, wav()).unwrap();
    fs::write(&broken, b"broken recording").unwrap();

    let mut campaign = Campaign::new("Campaign");
    let scene = |name| Scene::new(name, GridSize::new(1, 1).unwrap(), ThemeId(0));
    let tavern = campaign.add_scene_copy(&scene("Tavern"), None);
    let street = campaign.add_scene_copy(&scene("Street"), None);
    save_campaign(&original_dir, "campaign", &campaign).unwrap();

    let report = import_audio(
        &original_dir,
        "campaign",
        &mut campaign,
        &[broken.clone(), source.clone()],
    )
    .unwrap();
    assert_eq!(report.added.len(), 1);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].path, broken);
    assert_eq!(
        report.failed[0].reason,
        "The format of the data has not been recognized."
    );
    let id = report.added[0];
    assert_eq!(campaign.audio().track(id).unwrap().duration_ms(), 1_000);
    assert!(campaign.audio_mut().rename(id, "Ливень"));
    assert_eq!(campaign.audio().search("ЛИВ").next().unwrap().id(), id);
    assert!(campaign.audio().search("Rain").next().is_none());

    let tavern_sound = SceneSound {
        label: "Rain through the window".into(),
        volume: 30,
        repeat_music: false,
        track: id,
    };
    let street_sound = SceneSound {
        label: "Downpour".into(),
        volume: 65,
        repeat_music: false,
        track: id,
    };
    let tavern_button = campaign
        .set_sound(tavern, AudioGroup::Effects, tavern_sound.clone())
        .unwrap();
    let street_button = campaign
        .set_sound(street, AudioGroup::Ambience, street_sound.clone())
        .unwrap();
    assert!(!AudioGroup::Effects.repeats(&tavern_sound));
    assert!(AudioGroup::Ambience.repeats(&street_sound));
    assert!(campaign.set_audio_transition(
        street,
        AudioGroup::Ambience,
        AudioTransition::Start(street_button)
    ));
    assert!(!campaign.set_audio_transition(street, AudioGroup::Effects, AudioTransition::FadeOut));
    assert_eq!(
        campaign.audio_usage(id),
        vec![(tavern, "Tavern"), (street, "Street")]
    );
    assert!(!campaign.remove_audio(id));
    save_campaign(&original_dir, "campaign", &campaign).unwrap();

    let copied_name = campaign.audio().track(id).unwrap().file_name().to_owned();
    fs::remove_file(&source).unwrap();
    fs::create_dir(&moved_dir).unwrap();
    fs::rename(
        scene_path(&original_dir, "campaign"),
        scene_path(&moved_dir, "campaign"),
    )
    .unwrap();
    fs::rename(
        audio_dir(&original_dir, "campaign"),
        audio_dir(&moved_dir, "campaign"),
    )
    .unwrap();

    let (mut campaigns, errors) = load_campaigns(&moved_dir);
    assert!(errors.is_empty());
    let (_, mut reopened) = campaigns.pop().unwrap();
    assert_eq!(reopened, campaign);
    assert_eq!(
        fs::read(audio_dir(&moved_dir, "campaign").join(copied_name)).unwrap(),
        wav()
    );
    assert_eq!(
        reopened
            .audio()
            .scene(street)
            .unwrap()
            .transition(AudioGroup::Ambience),
        AudioTransition::Start(street_button)
    );
    assert!(reopened.audio_mut().remove_sound(tavern, tavern_button));
    assert_eq!(reopened.audio_usage(id), vec![(street, "Street")]);
    assert!(reopened.remove_scene(street));
    assert!(reopened.remove_audio(id));
    assert!(reopened.audio().track(id).is_none());
    assert_eq!(reopened.validate(), Ok(()));
}

#[test]
fn campaign_format_five_migrates_with_an_empty_audio_library() {
    let campaign =
        campaign_from_ron(include_str!("fixtures/campaign_before_audio_v5.ron")).unwrap();
    assert_eq!(campaign.name, "Before audio");
    assert_eq!(campaign.scenes().len(), 1);
    assert!(campaign.audio().search("").next().is_none());
    assert!(campaign.audio().scene(campaign.scenes()[0].id).is_none());
    let text = campaign_to_ron(&campaign).unwrap();
    let header = format!("format: {CAMPAIGN_FORMAT}");
    assert!(text.contains(&header));
    assert_eq!(campaign_from_ron(&text).unwrap(), campaign);
    let next_format = CAMPAIGN_FORMAT + 1;
    assert_eq!(
        campaign_from_ron(&text.replace(&header, &format!("format: {next_format}"))),
        Err(FileError::Newer {
            found: next_format,
            supported: CAMPAIGN_FORMAT
        })
    );
}

#[test]
fn migrating_format_six_preserves_the_session_plan_and_previous_location() {
    let old = campaign_from_ron(include_str!("fixtures/campaign_before_audio_v6.ron")).unwrap();
    let tavern = old.scenes()[1].id;
    let street = old.scenes()[0].id;
    assert_eq!(old.today(), &[tavern, street]);
    assert_eq!(old.previous(), Some(street));
    assert_eq!(old.current(), Some(tavern));
    assert!(old.audio().search("").next().is_none());
    let latest = campaign_to_ron(&old).unwrap();
    assert!(latest.contains(&format!("format: {CAMPAIGN_FORMAT}")));
    assert_eq!(campaign_from_ron(&latest).unwrap(), old);
}

#[test]
fn a_failed_metadata_save_rolls_back_the_import() {
    let workspace = tempfile::tempdir().unwrap();
    let source = workspace.path().join("Rain.wav");
    fs::write(&source, wav()).unwrap();
    // Blocking the final RON path fails the save after the recording has been copied.
    fs::create_dir(scene_path(workspace.path(), "campaign")).unwrap();
    let mut campaign = Campaign::new("Campaign");
    assert!(import_audio(workspace.path(), "campaign", &mut campaign, &[source]).is_err());
    assert!(campaign.audio().search("").next().is_none());
    assert_eq!(
        fs::read_dir(audio_dir(workspace.path(), "campaign"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn trashing_a_campaign_keeps_its_recordings_with_the_renamed_manifest() {
    let workspace = tempfile::tempdir().unwrap();
    let source = workspace.path().join("Rain.wav");
    let campaign_dir = workspace.path().join("campaigns");
    let trash = campaign_dir.join("trash");
    fs::write(&source, wav()).unwrap();
    fs::create_dir_all(&trash).unwrap();
    let mut campaign = Campaign::new("Campaign");
    save_campaign(&trash, "campaign", &Campaign::new("First campaign")).unwrap();
    let report = import_audio(&campaign_dir, "campaign", &mut campaign, &[source]).unwrap();

    table_core::store::trash_campaign(&campaign_dir, "campaign").unwrap();
    let (trashed, errors) = load_campaigns(&trash);
    assert!(errors.is_empty());
    let (file, restored) = trashed
        .iter()
        .find(|(_, item)| item.name == "Campaign")
        .unwrap();
    let track = restored.audio().track(report.added[0]).unwrap();
    assert_ne!(file, "campaign");
    assert_eq!(
        fs::read(table_core::audio::audio_path(&trash, file, track)).unwrap(),
        wav()
    );
    assert!(!audio_dir(&campaign_dir, "campaign").exists());
}

#[test]
fn mp3_recordings_are_copied_and_measured() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Music.mp3");
    // Four MPEG-1 Layer III frames at 128 kbps and 44.1 kHz, with silent side data.
    let mut frame = vec![0; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x64]);
    let bytes = frame.repeat(4);
    fs::write(&path, &bytes).unwrap();
    let mut campaign = Campaign::new("Campaign");
    let once = table_core::audio::open_playback(&path, false)
        .unwrap()
        .count();
    let repeated = table_core::audio::open_playback(&path, true).unwrap();
    assert_eq!(repeated.take(2 * once).count(), 2 * once);

    let imported = import_audio(directory.path(), "campaign", &mut campaign, &[path]).unwrap();
    assert!(imported.failed.is_empty(), "{:?}", imported.failed);
    let track = campaign.audio().track(imported.added[0]).unwrap();
    assert_eq!(track.duration_ms(), 104);
    assert_eq!(
        fs::read(table_core::audio::audio_path(
            directory.path(),
            "campaign",
            track
        ))
        .unwrap(),
        bytes
    );
}

#[test]
fn an_incomplete_recording_is_reported_alongside_a_successful_import() {
    let directory = tempfile::tempdir().unwrap();
    let incomplete = directory.path().join("Incomplete.wav");
    let complete = directory.path().join("Complete.wav");
    let bytes = wav();
    fs::write(&incomplete, &bytes[..bytes.len() / 2]).unwrap();
    fs::write(&complete, &bytes).unwrap();

    let mut campaign = Campaign::new("Campaign");
    let report = import_audio(
        directory.path(),
        "campaign",
        &mut campaign,
        &[incomplete.clone(), complete],
    )
    .unwrap();
    assert_eq!(report.added.len(), 1);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].path, incomplete);
}

#[test]
fn live_audio_keeps_shared_rain_while_music_fades_and_silence_persists() {
    use table_core::audio::{LiveAudio, PlaybackChannel};

    let workspace = tempfile::tempdir().unwrap();
    let recordings: Vec<_> = ["Music", "Rain", "Mug"]
        .map(|name| {
            let path = workspace.path().join(format!("{name}.wav"));
            fs::write(&path, wav()).unwrap();
            path
        })
        .into();
    let mut campaign = Campaign::new("Campaign");
    let scene = |name| Scene::new(name, GridSize::new(1, 1).unwrap(), ThemeId(0));
    let tavern = campaign.add_scene_copy(&scene("Tavern"), None);
    let street = campaign.add_scene_copy(&scene("Street"), None);
    let tracks = import_audio(workspace.path(), "campaign", &mut campaign, &recordings)
        .unwrap()
        .added;
    let mut assign = |scene, group, index, volume| {
        let mut sound = SceneSound::new(campaign.audio().track(tracks[index]).unwrap());
        sound.volume = volume;
        campaign.set_sound(scene, group, sound).unwrap()
    };
    let music = assign(tavern, AudioGroup::Music, 0, 65);
    let rain = assign(tavern, AudioGroup::Ambience, 1, 40);
    let street_rain = assign(street, AudioGroup::Ambience, 1, 80);
    let mug = assign(tavern, AudioGroup::Effects, 2, 90);
    for (scene, group, rule) in [
        (tavern, AudioGroup::Music, AudioTransition::Start(music)),
        (tavern, AudioGroup::Ambience, AudioTransition::Start(rain)),
        (street, AudioGroup::Music, AudioTransition::FadeOut),
        (
            street,
            AudioGroup::Ambience,
            AudioTransition::Start(street_rain),
        ),
    ] {
        assert!(campaign.set_audio_transition(scene, group, rule));
    }

    let wav_loop = table_core::audio::open_playback(&recordings[0], true).unwrap();
    assert_eq!(wav_loop.take(16_000).count(), 16_000);
    let mut live = LiveAudio::default();
    let music_channel = PlaybackChannel::Music;
    let ambience = PlaybackChannel::Ambience;
    assert!(live.current(music_channel).is_none());
    assert!(live.current(ambience).is_none());

    live.show_scene(campaign.audio().scene(tavern));
    assert_eq!(live.current(music_channel).unwrap().volume, 65);
    let rain_voice = live.current(ambience).unwrap().id;
    assert!(live.current(ambience).unwrap().repeat);
    live.adjust_volume(ambience, -10);
    live.trigger(
        AudioGroup::Effects,
        &campaign
            .audio()
            .scene(tavern)
            .unwrap()
            .sounds(AudioGroup::Effects)[&mug],
        Some(mug),
    );
    let effects = live.take_effects();
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].track, tracks[2]);
    assert!(!effects[0].repeat);
    assert!(live.current(music_channel).is_some());

    live.toggle_silence();
    live.show_scene(campaign.audio().scene(street));
    assert!(live.silent());
    assert!(live.current(music_channel).is_none());
    assert_eq!(live.current(ambience).unwrap().id, rain_voice);
    assert_eq!(live.current(ambience).unwrap().volume, 30);
    live.toggle_silence();
    assert!(!live.silent());
    live.finished(ambience, rain_voice);
    assert!(live.current(ambience).is_none());
}

#[test]
fn an_explicit_choice_reapplies_settings_for_the_same_recording() {
    use table_core::audio::{LiveAudio, PlaybackChannel};

    let campaign = campaign_from_ron(include_str!("fixtures/campaign_v7_audio.ron")).unwrap();
    let mut original = SceneSound::new(campaign.audio().search("").next().unwrap());
    original.volume = 20;
    let mut repeat = original.clone();
    repeat.label = "Loop".into();
    repeat.volume = 80;
    repeat.repeat_music = true;

    let mut live = LiveAudio::default();
    let channel = PlaybackChannel::Music;
    live.trigger(AudioGroup::Music, &original, None);
    let initial = live.current(channel).unwrap().id;
    live.trigger(AudioGroup::Music, &repeat, None);
    let playing = live.current(channel).unwrap();
    assert_ne!(playing.id, initial);
    assert_eq!(playing.label, "Loop");
    assert_eq!(playing.volume, 80);
    assert!(playing.repeat);
}

#[test]
fn truncated_mp3_is_rejected_alongside_a_valid_tagged_recording() {
    let directory = tempfile::tempdir().unwrap();
    let complete = directory.path().join("Complete.mp3");
    let truncated = directory.path().join("Truncated.mp3");
    let mut frame = vec![0; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x64]);
    let mut bytes = frame.repeat(8);
    fs::write(&truncated, &bytes[..3101]).unwrap();
    let mut tag = [0; 128];
    tag[..3].copy_from_slice(b"TAG");
    bytes.extend(tag);
    fs::write(&complete, bytes).unwrap();
    let mut campaign = Campaign::new("Campaign");
    let report = import_audio(
        directory.path(),
        "campaign",
        &mut campaign,
        &[truncated.clone(), complete],
    )
    .unwrap();
    assert_eq!(report.added.len(), 1);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].path, truncated);
}

#[test]
fn previously_imported_mp3_can_play_with_trailing_metadata() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("previous.audio");
    let mut frame = vec![0; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x64]);
    let mut bytes = frame.repeat(8);
    bytes.extend_from_slice(b"LYRICSBEGINSome lyrics000023LYRICS200");
    fs::write(&path, bytes).unwrap();

    let mut source = table_core::audio::open_audio(&path).unwrap();
    assert!(source.next().is_some());
}

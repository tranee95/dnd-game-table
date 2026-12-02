#![allow(clippy::unwrap_used)]

use table_core::calibration::Calibration;
use table_core::campaign::{Campaign, CampaignSceneId, SceneSelection};
use table_core::files::{campaign_from_ron, campaign_to_ron};
use table_core::grid::{CellPos, GridSize};
use table_core::light::LightLevel;
use table_core::preview::{PropPicture, player_frame};
use table_core::render::Palette;
use table_core::scene::{Blocks, NewObject, Rotation, Scene, ThemeId};
use table_core::viewport::{ScreenSize, Viewport};

#[test]
fn campaign_panel_detour_cancel_and_return() {
    let mut campaign = Campaign::new("Campaign");
    let grid = GridSize::new(4, 3).unwrap();
    let tavern = campaign.add_scene_copy(&Scene::new("Таверна", grid, ThemeId(0)), None);
    let castle = campaign.add_scene_copy(&Scene::new("Замок", grid, ThemeId(0)), None);
    let crypt = campaign.add_scene_copy(&Scene::new("Склеп", grid, ThemeId(0)), None);
    let mill = campaign.add_scene_copy(&Scene::new("Мельница", grid, ThemeId(0)), None);
    let cell = CellPos::new(1, 1);
    campaign
        .scene_mut(tavern)
        .unwrap()
        .fog_mut()
        .set_revealed(grid, cell, true);

    assert!(campaign.add_today(crypt));
    assert!(campaign.add_today(tavern));
    assert!(campaign.add_today(castle));
    assert!(!campaign.add_today(tavern));
    assert!(!campaign.add_today(CampaignSceneId(99)));
    assert!(campaign.move_today(crypt, castle));
    assert_eq!(campaign.today(), &[tavern, castle, crypt]);
    assert_eq!(
        campaign
            .search_scenes("  МЕЛЬНИЦА ")
            .map(|s| s.id)
            .collect::<Vec<_>>(),
        [mill]
    );
    assert_eq!(campaign.search_scenes("замок").count(), 1);

    let mut selection = SceneSelection::default();
    assert!(selection.select(&campaign, tavern));
    assert!(selection.show(&mut campaign, "2026-12-02"));
    let before = campaign.clone();
    assert!(selection.select(&campaign, mill));
    assert_eq!(selection.preview(&campaign).unwrap().name, "Мельница");
    selection.cancel();
    assert!(!selection.show(&mut campaign, "2026-12-02"));
    assert_eq!(campaign, before);

    assert!(selection.select(&campaign, mill));
    assert!(selection.show(&mut campaign, "2026-12-02"));
    assert_eq!(campaign.previous(), Some(tavern));
    assert!(selection.select(&campaign, campaign.previous().unwrap()));
    assert!(
        selection
            .preview(&campaign)
            .unwrap()
            .fog()
            .is_revealed(grid, cell)
    );
    selection.cancel();
    assert!(selection.select(&campaign, castle));
    assert!(selection.show(&mut campaign, "2026-12-02"));
    assert_eq!(campaign.current(), Some(castle));
    assert_eq!(campaign.previous(), Some(mill));
    assert_eq!(
        campaign.journal()[0].scenes,
        ["Таверна", "Мельница", "Замок"]
    );
    assert_eq!(campaign.today(), &[tavern, castle, crypt]);
    assert_eq!(
        campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap(),
        campaign
    );
    assert!(campaign.remove_today(castle));
    assert!(campaign.scene(castle).is_some());
    assert!(campaign.remove_scene(tavern));
    assert_eq!(campaign.today(), &[crypt]);
    assert!(campaign.remove_scene(mill));
    assert_eq!(campaign.previous(), None);
    assert!(campaign.validate().is_ok());
}

#[test]
fn campaign_panel_migrates_format_five() {
    let old = include_str!("fixtures/campaign_v5.ron");
    let campaign = campaign_from_ron(old).unwrap();
    assert!(campaign.today().is_empty());
    assert_eq!(campaign.previous(), None);
    assert_eq!(campaign.current(), Some(CampaignSceneId(1)));
    assert_eq!(campaign.journal()[0].scenes, ["Таверна"]);
    assert!(campaign_to_ron(&campaign).unwrap().contains("format: 6"));
}

#[test]
fn player_frame_turns_the_table_crop_and_hides_props_under_fog() {
    let grid = GridSize::new(3, 1).unwrap();
    let mut scene = Scene::new("Crop", grid, ThemeId(0));
    scene.ambient = LightLevel::Bright;
    scene.fog_mut().set_all(grid, false);
    scene.fog_mut().set_revealed(grid, CellPos::new(0, 0), true);
    scene
        .add_object(NewObject {
            prop: "bench".into(),
            pos: CellPos::new(0, 0),
            width: 2,
            height: 1,
            rotation: Rotation::R0,
            blocks: Blocks::NONE,
        })
        .unwrap();
    let calibration = Calibration::default();
    let px = calibration.cell_px();
    let mut viewport = Viewport::new(
        ScreenSize {
            width_px: px,
            height_px: px * 2,
        },
        calibration,
    );
    viewport.turn_clockwise(grid);
    let prop = [255, 32, 16, 255, 255, 32, 16, 255];
    let frame = player_frame(
        &scene,
        viewport,
        |_, _| None,
        |_| {
            Some(PropPicture {
                width: 2,
                height: 1,
                rgba: &prop,
            })
        },
    );
    let sample = |y| {
        let i = ((y * frame.width + frame.width / 2) * 4) as usize;
        &frame.pixels[i..i + 4]
    };
    assert_eq!(sample(px / 2), &prop[..4]);
    assert_eq!(sample(3 * px / 2), &Palette::default().fog);
}

#![allow(clippy::unwrap_used)]

use table_core::calibration::Calibration;
use table_core::campaign::{Campaign, CampaignSceneId, SceneSelection};
use table_core::files::{CAMPAIGN_FORMAT, campaign_from_ron, campaign_to_ron};
use table_core::grid::{CellPos, GridSize};
use table_core::light::{LightLevel, LightSource};
use table_core::preview::{MINI, PropPicture, player_frame};
use table_core::render::{Palette, View, cell_colors};
use table_core::scene::{Blocks, Cell, CellKind, NewObject, Rotation, Scene, ThemeId};
use table_core::spells::light_with_casts;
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
    assert_eq!(campaign.today(), []);
    assert_eq!(campaign.previous(), None);
    assert_eq!(campaign.current(), Some(CampaignSceneId(1)));
    assert_eq!(campaign.journal()[0].scenes, ["Таверна"]);
    assert!(
        campaign_to_ron(&campaign)
            .unwrap()
            .contains(&format!("format: {CAMPAIGN_FORMAT}"))
    );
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

#[test]
fn player_frame_masks_secret_doors_and_keeps_scene_lights_and_openings() {
    let grid = GridSize::new(3, 1).unwrap();
    let mut scene = Scene::new("Dark room", grid, ThemeId(0));
    scene.fog_mut().set_all(grid, true);
    let torch = CellPos::new(0, 0);
    let secret = CellPos::new(1, 0);
    let door = CellPos::new(2, 0);
    scene
        .set_cell(
            torch,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    scene.add_light(LightSource::torch(torch)).unwrap();
    for (pos, secret) in [(secret, true), (door, false)] {
        scene
            .set_cell(
                pos,
                Cell {
                    kind: CellKind::Door {
                        open: false,
                        secret,
                    },
                    ..Cell::default()
                },
            )
            .unwrap();
    }
    let calibration = Calibration::default();
    let px = calibration.cell_px();
    let viewport = Viewport::new(
        ScreenSize {
            width_px: 3 * px,
            height_px: px,
        },
        calibration,
    );
    let floor = [130, 200, 160, 255];
    let wall = [255, 0, 255, 255];
    let floor_mini = vec![floor; (MINI * MINI) as usize];
    let wall_mini = vec![wall; (MINI * MINI) as usize];
    let frame = player_frame(
        &scene,
        viewport,
        |_, cell| {
            Some(if cell.kind == CellKind::Wall {
                &wall_mini
            } else {
                &floor_mini
            })
        },
        |_| None,
    );
    let sample = |x| {
        let offset = ((px / 2 * frame.width + x) * 4) as usize;
        &frame.pixels[offset..offset + 4]
    };
    assert_eq!(sample(px / 2), floor);
    let secret_pixel = sample(3 * px / 2);
    assert!(secret_pixel[0] > 0);
    assert_eq!(secret_pixel[0], secret_pixel[2]);
    assert_eq!(secret_pixel[1], 0);
    let flat = cell_colors(
        &scene.table_view(),
        &light_with_casts(&scene, &[]),
        &Palette::default(),
        View::Table,
    );
    assert_eq!(sample(5 * px / 2), flat[2]);
}

#[test]
fn all_locations_are_listed_without_expanding() {
    use table_core::campaign_panel::{Row, rows};

    let mut campaign = Campaign::new("Test");
    assert_eq!(
        rows(&campaign, ""),
        [Row::Today, Row::All, Row::NoLocations]
    );
    let grid = GridSize::new(2, 2).unwrap();
    let hall = campaign.add_scene_copy(&Scene::new("Hall", grid, ThemeId(0)), None);
    let pier = campaign.add_scene_copy(&Scene::new("Pier", grid, ThemeId(0)), None);
    assert!(campaign.add_today(pier));
    let all_hall = Row::Scene {
        id: hall,
        name: "Hall",
        today: false,
        reorder: false,
    };
    let all_pier = Row::Scene {
        id: pier,
        name: "Pier",
        today: true,
        reorder: false,
    };
    let today_pier = Row::Scene {
        id: pier,
        name: "Pier",
        today: true,
        reorder: true,
    };
    assert_eq!(
        rows(&campaign, " "),
        [Row::Today, today_pier, Row::All, all_hall, all_pier]
    );
    assert_eq!(rows(&campaign, "PIE"), [Row::All, all_pier]);
    assert_eq!(rows(&campaign, "missing"), [Row::All, Row::NoMatches]);
}

#[test]
fn active_prop_in_open_air_overlays_the_projected_ground() {
    let grid = GridSize::new(1, 1).unwrap();
    let mut scene = Scene::new("Market", grid, ThemeId(0));
    scene.fog_mut().set_all(grid, true);
    scene.add_floor_above("Bridge").unwrap();
    scene.ambient = LightLevel::Bright;
    scene.fog_mut().set_all(grid, true);
    scene
        .add_object(NewObject {
            prop: "flag".into(),
            pos: CellPos::new(0, 0),
            width: 1,
            height: 1,
            rotation: Rotation::R0,
            blocks: Blocks::NONE,
        })
        .unwrap();
    let calibration = Calibration::default();
    let px = calibration.cell_px();
    let viewport = Viewport::new(
        ScreenSize {
            width_px: px,
            height_px: px,
        },
        calibration,
    );
    let rgba = [255, 32, 16, 255];
    let frame = player_frame(
        &scene,
        viewport,
        |_, _| None,
        |_| {
            Some(PropPicture {
                width: 1,
                height: 1,
                rgba: &rgba,
            })
        },
    );
    assert!(frame.pixels.as_chunks::<4>().0.contains(&rgba));
}

#[test]
fn campaign_curtain_migrates_round_trips_and_resets() {
    let mut campaign = campaign_from_ron(include_str!("fixtures/campaign_v17.ron")).unwrap();
    assert!(campaign.active_curtain.is_none());
    let image = table_core::image_board::ImageBoard::new(vec![42], [1, 1]).unwrap();
    campaign
        .curtains
        .push(table_core::campaign::CampaignCurtain {
            name: "First".into(),
            image: image.clone(),
        });
    campaign.active_curtain = Some(0);
    let mut loaded = campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap();
    assert_eq!(loaded.curtains[0].image, image);
    loaded.remove_curtain(0);
    assert!(
        campaign_from_ron(&campaign_to_ron(&loaded).unwrap())
            .unwrap()
            .active_curtain
            .is_none()
    );
}

#[test]
fn legacy_curtain_becomes_selected_library_entry() {
    let campaign = campaign_from_ron(include_str!("fixtures/campaign_v18_curtain.ron")).unwrap();
    let saved = campaign_to_ron(&campaign).unwrap();
    assert!(saved.contains("curtains: ["));
    assert!(saved.contains("active_curtain: Some(0)"));
}

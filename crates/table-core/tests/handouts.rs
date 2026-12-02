#![allow(clippy::unwrap_used)]

use table_core::calibration::Calibration;
use table_core::campaign::{Campaign, CampaignSceneId};
use table_core::files::{campaign_from_ron, campaign_to_ron, scene_from_ron};
use table_core::handouts::HandoutKind;
use table_core::image_board::{ImageBoard, ImageView};
use table_core::menu::Command;
use table_core::session::Session;
use table_core::viewport::{ScreenSize, Viewport};

#[test]
#[allow(clippy::too_many_lines)]
fn campaign_handouts_show_and_return_without_changing_the_battle() {
    let mut scene = scene_from_ron(include_str!("fixtures/scene_with_image_v4.ron")).unwrap();
    let upper = scene.add_floor_above("Gallery").unwrap();
    let viewport = Viewport::new(
        ScreenSize {
            width_px: 640,
            height_px: 480,
        },
        Calibration::default(),
    );
    let mut session = Session::new(scene.clone(), viewport);
    let mut campaign = Campaign::new("City");
    let mut saved_scene = scene.clone();
    assert!(saved_scene.select_floor(0));
    let tavern = campaign.add_scene_copy(&saved_scene, None);
    let gate = campaign.add_scene_copy(&saved_scene, None);
    let board = ImageBoard::new(vec![42], [400, 200]).unwrap();
    let map = campaign
        .handouts_mut()
        .add("City Map", HandoutKind::Map, board.clone())
        .unwrap();
    let portrait = campaign
        .handouts_mut()
        .add("Culprit", HandoutKind::Portrait, board)
        .unwrap();
    assert!(campaign.handouts_mut().edit(
        portrait,
        "Secret portrait",
        HandoutKind::Portrait,
        "The miller"
    ));
    assert!(campaign.attach_handout(tavern, map));
    assert!(campaign.attach_handout(tavern, portrait));
    assert!(campaign.attach_handout(gate, map));
    assert!(!campaign.attach_handout(CampaignSceneId(999), map));
    assert!(campaign.handouts_mut().move_by(tavern, portrait, -1));
    assert_eq!(campaign.handouts().links(tavern)[0].id(), portrait);
    assert_eq!(
        campaign
            .handouts()
            .search("  CITY ", Some(HandoutKind::Map))
            .count(),
        1
    );

    session.apply(None, Command::ToggleCurtain);
    let closed = session.curtain.is_closed();
    let viewport = session.viewport;
    let mut view = ImageView::default();
    view.zoom_at([400, 200], [400.0, 200.0], [200.0, 100.0], 2.0);
    assert!(campaign.handouts_mut().save_frame(tavern, map, view));
    assert!(campaign.handouts_mut().add_marker(tavern, map, [190, 100]));
    assert!(session.show_handout(campaign.handouts(), map));
    assert_eq!(session.active_handout(), Some(map));
    assert_eq!(campaign.handouts().search("portrait", None).count(), 1);
    assert_eq!(session.active_handout(), Some(map));
    assert!(campaign.handouts_mut().place_party(map, [200, 110]));
    assert!(campaign.handouts_mut().place_party(map, [210, 110]));
    assert_eq!(
        campaign.handouts().picture(tavern, map).unwrap().party,
        Some([210, 110])
    );
    assert_eq!(
        campaign.handouts().picture(tavern, map).unwrap().markers,
        &[[190, 100]]
    );
    assert!(
        campaign
            .handouts()
            .picture(gate, map)
            .unwrap()
            .markers
            .is_empty()
    );
    assert_eq!(
        campaign.handouts().picture(gate, map).unwrap().view,
        ImageView::default()
    );
    assert!(
        campaign
            .handouts()
            .picture(tavern, map)
            .unwrap()
            .view
            .frame([400, 200], [400.0, 200.0])
            .source_min[0]
            > 90.0
    );

    assert!(session.show_handout(campaign.handouts(), portrait));
    assert!(session.show_handout(campaign.handouts(), map));
    assert_eq!(session.curtain.is_closed(), closed);
    session.return_from_handout();
    assert!(!session.showing_image);
    assert_eq!(session.scene, scene);
    assert_eq!(session.scene.active_floor(), upper);
    assert_eq!(session.viewport, viewport);
    assert_eq!(session.curtain.is_closed(), closed);
    session.curtain.close();
    assert!(session.show_handout(campaign.handouts(), map));
    session.return_from_handout();
    assert!(session.curtain.is_closed());
    assert!(campaign.handouts_mut().detach(tavern, map));
    assert!(
        campaign
            .handouts()
            .picture(tavern, map)
            .unwrap()
            .markers
            .is_empty()
    );
    assert_eq!(campaign.handouts().links(gate)[0].id(), map);

    let loaded = campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap();
    assert_eq!(loaded, campaign);
    assert_eq!(
        loaded.handouts().picture(gate, map).unwrap().party,
        Some([210, 110])
    );
}

#[test]
fn format_eight_migrates_with_preparation_audio_floors_and_legacy_images() {
    let campaign = campaign_from_ron(include_str!("fixtures/campaign_v8_handouts.ron")).unwrap();
    assert_eq!(campaign.today(), &[CampaignSceneId(2), CampaignSceneId(1)]);
    assert_eq!(campaign.previous(), Some(CampaignSceneId(2)));
    assert_eq!(campaign.audio().search("").count(), 1);
    assert_eq!(campaign.scenes()[0].scene.floors().len(), 2);
    assert!(
        !campaign.scenes()[0]
            .scene
            .image_board
            .as_ref()
            .unwrap()
            .markers()
            .is_empty()
    );
    assert_eq!(campaign.handouts().search("", None).count(), 0);
    let text = campaign_to_ron(&campaign).unwrap();
    assert!(text.contains("format: 9"));
    assert_eq!(campaign_from_ron(&text).unwrap(), campaign);
}

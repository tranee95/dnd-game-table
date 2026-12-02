use table_core::campaign::Campaign;
use table_core::files::{campaign_from_ron, campaign_to_ron, scene_from_ron, scene_to_ron};
use table_core::grid::CellPos;
use table_core::scene::{Ceiling, Cell, CellKind};

#[test]
fn legacy_scene_and_campaign_keep_the_hall() {
    let scene = scene_from_ron(include_str!("fixtures/scene_v5.ron")).unwrap();
    let campaign = campaign_from_ron(include_str!("fixtures/campaign_v6.ron")).unwrap();
    assert_eq!(campaign.scenes()[0].scene, scene);
    assert_eq!(scene.floor().elevation_ft, 0);
    assert_eq!(scene.floor().ceiling, Ceiling::default());
    assert_eq!(scene.active_floor(), 0);
    assert_eq!(scene.cell(CellPos::new(0, 0)).unwrap().kind, CellKind::Wall);
    assert_eq!(scene.notes()[0].text, "Entrance");
    assert_eq!(scene.objects()[0].prop, "barrel");
}

#[test]
fn gallery_edits_and_growth_keep_floors_independent_and_aligned() {
    let mut scene = scene_from_ron(include_str!("fixtures/scene_v5.ron")).unwrap();
    assert!(scene.configure_floor("Hall", 0, Ceiling::Feet(20)));
    let gallery = scene.add_floor_above("Gallery").unwrap();
    assert_eq!(scene.active_floor(), gallery);
    assert_eq!(scene.floor().elevation_ft, 20);
    assert!(scene.configure_floor("Gallery", 10, Ceiling::OpenSky));
    let origin = CellPos::new(0, 0);
    assert_eq!(scene.cell(origin).unwrap().kind, CellKind::Void);
    assert!(scene.notes().is_empty() && scene.objects().is_empty());
    assert!(!scene.configure_floor("Gallery", 0, Ceiling::OpenSky));
    scene
        .set_cell(
            origin,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    scene.grow_to_include(-1, -1).unwrap();
    let shifted = CellPos::new(1, 1);
    assert_eq!(
        scene.lower_floor_cell(shifted).unwrap().kind,
        CellKind::Wall
    );
    assert_eq!(scene.cell(shifted).unwrap().kind, CellKind::Floor);

    let mut campaign = Campaign::new("The hall");
    campaign.add_scene_copy(&scene, None);
    let loaded = campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap();
    let mut copy = loaded.scenes()[0].scene.clone();
    assert_eq!(
        copy,
        scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap()
    );
    assert_eq!(copy.active_floor(), 0);
    assert_eq!(copy.floor().ceiling, Ceiling::Feet(20));
    assert_eq!(copy.notes()[0].pos, shifted);
    assert!(copy.select_floor(gallery));
    assert_eq!(copy.floor().elevation_ft, 10);
    assert_eq!(copy.floor().ceiling, Ceiling::OpenSky);
    assert_eq!(copy.cell(shifted).unwrap().kind, CellKind::Floor);
}

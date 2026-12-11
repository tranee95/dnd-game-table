#![allow(clippy::unwrap_used)]

use table_core::campaign::Campaign;
use table_core::files::{
    FileError, campaign_from_ron, campaign_to_ron, scene_from_ron, scene_to_ron,
};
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
fn experimental_large_map_format_is_reserved_even_for_a_small_grid() {
    let text = r#"(format: 6, scene: (name: "Large map", theme: (0),
        grid: (cols: 2, rows: 1), terrain: []))"#;
    assert!(matches!(
        scene_from_ron(text),
        Err(FileError::Invalid(reason)) if reason.contains("experimental large-map build")
    ));
}

#[test]
fn audio_campaign_format_seven_migrates_without_losing_settings() {
    use table_core::audio::{AudioGroup, AudioTransition, audio_path};
    use table_core::store::{load_campaigns, save_campaign, scene_path};

    let root = tempfile::tempdir().unwrap();
    let file = "hall-campaign";
    let manifest = scene_path(root.path(), file);
    std::fs::write(&manifest, include_str!("fixtures/campaign_v7_audio.ron")).unwrap();
    let (mut original, errors) = load_campaigns(root.path());
    assert!(errors.is_empty(), "{errors:?}");
    let mut campaign = original.pop().unwrap().1;
    assert_eq!(campaign.name, "After audio, before floors");
    assert_eq!(campaign.players, ["Mira"]);
    let hall = &campaign.scenes()[0];
    let street = &campaign.scenes()[1];
    assert_eq!(campaign.current(), Some(hall.id));
    assert_eq!(campaign.previous(), Some(street.id));
    assert_eq!(campaign.today(), &[street.id, hall.id]);
    assert_eq!(hall.scene.floors().len(), 1);
    assert_eq!(hall.scene.floor().ceiling, Ceiling::Feet(10));
    assert_eq!(hall.scene.notes()[0].text, "Door to the street");
    assert!(
        hall.scene
            .fog()
            .is_revealed(hall.scene.grid(), CellPos::new(0, 0))
    );
    assert_eq!(campaign.journal()[0].scenes, ["Street", "Hall"]);
    let hall_id = hall.id;
    let audio = campaign.audio().clone();
    let track = audio.search("Rain recording").next().unwrap();
    assert_eq!(track.duration_ms(), 1_000);
    let music = audio.scene(hall_id).unwrap();
    let (&sound, assignment) = music.sounds(AudioGroup::Music).first_key_value().unwrap();
    assert_eq!(assignment.track, track.id());
    assert_eq!(assignment.label, "Hall music");
    assert_eq!(assignment.volume, 37);
    assert!(assignment.repeat_music);
    assert_eq!(
        music.transition(AudioGroup::Music),
        AudioTransition::Start(sound)
    );
    let ambience = audio.scene(street.id).unwrap();
    let assignment = ambience
        .sounds(AudioGroup::Ambience)
        .values()
        .next()
        .unwrap();
    assert_eq!(assignment.track, track.id());
    assert_eq!(assignment.label, "Street rain");
    assert_eq!(assignment.volume, 61);
    assert_eq!(
        ambience.transition(AudioGroup::Ambience),
        AudioTransition::FadeOut
    );

    let hall_scene = campaign.scene_mut(hall_id).unwrap();
    assert!(hall_scene.rename_floor("Hall"));
    assert!(hall_scene.add_floor_above("Gallery").is_some());
    assert!(hall_scene.rename_floor("Gallery"));
    assert!(hall_scene.select_floor(0));

    let recording = audio_path(root.path(), file, track);
    std::fs::create_dir_all(recording.parent().unwrap()).unwrap();
    let recording_bytes = b"Use the existing file without rewriting it";
    std::fs::write(&recording, recording_bytes).unwrap();
    save_campaign(root.path(), file, &campaign).unwrap();
    let text = std::fs::read_to_string(manifest).unwrap();
    assert!(text.contains("format: 16"));
    let (loaded, errors) = load_campaigns(root.path());
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(loaded[0].1, campaign);
    assert_eq!(loaded[0].1.audio(), &audio);
    assert_eq!(std::fs::read(recording).unwrap(), recording_bytes);
}

#[test]
fn gallery_edits_and_growth_keep_floors_independent_and_aligned() {
    let mut scene = scene_from_ron(include_str!("fixtures/scene_v5.ron")).unwrap();
    assert!(scene.rename_floor("Hall"));
    let gallery = scene.add_floor_above("Gallery").unwrap();
    assert_eq!(scene.active_floor(), gallery);
    assert_eq!(scene.floor().elevation_ft, 30);
    assert!(scene.rename_floor("Gallery"));
    let origin = CellPos::new(0, 0);
    assert_eq!(scene.cell(origin).unwrap().kind, CellKind::Void);
    assert!(scene.notes().is_empty() && scene.objects().is_empty());
    assert!(!scene.rename_floor("   "));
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
    assert_eq!(copy.floor().ceiling, Ceiling::default());
    assert_eq!(copy.notes()[0].pos, shifted);
    assert!(copy.select_floor(gallery));
    assert_eq!(copy.floor().elevation_ft, 30);
    assert_eq!(copy.floor().ceiling, Ceiling::default());
    assert_eq!(copy.cell(shifted).unwrap().kind, CellKind::Floor);
}

#[test]
fn lower_floor_outline_is_only_invalidated_for_the_gm() {
    use table_core::calibration::Calibration;
    use table_core::render::{RedrawChanges, RedrawState, adjacent_wall_edges};
    use table_core::session::Session;
    use table_core::viewport::{ScreenSize, Viewport};

    let scene = scene_from_ron(include_str!("fixtures/scene_v5.ron")).unwrap();
    let viewport = Viewport::new(
        ScreenSize {
            width_px: 640,
            height_px: 480,
        },
        Calibration::default(),
    );
    let mut session = Session::new(scene, viewport);
    assert_eq!(
        session.try_add_floor_above("Too large", |_| Err("file limit")),
        Err("file limit")
    );
    assert_eq!(session.scene.floors().len(), 1);
    assert!(
        session
            .try_add_floor_above("Gallery", |_| Ok::<(), ()>(()))
            .unwrap()
    );
    let mut redraw = RedrawState::default();
    redraw.update(&session);
    session.show_lower_floor = true;
    assert_eq!(
        redraw.update(&session),
        RedrawChanges {
            gm_contour: true,
            ..RedrawChanges::default()
        }
    );
    let edges: Vec<_> = adjacent_wall_edges(&session.scene, false, 0..2, 0..1).collect();
    assert_eq!(edges.len(), 4);
    assert!(edges.contains(&(CellPos::new(1, 0), CellPos::new(1, 1))));
    assert_eq!(session.viewport, viewport);
}

#[test]
fn quick_floor_cycle_uses_creation_order_and_preserves_the_table() {
    use table_core::calibration::Calibration;
    use table_core::session::Session;
    use table_core::viewport::{ScreenSize, Viewport};

    let scene = scene_from_ron(include_str!("fixtures/scene_v5.ron")).unwrap();
    let viewport = Viewport::new(
        ScreenSize {
            width_px: 640,
            height_px: 480,
        },
        Calibration::default(),
    );
    let mut gm = Session::new(scene, viewport);
    assert!(!gm.cycle_floor());
    for name in ["Gallery", "Landing"] {
        gm.try_add_floor_above(name, |_| Ok::<_, ()>(())).unwrap();
    }
    assert!(gm.scene.rename_floor("Landing"));
    for expected in [0, 1, 2] {
        gm.apply(None, table_core::menu::Command::CycleFloor);
        assert_eq!(gm.scene.active_floor(), expected);
        assert_eq!(gm.table_floor(), 0);
    }
    gm.curtain.close();
    gm.apply(None, table_core::menu::Command::ShowFloor);
    assert_eq!(gm.table_floor(), 2);
    assert!(gm.curtain.is_closed());
    assert_eq!(gm.viewport, viewport);
}

#[test]
fn split_party_keeps_the_table_frame_fog_and_curtain_until_the_gm_shows_the_floor() {
    use table_core::calibration::Calibration;
    use table_core::session::Session;
    use table_core::viewport::{ScreenSize, Viewport};

    let scene = scene_from_ron(include_str!("fixtures/scene_v5.ron")).unwrap();
    let viewport = Viewport::new(
        ScreenSize {
            width_px: 640,
            height_px: 480,
        },
        Calibration::default(),
    );
    let mut viewport = viewport;
    viewport.turn_clockwise(scene.grid());
    let mut session = Session::new(scene, viewport);
    session.curtain.toggle();
    session
        .try_add_floor_above("Gallery", |_| Ok::<_, ()>(()))
        .unwrap();
    assert_eq!(session.scene.active_floor(), 1);
    assert_eq!(session.table_floor(), 0);
    assert!(!session.curtain.is_closed());
    let spot = CellPos::new(0, 0);
    assert!(session.mark_floor_position(spot, "Scout"));
    assert!(session.show_selected_floor());
    assert_eq!(session.table_floor(), 1);
    assert_eq!(session.viewport, viewport);
    session.curtain.close();
    assert!(session.select_floor(0));
    assert!(session.mark_floor_position(spot, "Companion"));
    assert!(session.show_selected_floor());
    assert!(session.curtain.is_closed());
    assert_eq!(session.table_floor(), 0);
    assert_eq!(session.viewport, viewport);
    assert_eq!(session.scene.floor_positions()[0].label, "Companion");
    assert!(session.select_floor(1));
    assert_eq!(session.scene.floor_positions()[0].label, "Scout");
}

#[test]
fn tavern_projection_uses_only_revealed_hall_cells_and_upper_balcony_geometry() {
    use table_core::render::{FloorProjection, TavernView};
    use table_core::scene::{BalconyMark, GateSide};

    let mut scene = scene_from_ron(include_str!("fixtures/scene_v5.ron")).unwrap();
    let deck = CellPos::new(0, 0);
    let room = CellPos::new(1, 0);
    let gallery = scene.add_floor_above("Gallery").unwrap();
    scene
        .set_cell(
            deck,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    scene
        .set_cell(
            room,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    assert!(scene.set_balcony_mark(deck, BalconyMark::Deck, true));
    assert!(scene.set_balcony_mark(deck, BalconyMark::Railing(GateSide::West), true));
    assert!(scene.set_balcony_mark(deck, BalconyMark::Opening(GateSide::East), true));
    assert!(scene.set_balcony_mark(room, BalconyMark::OpenEdge(GateSide::East), true));

    let grid = scene.grid();
    scene.select_floor(0);
    scene.fog_mut().set_all(grid, true);
    scene.select_floor(gallery);
    let below = TavernView::new(&scene, 0);
    assert_eq!(below.cell(deck), FloorProjection::Overhead);
    assert_eq!(below.cell(room), FloorProjection::Active);
    assert_eq!(below.overhead().collect::<Vec<_>>().len(), 1);

    scene.select_floor(0);
    scene.fog_mut().set_all(grid, false);
    scene.fog_mut().set_revealed(grid, room, true);
    scene.select_floor(gallery);
    scene
        .set_cell(
            room,
            Cell {
                kind: CellKind::Wall,
                ..Cell::default()
            },
        )
        .unwrap();
    scene.fog_mut().set_revealed(grid, room, false);
    let projection = TavernView::new(&scene, gallery);
    assert!(!projection.draw_active_tile(room));
    let outlines = table_core::walls::wall_outline_visible(&scene, 0.1, |pos| {
        projection.draw_active_tile(pos)
    });
    assert_eq!(outlines, Vec::<table_core::walls::Strip>::new());
    assert!(scene.set_cell(room, Cell::default()).is_ok());
    let above = TavernView::new(&scene, gallery);
    assert_eq!(above.cell(deck), FloorProjection::Active);
    assert_eq!(above.cell(room), FloorProjection::Below);
    assert!(scene.set_balcony_mark(deck, BalconyMark::FloorOpening, true));
    assert_eq!(
        TavernView::new(&scene, gallery).cell(deck),
        FloorProjection::Hidden
    );
    scene.select_floor(0);
    scene.fog_mut().set_revealed(grid, room, false);
    scene.select_floor(gallery);
    assert_eq!(
        TavernView::new(&scene, gallery).cell(room),
        FloorProjection::Hidden
    );
}

#[test]
fn floors_from_previous_formats_keep_contents_and_can_save_geometry_and_positions() {
    use table_core::scene::{BalconyMark, GateSide};
    let mut scene = scene_from_ron(include_str!("fixtures/scene_v7_floors.ron")).unwrap();
    let mut campaign = campaign_from_ron(include_str!("fixtures/campaign_v9_floors.ron")).unwrap();
    let id = campaign.scenes()[0].id;
    assert_eq!(campaign.scenes()[0].scene, scene);
    assert_eq!(scene.floor().name, "Hall");
    let spot = CellPos::new(0, 0);
    assert!(scene.fog().is_revealed(scene.grid(), spot));
    assert!(scene.set_floor_position(spot, "Companion"));
    assert!(scene.select_floor(1));
    assert_eq!(scene.floor().name, "Gallery");
    assert!(scene.balcony().is_empty() && scene.floor_positions().is_empty());
    assert!(scene.set_balcony_mark(spot, BalconyMark::Deck, true));
    assert!(scene.set_balcony_mark(spot, BalconyMark::Railing(GateSide::North), true));
    assert!(scene.set_floor_position(spot, "Scout"));
    scene.grow_to_include(-1, -1).unwrap();
    let shifted = CellPos::new(1, 1);
    assert!(scene.balcony()[&shifted].deck);
    assert_eq!(scene.floor_positions()[0].pos, shifted);
    let standalone = scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap();
    assert!(standalone.same_content(&scene));
    assert_eq!(standalone.active_floor(), 0);
    assert_eq!(standalone.floor_positions()[0].label, "Companion");
    assert!(scene.select_floor(0));
    *campaign.scene_mut(id).unwrap() = scene;
    let embedded = campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap();
    assert_eq!(embedded, campaign);
    assert_eq!(
        embedded.scenes()[0].scene.at_floor(1).floor_positions()[0].label,
        "Scout"
    );
}

#[test]
fn market_remains_visible_beside_unmarked_upper_rooms() {
    use table_core::render::TavernView;

    let mut scene = scene_from_ron(include_str!("fixtures/scene_v5.ron")).unwrap();
    let upstairs = scene.add_floor_above("Market gallery").unwrap();
    let bridge = CellPos::new(0, 0);
    scene
        .set_cell(
            bridge,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    let view = TavernView::new(&scene, upstairs);
    assert!(view.active_surface(bridge));
    assert!(!view.active_surface(CellPos::new(1, 0)));
    assert_eq!(view.lower().unwrap().active_floor(), 0);
}

#[test]
fn roof_edits_survive_reopening_scene_and_embedded_campaign() {
    use table_core::grid::GridSize;
    use table_core::render::TavernView;
    use table_core::scene::{Scene, ThemeId};
    let mut scene = Scene::new("Bazaar", GridSize::new(11, 6).unwrap(), ThemeId(0));
    for offset in [0, 6] {
        for y in 0..5 {
            for x in 0..5 {
                let kind = if (1..4).contains(&x) && (1..4).contains(&y) {
                    CellKind::Floor
                } else {
                    CellKind::Wall
                };
                scene
                    .set_cell(
                        CellPos::new(x + offset, y),
                        Cell {
                            kind,
                            ..Cell::default()
                        },
                    )
                    .unwrap();
            }
        }
    }
    scene.add_floor_above("Empty").unwrap();
    let high = scene.add_floor_above("Gallery").unwrap();
    let left = CellPos::new(2, 2);
    let right = CellPos::new(8, 2);
    let view = TavernView::new(&scene, high);
    assert_eq!(view.source_floor(left), 0);
    assert!(view.roof_at(left) && view.roof_at(right));
    assert!(!view.roof_at(CellPos::new(5, 2)));
    scene.edit_roof(0, left, table_core::scene::RoofEdit::RemoveRoof);
    scene.edit_roof(0, right, table_core::scene::RoofEdit::RemoveCell);
    let saved = scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap();
    let view = TavernView::new(&saved, high);
    assert!(!view.roof_at(left) && !view.roof_at(right));
    assert!(view.roof_at(CellPos::new(7, 2)));
    assert!(!view.roof_at(CellPos::new(1, 2)));
    let mut campaign = campaign_from_ron(include_str!("fixtures/campaign_v13.ron")).unwrap();
    let id = campaign.add_scene_copy(&saved, None);
    let loaded = campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap();
    assert!(saved.same_content(loaded.scene(id).unwrap()));
    let legacy = scene_from_ron(include_str!("fixtures/scene_v10.ron")).unwrap();
    assert!(legacy.same_content(&scene_from_ron(&scene_to_ron(&legacy).unwrap()).unwrap()));
}

#[test]
fn legacy_stair_position_moves_to_the_new_landing() {
    let scene = scene_from_ron(include_str!("fixtures/scene_v11_floor_stack.ron")).unwrap();
    let stair = &scene.stairs()[0];
    assert_eq!(scene.at_floor(1).floor().elevation_ft, 30);
    assert_eq!(stair.feet(&scene), 30);
    assert_eq!(stair.positions[0].name, "Guard");
    assert_eq!(stair.positions[0].feet, 30);
    scene.validate().unwrap();
    let reopened = scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap();
    assert_eq!(reopened, scene);
}

#[test]
fn embedded_stair_position_migrates_like_the_standalone_copy() {
    let campaign =
        campaign_from_ron(include_str!("fixtures/campaign_v14_floor_stack.ron")).unwrap();
    let scene = &campaign.scenes()[0].scene;
    assert_eq!(scene.stairs()[0].positions[0].feet, 30);
    assert_eq!(
        campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap(),
        campaign
    );
}

#[test]
fn adjacent_insert_preserves_floor_indices_and_uniform_height() {
    let mut scene = scene_from_ron(include_str!("fixtures/scene_v11_floor_stack.ron")).unwrap();
    let upper = scene.add_floor_above("Middle").unwrap();
    assert_eq!(scene.floor().elevation_ft, 30);
    assert_eq!(scene.at_floor(1).floor().elevation_ft, 60);
    assert_eq!(scene.adjacent_floor(true), Some(1));
    assert_eq!(scene.stairs()[0].ends[1].floor, 1);
    assert_eq!(scene.active_floor(), upper);
}

#[test]
fn laying_the_same_floor_closes_a_cutout() {
    use table_core::edit::{Paint, paint_look};
    use table_core::scene::BalconyMark;
    let mut scene = scene_from_ron(include_str!("fixtures/scene_v11_floor_stack.ron")).unwrap();
    scene.select_floor(1);
    let pos = CellPos::new(0, 0);
    scene.set_balcony_mark(pos, BalconyMark::FloorOpening, true);
    assert_eq!(paint_look(&mut scene, &[pos], Paint::Floor, 0), 1);
    assert!(scene.balcony().get(&pos).is_none_or(|mark| !mark.opening));
}

#[test]
fn previous_material_formats_load_and_edited_roofs_and_edges_round_trip() {
    use table_core::files::{campaign_from_ron, campaign_to_ron, scene_from_ron, scene_to_ron};
    use table_core::scene::{BalconyMark, GateSide, RoofEdit, RoofMaterial};
    let mut scene = scene_from_ron(include_str!("fixtures/scene_v12_materials.ron")).unwrap();
    let campaign = campaign_from_ron(include_str!("fixtures/campaign_v15_materials.ron")).unwrap();
    assert_eq!(
        campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap(),
        campaign
    );
    let pos = table_core::grid::CellPos::new(0, 0);
    assert_eq!(scene.roof_material(pos), RoofMaterial::Clay);
    scene.edit_roof(0, pos, RoofEdit::AddCell);
    scene.edit_roof(0, pos, RoofEdit::Finish(RoofMaterial::Slate));
    scene.select_floor(1);
    scene
        .set_cell(
            pos,
            table_core::scene::Cell {
                kind: table_core::scene::CellKind::Floor,
                ..Default::default()
            },
        )
        .unwrap();
    scene.set_balcony_mark(pos, BalconyMark::FloorOpening, false);
    assert!(scene.set_balcony_mark(pos, BalconyMark::IronRailing(GateSide::West), true));
    scene.select_floor(0);
    assert_eq!(
        scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap(),
        scene
    );
    scene.select_floor(0);
    assert_eq!(scene.roof_material(pos), RoofMaterial::Slate);
}

#[test]
fn current_formats_reject_an_irregular_floor_interval() {
    let scene = include_str!("fixtures/scene_v12_materials.ron")
        .replace("elevation_ft: 30", "elevation_ft: 35");
    let campaign = include_str!("fixtures/campaign_v15_materials.ron")
        .replace("elevation_ft: 30", "elevation_ft: 35");
    assert!(scene_from_ron(&scene).is_err());
    assert!(campaign_from_ron(&campaign).is_err());
}

#[test]
fn cut_floor_brush_opens_the_visible_roof_from_an_empty_storey() {
    use table_core::edit::CutStroke;
    use table_core::grid::GridSize;
    use table_core::render::TavernView;
    use table_core::scene::{RoofEdit, Scene, ThemeId};
    let mut scene = Scene::new("Hall", GridSize::new(5, 5).unwrap(), ThemeId(0));
    for y in 0..5 {
        for x in 0..5 {
            let border = x == 0 || y == 0 || x == 4 || y == 4;
            scene
                .set_cell(
                    CellPos::new(x, y),
                    Cell {
                        kind: if border {
                            CellKind::Wall
                        } else {
                            CellKind::Floor
                        },
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
    }
    let middle = CellPos::new(2, 2);
    let neighbor = CellPos::new(1, 2);
    let explicit = CellPos::new(3, 2);
    scene.edit_roof(0, explicit, RoofEdit::AddCell);
    let top = scene.add_floor_above("Attic").unwrap();
    assert!(TavernView::new(&scene, top).roof_at(middle));
    assert!(CutStroke::default().apply(&mut scene, &[middle, explicit]));
    assert!(!CutStroke::default().apply(&mut scene, &[middle, explicit]));
    let loaded = scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap();
    let view = TavernView::new(&loaded, top);
    assert!(!view.roof_at(middle) && !view.roof_at(explicit));
    assert!(view.roof_at(neighbor));
    assert_eq!(view.source_floor(middle), 0);
    assert_eq!(
        loaded.at_floor(0).cell(middle).unwrap().kind,
        CellKind::Floor
    );
    assert_eq!(scene.active_floor(), top);
}

#[test]
fn a_held_cut_brush_takes_only_one_surface_per_cell() {
    use table_core::{
        edit::CutStroke,
        grid::GridSize,
        render::TavernView,
        scene::{RoofEdit, Scene, ThemeId},
    };
    let mut scene = Scene::new("Hall", GridSize::new(2, 1).unwrap(), ThemeId(0));
    let cell = CellPos::new(0, 0);
    scene.edit_roof(0, cell, RoofEdit::AddCell);
    let top = scene.add_floor_above("Gallery").unwrap();
    scene
        .set_cell(
            cell,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    let mut stroke = CutStroke::default();
    assert!(stroke.apply(&mut scene, &[cell]));
    assert!(!stroke.apply(&mut scene, &[cell, CellPos::new(1, 0)]));
    assert!(TavernView::new(&scene, top).roof_at(cell));
    assert!(CutStroke::default().apply(&mut scene, &[cell]));
    assert!(!TavernView::new(&scene, top).roof_at(cell));
}

#[test]
fn empty_basements_have_no_default_terrain_texture() {
    use table_core::{
        grid::GridSize,
        scene::{Scene, ThemeId},
    };
    let mut scene = Scene::new("Hall", GridSize::new(3, 3).unwrap(), ThemeId(0));
    let pos = CellPos::new(1, 1);
    assert!(scene.terrain_cell(pos).is_some());
    for name in ["Cellar", "Vault"] {
        scene.insert_floor(name, false).unwrap();
        assert!(scene.terrain_cell(pos).is_none());
        let floor = Cell {
            kind: CellKind::Floor,
            ..Cell::default()
        };
        scene.set_cell(pos, floor).unwrap();
        assert_eq!(scene.terrain_cell(pos), Some(floor));
    }
}

#[test]
fn rails_interrupt_inferred_roofs_and_keep_their_material_from_above() {
    use table_core::{
        grid::GridSize,
        render::{TavernView, View},
        scene::{BalconyMark, GateSide, Scene, ThemeId},
    };
    let mut scene = Scene::new("Hall", GridSize::new(5, 5).unwrap(), ThemeId(0));
    scene.insert_floor("Cellar", false).unwrap();
    scene.select_floor(0);
    for y in 0..5 {
        for x in 0..5 {
            let kind = if x == 0 || x == 4 || y == 0 || y == 4 {
                CellKind::Wall
            } else {
                CellKind::Floor
            };
            scene
                .set_cell(
                    CellPos::new(x, y),
                    Cell {
                        kind,
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
    }
    let pos = CellPos::new(2, 2);
    scene.set_balcony_mark(CellPos::new(3, 2), BalconyMark::FloorOpening, true);
    assert!(scene.roof_cells().contains(&pos));
    scene.set_balcony_mark(pos, BalconyMark::IronRailing(GateSide::East), true);
    let original = scene.balcony()[&pos];
    let top = scene.add_floor_above("Attic").unwrap();
    let view = TavernView::new(&scene, top);
    assert!(!view.roof_at(pos));
    assert!(view.roof_at(CellPos::new(1, 2)));
    assert!(
        view.lower_rails(View::Gm)
            .any(|(p, m, _)| p == pos && m.edges == original.edges)
    );
    scene
        .set_cell(
            pos,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    assert!(
        !TavernView::new(&scene, top)
            .lower_rails(View::Gm)
            .any(|(p, _, _)| p == pos)
    );
}

#[test]
fn outdoor_ground_stops_projection_at_zero_when_a_basement_exists() {
    use table_core::{
        grid::GridSize,
        render::TavernView,
        scene::{BalconyMark, Scene, ThemeId},
    };
    let mut scene = Scene::new("Ground", GridSize::new(3, 3).unwrap(), ThemeId(0));
    let ground = scene.active_floor();
    let cellar = scene.insert_floor("Cellar", false).unwrap();
    let outside = CellPos::new(0, 0);
    let opening = CellPos::new(1, 1);
    let floor = Cell {
        kind: CellKind::Floor,
        ..Cell::default()
    };
    scene.set_cell(opening, floor).unwrap();
    assert!(scene.terrain_cell(outside).is_none());
    scene.select_floor(ground);
    scene.set_cell(opening, floor).unwrap();
    scene.set_balcony_mark(opening, BalconyMark::FloorOpening, true);
    let view = TavernView::new(&scene, ground);
    assert!(view.active_surface(outside));
    assert_eq!(view.source_floor(outside), ground);
    assert_eq!(view.source_floor(opening), cellar);
    let top = scene.add_floor_above("Gallery").unwrap();
    let view = TavernView::new(&scene, top);
    assert!(!view.active_surface(outside));
    assert_eq!(view.source_floor(outside), ground);
    assert_eq!(view.source_floor(opening), cellar);
    scene.set_cell(opening, floor).unwrap();
    assert_eq!(TavernView::new(&scene, top).source_floor(opening), top);
}

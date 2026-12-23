//! Editable openings and continuous masonry on the tactical grid.
#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    construction::{WallControl, WallEvent, WallShape},
    files::{campaign_from_ron, campaign_to_ron, scene_from_ron, scene_to_ron},
    grid::{CellPos, GridSize},
    menu::Command,
    scene::{Cell, CellKind, Scene, ThemeId},
    session::Session,
    tools::Mode,
    viewport::{ScreenSize, Viewport},
    walls::{
        Masonry,
        WallAxis::{Horizontal, Vertical},
    },
};
const P: fn(u32, u32) -> CellPos = CellPos::new;
fn game() -> Session {
    Session::new(
        Scene::new("Workshop", GridSize::new(22, 18).unwrap(), ThemeId(0)),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    )
}
fn draw(s: &mut Session, mode: Mode, a: (i64, i64), b: (i64, i64)) {
    s.apply(None, Command::SetMode(mode));
    s.wall_event(WallEvent::Press(a), None);
    s.wall_event(WallEvent::Release(b), None).unwrap();
    s.cancel_wall_gesture();
}
fn diagonal() -> Session {
    let mut s = game();
    s.wall_look = 3;
    draw(&mut s, Mode::WallLine, (2, 2), (15, 15));
    s
}

#[test]
fn diagonal_frame_checks_the_floor_copied_into_the_approach() {
    let pack =
        table_core::pack::pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron"))
            .unwrap();
    let (theme, look, _) = pack
        .catalog(CellKind::Floor)
        .into_iter()
        .find(|(_, _, m)| m.flow)
        .unwrap();
    for mode in [Mode::Door, Mode::SecretDoor, Mode::Gate] {
        let mut s = diagonal();
        s.apply(None, Command::SetMode(mode));
        s.wall_control(WallControl::Axis(Some(Horizontal)));
        let p = P(7, 7);
        assert!(s.opening_plan_with_pack(p, Some(&pack)).is_ok());
        s.scene
            .set_cell(
                P(7, 9),
                Cell {
                    kind: CellKind::Floor,
                    theme,
                    look,
                },
            )
            .unwrap();
        assert!(
            s.opening_plan_with_pack(p, Some(&pack)).is_err(),
            "{mode:?}"
        );
    }
}

#[test]
fn diagonal_frame_preserves_a_rounded_terrain_corner_under_the_post() {
    let mut s = diagonal();
    s.apply(None, Command::SetMode(Mode::TerrainRect));
    s.set_wall_shape(WallShape::Rectangle);
    draw(&mut s, Mode::TerrainRect, (8, 7), (12, 3));
    assert!(s.scene.rounded_ground(P(8, 7)));
    s.apply(None, Command::SetMode(Mode::SecretDoor));
    s.wall_control(WallControl::Axis(Some(Horizontal)));
    let before = s.scene.clone();
    if let Ok(plan) = s.opening_plan(P(7, 7)) {
        s.commit_opening(&plan, None).unwrap();
        assert_eq!(s.scene.table_view(), before);
        assert!(s.scene.restore_wall(P(7, 7)));
    }
    assert_eq!(s.scene, before);
}

#[test]
fn diagonal_secret_frame_cannot_cast_a_shadow_on_the_player_display() {
    use table_core::{light::LightSource, spells::light_with_casts};
    let mut s = diagonal();
    s.scene.add_light(LightSource::torch(P(8, 4))).unwrap();
    let shadow = |scene: &Scene| light_with_casts(scene, &[]).get(P(8, 8));
    let before = shadow(&s.table_scene());
    s.apply(None, Command::SetMode(Mode::SecretDoor));
    s.wall_control(WallControl::Axis(Some(Horizontal)));
    let plan = s.opening_plan(P(7, 7)).unwrap();
    s.commit_opening(&plan, None).unwrap();
    assert_ne!(shadow(&s.scene), before);
    assert_eq!(shadow(&s.table_scene()), before);
    s.scene.toggle_door(P(7, 7)).unwrap();
    assert_eq!(shadow(&s.table_scene()), shadow(&s.scene));
}

#[test]
fn diagonal_secret_frame_cannot_change_a_roof_seen_from_above() {
    use table_core::render::TavernView;
    let mut s = game();
    for y in 3..12 {
        for x in 3..y {
            s.scene
                .set_cell(
                    P(x, y),
                    Cell {
                        kind: CellKind::Floor,
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
    }
    for (a, b) in [((2, 2), (12, 12)), ((12, 12), (2, 12)), ((2, 12), (2, 2))] {
        draw(&mut s, Mode::WallLine, a, b);
    }
    let upper = s.scene.add_floor_above("Gallery").unwrap();
    s.scene.select_floor(0);
    let before = s.scene.clone();
    s.apply(None, Command::SetMode(Mode::SecretDoor));
    s.wall_control(WallControl::Axis(Some(Horizontal)));
    let plan = s.opening_plan(P(7, 7)).unwrap();
    s.commit_opening(&plan, None).unwrap();
    s.scene.select_floor(upper);
    let public = s.scene.table_view();
    let view = TavernView::new(&public, upper);
    assert_eq!(
        view.roof_footprint(0),
        TavernView::new(&before, upper).roof_footprint(0)
    );
    assert_eq!(view.lower().unwrap(), &before);
}

#[test]
fn earlier_openings_survive_scene_and_campaign_migration() {
    let mut s = scene_from_ron(include_str!("fixtures/scene_v15_opening.ron")).unwrap();
    assert!(s.restore_wall(P(2, 2)));
    assert_eq!(s.cell(P(2, 2)).unwrap().look, 2);
    let c = campaign_from_ron(include_str!("fixtures/campaign_v20_opening.ron")).unwrap();
    assert_eq!(c.trash().len(), 1);
    assert_eq!(campaign_from_ron(&campaign_to_ron(&c).unwrap()).unwrap(), c);
}
#[test]
fn diagonal_openings_clear_approaches_and_restore_the_exact_original() {
    for axis in [Horizontal, Vertical] {
        for mode in [Mode::Door, Mode::SecretDoor, Mode::Window, Mode::Gate] {
            let mut s = diagonal();
            let p = P(7, 7);
            let before = s.scene.clone();
            s.apply(None, Command::SetMode(mode));
            s.wall_control(WallControl::Axis(Some(axis)));
            let plan = s.opening_plan(p).unwrap();
            assert_eq!(plan.axis, axis);
            assert_eq!(plan.leaves.len(), if mode == Mode::Gate { 2 } else { 1 });
            assert_ne!(plan.adjustments.as_slice(), []);
            assert_eq!(s.scene, before);
            s.commit_opening(&plan, None).unwrap();
            if mode == Mode::SecretDoor {
                assert_eq!(s.scene.table_view(), before);
            }
            let mut loaded = scene_from_ron(&scene_to_ron(&s.scene).unwrap()).unwrap();
            for leaf in &plan.leaves {
                assert_eq!(loaded.wall_geometry()[leaf].opening.unwrap().axis, axis);
                for delta in [-1, 1] {
                    let next = if axis == Horizontal {
                        P(leaf.x, leaf.y.checked_add_signed(delta).unwrap())
                    } else {
                        P(leaf.x.checked_add_signed(delta).unwrap(), leaf.y)
                    };
                    assert!(!loaded.cell(next).unwrap().kind.is_partition());
                }
                if mode == Mode::Gate {
                    loaded.toggle_door(*leaf).unwrap();
                    let open = loaded.cell(*leaf).unwrap().kind.opening();
                    assert!(
                        plan.leaves
                            .iter()
                            .all(|&q| loaded.cell(q).unwrap().kind.opening() == open)
                    );
                }
            }
            assert!(loaded.restore_wall(*plan.leaves.last().unwrap()));
            assert_eq!(loaded, before);
            s.apply(None, Command::Undo);
            assert_eq!(s.scene, before);
        }
    }
}
#[test]
fn circular_openings_use_the_tangent_and_both_gate_leaves() {
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    draw(&mut s, Mode::WallRoom, (9, 9), (14, 9));
    let original = s.scene.clone();
    for (p, axis) in [(P(9, 4), Horizontal), (P(14, 9), Vertical)] {
        for mode in [Mode::Gate, Mode::Window, Mode::SecretDoor, Mode::Door] {
            s.apply(None, Command::SetMode(mode));
            let plan = s.opening_plan(p).unwrap();
            assert_eq!(plan.axis, axis);
            assert_eq!(plan.adjustments.as_slice(), []);
            s.commit_opening(&plan, None).unwrap();
            if mode == Mode::SecretDoor {
                assert_eq!(s.scene.table_view(), original);
            }
            s.wall_control(WallControl::Restore);
            let removal = s.opening_plan(*plan.leaves.last().unwrap()).unwrap();
            s.commit_opening(&removal, None).unwrap();
            assert_eq!(s.scene, original);
        }
    }
}
#[test]
fn overlapping_edits_block_restore_and_stale_plans_never_overwrite() {
    let mut s = diagonal();
    let p = P(8, 8);
    s.apply(None, Command::SetMode(Mode::Door));
    let plan = s.opening_plan(p).unwrap();
    s.commit_opening(&plan, None).unwrap();
    assert!(s.commit_opening(&plan, None).is_err());
    let q = plan.adjustments[0].pos;
    let mut changed = s.scene.cell(q).unwrap();
    changed.look = 5;
    s.scene.set_cell(q, changed).unwrap();
    let edited = s.scene.clone();
    assert!(!s.scene.restore_wall(p));
    assert_eq!(s.scene, edited);
}
#[test]
fn junctions_and_isolated_gate_leave_no_partial_openings() {
    let mut s = game();
    draw(&mut s, Mode::WallLine, (1, 6), (14, 6));
    draw(&mut s, Mode::WallLine, (6, 1), (6, 13));
    s.apply(None, Command::SetMode(Mode::Gate));
    assert!(s.opening_plan(P(6, 6)).is_err());
    s.scene
        .set_cell(
            P(18, 12),
            Cell {
                kind: CellKind::Wall,
                ..Cell::default()
            },
        )
        .unwrap();
    assert!(s.opening_plan(P(18, 12)).is_err());
}
#[test]
fn diagonals_keep_a_continuous_grain_and_never_cover_a_free_base() {
    let game = diagonal();
    let first = Masonry::at(&game.scene, P(7, 7), |_| true).unwrap();
    let second = Masonry::at(&game.scene, P(8, 8), |_| true).unwrap();
    let [x, y] = first.uv([0.5, 0.5]);
    let [u, v] = second.uv([0.5, 0.5]);
    assert!((y - v).abs() < 0.001);
    assert!((u - x - 2.0_f32.sqrt()).abs() < 0.001);
    for cell in [P(7, 6), P(8, 7), P(6, 8)] {
        if let Some(m) = Masonry::at(&game.scene, cell, |_| true) {
            for uv in [[0.5, 0.5], [0.8, 0.8], [0.1, 0.7]] {
                assert!(!m.stone(uv));
            }
        }
    }
}

#[test]
fn straight_run_meeting_a_tower_keeps_the_arc_and_visible_joint_only() {
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    draw(&mut s, Mode::WallRoom, (8, 8), (13, 8));
    let original = s.scene.clone();
    let contact = P(13, 8);
    draw(&mut s, Mode::WallLine, (13, 8), (18, 8));
    assert_eq!(
        s.scene.wall_geometry()[&contact],
        original.wall_geometry()[&contact]
    );
    let before = Masonry::at(&original, contact, |_| true).unwrap();
    assert_eq!(Masonry::at(&s.scene, contact, |p| p.x <= 13), Some(before));
    assert_ne!(Masonry::at(&s.scene, contact, |_| true), Some(before));
    s.apply(None, Command::SetMode(Mode::Door));
    assert!(s.opening_plan(contact).is_err());
}

#[test]
fn fitted_gate_tracks_growth_survives_a_campaign_roundtrip_and_preserves_a_nearby_edit() {
    use table_core::campaign::Campaign;
    let mut s = diagonal();
    s.apply(None, Command::SetMode(Mode::Gate));
    let plan = s.opening_plan(P(7, 7)).unwrap();
    s.commit_opening(&plan, None).unwrap();
    draw(&mut s, Mode::WallLine, (0, 0), (-2, -1));
    let changed = Cell {
        kind: CellKind::Floor,
        look: 3,
        ..Cell::default()
    };
    s.scene.set_cell(P(11, 7), changed).unwrap();
    let mut campaign = Campaign::new("Gates");
    let id = campaign.add_scene_copy(&s.scene, None);
    let mut loaded = campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap();
    let scene = loaded.scene_mut(id).unwrap();
    assert!(scene.restore_wall(P(9, 8)));
    assert_eq!(scene.cell(P(11, 7)), Some(changed));
    assert_eq!(scene.cell(P(9, 8)).unwrap().look, 3);
}

#[test]
fn deleting_a_fitted_opening_does_not_serialize_orphaned_restore_data() {
    let mut s = diagonal();
    let p = P(7, 7);
    s.apply(None, Command::SetMode(Mode::Door));
    let plan = s.opening_plan(p).unwrap();
    s.commit_opening(&plan, None).unwrap();
    table_core::edit::remove_walls(&mut s.scene, &[p]);
    assert!(!scene_to_ron(&s.scene).unwrap().contains("seats:"));
}

#[test]
fn any_available_gate_on_a_round_wall_keeps_the_closed_room_sealed() {
    use table_core::edit::room_cells;
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    draw(&mut s, Mode::WallRoom, (9, 9), (14, 9));
    s.apply(None, Command::SetMode(Mode::Gate));
    let original = s.scene.clone();
    let mut tested = 0;
    for &p in original.wall_geometry().keys() {
        if let Ok(plan) = s.opening_plan(p) {
            s.commit_opening(&plan, None).unwrap();
            let room = room_cells(&s.scene, P(9, 9), false);
            assert!(!room.contains(&P(0, 0)), "{p:?}");
            s.apply(None, Command::Undo);
            tested += 1;
        }
    }
    assert!(tested >= 8);
}

#[test]
fn a_gate_checks_both_approaches_against_the_pack_movement_rules() {
    use table_core::pack::pack_from_ron;
    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    let mut s = game();
    draw(&mut s, Mode::WallLine, (1, 5), (10, 5));
    let water = pack
        .catalog(CellKind::Floor)
        .into_iter()
        .find(|(_, _, m)| m.flow)
        .unwrap();
    let cell = Cell {
        kind: CellKind::Floor,
        theme: water.0,
        look: water.1,
    };
    s.scene.set_cell(P(6, 4), cell).unwrap();
    s.apply(None, Command::SetMode(Mode::Gate));
    let p = P(5, 5);
    let plan = s.opening_plan_with_pack(p, Some(&pack)).unwrap();
    assert_eq!(plan.leaves, [p, P(4, 5)]);
    s.scene.set_cell(P(4, 6), cell).unwrap();
    assert!(s.opening_plan_with_pack(p, Some(&pack)).is_err());
}

#[test]
fn editor_detail_window_keeps_the_vertical_walls_material_and_grain() {
    let mut s = game();
    s.wall_look = 3;
    draw(&mut s, Mode::WallLine, (6, 2), (6, 12));
    let p = P(6, 7);
    let original = s.scene.cell(p).unwrap();
    assert_eq!(original.look, 3);
    s.apply(None, Command::SetMode(Mode::Window));
    let plan = s.opening_plan(p).unwrap();
    s.commit_opening(&plan, None).unwrap();
    assert_eq!(s.scene.cell(p).unwrap().kind, CellKind::Window);
    assert_eq!(s.scene.terrain_cell(p), Some(original));
    assert_eq!(s.scene.table_view().terrain_cell(p), Some(original));
    assert!(table_core::walls::wall_sample(&s.scene, p, original.kind).1);
    assert!(s.scene.restore_wall(p));
    assert_eq!(s.scene.cell(p), Some(original));
}

#[test]
fn window_texture_edit_updates_both_views_and_the_restored_wall() {
    let mut s = game();
    s.wall_look = 3;
    draw(&mut s, Mode::WallLine, (2, 6), (14, 6));
    let p = P(7, 6);
    let original = s.scene.cell(p).unwrap();
    s.apply(None, Command::SetMode(Mode::Window));
    let plan = s.opening_plan(p).unwrap();
    s.commit_opening(&plan, None).unwrap();
    s.begin_edit();
    s.apply(None, Command::SetLookAt(p, 1));
    assert!(s.finish_edit());
    let changed = Cell {
        look: 1,
        ..original
    };
    assert_eq!(s.scene.terrain_cell(p), Some(changed));
    assert_eq!(s.scene.table_view().terrain_cell(p), Some(changed));
    use table_core::cell_menu::{Here, Thing, thing_menu};
    let here = Here {
        looks: vec!["A".into(), "B".into()],
        ..Here::default()
    };
    let entries = thing_menu(&s.scene, p, Thing::Textures, &here);
    assert!(
        entries
            .iter()
            .any(|e| e.command == Some(Command::SetLookAt(p, 1)) && e.label.starts_with('•'))
    );
    let mut saved = scene_from_ron(&scene_to_ron(&s.scene).unwrap()).unwrap();
    assert_eq!(saved.terrain_cell(p), Some(changed));
    assert!(saved.restore_wall(p));
    assert_eq!(saved.cell(p), Some(changed));
    s.apply(None, Command::Undo);
    assert_eq!(s.scene.cell(p).unwrap().kind, CellKind::Window);
    assert_eq!(s.scene.terrain_cell(p), Some(original));
    assert!(s.scene.restore_wall(p));
}

#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    campaign::Campaign,
    construction::{WallEvent::*, WallShape},
    files::*,
    grid::{CellPos, GridSize},
    menu::Command,
    scene::{RoofEdit, RoofMaterial, Scene, ThemeId},
    session::Session,
    tools::Mode,
    viewport::{ScreenSize, Viewport},
};

const P: fn(u32, u32) -> CellPos = CellPos::new;
fn game() -> Session {
    let mut s = Session::new(
        Scene::new("Cave", GridSize::new(24, 14).unwrap(), ThemeId(0)),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    );
    s.apply(None, Command::SetMode(Mode::WallRoom));
    s
}
fn draw(s: &mut Session, a: (i64, i64), b: (i64, i64)) {
    s.wall_event(Press(a), None);
    s.wall_event(Release(b), None).unwrap();
    s.cancel_wall_gesture();
}

#[test]
fn cave_and_connected_tower_keep_separate_coverings() {
    let mut s = game();
    draw(&mut s, (1, 1), (8, 11));
    s.set_wall_shape(WallShape::Cave);
    draw(&mut s, (12, 1), (22, 11));
    let cave = P(17, 6);
    let tower = P(4, 6);
    assert!(s.scene.roof_cells().contains(&cave));
    assert_ne!(s.scene.roof_material(cave), RoofMaterial::Clay);
    let before = s.scene.clone();
    s.apply(None, Command::Undo);
    assert_eq!(s.scene.roof_material(cave), RoofMaterial::Clay);
    draw(&mut s, (12, 1), (22, 11));
    assert_eq!(s.scene, before);
    s.apply(None, Command::SetMode(Mode::WallCorridor));
    draw(&mut s, (4, 6), (17, 6));
    assert!(s.scene.roof_cells().contains(&P(10, 6)));
    for &p in before.roof_cells() {
        assert_eq!(
            s.scene.roof_material(p),
            before.roof_material(p),
            "existing covering at {p:?}"
        );
    }
    s.scene
        .edit_roof(0, tower, RoofEdit::Finish(RoofMaterial::Slate));
    assert_eq!(s.scene.roof_material(tower), RoofMaterial::Slate);
    assert_eq!(s.scene.roof_material(cave), before.roof_material(cave));
    s.scene.edit_roof(0, tower, RoofEdit::RemoveRoof);
    assert!(s.scene.roof_cells().contains(&cave));
    assert!(!s.scene.roof_cells().contains(&tower));
    let mut c = Campaign::new("Caves");
    c.add_scene_copy(&s.scene, None);
    assert_eq!(campaign_from_ron(&campaign_to_ron(&c).unwrap()).unwrap(), c);
    assert_eq!(
        scene_from_ron(&scene_to_ron(&s.scene).unwrap()).unwrap(),
        s.scene
    );
}

#[test]
fn old_caves_keep_their_original_roofs_even_in_trash() {
    let old = scene_from_ron(include_str!("fixtures/scene_v17_cave.ron")).unwrap();
    let c = campaign_from_ron(include_str!("fixtures/campaign_v22_cave.ron")).unwrap();
    assert!(old.roof_cells().contains(&P(6, 6)));
    for scene in [&old, &c.scenes()[0].scene, &c.trash()[0].scene] {
        assert_eq!(scene.roof_material(P(6, 6)), RoofMaterial::Clay);
        assert_eq!(
            scene_from_ron(&scene_to_ron(scene).unwrap()).unwrap(),
            *scene
        );
    }
    assert_eq!(campaign_from_ron(&campaign_to_ron(&c).unwrap()).unwrap(), c);
    assert_eq!((SCENE_FORMAT, CAMPAIGN_FORMAT), (18, 23));
}

use table_core::construction::{RoomKind, WallControl as C};

#[test]
fn natural_circle_carries_its_finish_and_restores_the_previous_floor() {
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    s.wall_control(C::Kind(RoomKind::Natural));
    draw(&mut s, (5, 5), (8, 5));
    let original = s.scene.clone();
    s.wall_control(C::Kind(RoomKind::Building));
    assert!(s.circle_handle(P(5, 5)));
    draw(&mut s, (5, 5), (16, 6));
    assert_eq!(s.scene.roof_material(P(16, 6)), RoofMaterial::Rock);
    assert_eq!(s.scene.roof_material(P(5, 5)), RoofMaterial::Clay);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, original);
    s.scene
        .edit_roof(0, P(5, 5), RoofEdit::Finish(RoofMaterial::Grass));
    assert!(!s.circle_handle(P(5, 5)));
}

#[test]
fn natural_covers_require_floors_and_do_not_change_tactics() {
    let mut built = game();
    let mut natural = game();
    natural.wall_control(C::Kind(RoomKind::Natural));
    for s in [&mut built, &mut natural] {
        draw(s, (1, 1), (10, 10));
        s.wall_control(C::Floor);
        draw(s, (12, 1), (21, 10));
        assert!(!s.scene.roof_cells().contains(&P(16, 6)));
    }
    assert_eq!(built.scene.roof_cells(), natural.scene.roof_cells());
    for x in 0..24 {
        for y in 0..14 {
            let p = P(x, y);
            assert_eq!(built.scene.blocks_at(p), natural.scene.blocks_at(p));
        }
    }
}

#[test]
fn cave_selects_rock_and_keeps_manual_materials_separate() {
    let mut s = game();
    let pack = table_core::pack::pack_from_ron(include_str!(
        "../../../assets/packs/starter-caves/pack.ron"
    ))
    .unwrap();
    s.init_natural_materials(&pack);
    s.set_room_floor(ThemeId(2), 2);
    s.set_wall_shape(WallShape::Cave);
    assert_eq!(s.room_kind(), RoomKind::Natural);
    assert_eq!(s.room_floor_material(), (Some(ThemeId(0)), 0));
    s.set_room_floor(ThemeId(0), 1);
    s.wall_control(C::Kind(RoomKind::Building));
    assert_eq!(s.room_floor_material(), (Some(ThemeId(2)), 2));
    s.wall_control(C::Kind(RoomKind::Natural));
    assert_eq!(s.room_floor_material(), (Some(ThemeId(0)), 1));
    s.wall_control(C::Mode(Mode::WallCorridor));
    assert_eq!(s.room_kind(), RoomKind::Building);
    s.wall_control(C::Kind(RoomKind::Natural));
    draw(&mut s, (3, 4), (9, 4));
    assert_eq!(s.scene.roof_material(P(6, 4)), RoofMaterial::Rock);
    s.wall_control(C::Mode(Mode::WallRoom));
    s.set_wall_shape(WallShape::Rectangle);
    assert_eq!(s.room_kind(), RoomKind::Building);
}

#[test]
fn curved_overhangs_continue_the_terrain_in_world_coordinates() {
    use table_core::render::RoofTile;
    let mut s = game();
    s.set_wall_shape(WallShape::Cave);
    draw(&mut s, (12, 1), (22, 11));
    let roof = s.scene.roof_cells();
    let mut clipped = 0;
    for y in 0..14 {
        for x in 0..24 {
            let p = P(x, y);
            if let Some(tile) = RoofTile::at(&s.scene, roof, p, |_| true) {
                assert!(roof.contains(&tile.source));
                assert_eq!(s.scene.roof_material(tile.source), RoofMaterial::Rock);
                if tile.source != p {
                    clipped += 1;
                }
                assert_eq!(tile.terrain_sample(), p);
            }
        }
    }
    assert!(clipped > 0);
}

fn natural_rectangle() -> Scene {
    let mut s = game();
    s.wall_control(C::Kind(RoomKind::Natural));
    draw(&mut s, (4, 2), (16, 11));
    s.scene
}

#[test]
fn a_natural_edge_has_a_ground_backing_only_where_terrain_is_visible() {
    use table_core::render::RoofTile;
    let scene = natural_rectangle();
    let p = P(4, 6);
    let tile = RoofTile::at(&scene, scene.roof_cells(), p, |_| true).unwrap();
    assert_eq!(tile.ground, scene.terrain_cell(P(3, 6)));
    let masked = RoofTile::at(&scene, scene.roof_cells(), p, |q| q.x >= 4).unwrap();
    assert_eq!(masked.ground, None);
    let inside = RoofTile::at(&scene, scene.roof_cells(), P(9, 6), |_| true).unwrap();
    assert_eq!(inside.ground, None);
}

#[test]
fn rim_and_shadow_follow_visible_exterior_without_leaking_across_fog_or_cuts() {
    use table_core::render::RoofTile;
    let mut scene = natural_rectangle();
    let p = P(4, 6);
    let outside = P(3, 6);
    let paint = |q, visible: fn(CellPos) -> bool| {
        let (_, patch) = RoofTile::paint_at(&scene, scene.roof_cells(), q, visible)?;
        let mut pixels = vec![156; 32 * 32 * 4];
        patch?.paint(&mut pixels, 32);
        Some(pixels)
    };
    let rim = paint(p, |_| true).unwrap();
    assert_eq!(paint(p, |_| true).unwrap(), rim);
    assert!(
        rim.as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[3] > 0 && px[3] < 245)
    );
    assert!(rim.as_chunks::<4>().0.iter().any(|px| px[3] == 255));
    let shadow = paint(outside, |_| true).unwrap();
    assert!(
        shadow
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[3] > 0 && px[3] < 255)
    );
    assert!(shadow.as_chunks::<4>().0.iter().any(|px| px[3] == 0));
    assert!(paint(outside, |q| q.x < 4).is_none());
    assert!(
        paint(p, |q| q.x >= 4)
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| px[3] == 255)
    );
    assert!(
        paint(P(9, 6), |_| true)
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| px[3] == 255)
    );
    assert!(!scene.roof_cells().contains(&outside));
    scene.edit_roof(0, p, RoofEdit::RemoveCell);
    assert!(RoofTile::paint_at(&scene, scene.roof_cells(), p, |_| true).is_none());
    scene.edit_roof(0, P(9, 6), RoofEdit::Finish(RoofMaterial::Slate));
    assert!(
        RoofTile::paint_at(&scene, scene.roof_cells(), P(6, 6), |_| true)
            .unwrap()
            .1
            .is_none()
    );
}

#[test]
fn different_natural_surfaces_mix_only_along_the_visible_join() {
    use table_core::render::RoofTile;
    let mut s = game();
    s.wall_control(C::Kind(RoomKind::Natural));
    draw(&mut s, (2, 2), (11, 11));
    s.scene
        .edit_roof(0, P(6, 6), RoofEdit::Finish(RoofMaterial::Grass));
    draw(&mut s, (12, 2), (21, 11));
    let render = |scene: &Scene, visible: fn(CellPos) -> bool| {
        let (_, patch) = RoofTile::paint_at(scene, scene.roof_cells(), P(12, 6), visible).unwrap();
        let mut pixels = vec![150; 32 * 32 * 4];
        patch.unwrap().paint(&mut pixels, 32);
        pixels
    };
    let joined = render(&s.scene, |_| true);
    let hidden = render(&s.scene, |p| p.x >= 12);
    s.scene
        .edit_roof(0, P(6, 6), RoofEdit::Finish(RoofMaterial::Rock));
    let uniform = render(&s.scene, |_| true);
    assert_eq!(hidden, render(&s.scene, |p| p.x >= 12));
    assert_ne!(joined, uniform);
    for row in 0..32 {
        let mid = (row * 32 + 16) * 4;
        assert_eq!(&joined[mid..mid + 4], &uniform[mid..mid + 4]);
    }
}

fn light_samples(material: RoofMaterial, positions: &[CellPos]) -> Vec<u8> {
    use table_core::render::RoofTile;
    let mut scene = natural_rectangle();
    scene.edit_roof(0, P(9, 6), RoofEdit::Finish(material));
    let mut samples = Vec::new();
    for &pos in positions {
        let (_, patch) = RoofTile::paint_at(&scene, scene.roof_cells(), pos, |_| true).unwrap();
        let mut pixels = vec![128; 32 * 32 * 4];
        patch.unwrap().paint(&mut pixels, 32);
        samples.extend(pixels.as_chunks::<4>().0.iter().map(|px| px[1]));
    }
    samples
}

#[test]
fn rock_and_sand_have_lit_and_shaded_slopes_beyond_the_outer_rim() {
    let sum = |m, points: &[CellPos]| {
        light_samples(m, points)
            .into_iter()
            .map(u32::from)
            .sum::<u32>()
    };
    for m in [RoofMaterial::Rock, RoofMaterial::Earth] {
        let lit = sum(m, &[P(5, 6), P(6, 6), P(9, 3), P(9, 4)]);
        let dark = sum(m, &[P(15, 6), P(14, 6), P(9, 10), P(9, 9)]);
        assert!(lit > dark + 18 * 4096, "{m:?} {lit} {dark}");
    }
}

#[test]
fn crowns_cast_shadows_between_sunlit_foliage_even_far_inside_a_forest() {
    let mut green = light_samples(RoofMaterial::Grass, &[P(8, 6), P(9, 6), P(10, 6), P(11, 6)]);
    green.sort_unstable();
    assert!(green[3800] > green[300] + 55);
}

#[test]
fn cave_lip_breaks_up_the_visible_corridor_eave_without_opening_the_roof() {
    use table_core::render::RoofTile;
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    draw(&mut s, (4, 4), (8, 4));
    s.set_wall_shape(WallShape::Cave);
    draw(&mut s, (13, 4), (21, 12));
    s.wall_control(C::Mode(Mode::WallCorridor));
    s.wall_control(C::Width(2));
    s.wall_theme = Some(ThemeId(0));
    for point in [(5, 4), (11, 8), (17, 8)] {
        s.wall_event(Press(point), None);
        s.wall_event(Release(point), None);
    }
    s.cancel_wall_gesture();
    let pos = P(13, 8);
    let edge = P(14, 8);
    let paint = |scene: &Scene, visible: fn(CellPos) -> bool| {
        RoofTile::paint_at(scene, scene.roof_cells(), pos, visible).unwrap()
    };
    assert_eq!(s.scene.roof_material(pos), RoofMaterial::Clay);
    assert_eq!(s.scene.roof_material(edge), RoofMaterial::Rock);
    assert!(paint(&s.scene, |q| q.x < 14).1.is_none());
    for material in [RoofMaterial::Rock, RoofMaterial::Earth, RoofMaterial::Grass] {
        s.scene.edit_roof(0, edge, RoofEdit::Finish(material));
        assert_eq!(s.scene.roof_material(P(14, 7)), material);
        // The clipped cave outline meets both corners of the corridor.
        // There must be no transparent strip between the lip and the hill.
        for y in [7, 10] {
            let (corner, slope) =
                RoofTile::paint_at(&s.scene, s.scene.roof_cells(), P(14, y), |_| true).unwrap();
            let mut pixels = vec![128; 64 * 64 * 4];
            slope.unwrap().paint(&mut pixels, 64);
            for row in 16..48 {
                for col in 0..36 {
                    let start = (row * 64 + col) * 4;
                    let alpha = pixels[start + 3];
                    assert!(alpha > 245, "{corner:?} {material:?} {row} {col} {alpha}");
                }
            }
        }
        let (tile, patch) = paint(&s.scene, |_| true);
        assert_eq!(tile.source, pos);
        let clay = [197, 86, 42, 255];
        let mut pixels = clay.repeat(64 * 64);
        patch.unwrap().paint(&mut pixels, 64);
        let mut widths = Vec::new();
        for row in pixels.as_chunks::<256>().0 {
            let line = row.as_chunks::<4>().0;
            assert!(line.iter().all(|px| px[3] == 255));
            assert_eq!(line[0], clay);
            assert_ne!(line[63], clay);
            widths.push(line.iter().filter(|px| **px != clay).count());
        }
        assert!(widths.iter().max().unwrap() - widths.iter().min().unwrap() >= 4);
    }
    s.scene.edit_roof(0, pos, RoofEdit::RemoveCell);
    assert!(RoofTile::paint_at(&s.scene, s.scene.roof_cells(), pos, |_| true).is_none());
}

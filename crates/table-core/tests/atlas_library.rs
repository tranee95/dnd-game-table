use std::fs;
use table_core::{demo, files, store};

#[test]
fn forest_wheel_tracks_form_one_connected_fork_with_clear_exits() {
    use std::collections::HashSet;
    use table_core::grid::CellPos;
    use table_core::scene::{CellKind, ThemeId};
    let scene =
        files::scene_from_ron(include_str!("../../../assets/scene-atlas/forest-fork.ron")).unwrap();
    let mut road = HashSet::new();
    for y in 0..scene.grid().rows() {
        for x in 0..scene.grid().cols() {
            let p = CellPos::new(x, y);
            let cell = scene.cell(p).unwrap();
            if cell.kind == CellKind::Void && cell.theme == ThemeId(0) && cell.look == 4 {
                assert!(
                    scene.objects().iter().all(|o| !o.covers(p)),
                    "obstructed road at {x},{y}"
                );
                road.insert((i32::try_from(x).unwrap(), i32::try_from(y).unwrap()));
            }
        }
    }
    for exit in [(2, 0), (5, 0), (20, 0), (11, 31), (13, 31)] {
        assert!(road.contains(&exit), "missing track at {exit:?}");
    }
    let mut queue = vec![(11, 31)];
    while let Some((x, y)) = queue.pop() {
        if road.remove(&(x, y)) {
            queue.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
    }
    assert!(road.is_empty(), "disconnected track cells: {}", road.len());
}

#[test]
fn installing_an_atlas_preserves_edits_and_adds_future_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let templates = tmp.path().join("templates");
    let library = tmp.path().join("library");
    fs::create_dir(&templates).unwrap();
    let scene = demo::demo_tavern();
    let source = files::scene_to_ron(&scene).unwrap();
    fs::write(
        templates.join("catalog.ron"),
        r#"[("guild-hall", "guild-hall.ron")]"#,
    )
    .unwrap();
    fs::write(templates.join("guild-hall.ron"), &source).unwrap();
    assert!(demo::starter::install_atlas(&library, &templates).unwrap());
    let (entries, errors) = store::load_registry(&library);
    assert!(errors.is_empty());
    assert_eq!(entries.len(), 1);
    let saved = store::scene_path(&library, &entries[0].0.file);
    fs::write(&saved, "personal edit").unwrap();
    fs::rename(
        templates.join("guild-hall.ron"),
        templates.join("renamed.ron"),
    )
    .unwrap();
    fs::write(
        templates.join("catalog.ron"),
        r#"[("guild-hall", "renamed.ron")]"#,
    )
    .unwrap();
    assert!(!demo::starter::install_atlas(&library, &templates).unwrap());
    fs::write(
        templates.join("catalog.ron"),
        r#"[("guild-hall", "renamed.ron"), ("second-floor", "second-floor.ron")]"#,
    )
    .unwrap();
    assert!(demo::starter::install_atlas(&library, &templates).is_err());
    fs::write(templates.join("second-floor.ron"), source).unwrap();
    assert!(demo::starter::install_atlas(&library, &templates).unwrap());
    assert!(!demo::starter::install_atlas(&library, &templates).unwrap());
    assert_eq!(fs::read_to_string(saved).unwrap(), "personal edit");
}

#[test]
fn atlas_lighting_keeps_daylight_outside_and_landmarks_visible_at_night() {
    use table_core::grid::CellPos;
    use table_core::light::{LightLevel, compute_scene_lightmap};
    for (file, ambient) in [
        ("guild-hall", LightLevel::Bright),
        ("forest-fork", LightLevel::Dark),
        ("haunted-ground", LightLevel::Dark),
    ] {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/scene-atlas")
            .join(format!("{file}.ron"));
        let scene = files::scene_from_ron(&fs::read_to_string(file).unwrap()).unwrap();
        assert_eq!(scene.ambient, ambient);
        let light = compute_scene_lightmap(&scene, scene.ambient, &scene.light_sources());
        assert!(light.levels().contains(&LightLevel::Dark));
        assert!(light.levels().contains(&LightLevel::Dim));
        assert!(light.levels().contains(&LightLevel::Bright));
        assert_eq!(light.get(CellPos::new(0, 0)), ambient);
    }
}

#[test]
fn woodland_track_carries_spell_areas_and_allows_a_caster() {
    use table_core::grid::CellPos;
    use table_core::spells::{Area, Point, Reach, Shape, covered, floors};

    let scene =
        files::scene_from_ron(include_str!("../../../assets/scene-atlas/forest-fork.ron")).unwrap();
    let road = CellPos::new(11, 31);
    for reach in Reach::ALL {
        let area = Area {
            shape: Shape::Sphere { radius_ft: 20 },
            origin: Point::center(road),
            angle: 0.0,
            reach,
        };
        let cells = covered(&scene, &area);
        assert!(cells.contains(&road), "{reach:?}");
        assert!(cells.contains(&CellPos::new(13, 31)), "{reach:?}");
        assert!(floors::can_cast_from(&scene, road));
        let slices =
            floors::preview(std::slice::from_ref(&scene), scene.landing(road), 0, area).unwrap();
        assert_eq!(cells.len(), slices[0].len());
        assert!(cells.iter().all(|p| slices[0].contains(p)));
    }
}

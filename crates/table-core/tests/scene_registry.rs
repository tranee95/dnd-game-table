use table_core::screens::{TileAction, tile_actions};
use table_core::{
    grid::GridSize,
    registry::{SceneEntry, organizer::Organizer},
    scene::{Scene, ThemeId},
};

#[test]
#[allow(clippy::unwrap_used)]
fn scene_card_uses_local_calendar_date() {
    use time::{OffsetDateTime, UtcOffset};

    // Sample both sides of UTC midnight in winter and summer.
    for midnight in [1_767_225_600, 1_782_864_000] {
        for seconds in [midnight - 1, midnight] {
            let instant = OffsetDateTime::from_unix_timestamp(seconds).unwrap();
            let local = instant.to_offset(UtcOffset::local_offset_at(instant).unwrap());
            let state: Organizer =
                ron::from_str(&format!("(created:{{\"scene\":{}}})", seconds * 1000)).unwrap();
            let expected = format!(
                "{:02}.{:02}.{}",
                local.day(),
                u8::from(local.month()),
                local.year()
            );
            assert_eq!(state.date("scene"), Some(expected));
        }
    }
}

#[test]
fn card_folder_menu_reaches_every_destination_in_a_short_window() {
    use table_core::screens::{FolderChoice, folder_choices};
    let mut reached = Vec::new();
    for page in 0..4 {
        let rows = folder_choices(40, page, 448.0);
        assert!(rows.len() <= 14);
        assert_eq!(rows.first(), Some(&FolderChoice::Unfiled));
        if page > 0 {
            assert!(rows.contains(&FolderChoice::Previous(page - 1)));
        }
        assert_eq!(rows.contains(&FolderChoice::Next(page + 1)), page < 3);
        reached.extend(rows.iter().filter_map(|row| match row {
            FolderChoice::Folder(i) => Some(*i),
            _ => None,
        }));
    }
    assert_eq!(reached, (0..40).collect::<Vec<_>>());
    assert_eq!(folder_choices(0, 0, 448.0), [FolderChoice::Unfiled]);
}

#[test]
#[allow(clippy::unwrap_used)]
fn folder_rename_rejects_conflicts_and_preserves_other_folders() {
    let dir = tempfile::tempdir().unwrap();
    let before = Organizer::edit(dir.path(), |s| {
        s.add_folder("Берег")?;
        s.add_folder("Город")?;
        s.move_to("пирс", Some("Берег"))?;
        s.move_to("порт", Some("Берег"))?;
        s.move_to("рынок", Some("Город"))?;
        s.last = Some("порт".into());
        Ok(())
    })
    .unwrap();
    for invalid in ["  ", " город "] {
        assert!(Organizer::edit(dir.path(), |s| s.rename_folder("Берег", invalid)).is_err());
        assert_eq!(Organizer::edit(dir.path(), |_| Ok(())).unwrap(), before);
    }
    let renamed = Organizer::edit(dir.path(), |s| s.rename_folder("Берег", " БЕРЕГ ")).unwrap();
    assert_eq!(renamed.folders, ["БЕРЕГ", "Город"]);
    let scene = Scene::new("Сцена", GridSize::new(1, 1).unwrap(), ThemeId(0));
    let entries = ["пирс", "порт", "рынок"].map(|file| SceneEntry::of(file, &scene));
    let visible = |s: &Organizer, folder: &str| {
        let mut rows = entries.iter().collect();
        s.arrange(&mut rows, Some(folder));
        rows.into_iter()
            .map(|r| r.file.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(visible(&renamed, "БЕРЕГ"), ["порт", "пирс"]);
    let deleted = Organizer::edit(dir.path(), |s| s.delete_folder("БЕРЕГ")).unwrap();
    assert_eq!(visible(&deleted, ""), ["порт", "пирс"]);
    assert_eq!(visible(&deleted, "Город"), ["рынок"]);
    assert_eq!(deleted.last, before.last);
}

#[test]
fn registry_offers_a_folder_move_between_tags_and_delete() {
    let actions = tile_actions(false);
    assert_eq!(actions.len(), 5, "browse menu: {actions:?}");
    assert_eq!(actions[3], TileAction::Move);
    assert_eq!(actions[2], TileAction::Tags);
    assert_eq!(actions[4], TileAction::Delete);
    assert_eq!(tile_actions(true), [TileAction::Restore]);
}

#[test]
#[allow(clippy::unwrap_used)]
fn narrow_registry_keeps_search_sort_and_the_new_folder_accessible() {
    use table_core::{
        registry::organizer::{self, Control},
        screens::{MARGIN, RegistryMode, header_buttons, search_rect},
    };
    let (w, h) = (420.0, 448.0);
    let offset = header_buttons(w, RegistryMode::Browse, 0)
        .iter()
        .map(|(_, _, r)| r.y - MARGIN)
        .fold(0.0, f32::max);
    let mut row = search_rect(w);
    row.y += offset + organizer::BANNER;
    let field = organizer::search_field(w, row);
    let controls = organizer::controls(w, h, row, 40, 39, true);
    let get = |c| {
        controls
            .iter()
            .find(|(control, _)| *control == c)
            .unwrap()
            .1
    };
    let sort = get(Control::Sort);
    let target = get(Control::Folder(39));
    assert!(sort.y >= field.y + field.h && sort.x >= target.x + target.w);
    assert!(field.w > 150.0 && target.y + target.h <= get(Control::Trash).y);
}

#[test]
#[allow(clippy::unwrap_used)]
fn folder_moves_order_and_resume_survive_reopening_the_registry() {
    let dir = tempfile::tempdir().unwrap();
    let scene = Scene::new("Юг", GridSize::new(4, 4).unwrap(), ThemeId(0));
    let older = SceneEntry::of("south", &scene);
    let mut newer = older.clone();
    newer.file = "north".into();
    newer.name = "Аванпост".into();
    let metadata = dir.path().join(".registry");
    std::fs::create_dir(&metadata).unwrap();
    std::fs::write(
        metadata.join("organization.ron"),
        r#"(created:{"south":1000,"north":2000})"#,
    )
    .unwrap();
    let state = Organizer::edit(dir.path(), |s| {
        s.add_folder("Берег")?;
        s.move_to("south", Some("Берег"))?;
        s.last = Some("south".into());
        Ok(())
    })
    .unwrap();
    let entries = vec![&older, &newer];
    let mut view = entries.clone();
    state.arrange(&mut view, None);
    assert_eq!(view, [&newer, &older]);
    state.arrange(&mut view, Some("Берег"));
    assert_eq!(view, [&older]);
    Organizer::edit(dir.path(), |s| {
        s.by_name = true;
        s.ascending = false;
        Ok(())
    })
    .unwrap();
    assert!(Organizer::edit(dir.path(), |s| s.add_folder(" берег ")).is_err());
    let saved = Organizer::edit(dir.path(), |_| Ok(())).unwrap();
    assert_eq!(saved.last.as_deref(), Some("south"));
    let mut view = entries.clone();
    saved.arrange(&mut view, None);
    assert_eq!(view, [&older, &newer]);
    let saved = Organizer::edit(dir.path(), |s| s.move_to("south", None)).unwrap();
    let mut view = entries;
    saved.arrange(&mut view, Some(""));
    assert_eq!(view, [&older, &newer]);
}

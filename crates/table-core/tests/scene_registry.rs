use table_core::screens::{TileAction, tile_actions};
use table_core::{
    grid::GridSize,
    registry::{SceneEntry, organizer::Organizer},
    scene::{Scene, ThemeId},
};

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

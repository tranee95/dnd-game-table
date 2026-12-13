use table_core::screens::{TileAction, tile_actions};

#[test]
fn registry_offers_a_folder_move_between_tags_and_delete() {
    let actions = tile_actions(false);
    assert_eq!(actions.len(), 5, "browse menu: {actions:?}");
    assert_eq!(actions[2], TileAction::Tags);
    assert_eq!(actions[4], TileAction::Delete);
    assert_eq!(tile_actions(true), [TileAction::Restore]);
}

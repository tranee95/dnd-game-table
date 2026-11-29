//! D&D game table: the GM window on the laptop and the table window on the TV.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod table;
mod textures;

use bevy::prelude::*;
use bevy::window::ExitCondition;

fn main() -> AppExit {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Игровой стол: окно мастера".into(),
                resolution: (1280, 720).into(),
                ..default()
            }),
            exit_condition: ExitCondition::OnPrimaryClosed,
            // `handle_close` saves the open scene before the program leaves.
            close_when_requested: false,
            ..default()
        }))
        .add_plugins(table::TablePlugin)
        .run()
}

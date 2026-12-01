//! D&D game table: the GM window on the laptop and the table window on the TV.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod diagnostics;
mod table;
mod textures;
mod updater;
#[cfg(all(windows, target_env = "msvc"))]
mod window_icon;

use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::window::ExitCondition;

fn main() -> AppExit {
    if updater::before_start() {
        return AppExit::Success;
    }
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(LogPlugin {
                custom_layer: diagnostics::file_layer,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Игровой стол: окно мастера".into(),
                    resolution: (1280, 720).into(),
                    ..default()
                }),
                exit_condition: ExitCondition::OnPrimaryClosed,
                // `handle_close` saves the open scene before the program leaves.
                close_when_requested: false,
                ..default()
            }),
    )
    .insert_resource(bevy::render::error_handler::RenderErrorHandler(
        diagnostics::render_error,
    ))
    .add_plugins(table::TablePlugin)
    .add_systems(Startup, diagnostics::started);
    #[cfg(all(windows, target_env = "msvc"))]
    app.add_systems(Update, window_icon::apply);
    app.run()
}

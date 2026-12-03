//! D&D game table: the GM window on the laptop and the table window on the TV.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod diagnostics;
mod table;
mod textures;
mod updater;
#[cfg(all(windows, target_env = "msvc"))]
mod window_icon;

pub(crate) use table_core::{tr, tr_format};

use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::{
    RenderPlugin,
    settings::{Backends, WgpuSettings},
};
use bevy::window::{ExitCondition, WindowResizeConstraints};

fn render_plugin() -> RenderPlugin {
    let mut settings = WgpuSettings::default();
    if cfg!(target_os = "windows") {
        settings.backends = Some(Backends::VULKAN);
    }
    RenderPlugin {
        render_creation: settings.into(),
        ..default()
    }
}

fn main() -> AppExit {
    let settings = table::Settings::default();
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
            .set(render_plugin())
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: crate::tr!("Игровой стол: окно мастера", "D&D Table: GM window").into(),
                    resize_constraints: WindowResizeConstraints {
                        min_width: 420.0,
                        min_height: 448.0,
                        ..default()
                    },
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
    .insert_resource(settings)
    .add_plugins(table::TablePlugin)
    .add_systems(Startup, diagnostics::started);
    #[cfg(all(windows, target_env = "msvc"))]
    app.add_systems(Update, window_icon::apply);
    app.run()
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use bevy::render::settings::{Backends, RenderCreation};

    #[test]
    fn the_windows_renderer_only_uses_vulkan() {
        let RenderCreation::Automatic(settings) = super::render_plugin().render_creation else {
            panic!("The Windows renderer must use automatic Vulkan initialization");
        };
        assert_eq!(settings.backends, Some(Backends::VULKAN));
    }
}

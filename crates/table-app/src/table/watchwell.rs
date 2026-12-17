//! Capture the exported `geometry_demo` scene in both real windows.
//! Only the session copy is modified. The user's library is not involved.
use super::{GmView, Screen, Table, TableSet, library, open_scene, startup, wall_capture};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use table_core::{files::scene_from_ron, grid::CellPos, light::LightLevel};

pub(super) fn install(app: &mut App) {
    app.init_resource::<wall_capture::Capture>()
        .insert_resource(bevy::winit::WinitSettings::continuous())
        .configure_sets(Update, TableSet::Screens.run_if(|| false))
        .add_systems(
            Update,
            (capture, library::show_screen)
                .chain()
                .after(TableSet::Input)
                .before(TableSet::Redraw)
                .run_if(resource_exists::<startup::Ready>.and_then(resource_exists::<Table>)),
        );
}

fn capture(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut table: ResMut<Table>,
    mut screen: ResMut<Screen>,
    mut view: ResMut<GmView>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    const SECRET: CellPos = CellPos::new(1, 6);
    const DIR: &str = "target/qa/geometry-71";
    *frame += 1;
    // Warm up the two windows and material pipelines before the control image.
    let step = frame.saturating_sub(100);
    if *frame == 1 || matches!(step, 41 | 81 | 121) {
        let loaded = std::fs::read_to_string(format!("{DIR}/watchwell.ron"))
            .map_err(|e| e.to_string())
            .and_then(|text| scene_from_ron(&text).map_err(|e| format!("{e:?}")));
        let scene = match loaded {
            Ok(scene) => scene,
            Err(err) => {
                error!("Watchwell: {err}");
                exit.write(AppExit::error());
                return;
            }
        };
        open_scene(&mut table, scene);
        view.grid = false;
        view.table_frame = false;
        *screen = Screen::Edit;
        let gm = &mut table.session;
        gm.show_lower_floor = false;
        if gm.curtain.is_closed() {
            gm.curtain.toggle();
        }
    }
    let gm = &mut table.session;
    let label = match step {
        15 => "ground",
        21 | 61 => {
            assert!(gm.scene.restore_wall(SECRET));
            return;
        }
        35 => "wall",
        41 => {
            let grid = gm.scene.grid();
            for y in 0..grid.rows() {
                for x in 0..grid.cols() {
                    if x >= 22 || (x < 5 && y < 6) {
                        gm.scene
                            .fog_mut()
                            .set_revealed(grid, CellPos::new(x, y), false);
                    }
                }
            }
            return;
        }
        55 => "fog",
        75 => "fog-wall",
        81 => {
            gm.scene.ambient = LightLevel::Dark;
            assert!(gm.scene.toggle_door(CellPos::new(16, 16)).unwrap_or(false));
            assert!(gm.scene.toggle_door(CellPos::new(6, 11)).unwrap_or(false));
            return;
        }
        95 => "night",
        101 => {
            gm.curtain.close();
            return;
        }
        115 => "curtain",
        121 => {
            gm.select_floor(1);
            return;
        }
        135 => "split",
        141 => {
            gm.show_selected_floor();
            return;
        }
        155 => "gallery",
        161 => {
            gm.select_floor(2);
            gm.show_selected_floor();
            return;
        }
        175 => "cellar",
        190.. if pending.is_empty() => {
            exit.write(AppExit::Success);
            return;
        }
        _ => return,
    };
    info!(
        "Watchwell {label}: GM {} table {}",
        gm.scene.active_floor(),
        gm.table_floor()
    );
    for (camera, name) in [
        (Screenshot::primary_window(), "gm"),
        (Screenshot::window(table.window), "table"),
    ] {
        commands
            .spawn(camera)
            .observe(save_to_disk(format!("{DIR}/{label}-{name}.png")));
    }
}

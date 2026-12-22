//! The table window: borderless fullscreen on the TV, the map and grid drawn on whole pixels.
//! All the numbers come from `table-core`; this module only shows them.

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::text::FontSource;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode, WindowRef, WindowResolution};
use table_core::calibration::Calibration;
use table_core::demo::demo_tavern;
use table_core::display::TableMonitor;
use table_core::grid::CellPos;
use table_core::keys::{Key, command_for_key};
use table_core::layers::Layers;
use table_core::layout::{EditorLayout, cell_name};
use table_core::light::LightLevel;
use table_core::outline::{OUTLINE_ALPHA, OUTLINE_RGB};
use table_core::pack::tile_offset;
use table_core::particles::{effect_clock, flow_offset};
use table_core::render::{Palette, View, cell_colors};
use table_core::scene::{CellKind, MapObject, Rotation, Scene, ThemeId};
use table_core::session::Session;
use table_core::viewport::{GmMapView, GmZoom, ScreenSize, Viewport};
use table_core::walls::{WALL_LINE, wall_outline_visible};

use table_core::menu::{Command, Placing};
use table_core::tools::ModeAction;

use crate::textures::{Pack, Tile, load_pack};

mod aids;
mod audio;
mod building;
mod campaign_panel;
mod draw;
mod editor;
mod generator;
#[cfg(debug_assertions)]
mod geometry_pilot;
mod gm_bar;
mod gm_menu;
mod handouts;
mod image_board;
mod input;
mod library;
mod library_actions;
mod library_draw;
mod living;
mod logo;
mod map_view;
mod panel;
mod pointer;
mod roof;
mod rulers;
mod settings;
mod spells;
mod startup;
mod status;
mod terrain;
#[cfg(test)]
mod tests;
#[cfg(debug_assertions)]
mod wall_capture;
#[cfg(debug_assertions)]
mod watchwell;
mod window;

use self::draw::{
    Flowing, cell_image, flow_water, map_corner, pixels, redraw_gm_props, redraw_grid, redraw_map,
    redraw_tiles, smooth_cell_image,
};
use self::editor::grow_map;
use self::input::{apply, handle_keys, paint_fog, place_on_click, remove_props};
use self::status::{GmStatus, update_gm_status};
use self::window::{follow_gm_size, follow_table_size, open_table_window, setup_gm_window};
pub(crate) use library::Screen;
pub(crate) use settings::Settings;

/// Everything drawn for the table lives on this layer, so the GM camera does not see it twice.
const TABLE_LAYER: usize = 1;
const TABLE_BACKGROUND: Color = Color::srgb(0.03, 0.03, 0.04);
const GRID_COLOR: Color = Color::srgba(0.85, 0.8, 0.7, 0.25);
const UI_FONTS: &str = "Segoe UI, Segoe UI Symbol, Arial, DejaVu Sans, sans-serif";
const GM_STATUS_FONT: f32 = 14.0;
const DOOR_COLOR: Color = Color::srgb(0.33, 0.2, 0.1);
/// A GM note's mark on the GM map, and its dark edge.
const NOTE_COLOR: Color = Color::srgb(1.0, 0.82, 0.25);
const NOTE_EDGE: Color = Color::srgb(0.12, 0.08, 0.02);
// Draw order on the table, back to front.
const Z_MAP: f32 = -1.0;
const Z_TILES: f32 = -0.9;
const Z_WALL_LINE: f32 = -0.85;
const Z_DOORS: f32 = -0.8;
/// All prop outlines lie under all props, so touching props share one contour.
const Z_OUTLINES: f32 = -0.75;
const Z_PROPS: f32 = -0.7;
const Z_SHADE: f32 = -0.5;
const Z_FOG: f32 = -0.4;

/// Enable packaged-game updates only in the executable. Headless table tests use an offline menu.
pub(crate) fn background_updates(app: &mut App) {
    app.add_systems(
        Update,
        (|mut updater: ResMut<crate::updater::Updater>| updater.start())
            .after(TableSet::Screens)
            .run_if(resource_exists::<startup::Ready>.and_then(run_once)),
    )
    // Last precedes frame presentation. Give the first menu frame a chance to render.
    .add_systems(
        Last,
        crate::updater::poll.run_if(
            resource_exists::<startup::Ready>.and_then(not(resource_added::<startup::Ready>)),
        ),
    );
}

pub struct TablePlugin;

impl Plugin for TablePlugin {
    #[expect(clippy::too_many_lines, reason = "Lists systems in execution order.")]
    fn build(&self, app: &mut App) {
        #[cfg(debug_assertions)]
        if std::env::args_os().any(|arg| arg == "--geometry-pilot") {
            geometry_pilot::install(app);
        } else if std::env::args_os().any(|arg| arg == "--wall-editor-capture") {
            wall_capture::install(app);
        } else if std::env::args_os().any(|arg| arg == "--watchwell-capture") {
            watchwell::install(app);
        }
        // Reuse a system font's identity while live labels still hold its data.
        // Bevy keys glyph atlas textures by that identity.
        app.world_mut()
            .get_resource_or_init::<bevy::text::FontCx>()
            .source_cache
            .make_shared();
        app.add_systems(
            PostUpdate,
            campaign_panel::clip_labels
                .after(bevy::sprite::update_text2d_layout)
                .before(bevy::sprite::calculate_bounds_text2d),
        );
        app.add_systems(Last, window::pace_windows);
        app.insert_resource(ClearColor(TABLE_BACKGROUND))
            .insert_non_send(audio::Preview::default())
            .insert_non_send(audio::Playback::default())
            .init_resource::<gm_menu::GmMenu>()
            .init_resource::<gm_bar::GmBar>()
            .init_resource::<panel::GmPanel>()
            .init_resource::<GmView>()
            .init_resource::<input::ObjectClicks>()
            .init_resource::<map_view::GmMapState>()
            .init_resource::<rulers::GmRulers>()
            .init_resource::<pointer::GmPointer>()
            .init_resource::<living::LightCache>()
            .init_resource::<draw::MapRedraw>()
            .init_resource::<terrain::TerrainTransitions>()
            .init_resource::<spells::SpellAim>()
            .init_resource::<image_board::Presentation>()
            .init_resource::<image_board::SharedPictures>()
            .init_resource::<crate::updater::Updater>()
            .init_resource::<settings::Settings>()
            .init_resource::<settings::Displays>()
            .init_resource::<Screen>()
            .add_systems(
                Startup,
                (
                    setup_gm_window,
                    startup::show_loading,
                    load_pack,
                    living::make_art.after(load_pack),
                    gm_bar::make_icons,
                    library::setup_library.after(load_pack),
                    logo::load_logo.after(library::setup_library),
                ),
            )
            .configure_sets(
                Update,
                (TableSet::Screens, TableSet::Input, TableSet::Redraw)
                    .chain()
                    .run_if(resource_exists::<startup::Ready>),
            )
            .configure_sets(
                Update,
                (TableSet::Input, TableSet::Redraw).run_if(resource_exists::<Table>),
            )
            .add_systems(
                Update,
                (
                    settings::settings_input.run_if(resource_equals(Screen::Start)),
                    library::start_input.run_if(resource_equals(Screen::Start)),
                    campaign_panel::input,
                    library::screen_input.run_if(not(resource_equals(Screen::Start))),
                    library::autosave
                        .run_if(resource_equals(Screen::Edit))
                        .run_if(resource_exists::<Table>),
                    audio::update_playback,
                    library::show_screen,
                    library_draw::draw_screens,
                )
                    .chain()
                    .in_set(TableSet::Screens),
            )
            .add_systems(
                Update,
                (
                    follow_table_size,
                    follow_gm_size,
                    (
                        (begin_edit, handle_keys)
                            .chain()
                            .run_if(in_edit)
                            .run_if(campaign_controls_free),
                        (gm_menu::handle_menu, gm_bar::handle_bar)
                            .chain()
                            .run_if(in_edit)
                            .run_if(editor_tools_free),
                        panel::handle_panel.run_if(
                            in_edit
                                .and_then(editor_tools_free)
                                .or_else(palette_with_dock),
                        ),
                        (map_view::drag_table_frame, input::pick_on_double_click)
                            .chain()
                            .run_if(in_edit)
                            .run_if(campaign_controls_free),
                    )
                        .chain(),
                    map_view::apply_view_wants,
                    (
                        map_view::zoom_and_drag,
                        grow_map,
                        place_on_click,
                        spells::aim_spell,
                        paint_fog,
                        editor::draw_scene,
                        remove_props,
                    )
                        .chain()
                        .run_if(in_edit)
                        .run_if(campaign_controls_free),
                    (spells::expire_spells.run_if(in_edit), finish_edit).chain(),
                    image_board::handle_input,
                )
                    .chain()
                    .in_set(TableSet::Input),
            )
            .add_systems(
                Update,
                (
                    draw::track_map_redraw,
                    redraw_map,
                    map_view::redraw_gm_map,
                    (
                        redraw_tiles,
                        draw::floors::redraw_annotations,
                        terrain::redraw_table,
                    ),
                    (redraw_gm_props, spells::draw_spells),
                    redraw_grid,
                    update_gm_status,
                    gm_bar::redraw_bar,
                    panel::redraw_panel,
                    rulers::redraw_rulers,
                    gm_menu::redraw_menu,
                    pointer::show_pointer.run_if(in_edit),
                    building::draw.run_if(in_edit),
                    map_view::show_ghost.run_if(in_edit),
                    map_view::show_refusals,
                    living::animate_effects,
                    (aids::draw_route, aids::draw_pointer),
                    (
                        flow_water,
                        draw::portal_motion::animate,
                        spells::glow_spells,
                    ),
                    (
                        library::show_curtain,
                        image_board::draw,
                        handouts::menu_picture,
                    ),
                    campaign_panel::draw,
                )
                    .chain()
                    .in_set(TableSet::Redraw),
            )
            .add_systems(
                Update,
                (
                    (
                        settings::refresh_displays,
                        open_table_window.run_if(not(resource_exists::<Table>)),
                        startup::finish.run_if(not(resource_exists::<startup::Ready>)),
                        library::handle_close,
                    )
                        .chain()
                        .before(TableSet::Screens),
                    window::apply_display_settings
                        .after(TableSet::Screens)
                        .before(TableSet::Input)
                        .run_if(resource_exists::<Table>),
                    logo::place_curtain_logo
                        .after(follow_table_size)
                        .run_if(resource_exists::<Table>),
                ),
            );
    }
}

/// The order of the table's systems in one frame: the menu screens first, then what reads
/// input and changes the session, then everything that draws from the result. A new system
/// goes into the set that matches its role.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
enum TableSet {
    /// The screens before the map: start, registry, campaigns, autosave, window close.
    Screens,
    /// Keys, mouse and menus, the view, and drawing strokes; changes the session.
    Input,
    /// Pictures, sprites and overlays rebuilt from the session, then animations.
    Redraw,
}

#[derive(Resource, Debug)]
struct Table {
    window: Entity,
    camera: Entity,
    /// The scene and everything the editor remembers: tools, modes, view, spells (see
    /// `table_core::session`).
    session: Session,
    /// Sprite showing the map, one texel per cell.
    map: Entity,
    map_image: Handle<Image>,
    /// Map preview in the GM window, with fog dimmed instead of solid.
    gm_map: Entity,
    gm_image: Handle<Image>,
    /// With a texture pack: smooth light over the tiles, then crisp fog on top.
    shade: Entity,
    shade_image: Handle<Image>,
    fog: Entity,
    fog_image: Handle<Image>,
    monitor: TableMonitor,
    monitor_name: String,
}

fn begin_edit(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut table: ResMut<Table>,
) {
    if mouse.get_just_pressed().next().is_some() || keys.get_just_pressed().next().is_some() {
        table.bypass_change_detection().session.begin_edit();
    }
}

fn finish_edit(mouse: Res<ButtonInput<MouseButton>>, mut table: ResMut<Table>) {
    if !mouse.pressed(MouseButton::Left) {
        let session = &mut table.bypass_change_detection().session;
        if session.finish_edit() {
            info!(
                mode = ?session.tools.mode(),
                grid = ?session.scene.grid(),
                objects = session.scene.objects().len(),
                lights = session.scene.lights().len(),
                "Map edit completed"
            );
        }
    }
}

/// The click that opens the scene belongs to the previous screen.
fn in_edit(
    #[cfg(debug_assertions)] pilot: Option<Res<geometry_pilot::Pilot>>,
    screen: Res<Screen>,
    table: Option<Res<Table>>,
    library: Option<Res<library::Library>>,
) -> bool {
    #[cfg(debug_assertions)]
    if pilot.is_some() {
        return false;
    }
    *screen == Screen::Edit
        && !screen.is_changed()
        && table.is_some_and(|table| !table.session.showing_image)
        && library.is_none_or(|l| {
            !l.dialog_captures_input() && !l.audio_captures_input() && !l.handouts_capture_input()
        })
}

fn campaign_controls_free(library: Res<library::Library>) -> bool {
    !library.scene_panel.captures_input()
}

fn editor_tools_free(library: Res<library::Library>) -> bool {
    !library.scene_panel.captures_input() || library.scene_panel.editor_click()
}

fn dock_open(library: &library::Library) -> bool {
    library.scene_panel.is_open()
        || library.handouts.panel.is_some()
        || library.audio_panel.is_some()
}

fn palette_with_dock(
    screen: Res<Screen>,
    table: Option<Res<Table>>,
    library: Res<library::Library>,
) -> bool {
    *screen == Screen::Edit
        && !screen.is_changed()
        && table.is_some_and(|t| !t.session.showing_image)
        && !library.dialog_captures_input()
        && library.handouts.preparing.is_none()
        && dock_open(&library)
}

/// The GM window's camera: it sees the map and its tools, or the menus before them.
#[derive(Component)]
struct GmCamera;

/// Puts a scene from the registry on the table, turned as before.
fn open_scene(table: &mut Table, scene: Scene) {
    let viewport = table.session.viewport.for_scene(scene.grid());
    table.session.open_scene(scene, viewport);
}

fn ui_font(size: f32) -> TextFont {
    TextFont {
        font: FontSource::Families(UI_FONTS.into()),
        font_size: size.into(),
        ..default()
    }
}

/// Where the rulers, the map, the palette panel and the status bar lie in the GM window.
fn editor_layout(window: &Window) -> EditorLayout {
    EditorLayout::new(
        window.width(),
        window.height(),
        gm_bar::bars_bottom(window.width()),
    )
}

/// Where the map preview goes in the GM window (logical pixels, top-left origin): inside the
/// rulers, a little away from the panel and the status bar.
fn gm_map_view(window: &Window, view: &GmView) -> GmMapView {
    let map = editor_layout(window).map;
    let pad = 4.0;
    GmMapView {
        left: map.x + pad,
        top: map.y + pad,
        width: (map.w - 2.0 * pad).max(1.0),
        height: (map.h - 2.0 * pad).max(1.0),
        zoom: view.zoom,
    }
}

/// How the GM looks at the map in the GM window: how close, and what the GM window shows
/// over it. Kept apart from the table, so moving the GM's view does not redraw the table.
#[derive(Resource, Debug)]
struct GmView {
    zoom: GmZoom,
    edit_cell: Option<CellPos>,
    layers: Layers,
    grid: bool,
    table_frame: bool,
}

impl Default for GmView {
    fn default() -> Self {
        Self {
            zoom: GmZoom::FIT,
            edit_cell: None,
            layers: Layers::default(),
            grid: true,
            table_frame: true,
        }
    }
}

/// The scene's theme: the one its first cell has.
fn scene_theme(table: &Table) -> ThemeId {
    table
        .session
        .scene
        .cell(CellPos::new(0, 0))
        .map_or(ThemeId(0), |c| c.theme)
}

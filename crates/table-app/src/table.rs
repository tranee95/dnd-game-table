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
use bevy::window::{
    Monitor, MonitorSelection, PrimaryMonitor, PrimaryWindow, WindowMode, WindowRef,
    WindowResolution,
};
use table_core::calibration::Calibration;
use table_core::demo::{DEMO_DOOR, demo_tavern};
use table_core::display::{MonitorInfo, TableMonitor, choose_table_monitor};
use table_core::effects::EffectId;
use table_core::grid::CellPos;
use table_core::layers::Layers;
use table_core::layout::{EditorLayout, cell_name};
use table_core::light::LightLevel;
use table_core::outline::{OUTLINE_ALPHA, OUTLINE_RGB};
use table_core::pack::{Prop, tile_offset};
use table_core::particles::{effect_clock, flow_offset};
use table_core::placement::{self, breaks_rules};
use table_core::render::{Palette, View, cell_colors, fog_cover, light_shade};
use table_core::scene::{Cell, CellKind, MapObject, ObjectId, Rotation, Scene, ThemeId};
use table_core::screens::Curtain;
use table_core::viewport::{GmMapView, GmZoom, ScreenSize, Viewport};
use table_core::walls::{WALL_LINE, wall_outline};

use table_core::edit::{Paint, Tool};
use table_core::effects::EffectKind;
use table_core::menu::{Command, Placing};
use table_core::tools::{Mode, ToolKind, ToolState};

use crate::textures::{Pack, Tile, load_pack};

mod editor;
mod gm_bar;
mod gm_menu;
mod library;
mod library_actions;
mod library_draw;
mod living;
mod logo;
mod map_view;
mod panel;
mod pointer;
mod rulers;
mod spells;

pub(crate) use library::Screen;

/// Everything drawn for the table lives on this layer, so the GM camera does not see it twice.
const TABLE_LAYER: usize = 1;
const TABLE_BACKGROUND: Color = Color::srgb(0.03, 0.03, 0.04);
const GRID_COLOR: Color = Color::srgba(0.85, 0.8, 0.7, 0.25);
const UI_FONTS: &str = "Segoe UI, Arial, DejaVu Sans, sans-serif";
const GM_STATUS_FONT: f32 = 14.0;
const GM_MARGIN: f32 = 16.0;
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

pub struct TablePlugin;

impl Plugin for TablePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(TABLE_BACKGROUND))
            .init_resource::<gm_menu::GmMenu>()
            .init_resource::<gm_bar::GmBar>()
            .init_resource::<panel::GmPanel>()
            .init_resource::<GmView>()
            .init_resource::<map_view::GmMapState>()
            .init_resource::<rulers::GmRulers>()
            .init_resource::<pointer::GmPointer>()
            .init_resource::<living::LightCache>()
            .init_resource::<spells::SpellAim>()
            .init_resource::<Screen>()
            .add_systems(
                Startup,
                (
                    setup_gm_window,
                    load_pack,
                    living::make_art.after(load_pack),
                    gm_bar::make_icons,
                    library::setup_library,
                    logo::load_logo.after(library::setup_library),
                ),
            )
            .add_systems(
                Update,
                (
                    library::show_screen,
                    library::start_input.run_if(resource_equals(Screen::Start)),
                    library::screen_input.run_if(not(resource_equals(Screen::Start))),
                    library::autosave
                        .run_if(resource_equals(Screen::Edit))
                        .run_if(resource_exists::<Table>),
                    library::handle_close,
                    library_draw::draw_screens,
                )
                    .chain()
                    .before(follow_table_size),
            )
            .add_systems(
                Update,
                (
                    open_table_window.run_if(not(resource_exists::<Table>)),
                    (
                        (
                            follow_table_size,
                            follow_gm_size,
                            handle_keys.run_if(in_edit),
                            gm_menu::handle_menu.run_if(in_edit),
                            gm_bar::handle_bar.run_if(in_edit),
                            panel::handle_panel.run_if(in_edit),
                            map_view::apply_view_wants,
                            map_view::zoom_and_drag.run_if(in_edit),
                            (place_on_click, spells::aim_spell).run_if(in_edit),
                            paint_fog.run_if(in_edit),
                            editor::draw_scene.run_if(in_edit),
                            remove_props.run_if(in_edit),
                        )
                            .chain(),
                        redraw_map,
                        map_view::redraw_gm_map,
                        redraw_tiles,
                        (redraw_gm_props, spells::draw_spells),
                        redraw_grid,
                        update_gm_status,
                        gm_bar::redraw_bar,
                        panel::redraw_panel,
                        rulers::redraw_rulers,
                        gm_menu::redraw_menu,
                        pointer::show_pointer.run_if(in_edit),
                        map_view::show_ghost.run_if(in_edit),
                        map_view::show_refusals,
                        living::animate_effects,
                        (flow_water, spells::glow_spells),
                    )
                        .chain()
                        .run_if(resource_exists::<Table>),
                ),
            )
            .add_systems(
                Update,
                logo::place_curtain_logo
                    .after(follow_table_size)
                    .run_if(resource_exists::<Table>),
            );
    }
}

#[derive(Resource, Debug)]
struct Table {
    window: Entity,
    camera: Entity,
    scene: Scene,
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
    /// The chosen tool, its mode and every tool's brush. The fields below up to `placing`
    /// follow from it (see [`sync_tools`]); the drawing code reads them.
    tools: ToolState,
    /// What the terrain tool paints: floor inside or ground outside, and which texture.
    terrain: Paint,
    terrain_look: u8,
    /// Which of the theme's wall textures the walls tool draws.
    wall_look: u8,
    /// The effect the effects tool puts down, and the fire or lamp the light tool does.
    effect: EffectKind,
    light_effect: EffectKind,
    /// The spell the spells tool lays.
    spell: usize,
    /// Brush radius in cells of the chosen tool.
    brush: u32,
    /// The left button draws the scene with `tool` and `paint` instead of painting fog.
    editing: bool,
    tool: Tool,
    paint: Paint,
    /// Which of the theme's textures drawn cells show: water instead of grass, a rug instead
    /// of boards.
    look: u8,
    /// Where a rectangle or room stroke started, or the last point of a line of points.
    stroke_start: Option<CellPos>,
    /// The cell the brush was on last frame while the button is held.
    brush_last: Option<CellPos>,
    /// Prop placed by the right mouse button: index into the pack's props, and its turn.
    prop: usize,
    rotation: Rotation,
    /// The left button places this prop or effect instead of painting fog or drawing.
    placing: Option<Placing>,
    viewport: Viewport,
    monitor: TableMonitor,
    monitor_name: String,
    /// Saving now or going back to the registry, asked for by a menu command or a key.
    wants: Option<Command>,
    /// Why the scene could not be written, shown in the status line until a save works.
    save_note: Option<String>,
    /// The scene is a campaign's copy in play, not a registry scene.
    in_campaign: bool,
    /// What the select tool carries, waiting for the cell to put it in.
    carrying: Option<Carry>,
    /// The GM window's view commands, done where the window is known.
    view_wants: Vec<Command>,
    /// Spells on the map. They are not part of the scene and never saved.
    spells: Vec<spells::PlacedSpell>,
    /// The spell the left button places while `placing` is a spell.
    armed_spell: Option<spells::Armed>,
    /// The black cover over the table; closed when the program starts.
    curtain: Curtain,
    /// Cells where the last stroke could not put a wall, flashed red, and when.
    refused: (Vec<CellPos>, f64),
}

/// The map and its tools take the mouse and keys only while a scene is open, and not in
/// the frame it opened: the click that opened it must not also draw on it.
fn in_edit(screen: Res<Screen>, library: Option<Res<library::Library>>) -> bool {
    *screen == Screen::Edit && !screen.is_changed() && library.is_none_or(|l| l.dialog.is_none())
}

/// The GM window's camera: it sees the map and its tools, or the menus before them.
#[derive(Component)]
struct GmCamera;

/// Puts a scene from the registry on the table: new pictures of its size, the view from its
/// top-left corner turned as before, and the left button drawing it.
fn open_scene(table: &mut Table, images: &mut Assets<Image>, scene: Scene) {
    let grid = scene.grid();
    for handle in [&table.map_image, &table.gm_image, &table.fog_image] {
        // The handles are kept by the table, so their images always exist.
        let _ = images.insert(handle, cell_image(&scene));
    }
    let _ = images.insert(&table.shade_image, smooth_cell_image(&scene));
    let turn = table.viewport.turn();
    let mut viewport = Viewport::new(table.viewport.screen(), table.viewport.calibration());
    for _ in 0..turn {
        viewport.turn_clockwise(grid);
    }
    table.viewport = viewport;
    table.scene = scene;
    table.editing = true;
    table.placing = None;
    table.stroke_start = None;
    table.brush_last = None;
    table.look = 0;
    table.wants = None;
    table.save_note = None;
    // Spells dissipate when the GM leaves a scene.
    table.spells.clear();
    table.armed_spell = None;
}

#[derive(Component)]
struct GridLine;

/// One textured cell (or door leaf) on the table, rebuilt when the view changes.
#[derive(Component)]
struct TileSprite;

/// A cell of flowing water: its texture drifts from the corner it shows at rest.
#[derive(Component)]
struct Flowing {
    rest: Vec2,
    tile: UVec2,
}

/// Moves the texture of flowing cells. Tiles repeat, so the drift never shows a seam.
fn flow_water(time: Res<Time>, mut cells: Query<(&Flowing, &mut Sprite)>) {
    let t = effect_clock(time.elapsed_secs_f64());
    for (flow, mut sprite) in &mut cells {
        let (dx, dy) = flow_offset(t, flow.tile.x, flow.tile.y);
        if let Some(rect) = sprite.rect.as_mut() {
            #[allow(clippy::cast_precision_loss)]
            let corner = flow.rest + Vec2::new(dx as f32, dy as f32);
            let size = rect.size();
            *rect = Rect::from_corners(corner, corner + size);
        }
    }
}

/// A prop drawn in the GM map preview.
#[derive(Component)]
struct GmProp;

#[derive(Component)]
struct GmStatus;

fn ui_font(size: f32) -> TextFont {
    TextFont {
        font: FontSource::Families(UI_FONTS.into()),
        font_size: size.into(),
        ..default()
    }
}

fn setup_gm_window(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        GmCamera,
        RenderLayers::layer(library::SCREEN_LAYER),
    ));
    commands.spawn((
        GmStatus,
        Text2d::new("Ищу монитор для стола..."),
        ui_font(GM_STATUS_FONT),
        TextColor(Color::srgb(0.9, 0.88, 0.82)),
        Anchor::CENTER_LEFT,
        Transform::default(),
    ));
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
    layers: Layers,
    grid: bool,
    table_frame: bool,
}

impl Default for GmView {
    fn default() -> Self {
        Self {
            zoom: GmZoom::FIT,
            layers: Layers::default(),
            grid: true,
            table_frame: true,
        }
    }
}

/// What the select tool picked up and carries to the next click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Carry {
    Object(ObjectId),
    Effect(EffectId),
}

/// The scene's theme: the one its first cell has.
fn scene_theme(table: &Table) -> ThemeId {
    table
        .scene
        .cell(CellPos::new(0, 0))
        .map_or(ThemeId(0), |c| c.theme)
}

fn cell_image(scene: &Scene) -> Image {
    // One texel per cell, scaled up with nearest sampling: cells stay crisp.
    let mut image = Image::new_fill(
        Extent3d {
            width: scene.grid().cols(),
            height: scene.grid().rows(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

fn smooth_cell_image(scene: &Scene) -> Image {
    // One texel per cell, stretched with linear sampling: light fades between cells.
    let mut image = cell_image(scene);
    image.sampler = ImageSampler::linear();
    image
}

fn monitor_infos(list: &[(Entity, &Monitor, bool)]) -> Vec<MonitorInfo> {
    list.iter()
        .map(|(_, m, primary)| MonitorInfo {
            name: m.name.clone().unwrap_or_default(),
            is_primary: *primary,
            width_px: m.physical_width,
            height_px: m.physical_height,
        })
        .collect()
}

#[allow(clippy::too_many_lines)]
fn open_table_window(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    monitors: Query<(Entity, &Monitor, Has<PrimaryMonitor>)>,
) {
    let list: Vec<(Entity, &Monitor, bool)> = monitors.iter().collect();
    if list.is_empty() {
        return;
    }
    let infos = monitor_infos(&list);
    // Remembering the TV by name comes with the settings file in a later step.
    let choice = choose_table_monitor(&infos, None);
    let (index, mode) = match choice {
        TableMonitor::Separate(i) => (
            i,
            WindowMode::BorderlessFullscreen(MonitorSelection::Entity(list[i].0)),
        ),
        // No TV: open the table as a normal window so the GM can still prepare.
        TableMonitor::OnlyOne(i) => (i, WindowMode::Windowed),
        TableMonitor::NotFound => return,
    };
    let info = &infos[index];
    let (width, height) = match mode {
        WindowMode::Windowed => (1280, 720),
        _ => (info.width_px, info.height_px),
    };
    let window = commands
        .spawn(Window {
            title: "Игровой стол".into(),
            mode,
            // Scale factor 1: one logical pixel is one physical pixel, so cells stay crisp
            // whatever the Windows display scaling is.
            resolution: WindowResolution::new(width, height).with_scale_factor_override(1.0),
            ..default()
        })
        .id();
    let camera = commands
        .spawn((
            Camera2d,
            RenderTarget::Window(WindowRef::Entity(window)),
            RenderLayers::layer(TABLE_LAYER),
        ))
        .id();

    let scene = demo_tavern();
    let map_image = images.add(cell_image(&scene));
    let map = commands
        .spawn((
            Sprite::from_image(map_image.clone()),
            Transform::default(),
            RenderLayers::layer(TABLE_LAYER),
        ))
        .id();
    // Light shade and fog lie over the map, hidden until a texture pack needs them.
    let mut overlay = |image: &Handle<Image>| {
        commands
            .spawn((
                Sprite::from_image(image.clone()),
                Transform::default(),
                Visibility::Hidden,
                RenderLayers::layer(TABLE_LAYER),
            ))
            .id()
    };
    let shade_image = images.add(smooth_cell_image(&scene));
    let shade = overlay(&shade_image);
    let fog_image = images.add(cell_image(&scene));
    let fog = overlay(&fog_image);
    let gm_image = images.add(cell_image(&scene));
    let gm_map = commands
        .spawn((Sprite::from_image(gm_image.clone()), Transform::default()))
        .id();
    let screen = ScreenSize {
        width_px: width,
        height_px: height,
    };
    commands.insert_resource(Table {
        window,
        camera,
        scene,
        map,
        map_image,
        gm_map,
        gm_image,
        shade,
        shade_image,
        fog,
        fog_image,
        tools: ToolState::default(),
        terrain: Paint::Floor,
        terrain_look: 0,
        wall_look: 0,
        effect: EffectKind::Smoke,
        light_effect: EffectKind::Campfire,
        spell: 0,
        brush: 1,
        editing: false,
        tool: Tool::Brush,
        paint: Paint::Floor,
        look: 0,
        stroke_start: None,
        brush_last: None,
        prop: 0,
        rotation: Rotation::R0,
        placing: None,
        viewport: Viewport::new(screen, Calibration::default()),
        monitor: choice,
        monitor_name: info.name.clone(),
        wants: None,
        save_note: None,
        in_campaign: false,
        carrying: None,
        view_wants: Vec::new(),
        spells: Vec::new(),
        armed_spell: None,
        curtain: Curtain::default(),
        refused: (Vec::new(), 0.0),
    });
}

fn follow_table_size(
    mut table: ResMut<Table>,
    windows: Query<&Window>,
    mut cameras: Query<&mut Transform, With<Camera2d>>,
) {
    let Ok(window) = windows.get(table.window) else {
        return;
    };
    let screen = ScreenSize {
        width_px: window.physical_width().max(1),
        height_px: window.physical_height().max(1),
    };
    if screen != table.viewport.screen() {
        let grid = table.scene.grid();
        table.viewport.set_screen(screen, grid);
    }
    // Put world (0, 0) at the top-left pixel of the map's turned frame, y going down as -y,
    // and turn the camera so the map turns clockwise on the table.
    if let Ok(mut transform) = cameras.get_mut(table.camera) {
        let view = table.viewport.view_size();
        #[allow(clippy::cast_precision_loss)]
        let target = Vec3::new(
            view.width_px as f32 / 2.0,
            -(view.height_px as f32) / 2.0,
            0.0,
        );
        let turn =
            Quat::from_rotation_z(f32::from(table.viewport.turn()) * std::f32::consts::FRAC_PI_2);
        if transform.translation != target || transform.rotation != turn {
            transform.translation = target;
            transform.rotation = turn;
        }
    }
}

/// When the GM window changes size, the map preview moves (the buttons may wrap): redraw it.
fn follow_gm_size(
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    mut last: Local<Option<(u32, u32)>>,
    mut table: ResMut<Table>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let size = (window.physical_width(), window.physical_height());
    if *last != Some(size) {
        *last = Some(size);
        table.set_changed();
    }
}

/// The keys of the GM window, each turned into the same [`Command`] the menu gives.
fn handle_keys(
    keys: Res<ButtonInput<KeyCode>>,
    pack: Option<Res<Pack>>,
    menu: Res<gm_menu::GmMenu>,
    panel: Res<panel::GmPanel>,
    mut table: ResMut<Table>,
) {
    // Letters typed into the palette's search are not commands.
    if panel.typing() {
        return;
    }
    let step = |code| i32::from(keys.just_pressed(code));
    let dx = step(KeyCode::ArrowRight) - step(KeyCode::ArrowLeft);
    let dy = step(KeyCode::ArrowDown) - step(KeyCode::ArrowUp);
    let mut commands = Vec::new();
    if dx != 0 || dy != 0 {
        commands.push(Command::Pan { dx, dy });
    }
    let simple = [
        (KeyCode::Period, Command::TurnClockwise),
        (KeyCode::Comma, Command::TurnCounterclockwise),
        (KeyCode::Equal, Command::CellBigger),
        (KeyCode::NumpadAdd, Command::CellBigger),
        (KeyCode::Minus, Command::CellSmaller),
        (KeyCode::NumpadSubtract, Command::CellSmaller),
        (KeyCode::KeyD, Command::ToggleDoor(DEMO_DOOR)),
        (KeyCode::BracketLeft, Command::BrushSmaller),
        (KeyCode::BracketRight, Command::BrushBigger),
        (KeyCode::KeyT, Command::NextTheme),
        (KeyCode::KeyR, Command::TurnProp),
        (KeyCode::KeyN, Command::NextLight),
        (KeyCode::Tab, Command::ToggleEditor),
        (KeyCode::Space, Command::ToggleCurtain),
        (KeyCode::KeyS, Command::SetToolKind(ToolKind::Select)),
        (KeyCode::KeyM, Command::SetToolKind(ToolKind::Terrain)),
        (KeyCode::KeyW, Command::SetToolKind(ToolKind::Walls)),
        (KeyCode::KeyP, Command::SetToolKind(ToolKind::Props)),
        (KeyCode::KeyE, Command::SetToolKind(ToolKind::Effects)),
        (KeyCode::KeyL, Command::SetToolKind(ToolKind::Light)),
        (KeyCode::KeyF, Command::SetToolKind(ToolKind::Fog)),
        (KeyCode::KeyZ, Command::SetToolKind(ToolKind::Spells)),
        (KeyCode::KeyG, Command::ToggleGrid),
        (KeyCode::Home, Command::ZoomFit),
    ];
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if ctrl && keys.just_pressed(KeyCode::KeyS) {
        commands.push(Command::SaveScene);
    }
    commands.extend(
        simple
            .into_iter()
            .filter(|(key, _)| keys.just_pressed(*key))
            .filter(|(key, _)| !(ctrl && *key == KeyCode::KeyS))
            .map(|(_, command)| command),
    );
    for (i, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
        .into_iter()
        .enumerate()
    {
        // In the editor the digits choose palette tiles instead.
        if keys.just_pressed(key)
            && table.tools.in_game()
            && let Some(id) = table.scene.fog().areas().get(i).map(|a| a.id)
        {
            commands.push(Command::ToggleArea(id));
        }
    }
    // Esc first closes an open menu, then ends a line or drops what the select tool
    // carries; only then does it go back to the select tool.
    if keys.just_pressed(KeyCode::Escape) && !menu.is_open() {
        if table.stroke_start.is_some() {
            table.stroke_start = None;
        } else if table.carrying.is_some() {
            table.carrying = None;
        } else if table.tools.tool() != ToolKind::Select {
            commands.push(Command::SetToolKind(ToolKind::Select));
        }
    }
    for command in commands {
        apply(&mut table, pack.as_deref(), command);
    }
}

/// A drawing tool and the material and texture it draws with.
type Stroke = (Tool, (Paint, u8));

/// Fills the fields the drawing code reads (`editing`, `tool`, `paint`, `look`, `placing`,
/// `brush`) from the chosen tool and mode.
fn sync_tools(table: &mut Table) {
    let mode = table.tools.mode();
    let (terrain, wall) = (
        (table.terrain, table.terrain_look),
        (Paint::Wall, table.wall_look),
    );
    // What the old drawing code does for each mode: a stroke, or placing something.
    let (stroke, placing): (Option<Stroke>, Option<Placing>) = match mode {
        Mode::Select => (None, Some(Placing::Select)),
        Mode::TerrainBrush => (Some((Tool::Brush, terrain)), None),
        Mode::TerrainRect => (Some((Tool::Rect, terrain)), None),
        Mode::TerrainFill => (Some((Tool::Fill, terrain)), None),
        Mode::TerrainErase => (Some((Tool::Brush, (Paint::Void, 0))), None),
        Mode::WallRect => (Some((Tool::Rect, wall)), None),
        Mode::WallRoom => (Some((Tool::Room, wall)), None),
        Mode::WallLine => (Some((Tool::Line, wall)), None),
        // Shown by the pointer as one door cell or a floor brush; done in `editor`.
        Mode::Door | Mode::SecretDoor => (Some((Tool::Brush, (Paint::Door, 0))), None),
        Mode::WallRemove | Mode::LightZone(_) => (Some((Tool::Brush, (Paint::Floor, 0))), None),
        Mode::PropPlace => (None, Some(Placing::Prop)),
        Mode::EffectPlace => (None, Some(Placing::Effect(table.effect))),
        Mode::LightSource => (None, Some(Placing::Effect(table.light_effect))),
        Mode::PropRemove | Mode::EffectRemove | Mode::LightRemove => (None, Some(Placing::Erase)),
        Mode::SpellCast => (None, Some(Placing::Spell(table.spell))),
        Mode::SpellRemove | Mode::FogBrush | Mode::FogRoom => (None, None),
    };
    table.editing = stroke.is_some() || mode == Mode::SpellRemove;
    if let Some((tool, (paint, look))) = stroke {
        table.tool = tool;
        table.paint = paint;
        table.look = look;
    }
    if placing != table.placing {
        table.armed_spell = match placing {
            Some(Placing::Spell(i)) => spells::Armed::new(i),
            _ => None,
        };
        table.stroke_start = None;
    }
    table.placing = placing;
    table.brush = table.tools.radius();
}

/// What the left button does from now on: which tool and mode, and what it draws with.
fn set_mode(table: &mut Table, command: Command) {
    // Whatever the select tool carried is dropped where it stood.
    table.carrying = None;
    let before = table.tools.mode();
    match command {
        Command::ToggleEditor => {
            let game = table.tools.in_game();
            table.tools.set_game(!game);
        }
        Command::FogMode | Command::DrawMode => {
            table.tools.set_game(matches!(command, Command::FogMode));
        }
        Command::SetToolKind(tool) => table.tools.set_tool(tool),
        Command::SetMode(mode) => table.tools.set_mode(mode),
        Command::ArmProp => table.tools.set_mode(Mode::PropPlace),
        Command::ArmSelect => table.tools.set_mode(Mode::Select),
        Command::ArmErase => table.tools.set_mode(Mode::PropRemove),
        Command::ArmEffect(kind) => {
            if kind.light(CellPos::new(0, 0)).is_some() {
                table.light_effect = kind;
                table.tools.set_mode(Mode::LightSource);
            } else {
                table.effect = kind;
                table.tools.set_mode(Mode::EffectPlace);
            }
        }
        Command::ArmSpell(i) => {
            table.spell = i;
            table.tools.set_mode(Mode::SpellCast);
            // Choosing a spell again starts its aim afresh.
            table.placing = None;
        }
        Command::SetTool(tool) => {
            let mode = match tool {
                Tool::Brush => Mode::TerrainBrush,
                Tool::Rect => Mode::TerrainRect,
                Tool::Fill => Mode::TerrainFill,
                Tool::Room => Mode::WallRoom,
                Tool::Line => Mode::WallLine,
            };
            table.tools.set_mode(mode);
        }
        Command::SetPaint(paint) => match paint {
            Paint::Floor | Paint::Void => {
                if table.terrain != paint {
                    table.terrain_look = 0;
                }
                table.terrain = paint;
                if table.tools.mode_of(ToolKind::Terrain) == Mode::TerrainErase {
                    table.tools.set_mode(Mode::TerrainBrush);
                } else {
                    table.tools.set_tool(ToolKind::Terrain);
                }
            }
            Paint::Wall => {
                let mode = table.tools.mode_of(ToolKind::Walls);
                if matches!(mode, Mode::WallRect | Mode::WallRoom | Mode::WallLine) {
                    table.tools.set_tool(ToolKind::Walls);
                } else {
                    table.tools.set_mode(Mode::WallRect);
                }
            }
            Paint::Door => table.tools.set_mode(Mode::Door),
        },
        Command::SetLook(look) => {
            if table.tools.tool() == ToolKind::Walls {
                table.wall_look = look;
            } else {
                table.terrain_look = look;
            }
        }
        _ => {}
    }
    if table.tools.mode() != before {
        table.stroke_start = None;
    }
    sync_tools(table);
}

/// Does one GM command to the table.
#[allow(clippy::too_many_lines)]
fn apply(table: &mut Table, pack: Option<&Pack>, command: Command) {
    if spells::apply(table, command) {
        return;
    }
    let grid = table.scene.grid();
    let calibration = table.viewport.calibration();
    let props = pack.map_or(1, |p| p.def.props.len().max(1));
    match command {
        Command::ToggleCurtain => table.curtain.toggle(),
        Command::TurnClockwise => table.viewport.turn_clockwise(grid),
        Command::TurnCounterclockwise => table.viewport.turn_counterclockwise(grid),
        Command::Pan { dx, dy } => table.viewport.pan_on_screen(dx, dy, grid),
        Command::CenterOn(cell) => table.viewport.center_on(cell, grid),
        Command::CellBigger => table.viewport.set_calibration(calibration.bigger(), grid),
        Command::CellSmaller => table.viewport.set_calibration(calibration.smaller(), grid),
        Command::RevealAt(cell) | Command::HideAt(cell) => {
            let reveal = matches!(command, Command::RevealAt(_));
            let brush = table.brush;
            table.scene.fog_mut().brush(grid, cell, brush, reveal);
        }
        Command::ToggleArea(id) => {
            let open = table.scene.fog().area_revealed(grid, id) == Some(true);
            table.scene.fog_mut().set_area(grid, id, !open);
        }
        Command::BrushBigger => {
            table.tools.brush_bigger();
            sync_tools(table);
        }
        Command::BrushSmaller => {
            table.tools.brush_smaller();
            sync_tools(table);
        }
        Command::SetBrush(size) => {
            table.tools.set_brush(size);
            sync_tools(table);
        }
        Command::RevealAll | Command::HideAll => {
            let reveal = matches!(command, Command::RevealAll);
            table.scene.fog_mut().set_all(grid, reveal);
        }
        Command::ToggleDoor(cell) => {
            // Anything but a door is left as it is.
            let _ = table.scene.toggle_door(cell);
        }
        Command::NextLight => {
            table.scene.ambient = match table.scene.ambient {
                LightLevel::Dark => LightLevel::Dim,
                LightLevel::Dim => LightLevel::Bright,
                LightLevel::Bright => LightLevel::Dark,
            };
        }
        Command::NextTheme => {
            if let Some(pack) = pack {
                let themes = u16::try_from(pack.def.themes.len()).unwrap_or(1).max(1);
                let current = table
                    .scene
                    .cell(CellPos::new(0, 0))
                    .map_or(0, |c| c.theme.0);
                table.scene.paint_theme(ThemeId((current + 1) % themes));
            }
        }
        Command::ChooseProp(i) => {
            table.prop = i.min(props - 1);
            set_mode(table, Command::ArmProp);
        }
        Command::NextProp => table.prop = (table.prop + 1) % props,
        Command::PrevProp => table.prop = (table.prop + props - 1) % props,
        Command::TurnProp => table.rotation = table.rotation.clockwise(),
        Command::PlacePropAt(cell) => {
            if let Some(pack) = pack
                && let Some(prop) = pack.def.props.get(table.prop)
            {
                let new = prop.place(cell, table.rotation);
                // A prop that would stick out of the scene, or stand where its kind cannot,
                // is not placed.
                if placement::fits(
                    &table.scene,
                    &pack.def.props,
                    &placement::ghost(&new),
                    prop.placement,
                ) {
                    let _ = table.scene.add_object(new);
                }
            }
        }
        Command::SetAmbient(level) => table.scene.ambient = level,
        Command::ToggleLayer(_)
        | Command::ToggleGrid
        | Command::ToggleTableFrame
        | Command::ZoomIn
        | Command::ZoomOut
        | Command::ZoomFit => table.view_wants.push(command),
        Command::ToggleEditor
        | Command::FogMode
        | Command::DrawMode
        | Command::ArmSelect
        | Command::ArmErase
        | Command::ArmProp
        | Command::ArmEffect(_)
        | Command::ArmSpell(_)
        | Command::SetTool(_)
        | Command::SetPaint(_)
        | Command::SetLook(_)
        | Command::SetToolKind(_)
        | Command::SetMode(_) => set_mode(table, command),
        Command::PlaceEffectAt(cell, kind) => {
            // The cell came from the map, so it is inside the scene.
            let _ = table.scene.add_effect(kind, cell);
        }
        Command::TurnPropAt { cell, clockwise } => {
            if let Some(id) = table.scene.object_at(cell).map(|o| o.id) {
                // A prop that cannot stand turned here keeps its place.
                let before = table.scene.clone();
                let _ = table.scene.turn_object(id, clockwise);
                if let Some(pack) = pack
                    && breaks_rules(&table.scene, &pack.def.props, id)
                {
                    table.scene = before;
                }
            }
        }
        Command::TurnEffectAt { cell, clockwise } => {
            if let Some(id) = table.scene.effect_at(cell).map(|e| e.id) {
                table.scene.turn_effect(id, clockwise);
            }
        }
        Command::RemoveEffectAt(cell) => {
            if let Some(id) = table.scene.effect_at(cell).map(|e| e.id) {
                table.scene.remove_effect(id);
            }
        }
        Command::RemovePropAt(cell) => {
            if let Some(id) = table.scene.object_at(cell).map(|o| o.id) {
                table.scene.remove_object(id);
            }
        }
        // Saving, leaving and the note dialog need the registry: the autosave does them.
        Command::SaveScene
        | Command::ToRegistry
        | Command::AddNoteAt(_)
        | Command::EditNoteAt(_) => table.wants = Some(command),
        Command::RemoveNoteAt(cell) => {
            if let Some(id) = table.scene.note_at(cell).map(|n| n.id) {
                table.scene.remove_note(id);
            }
        }
        // Spells are done by `spells::apply` before this match; the menu opens the chosen
        // thing's own list itself.
        Command::RemoveSpellAt(_) | Command::ClearSpells | Command::MenuFor(..) => {}
        Command::SetLookAt(cell, look) => {
            if let Some(old) = table.scene.cell(cell) {
                let _ = table.scene.set_cell(cell, Cell { look, ..old });
            }
        }
        Command::ToggleSecretDoor(cell) => {
            if let Some(old) = table.scene.cell(cell)
                && let CellKind::Door { open, secret } = old.kind
            {
                let kind = CellKind::Door {
                    open,
                    secret: !secret,
                };
                let _ = table.scene.set_cell(cell, Cell { kind, ..old });
            }
        }
        Command::RemoveLightAt(cell) => {
            let ids: Vec<_> = table
                .scene
                .lights()
                .iter()
                .filter(|l| l.source.pos == cell)
                .map(|l| l.id)
                .collect();
            for id in ids {
                let _ = table.scene.remove_light(id);
            }
        }
        Command::SetZoneAt(cell, level) => {
            table.scene.set_light_zone(cell, level);
        }
        Command::EraseCellAt(cell) => {
            if let Some(old) = table.scene.cell(cell) {
                let blank = Cell {
                    kind: CellKind::Void,
                    look: 0,
                    ..old
                };
                let _ = table.scene.set_cell(cell, blank);
            }
        }
    }
}

/// Left mouse button over the GM map reveals fog with the brush; with Shift it hides.
fn paint_fog(
    gm_view: Res<GmView>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    menu: Res<gm_menu::GmMenu>,
    mut table: ResMut<Table>,
) {
    let mode = table.tools.mode();
    let starts = mouse.just_pressed(MouseButton::Left);
    let acts = match mode {
        Mode::FogBrush => mouse.pressed(MouseButton::Left),
        Mode::FogRoom => starts,
        _ => false,
    };
    if !acts || menu.blocks_mouse() {
        return;
    }
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let grid = table.scene.grid();
    let Some(cell) = gm_map_view(window, &gm_view).cell_at(cursor.x, cursor.y, grid) else {
        return;
    };
    let reveal = !keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if mode == Mode::FogRoom {
        let cells = table_core::edit::room_cells(&table.scene, cell, true);
        let fog = table.scene.fog_mut();
        for c in cells {
            fog.set_revealed(grid, c, reveal);
        }
        return;
    }
    let brush = table.brush;
    // Only mark the table changed when a cell really changed, so light is not recomputed
    // on every frame while the button is held.
    let changed = table
        .bypass_change_detection()
        .scene
        .fog_mut()
        .brush(grid, cell, brush, reveal);
    if changed > 0 {
        table.set_changed();
    }
}

/// While a prop or effect is chosen, each left click on the GM map places one. The select
/// tool picks up what stands in the clicked cell and puts it down at the next click; the
/// eraser wipes props and effects off the cells under the brush while the button is held.
fn place_on_click(
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    gm_view: Res<GmView>,
    pack: Option<Res<Pack>>,
    menu: Res<gm_menu::GmMenu>,
    mut table: ResMut<Table>,
) {
    let Some(placing) = table.placing else {
        return;
    };
    let erasing = placing == Placing::Erase && mouse.pressed(MouseButton::Left);
    if !(mouse.just_pressed(MouseButton::Left) || erasing) || menu.blocks_mouse() {
        return;
    }
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let grid = table.scene.grid();
    let Some(cell) = gm_map_view(window, &gm_view).cell_at(cursor.x, cursor.y, grid) else {
        return;
    };
    let command = match placing {
        Placing::Prop => Command::PlacePropAt(cell),
        Placing::Effect(kind) => Command::PlaceEffectAt(cell, kind),
        Placing::Select => {
            let props = pack.as_deref().map_or(&[][..], |p| &p.def.props[..]);
            select_at(&mut table, props, cell);
            return;
        }
        Placing::Erase => {
            erase_at(&mut table, cell);
            return;
        }
        // Spells aim with fractions of a cell: `spells::aim_spell` places them.
        Placing::Spell(_) => return,
    };
    apply(&mut table, pack.as_deref(), command);
}

/// The select tool's click: picks up what stands in the cell, or puts down what it carries.
fn select_at(table: &mut Table, props: &[Prop], cell: CellPos) {
    match table.carrying.take() {
        Some(Carry::Object(id)) => {
            // A prop that would stick out, or stand where its kind cannot, stays in hand.
            let before = table.scene.clone();
            if table.scene.move_object(id, cell).is_err() || breaks_rules(&table.scene, props, id) {
                table.scene = before;
                table.carrying = Some(Carry::Object(id));
            }
        }
        Some(Carry::Effect(id)) => {
            // The cell came from the map, so it is inside the scene.
            let _ = table.scene.move_effect(id, cell);
        }
        None => {
            table.carrying = table
                .scene
                .object_at(cell)
                .map(|o| Carry::Object(o.id))
                .or_else(|| table.scene.effect_at(cell).map(|e| Carry::Effect(e.id)));
        }
    }
}

/// The eraser: every prop and effect touching the brush's cells goes. Only marks the table
/// changed when something went, so holding the button over bare floor costs nothing.
fn erase_at(table: &mut ResMut<Table>, cell: CellPos) {
    let grid = table.scene.grid();
    let cells = table_core::edit::brush_cells(grid, cell, table.brush);
    let mode = table.tools.mode();
    let (props, effects, lights) = (
        mode == Mode::PropRemove,
        mode == Mode::EffectRemove,
        mode == Mode::LightRemove,
    );
    let gives_light = |kind: EffectKind| kind.light(CellPos::new(0, 0)).is_some();
    let scene = &table.scene;
    let effect_here = |c: CellPos| {
        scene
            .effects()
            .iter()
            .find(|e| e.pos == c && gives_light(e.kind) == lights)
            .map(|e| e.id)
    };
    let light_here = |c: CellPos| {
        scene
            .lights()
            .iter()
            .find(|l| l.source.pos == c)
            .map(|l| l.id)
    };
    let any = cells.iter().any(|&c| {
        (props && scene.object_at(c).is_some())
            || ((effects || lights) && effect_here(c).is_some())
            || (lights && (light_here(c).is_some() || scene.light_zone(c).is_some()))
    });
    if !any {
        return;
    }
    for c in cells {
        while let Some(id) = props
            .then(|| table.scene.object_at(c).map(|o| o.id))
            .flatten()
        {
            table.scene.remove_object(id);
        }
        if effects || lights {
            while let Some(id) = table
                .scene
                .effects()
                .iter()
                .find(|e| e.pos == c && gives_light(e.kind) == lights)
                .map(|e| e.id)
            {
                table.scene.remove_effect(id);
            }
        }
        if lights {
            while let Some(id) = table
                .scene
                .lights()
                .iter()
                .find(|l| l.source.pos == c)
                .map(|l| l.id)
            {
                let _ = table.scene.remove_light(id);
            }
            table.scene.set_light_zone(c, None);
        }
    }
}

/// Shift and the right mouse button over the GM map remove the prop there at once; the
/// right button alone opens the menu.
fn remove_props(
    gm_view: Res<GmView>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    mut table: ResMut<Table>,
) {
    if !mouse.just_pressed(MouseButton::Right)
        || !keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
    {
        return;
    }
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let grid = table.scene.grid();
    if let Some(cell) = gm_map_view(window, &gm_view).cell_at(cursor.x, cursor.y, grid) {
        apply(&mut table, None, Command::RemovePropAt(cell));
    }
}

/// Size and turn of a prop's sprite: the picture keeps its proportions inside the prop's
/// cells, then turns with the prop.
fn prop_sprite(object: &MapObject, tile: &Tile, cell: f32) -> (Vec2, Quat, Vec2) {
    #[allow(clippy::cast_precision_loss)]
    let (cells_w, cells_h) = (object.width as f32 * cell, object.height as f32 * cell);
    #[allow(clippy::cast_precision_loss)]
    let (img_w, img_h) = (tile.width.max(1) as f32, tile.height.max(1) as f32);
    let scale = (cells_w / img_w).min(cells_h / img_h);
    let size = Vec2::new(img_w * scale, img_h * scale);
    let turn = match object.rotation {
        Rotation::R0 => 0.0,
        Rotation::R90 => -std::f32::consts::FRAC_PI_2,
        Rotation::R180 => std::f32::consts::PI,
        Rotation::R270 => std::f32::consts::FRAC_PI_2,
    };
    let (w, h) = object.footprint();
    #[allow(clippy::cast_precision_loss)]
    let center = Vec2::new(
        (object.pos.x as f32 + w as f32 / 2.0) * cell,
        (object.pos.y as f32 + h as f32 / 2.0) * cell,
    );
    (size, Quat::from_rotation_z(turn), center)
}

/// A prop placed later lies on top of earlier ones.
fn prop_lift(index: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let lift = index.min(10_000) as f32 * 1e-6;
    lift
}

/// Size of a prop's outline sprite: the outline picture at the same scale as the prop's.
fn outline_size(prop_size: Vec2, tile: &Tile, outline: &Tile) -> Vec2 {
    #[allow(clippy::cast_precision_loss)]
    let scale = prop_size.x / tile.width.max(1) as f32;
    #[allow(clippy::cast_precision_loss)]
    Vec2::new(outline.width as f32 * scale, outline.height as f32 * scale)
}

/// The GM's notes as small marks in the top-right corner of their cells, on the GM map
/// only: the table never shows them.
fn spawn_note_marks(
    commands: &mut Commands,
    scene: &Scene,
    window: &Window,
    (cell, left, top): (f32, f32, f32),
) {
    let side = (cell * 0.36).clamp(6.0, 16.0);
    for note in scene.notes() {
        #[allow(clippy::cast_precision_loss)]
        let (x, y) = (
            left + (note.pos.x as f32 + 1.0) * cell - side * 0.7,
            top + note.pos.y as f32 * cell + side * 0.7,
        );
        let at = Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
        commands.spawn((
            GmProp,
            Sprite::from_color(NOTE_EDGE, Vec2::splat(side + 3.0)),
            Transform::from_xyz(at.x, at.y, -0.3),
        ));
        commands.spawn((
            GmProp,
            Sprite::from_color(NOTE_COLOR, Vec2::splat(side)),
            Transform::from_xyz(at.x, at.y, -0.29),
        ));
    }
}

/// Props in the GM map preview, so the GM sees what stands where.
fn redraw_gm_props(
    gm_view: Res<GmView>,
    mut commands: Commands,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    old: Query<Entity, With<GmProp>>,
) {
    if !table.is_changed() && !gm_view.is_changed() {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let (cell, left, top) = gm_map_view(window, &gm_view).fit(table.scene.grid());
    spawn_note_marks(&mut commands, &table.scene, window, (cell, left, top));
    let Some(pack) = pack.filter(|_| gm_view.layers.shows(table_core::layers::Layer::Props)) else {
        return;
    };
    for (i, object) in table.scene.objects().iter().enumerate() {
        let Some(tile) = pack.props.get(&object.prop) else {
            continue;
        };
        let (size, turn, center) = prop_sprite(object, tile, cell);
        let (x, y) = (
            left + center.x - window.width() / 2.0,
            window.height() / 2.0 - (top + center.y),
        );
        if let Some(shadow) = pack.outlines.get(&object.prop) {
            commands.spawn((
                GmProp,
                Sprite {
                    image: shadow.image.clone(),
                    custom_size: Some(outline_size(size, tile, shadow)),
                    ..default()
                },
                Transform::from_xyz(x, y, -0.55).with_rotation(turn),
            ));
        }
        commands.spawn((
            GmProp,
            Sprite {
                image: tile.image.clone(),
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(
                left + center.x - window.width() / 2.0,
                window.height() / 2.0 - (top + center.y),
                -0.5 + prop_lift(i),
            )
            .with_rotation(turn),
        ));
    }
}

fn pixels(colors: Vec<[u8; 4]>) -> Vec<u8> {
    colors.into_iter().flatten().collect()
}

/// Recomputes light only when something changed, then repaints both one-texel-per-cell images.
fn redraw_map(
    table: Res<Table>,
    mut light_cache: ResMut<living::LightCache>,
    pack: Option<Res<Pack>>,
    mut images: ResMut<Assets<Image>>,
    mut sprites: Query<(&mut Sprite, &mut Transform, &mut Visibility)>,
) {
    if !table.is_changed() {
        return;
    }
    let scene = &table.scene;
    let light = spells::light(&table);
    light_cache.0 = Some(light.clone());
    let palette = Palette::default();
    if let Some(mut image) = images.get_mut(&table.map_image) {
        // The players see closed secret doors as wall.
        let seen = scene.table_view();
        image.data = Some(pixels(cell_colors(&seen, &light, &palette, View::Table)));
    }
    if let Some(mut image) = images.get_mut(&table.gm_image) {
        image.data = Some(pixels(cell_colors(scene, &light, &palette, View::Gm)));
    }
    let textured = pack.is_some();
    if textured {
        if let Some(mut image) = images.get_mut(&table.shade_image) {
            image.data = Some(pixels(light_shade(scene, &light)));
        }
        if let Some(mut image) = images.get_mut(&table.fog_image) {
            image.data = Some(pixels(fog_cover(scene, &palette)));
        }
    }
    let (left, top, cell) = map_corner(&table);
    let grid = scene.grid();
    #[allow(clippy::cast_precision_loss)]
    let (w, h) = (grid.cols() as f32 * cell, grid.rows() as f32 * cell);
    for (entity, z, shown) in [
        (table.map, Z_MAP, !textured),
        (table.shade, Z_SHADE, textured),
        (table.fog, Z_FOG, textured),
    ] {
        if let Ok((mut sprite, mut transform, mut visibility)) = sprites.get_mut(entity) {
            sprite.custom_size = Some(Vec2::new(w, h));
            *transform = Transform::from_xyz(left + w / 2.0, -(top + h / 2.0), z);
            *visibility = if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
}

/// Top-left corner of cell (0, 0) on the table and the cell size, in table pixels.
fn map_corner(table: &Table) -> (f32, f32, f32) {
    let v = &table.viewport;
    let grid = table.scene.grid();
    let cell = v.calibration().cell_px();
    let (ox, oy) = v.origin_px(grid);
    #[allow(clippy::cast_precision_loss)]
    (
        ox as f32 - (v.pan().x * cell) as f32,
        oy as f32 - (v.pan().y * cell) as f32,
        cell as f32,
    )
}

fn is_wall(scene: &Scene, x: i64, y: i64) -> bool {
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return false;
    };
    scene
        .cell(CellPos::new(x, y))
        .is_some_and(|c| c.kind == CellKind::Wall)
}

/// Spawns one textured sprite per visible cell, plus door leaves. Only visible cells get a
/// sprite, so even a 512×512 scene costs about a screenful of sprites.
/// A door leaf with its dark outline: across the doorway when shut, along one side when open.
fn spawn_door(
    commands: &mut Commands,
    scene: &Scene,
    pos: CellPos,
    open: bool,
    at: Vec2,
    cell: f32,
) {
    let (x, y, cx, cy) = (pos.x, pos.y, at.x, at.y);
    // A door in a wall running up and down is a vertical leaf, otherwise horizontal.
    let vertical = is_wall(scene, i64::from(x), i64::from(y) - 1)
        || is_wall(scene, i64::from(x), i64::from(y) + 1);
    let (long, thick) = (cell, cell * 0.22);
    let (size, offset) = match (vertical, open) {
        (true, false) => (Vec2::new(thick, long), Vec2::ZERO),
        (false, false) => (Vec2::new(long, thick), Vec2::ZERO),
        // Open: the leaf swings to lie along one side of the doorway.
        (true, true) => (
            Vec2::new(long, thick * 0.6),
            Vec2::new(0.0, (cell - thick * 0.6) / 2.0),
        ),
        (false, true) => (
            Vec2::new(thick * 0.6, long),
            Vec2::new(-(cell - thick * 0.6) / 2.0, 0.0),
        ),
    };
    // The leaf's outline, like the walls' and props' one.
    let [red, green, blue] = OUTLINE_RGB;
    commands.spawn((
        TileSprite,
        Sprite::from_color(
            Color::srgba_u8(red, green, blue, OUTLINE_ALPHA),
            size + Vec2::splat(2.0 * WALL_LINE * cell),
        ),
        Transform::from_xyz(cx + offset.x, cy + offset.y, Z_DOORS - 0.01),
        RenderLayers::layer(TABLE_LAYER),
    ));
    commands.spawn((
        TileSprite,
        Sprite::from_color(DOOR_COLOR, size),
        Transform::from_xyz(cx + offset.x, cy + offset.y, Z_DOORS),
        RenderLayers::layer(TABLE_LAYER),
    ));
}

/// Dark line along the walls on the table, so they stand out from the floor.
fn spawn_wall_line(commands: &mut Commands, scene: &Scene, left: f32, top: f32, cell: f32) {
    let [red, green, blue] = OUTLINE_RGB;
    let line = Color::srgba_u8(red, green, blue, OUTLINE_ALPHA);
    for strip in wall_outline(scene, WALL_LINE) {
        commands.spawn((
            TileSprite,
            Sprite::from_color(line, Vec2::new(strip.width * cell, strip.height * cell)),
            Transform::from_xyz(
                left + (strip.left + strip.width / 2.0) * cell,
                -(top + (strip.top + strip.height / 2.0) * cell),
                Z_WALL_LINE,
            ),
            RenderLayers::layer(TABLE_LAYER),
        ));
    }
}

fn redraw_tiles(
    mut commands: Commands,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    old: Query<Entity, With<TileSprite>>,
) {
    if !table.is_changed() {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(pack) = pack else {
        return;
    };
    // The players see closed secret doors as wall.
    let seen = table.scene.table_view();
    let scene = &seen;
    let grid = scene.grid();
    let (left, top, cell) = map_corner(&table);
    let shown = table.viewport.shown(grid);
    let src = pack.def.cell_px;
    for y in shown.first.y..(shown.first.y + shown.rows).min(grid.rows()) {
        for x in shown.first.x..(shown.first.x + shown.cols).min(grid.cols()) {
            let pos = CellPos::new(x, y);
            let Some(c) = scene.cell(pos) else { continue };
            let material = pack.def.material_for(c);
            let Some(tile) = pack.tiles.get(&material.id) else {
                continue;
            };
            let (sx, sy) = tile_offset(pos, src, tile.width, tile.height);
            #[allow(clippy::cast_precision_loss)]
            let (cx, cy) = (
                left + (x as f32 + 0.5) * cell,
                -(top + (y as f32 + 0.5) * cell),
            );
            #[allow(clippy::cast_precision_loss)]
            let rect = Rect::new(sx as f32, sy as f32, (sx + src) as f32, (sy + src) as f32);
            let mut tile_sprite = commands.spawn((
                TileSprite,
                Sprite {
                    image: tile.image.clone(),
                    rect: Some(rect),
                    custom_size: Some(Vec2::splat(cell)),
                    ..default()
                },
                Transform::from_xyz(cx, cy, Z_TILES),
                RenderLayers::layer(TABLE_LAYER),
            ));
            if material.flow {
                tile_sprite.insert(Flowing {
                    rest: rect.min,
                    tile: UVec2::new(tile.width, tile.height),
                });
            }
            if let CellKind::Door { open, .. } = c.kind {
                spawn_door(&mut commands, scene, pos, open, Vec2::new(cx, cy), cell);
            }
        }
    }
    spawn_wall_line(&mut commands, scene, left, top, cell);
    for (i, object) in scene.objects().iter().enumerate() {
        let Some(tile) = pack.props.get(&object.prop) else {
            continue;
        };
        let (size, turn, center) = prop_sprite(object, tile, cell);
        let (x, y) = (left + center.x, -(top + center.y));
        if let Some(shadow) = pack.outlines.get(&object.prop) {
            commands.spawn((
                TileSprite,
                Sprite {
                    image: shadow.image.clone(),
                    custom_size: Some(outline_size(size, tile, shadow)),
                    ..default()
                },
                Transform::from_xyz(x, y, Z_OUTLINES).with_rotation(turn),
                RenderLayers::layer(TABLE_LAYER),
            ));
        }
        commands.spawn((
            TileSprite,
            Sprite {
                image: tile.image.clone(),
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(x, y, Z_PROPS + prop_lift(i)).with_rotation(turn),
            RenderLayers::layer(TABLE_LAYER),
        ));
    }
}

fn redraw_grid(mut commands: Commands, table: Res<Table>, lines: Query<Entity, With<GridLine>>) {
    if !table.is_changed() {
        return;
    }
    for entity in &lines {
        commands.entity(entity).despawn();
    }
    for rect in table.viewport.grid_lines(table.scene.grid()).rects() {
        #[allow(clippy::cast_precision_loss)]
        let (x, y, w, h) = (
            rect.x as f32,
            rect.y as f32,
            rect.width as f32,
            rect.height as f32,
        );
        commands.spawn((
            GridLine,
            Sprite::from_color(GRID_COLOR, Vec2::new(w, h)),
            Transform::from_xyz(x + w / 2.0, -(y + h / 2.0), 0.0),
            RenderLayers::layer(TABLE_LAYER),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn update_gm_status(
    gm_view: Res<GmView>,
    table: Res<Table>,
    screen: Res<Screen>,
    mut fresh: Local<u8>,
    mut last_cell: Local<Option<CellPos>>,
    pack: Option<Res<Pack>>,
    mut status: Query<(&mut Text2d, &mut Transform, &mut Anchor), With<GmStatus>>,
    gm_window: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_window.single() else {
        return;
    };
    let Ok((mut text, mut transform, mut anchor)) = status.single_mut() else {
        return;
    };
    let bar = editor_layout(window).status;
    let corner = Vec3::new(
        bar.x + 12.0 - window.width() / 2.0,
        window.height() / 2.0 - (bar.y + bar.h / 2.0),
        rulers::Z_RULERS + 0.2,
    );
    if transform.translation != corner {
        transform.translation = corner;
    }
    if *anchor != Anchor::CENTER_LEFT {
        *anchor = Anchor::CENTER_LEFT;
    }
    // Text drawn while the map was hidden may not show: write it again for a few frames
    // after the map comes back.
    if screen.is_changed() && *screen == Screen::Edit {
        *fresh = 3;
    }
    let cell = window
        .cursor_position()
        .and_then(|c| gm_map_view(window, &gm_view).cell_at(c.x, c.y, table.scene.grid()));
    if !table.is_changed() && *fresh == 0 && *last_cell == cell {
        return;
    }
    *last_cell = cell;
    *fresh = fresh.saturating_sub(1);
    let v = &table.viewport;
    let screen = v.screen();
    let monitor = match table.monitor {
        TableMonitor::Separate(_) => format!(
            "стол: «{}» {}×{}",
            table.monitor_name, screen.width_px, screen.height_px
        ),
        TableMonitor::OnlyOne(_) => "один монитор: Win+P → «Расширить»".to_owned(),
        TableMonitor::NotFound => "мониторы не найдены".to_owned(),
    };
    let grid = table.scene.grid();
    let shown = v.shown(grid);
    let ambient = match table.scene.ambient {
        LightLevel::Dark => "темнота",
        LightLevel::Dim => "сумерки",
        LightLevel::Bright => "день",
    };
    let theme = pack.as_ref().map_or_else(
        || "без текстур".to_owned(),
        |p| {
            p.def
                .themes
                .get(usize::from(scene_theme(&table).0))
                .map_or_else(String::new, |t| t.name.clone())
        },
    );
    let left_button = table.save_note.as_ref().map_or_else(
        || format!("Левая кнопка — {}", left_button(&table, pack.as_deref())),
        |note| format!("Не удалось сохранить: {note}"),
    );
    // A narrow window drops the less needed parts instead of running past its edge.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fits = ((bar.w - 24.0) / (GM_STATUS_FONT * 0.6)).max(20.0) as usize;
    // Shown in this order; dropped in `drop_order` first.
    let parts = [
        cell.map_or_else(|| "—".to_owned(), |c| format!("клетка {}", cell_name(c))),
        left_button,
        table.scene.name.clone(),
        theme,
        format!("свет: {ambient}"),
        format!(
            "стол {}×{} из {}×{}",
            shown.cols,
            shown.rows,
            grid.cols(),
            grid.rows()
        ),
        format!("поворот {}°", u32::from(v.turn()) * 90),
        format!("клетка {} px", v.calibration().cell_px()),
        monitor,
    ];
    // Notes on the curtain and a failed save come first, the rest fits after them.
    let mut notes: Vec<String> = Vec::new();
    if let Some(note) = table.curtain.note() {
        notes.push(note.to_owned());
    }
    if let Some(note) = &table.save_note {
        notes.push(format!("Не удалось сохранить: {note}"));
    }
    let lead: usize = notes.iter().map(|n| n.chars().count() + 3).sum();
    notes.push(fit_parts(
        &parts,
        &[7, 6, 3, 5, 4, 8, 2],
        fits.saturating_sub(lead),
    ));
    text.0 = notes.join(" · ");
}

/// What the left button does now, for the status line.
fn left_button(table: &Table, pack: Option<&Pack>) -> String {
    let prop_name = || {
        pack.and_then(|p| p.def.props.get(table.prop))
            .map_or_else(String::new, |p| p.name.clone())
    };
    let mode = table.tools.mode();
    let size = if mode.uses_brush() {
        format!(", кисть {}", table.tools.brush())
    } else {
        String::new()
    };
    let what = match mode {
        Mode::PropPlace => format!("ставит «{}»", prop_name()),
        Mode::EffectPlace | Mode::LightSource => match table.placing {
            Some(Placing::Effect(kind)) => format!("ставит «{}»", kind.name()),
            _ => mode.name().to_lowercase(),
        },
        Mode::Select if table.carrying.is_some() => {
            "ставит взятое в клетку (Esc — оставить)".to_owned()
        }
        Mode::SpellCast => table.armed_spell.map(|a| a.status()).unwrap_or_default(),
        Mode::WallLine => "линия по точкам (правая кнопка или Esc — конец)".to_owned(),
        Mode::FogBrush | Mode::FogRoom => {
            format!("{}, с Shift скрывает", mode.name().to_lowercase())
        }
        _ => mode.name().to_lowercase(),
    };
    format!("{}: {what}{size}", table.tools.tool().name())
}

/// The parts joined with dots, leaving out parts in `drop_order` until the line fits in
/// `fits` letters.
fn fit_parts(parts: &[String], drop_order: &[usize], fits: usize) -> String {
    let mut keep = vec![true; parts.len()];
    let kept = |keep: &[bool]| -> Vec<&str> {
        parts
            .iter()
            .zip(keep)
            .filter(|(_, k)| **k)
            .map(|(p, _)| p.as_str())
            .collect()
    };
    for &drop in drop_order {
        if kept(&keep).join(" · ").chars().count() <= fits {
            break;
        }
        keep[drop] = false;
    }
    kept(&keep).join(" · ")
}

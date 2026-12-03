//! GM-only campaign navigation. Only a confirmed choice reaches the table.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use table_core::campaign::{Campaign, CampaignSceneId, SceneSelection};
use table_core::campaign_panel::{PanelLayout, PrivatePreviewLayout, map_and_player_frame};
use table_core::preview::{PropPicture, draft_frame};
use table_core::registry::TileRect;
use table_core::screens::edit_text;
use table_core::store::save_campaign;
use table_core::viewport::Viewport;

use super::library::{Ctx, Library, Opened, SCREEN_LAYER, Screen};
use super::{Table, ui_font};
use crate::textures::Pack;

#[derive(Default)]
pub(super) struct ScenePanel {
    open: bool,
    consumed: bool,
    search: String,
    all: bool,
    scroll: usize,
    dragging: Option<CampaignSceneId>,
    pub selection: SceneSelection,
    pub error: Option<String>,
}

impl ScenePanel {
    pub(super) const fn captures_input(&self) -> bool {
        self.open || self.consumed
    }
}

pub(super) fn select(library: &mut Library, id: CampaignSceneId) {
    let Some((_, campaign)) = library.current_campaign() else {
        return;
    };
    let mut selection = SceneSelection::default();
    if selection.select(campaign, id) {
        library.scene_panel.open = true;
        library.scene_panel.selection = selection;
        library.scene_panel.error = None;
    }
}

pub(super) fn preview_layout(
    width: f32,
    height: f32,
    list_left: f32,
    live: bool,
) -> PrivatePreviewLayout {
    let map = if live {
        table_core::layout::EditorLayout::new(width, height, super::gm_bar::bars_bottom(width)).map
    } else {
        table_core::toolbar::Rect {
            x: 0.0,
            y: 108.0,
            w: width,
            h: (height - 108.0).max(1.0),
        }
    };
    PrivatePreviewLayout::in_workspace(map, list_left)
}

fn eligible(screen: Screen, library: &Library) -> bool {
    library.dialog.is_none()
        && library.audio_panel.is_none()
        && !library.handouts_capture_input()
        && library.current_campaign().is_some()
        && (screen == Screen::Campaign
            || (screen == Screen::Edit && matches!(library.open, Some(Opened::Campaign { .. }))))
}

#[derive(Clone, Copy)]
enum Row<'a> {
    Today,
    All,
    Empty,
    Scene {
        id: CampaignSceneId,
        name: &'a str,
        today: bool,
        reorder: bool,
    },
}

fn rows<'a>(panel: &ScenePanel, campaign: &'a Campaign) -> Vec<Row<'a>> {
    let scene_row = |id, name, reorder| Row::Scene {
        id,
        name,
        today: campaign.today().contains(&id),
        reorder,
    };
    if !panel.search.trim().is_empty() {
        let found: Vec<_> = campaign
            .search_scenes(&panel.search)
            .map(|copy| scene_row(copy.id, copy.scene.name.as_str(), false))
            .collect();
        return if found.is_empty() {
            vec![Row::Empty]
        } else {
            found
        };
    }
    let mut list = vec![Row::Today];
    list.extend(
        campaign
            .today()
            .iter()
            .filter_map(|&id| Some(scene_row(id, &campaign.scene(id)?.name, true))),
    );
    list.push(Row::All);
    if panel.all {
        list.extend(
            campaign
                .scenes()
                .iter()
                .map(|copy| scene_row(copy.id, &copy.scene.name, false)),
        );
    }
    list
}

fn hit(rect: TileRect, at: Vec2) -> bool {
    rect.contains(at.x, at.y)
}

fn change_plan(library: &mut Library, change: impl FnOnce(&mut Campaign) -> bool) {
    let Some((file, campaign)) = library.current_campaign() else {
        return;
    };
    let mut next = campaign.clone();
    if !change(&mut next) {
        return;
    }
    let file = file.clone();
    match save_campaign(&library.campaigns_dir, &file, &next) {
        Ok(()) => {
            if let Some(campaign) = library.campaign_mut(&file) {
                *campaign = next;
            }
            library.scene_panel.error = None;
        }
        Err(error) => library.scene_panel.error = Some(error.to_string()),
    }
}

fn clear_search(panel: &mut ScenePanel) {
    panel.search.clear();
    panel.scroll = 0;
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn input(
    mut library: ResMut<Library>,
    mut screen: ResMut<Screen>,
    mut table: Option<ResMut<Table>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut keys: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    time: Res<Time>,
) {
    library.bypass_change_detection().scene_panel.consumed = false;
    if !eligible(*screen, &library) {
        if library.scene_panel.open {
            library.scene_panel = ScenePanel::default();
        }
        keys.clear();
        wheel.clear();
        return;
    }
    let Ok((entity, window)) = windows.single() else {
        return;
    };
    let layout = PanelLayout::new(window.width(), window.height());
    let cursor = window.cursor_position();
    if !library.scene_panel.open {
        keys.clear();
        wheel.clear();
        if !screen.is_changed()
            && window.focused
            && mouse.just_pressed(MouseButton::Left)
            && let Some(at) = cursor
        {
            if hit(layout.tab, at) {
                library.scene_panel.open = true;
                library.menu = None;
            } else if *screen == Screen::Edit
                && hit(layout.audio, at)
                && let Some(Opened::Campaign { file, id }) = library.open.clone()
            {
                library.audio_panel = Some(super::audio::Panel::live(file, id));
                library.menu = None;
                mouse.reset(MouseButton::Left);
            }
        }
        return;
    }
    library.bypass_change_detection().scene_panel.consumed = true;
    for key in keys.read() {
        if key.window != entity || key.state != ButtonState::Pressed {
            continue;
        }
        let panel = &mut library.scene_panel;
        if key.key_code == KeyCode::Escape {
            if panel.selection.selected().is_some() {
                panel.selection.cancel();
                panel.error = None;
            } else {
                panel.open = false;
            }
            break;
        }
        let typed = key.text.as_deref().unwrap_or("");
        let backspace = key.key_code == KeyCode::Backspace;
        if backspace || typed.chars().any(|c| !c.is_control()) {
            edit_text(&mut panel.search, typed, backspace);
            panel.scroll = 0;
        }
    }
    let scroll: f32 = wheel
        .read()
        .filter(|event| event.window == entity)
        .map(|event| event.y)
        .sum();
    if !library.scene_panel.open || !window.focused {
        if library.scene_panel.dragging.is_some() {
            library.scene_panel.dragging = None;
        }
        return;
    }
    let dropping = library.scene_panel.dragging.is_some() && !mouse.pressed(MouseButton::Left);
    if scroll == 0.0 && !dropping && !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(at) = cursor else {
        if library.scene_panel.dragging.is_some() && !mouse.pressed(MouseButton::Left) {
            library.scene_panel.dragging = None;
        }
        return;
    };
    let Some((_, campaign)) = library.current_campaign() else {
        return;
    };
    let list = rows(&library.scene_panel, campaign);
    let max_scroll = list.len().saturating_sub(layout.rows);
    let start = library.scene_panel.scroll.min(max_scroll);
    if scroll != 0.0 && hit(layout.bounds, at) {
        let next = if scroll > 0.0 {
            start.saturating_sub(3)
        } else {
            (start + 3).min(max_scroll)
        };
        library.scene_panel.scroll = next;
        return;
    }
    let hovered = list
        .iter()
        .skip(start)
        .take(layout.rows)
        .enumerate()
        .find_map(|(i, row)| {
            let (rect, drag, action) = layout.row(i);
            hit(rect, at).then_some((*row, hit(drag, at), hit(action, at)))
        });
    let previous = campaign.previous();
    if let Some(from) = library.scene_panel.dragging
        && !mouse.pressed(MouseButton::Left)
    {
        let target = match hovered {
            Some((
                Row::Scene {
                    id, reorder: true, ..
                },
                _,
                _,
            )) => Some(id),
            _ => None,
        };
        library.scene_panel.dragging = None;
        if let Some(id) = target {
            change_plan(&mut library, |c| c.move_today(from, id));
        }
        return;
    }
    if !mouse.just_pressed(MouseButton::Left) || screen.is_changed() {
        return;
    }
    let preview = preview_layout(
        window.width(),
        window.height(),
        layout.bounds.x,
        *screen == Screen::Edit,
    );
    if hit(layout.close, at) {
        library.scene_panel.selection.cancel();
        library.scene_panel.error = None;
        library.scene_panel.open = false;
    } else if hit(layout.clear, at) {
        clear_search(&mut library.scene_panel);
    } else if hit(layout.previous, at) {
        if let Some(id) = previous {
            select(&mut library, id);
        }
    } else if library.scene_panel.selection.selected().is_some() && hit(preview.show, at) {
        if super::library_actions::show_campaign_scene(
            &mut Ctx {
                library: &mut library,
                table: table.as_deref_mut(),
                screen: &mut screen,
            },
            time.elapsed_secs_f64(),
        ) {
            library.scene_panel = ScenePanel {
                consumed: true,
                ..default()
            };
        }
    } else if library.scene_panel.selection.selected().is_some() && hit(preview.close, at) {
        library.scene_panel.selection.cancel();
        library.scene_panel.error = None;
    } else {
        match hovered {
            Some((Row::All, _, _)) => library.scene_panel.all = !library.scene_panel.all,
            Some((Row::Empty, _, _)) => {
                clear_search(&mut library.scene_panel);
                library.scene_panel.all = true;
            }
            Some((
                Row::Scene {
                    id, reorder: true, ..
                },
                true,
                _,
            )) => {
                library.scene_panel.dragging = Some(id);
            }
            Some((Row::Scene { id, today, .. }, _, true)) => {
                change_plan(&mut library, |c| {
                    if today {
                        c.remove_today(id)
                    } else {
                        c.add_today(id)
                    }
                });
            }
            Some((Row::Scene { id, .. }, _, _)) => select(&mut library, id),
            _ => {}
        }
    }
    if !library.scene_panel.open {
        mouse.reset(MouseButton::Left);
    }
}

#[derive(Component)]
pub(super) struct ScenePanelPart;

const TEXT: Color = Color::srgb(0.94, 0.92, 0.87);
const MUTED: Color = Color::srgb(0.68, 0.64, 0.58);
const BUTTON: Color = Color::srgb(0.19, 0.17, 0.15);
const ACTIVE: Color = Color::srgb(0.37, 0.27, 0.14);
const BACK: Color = Color::srgb(0.075, 0.07, 0.063);

struct PanelPen<'w, 's, 'a> {
    commands: &'a mut Commands<'w, 's>,
    center: Vec2,
}

impl PanelPen<'_, '_, '_> {
    fn sprite(&mut self, sprite: Sprite, r: TileRect, z: f32) {
        self.commands.spawn((
            ScenePanelPart,
            sprite,
            Transform::from_xyz(
                r.x + r.w / 2.0 - self.center.x,
                self.center.y - r.y - r.h / 2.0,
                z,
            ),
            RenderLayers::layer(SCREEN_LAYER),
        ));
    }

    fn rect(&mut self, r: TileRect, color: Color, z: f32) {
        self.sprite(Sprite::from_color(color, Vec2::new(r.w, r.h)), r, z);
    }

    fn text(&mut self, r: TileRect, label: &str, size: f32, color: Color, centered: bool) {
        let x = if centered { r.x + r.w / 2.0 } else { r.x + 8.0 };
        self.commands.spawn((
            ScenePanelPart,
            Text2d::new(label),
            ui_font(size),
            TextColor(color),
            if centered {
                Anchor::CENTER
            } else {
                Anchor::CENTER_LEFT
            },
            Transform::from_xyz(x - self.center.x, self.center.y - r.y - r.h / 2.0, 84.0),
            RenderLayers::layer(SCREEN_LAYER),
        ));
    }

    fn button(&mut self, rect: TileRect, label: &str, color: Color) {
        self.rect(rect, color, 82.0);
        self.text(rect, label, 14.0, TEXT, true);
    }
}

#[derive(Default)]
pub(super) struct DrawCache {
    size: Vec2,
    cursor: Option<Vec2>,
    frame: Option<CachedFrame>,
}

struct CachedFrame {
    file: String,
    id: CampaignSceneId,
    viewport: Viewport,
    image: Handle<Image>,
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn draw(
    mut commands: Commands,
    library: Res<Library>,
    screen: Res<Screen>,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    mut images: ResMut<Assets<Image>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    parts: Query<Entity, With<ScenePanelPart>>,
    mut cache: Local<DrawCache>,
) {
    let Ok(window) = windows.single() else { return };
    let size = Vec2::new(window.width(), window.height());
    let panel = &library.scene_panel;
    let cursor = window
        .cursor_position()
        .filter(|_| panel.dragging.is_some());
    let viewport = table.session.viewport;
    let pack_changed = pack.as_ref().is_some_and(DetectChanges::is_changed);
    if !library.is_changed()
        && !screen.is_changed()
        && !pack_changed
        && cache.size == size
        && cache.cursor == cursor
        && cache.frame.as_ref().is_none_or(|f| f.viewport == viewport)
    {
        return;
    }
    cache.size = size;
    cache.cursor = cursor;
    for entity in &parts {
        commands.entity(entity).despawn();
    }
    if !eligible(*screen, &library) {
        cache.frame = None;
        return;
    }
    let Some((file, campaign)) = library.current_campaign() else {
        return;
    };
    let selection = panel.selection;
    let layout = PanelLayout::new(size.x, size.y);
    let mut pen = PanelPen {
        commands: &mut commands,
        center: size / 2.0,
    };
    if !panel.open {
        cache.frame = None;
        pen.button(layout.tab, crate::tr!("Сцены", "Scenes"), BUTTON);
        if *screen == Screen::Edit {
            let (label, active) = super::audio::live_label(&library);
            pen.button(layout.audio, &label, if active { ACTIVE } else { BUTTON });
        }
        return;
    }

    let left = layout.bounds.x + 14.0;
    let header = |y| TileRect {
        x: left,
        y,
        w: layout.previous.w,
        h: 26.0,
    };
    pen.rect(layout.bounds, BACK, 80.0);
    pen.text(
        header(9.0),
        crate::tr!("Сцены", "Scenes"),
        20.0,
        TEXT,
        false,
    );
    pen.button(layout.close, "×", BUTTON);
    let on_table = if *screen == Screen::Edit && !table.session.curtain.is_closed() {
        table.session.scene.name.as_str()
    } else {
        "—"
    };
    let name = super::library_draw::clip(on_table, 34);
    pen.text(
        header(36.0),
        &crate::tr_format!("На столе: {name}", "On the table: {name}"),
        15.0,
        MUTED,
        false,
    );
    pen.rect(layout.search, BUTTON, 82.0);
    let search = super::library_draw::clip(&panel.search, 36);
    pen.text(
        layout.search,
        if search.is_empty() {
            crate::tr!(
                "Найти локацию в кампании",
                "Find a location in the campaign"
            )
        } else {
            &search
        },
        15.0,
        if search.is_empty() { MUTED } else { TEXT },
        false,
    );
    pen.button(layout.clear, "×", BUTTON);
    pen.rect(layout.previous, BUTTON, 82.0);
    pen.text(
        layout.previous,
        crate::tr!("Предыдущая локация", "Previous location"),
        14.0,
        if campaign.previous().is_some() {
            TEXT
        } else {
            MUTED
        },
        true,
    );

    let list = rows(panel, campaign);
    let start = panel.scroll.min(list.len().saturating_sub(layout.rows));
    for (i, row) in list.into_iter().skip(start).take(layout.rows).enumerate() {
        let (rect, drag, action) = layout.row(i);
        match row {
            Row::Today => pen.text(
                rect,
                crate::tr!("На сегодня", "For today"),
                16.0,
                MUTED,
                false,
            ),
            Row::All => pen.button(
                rect,
                if panel.all {
                    crate::tr!("▾  Все локации", "▾  All locations")
                } else {
                    crate::tr!("▸  Все локации", "▸  All locations")
                },
                BUTTON,
            ),
            Row::Empty => pen.button(
                rect,
                crate::tr!(
                    "Нет результатов · Очистить и показать все",
                    "No matches · Clear and show all"
                ),
                BUTTON,
            ),
            Row::Scene {
                id,
                name,
                today,
                reorder,
            } => {
                let dropping = reorder && cursor.is_some_and(|at| hit(rect, at));
                let highlighted =
                    selection.selected() == Some(id) || panel.dragging == Some(id) || dropping;
                pen.rect(rect, if highlighted { ACTIVE } else { BUTTON }, 82.0);
                if reorder {
                    pen.button(drag, "≡", ACTIVE);
                }
                let title = TileRect {
                    x: rect.x + if reorder { drag.w } else { 0.0 },
                    ..rect
                };
                let name = super::library_draw::clip(name, if today && !reorder { 26 } else { 31 });
                pen.text(title, &name, 15.0, TEXT, false);
                if today && !reorder {
                    let marker = TileRect {
                        x: action.x - 84.0,
                        w: 84.0,
                        ..rect
                    };
                    pen.text(
                        marker,
                        crate::tr!("На сегодня", "For today"),
                        12.0,
                        MUTED,
                        true,
                    );
                }
                pen.button(action, if today { "−" } else { "+" }, ACTIVE);
            }
        }
    }

    if let (Some(id), Some(saved)) = (selection.selected(), selection.preview(campaign)) {
        let scene = if matches!(&library.open, Some(Opened::Campaign { file: active, id: current }) if active == file && *current == id)
        {
            &table.session.scene
        } else {
            saved
        };
        if pack_changed
            || !cache
                .frame
                .as_ref()
                .is_some_and(|f| &f.file == file && f.id == id && f.viewport == viewport)
        {
            let picture = draft_frame(
                scene,
                false,
                |pos, cell| {
                    let pack = pack.as_deref()?;
                    pack.minis
                        .get(&pack.def.material_for(cell).id)?
                        .at(pos, pack.def.cell_px)
                },
                |id| {
                    let picture = pack.as_deref()?.prop_previews.get(id)?;
                    Some(PropPicture {
                        width: picture.width,
                        height: picture.height,
                        rgba: &picture.pixels,
                    })
                },
            );
            let image = images.add(Image::new(
                Extent3d {
                    width: picture.width,
                    height: picture.height,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                picture.pixels,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            ));
            cache.frame = Some(CachedFrame {
                file: file.clone(),
                id,
                viewport,
                image,
            });
        }
        let preview = preview_layout(size.x, size.y, layout.bounds.x, *screen == Screen::Edit);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let title =
            super::library_draw::clip(&scene.name, ((preview.frame.w - 48.0) / 10.0) as usize);
        pen.rect(
            TileRect {
                y: preview.frame.y - 32.0,
                h: 32.0,
                ..preview.frame
            },
            BACK,
            81.0,
        );
        pen.text(
            TileRect {
                y: preview.frame.y - 32.0,
                h: 30.0,
                w: preview.frame.w - 32.0,
                ..preview.frame
            },
            &title,
            15.0,
            TEXT,
            false,
        );
        pen.rect(preview.frame, Color::BLACK, 82.0);
        if let Some(frame) = &cache.frame {
            let (rect, outline) = map_and_player_frame(preview.frame, scene.grid(), viewport);
            pen.sprite(
                Sprite {
                    image: frame.image.clone(),
                    custom_size: Some(Vec2::new(rect.w, rect.h)),
                    ..default()
                },
                rect,
                83.0,
            );
            let stroke_x = outline.w.min(1.0);
            let stroke_y = outline.h.min(1.0);
            let gold = Color::srgb(1.0, 0.80, 0.36);
            for edge in [
                TileRect {
                    h: stroke_y,
                    ..outline
                },
                TileRect {
                    y: outline.y + outline.h - stroke_y,
                    h: stroke_y,
                    ..outline
                },
                TileRect {
                    w: stroke_x,
                    ..outline
                },
                TileRect {
                    x: outline.x + outline.w - stroke_x,
                    w: stroke_x,
                    ..outline
                },
            ] {
                pen.rect(edge, gold, 83.5);
            }
        }
        pen.button(
            preview.show,
            crate::tr!("Показать на столе", "Show on the table"),
            ACTIVE,
        );
        pen.button(preview.close, "×", BUTTON);
    } else {
        cache.frame = None;
    }
    if let Some(error) = &panel.error {
        pen.text(
            header(size.y - 23.0),
            &super::library_draw::clip(error, 49),
            13.0,
            Color::srgb(1.0, 0.66, 0.57),
            false,
        );
    }
}

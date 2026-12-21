//! GM-only campaign navigation. Only a confirmed choice reaches the table.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::text::TextLayoutInfo;
use bevy::window::PrimaryWindow;
use table_core::campaign::{Campaign, CampaignSceneId, SceneSelection};
use table_core::campaign_panel::{PanelAction, PanelLayout, Row, Tab, map_and_player_frame, rows};
use table_core::preview::{PropPicture, draft_frame};
use table_core::registry::TileRect;
use table_core::screens::edit_text;
use table_core::store::save_campaign;
use table_core::viewport::Viewport;

use super::library::{Ctx, Library, Opened, SCREEN_LAYER, Screen};
use super::{Table, ui_font};
use crate::textures::Pack;

#[derive(Default)]
enum FrameInput {
    #[default]
    Free,
    Panel,
    /// The panel closed and the editor tools can handle the same click.
    EditorTools,
}

#[derive(Default)]
pub(super) struct ScenePanel {
    open: bool,
    body_page: usize,
    search_focused: bool,
    input: FrameInput,
    search: String,
    scroll: usize,
    dragging: Option<CampaignSceneId>,
    pub selection: SceneSelection,
    pub error: Option<String>,
}

impl ScenePanel {
    pub(super) fn layout(&self, w: f32, h: f32, live: bool, preview: bool) -> PanelLayout {
        PanelLayout::with_page(
            w,
            h,
            live.then(|| super::gm_bar::bars_bottom(w)),
            preview,
            self.body_page,
        )
    }

    pub(super) const fn consumed(&self) -> bool {
        !matches!(self.input, FrameInput::Free)
    }

    pub(super) const fn editor_click(&self) -> bool {
        matches!(self.input, FrameInput::EditorTools)
    }

    pub(super) const fn is_open(&self) -> bool {
        self.open
    }

    pub(super) const fn captures_input(&self) -> bool {
        self.open || self.consumed()
    }
}

pub(super) fn select(library: &mut Library, id: CampaignSceneId) {
    let Some((_, campaign)) = library.current_campaign() else {
        return;
    };
    let mut selection = SceneSelection::default();
    if selection.select(campaign, id) {
        library.scene_panel.selection = selection;
        library.scene_panel.error = None;
    }
}

fn eligible(screen: Screen, library: &Library) -> bool {
    library.dialog.is_none()
        && library.menu.is_none()
        && library.handouts.preparing.is_none()
        && library.current_campaign().is_some()
        && (screen == Screen::Campaign
            || (screen == Screen::Edit && matches!(library.open, Some(Opened::Campaign { .. }))))
}

fn active(library: &Library) -> Tab {
    if library.audio_panel.is_some() {
        Tab::Audio
    } else if library.handouts.panel.is_some() {
        Tab::Handouts
    } else {
        Tab::Scenes
    }
}

pub(super) fn layout(w: f32, h: f32, live: bool, preview: bool) -> PanelLayout {
    PanelLayout::new(w, h, live.then(|| super::gm_bar::bars_bottom(w)), preview)
}

fn switch(library: &mut Library, tab: Option<Tab>, live: bool) {
    let Some((file, _)) = library.current_campaign() else {
        return;
    };
    let file = file.clone();
    library.menu = None;
    library.scene_panel = ScenePanel {
        input: FrameInput::Panel,
        ..default()
    };
    library.audio_panel = None;
    library.handouts.panel = None;
    match tab {
        Some(Tab::Scenes) => library.scene_panel.open = live,
        Some(Tab::Audio) => {
            library.audio_panel = Some(match (&library.open, live) {
                (Some(Opened::Campaign { id, .. }), true) => super::audio::Panel::live(file, *id),
                _ => super::audio::Panel::new(file, None),
            });
        }
        Some(Tab::Handouts) if live => super::handouts::open_for_scene(library, false),
        Some(Tab::Handouts) => {
            library.handouts.panel = Some(super::handouts::Panel::new(
                file,
                super::handouts::Mode::Registry,
            ));
        }
        None => {}
    }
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
    shortcuts: Res<ButtonInput<KeyCode>>,
    mut library: ResMut<Library>,
    mut screen: ResMut<Screen>,
    mut table: Option<ResMut<Table>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut audio_preview: NonSendMut<super::audio::Preview>,
    mut menu: Option<ResMut<super::gm_menu::GmMenu>>,
    mut keys: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    time: Res<Time>,
) {
    let panel = &mut library.bypass_change_detection().scene_panel;
    panel.input = FrameInput::Free;
    if !eligible(*screen, &library) {
        if !matches!(*screen, Screen::Campaign | Screen::Edit)
            && (library.scene_panel.open
                || library.scene_panel.selection.selected().is_some()
                || !library.scene_panel.search.is_empty())
        {
            library.scene_panel = ScenePanel::default();
        }
        keys.clear();
        wheel.clear();
        return;
    }
    let Ok((entity, window)) = windows.single() else {
        return;
    };
    let live = *screen == Screen::Edit;
    let tab = active(&library);
    let opened = !live || tab != Tab::Scenes || library.scene_panel.open;
    let layout = library.scene_panel.layout(
        window.width(),
        window.height(),
        live,
        library.scene_panel.selection.selected().is_some(),
    );
    let cursor = window.cursor_position();
    if live
        && opened
        && window.focused
        && library.dialog.is_none()
        && shortcuts.just_pressed(KeyCode::Escape)
        && let Some(menu) = menu.as_deref_mut()
        && menu.floor_popup
    {
        menu.close();
        library.bypass_change_detection().scene_panel.input = FrameInput::Panel;
        keys.clear();
        wheel.clear();
        return;
    }
    if live
        && opened
        && window.focused
        && !screen.is_changed()
        && super::input::ctrl_active(&shortcuts)
        && shortcuts.just_pressed(KeyCode::KeyK)
        && library.dialog.is_none()
        && !library
            .audio_panel
            .as_ref()
            .is_some_and(super::audio::Panel::importing)
        && !library
            .handouts
            .panel
            .as_ref()
            .is_some_and(super::handouts::Panel::importing)
    {
        if tab == Tab::Audio {
            audio_preview.stop();
        }
        switch(&mut library, None, true);
        library.scene_panel.input = FrameInput::EditorTools;
        keys.clear();
        wheel.clear();
        return;
    }
    if live
        && opened
        && !screen.is_changed()
        && window.focused
        && let (Some(at), Some(table), Some(menu)) =
            (cursor, table.as_deref_mut(), menu.as_deref_mut())
        && !table.session.showing_image
        && library.dialog.is_none()
    {
        let left = mouse.just_pressed(MouseButton::Left);
        let right = mouse.just_pressed(MouseButton::Right);
        let button =
            table_core::layout::floor_command_at(window.width(), window.height(), at.x, at.y);
        if (left || right) && (button.is_some() || menu.floor_popup) {
            if button == Some(table_core::menu::Command::CycleFloor) {
                if menu.floor_popup && left {
                    menu.close();
                } else {
                    menu.open_floor_popup(&table.session.scene, right, window);
                }
            } else if let Some(command) = button {
                menu.close();
                if left {
                    table.session.apply(None, command);
                }
            } else if left {
                menu.select_floor_entry(table, window, at);
            }
            mouse.reset(if left {
                MouseButton::Left
            } else {
                MouseButton::Right
            });
            library.bypass_change_detection().scene_panel.input = FrameInput::Panel;
            keys.clear();
            wheel.clear();
            return;
        }
    }
    if !screen.is_changed()
        && window.focused
        && mouse.just_pressed(MouseButton::Left)
        && let Some(at) = cursor
    {
        let navigation = layout.navigation(live, opened.then_some(tab), at.x, at.y);
        let editor_click = navigation.is_none()
            && live
            && opened
            && table.as_ref().is_some_and(|t| {
                !t.session.showing_image
                    && super::editor_layout(window).takes_editor_focus(at.x, at.y, &t.session.tools)
            });
        if let Some(action) = navigation.or(editor_click.then_some(PanelAction::Close)) {
            let leaves = matches!(action, PanelAction::Close)
                || matches!(action,PanelAction::Open(target) if target!=tab);
            let importing = library
                .audio_panel
                .as_ref()
                .is_some_and(super::audio::Panel::importing)
                || library
                    .handouts
                    .panel
                    .as_ref()
                    .is_some_and(super::handouts::Panel::importing);
            if leaves && importing {
                mouse.reset(MouseButton::Left);
                return;
            }
            if tab == Tab::Audio && (leaves || action == PanelAction::LiveAudio) {
                audio_preview.stop();
            }
            match action {
                PanelAction::BodyPage(page) => library.scene_panel.body_page = page,
                PanelAction::Close => switch(&mut library, None, live),
                PanelAction::Open(target) if target != tab || !opened => {
                    switch(&mut library, Some(target), live);
                }
                PanelAction::Open(_) => {}
                PanelAction::LiveAudio => {
                    library.scene_panel.body_page = 0;
                    if let Some(panel) = &mut library.audio_panel {
                        panel.show_live();
                    } else {
                        switch(&mut library, Some(Tab::Audio), true);
                    }
                }
            }
            if editor_click {
                library.scene_panel.input = FrameInput::EditorTools;
            } else {
                mouse.reset(MouseButton::Left);
            }
            keys.clear();
            wheel.clear();
            return;
        }
    }
    if !opened || tab != Tab::Scenes {
        keys.clear();
        wheel.clear();
        return;
    }
    let over_preview = |at: Vec2| {
        library.scene_panel.selection.selected().is_some()
            && [
                layout.preview.frame,
                layout.preview.close,
                layout.preview.show,
                layout.preview_title(),
            ]
            .into_iter()
            .any(|r| hit(r, at))
    };
    let over_preview = cursor.is_some_and(over_preview);
    let over_list = cursor.is_some_and(|at| hit(layout.bounds, at));
    if !live && mouse.just_pressed(MouseButton::Left) {
        library.scene_panel.search_focused = cursor.is_some_and(|at| hit(layout.search, at));
    }
    let input_for_list = live || library.scene_panel.search_focused;
    let mut consumed = live
        || ((over_list || over_preview)
            && (mouse.just_pressed(MouseButton::Left)
                || mouse.just_pressed(MouseButton::Right)
                || !wheel.is_empty()));

    for key in keys.read() {
        if key.window != entity || key.state != ButtonState::Pressed {
            continue;
        }
        if !input_for_list
            && (key.key_code != KeyCode::Escape
                || library.scene_panel.selection.selected().is_none())
        {
            continue;
        }
        consumed = true;
        let panel = &mut library.scene_panel;
        if key.key_code == KeyCode::Escape {
            if panel.selection.selected().is_some() {
                panel.selection.cancel();
                panel.error = None;
            } else {
                panel.open = false;
                panel.search_focused = false;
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
    if consumed {
        library.bypass_change_detection().scene_panel.input = FrameInput::Panel;
    }
    let scroll: f32 = wheel
        .read()
        .filter(|event| event.window == entity)
        .map(|event| event.y)
        .sum();
    if (live && !library.scene_panel.open) || !window.focused {
        if library.scene_panel.dragging.is_some() {
            library.scene_panel.dragging = None;
        }
        return;
    }
    let dropping = library.scene_panel.dragging.is_some() && !mouse.pressed(MouseButton::Left);
    if scroll == 0.0 && !dropping && !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(at) = cursor
        .filter(|p| over_preview || (hit(layout.bounds, *p) && layout.body.contains(p.x, p.y)))
    else {
        if library.scene_panel.dragging.is_some() && !mouse.pressed(MouseButton::Left) {
            library.scene_panel.dragging = None;
        }
        return;
    };
    let Some((_, campaign)) = library.current_campaign() else {
        return;
    };
    let list = rows(campaign, &library.scene_panel.search);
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
    let body_hit = |rect| layout.body.contains_rect(rect) && hit(rect, at);
    let hovered = list
        .iter()
        .skip(start)
        .take(layout.rows)
        .enumerate()
        .find_map(|(i, row)| {
            let (rect, drag, action) = layout.row(i);
            body_hit(rect).then_some((*row, hit(drag, at), hit(action, at)))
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
    if body_hit(layout.clear) {
        clear_search(&mut library.scene_panel);
    } else if body_hit(layout.previous) {
        if let Some(id) = previous {
            select(&mut library, id);
        }
    } else if library.scene_panel.selection.selected().is_some() && hit(layout.preview.show, at) {
        if super::library_actions::show_campaign_scene(
            &mut Ctx {
                library: &mut library,
                table: table.as_deref_mut(),
                screen: &mut screen,
            },
            time.elapsed_secs_f64(),
        ) {
            library.scene_panel = ScenePanel {
                input: FrameInput::Panel,
                ..default()
            };
        }
    } else if library.scene_panel.selection.selected().is_some() && hit(layout.preview.close, at) {
        // The minimap becomes visible behind this control in the same update.
        mouse.reset(MouseButton::Left);
        library.scene_panel.selection.cancel();
        library.scene_panel.error = None;
    } else {
        match hovered {
            Some((Row::NoMatches, _, _)) => clear_search(&mut library.scene_panel),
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
    if live && !library.scene_panel.open {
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

/// Logical width available to the single-line label inside its control.
#[derive(Component)]
pub(super) enum LabelWidth {
    KeepStart(f32),
    KeepEnd(f32),
}

impl LabelWidth {
    fn clip(&self, layout: &mut TextLayoutInfo) {
        let pixels = match *self {
            Self::KeepStart(width) | Self::KeepEnd(width) => width * layout.scale_factor,
        };
        let offset = match self {
            Self::KeepStart(_) => 0.0,
            Self::KeepEnd(_) => {
                let right = layout.glyphs.iter().fold(layout.size.x, |right, glyph| {
                    right.max(glyph.position.x + glyph.atlas_info.rect.width() / 2.0)
                });
                (right - pixels).max(0.0)
            }
        };
        layout.glyphs.retain_mut(|glyph| {
            glyph.position.x -= offset;
            let half = glyph.atlas_info.rect.width() / 2.0;
            (offset <= 0.0 || glyph.position.x >= half) && glyph.position.x + half <= pixels
        });
        layout.size.x = layout.size.x.min(pixels);
    }
}

/// The font system knows each glyph's actual advance and raster bounds, including
/// fallback fonts and display scaling. Trim after shaping and before sprite extraction.
pub(super) fn clip_labels(
    mut labels: Query<(&LabelWidth, &mut TextLayoutInfo), Changed<TextLayoutInfo>>,
) {
    for (width, mut layout) in &mut labels {
        width.clip(&mut layout);
    }
}

struct PanelPen<'w, 's, 'a> {
    commands: &'a mut Commands<'w, 's>,
    center: Vec2,
    clip: Option<TileRect>,
}

impl PanelPen<'_, '_, '_> {
    fn sprite(&mut self, sprite: Sprite, r: TileRect, z: f32) {
        if self.clip.is_some_and(|clip| !clip.contains_rect(r)) {
            return;
        }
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
        if self.clip.is_some_and(|clip| !clip.contains_rect(r)) {
            return;
        }
        let x = if centered { r.x + r.w / 2.0 } else { r.x + 8.0 };
        self.commands.spawn((
            ScenePanelPart,
            Text2d::new(label.lines().next().unwrap_or_default()),
            LabelWidth::KeepStart((r.w - if centered { 8.0 } else { 16.0 }).max(1.0)),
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
    let live = *screen == Screen::Edit;
    let layout = panel.layout(size.x, size.y, live, selection.selected().is_some());
    let mut pen = PanelPen {
        commands: &mut commands,
        center: size / 2.0,
        clip: None,
    };
    let tab = active(&library);
    let opened = !live || panel.open || tab != Tab::Scenes;
    if live {
        pen.button(
            layout.tab,
            crate::tr!("Сцены", "Scenes"),
            if live && opened && tab == Tab::Scenes {
                ACTIVE
            } else {
                BUTTON
            },
        );
        let (label, playing) = super::audio::live_label(&library);
        pen.button(
            layout.audio,
            &label,
            if playing || tab == Tab::Audio {
                ACTIVE
            } else {
                BUTTON
            },
        );
    }
    if live && !opened {
        cache.frame = None;
        return;
    }
    if opened && tab == Tab::Scenes {
        pen.rect(layout.bounds, BACK, 80.0);
    }
    if live {
        let header = TileRect {
            h: 76.0,
            ..layout.bounds
        };
        pen.rect(header, BACK, 81.0);
        pen.text(
            TileRect { h: 34.0, ..header },
            crate::tr!("Кампания", "Campaign"),
            18.0,
            TEXT,
            false,
        );
        pen.button(layout.close, "×", BUTTON);
    }
    for ((rect, item), label) in layout
        .tabs
        .into_iter()
        .zip([Tab::Scenes, Tab::Handouts, Tab::Audio])
        .zip([
            crate::tr!("Сцены", "Scenes"),
            crate::tr!("Раздаточные материалы", "Handouts"),
            crate::tr!("Аудио", "Audio"),
        ])
    {
        pen.button(rect, label, if item == tab { ACTIVE } else { BUTTON });
    }
    if opened {
        if layout.page > 0 {
            pen.button(layout.page_up, "↑", BUTTON);
        }
        if layout.page < layout.last_page {
            pen.button(layout.page_down, "↓", BUTTON);
        }
    }
    if !opened || tab != Tab::Scenes {
        cache.frame = None;
        return;
    }
    let header = |y| TileRect {
        x: layout.previous.x,
        y,
        w: layout.previous.w,
        h: 26.0,
    };

    pen.clip = Some(layout.body);
    let on_table = if *screen == Screen::Edit && !table.session.curtain.is_closed() {
        table.session.scene.name.as_str()
    } else {
        "—"
    };
    pen.text(
        header(layout.content.y),
        &crate::tr_format!("На столе: {on_table}", "On the table: {on_table}"),
        15.0,
        MUTED,
        false,
    );
    pen.rect(layout.search, BUTTON, 82.0);
    let search = panel.search.as_str();
    pen.text(
        layout.search,
        if search.is_empty() {
            crate::tr!(
                "Найти локацию в кампании",
                "Find a location in the campaign"
            )
        } else {
            search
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

    let list = rows(campaign, &panel.search);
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
            Row::All => pen.text(
                rect,
                crate::tr!("Все локации", "All locations"),
                16.0,
                TEXT,
                false,
            ),
            Row::NoLocations => pen.text(
                rect,
                crate::tr!(
                    "В кампании пока нет локаций",
                    "No locations in this campaign yet"
                ),
                15.0,
                MUTED,
                false,
            ),
            Row::NoMatches => pen.button(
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
                let (title, marker) = layout.row_labels(i, reorder, today);
                pen.text(title, name, 15.0, TEXT, false);
                if let Some(marker) = marker {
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
        pen.clip = None;
        let preview = layout.preview;
        pen.rect(
            TileRect {
                y: preview.close.y,
                h: preview.close.h,
                ..preview.frame
            },
            BACK,
            81.0,
        );
        pen.text(layout.preview_title(), &scene.name, 15.0, TEXT, false);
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
            header(layout.bounds.y + layout.bounds.h - 26.0),
            &super::library_draw::clip(error, 49),
            13.0,
            Color::srgb(1.0, 0.66, 0.57),
            false,
        );
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph};

    #[test]
    fn only_whole_glyphs_in_the_control_draw_at_high_dpi() {
        let glyph = |right: f32| PositionedGlyph {
            position: Vec2::new(right - 10.0, 10.0),
            atlas_info: GlyphAtlasInfo {
                texture: default(),
                rect: Rect::from_corners(Vec2::ZERO, Vec2::splat(20.0)),
                offset: Vec2::ZERO,
                is_alpha_mask: true,
            },
            section_index: 0,
            line_index: 0,
        };
        let mut text = TextLayoutInfo {
            scale_factor: 2.0,
            size: Vec2::new(80.0, 20.0),
            glyphs: vec![glyph(20.0), glyph(42.0), glyph(61.0)],
            ..default()
        };
        LabelWidth::KeepStart(100.0).clip(&mut text);
        assert_eq!(text.glyphs.len(), 3);
        assert_eq!(text.size, Vec2::new(80.0, 20.0));
        LabelWidth::KeepStart(25.0).clip(&mut text);
        assert_eq!(text.glyphs.len(), 2);
        assert_eq!(text.size, Vec2::new(50.0, 20.0));
        // A short label can have a negative left bearing inside the field's padding.
        text.glyphs[0].position.x -= 1.0;
        LabelWidth::KeepEnd(25.0).clip(&mut text);
        assert_eq!(text.glyphs.len(), 2);
    }
}

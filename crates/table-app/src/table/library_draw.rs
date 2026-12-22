//! Draws the start menu, the registry and the campaign screens in the GM window, and a
//! dialog over the map, again only when what they show changed.

mod generator;
use table_core::campaign_settings::{Action, Tab};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::text::{Justify, LineBreak, TextBounds};
use bevy::window::PrimaryWindow;
use table_core::light::{LightLevel, compute_lightmap};
use table_core::logo::start_logo;
use table_core::preferences::{Language, SettingButton, settings_gear, settings_layout};
use table_core::preview::preview;
use table_core::registry::{
    TileRect,
    organizer::{self, Control},
};
use table_core::render::{Palette, View, cell_colors};
use table_core::scene::Scene;
use table_core::screens::{
    MARGIN, campaign_caption_centers, search_rect, start_buttons, tiles_below_header, title_left,
};
use table_core::screens::{SceneField, new_scene_fields};

use super::library::{
    Dialog, Hover, Library, NewScene, Page, SCREEN_LAYER, Screen, page, theme_names,
};
use super::logo::Logo;
use super::settings::{Displays, Settings};
use super::ui_font;
use crate::textures::Pack;

pub(super) const BACK: Color = Color::srgb(0.03, 0.03, 0.04);
const PANEL: Color = Color::srgb(0.11, 0.1, 0.09);
const BUTTON: Color = Color::srgb(0.17, 0.155, 0.135);
const HOVER: Color = Color::srgb(0.27, 0.22, 0.15);
const ACCENT: Color = Color::srgb(0.55, 0.4, 0.17);
pub(super) const TEXT: Color = Color::srgb(0.93, 0.91, 0.86);
pub(super) const DIM: Color = Color::srgb(0.62, 0.6, 0.55);
const NOTICE_HEIGHT: f32 = 30.0;
const GREYED: Color = Color::srgb(0.38, 0.37, 0.35);
const SHADE: Color = Color::srgba(0.0, 0.0, 0.0, 0.6);
/// Height of a tile's picture; the name and tags go under it.
const PREVIEW_HEIGHT: f32 = 150.0;

/// A piece of the drawn screen.
#[derive(Component)]
pub(super) struct ScreenPart;

/// Window pixels, top-left origin, to the GM camera's world: origin in the middle, y up.
pub(super) struct Pen<'w, 's, 'a> {
    commands: &'a mut Commands<'w, 's>,
    pub(super) width: f32,
    pub(super) height: f32,
    /// Depth of the text drawn next: over its own backs, under what lies above them.
    z: f32,
    pub(super) clip: Option<TileRect>,
}

impl Pen<'_, '_, '_> {
    fn at(&self, x: f32, y: f32, z: f32) -> Transform {
        Transform::from_xyz(x - self.width / 2.0, self.height / 2.0 - y, z)
    }

    pub(super) fn rect(&mut self, r: TileRect, color: Color, z: f32) {
        let at = self.at(r.x + r.w / 2.0, r.y + r.h / 2.0, z);
        self.commands.spawn((
            ScreenPart,
            Sprite::from_color(color, Vec2::new(r.w, r.h)),
            at,
            RenderLayers::layer(SCREEN_LAYER),
        ));
    }

    pub(super) fn text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        anchor: Anchor,
    ) {
        if self
            .clip
            .is_some_and(|v| y - size / 2.0 < v.y || y + size / 2.0 > v.y + v.h)
        {
            return;
        }
        let at = self.at(x, y, self.z);
        self.commands.spawn((
            ScreenPart,
            Text2d::new(text.to_owned()),
            ui_font(size),
            TextColor(color),
            anchor,
            at,
            RenderLayers::layer(SCREEN_LAYER),
        ));
    }

    pub(super) fn image(&mut self, image: Handle<Image>, r: TileRect, z: f32) {
        if self.clip.is_some_and(|v| !v.contains_rect(r)) {
            return;
        }
        let at = self.at(r.x + r.w / 2.0, r.y + r.h / 2.0, z);
        self.commands.spawn((
            ScreenPart,
            Sprite {
                image,
                custom_size: Some(Vec2::new(r.w, r.h)),
                ..default()
            },
            at,
            RenderLayers::layer(SCREEN_LAYER),
        ));
    }

    /// A button: its back, lit when the mouse is over it, and the label in the middle.
    pub(super) fn button(&mut self, r: TileRect, label: &str, lit: bool) {
        self.rect(r, if lit { HOVER } else { BUTTON }, self.z - 1.0);
        self.text(
            label,
            r.x + r.w / 2.0,
            r.y + r.h / 2.0,
            15.0,
            TEXT,
            Anchor::CENTER,
        );
    }

    fn sort_button(&mut self, r: TileRect, label: &str, lit: bool) {
        self.rect(r, if lit { HOVER } else { BUTTON }, self.z - 1.0);
        let center = self.at(r.x + r.w / 2.0, r.y + r.h / 2.0, self.z);
        self.commands.spawn((
            ScreenPart,
            Text2d::new(label),
            ui_font(15.0),
            TextColor(TEXT),
            TextLayout::new(Justify::Center, LineBreak::WordBoundary),
            TextBounds::new_horizontal(r.w - 8.0),
            Anchor::CENTER,
            center,
            RenderLayers::layer(SCREEN_LAYER),
        ));
    }
}

/// At most `n` letters, with an ellipsis when cut.
pub(super) fn clip(text: &str, n: usize) -> String {
    if text.chars().count() <= n {
        text.to_owned()
    } else {
        let mut cut: String = text.chars().take(n.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

/// Shortens a panel label using its available width and the UI font size.
pub(super) fn fitted_label(text: &str, width: f32, font_size: f32) -> String {
    let room = (width - 12.0).max(0.0);
    let mut used = 0.0;
    let mut before_ellipsis = 0;
    for (i, ch) in text.char_indices() {
        // Use extra room for uppercase Cyrillic, wide Latin letters and fallback fonts.
        let em = match ch {
            ' ' | '.' | ',' | ':' | 'i' | 'l' => 0.43,
            'W' | 'M' | 'm' | 'w' | 'ж' | 'ш' | 'щ' | 'ы' | 'ю' | 'ф' => 1.0,
            'а'..='я' | 'ё' | 'a'..='z' | '0'..='9' => 0.72,
            _ => 1.12,
        };
        if used + font_size <= room {
            before_ellipsis = i;
        }
        used += em * font_size;
        if ch.is_control() || used > room {
            return if room >= font_size {
                format!("{}…", &text[..before_ellipsis])
            } else {
                String::new()
            };
        }
    }
    text.to_owned()
}

/// The picture of a scene: its textures shrunk, or plain colours without a pack.
pub(super) fn make_preview(scene: &Scene, pack: Option<&Pack>) -> Image {
    let light = compute_lightmap(scene, LightLevel::Bright, &[]);
    let flat = cell_colors(scene, &light, &Palette::default(), View::Gm);
    let picture = preview(scene, &flat, |pos, cell| {
        pack.and_then(|p| {
            p.minis
                .get(&p.def.material_for(cell).id)?
                .at(pos, p.def.cell_px)
        })
    });
    preview_image(picture)
}

pub(super) fn make_minimap(scene: &Scene, pack: Option<&Pack>) -> Image {
    let picture = table_core::preview::minimap_frame(
        scene,
        |pos, cell| {
            let pack = pack?;
            pack.minis
                .get(&pack.def.material_for(cell).id)?
                .at(pos, pack.def.cell_px)
        },
        |id| {
            let art = pack?.prop_previews.get(id)?;
            Some(table_core::preview::PropPicture {
                width: art.width,
                height: art.height,
                rgba: &art.pixels,
            })
        },
    );
    preview_image(picture)
}

pub(super) fn preview_image(picture: table_core::preview::Picture) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: picture.width.max(1),
            height: picture.height.max(1),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        picture.pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.label = Some("dnd_scene_preview");
    image.sampler = ImageSampler::linear();
    image
}

/// Redraws the screen when the registry, the screen, the window or the pack changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_screens(
    mut commands: Commands,
    screen: Res<Screen>,
    library: Option<ResMut<Library>>,
    pack: Option<Res<Pack>>,
    logo: Option<Res<Logo>>,
    mut images: ResMut<Assets<Image>>,
    updater: Res<crate::updater::Updater>,
    settings: Res<Settings>,
    displays: Res<Displays>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    old: Query<Entity, With<ScreenPart>>,
    mut drawn_for: Local<Option<(u32, u32)>>,
    mut thumbnails: Local<super::handouts::Thumbnails>,
    mut shared: ResMut<super::image_board::SharedPictures>,
    table: Option<Res<super::Table>>,
) {
    let (Some(mut library), Ok(window)) = (library, gm_windows.single()) else {
        return;
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let size = (window.width() as u32, window.height() as u32);
    let fresh = library.is_changed()
        || screen.is_changed()
        || (*screen == Screen::Start && (settings.is_changed() || updater.is_changed()))
        || (settings.open && displays.is_changed())
        || pack.as_ref().is_some_and(Res::is_changed)
        || logo.as_ref().is_some_and(Res::is_changed)
        || *drawn_for != Some(size);
    if !fresh {
        return;
    }
    *drawn_for = Some(size);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let mut pen = Pen {
        commands: &mut commands,
        width: window.width(),
        height: window.height(),
        z: 12.0,
        clip: None,
    };
    if *screen == Screen::Campaign
        && (library.audio_panel.is_some() || library.handouts.panel.is_some())
        && let Some((_, campaign)) = library.current_campaign()
    {
        pen.text(
            &clip(&campaign.name, 52),
            MARGIN,
            MARGIN + 20.0,
            24.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
    }
    if let Some(panel) = &library.handouts.panel {
        pen.z = 40.0;
        panel.draw(
            &mut pen,
            &library,
            &mut images,
            &mut thumbnails,
            &mut shared,
        );
        return;
    }
    if !matches!(library.dialog, Some(Dialog::CampaignSettings(_))) {
        thumbnails.preview_closed();
    }
    if let Some(panel) = &library.audio_panel {
        pen.z = 40.0;
        panel.draw(&mut pen, &library, window.cursor_position());
        return;
    }
    match *screen {
        Screen::Start if settings.open => draw_settings(&mut pen, &settings, &displays, &library),
        Screen::Start => draw_start(&mut pen, &library, logo.as_deref(), &updater),
        // Over the map only a dialog is drawn.
        Screen::Edit => {
            draw_dialog(&mut pen, &library);
            if let (Some(Dialog::FloorPreview), Some(table)) = (&library.dialog, table.as_deref()) {
                draw_floor_preview(&mut pen, &table.session, pack.as_deref(), &mut images);
            }
        }
        _ => {
            let themes = theme_names(pack.as_deref());
            let made = {
                let page = page(&library, *screen, pen.width, &themes);
                draw_page(
                    &mut pen,
                    &library,
                    &page,
                    *screen,
                    pack.as_deref(),
                    &mut images,
                )
            };
            // Not a change to redraw for: the pictures are drawn already.
            library.bypass_change_detection().previews.extend(made);
            draw_campaign_settings(
                &mut pen,
                &library,
                logo.as_deref(),
                &mut thumbnails,
                &mut images,
                &mut shared,
            );
            if let (Some(state), Some(pack)) = (&library.generator, pack.as_deref()) {
                generator::draw(&mut pen, state, pack, &mut images);
            }
        }
    }
}

fn draw_start(
    pen: &mut Pen,
    library: &Library,
    logo: Option<&Logo>,
    updater: &crate::updater::Updater,
) {
    let buttons = start_buttons(pen.width, pen.height);
    let top = buttons[0].1.y;
    let middle = pen.width / 2.0;
    if let Some(logo) = logo {
        let r = start_logo(pen.width, pen.height, logo.size);
        if r.h >= 1.0 {
            pen.image(logo.image.clone(), r, 11.0);
        }
    } else {
        pen.text(
            "D&D Table Master",
            middle,
            top - 90.0,
            40.0,
            TEXT,
            Anchor::CENTER,
        );
    }
    pen.text(
        crate::tr!("С чего начнём?", "Where shall we start?"),
        middle,
        top - 24.0,
        16.0,
        DIM,
        Anchor::CENTER,
    );
    for (item, r) in buttons {
        let lit = library.hover == Some(Hover::Start(item));
        pen.rect(r, if lit { HOVER } else { BUTTON }, 11.0);
        let x = r.x + 24.0;
        pen.text(item.label(), x, r.y + 26.0, 21.0, TEXT, Anchor::CENTER_LEFT);
        pen.text(item.note(), x, r.y + 51.0, 13.0, DIM, Anchor::CENTER_LEFT);
        pen.rect(TileRect { w: 4.0, ..r }, ACCENT, 11.5);
    }
    let gear = settings_gear(pen.width);
    pen.rect(gear, BUTTON, 11.0);
    pen.text(
        "⚙",
        gear.x + gear.w / 2.0,
        gear.y + gear.h / 2.0,
        29.0,
        TEXT,
        Anchor::CENTER,
    );
    let bottom = if library.notice.is_some() {
        NOTICE_HEIGHT
    } else {
        MARGIN
    };
    pen.text(
        crate::tr!(
            concat!("Версия ", env!("DND_RELEASE_TAG")),
            concat!("Version ", env!("DND_RELEASE_TAG"))
        ),
        MARGIN,
        pen.height - bottom,
        14.0,
        DIM,
        Anchor::BOTTOM_LEFT,
    );
    draw_update(pen, updater);
    draw_notice(pen, library);
}

fn draw_update(pen: &mut Pen, updater: &crate::updater::Updater) {
    if updater.status.label.is_empty() {
        return;
    }
    let panel = table_core::screens::update_card(pen.width, pen.height);
    pen.rect(panel, PANEL, pen.z - 2.0);
    let x = panel.x + 12.0;
    if updater.failed {
        let retry = table_core::screens::update_retry(pen.width, pen.height);
        pen.text(
            crate::tr!("Ошибка обновления", "Update failed"),
            x,
            panel.y + 14.0,
            15.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
        let mut detail = updater.status.label.chars().take_while(|c| !c.is_control());
        // Reserve room for the retry button even at the minimum GM window size.
        let detail_limit = if panel.w < 350.0 { 13 } else { 18 };
        let mut short = detail.by_ref().take(detail_limit).collect::<String>();
        if detail.next().is_some() {
            short.push('…');
        }
        pen.text(&short, x, panel.y + 32.0, 12.0, DIM, Anchor::CENTER_LEFT);
        pen.button(retry, crate::tr!("Повторить", "Retry"), false);
    } else {
        pen.text(
            &updater.status.label,
            x,
            panel.y + 16.0,
            15.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
        if let Some(percent) = updater.status.percent {
            pen.text(
                crate::tr!(
                    "Автоперезапуск после проверки — в главном меню.",
                    "After verification, restart waits for the main menu."
                ),
                x,
                panel.y + 50.0,
                12.0,
                DIM,
                Anchor::CENTER_LEFT,
            );
            let track = TileRect {
                x,
                y: panel.y + 32.0,
                w: panel.w - 24.0,
                h: 5.0,
            };
            pen.rect(track, BUTTON, 11.4);
            if percent > 0 {
                pen.rect(
                    TileRect {
                        w: track.w * f32::from(percent) / 100.0,
                        ..track
                    },
                    ACCENT,
                    11.5,
                );
            }
        }
    }
}

#[allow(
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn draw_settings(pen: &mut Pen, settings: &Settings, displays: &Displays, library: &Library) {
    let layout = settings_layout(pen.width, pen.height, displays.ids.len(), settings.page);
    let left = layout.left;
    let right = pen.width - left;
    let preferences = &settings.preferences;
    let assignment = displays.assignment(preferences);
    let mut text =
        |label: &str, x, y, size, color, anchor| pen.text(label, x, y, size, color, anchor);
    text(
        crate::tr!("Настройки", "Settings"),
        left,
        38.0,
        28.0,
        TEXT,
        Anchor::CENTER_LEFT,
    );
    text(
        crate::tr!("Язык интерфейса", "Interface language"),
        left,
        80.0,
        16.0,
        DIM,
        Anchor::CENTER_LEFT,
    );
    text(
        crate::tr!("Папка данных", "Data folder"),
        left,
        146.0,
        16.0,
        DIM,
        Anchor::CENTER_LEFT,
    );
    let path = settings.data_dir().to_string_lossy();
    let limit = ((right - left) / 8.0) as usize;
    let path_text = if path.chars().count() > limit {
        let left: String = path.chars().take(limit / 2).collect();
        let right: String = path
            .chars()
            .skip(path.chars().count() - limit / 2 + 1)
            .collect();
        format!("{left}…{right}")
    } else {
        path.into_owned()
    };
    text(&path_text, left, 170.0, 14.0, TEXT, Anchor::CENTER_LEFT);
    text(
        crate::tr!(
            "Смена папки открывает другую библиотеку. Файлы остаются на месте.",
            "Switching folders opens another library. Existing files stay where they are."
        ),
        left,
        236.0,
        12.0,
        DIM,
        Anchor::CENTER_LEFT,
    );
    text(
        crate::tr!("Экраны", "Displays"),
        left,
        264.0,
        17.0,
        TEXT,
        Anchor::CENTER_LEFT,
    );
    text(
        crate::tr!("Мастер", "GM"),
        right - 158.0,
        264.0,
        14.0,
        DIM,
        Anchor::CENTER,
    );
    text(
        crate::tr!("Игроки", "Players"),
        right - 50.0,
        264.0,
        14.0,
        DIM,
        Anchor::CENTER,
    );

    for (row, (index, display)) in displays
        .ids
        .iter()
        .enumerate()
        .skip(layout.first)
        .take(layout.rows)
        .enumerate()
    {
        let name = if display.name.is_empty() {
            crate::tr!("Монитор", "Display")
        } else {
            &display.name
        };
        let number = index + 1;
        let [width, height] = display.size;
        let [x, y] = display.position;
        let letters = ((right - left - 220.0) / 7.0) as usize;
        let center = 332.0 + row as f32 * 38.0;
        text(
            &clip(&format!("{number}. {name}"), letters),
            left,
            center - 7.0,
            13.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
        text(
            &format!("{width}×{height} · {x}, {y}"),
            left,
            center + 8.0,
            11.0,
            DIM,
            Anchor::CENTER_LEFT,
        );
    }

    let selected = crate::tr!("Выбран", "Selected");
    let select = crate::tr!("Выбрать", "Select");
    let auto = crate::tr!("Авто", "Auto");
    for (action, rect) in layout.buttons {
        let (label, active) = match action {
            SettingButton::Back => (crate::tr!("Назад", "Back"), false),
            SettingButton::Language(Language::Russian) => {
                ("Русский", preferences.language == Language::Russian)
            }
            SettingButton::Language(Language::English) => {
                ("English", preferences.language == Language::English)
            }
            SettingButton::Folder if settings.choosing_folder() => {
                (crate::tr!("Выбор папки…", "Choosing folder…"), false)
            }
            SettingButton::Folder => (crate::tr!("Изменить папку", "Change folder"), false),
            SettingButton::DefaultFolder => {
                (crate::tr!("Папка по умолчанию", "Default folder"), false)
            }
            SettingButton::Gm(None) => (auto, preferences.gm_display.is_none()),
            SettingButton::Table(None) => (auto, preferences.table_display.is_none()),
            SettingButton::Gm(Some(i)) => {
                let active = assignment.is_some_and(|(gm, _)| gm == i);
                (if active { selected } else { select }, active)
            }
            SettingButton::Table(Some(i)) => {
                let active = assignment.is_some_and(|(_, table)| table == i);
                (if active { selected } else { select }, active)
            }
            SettingButton::Previous => (crate::tr!("← Назад", "← Previous"), false),
            SettingButton::Next => (crate::tr!("Дальше →", "Next →"), false),
        };
        pen.button(rect, label, active || settings.hover == Some(action));
    }
    let status = settings
        .message
        .as_deref()
        .or(library.notice.as_deref())
        .or_else(|| match displays.ids.len() {
            0 => Some(crate::tr!("Экраны не найдены", "No displays found")),
            1 => Some(crate::tr!(
                "Один экран: окно игроков откроется в оконном режиме",
                "One display: the player view opens in a window"
            )),
            _ => None,
        });
    if let Some(status) = status {
        pen.text(
            &clip(status, limit + 12),
            left,
            pen.height - 17.0,
            13.0,
            DIM,
            Anchor::CENTER_LEFT,
        );
    }
}

/// A screen of tiles: the tiles, the header over them, then the menu, a dialog and the
/// notice. Returns the pictures it had to make.
fn draw_page(
    pen: &mut Pen,
    library: &Library,
    page: &Page,
    screen: Screen,
    pack: Option<&Pack>,
    images: &mut Assets<Image>,
) -> Vec<(String, Handle<Image>)> {
    let mut made = draw_tiles(
        pen,
        library,
        page,
        super::library::tiles_width(screen, pen.width, pen.height),
        pack,
        images,
    );
    pen.z = 12.0;
    // The header lies over tiles scrolled under it.
    pen.rect(
        TileRect {
            x: 0.0,
            y: 0.0,
            w: pen.width,
            h: page.tile_top(pen.width) - 4.0,
        },
        BACK,
        10.0,
    );
    let title_right = page
        .buttons
        .iter()
        .skip(1)
        .filter(|(_, _, r)| (r.y - MARGIN).abs() < f32::EPSILON)
        .map(|(_, _, r)| r.x)
        .fold(pen.width - MARGIN, f32::min);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let title_limit = if library.picking || screen == Screen::Campaign {
        (((title_right - title_left() - 8.0) / 14.0).max(1.0) as usize).min(40)
    } else {
        40
    };
    if title_right > title_left() + 20. {
        pen.text(
            &clip(&page.title, title_limit),
            title_left(),
            MARGIN + 20.0,
            24.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
    }
    for (button, label, r) in &page.buttons {
        pen.button(*r, label, library.hover == Some(Hover::Button(*button)));
    }
    let mut lines = search_rect(pen.width);
    lines.y += page.header_offset();
    if page
        .actions
        .contains(&table_core::screens::TileAction::Move)
    {
        draw_organization(pen, library, page, lines, pack, images, &mut made);
        lines = organizer::search_field(pen.width, lines);
    }
    if page.search {
        draw_search(pen, library, lines);
    }
    let line_width = if screen == Screen::Campaign {
        super::campaign_panel::layout(pen.width, pen.height, false, false).tabs[0].x - MARGIN - 12.0
    } else {
        lines.w
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let line_limit = (line_width / 7.0) as usize;
    for (line, y) in page.lines.iter().zip(campaign_caption_centers()) {
        pen.text(
            &clip(line, line_limit),
            MARGIN,
            y,
            14.0,
            DIM,
            Anchor::CENTER_LEFT,
        );
    }
    if page.tiles.is_empty() {
        pen.text(
            page.empty,
            pen.width / 2.0,
            page.tile_top(pen.width) + 52.0,
            16.0,
            DIM,
            Anchor::CENTER,
        );
    }
    draw_menu(pen, library, page);
    draw_dialog(pen, library);
    draw_notice(pen, library);
    made
}

#[allow(clippy::too_many_arguments)]
fn draw_organization(
    pen: &mut Pen,
    lib: &Library,
    page: &Page,
    search: TileRect,
    pack: Option<&Pack>,
    images: &mut Assets<Image>,
    made: &mut Vec<(String, Handle<Image>)>,
) {
    if page.resume
        && let Some((file, scene)) = lib.recent_scene()
    {
        let y = search.y - organizer::BANNER;
        pen.rect(
            TileRect {
                x: MARGIN,
                y,
                w: pen.width - 2.0 * MARGIN,
                h: 66.0,
            },
            PANEL,
            11.0,
        );
        let handle = lib
            .previews
            .get(file)
            .or_else(|| made.iter().find(|(k, _)| k == file).map(|(_, h)| h))
            .cloned()
            .unwrap_or_else(|| {
                let h = images.add(make_preview(scene, pack));
                made.push((file.to_owned(), h.clone()));
                h
            });
        pen.image(
            handle,
            TileRect {
                x: MARGIN + 6.0,
                y: y + 5.0,
                w: 84.0,
                h: 56.0,
            },
            12.0,
        );
        pen.text(
            crate::tr!("Последняя открытая сцена", "Last opened scene"),
            MARGIN + 102.0,
            y + 18.0,
            13.0,
            DIM,
            Anchor::CENTER_LEFT,
        );
        pen.text(
            &fitted_label(&scene.name, pen.width - 340.0, 19.0),
            MARGIN + 102.0,
            y + 44.0,
            19.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
    }
    for (c, r) in super::library::organization::controls(lib, page, pen.width, pen.height) {
        let label = c.label(&lib.organization);
        let active = match c {
            Control::All => lib.folder.is_none(),
            Control::Unfiled => lib.folder.as_deref() == Some(""),
            Control::Folder(i) => lib.folder.as_ref() == lib.organization.folders.get(i),
            _ => false,
        };
        pen.z = 14.0;
        let lit = active || c == Control::Resume || lib.hover == Some(Hover::Organizer(c));
        match c {
            Control::Sort | Control::Direction | Control::ByName(_) | Control::Ascending(_) => {
                pen.sort_button(r, label, lit);
            }
            _ => pen.button(r, &fitted_label(label, r.w - 12.0, 15.0), lit),
        }
    }
    if let Some(pos) = lib.drag_position
        && let Some((file, _)) = &lib.tile_press
        && let Some(scene) = lib.scene(file)
    {
        let r = TileRect {
            x: (pos.x + 12.0).min(pen.width - 158.0),
            y: pos.y + 10.0,
            w: 150.0,
            h: 32.0,
        };
        pen.z = 19.0;
        pen.button(r, &fitted_label(&scene.name, r.w - 12.0, 15.0), true);
    }
    pen.z = 14.0;
}

fn draw_search(pen: &mut Pen, library: &Library, r: TileRect) {
    pen.rect(r, PANEL, 11.0);
    let y = r.y + r.h / 2.0;
    if library.search.is_empty() {
        let hint = if r.w < 470.0 {
            crate::tr!(
                "Поиск по названию, #тегу или теме",
                "Search by name, #tag or theme"
            )
        } else {
            crate::tr!(
                "Поиск: название, #тег или тема. Просто начните печатать",
                "Search by name, #tag or theme. Just start typing"
            )
        };
        pen.text(
            &fitted_label(hint, r.w - 24.0, 14.0),
            r.x + 12.0,
            y,
            14.0,
            GREYED,
            Anchor::CENTER_LEFT,
        );
    } else {
        let caret = if library.dialog.is_none() { "|" } else { "" };
        let text = format!("{}{caret}", library.search);
        pen.text(
            &fitted_label(&text, r.w - 24.0, 15.0),
            r.x + 12.0,
            y,
            15.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
    }
}

/// The tiles in view: picture, name and the line about it. Returns the pictures made.
fn draw_tiles(
    pen: &mut Pen,
    library: &Library,
    page: &Page,
    width: f32,
    pack: Option<&Pack>,
    images: &mut Assets<Image>,
) -> Vec<(String, Handle<Image>)> {
    let layout = (if page
        .actions
        .contains(&table_core::screens::TileAction::Move)
    {
        organizer::grid
    } else {
        tiles_below_header
    })(
        width,
        pen.height,
        page.tiles.len(),
        library.scroll,
        page.tile_top(pen.width),
    );
    let mut made = Vec::new();
    pen.z = 3.0;
    for (i, tile) in page.tiles.iter().enumerate() {
        let r = layout.rect(i);
        if r.y + r.h < layout.top - 10.0 || r.y > pen.height {
            continue;
        }
        let lit = library.hover == Some(Hover::Tile(i))
            || library.menu.as_ref().is_some_and(|menu| {
                menu.kind != super::library::MenuKind::Folder && menu.key == tile.key
            });
        pen.rect(r, if lit { HOVER } else { PANEL }, 1.0);
        if tile.marked {
            let mark = TileRect {
                x: r.x,
                y: r.y,
                w: r.w,
                h: 4.0,
            };
            pen.rect(mark, ACCENT, 1.5);
        }
        if let Some(scene) = tile.scene {
            let key = format!("{}{}", page.preview_prefix, tile.key);
            let handle = if let Some(h) = library.previews.get(&key) {
                h.clone()
            } else {
                let h = images.add(make_preview(scene, pack));
                made.push((key, h.clone()));
                h
            };
            // The picture keeps its proportions inside the space at the top of the tile.
            let (box_w, box_h) = (r.w - 16.0, PREVIEW_HEIGHT);
            #[allow(clippy::cast_precision_loss)]
            let (cols, rows) = (
                scene.grid().cols().max(1) as f32,
                scene.grid().rows().max(1) as f32,
            );
            let scale = (box_w / cols).min(box_h / rows);
            let (w, h) = (cols * scale, rows * scale);
            let picture = TileRect {
                x: r.x + 8.0 + (box_w - w) / 2.0,
                y: r.y + 8.0 + (box_h - h) / 2.0,
                w,
                h,
            };
            pen.image(handle, picture, 2.0);
        }
        let name = if tile.marked {
            format!("▶ {}", tile.name)
        } else {
            tile.name.clone()
        };
        let (x, y) = (r.x + 10.0, r.y + PREVIEW_HEIGHT);
        pen.text(
            &clip(&name, 22),
            x,
            y + 24.0,
            15.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
        pen.text(
            &clip(&tile.about, 30),
            x,
            y + 44.0,
            12.0,
            DIM,
            Anchor::CENTER_LEFT,
        );
    }
    made
}

fn draw_menu(pen: &mut Pen, library: &Library, page: &Page) {
    let Some(menu) = &library.menu else {
        return;
    };
    pen.z = 21.0;
    for (item, label, r) in menu.rows(
        &page.actions,
        &library.organization.folders,
        pen.width,
        pen.height,
    ) {
        let lit = library.hover == Some(item);
        pen.rect(r, if lit { HOVER } else { BUTTON }, 20.0);
        pen.text(
            &fitted_label(label, r.w - 12.0, 15.0),
            r.x + 12.0,
            r.y + r.h / 2.0,
            15.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
    }
}

/// The question a dialog asks, what it says under it, and its "yes" button.
fn dialog_words(dialog: &Dialog) -> (String, &'static str, &'static str) {
    match dialog {
        Dialog::RenameFolder { .. } => (
            crate::tr!("Переименовать папку", "Rename folder").into(),
            "",
            crate::tr!("Сохранить", "Save"),
        ),
        Dialog::DeleteFolder { name } => delete_folder_words(name),
        Dialog::NewFolder { .. } => (
            crate::tr!("Новая папка", "New folder").into(),
            "",
            crate::tr!("Создать", "Create"),
        ),
        Dialog::NewScene(_) => (
            crate::tr!("Новая сцена", "New scene").to_owned(),
            "",
            crate::tr!("Создать", "Create"),
        ),
        Dialog::FloorPreview => (
            crate::tr!("Предпросмотр этажа", "Floor preview").to_owned(),
            "",
            crate::tr!("Назад", "Back"),
        ),
        Dialog::FloorValue { action, .. } => {
            (action.title().to_owned(), "", crate::tr!("Готово", "Done"))
        }
        Dialog::DeleteFloor { name, .. } => (
            crate::tr_format!("Удалить этаж «{}»?", "Delete floor “{}”?", name),
            "",
            crate::tr!("Удалить", "Delete"),
        ),
        Dialog::DeleteScene { name, .. } => (
            crate::tr_format!("Удалить «{}»?", "Delete “{}”?", clip(name, 28)),
            crate::tr!(
                "Сцена уйдёт в корзину, вернуть её можно оттуда.",
                "The scene will move to the trash and can be restored."
            ),
            crate::tr!("Удалить", "Delete"),
        ),
        Dialog::DeleteCampaign { name, .. } => (
            crate::tr_format!(
                "Удалить кампанию «{}»?",
                "Delete the “{}” campaign?",
                clip(name, 24)
            ),
            crate::tr!(
                "Файл уйдёт в папку «Кампании\\trash».",
                "The campaign file will move to the trash."
            ),
            crate::tr!("Удалить", "Delete"),
        ),
        Dialog::RemoveCopy { name, .. } => (
            crate::tr_format!(
                "Убрать «{}» из кампании?",
                "Remove “{}” from the campaign?",
                clip(name, 24)
            ),
            crate::tr!(
                "Копию можно восстановить из корзины этой кампании.",
                "You can restore this copy from the campaign trash."
            ),
            crate::tr!("Убрать", "Remove"),
        ),
        Dialog::RenameScene { .. } | Dialog::RenameCopy { .. } | Dialog::RenameCampaign { .. } => (
            crate::tr!("Новое название", "New name").to_owned(),
            "",
            crate::tr!("Готово", "Done"),
        ),
        Dialog::Tags { .. } => (
            crate::tr!("Теги через запятую", "Separate tags with commas").to_owned(),
            "",
            crate::tr!("Готово", "Done"),
        ),
        Dialog::NewCampaign { .. } => (
            crate::tr!("Название кампании", "Campaign name").to_owned(),
            "",
            crate::tr!("Создать", "Create"),
        ),
        Dialog::CampaignSettings(_) => unreachable!(),
        Dialog::StairPosition { feet, .. } => (
            crate::tr_format!("Имя персонажа · {feet} фт", "Character name · {feet} ft"),
            "",
            crate::tr!("Подтвердить", "Confirm"),
        ),
        Dialog::FloorPosition { .. } => (
            crate::tr!("Отметить позицию на этаже", "Mark position on floor").to_owned(),
            "",
            crate::tr!("Готово", "Done"),
        ),
        Dialog::Note { .. } => (
            crate::tr!(
                "Заметка мастера (видна только вам)",
                "GM note (visible only to you)"
            )
            .to_owned(),
            "",
            crate::tr!("Готово", "Done"),
        ),
    }
}

fn delete_folder_words(name: &str) -> (String, &'static str, &'static str) {
    (
        crate::tr_format!("Удалить папку «{}»?", "Delete folder “{}”?", clip(name, 20)),
        crate::tr!(
            "Сцены перейдут в «Без папки».",
            "Scenes will move to Unfiled."
        ),
        crate::tr!("Удалить", "Delete"),
    )
}

fn shade_dialog(pen: &mut Pen) {
    pen.rect(
        TileRect {
            x: 0.,
            y: 0.,
            w: pen.width,
            h: pen.height,
        },
        SHADE,
        30.,
    );
}

fn draw_dialog(pen: &mut Pen, library: &Library) {
    if matches!(library.dialog, Some(Dialog::CampaignSettings(_))) {
        return;
    }
    let Some(dialog) = &library.dialog else {
        return;
    };
    shade_dialog(pen);
    let (r, answers) = dialog.rects(pen.width, pen.height);
    pen.rect(r, PANEL, 31.0);
    pen.z = 33.0;
    let (title, body, yes) = dialog_words(dialog);
    let x = r.x + MARGIN;
    pen.text(&title, x, r.y + 32.0, 19.0, TEXT, Anchor::CENTER_LEFT);
    pen.text(body, x, r.y + 70.0, 14.0, DIM, Anchor::CENTER_LEFT);
    if let Dialog::NewScene(draft) = dialog {
        draw_new_scene_fields(pen, r, draft);
    } else if let Some(text) = dialog.text() {
        let f = TileRect {
            x,
            y: r.y + 58.0,
            w: r.w - 2.0 * MARGIN,
            h: 36.0,
        };
        draw_field(pen, f, text, "", true);
        let hint = if matches!(dialog, Dialog::FloorPosition { .. }) {
            crate::tr!(
                "Пустая подпись удалит отметку",
                "Leave blank to remove the marker"
            )
        } else if matches!(dialog, Dialog::RenameFolder { .. })
            && let Some(error) = library.notice.as_deref()
        {
            error
        } else if let Dialog::FloorValue {
            error: Some(error), ..
        } = dialog
        {
            error
        } else {
            crate::tr!(
                "Enter: готово, Esc: отмена",
                "Enter to confirm, Esc to cancel"
            )
        };
        pen.text(hint, x, r.y + 112.0, 12.0, DIM, Anchor::CENTER_LEFT);
    }
    for (is_yes, b) in answers {
        if !is_yes && matches!(dialog, Dialog::FloorPreview) {
            continue;
        }
        let lit = library.hover == Some(Hover::Answer(is_yes));
        let back = if is_yes { ACCENT } else { BUTTON };
        pen.rect(b, if lit { HOVER } else { back }, 32.0);
        let label = if is_yes {
            yes
        } else {
            crate::tr!("Отмена", "Cancel")
        };
        pen.text(
            label,
            b.x + b.w / 2.0,
            b.y + b.h / 2.0,
            15.0,
            TEXT,
            Anchor::CENTER,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_campaign_settings(
    pen: &mut Pen,
    library: &Library,
    logo: Option<&Logo>,
    thumbnails: &mut super::handouts::Thumbnails,
    images: &mut Assets<Image>,
    shared: &mut super::image_board::SharedPictures,
) {
    use table_core::campaign_settings::Layout;
    let Some(Dialog::CampaignSettings(state)) = &library.dialog else {
        return;
    };
    let Some((_, campaign)) = library.current_campaign() else {
        return;
    };
    let layout = Layout::new(pen.width, pen.height, state, campaign);
    let r = layout.panel;
    shade_dialog(pen);
    pen.rect(r, PANEL, 31.);
    pen.z = 35.;
    let title = crate::tr!("Настройки кампании", "Campaign settings");
    pen.text(title, r.x + 16., r.y + 28., 20., TEXT, Anchor::CENTER_LEFT);
    let logo_name = crate::tr!("Логотип стола", "Table logo");
    let name = |row: usize| {
        row.checked_sub(1)
            .and_then(|i| campaign.curtains.get(i))
            .map_or(logo_name, |c| c.name.as_str())
    };
    if state.confirming {
        let label = crate::tr_format!(
            "Удалить шторку «{}»?",
            "Delete curtain “{}”?",
            name(state.selected)
        );
        pen.text(
            &fitted_label(&label, r.w - 32., 16.),
            r.x + 16.,
            r.y + 130.,
            16.,
            TEXT,
            Anchor::CENTER_LEFT,
        );
        if state.selected.checked_sub(1) == campaign.active_curtain {
            pen.text(
                crate::tr!(
                    "Активной станет шторка с логотипом стола.",
                    "The table logo will become active."
                ),
                r.x + 16.,
                r.y + 170.,
                14.,
                DIM,
                Anchor::CENTER_LEFT,
            );
        }
    } else {
        let heading = match state.tab {
            Tab::Players => crate::tr!("Список игроков", "Player list"),
            Tab::Curtains => crate::tr!("Шторки кампании", "Campaign curtains"),
        };
        pen.text(
            heading,
            r.x + 16.,
            r.y + 110.,
            16.,
            TEXT,
            Anchor::CENTER_LEFT,
        );
        if state.tab == Tab::Curtains {
            draw_curtain_preview(
                pen,
                layout.preview,
                state
                    .selected
                    .checked_sub(1)
                    .and_then(|i| campaign.curtains.get(i)),
                logo,
                thumbnails,
                images,
                shared,
            );
        }
    }
    for (action, rect) in layout.controls {
        if let Action::Player(row) = action {
            draw_field(
                pen,
                rect,
                &state.names[row],
                crate::tr!("Имя игрока", "Player name"),
                row == state.focused_player,
            );
            continue;
        }
        let label = action_label(action, state.tab, campaign.active_curtain, &name);
        let lit = action == Action::Row(state.selected)
            || action == Action::Tab(state.tab)
            || library.hover == Some(Hover::CampaignSetting(action));
        pen.button(rect, &fitted_label(&label, rect.w, 15.), lit);
    }
    draw_settings_notice(pen, r, library.notice.as_deref());
}

fn draw_settings_notice(pen: &mut Pen, r: TileRect, notice: Option<&str>) {
    if let Some(message) = notice {
        pen.text(
            &fitted_label(message, r.w - 32., 12.),
            r.x + 16.,
            r.y + 326.,
            12.,
            TEXT,
            Anchor::CENTER_LEFT,
        );
    }
}

fn action_label<'a>(
    action: Action,
    tab: Tab,
    active: Option<usize>,
    name: &impl Fn(usize) -> &'a str,
) -> String {
    match action {
        Action::Row(row) if row.checked_sub(1) == active => {
            crate::tr_format!("✓ Активная · {}", "✓ Active · {}", name(row))
        }
        Action::Row(row) => name(row).to_owned(),
        other => match other {
            Action::AddPlayer => crate::tr!("+ Игрок", "+ Player"),
            Action::RemovePlayer(_) => crate::tr!("Убрать", "Remove"),
            Action::Close => "×",
            Action::Tab(Tab::Curtains) => crate::tr!("Шторки", "Curtains"),
            Action::Tab(Tab::Players) => crate::tr!("Игроки", "Players"),
            Action::Previous => "‹",
            Action::Next => "›",
            Action::Add => crate::tr!("+ Добавить шторку", "+ Add curtain"),
            Action::Delete => crate::tr!("Удалить…", "Delete…"),
            Action::Apply if tab == Tab::Players => {
                crate::tr!("Сохранить", "Save")
            }
            Action::Apply => crate::tr!("Выбрать шторку", "Use curtain"),
            Action::CancelDelete => crate::tr!("Отмена", "Cancel"),
            Action::ConfirmDelete => crate::tr!("Удалить", "Delete"),
            Action::Row(_) | Action::Player(_) => unreachable!(),
        }
        .into(),
    }
}

fn draw_curtain_preview(
    pen: &mut Pen,
    area: TileRect,
    custom: Option<&table_core::campaign::CampaignCurtain>,
    logo: Option<&Logo>,
    thumbnails: &mut super::handouts::Thumbnails,
    images: &mut Assets<Image>,
    shared: &mut super::image_board::SharedPictures,
) {
    pen.rect(area, Color::BLACK, 32.);
    let picture = if let Some(c) = custom {
        thumbnails
            .preview
            .board(images, &c.image, shared)
            .map(|(image, size)| {
                (
                    image,
                    table_core::logo::fit((size.x, size.y), (area.w, area.h)),
                )
            })
    } else {
        thumbnails.preview_closed();
        logo.map(|l| {
            (
                l.image.clone(),
                table_core::logo::curtain_logo(area.w, area.h, l.size),
            )
        })
    };
    if let Some((image, (w, h))) = picture {
        pen.image(
            image,
            TileRect {
                x: area.x + (area.w - w) / 2.,
                y: area.y + (area.h - h) / 2.,
                w,
                h,
            },
            33.,
        );
    }
    pen.text(
        crate::tr!("Закрытый экран игроков", "Closed player screen"),
        area.x,
        area.y + area.h + 14.,
        13.,
        DIM,
        Anchor::CENTER_LEFT,
    );
}

fn draw_new_scene_fields(pen: &mut Pen, r: TileRect, draft: &NewScene) {
    let [(_, name), (_, width), (_, height), (_, toggle)] = new_scene_fields(r);
    pen.text(
        crate::tr!("Название сцены", "Scene name"),
        name.x,
        name.y - 9.0,
        13.0,
        DIM,
        Anchor::CENTER_LEFT,
    );
    draw_field(pen, name, &draft.name, "", draft.focus == SceneField::Name);
    let (cols, rows) = table_core::screens::DEFAULT_SCENE_SIZE;
    for (rect, field, value, default, label) in [
        (
            width,
            SceneField::Width,
            &draft.width,
            cols,
            crate::tr!("Ширина в клетках", "Width in cells"),
        ),
        (
            height,
            SceneField::Height,
            &draft.height,
            rows,
            crate::tr!("Высота в клетках", "Height in cells"),
        ),
    ] {
        pen.text(label, rect.x, rect.y - 9.0, 13.0, DIM, Anchor::CENTER_LEFT);
        draw_field(pen, rect, value, &default.to_string(), draft.focus == field);
    }
    let focused = draft.focus == SceneField::AutoExpand;
    pen.rect(toggle, if focused { BUTTON } else { BACK }, 32.0);
    let mark = if draft.auto_expand { "[x]" } else { "[ ]" };
    let label = crate::tr!("Авторасширение сцены", "Auto-expand scene");
    pen.text(
        &format!("{mark}  {label}"),
        toggle.x + 10.0,
        toggle.y + toggle.h / 2.0,
        15.0,
        TEXT,
        Anchor::CENTER_LEFT,
    );
    if draft.invalid {
        let max = table_core::grid::MAX_SIDE;
        let hint = if draft.name.trim().is_empty() {
            crate::tr!("Введите название сцены", "Enter a scene name").to_owned()
        } else {
            crate::tr_format!(
                "Стороны от 1 до {max} клеток",
                "Sides must be 1–{max} cells"
            )
        };
        pen.text(
            &hint,
            toggle.x,
            toggle.y + 46.0,
            12.0,
            DIM,
            Anchor::CENTER_LEFT,
        );
    }
}

fn draw_field(pen: &mut Pen, r: TileRect, text: &str, placeholder: &str, active: bool) {
    pen.rect(r, if active { BUTTON } else { BACK }, 32.0);
    let shown: String = text
        .chars()
        .skip(text.chars().count().saturating_sub(34))
        .collect();
    let value = if shown.is_empty() {
        placeholder
    } else {
        &shown
    };
    let cursor = if active { "|" } else { "" };
    let padding = 10.0;
    let at = pen.at(r.x + padding, r.y + r.h / 2.0, pen.z);
    pen.commands.spawn((
        ScreenPart,
        Text2d::new(format!("{value}{cursor}")),
        super::campaign_panel::LabelWidth::KeepEnd((r.w - 2.0 * padding).max(0.0)),
        ui_font(15.0),
        TextColor(if shown.is_empty() { DIM } else { TEXT }),
        Anchor::CENTER_LEFT,
        at,
        RenderLayers::layer(SCREEN_LAYER),
    ));
}

#[allow(clippy::cast_precision_loss)]
fn draw_floor_preview(
    pen: &mut Pen,
    session: &table_core::session::Session,
    pack: Option<&Pack>,
    images: &mut Assets<Image>,
) {
    let picture = table_core::preview::floor_frame(
        &session.scene,
        session.viewport,
        |pos, cell| {
            let pack = pack?;
            pack.minis
                .get(&pack.def.material_for(cell).id)?
                .at(pos, pack.def.cell_px)
        },
        |id| {
            let picture = pack?.prop_previews.get(id)?;
            Some(table_core::preview::PropPicture {
                width: picture.width,
                height: picture.height,
                rgba: &picture.pixels,
            })
        },
    );
    let size = Vec2::new(picture.width as f32, picture.height as f32);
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
    let (area, _) = Dialog::FloorPreview.rects(pen.width, pen.height);
    let scale = ((area.w - 2.0 * MARGIN) / size.x).min(250.0 / size.y);
    let size = size * scale;
    pen.image(
        image,
        TileRect {
            x: area.x + (area.w - size.x) / 2.0,
            y: area.y + 56.0 + (250.0 - size.y) / 2.0,
            w: size.x,
            h: size.y,
        },
        32.0,
    );
}

fn draw_notice(pen: &mut Pen, library: &Library) {
    let Some(notice) = &library.notice else {
        return;
    };
    let h = NOTICE_HEIGHT;
    pen.z = 26.0;
    pen.rect(
        TileRect {
            x: 0.0,
            y: pen.height - h,
            w: pen.width,
            h,
        },
        PANEL,
        25.0,
    );
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fits = ((pen.width - 2.0 * MARGIN) / 8.0).max(20.0) as usize;
    pen.text(
        &clip(notice, fits),
        MARGIN,
        pen.height - h / 2.0,
        13.0,
        TEXT,
        Anchor::CENTER_LEFT,
    );
}

#[cfg(test)]
mod field_tests {
    use super::*;
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};

    #[test]
    fn registry_sort_captions_are_complete_at_supported_widths() {
        let directory = tempfile::tempdir().unwrap();
        let mut library = Library::new(directory.path());
        for width in [420.0, 780.0, 1280.0] {
            for menu in [None, Some(Control::Sort), Some(Control::Direction)] {
                library.sort_menu = menu;
                let mut world = World::new();
                let mut queue = bevy::ecs::world::CommandQueue::default();
                let mut commands = Commands::new(&mut queue, &world);
                let mut pen = Pen {
                    commands: &mut commands,
                    width,
                    height: 448.0,
                    z: 14.0,
                    clip: None,
                };
                let registry = page(&library, Screen::Registry, width, &[]);
                draw_organization(
                    &mut pen,
                    &library,
                    &registry,
                    search_rect(width),
                    None,
                    &mut Assets::default(),
                    &mut Vec::new(),
                );
                queue.apply(&mut world);
                let labels: Vec<_> = world
                    .query::<&Text2d>()
                    .iter(&world)
                    .map(|t| t.as_str())
                    .collect();
                for control in [Control::Sort, Control::Direction] {
                    let caption = control.label(&library.organization);
                    let expected = 1 + usize::from(menu == Some(control));
                    assert_eq!(
                        labels.iter().filter(|s| **s == caption).count(),
                        expected,
                        "{width}px: {caption}, {labels:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn long_scene_width_keeps_its_cursor_inside_the_field() {
        let mut app = App::new();
        app.add_systems(PostUpdate, super::super::campaign_panel::clip_labels);
        let [_, (_, width), _, _] = new_scene_fields(TileRect {
            x: 0.0,
            y: 0.0,
            w: 420.0,
            h: 290.0,
        });
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, app.world());
        let mut pen = Pen {
            commands: &mut commands,
            width: 420.0,
            height: 480.0,
            z: 35.0,
            clip: None,
        };
        draw_field(&mut pen, width, &"0".repeat(30), "", true);
        queue.apply(app.world_mut());
        let world = app.world_mut();
        let (entity, label) = world.query::<(Entity, &Text2d)>().single(world).unwrap();
        assert!(label.ends_with('|'));
        let count = label.len();
        // Supply a shaped line at 2x display scale, with the caret as its final glyph.
        let mut glyphs = Vec::new();
        let mut right = 0.0;
        for index in 0..count {
            let w = if index + 1 == count { 4.0 } else { 18.0 };
            glyphs.push(PositionedGlyph {
                position: Vec2::new(right + w / 2.0, 10.0),
                atlas_info: GlyphAtlasInfo {
                    texture: default(),
                    rect: Rect::from_corners(Vec2::ZERO, Vec2::new(w, 20.0)),
                    offset: Vec2::ZERO,
                    is_alpha_mask: true,
                },
                section_index: 0,
                line_index: 0,
            });
            right += w;
        }
        world.entity_mut(entity).insert(TextLayoutInfo {
            scale_factor: 2.0,
            size: Vec2::new(right, 20.0),
            glyphs,
            ..default()
        });
        app.update();
        let layout = app.world().get::<TextLayoutInfo>(entity).unwrap();
        assert!(layout.glyphs.last().unwrap().atlas_info.rect.width() < 5.0);
        for glyph in &layout.glyphs {
            let half = glyph.atlas_info.rect.width() / 2.0;
            assert!(glyph.position.x - half >= 0.0);
            assert!(glyph.position.x + half <= (width.w - 20.0) * layout.scale_factor);
        }
    }
}

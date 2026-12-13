//! The program's logo: over the start menu, and in the middle of the closed curtain so the
//! table shows the game's name instead of plain black.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use table_core::logo::curtain_logo;

use super::library::{Opened, Screen, TableCover};
use super::{TABLE_LAYER, Table};

/// The picture lives inside the program, so it shows wherever the program is copied.
const LOGO_PNG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/branding/logo.png"
));
/// Just over the black cover of the table.
const Z_CURTAIN_LOGO: f32 = 51.0;

/// The decoded logo and its size in pixels.
#[derive(Resource)]
pub(super) struct Logo {
    pub image: Handle<Image>,
    pub size: (f32, f32),
}

/// The logo lying on the closed curtain.
#[derive(Component)]
pub(super) struct CurtainLogo;

/// Decodes the logo and lays it on the curtain; it shows and hides with the black cover.
pub(super) fn load_logo(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let image = match Image::from_buffer(
        LOGO_PNG,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    ) {
        Ok(image) => image,
        Err(e) => {
            warn!("logo: {e}");
            return;
        }
    };
    #[allow(clippy::cast_precision_loss)]
    let size = (image.width() as f32, image.height() as f32);
    let image = images.add(image);
    commands.spawn((
        TableCover,
        CurtainLogo,
        Sprite {
            image: image.clone(),
            custom_size: Some(Vec2::ZERO),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, Z_CURTAIN_LOGO),
        RenderLayers::layer(TABLE_LAYER),
    ));
    commands.insert_resource(Logo { image, size });
}

/// Keeps the logo in the middle of the table screen, upright and sized to the screen.
#[allow(clippy::too_many_arguments, clippy::cast_precision_loss)]
pub(super) fn place_curtain_logo(
    screen: Res<super::library::Screen>,
    library: Res<super::library::Library>,
    mut cached: Local<Option<std::sync::Arc<super::image_board::Picture>>>,
    mut shared: ResMut<super::image_board::SharedPictures>,
    mut images: ResMut<Assets<Image>>,
    table: Res<Table>,
    logo: Option<Res<Logo>>,
    windows: Query<&Window>,
    cameras: Query<&Transform, (With<Camera2d>, Without<CurtainLogo>)>,
    mut logos: Query<(&mut Transform, &mut Sprite), With<CurtainLogo>>,
) {
    let (Some(logo), Ok(window), Ok(camera)) =
        (logo, windows.get(table.window), cameras.get(table.camera))
    else {
        return;
    };
    // The camera turns with the map; the logo turns with it and so stays upright.
    let campaign = match (*screen, &library.open) {
        (Screen::Campaign, _) => library.current_campaign().map(|(_, campaign)| campaign),
        (Screen::Edit, Some(Opened::Campaign { file, .. })) => {
            super::handouts::campaign(&library, file)
        }
        _ => None,
    };
    match campaign.and_then(|campaign| campaign.curtain.as_ref()) {
        Some(board)
            if !cached
                .as_ref()
                .is_some_and(|picture| picture.matches(board)) =>
        {
            *cached = Some(shared.get(&mut images, board));
        }
        None => *cached = None,
        Some(_) => {}
    }
    let room = (window.width(), window.height());
    let (image, (w, h)) = cached
        .as_ref()
        .and_then(|p| {
            Some((
                p.texture.as_ref()?,
                table_core::logo::fit((p.size[0] as f32, p.size[1] as f32), room),
            ))
        })
        .unwrap_or_else(|| (&logo.image, curtain_logo(room.0, room.1, logo.size)));
    let at = Vec3::new(camera.translation.x, camera.translation.y, Z_CURTAIN_LOGO);
    for (mut transform, mut sprite) in &mut logos {
        if transform.translation != at || transform.rotation != camera.rotation {
            transform.translation = at;
            transform.rotation = camera.rotation;
        }
        if sprite.image != *image {
            sprite.image = image.clone();
        }
        let size = Some(Vec2::new(w, h));
        if sprite.custom_size != size {
            sprite.custom_size = size;
        }
    }
}

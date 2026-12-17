//! Effects come alive: every frame the particles of each fire, puff of smoke, fly, bird and
//! gust are asked from `table-core` for the current time and drawn with a small pool of
//! sprites, on the table and in the GM's map preview.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use table_core::art::art;
use table_core::grid::CellPos;
use table_core::light::{LightLevel, LightMap};
use table_core::particles::{
    BURST_SECS, Look, Particle, burst_particles, effect_clock, particles, spell_particles,
};

use super::{GmView, TABLE_LAYER, Table, gm_map_view, map_corner};
use crate::textures::Pack;

const LOOKS: [Look; 15] = [
    Look::Glow,
    Look::Flame,
    Look::Spark,
    Look::Puff,
    Look::Fly,
    Look::Bird,
    Look::BirdShadow,
    Look::Streak,
    Look::Leaf,
    Look::FirePit,
    Look::Hearth,
    Look::Lantern,
    Look::Frost,
    Look::Bolt,
    Look::Ring,
];

/// Particle pictures, with their height over width.
#[derive(Resource)]
pub(super) struct Art(pub(super) HashMap<Look, (Handle<Image>, f32)>);

/// The light of the last redraw, so living things in the dark are dim too.
#[derive(Resource, Default)]
pub(super) struct LightCache {
    pub gm: Option<Arc<LightMap>>,
    pub table: Option<Arc<LightMap>>,
}

/// A pooled sprite drawing one particle; `gm` is true in the GM's map preview.
#[derive(Component)]
pub(super) struct LivingSprite {
    gm: bool,
}

/// Makes the particle pictures; the pack's own pictures, cut from the maps, win over the
/// drawn ones.
pub(super) fn make_art(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    pack: Option<Res<Pack>>,
) {
    let mut map = HashMap::new();
    for look in LOOKS {
        if let Some(tile) = pack.as_ref().and_then(|p| p.effects.get(&look)) {
            #[allow(clippy::cast_precision_loss)]
            let aspect = tile.height as f32 / tile.width.max(1) as f32;
            map.insert(look, (tile.image.clone(), aspect));
            continue;
        }
        let picture = art(look);
        #[allow(clippy::cast_precision_loss)]
        let aspect = picture.height as f32 / picture.width as f32;
        let mut image = Image::new(
            Extent3d {
                width: picture.width,
                height: picture.height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            picture.pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        map.insert(look, (images.add(image), aspect));
    }
    commands.insert_resource(Art(map));
}

/// Draw order of looks above the light shade and below the fog: glows first, so what fires
/// stand on stays crisp, birds last.
fn depth(look: Look) -> f32 {
    match look {
        Look::Glow => 0.0,
        Look::FirePit | Look::Hearth | Look::Lantern => 0.0005,
        Look::BirdShadow => 0.001,
        Look::Puff => 0.002,
        Look::Flame => 0.003,
        Look::Spark | Look::Frost | Look::Bolt | Look::Ring => 0.004,
        Look::Fly | Look::Leaf | Look::Streak => 0.005,
        Look::Bird => 0.006,
    }
}

/// Fire lights itself; everything else is as dim as the cell it is in.
fn brightness(look: Look, light: Option<&LightMap>, x: f32, y: f32) -> f32 {
    // Fire lights what it burns on too.
    if matches!(
        look,
        Look::Glow
            | Look::Flame
            | Look::Spark
            | Look::FirePit
            | Look::Hearth
            | Look::Lantern
            | Look::Frost
            | Look::Bolt
            | Look::Ring
    ) {
        return 1.0;
    }
    let Some(light) = light else {
        return 1.0;
    };
    if x < 0.0 || y < 0.0 {
        return 0.25;
    }
    // Checked not negative; positions far outside the scene read as dark.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cell = CellPos::new(x as u32, y as u32);
    match light.get(cell) {
        LightLevel::Bright => 1.0,
        LightLevel::Dim => 0.65,
        LightLevel::Dark => 0.25,
    }
}

/// Where a particle goes on screen: world position of its center and its size, given the
/// world position of cell (0, 0)'s top-left corner and the cell size.
fn place(p: &Particle, aspect: f32, origin: Vec2, cell: f32) -> (Vec2, Vec2) {
    let mut size = Vec2::new(p.size * cell, p.size * cell * aspect);
    match p.look {
        Look::Bird | Look::BirdShadow => size.y *= 0.65 + 0.35 * p.phase,
        Look::Fly => size.x *= 0.8 + 0.2 * p.phase,
        _ => {}
    }
    (
        Vec2::new(origin.x + p.x * cell, origin.y - p.y * cell),
        size,
    )
}

/// The particles of the placed spells: the flash as each is cast, then flames along walls of
/// fire and puffs over clouds and darkness while they last. The GM gets every cell; the
/// table only those the fog does not hide, whether or not a fog picture is drawn over it.
fn spell_lists(
    spells: &[table_core::spells::PlacedSpell],
    t: f32,
    now: f64,
    list: &mut Vec<Particle>,
    visible: impl Fn(&[CellPos]) -> Vec<CellPos>,
    player_art: Option<&Art>,
) {
    for (n, placed) in spells.iter().enumerate() {
        #[allow(clippy::cast_possible_truncation)]
        let seed = n as u32 + 1;
        let shown = visible(&placed.cells);
        let lasting = super::spells::lasting(placed.spell);
        // The flash as it is cast, for its first moments.
        #[allow(clippy::cast_possible_truncation)]
        let age = (now - placed.cast_at) as f32;
        let flash = age <= BURST_SECS;
        let all = |cells: &[CellPos]| {
            let mut ps = spell_particles(lasting, cells, seed, t);
            if flash {
                ps.extend(burst_particles(
                    super::spells::burst(placed.spell),
                    cells,
                    placed.from,
                    placed.angle,
                    seed,
                    age,
                ));
            }
            ps
        };
        let mut particles = all(&shown);
        if let Some(art) = player_art
            && placed.cast_id.is_some()
            && !particles.is_empty()
        {
            let cells = shown.into_iter().collect();
            particles.retain_mut(|p| {
                art.0
                    .get(&p.look)
                    .is_some_and(|(_, aspect)| p.fit_spell_cells(*aspect, &cells))
            });
        }
        list.extend(particles);
    }
}

#[derive(Clone, Copy)]
struct LitParticle {
    particle: Particle,
    brightness: f32,
}

struct EffectFrame<'a> {
    table: &'a Table,
    art: &'a Art,
    now: f64,
    light: &'a LightCache,
    lower_light: &'a mut HashMap<(usize, bool), LightMap>,
}

impl EffectFrame<'_> {
    fn projected(&mut self, gm: bool) -> Vec<LitParticle> {
        let scene = &self.table.session.scene;
        let selected = if gm {
            scene.active_floor()
        } else {
            self.table.session.table_floor()
        };
        let public = (!gm).then(|| self.table.session.table_scene());
        let view =
            table_core::render::TavernView::new(public.as_deref().unwrap_or(scene), selected);
        let t = effect_clock(self.now);
        let mut result = Vec::new();
        for surface in std::iter::once(view.active()).chain(view.lower_levels()) {
            let floor = surface.active_floor();
            let lower = floor != selected;
            let visible = |pos: CellPos| {
                surface.grid().contains(pos)
                    && (gm || surface.fog().is_revealed(surface.grid(), pos))
                    && (!lower || (view.source_floor(pos) == floor && !view.roof_at(pos)))
            };
            let mut frame: Vec<_> = surface
                .effects()
                .iter()
                .filter(|effect| visible(effect.pos))
                .flat_map(|effect| particles(effect, t))
                .collect();
            spell_lists(
                self.table.session.spells_on_floor(floor),
                t,
                self.now,
                &mut frame,
                |cells| {
                    cells
                        .iter()
                        .copied()
                        .filter(|&pos| {
                            if gm {
                                visible(pos)
                            } else {
                                view.shows_spell_cell(floor, pos)
                            }
                        })
                        .collect()
                },
                (!gm).then_some(self.art),
            );
            if frame.is_empty() {
                continue;
            }
            let light = if lower {
                Some(
                    &*self
                        .lower_light
                        .entry((floor, gm))
                        .or_insert_with(|| super::draw::floors::floor_light(self.table, surface)),
                )
            } else if gm {
                self.light.gm.as_deref()
            } else {
                self.light.table.as_deref()
            };
            for mut particle in frame {
                let Some((_, aspect)) = self.art.0.get(&particle.look) else {
                    continue;
                };
                if (lower || !gm) && !particle.fit_visible_cells(*aspect, visible) {
                    continue;
                }
                let depth_factor = if lower {
                    f32::from(view.brightness(surface.active_floor())) / 255.0
                } else {
                    1.0
                };
                result.push(LitParticle {
                    brightness: brightness(particle.look, light, particle.x, particle.y)
                        * depth_factor,
                    particle,
                });
            }
        }
        result
    }
}

/// Moves the pooled sprites to this frame's particles, adding sprites when there are too few
/// and hiding the rest.
#[allow(clippy::too_many_arguments)]
pub(super) fn animate_effects(
    gm_view: Res<GmView>,
    mut commands: Commands,
    time: Res<Time>,
    table: Res<Table>,
    art: Option<Res<Art>>,
    light: Res<LightCache>,
    redraw: Res<super::draw::MapRedraw>,
    mut lower_light: Local<HashMap<(usize, bool), LightMap>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    mut pool: Query<(&LivingSprite, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let Some(art) = art else {
        return;
    };
    if redraw.0.light || redraw.0.table_light || redraw.0.table_floors {
        lower_light.clear();
    }
    let mut frame = EffectFrame {
        table: &table,
        art: &art,
        now: time.elapsed_secs_f64(),
        light: &light,
        lower_light: &mut lower_light,
    };
    let table_all = frame.projected(false);
    let gm_all = frame.projected(true);
    let lists = [&table_all, &gm_all];
    // Table: world (0, 0) is the table's top-left pixel, y going down as -y.
    let (left, top, cell) = map_corner(&table);
    let table_origin = Vec2::new(left, -top);
    let table_z = super::Z_SHADE + 0.02;
    // GM preview: world origin at the window center, y up.
    let gm = gm_windows.single().ok().map(|window| {
        let (cell, left, top) = gm_map_view(window, &gm_view).fit(table.session.scene.grid());
        (
            Vec2::new(left - window.width() / 2.0, window.height() / 2.0 - top),
            cell,
        )
    });
    let gm_shows = gm.is_some() && gm_view.layers.shows(table_core::layers::Layer::Effects);
    let mut wanted = [table_all.len(), if gm_shows { gm_all.len() } else { 0 }];
    let mut next = [0_usize; 2];
    for (living, mut sprite, mut transform, mut visibility) in &mut pool {
        let which = usize::from(living.gm);
        let index = next[which];
        next[which] += 1;
        let Some(p) = lists[which].get(index).filter(|_| index < wanted[which]) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let (origin, cell, z) = if living.gm {
            let (origin, cell) = gm.unwrap_or((Vec2::ZERO, 0.0));
            (origin, cell, -0.45)
        } else {
            (table_origin, cell, table_z)
        };
        let shown = p.brightness;
        let p = &p.particle;
        let Some((image, aspect)) = art.0.get(&p.look) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let (at, size) = place(p, *aspect, origin, cell);
        if sprite.image != *image {
            sprite.image = image.clone();
        }
        sprite.custom_size = Some(size);
        sprite.color = Color::srgba(shown, shown, shown, p.alpha);
        *transform = Transform::from_xyz(at.x, at.y, z + depth(p.look))
            .with_rotation(Quat::from_rotation_z(p.angle));
        *visibility = Visibility::Inherited;
    }
    // Grow the pools; the new sprites start drawing next frame.
    for (side, gm_side) in [(0, false), (1, true)] {
        wanted[side] = wanted[side].saturating_sub(next[side]);
        for _ in 0..wanted[side] {
            let sprite = (
                LivingSprite { gm: gm_side },
                Sprite::default(),
                Transform::default(),
                Visibility::Hidden,
            );
            if gm_side {
                commands.spawn(sprite);
            } else {
                commands.spawn((sprite, RenderLayers::layer(TABLE_LAYER)));
            }
        }
    }
}

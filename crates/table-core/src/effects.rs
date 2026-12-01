//! Living things on the map: fires and lamps that burn and give light, smoke, flies, birds
//! and wind. They are part of the scene and saved with it (spells are not effects: they
//! dissipate when the GM leaves the scene).

use serde::{Deserialize, Serialize};

use crate::grid::CellPos;
use crate::light::LightSource;
use crate::scene::Rotation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EffectId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EffectKind {
    Campfire,
    Fireplace,
    Lamp,
    Smoke,
    Flies,
    Birds,
    Wind,
}

impl EffectKind {
    pub const ALL: [Self; 7] = [
        Self::Campfire,
        Self::Fireplace,
        Self::Lamp,
        Self::Smoke,
        Self::Flies,
        Self::Birds,
        Self::Wind,
    ];

    /// The name the GM sees.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Campfire => crate::tr!("Костёр", "Campfire"),
            Self::Fireplace => crate::tr!("Камин", "Fireplace"),
            Self::Lamp => crate::tr!("Лампа", "Lamp"),
            Self::Smoke => crate::tr!("Дым", "Smoke"),
            Self::Flies => crate::tr!("Мухи", "Flies"),
            Self::Birds => crate::tr!("Птицы", "Birds"),
            Self::Wind => crate::tr!("Ветер", "Wind"),
        }
    }

    /// The light it gives, as in 5e: a campfire or a fireplace like a torch, a lamp 15 ft
    /// bright and dim out to 30 ft. Smoke, flies, birds and wind give none.
    #[must_use]
    pub const fn light(self, pos: CellPos) -> Option<LightSource> {
        match self {
            Self::Campfire | Self::Fireplace => Some(LightSource::torch(pos)),
            Self::Lamp => Some(LightSource {
                pos,
                bright_ft: 15,
                dim_ft: 15,
            }),
            Self::Smoke | Self::Flies | Self::Birds | Self::Wind => None,
        }
    }
}

/// An effect the GM placed on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedEffect {
    pub id: EffectId,
    pub kind: EffectKind,
    pub pos: CellPos,
    /// Quarter turns clockwise; effects saved before turning existed stand upright.
    #[serde(default)]
    pub rotation: Rotation,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::GridSize;
    use crate::scene::{Scene, SceneError, ThemeId};

    fn scene() -> Scene {
        Scene::new("t", GridSize::new(10, 10).unwrap(), ThemeId(0))
    }

    #[test]
    fn every_kind_has_a_name() {
        for kind in EffectKind::ALL {
            assert!(!kind.name().is_empty(), "{kind:?}");
        }
        assert_eq!(EffectKind::Campfire.name(), "Костёр");
    }

    #[test]
    fn fire_gives_light_and_the_rest_does_not() {
        let at = CellPos::new(3, 3);
        assert_eq!(EffectKind::Campfire.light(at), Some(LightSource::torch(at)));
        assert_eq!(
            EffectKind::Fireplace.light(at),
            Some(LightSource::torch(at))
        );
        assert_eq!(
            EffectKind::Lamp.light(at),
            Some(LightSource {
                pos: at,
                bright_ft: 15,
                dim_ft: 15
            })
        );
        for kind in [
            EffectKind::Smoke,
            EffectKind::Flies,
            EffectKind::Birds,
            EffectKind::Wind,
        ] {
            assert_eq!(kind.light(at), None);
        }
    }

    #[test]
    fn effects_are_placed_found_and_removed() {
        let mut s = scene();
        let id = s.add_effect(EffectKind::Flies, CellPos::new(2, 3)).unwrap();
        assert_eq!(s.effects().len(), 1);
        assert_eq!(s.effect_at(CellPos::new(2, 3)).map(|e| e.id), Some(id));
        assert_eq!(s.effect_at(CellPos::new(3, 3)), None);
        assert_eq!(
            s.add_effect(EffectKind::Flies, CellPos::new(10, 0)),
            Err(SceneError::OutOfBounds(CellPos::new(10, 0)))
        );
        assert!(s.remove_effect(id));
        assert!(!s.remove_effect(id));
        assert_eq!(s.effects(), &[]);
    }

    #[test]
    fn fires_light_the_scene() {
        let mut s = scene();
        s.add_effect(EffectKind::Campfire, CellPos::new(5, 5))
            .unwrap();
        s.add_effect(EffectKind::Birds, CellPos::new(1, 1)).unwrap();
        assert_eq!(
            s.light_sources(),
            vec![LightSource::torch(CellPos::new(5, 5))]
        );
    }

    #[test]
    fn effects_survive_a_save_and_old_files_have_none() {
        let mut s = scene();
        s.add_effect(EffectKind::Lamp, CellPos::new(4, 4)).unwrap();
        let text = ron::to_string(&s).unwrap();
        let back: Scene = ron::from_str(&text).unwrap();
        assert_eq!(back.effects(), s.effects());
        let old = text.replace(
            &format!(",effects:{}", ron::to_string(s.effects()).unwrap()),
            "",
        );
        assert_ne!(old, text, "the field is in the file");
        let back: Scene = ron::from_str(&old).unwrap();
        assert_eq!(back.effects(), &[]);
    }

    #[test]
    fn growing_moves_effects() {
        let mut s = scene();
        s.add_effect(EffectKind::Smoke, CellPos::new(1, 1)).unwrap();
        s.grow_to_include(-2, -1).unwrap();
        assert_eq!(s.effects()[0].pos, CellPos::new(3, 2));
    }
}

//! Scene-generation choices by theme and zone, referring to the pack's existing IDs.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::TexturePack;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneTheme {
    pub id: String,
    pub name: String,
    pub name_en: String,
    pub zones: Vec<SceneZone>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneZone {
    pub id: String,
    #[serde(default)]
    pub materials: Vec<String>,
    #[serde(default)]
    pub props: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneThemeError {
    Parse(String),
    InvalidTheme(String),
    InvalidZone {
        theme: String,
        zone: String,
    },
    UnknownMaterial {
        theme: String,
        zone: String,
        id: String,
    },
    UnknownProp {
        theme: String,
        zone: String,
        id: String,
    },
    UnassignedMaterial(String),
    UnassignedProp(String),
}

/// Reads a pack's scene-generation catalog and checks that it covers the entire pack.
///
/// # Errors
/// Returns the first malformed theme or zone, unknown reference or unassigned asset.
pub fn scene_themes_from_ron(
    text: &str,
    pack: &TexturePack,
) -> Result<Vec<SceneTheme>, SceneThemeError> {
    scene_themes_from_catalog(text, pack, pack)
}

/// Reads one pack's generation roles using assets from the complete loaded catalog.
/// Only assets owned by this pack must be assigned in this document.
///
/// # Errors
/// Returns the first malformed theme or zone, unknown reference or unassigned owned asset.
pub fn scene_themes_from_catalog(
    text: &str,
    pack: &TexturePack,
    catalog: &TexturePack,
) -> Result<Vec<SceneTheme>, SceneThemeError> {
    let themes: Vec<SceneTheme> =
        ron::from_str(text).map_err(|error| SceneThemeError::Parse(error.to_string()))?;
    let mut theme_ids = HashSet::new();
    let mut materials = HashSet::new();
    let mut props = HashSet::new();
    for theme in &themes {
        if theme.id.trim().is_empty() || theme.zones.is_empty() || !theme_ids.insert(&theme.id) {
            return Err(SceneThemeError::InvalidTheme(theme.id.clone()));
        }
        let mut zone_ids = HashSet::new();
        for zone in &theme.zones {
            if zone.id.trim().is_empty()
                || (zone.materials.is_empty() && zone.props.is_empty())
                || !zone_ids.insert(&zone.id)
            {
                return Err(SceneThemeError::InvalidZone {
                    theme: theme.id.clone(),
                    zone: zone.id.clone(),
                });
            }
            for id in &zone.materials {
                if catalog.material(id).is_none() {
                    return Err(SceneThemeError::UnknownMaterial {
                        theme: theme.id.clone(),
                        zone: zone.id.clone(),
                        id: id.clone(),
                    });
                }
                materials.insert(id);
            }
            for id in &zone.props {
                if catalog.prop(id).is_none() {
                    return Err(SceneThemeError::UnknownProp {
                        theme: theme.id.clone(),
                        zone: zone.id.clone(),
                        id: id.clone(),
                    });
                }
                props.insert(id);
            }
        }
    }
    if let Some(material) = pack.materials.iter().find(|m| !materials.contains(&m.id)) {
        return Err(SceneThemeError::UnassignedMaterial(material.id.clone()));
    }
    if let Some(prop) = pack.props.iter().find(|p| !props.contains(&p.id)) {
        return Err(SceneThemeError::UnassignedProp(prop.id.clone()));
    }
    Ok(themes)
}

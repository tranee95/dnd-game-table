//! Assets a scene actually uses, checked against successfully decoded art.
use super::TexturePack;
use crate::grid::CellPos;
use crate::scene::Scene;
use std::collections::{BTreeSet, HashSet};

#[derive(Debug, Clone)]
pub struct SceneResources {
    props: HashSet<String>,
    missing_tiles: HashSet<String>,
    catalog: Option<TexturePack>,
}

impl SceneResources {
    #[must_use]
    pub fn new(pack: &TexturePack, tiles: HashSet<String>, props: HashSet<String>) -> Self {
        let missing_tiles: HashSet<_> = pack
            .materials
            .iter()
            .map(|m| &m.id)
            .filter(|id| !tiles.contains(*id))
            .cloned()
            .collect();
        Self {
            catalog: (!missing_tiles.is_empty()).then(|| pack.clone()),
            props,
            missing_tiles,
        }
    }

    #[must_use]
    pub fn missing(&self, scene: &Scene) -> BTreeSet<String> {
        let mut missing: BTreeSet<_> = scene
            .objects()
            .iter()
            .map(|o| &o.prop)
            .filter(|id| !self.props.contains(*id))
            .cloned()
            .collect();
        if let Some(pack) = &self.catalog {
            let grid = scene.grid();
            let mut seen = HashSet::new();
            for y in 0..grid.rows() {
                for x in 0..grid.cols() {
                    if let Some(cell) = scene.cell(CellPos::new(x, y))
                        && seen.insert(cell)
                    {
                        let material = &pack.material_for(cell).id;
                        if self.missing_tiles.contains(material) {
                            missing.insert(material.clone());
                        }
                    }
                }
            }
        }
        missing
    }
}

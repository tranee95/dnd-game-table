//! Every shipped material and prop has a use in the scene-generation catalog.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use table_core::pack::generation::{
    SceneThemeError, scene_themes_from_catalog, scene_themes_from_ron,
};
use table_core::pack::{TexturePack, pack_from_ron};

fn pack_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/dndavid")
}

fn shipped_pack() -> TexturePack {
    let path = pack_dir().join("pack.ron");
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", path.display()));
    pack_from_ron(&text).unwrap_or_else(|error| panic!("invalid pack.ron: {error:?}"))
}

fn theme_data() -> String {
    let path = pack_dir().join("scene_themes.ron");
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", path.display()))
}

#[test]
fn shipped_images_and_manifest_match_in_both_directions() {
    let pack = shipped_pack();
    for (folder, listed) in [
        (
            "textures",
            pack.materials.iter().map(|m| m.file.as_str()).collect(),
        ),
        (
            "objects",
            pack.props.iter().map(|p| p.file.as_str()).collect(),
        ),
    ] {
        let listed: BTreeSet<_> = listed;
        let files: BTreeSet<_> = fs::read_dir(pack_dir().join(folder))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
            })
            .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
            .collect();
        let files: BTreeSet<_> = files.iter().map(String::as_str).collect();
        assert_eq!(files, listed, "{folder}");
    }
}

#[test]
fn one_resource_can_have_a_role_in_several_shipped_themes() {
    let themes = scene_themes_from_ron(&theme_data(), &shipped_pack()).unwrap();
    let uses = |theme_id: &str, zone_id: &str| {
        let theme = themes.iter().find(|theme| theme.id == theme_id).unwrap();
        theme.zones.iter().find(|zone| zone.id == zone_id).unwrap()
    };
    for theme in ["tavern_house", "stone_dungeon"] {
        assert!(
            uses(theme, "storeroom")
                .props
                .iter()
                .any(|id| id == "barrel")
        );
        assert!(
            uses(theme, "flooded")
                .materials
                .iter()
                .any(|id| id == "water_floor")
        );
    }
}

#[test]
fn rejects_materials_and_props_without_a_role() {
    let text = theme_data();
    let mut pack = shipped_pack();
    let mut material = pack.materials[0].clone();
    material.id = "unassigned_material".into();
    pack.materials.push(material);
    assert_eq!(
        scene_themes_from_ron(&text, &pack),
        Err(SceneThemeError::UnassignedMaterial(
            "unassigned_material".into()
        ))
    );

    pack.materials.pop();
    let mut prop = pack.props[0].clone();
    prop.id = "unassigned_prop".into();
    pack.props.push(prop);
    assert_eq!(
        scene_themes_from_ron(&text, &pack),
        Err(SceneThemeError::UnassignedProp("unassigned_prop".into()))
    );
}

#[test]
fn rejects_unknown_material_and_prop_references() {
    let text = theme_data();
    let pack = shipped_pack();
    let mut themes = scene_themes_from_ron(&text, &pack).unwrap();
    themes[0].zones[0].materials.push("missing_material".into());
    assert!(matches!(
        scene_themes_from_ron(&ron::to_string(&themes).unwrap(), &pack),
        Err(SceneThemeError::UnknownMaterial { id, .. }) if id == "missing_material"
    ));

    themes[0].zones[0].materials.pop();
    themes[0].zones[0].props.push("missing_prop".into());
    assert!(matches!(
        scene_themes_from_ron(&ron::to_string(&themes).unwrap(), &pack),
        Err(SceneThemeError::UnknownProp { id, .. }) if id == "missing_prop"
    ));
}

#[test]
fn theme_can_reference_assets_from_another_pack_without_owning_its_catalog() {
    let pack = shipped_pack();
    let mut catalog = pack.clone();
    for id in ["shared_material", "other_material"] {
        let mut material = pack.materials[0].clone();
        material.id = id.into();
        catalog.materials.push(material);
    }
    let mut prop = pack.props[0].clone();
    prop.id = "shared_prop".into();
    catalog.props.push(prop);
    let mut themes = scene_themes_from_ron(&theme_data(), &pack).unwrap();
    themes[0].zones[0].materials.push("shared_material".into());
    themes[0].zones[0].props.push("shared_prop".into());
    let text = ron::to_string(&themes).unwrap();
    assert_eq!(
        scene_themes_from_catalog(&text, &pack, &catalog),
        Ok(themes)
    );
    assert!(matches!(
        scene_themes_from_catalog(&text, &pack, &pack),
        Err(SceneThemeError::UnknownMaterial { id, .. }) if id == "shared_material"
    ));
    let mut owner = pack;
    let mut material = owner.materials[0].clone();
    material.id = "unassigned_local".into();
    owner.materials.push(material);
    assert_eq!(
        scene_themes_from_catalog(&text, &owner, &catalog),
        Err(SceneThemeError::UnassignedMaterial(
            "unassigned_local".into()
        ))
    );
}

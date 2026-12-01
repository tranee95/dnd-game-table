//! Where a prop may stand: barrels and benches on the floor and never inside a wall, a mug
//! only on a table, a torch sconce only in a wall. The GM window shows a red ghost where a
//! prop cannot go, and walls are not drawn through props that stand on the floor.

use serde::{Deserialize, Serialize};

use crate::grid::CellPos;
use crate::pack::Prop;
use crate::scene::{CellKind, MapObject, NewObject, ObjectId, Scene};

/// Where a prop of the pack belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Placement {
    /// On free floor: a barrel, a bench, a tree.
    #[default]
    Floor,
    /// A prop that can stand outdoors as well as on flooring.
    Ground,
    /// On the floor under furniture: a rug.
    Rug,
    /// On top of a surface prop: a mug or a candle on a table.
    OnTop,
    /// On free floor with a side against a wall: a shelf, a wardrobe.
    AgainstWall,
    /// Inside a wall: a torch sconce, a window.
    InWall,
    /// Spans non-wall ground, including water.
    Crossing,
}

fn is_vegetation(prop: &Prop) -> bool {
    prop.category == "nature"
}

/// Whether each cell under a prop lets it stand there, in the order of its footprint.
#[must_use]
pub fn check(
    scene: &Scene,
    props: &[Prop],
    object: &MapObject,
    placement: Placement,
) -> Vec<(CellPos, bool)> {
    let cells = footprint(object);
    let nature = props
        .iter()
        .any(|prop| prop.id == object.prop && is_vegetation(prop));
    let (width, height) = object.footprint();
    let others: Vec<_> = scene
        .objects()
        .iter()
        .filter(|o| {
            let (other_width, other_height) = o.footprint();
            o.id != object.id
                && object.pos.x < o.pos.x.saturating_add(other_width)
                && o.pos.x < object.pos.x.saturating_add(width)
                && object.pos.y < o.pos.y.saturating_add(other_height)
                && o.pos.y < object.pos.y.saturating_add(height)
        })
        .map(|o| {
            let (placement, surface) = rule(props, &o.prop);
            let overlaps = nature
                && placement == Placement::Floor
                && props
                    .iter()
                    .any(|prop| prop.id == o.prop && is_vegetation(prop));
            (o, placement, surface, overlaps)
        })
        .collect();
    let under = |cell: CellPos| others.iter().filter(move |(o, ..)| o.covers(cell));
    let against_wall = placement != Placement::AgainstWall
        || cells.iter().any(|&c| {
            neighbours(c)
                .into_iter()
                .flatten()
                .any(|n| scene.cell(n).is_some_and(|n| n.kind == CellKind::Wall))
        });
    cells
        .into_iter()
        .map(|cell| {
            let kind = scene.cell(cell).map(|c| c.kind);
            let ok = match placement {
                Placement::Floor | Placement::Ground | Placement::AgainstWall => {
                    (kind == Some(CellKind::Floor)
                        || (placement == Placement::Ground
                            || nature && placement == Placement::Floor)
                            && kind == Some(CellKind::Void))
                        && against_wall
                        && under(cell).all(|(_, p, _, overlap)| {
                            *overlap || *p == Placement::Rug || *p == Placement::InWall
                        })
                }
                Placement::Rug => {
                    kind == Some(CellKind::Floor)
                        && under(cell).all(|(_, p, _, _)| *p != Placement::Rug)
                }
                Placement::OnTop => {
                    under(cell).any(|(_, _, surface, _)| *surface)
                        && under(cell).all(|(_, p, _, _)| *p != Placement::OnTop)
                }
                Placement::InWall => {
                    kind == Some(CellKind::Wall)
                        && under(cell).all(|(_, p, _, _)| *p != Placement::InWall)
                }
                Placement::Crossing => {
                    matches!(kind, Some(CellKind::Floor | CellKind::Void))
                        && under(cell).all(|(_, p, ..)| *p == Placement::Rug)
                }
            };
            (cell, ok)
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VegetationDensity {
    Sparse,
    #[default]
    Normal,
    Dense,
    VeryDense,
}

impl VegetationDensity {
    pub const ALL: [Self; 4] = [Self::Sparse, Self::Normal, Self::Dense, Self::VeryDense];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Sparse => crate::tr!("Редко", "Sparse"),
            Self::Normal => crate::tr!("Средне", "Medium"),
            Self::Dense => crate::tr!("Густо", "Dense"),
            Self::VeryDense => crate::tr!("Очень густо", "Very dense"),
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    const fn percent(self) -> u32 {
        [8, 20, 42, 75][self as usize]
    }
}

/// Plans a deterministic scatter at the default density.
#[must_use]
pub fn undergrowth(
    scene: &Scene,
    pack: &crate::pack::TexturePack,
    cells: &[CellPos],
) -> Vec<NewObject> {
    undergrowth_at_density(scene, pack, cells, VegetationDensity::default())
}

/// Plans the same scatter used by both the on-map preview and the editor brush.
#[must_use]
pub fn undergrowth_at_density(
    scene: &Scene,
    pack: &crate::pack::TexturePack,
    cells: &[CellPos],
    density: VegetationDensity,
) -> Vec<NewObject> {
    let props = &pack.props;
    let palette: Vec<_> = props.iter().filter(|prop| is_vegetation(prop)).collect();
    if palette.is_empty() {
        return Vec::new();
    }
    let mut anchors: std::collections::HashSet<_> = scene
        .objects()
        .iter()
        .filter(|object| pack.prop(&object.prop).is_some_and(is_vegetation))
        .map(|object| object.pos)
        .collect();
    let mut planned = Vec::new();
    for &cell in cells {
        let seed = cell.x.wrapping_mul(0x9E37_79B9) ^ cell.y.wrapping_mul(0x85EB_CA6B);
        let mixed = (seed ^ (seed >> 16)).wrapping_mul(0x045D_9F3B);
        if mixed % 100 >= density.percent() || !anchors.insert(cell) {
            continue;
        }
        let prop = palette[((mixed >> 8) as usize) % palette.len()];
        let new = prop.place(cell, crate::scene::Rotation::R0);
        let object = ghost(&new);
        let footprint = footprint(&object);
        if footprint.iter().all(|pos| {
            scene
                .cell(*pos)
                .is_some_and(|cell| !pack.material_for(cell).flow)
        }) && fits(scene, props, &object, prop.placement)
        {
            planned.push(new);
        }
    }
    planned
}

/// The prop can stand where `object` says, every cell of it.
#[must_use]
pub fn fits(scene: &Scene, props: &[Prop], object: &MapObject, placement: Placement) -> bool {
    check(scene, props, object, placement)
        .iter()
        .all(|&(_, ok)| ok)
}

/// A wall may be drawn in the cell: nothing but in-wall props stands there.
#[must_use]
pub fn wall_allowed(scene: &Scene, props: &[Prop], cell: CellPos) -> bool {
    scene
        .objects()
        .iter()
        .filter(|o| o.covers(cell))
        .all(|o| rule(props, &o.prop).0 == Placement::InWall)
}

/// Props already on the map that stand where they could not be placed now.
#[must_use]
pub fn misplaced(scene: &Scene, props: &[Prop]) -> Vec<ObjectId> {
    scene
        .objects()
        .iter()
        .filter(|o| !fits(scene, props, o, rule(props, &o.prop).0))
        .map(|o| o.id)
        .collect()
}

/// The prop as it would stand once placed, to check before placing it.
#[must_use]
pub fn ghost(new: &NewObject) -> MapObject {
    MapObject {
        id: ObjectId(u32::MAX),
        prop: new.prop.clone(),
        pos: new.pos,
        width: new.width,
        height: new.height,
        rotation: new.rotation,
        blocks: new.blocks,
    }
}

/// The placed prop stands where its kind cannot: in a wall, off a table, over another prop.
#[must_use]
pub fn breaks_rules(scene: &Scene, props: &[Prop], id: ObjectId) -> bool {
    scene
        .objects()
        .iter()
        .find(|o| o.id == id)
        .is_some_and(|o| !fits(scene, props, o, rule(props, &o.prop).0))
}

/// Puts back every cell that became a wall or a door over a prop that cannot stand in a
/// wall, and gives those cells, for the GM window to flash red.
pub fn refuse_walls(before: &Scene, after: &mut Scene, props: &[Prop]) -> Vec<CellPos> {
    let solid = CellKind::is_partition;
    let grid = after.grid();
    let mut refused = Vec::new();
    for y in 0..grid.rows() {
        for x in 0..grid.cols() {
            let pos = CellPos::new(x, y);
            let (Some(old), Some(new)) = (before.cell(pos), after.cell(pos)) else {
                continue;
            };
            if solid(new.kind) && !solid(old.kind) && !wall_allowed(after, props, pos) {
                // The cell is inside the scene, so putting it back cannot fail.
                let _ = after.set_cell(pos, old);
                refused.push(pos);
            }
        }
    }
    refused
}

/// Where the pack's prop belongs and whether things stand on it; unknown props are floor props.
#[must_use]
pub fn rule(props: &[Prop], id: &str) -> (Placement, bool) {
    props
        .iter()
        .find(|p| p.id == id)
        .map_or((Placement::Floor, false), |p| (p.placement, p.surface))
}

/// The cells the prop covers, row by row.
fn footprint(object: &MapObject) -> Vec<CellPos> {
    let (w, h) = object.footprint();
    (object.pos.y..object.pos.y.saturating_add(h))
        .flat_map(|y| {
            (object.pos.x..object.pos.x.saturating_add(w)).map(move |x| CellPos::new(x, y))
        })
        .collect()
}

fn neighbours(c: CellPos) -> [Option<CellPos>; 4] {
    [
        c.x.checked_sub(1).map(|x| CellPos::new(x, c.y)),
        c.y.checked_sub(1).map(|y| CellPos::new(c.x, y)),
        Some(CellPos::new(c.x + 1, c.y)),
        Some(CellPos::new(c.x, c.y + 1)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::GridSize;
    use crate::scene::{Blocks, Cell, Rotation, ThemeId};

    /// An 8×6 room: walls round the edge, floor inside, a door in the left wall.
    fn room() -> Scene {
        let mut scene = Scene::new("room", GridSize::new(8, 6).unwrap(), ThemeId(0));
        for y in 0..6 {
            for x in 0..8 {
                let edge = x == 0 || y == 0 || x == 7 || y == 5;
                let kind = if edge {
                    CellKind::Wall
                } else {
                    CellKind::Floor
                };
                let cell = Cell {
                    kind,
                    ..Cell::default()
                };
                scene.set_cell(CellPos::new(x, y), cell).unwrap();
            }
        }
        let door = Cell {
            kind: CellKind::Door {
                open: false,
                secret: false,
            },
            ..Cell::default()
        };
        scene.set_cell(CellPos::new(0, 2), door).unwrap();
        scene
    }

    fn prop(id: &str, width: u32, height: u32, placement: Placement, surface: bool) -> Prop {
        Prop {
            id: id.into(),
            name: id.into(),
            name_en: None,
            category: "test".into(),
            file: format!("{id}.png"),
            width,
            height,
            blocks: Blocks::default(),
            placement,
            surface,
        }
    }

    fn props() -> Vec<Prop> {
        vec![
            prop("barrel", 1, 1, Placement::Floor, false),
            prop("table", 2, 1, Placement::Floor, true),
            prop("mug", 1, 1, Placement::OnTop, false),
            prop("sconce", 1, 1, Placement::InWall, false),
            prop("shelf", 2, 1, Placement::AgainstWall, false),
            prop("rug", 2, 2, Placement::Rug, false),
        ]
    }

    fn placement_of(id: &str) -> Placement {
        props()
            .into_iter()
            .find(|p| p.id == id)
            .map_or(Placement::Floor, |p| p.placement)
    }

    /// The prop as it would stand, not yet on the map.
    fn ghost(id: &str, x: u32, y: u32) -> MapObject {
        let p = props().into_iter().find(|p| p.id == id).unwrap();
        MapObject {
            id: ObjectId(u32::MAX),
            prop: p.id.clone(),
            pos: CellPos::new(x, y),
            width: p.width,
            height: p.height,
            rotation: Rotation::R0,
            blocks: p.blocks,
        }
    }

    fn put(scene: &mut Scene, id: &str, x: u32, y: u32) -> ObjectId {
        let p = props().into_iter().find(|p| p.id == id).unwrap();
        scene
            .add_object(NewObject {
                prop: p.id.clone(),
                pos: CellPos::new(x, y),
                width: p.width,
                height: p.height,
                rotation: Rotation::R0,
                blocks: p.blocks,
            })
            .unwrap()
    }

    fn can(scene: &Scene, id: &str, x: u32, y: u32) -> bool {
        fits(scene, &props(), &ghost(id, x, y), placement_of(id))
    }

    #[test]
    fn a_barrel_stands_on_floor_but_not_in_a_wall_or_a_door() {
        let scene = room();
        assert!(can(&scene, "barrel", 3, 3));
        assert!(!can(&scene, "barrel", 0, 3), "inside a wall");
        assert!(!can(&scene, "barrel", 0, 2), "in a doorway");
    }

    #[test]
    fn the_check_marks_each_cell_so_the_ghost_is_red_only_where_it_cannot_go() {
        let scene = room();
        let got = check(&scene, &props(), &ghost("table", 6, 2), Placement::Floor);
        assert_eq!(
            got,
            [(CellPos::new(6, 2), true), (CellPos::new(7, 2), false)]
        );
    }

    #[test]
    fn floor_props_do_not_overlap_but_a_rug_lies_under_them() {
        let mut scene = room();
        put(&mut scene, "barrel", 3, 3);
        assert!(!can(&scene, "barrel", 3, 3));
        assert!(
            !can(&scene, "table", 2, 3),
            "the table would cover the barrel"
        );
        assert!(can(&scene, "rug", 3, 2), "a rug lies under the barrel");
        put(&mut scene, "rug", 3, 2);
        assert!(!can(&scene, "rug", 4, 2), "rugs do not overlap");
        assert!(can(&scene, "barrel", 4, 2), "a barrel stands on the rug");
    }

    #[test]
    fn a_mug_needs_a_table_under_it() {
        let mut scene = room();
        assert!(!can(&scene, "mug", 3, 3), "on bare floor");
        put(&mut scene, "barrel", 5, 3);
        assert!(!can(&scene, "mug", 5, 3), "a barrel is no table");
        put(&mut scene, "table", 2, 3);
        assert!(can(&scene, "mug", 2, 3));
        assert!(can(&scene, "mug", 3, 3));
        put(&mut scene, "mug", 2, 3);
        assert!(!can(&scene, "mug", 2, 3), "one mug per cell");
    }

    #[test]
    fn a_sconce_goes_only_into_a_wall() {
        let mut scene = room();
        assert!(can(&scene, "sconce", 3, 0));
        assert!(!can(&scene, "sconce", 3, 3), "on the floor");
        assert!(!can(&scene, "sconce", 0, 2), "in the door");
        put(&mut scene, "sconce", 3, 0);
        assert!(!can(&scene, "sconce", 3, 0), "one per wall cell");
    }

    #[test]
    fn a_shelf_stands_against_a_wall() {
        let scene = room();
        assert!(can(&scene, "shelf", 2, 1), "along the top wall");
        assert!(!can(&scene, "shelf", 3, 3), "in the middle of the room");
        assert!(!can(&scene, "shelf", 3, 0), "inside the wall");
    }

    #[test]
    fn a_prop_being_moved_does_not_stand_in_its_own_way() {
        let mut scene = room();
        let id = put(&mut scene, "table", 2, 3);
        let mut moved = ghost("table", 3, 3);
        moved.id = id;
        assert!(fits(&scene, &props(), &moved, Placement::Floor));
    }

    #[test]
    fn walls_are_not_drawn_through_floor_props_but_go_round_sconces() {
        let mut scene = room();
        put(&mut scene, "barrel", 3, 3);
        put(&mut scene, "rug", 4, 1);
        put(&mut scene, "sconce", 3, 0);
        assert!(!wall_allowed(&scene, &props(), CellPos::new(3, 3)));
        assert!(!wall_allowed(&scene, &props(), CellPos::new(5, 2)), "a rug");
        assert!(wall_allowed(&scene, &props(), CellPos::new(3, 0)));
        assert!(wall_allowed(&scene, &props(), CellPos::new(2, 2)));
    }

    #[test]
    fn props_left_in_a_new_wall_are_called_out() {
        let mut scene = room();
        let barrel = put(&mut scene, "barrel", 3, 3);
        put(&mut scene, "table", 2, 1);
        assert_eq!(misplaced(&scene, &props()), []);
        let wall = Cell {
            kind: CellKind::Wall,
            ..Cell::default()
        };
        scene.set_cell(CellPos::new(3, 3), wall).unwrap();
        assert_eq!(misplaced(&scene, &props()), [barrel]);
    }

    #[test]
    fn a_wall_drawn_over_a_barrel_is_not_drawn_there_and_the_cell_is_named() {
        let mut before = room();
        put(&mut before, "barrel", 3, 3);
        put(&mut before, "sconce", 3, 0);
        let mut after = before.clone();
        let wall = Cell {
            kind: CellKind::Wall,
            ..Cell::default()
        };
        for x in 1..7 {
            after.set_cell(CellPos::new(x, 3), wall).unwrap();
        }
        let refused = refuse_walls(&before, &mut after, &props());
        assert_eq!(refused, [CellPos::new(3, 3)]);
        assert_eq!(
            after.cell(CellPos::new(3, 3)).unwrap().kind,
            CellKind::Floor
        );
        assert_eq!(after.cell(CellPos::new(4, 3)).unwrap().kind, CellKind::Wall);
        assert_eq!(after.cell(CellPos::new(3, 0)).unwrap().kind, CellKind::Wall);
    }

    #[test]
    fn a_ghost_checks_like_the_prop_and_a_moved_prop_can_break_the_rules() {
        let mut scene = room();
        let p = &props()[0];
        let new = p.place(CellPos::new(0, 3), Rotation::R0);
        assert!(!fits(&scene, &props(), &super::ghost(&new), p.placement));
        let id = put(&mut scene, "barrel", 3, 3);
        assert!(!breaks_rules(&scene, &props(), id));
        scene.move_object(id, CellPos::new(7, 3)).unwrap();
        assert!(breaks_rules(&scene, &props(), id));
    }

    #[test]
    fn unknown_props_count_as_floor_props() {
        let mut scene = room();
        scene
            .add_object(NewObject {
                prop: "lost".into(),
                pos: CellPos::new(3, 3),
                width: 1,
                height: 1,
                rotation: Rotation::R0,
                blocks: Blocks::default(),
            })
            .unwrap();
        assert!(!wall_allowed(&scene, &props(), CellPos::new(3, 3)));
        assert!(!can(&scene, "barrel", 3, 3));
    }
}

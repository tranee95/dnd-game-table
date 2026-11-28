//! A small built-in scene to try the table before the editor exists.

use crate::grid::{CellPos, GridSize};
use crate::light::{LightLevel, LightSource};
use crate::scene::{Cell, CellKind, Scene, ThemeId};

/// Door between the two rooms of [`demo_tavern`].
pub const DEMO_DOOR: CellPos = CellPos::new(14, 6);

/// Two rooms divided by a wall with a door, a torch in each room, darkness outside.
#[must_use]
pub fn demo_tavern() -> Scene {
    unimplemented!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::compute_lightmap;

    #[test]
    fn demo_is_a_valid_scene_with_a_closed_door_and_two_torches() {
        let s = demo_tavern();
        assert_eq!(s.validate(), Ok(()));
        assert_eq!(
            s.cell(DEMO_DOOR).unwrap().kind,
            CellKind::Door { open: false }
        );
        assert_eq!(s.lights().len(), 2);
        assert_eq!(s.ambient, LightLevel::Dark);
    }

    #[test]
    fn opening_the_door_lets_light_into_the_corridor() {
        let mut s = demo_tavern();
        let behind = CellPos::new(DEMO_DOOR.x + 1, DEMO_DOOR.y);
        let closed = compute_lightmap(&s, s.ambient, &s.light_sources());
        s.toggle_door(DEMO_DOOR).unwrap();
        let open = compute_lightmap(&s, s.ambient, &s.light_sources());
        assert!(open.get(behind) >= closed.get(behind));
        assert_ne!(open, closed);
    }
}

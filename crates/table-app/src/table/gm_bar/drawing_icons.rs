//! Original editor glyphs. All strokes share a 24-unit grid.
use table_core::{
    construction::{RoomKind, WallControl as C, WallShape as S},
    tools::Mode,
    walls::WallAxis::{Horizontal, Vertical},
};

pub(super) const STROKES: &[(C, &str)] = &[
    (
        C::Mode(Mode::WallFreehand),
        "M3 18 Q1 10 6 8 C13 4 4 21 12 16 Q14 15 15 12 M14 9 L15 6 20 1 23 4 18 9 14 10Z",
    ),
    (
        C::Mode(Mode::WallLine),
        "M7 17 17 7 M2 16H8V22H2Z M16 2H22V8H16Z",
    ),
    (
        C::Mode(Mode::WallRoom),
        "M8 21H3V3H21V21H16 M8 21V14 Q14 14 15 20 M4 8H10V4",
    ),
    (
        C::Mode(Mode::WallCorridor),
        "M3 22V6H21 M10 22V13H21 M15 2L20 2 M6.5 19V17 M6.5 13V10H9 M13 9.5H15 M19 9.5H21",
    ),
    (
        C::Kind(RoomKind::Building),
        "M2 11 12 2 22 11 M5 9V21H19V9 M10 21V14H14V21",
    ),
    (
        C::Kind(RoomKind::Natural),
        "M1 20 10 4 15 13 18 8 23 20Z M6 12 9 11 11 13 13 10",
    ),
    (C::Shape(S::Rectangle), "M3 5H21V19H3Z"),
    (
        C::Shape(S::Circle),
        "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12Z M12 12H12.2",
    ),
    (
        C::Shape(S::Ellipse),
        "M22 12A10 6.5 0 1 1 2 12A10 6.5 0 1 1 22 12Z",
    ),
    (C::Shape(S::Polygon), "M12 2 21 7 21 17 12 22 3 17 3 7Z"),
    (
        C::Shape(S::Points),
        "M5 6 10 13 M14 13 19 6 M5 19 10 15 M6 4A2 2 0 1 1 2 4A2 2 0 1 1 6 4Z M22 4A2 2 0 1 1 18 4A2 2 0 1 1 22 4Z M14 14A2 2 0 1 1 10 14A2 2 0 1 1 14 14Z M6 20A2 2 0 1 1 2 20A2 2 0 1 1 6 20Z",
    ),
    (
        C::Shape(S::Cave),
        "M2 20 3 12 7 5 13 3 19 7 22 15 21 20H16L15 14 12 11 9 13 7 20Z M8 5 10 8",
    ),
    (
        C::Floor,
        "M2 8 12 3 22 8 12 13Z M2 12 12 17 22 12 M2 16 12 21 22 16 M7 6 17 10 M7 10 17 6",
    ),
    (C::RemoveDividers, "M2 3H15V9H22V21H9V15H2Z"),
    (
        C::Round,
        "M4 21V12Q4 4 12 4H21 M4 8V4H8 M10 20V16Q10 10 16 10H20",
    ),
    (
        C::Axis(None),
        "M12 2V7 M2 12H7 M17 12H22 M12 17V22 M19 12A7 7 0 1 1 5 12A7 7 0 1 1 19 12Z M12 12H12.2",
    ),
    (
        C::Axis(Some(Horizontal)),
        "M2 12H22 M7 7 2 12 7 17 M17 7 22 12 17 17",
    ),
    (
        C::Axis(Some(Vertical)),
        "M12 2V22 M7 7 12 2 17 7 M7 17 12 22 17 17",
    ),
    (
        C::Restore,
        "M3 9V4H8 M3 9Q10 0 19 7 M2 12H22V21H2Z M2 16.5H22 M12 12V16 M7 17V21 M17 17V21",
    ),
];

pub(super) fn render(path: &str) -> Result<Vec<u8>, String> {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path fill="none" stroke="white" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" d="{path}"/></svg>"#
    );
    super::render_svg(svg.as_bytes(), super::ICON_RENDER)
}

#[test]
fn each_drawing_icon_has_visible_strokes() {
    for (action, path) in STROKES {
        assert!(
            render(path).is_ok_and(|rgba| rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 200)),
            "{action:?}"
        );
    }
}

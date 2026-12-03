//! Where the program's logo goes: over the start menu's buttons and in the middle of the
//! closed table curtain. The picture keeps its proportions wherever it is drawn.

use crate::registry::TileRect;
use crate::screens::{MARGIN, start_buttons};

/// The logo is never drawn wider than this over the start menu.
const START_LOGO_MAX_WIDTH: f32 = 640.0;
/// Room between the logo and the buttons, for the line asking where to start.
const START_LOGO_GAP: f32 = 48.0;
/// Share of the table the logo may take on the curtain.
const CURTAIN_LOGO_SHARE: (f32, f32) = (0.5, 0.4);

/// The largest size with the picture's proportions that fits in the box.
#[must_use]
pub fn fit(picture: (f32, f32), room: (f32, f32)) -> (f32, f32) {
    let (pw, ph) = picture;
    let (rw, rh) = room;
    if pw <= 0.0 || ph <= 0.0 || rw <= 0.0 || rh <= 0.0 {
        return (0.0, 0.0);
    }
    let scale = (rw / pw).min(rh / ph);
    (pw * scale, ph * scale)
}

/// The logo over the start menu: centred, between the top margin and the buttons.
#[must_use]
pub fn start_logo(width: f32, height: f32, picture: (f32, f32)) -> TileRect {
    let buttons_top = start_buttons(width, height)
        .first()
        .map_or(height, |(_, r)| r.y);
    let bottom = buttons_top - START_LOGO_GAP;
    let room = (
        (width - 2.0 * MARGIN).min(START_LOGO_MAX_WIDTH),
        bottom - MARGIN,
    );
    let (w, h) = fit(picture, room);
    TileRect {
        x: (width - w) / 2.0,
        y: bottom - h,
        w,
        h,
    }
}

/// Size of the logo on the closed curtain, for a table screen of this size.
#[must_use]
pub fn curtain_logo(width: f32, height: f32, picture: (f32, f32)) -> (f32, f32) {
    let (share_w, share_h) = CURTAIN_LOGO_SHARE;
    fit(picture, (width * share_w, height * share_h))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: (f32, f32) = (1600.0, 700.0);

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn fitting_keeps_the_proportions() {
        let (w, h) = fit(PICTURE, (800.0, 800.0));
        assert!(
            close(w, 800.0) && close(h, 350.0),
            "wide box limits by width"
        );
        let (w, h) = fit(PICTURE, (2000.0, 175.0));
        assert!(
            close(w, 400.0) && close(h, 175.0),
            "low box limits by height"
        );
    }

    #[test]
    fn nothing_fits_in_no_room() {
        assert_eq!(fit(PICTURE, (0.0, 100.0)), (0.0, 0.0));
        assert_eq!(fit(PICTURE, (100.0, -5.0)), (0.0, 0.0));
        assert_eq!(fit((0.0, 0.0), (100.0, 100.0)), (0.0, 0.0));
    }

    #[test]
    fn the_start_logo_sits_centred_above_the_buttons() {
        for (width, height) in [(1280.0, 720.0), (1920.0, 1080.0), (1366.0, 768.0)] {
            let logo = start_logo(width, height, PICTURE);
            let first = start_buttons(width, height)[0].1;
            assert!(
                logo.y >= MARGIN - 0.01,
                "below the top margin at {width}×{height}"
            );
            assert!(
                logo.y + logo.h + START_LOGO_GAP <= first.y + 0.01,
                "room for the question above the buttons at {width}×{height}"
            );
            assert!(close(logo.x + logo.w / 2.0, width / 2.0), "centred");
            assert!(
                close(logo.w / logo.h, PICTURE.0 / PICTURE.1),
                "not stretched"
            );
            assert!(logo.w <= START_LOGO_MAX_WIDTH + 0.01);
            assert!(logo.h > 150.0, "big enough to read at {width}×{height}");
        }
    }

    #[test]
    fn the_start_logo_touches_the_buttons_space_from_below() {
        // On a tall window the width is the limit and the logo hangs just over the question.
        let logo = start_logo(1920.0, 1080.0, PICTURE);
        let first = start_buttons(1920.0, 1080.0)[0].1;
        assert!(close(logo.w, START_LOGO_MAX_WIDTH));
        assert!(close(logo.y + logo.h + START_LOGO_GAP, first.y));
    }

    #[test]
    fn a_tiny_window_hides_the_start_logo() {
        let logo = start_logo(300.0, 200.0, PICTURE);
        assert!(logo.w >= 0.0 && logo.h >= 0.0);
        assert!(logo.h < 1.0, "no room above the buttons");
    }

    #[test]
    fn the_curtain_logo_takes_a_share_of_the_table() {
        let (w, h) = curtain_logo(3840.0, 2160.0, PICTURE);
        assert!(
            close(w, 1920.0) && close(h, 840.0),
            "half the width of a 4K table"
        );
        let (w, h) = curtain_logo(1000.0, 1000.0, PICTURE);
        assert!(close(w, 500.0), "half a square table's width, {w}×{h}");
        let (w, h) = curtain_logo(4000.0, 1000.0, PICTURE);
        assert!(
            close(h, 400.0),
            "two fifths of a wide table's height, {w}×{h}"
        );
    }
}

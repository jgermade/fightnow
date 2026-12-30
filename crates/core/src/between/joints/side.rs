//! A foot seen from the side, with the instep up and the toes to the left. No drawing of the game has it like this for a leg that
//! goes up: somebody has drawn it for here, with the pens of the skin.

use super::Point;

/// The place of the first point, from the ankle.
pub(super) const START: Point = (-18, -5);

/// Each point is a pen, and there is nothing where there is a dot.
#[rustfmt::skip]
pub(super) const ROWS: [&[u8; 22]; 11] = [
    b"..........22222.......",
    b".......222111112222222",
    b".....32111111111111111",
    b".222311111111111111111",
    b"2111411122222111111111",
    b"1111422233333222112222",
    b"5555433344443322222333",
    b"....454455555333333345",
    b"......55.....33333355.",
    b".............553335...",
    b"...............555....",
];

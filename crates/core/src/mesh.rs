//! What the original draws with one point of every two, as it cannot mix two colors, to be seen as something transparent.
//!
//! In such a drawing each point has nothing at its four sides, and something at its corners. The lines and the edges of the
//! rest do not have that, so nothing has to say which drawings are of this kind: it is seen in them.

use crate::palette::Rgb;

const SIDES: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
/// Two corners of the same side.
const CORNERS: [[(i32, i32); 2]; 4] =
    [[(-1, -1), (1, -1)], [(1, -1), (1, 1)], [(1, 1), (-1, 1)], [(-1, 1), (-1, -1)]];

/// Whether there is one of the points of a mesh in a place. `at` says whether there is something in one, or nothing if it is
/// out of the drawing.
fn is_point(at: &impl Fn(i32, i32) -> Option<bool>, (x, y): (i32, i32)) -> bool {
    let has = |i: i32, j: i32| at(x + i, y + j) == Some(true);
    if !has(0, 0) {
        return false;
    }
    let mut touched = SIDES.into_iter().filter(|&(i, j)| has(i, j));
    // Where a mesh ends in something solid, it goes on at the other side. A point that only sticks out of it has nothing there.
    if let Some((i, j)) = touched.next() {
        if touched.next().is_some() {
            return false;
        }
        let corner = |side: i32| (if i == 0 { side } else { -i }, if j == 0 { side } else { -j });
        // One of them can be in the drawing beside this one, and then there has to be another point farther away.
        return match [corner(-1), corner(1)].map(|(i, j)| at(x + i, y + j)) {
            [Some(one), Some(other)] => one && other,
            [one, other] => one.or(other) == Some(true) && has(-2 * i, -2 * j),
        };
    }
    // A thin line goes through two opposite corners, but not through two of the same side.
    if CORNERS.iter().any(|two| two.iter().all(|&(i, j)| has(i, j))) {
        return true;
    }
    // Only the last column or row of a mesh can be in a drawing, with the rest in the one beside it.
    let is_out = |i: i32, j: i32| at(x + i, y + j).is_none();
    let is_edge = |(i, j): (i32, i32)| is_out(i, j) && (has(2 * j, 2 * i) || has(-2 * j, -2 * i));
    if SIDES.into_iter().any(is_edge) {
        return true;
    }
    // In the corner of a drawing there is only one.
    let inside = |one: bool, other: bool| i32::from(one) - i32::from(other);
    let (i, j) = (inside(is_out(-1, 0), is_out(1, 0)), inside(is_out(0, -1), is_out(0, 1)));
    i != 0 && j != 0 && has(i, j) && has(2 * i, 0) && has(0, 2 * j)
}

/// If a place is of a mesh, where the point is whose color it has: itself, or one at its side.
pub(crate) fn find(
    at: impl Fn(i32, i32) -> Option<bool>,
    (x, y): (i32, i32),
) -> Option<(i32, i32)> {
    if at(x, y)? {
        return is_point(&at, (x, y)).then_some((x, y));
    }
    let mut points =
        SIDES.map(|(i, j)| (x + i, y + j)).into_iter().filter(|one| is_point(&at, *one));
    let first = points.next()?;
    points.next().map(|_| first)
}

/// Whether a row can have a part of a mesh: three pixels in which there is something, nothing and something, or the opposite.
/// The first bits are of its first pixels.
pub(crate) fn may_have(row: u64) -> bool {
    let changes = row ^ row << 1;
    changes & changes << 1 != 0
}

/// Two colors together.
pub(crate) fn blend(one: Rgb, other: Rgb) -> Rgb {
    core::array::from_fn(|i| (u16::from(one[i]) + u16::from(other[i])).div_ceil(2) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{string::String, vec::Vec};

    /// Each pixel of a drawing: `o` is a point of a mesh, `.` a hole of one, and the rest is as it was.
    fn seen(rows: &[&str]) -> Vec<String> {
        let at = |x: i32, y: i32| {
            let row = rows.get(usize::try_from(y).ok()?)?.as_bytes();
            row.get(usize::try_from(x).ok()?).map(|one| *one == b'#')
        };
        let pixel = |x: i32, y: i32| match (at(x, y), find(at, (x, y))) {
            (Some(true), Some(_)) => 'o',
            (_, Some(_)) => '.',
            (Some(true), None) => '#',
            _ => ' ',
        };
        let row = |y: usize| (0..rows[y].len()).map(|x| pixel(x as i32, y as i32)).collect();
        (0..rows.len()).map(row).collect()
    }

    #[test]
    fn a_mesh_is_seen_whole() {
        // What is solid ends in a straight line.
        let mesh = ["# # ###", " # # ##", "# # ###", " # # ##"];
        assert_eq!(seen(&mesh), ["o.o.o##", ".o.o.##", "o.o.o##", ".o.o.##"]);
        assert_eq!(seen(&["# # ", " # #", "# # ", " # #"]), ["o.o.", ".o.o", "o.o.", ".o.o"]);
    }

    #[test]
    fn the_last_column_can_be_alone_in_another_drawing() {
        assert_eq!(seen(&["#   ", "    ", "#   ", "    "]), ["o   ", ".   ", "o   ", "    "]);
    }

    #[test]
    fn lines_and_edges_are_not_a_mesh() {
        for one in [
            ["#    ", " #   ", "  #  ", "   # "],
            ["#    ", "##   ", "###  ", "#### "],
            ["       ", " # # ##", " # # ##", "       "],
            ["       ", " # # # ", " # # # ", "       "],
            ["      ", " #  # ", "######", "######"],
        ] {
            assert_eq!(seen(&one), one);
        }
    }

    #[test]
    fn only_a_row_with_single_pixels_may_have_a_mesh() {
        assert!(may_have(0b101) && may_have(0b1101100));
        assert!(!may_have(0b1100) && !may_have(0b111100110) && !may_have(0));
    }
}

//! Drawings of the fighters, apart from the screen.

use super::motion::around;
use crate::video::{Object, TRANSPARENT_PEN, each_tile};
use alloc::{vec, vec::Vec};

/// Where there is no drawing.
pub(super) const NOTHING: u16 = u16::MAX;
/// How many times larger the drawings are when they turn or move by parts of a point.
pub(super) const LARGER: usize = 4;
/// How many parts of a point the places are counted in.
pub(super) const FINE: i32 = 64;

/// A drawing. Its place is counted from the point between the feet, and it looks to the left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Art {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) width: usize,
    pub(super) height: usize,
    /// The palette of each point in the high bits, and its pen in the four low ones.
    pub(super) dots: Vec<u16>,
}

impl Art {
    /// Where the feet are when the objects are listed, so that nothing is out.
    pub(super) const ORIGIN: u16 = 256;

    /// Draws a list of objects, where the first ones are in front.
    pub(super) fn new(graphics: &[u8], objects: &[Object]) -> Self {
        let origin = i32::from(Self::ORIGIN);
        let mut tiles = Vec::new();
        for object in objects.iter().rev() {
            each_tile(graphics, *object, |pens, x, y| {
                let place = |at: u16| i32::from(at & 0x1FF) - origin;
                tiles.push((pens, place(x), place(y), object.attributes));
            });
        }
        let side = crate::video::TILE;
        let least = |all: &mut dyn Iterator<Item = i32>| all.min().unwrap_or(0);
        let (left, top) = (
            least(&mut tiles.iter().map(|tile| tile.1)),
            least(&mut tiles.iter().map(|tile| tile.2)),
        );
        let most = |all: &mut dyn Iterator<Item = i32>| all.max().map_or(0, |at| at + side as i32);
        let width = (most(&mut tiles.iter().map(|tile| tile.1)) - left) as usize;
        let height = (most(&mut tiles.iter().map(|tile| tile.2)) - top) as usize;
        let mut dots = vec![NOTHING; width * height];
        for (pens, x, y, attributes) in tiles {
            let start = (y - top) as usize * width + (x - left) as usize;
            for (i, pen) in pens.iter().enumerate().filter(|(_, pen)| **pen != TRANSPARENT_PEN) {
                let turned =
                    |at: usize, flip: u16| if attributes & flip != 0 { side - 1 - at } else { at };
                let x = turned(i % side, crate::video::FLIP_X);
                let y = turned(i / side, crate::video::FLIP_Y);
                dots[start + y * width + x] = (attributes & 0x1F) << 4 | u16::from(*pen);
            }
        }
        Self { left, top, width, height, dots }
    }

    /// The palette and pen of each point, with its place.
    pub(crate) fn dots(&self) -> impl Iterator<Item = (i32, i32, u16)> {
        self.dots.iter().enumerate().filter(|(_, dot)| **dot != NOTHING).map(|(i, dot)| {
            ((i % self.width) as i32 + self.left, (i / self.width) as i32 + self.top, *dot)
        })
    }

    /// Where the point is that is in a position.
    pub(super) fn place(&self, i: usize) -> (i32, i32) {
        ((i % self.width) as i32 + self.left, (i / self.width) as i32 + self.top)
    }

    pub(super) fn get(&self, x: i32, y: i32) -> u16 {
        let (x, y) = (x - self.left, y - self.top);
        let is_in = (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y);
        if is_in { self.dots[y as usize * self.width + x as usize] } else { NOTHING }
    }

    /// Takes away the few points that are alone, and fills the holes of only one.
    pub(super) fn tidy(&mut self) {
        const FEW: usize = 12;
        let (width, count) = (self.width, self.dots.len());
        let mut is_seen = vec![false; count];
        for start in 0..count {
            if self.dots[start] == NOTHING || is_seen[start] {
                continue;
            }
            is_seen[start] = true;
            let mut piece = vec![start];
            let mut next = 0;
            while next < piece.len() {
                for place in around(piece[next], width, count) {
                    if self.dots[place] != NOTHING && !is_seen[place] {
                        is_seen[place] = true;
                        piece.push(place);
                    }
                }
                next += 1;
            }
            if piece.len() < FEW {
                piece.iter().for_each(|place| self.dots[*place] = NOTHING);
            }
        }
        for i in width..count.saturating_sub(width) {
            let sides = [i - 1, i + 1, i - width, i + width].map(|side| self.dots[side]);
            if self.dots[i] == NOTHING && sides.iter().all(|side| *side != NOTHING) {
                self.dots[i] = sides[0];
            }
        }
    }

    /// Without the empty lines at its sides.
    fn frame(&self) -> [i32; 4] {
        let mut frame = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for (i, _) in self.dots.iter().enumerate().filter(|(_, dot)| **dot != NOTHING) {
            let (x, y) = ((i % self.width) as i32 + self.left, (i / self.width) as i32 + self.top);
            frame = [frame[0].min(x), frame[1].min(y), frame[2].max(x + 1), frame[3].max(y + 1)];
        }
        frame
    }

    /// Two drawings with the same place and size, which is of whole pairs of blocks, and with something empty around. There
    /// is nothing if one of them is empty.
    pub(super) fn together(one: &Self, other: &Self) -> Option<[Self; 2]> {
        const AROUND: i32 = 8;
        let (a, b) = (one.frame(), other.frame());
        if a[0] > a[2] || b[0] > b[2] {
            return None;
        }
        let (left, top) = (a[0].min(b[0]) - AROUND, a[1].min(b[1]) - AROUND);
        let size = |i: usize, start: i32| (a[i].max(b[i]) + AROUND - start + 7) as usize / 8 * 8;
        let (width, height) = (size(2, left), size(3, top));
        Some([one, other].map(|art| {
            let dot = |i: usize| art.get(left + (i % width) as i32, top + (i / width) as i32);
            Self { left, top, width, height, dots: (0..width * height).map(dot).collect() }
        }))
    }

    /// The place of a drawing with more of it around, for what goes out of it on its way. There is nothing in it.
    pub(super) fn with_room(&self) -> Self {
        const ROOM: usize = 24;
        Self {
            left: self.left - ROOM as i32,
            top: self.top - ROOM as i32,
            width: self.width + 2 * ROOM,
            height: self.height + 2 * ROOM,
            dots: Vec::new(),
        }
    }

    /// The same drawing with four times as many points to each side, and diagonal edges.
    pub(super) fn larger(&self) -> Vec<u16> {
        let half = doubled(&self.dots, self.width);
        doubled(&half, 2 * self.width)
    }

    /// A drawing of the same place and size, where `from` says which place of `larger` each part of a point is.
    pub(super) fn sampled(
        &self,
        larger: &[u16],
        mut from: impl FnMut(usize) -> Option<[i32; 3]>,
    ) -> Vec<u16> {
        const PART: i32 = FINE / LARGER as i32;
        let (width, height) = ((self.width * LARGER) as i32, (self.height * LARGER) as i32);
        let point = |place: usize| {
            // Where the first part of the point comes from, and how much each one turns.
            let Some([start_x, start_y, turn]) = from(place) else { return NOTHING };
            let (cos, sin) = if turn == 0 { (UNIT, 0) } else { (sine(turn + 900), sine(turn)) };
            let mut parts = [NOTHING; LARGER * LARGER];
            for (i, part) in parts.iter_mut().enumerate() {
                let (x, y) = ((i % LARGER) as i32 * PART, (i / LARGER) as i32 * PART);
                let x_from = (start_x + (x * cos + y * sin) / UNIT).div_euclid(PART);
                let y_from = (start_y + (y * cos - x * sin) / UNIT).div_euclid(PART);
                if (0..width).contains(&x_from) && (0..height).contains(&y_from) {
                    *part = larger[(y_from * width + x_from) as usize];
                }
            }
            most_common(&parts)
        };
        (0..self.width * self.height).map(point).collect()
    }
}

/// The dot that is in more places, or nothing if most of them are empty.
pub(super) fn most_common(parts: &[u16; LARGER * LARGER]) -> u16 {
    if parts.iter().all(|part| *part == parts[0]) {
        return parts[0];
    }
    if 2 * parts.iter().filter(|part| **part == NOTHING).count() > parts.len() {
        return NOTHING;
    }
    let mut best = (0, NOTHING);
    for part in parts.iter().filter(|part| **part != NOTHING) {
        let count = parts.iter().filter(|other| *other == part).count();
        if count > best.0 {
            best = (count, *part);
        }
    }
    best.1
}

/// Twice as many points to each side. A corner between two that are the same takes them, as in *Scale2x*.
fn doubled(dots: &[u16], width: usize) -> Vec<u16> {
    let height = dots.len() / width;
    let mut out = vec![NOTHING; 4 * dots.len()];
    for (i, &dot) in dots.iter().enumerate() {
        let (x, y) = (i % width, i / width);
        let up = if y > 0 { dots[i - width] } else { dot };
        let down = if y + 1 < height { dots[i + width] } else { dot };
        let left = if x > 0 { dots[i - 1] } else { dot };
        let right = if x + 1 < width { dots[i + 1] } else { dot };
        let mut corners = [dot; 4];
        if up != down && left != right {
            let sides = [(left, up), (up, right), (left, down), (down, right)];
            for (corner, (one, other)) in corners.iter_mut().zip(sides) {
                if one == other {
                    *corner = one;
                }
            }
        }
        let place = 4 * width * y + 2 * x;
        out[place..place + 2].copy_from_slice(&corners[..2]);
        out[place + 2 * width..][..2].copy_from_slice(&corners[2..]);
    }
    out
}

/// What a sine of one is.
pub(super) const UNIT: i32 = 1 << 12;

/// The sine of an angle in tenths of a degree (*Bhaskara*'s formula).
pub(super) fn sine(angle: i32) -> i32 {
    let angle = i64::from(angle.rem_euclid(3600));
    let (angle, sign) = if angle < 1800 { (angle, 1) } else { (angle - 1800, -1) };
    let both = angle * (1800 - angle);
    (sign * 4 * both * i64::from(UNIT) / (4_050_000 - both)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sines_are_near_the_real_ones() {
        // Of 30, 45 and 60 degrees, and of the same ones further on.
        for (angle, real) in [(300, 2048), (450, 2896), (600, 3547)] {
            for (turned, sign) in
                [(angle, 1), (1800 - angle, 1), (angle - 1800, -1), (3600 - angle, -1)]
            {
                assert!((sine(turned) - sign * real).abs() < 8, "{turned}");
            }
        }
        assert_eq!([0, 900, 1800, 2700].map(sine), [0, UNIT, 0, -UNIT]);
    }

    #[test]
    fn two_drawings_get_the_same_frame() {
        let one = Art { left: 0, top: 0, width: 2, height: 1, dots: vec![5, NOTHING] };
        let other = Art { left: 6, top: -3, width: 1, height: 1, dots: vec![7] };
        let [a, b] = Art::together(&one, &other).unwrap();
        assert_eq!((a.left, a.top, a.width, a.height), (-8, -11, 24, 24));
        assert_eq!((a.width, a.height, a.left, a.top), (b.width, b.height, b.left, b.top));
        assert_eq!((a.get(0, 0), a.get(1, 0), b.get(6, -3)), (5, NOTHING, 7));
        assert!(Art::together(&one, &Art { dots: vec![NOTHING], ..other }).is_none());
    }

    #[test]
    fn tidying_takes_the_loose_points_and_fills_the_small_holes() {
        let mut dots = vec![NOTHING; 16 * 16];
        (2..8).for_each(|y| (2..8).for_each(|x| dots[y * 16 + x] = 4));
        let whole = dots.clone();
        // A hole of one point.
        dots[4 * 16 + 4] = NOTHING;
        // Two points that are alone.
        (12..14).for_each(|x| dots[12 * 16 + x] = 6);
        let mut art = Art { left: 0, top: 0, width: 16, height: 16, dots };
        art.tidy();
        assert!(art.dots == whole);
        // One of two points stays.
        (4..6).for_each(|x| art.dots[5 * 16 + x] = NOTHING);
        let before = art.dots.clone();
        art.tidy();
        assert!(art.dots == before);
    }

    #[test]
    fn a_drawing_that_does_not_move_is_the_same() {
        let dots = (0..64).map(|i| if i % 9 < 5 { i as u16 % 3 } else { NOTHING }).collect();
        let art = Art { left: 0, top: 0, width: 8, height: 8, dots };
        let part = FINE / LARGER as i32 / 2;
        let from = |i: usize| Some([(i % 8) as i32 * FINE + part, (i / 8) as i32 * FINE + part, 0]);
        // The diagonal edges of the large one are not enough to change any point.
        assert_eq!(art.sampled(&art.larger(), from), art.dots);
    }
}

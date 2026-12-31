//! Smoothing of the picture, so that its edges are not made of squares.
//!
//! Each element is smoothed on its own: what is in front of everything, each sprite palette (which
//! is each fighter), and the stage. So the outline of a fighter never depends on what is behind.
//! The method is xBR-lv2, by Hyllian, as `nativemd` applies it to its elements: the colors around
//! each corner of a pixel say whether an edge goes through it, and with which slope. Then that
//! part of the pixel takes the color of the other side.

use crate::{between::Betweens, palette::Rgb};
use alloc::vec::Vec;

/// How the edges are drawn. The game is the same with all of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Smoothing {
    /// As the arcade.
    #[default]
    Off,
    /// The same pixels, with their edges mixed with what is next to them.
    Soft,
    /// With 2, 3 or 4 times as many pixels to each side.
    Double,
    /// See [`Double`](Self::Double).
    Triple,
    /// See [`Double`](Self::Double).
    Quadruple,
}

impl Smoothing {
    /// All of them.
    pub const ALL: [Self; 5] = [Self::Off, Self::Soft, Self::Double, Self::Triple, Self::Quadruple];

    /// How many pixels each one of the arcade has, to each side.
    pub fn scale(self) -> usize {
        match self {
            Self::Off | Self::Soft => 1,
            Self::Double => 2,
            Self::Triple => 3,
            Self::Quadruple => 4,
        }
    }
}

/// How a picture is seen, besides how much of the stage. The game is the same in all of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    /// How the edges are drawn.
    pub smoothing: Smoothing,
    /// What the arcade draws with one point of every two is transparent, and so are the shadows.
    pub blends: bool,
    /// The fighters move between their drawings in every picture, in the games that came from *Street Fighter II*.
    pub between: bool,
}

impl From<Smoothing> for Look {
    fn from(smoothing: Smoothing) -> Self {
        Self { smoothing, ..Self::default() }
    }
}

/// Where a picture is drawn, pixel by pixel.
pub(crate) trait Canvas {
    /// Whether there are transparent things.
    fn blends(&self) -> bool;

    /// A pixel with only one thing.
    fn put(&mut self, place: usize, color: Rgb);

    /// A pixel of the fight: what the stage has over the sprites, a sprite with its palette, and
    /// the stage.
    fn put_layers(
        &mut self,
        place: usize,
        front: impl FnOnce() -> Option<Rgb>,
        sprite: impl FnOnce() -> Option<(Rgb, u8)>,
        back: impl FnOnce() -> Rgb,
    );
}

/// A picture as the arcade shows it, in RGBA.
pub(crate) struct Plain<'a> {
    picture: &'a mut [u8],
    blends: bool,
}

impl<'a> Plain<'a> {
    pub(crate) fn new(picture: &'a mut [u8], blends: bool) -> Self {
        Self { picture, blends }
    }
}

impl Canvas for Plain<'_> {
    fn blends(&self) -> bool {
        self.blends
    }

    fn put(&mut self, place: usize, [red, green, blue]: Rgb) {
        self.picture[4 * place..][..4].copy_from_slice(&[red, green, blue, 255]);
    }

    fn put_layers(
        &mut self,
        place: usize,
        front: impl FnOnce() -> Option<Rgb>,
        sprite: impl FnOnce() -> Option<(Rgb, u8)>,
        back: impl FnOnce() -> Rgb,
    ) {
        let color = front().or_else(|| sprite().map(|(color, _)| color)).unwrap_or_else(back);
        self.put(place, color);
    }
}

const FRONT: usize = 0;
const SPRITES: usize = 1;
const BACK: usize = 2;
const LAYERS: usize = 3;

/// One pixel of a layer: its color, and the element that it belongs to in the last byte. That one
/// is zero if there is nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Dot(u32);

/// The color of a pixel so that the difference between two is only a subtraction for each value.
type Weights = [i32; 3];

impl Dot {
    fn new([red, green, blue]: Rgb, element: u8) -> Self {
        Self(u32::from_le_bytes([red, green, blue, element]))
    }

    fn color(self) -> Rgb {
        let [red, green, blue, _] = self.0.to_le_bytes();
        [red, green, blue]
    }

    fn is_nothing(self) -> bool {
        self.element() == 0
    }

    fn element(self) -> u32 {
        self.0 >> 24
    }

    fn weights(self) -> Weights {
        let [red, green, blue] = self.color().map(i32::from);
        [
            48 * (77 * red + 150 * green + 29 * blue),
            7 * (-43 * red - 85 * green + 128 * blue),
            6 * (128 * red - 107 * green - 21 * blue),
        ]
    }
}

/// A pixel of the smooth picture, and how much of it is seen: 256 is everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fine {
    color: Rgb,
    element: u8,
    cover: u16,
}

impl Fine {
    fn new(dot: Dot) -> Self {
        let element = dot.element() as u8;
        Self { color: dot.color(), element, cover: if element == 0 { 0 } else { 256 } }
    }

    /// Takes a part of a pixel, out of 256.
    fn take(&mut self, other: Self, part: u16) {
        if self.element == other.element {
            self.color = mixed(self.color, other.color, part);
            self.cover += ((256 - self.cover) * part + 128) >> 8;
        } else if other.element == 0 {
            self.cover = (self.cover * (256 - part) + 128) >> 8;
        } else if self.element == 0 {
            *self = Self { cover: part, ..other };
        } else if part >= 128 {
            // Two elements are not mixed.
            *self = other;
        }
    }
}

/// A color with a part of another one, out of 256.
fn mixed(one: Rgb, other: Rgb, part: u16) -> Rgb {
    let mix = |i: usize| {
        ((u16::from(one[i]) * (256 - part) + u16::from(other[i]) * part + 128) >> 8) as u8
    };
    [mix(0), mix(1), mix(2)]
}

/// Most pixels that one becomes.
const BLOCK: usize = 16;
/// The pixels around one, two to each side.
const AROUND: usize = 25;

/// The place of a corner of a square, turned until it is the last one.
const fn turned(row: usize, column: usize, side: usize, turns: usize) -> usize {
    let (mut row, mut column, mut turn) = (row, column, 0);
    while turn < turns {
        (row, column) = (side - 1 - column, row);
        turn += 1;
    }
    row * side + column
}

const fn turned_squares<const SIZE: usize>(side: usize) -> [[usize; SIZE]; 4] {
    let mut squares = [[0; SIZE]; 4];
    let mut place = 0;
    while place < 4 * SIZE {
        let (turns, at) = (place / SIZE, place % SIZE);
        squares[turns][at] = turned(at / side, at % side, side, turns);
        place += 1;
    }
    squares
}

/// The same for the pixels around one, by row and column.
const AROUND_TURNED: [[(usize, usize); AROUND]; 4] = {
    let places: [[usize; AROUND]; 4] = turned_squares(5);
    let mut around = [[(0, 0); AROUND]; 4];
    let mut place = 0;
    while place < 4 * AROUND {
        let one = places[place / AROUND][place % AROUND];
        around[place / AROUND][place % AROUND] = (one / 5, one % 5);
        place += 1;
    }
    around
};
const DOUBLE_TURNED: [[usize; 4]; 4] = turned_squares(2);
const TRIPLE_TURNED: [[usize; 9]; 4] = turned_squares(3);
const QUADRUPLE_TURNED: [[usize; 16]; 4] = turned_squares(4);

/// The slope of an edge that goes through a corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slope {
    /// It may not be an edge.
    Faint,
    Diagonal,
    Shallow,
    Steep,
    Both,
}

/// How a corner of a pixel is cut, in four bits: zero if it is not, or the slope and which one of
/// the two pixels next to it is at the other side.
fn cut(slope: Slope, is_right: bool) -> u16 {
    1 + 2 * slope as u16 + u16::from(is_right)
}

fn read_cut(cut: u16) -> Option<(Slope, bool)> {
    const SLOPES: [Slope; 5] =
        [Slope::Faint, Slope::Diagonal, Slope::Shallow, Slope::Steep, Slope::Both];
    let cut = (cut & 0xF).checked_sub(1)?;
    Some((SLOPES[usize::from(cut / 2)], cut % 2 != 0))
}

/// What each pixel of the block takes from the other side of the edge: row, column and part. The
/// corner is the last pixel.
fn parts(scale: usize, slope: Slope) -> &'static [(usize, usize, u16)] {
    match (scale, slope) {
        (2, Slope::Both) => &[(1, 1, 224), (1, 0, 64), (0, 1, 64)],
        (2, Slope::Shallow) => &[(1, 1, 192), (1, 0, 64)],
        (2, Slope::Steep) => &[(1, 1, 192), (0, 1, 64)],
        (2, _) => &[(1, 1, 128)],
        (3, Slope::Faint) => &[(2, 2, 128)],
        (3, Slope::Both) => &[(2, 2, 256), (2, 1, 192), (1, 2, 192), (2, 0, 64), (0, 2, 64)],
        (3, Slope::Shallow) => &[(2, 2, 256), (2, 1, 192), (1, 2, 64), (2, 0, 64)],
        (3, Slope::Steep) => &[(2, 2, 256), (1, 2, 192), (2, 1, 64), (0, 2, 64)],
        (3, _) => &[(2, 2, 224), (1, 2, 32), (2, 1, 32)],
        (_, Slope::Faint) => &[(3, 3, 128)],
        (_, Slope::Both) => &[
            (3, 3, 256),
            (3, 2, 256),
            (2, 3, 256),
            (3, 1, 192),
            (1, 3, 192),
            (3, 0, 64),
            (0, 3, 64),
            (2, 2, 64),
        ],
        (_, Slope::Shallow) => {
            &[(3, 3, 256), (3, 2, 256), (2, 3, 192), (3, 1, 192), (2, 2, 64), (3, 0, 64)]
        }
        (_, Slope::Steep) => {
            &[(3, 3, 256), (2, 3, 256), (3, 2, 192), (1, 3, 192), (2, 2, 64), (0, 3, 64)]
        }
        _ => &[(3, 3, 256), (2, 3, 128), (3, 2, 128)],
    }
}

/// How different two pixels are.
fn difference((one, from): (Dot, Weights), (two, to): (Dot, Weights)) -> i32 {
    if one.element() != two.element() {
        return APART;
    }
    ((from[0] - to[0]).abs() + (from[1] - to[1]).abs() + (from[2] - to[2]).abs()) >> 8
}

/// The difference between those of two elements.
const APART: i32 = 100_000;
/// Pixels that a layer has around the picture, the same as in its border.
const MARGIN: usize = 3;

/// One of the layers of a picture.
#[derive(Debug, Clone, Default)]
struct Layer {
    /// With the margins.
    stride: usize,
    dots: Vec<Dot>,
    weights: Vec<Weights>,
    is_used: bool,
    /// For each pixel and the three to its right and below: how far the first one is from the last
    /// one, and the other two between them.
    distances: Vec<[i32; 2]>,
    /// The four corners of each pixel. See [`cut`].
    cuts: Vec<u16>,
}

impl Layer {
    fn clear(&mut self, width: usize, height: usize) {
        self.stride = width + 2 * MARGIN;
        self.is_used = false;
        self.dots.clear();
        self.dots.resize(self.stride * (height + 2 * MARGIN), Dot::default());
    }

    fn place(&self, x: usize, y: usize) -> usize {
        (y + MARGIN) * self.stride + x + MARGIN
    }

    fn fill_margins(&mut self) {
        let stride = self.stride;
        let last = self.dots.len() / stride - MARGIN - 1;
        for row in self.dots[MARGIN * stride..(last + 1) * stride].chunks_exact_mut(stride) {
            let ends = [row[MARGIN], row[stride - MARGIN - 1]];
            row[..MARGIN].fill(ends[0]);
            row[stride - MARGIN..].fill(ends[1]);
        }
        for row in 0..MARGIN {
            self.dots.copy_within(MARGIN * stride..(MARGIN + 1) * stride, row * stride);
            self.dots.copy_within(last * stride..(last + 1) * stride, (last + 1 + row) * stride);
        }
    }

    fn distance(&self, one: usize, two: usize) -> i32 {
        difference((self.dots[one], self.weights[one]), (self.dots[two], self.weights[two]))
    }

    /// Finds where the edges are.
    fn find_edges(&mut self) {
        self.fill_margins();
        let stride = self.stride;
        self.weights.clear();
        self.weights.extend(self.dots.iter().map(|dot| dot.weights()));
        self.cuts.clear();
        self.cuts.resize(self.dots.len(), 0);
        self.distances.clear();
        // Most rows of the sprites have nothing.
        let is_flat = |start: usize| {
            let rows = &self.dots[start..][..2 * stride];
            rows.iter().all(|dot| *dot == rows[0])
        };
        for start in (0..self.dots.len() - stride).step_by(stride) {
            if is_flat(start) {
                self.distances.resize(start + stride, [0; 2]);
                continue;
            }
            // The last column is only there to fill the row.
            let row = |start: usize| {
                let place = start..start + stride - 1;
                self.dots[place.clone()].iter().copied().zip(self.weights[place].iter().copied())
            };
            let below = start + stride;
            let squares = row(start).zip(row(start + 1)).zip(row(below).zip(row(below + 1)));
            self.distances.extend(squares.map(|((one, right), (below, last))| {
                [difference(one, last), difference(right, below)]
            }));
            self.distances.push([0; 2]);
        }
        let distances = core::mem::take(&mut self.distances);
        // Outside of the picture nothing is cut.
        for start in (stride..distances.len() - stride).step_by(stride) {
            let rows = &self.dots[start..][..2 * stride];
            if rows.iter().all(|dot| *dot == rows[0]) {
                continue;
            }
            let [above, here, below] =
                [start - stride, start, start + stride].map(|start| &distances[start..][..stride]);
            for x in 1..stride - 2 {
                let place = start + x;
                let (right, under) = (place + 1, place + stride);
                let corner = under + 1;
                // The four pixels, each one with the turns that make this corner its last one.
                // Those like one of the two next to them are not cut.
                let dots = [place, right, under, corner].map(|place| self.dots[place]);
                let ends = dots[0] != dots[1] && dots[0] != dots[2];
                let other_ends = dots[3] != dots[1] && dots[3] != dots[2];
                let middle = dots[1] != dots[0] && dots[1] != dots[3];
                let other_middle = dots[2] != dots[0] && dots[2] != dots[3];
                if !(ends || other_ends || middle || other_middle) {
                    continue;
                }
                // An edge goes in the direction in which the colors change the least, looking also
                // at the squares around this one.
                let sum = |way: usize| {
                    4 * here[x][way]
                        + here[x - 1][way]
                        + here[x + 1][way]
                        + above[x][way]
                        + below[x][way]
                };
                let (falls, rises) = (sum(0), sum(1));
                let is_clear = falls != rises;
                if rises <= falls {
                    if ends {
                        self.cut_corner(place, 0, is_clear);
                    }
                    if other_ends {
                        self.cut_corner(corner, 2, is_clear);
                    }
                }
                if falls <= rises {
                    if other_middle {
                        self.cut_corner(under, 1, is_clear);
                    }
                    if middle {
                        self.cut_corner(right, 3, is_clear);
                    }
                }
            }
        }
        self.distances = distances;
    }

    /// Cuts the last corner of a pixel, turned. `is_clear` is whether an edge may go through it.
    fn cut_corner(&mut self, center: usize, turns: usize, is_clear: bool) {
        let at = |row: usize, column: usize| {
            let (down, along) = AROUND_TURNED[turns][5 * row + column];
            center + down * self.stride + along - 2 * self.stride - 2
        };
        let same = |one: usize, two: usize| self.dots[one] == self.dots[two];
        let (below, right) = (at(3, 2), at(2, 3));
        let is_right = self.distance(center, right) <= self.distance(center, below);
        let (above, left) = (at(1, 2), at(2, 1));
        let (above_right, below_left) = (at(1, 3), at(3, 1));
        let is_edge = is_clear
            && (!same(right, above) && !same(below, left)
                || same(center, at(3, 3)) && !same(right, at(3, 4)) && !same(below, at(4, 3))
                || same(center, below_left)
                || same(center, above_right));
        let slope = if is_edge {
            let low = self.distance(right, below_left);
            let high = self.distance(below, above_right);
            let shallow = 2 * low <= high && !same(center, below_left) && !same(left, below_left);
            let steep = low >= 2 * high && !same(center, above_right) && !same(above, above_right);
            match (shallow, steep) {
                (true, true) => Slope::Both,
                (true, false) => Slope::Shallow,
                (false, true) => Slope::Steep,
                (false, false) => Slope::Diagonal,
            }
        } else {
            Slope::Faint
        };
        self.cuts[center] |= cut(slope, is_right) << (4 * turns);
    }

    /// Makes the pixels that one becomes.
    fn block<const SCALE: usize>(&self, place: usize) -> [Fine; BLOCK] {
        let mut block = [Fine::new(self.dots[place]); BLOCK];
        self.each_cut::<SCALE>(place, |at, other, part| block[at].take(Fine::new(other), part));
        block
    }

    /// Gives which of the pixels that one becomes take a part of another one.
    fn each_cut<const SCALE: usize>(&self, place: usize, mut take: impl FnMut(usize, Dot, u16)) {
        let cuts = self.cuts[place];
        for turn in 0..4 {
            let Some((slope, is_right)) = read_cut(cuts >> (4 * turn)) else { continue };
            // To the right and below, turned.
            let sides = [1, self.stride as isize];
            let side = match (turn, is_right) {
                (0, true) | (1, false) => sides[0],
                (0, false) | (3, true) => sides[1],
                (1, true) | (2, false) => -sides[1],
                _ => -sides[0],
            };
            let other = self.dots[place.wrapping_add_signed(side)];
            for &(row, column, part) in parts(SCALE, slope) {
                let place = row * SCALE + column;
                let place = match SCALE {
                    2 => DOUBLE_TURNED[turn][place],
                    3 => TRIPLE_TURNED[turn][place],
                    _ => QUADRUPLE_TURNED[turn][place],
                };
                take(place, other, part);
            }
        }
    }
}

/// Makes smooth pictures. It keeps its memory from one to the next.
#[derive(Debug, Clone, Default)]
pub struct Smoother {
    /// What there is between the drawings that have been seen.
    pub(crate) between: Betweens,
    blends: bool,
    size: (usize, usize),
    layers: [Layer; LAYERS],
}

impl Smoother {
    /// How many pairs of drawings have something [between](Look::between) them, of how many that have been seen.
    pub fn known(&self) -> [usize; 2] {
        self.between.known()
    }

    /// Starts a picture with nothing.
    pub(crate) fn clear(&mut self, (width, height): (usize, usize), blends: bool) {
        self.blends = blends;
        self.size = (width, height);
        for layer in &mut self.layers {
            layer.clear(width, height);
        }
    }

    fn set(&mut self, layer: usize, place: usize, color: Rgb, element: u8) {
        let layer = &mut self.layers[layer];
        let place = layer.place(place % self.size.0, place / self.size.0);
        layer.dots[place] = Dot::new(color, element + 1);
        layer.is_used = true;
    }

    /// Draws the picture as RGBA, with the [scale](Smoothing::scale) of the smoothing.
    pub(crate) fn finish(&mut self, smoothing: Smoothing, picture: &mut [u8]) {
        if smoothing != Smoothing::Off {
            for layer in self.layers.iter_mut().filter(|layer| layer.is_used) {
                layer.find_edges();
            }
        }
        let width = self.size.0;
        let stride = 4 * width * smoothing.scale();
        for (y, rows) in picture.chunks_exact_mut(stride * smoothing.scale()).enumerate() {
            match smoothing {
                Smoothing::Off => self.finish_row::<1>(y, |x, block| {
                    put_block::<1>(rows, stride, x, block);
                }),
                // It is the picture with more pixels, all of them mixed again.
                Smoothing::Soft => self.finish_row::<3>(y, |x, block| {
                    let sum =
                        |i: usize| block[..9].iter().map(|color| u32::from(color[i])).sum::<u32>();
                    let color = [sum(0), sum(1), sum(2)].map(|sum| (sum / 9) as u8);
                    put_block::<1>(rows, stride, x, &[color; BLOCK]);
                }),
                Smoothing::Double => self.finish_row::<2>(y, |x, block| {
                    put_block::<2>(rows, stride, x, block);
                }),
                Smoothing::Triple => self.finish_row::<3>(y, |x, block| {
                    put_block::<3>(rows, stride, x, block);
                }),
                Smoothing::Quadruple => self.finish_row::<4>(y, |x, block| {
                    put_block::<4>(rows, stride, x, block);
                }),
            }
        }
    }

    /// Gives what each pixel of a row becomes.
    fn finish_row<const SCALE: usize>(&self, y: usize, mut put: impl FnMut(usize, &[Rgb; BLOCK])) {
        for x in 0..self.size.0 {
            let place = self.layers[BACK].place(x, y);
            let is_cut = |layer: &Layer| SCALE > 1 && layer.cuts[place] != 0;
            // Nobody sees what is behind something whole.
            let mut last = LAYERS;
            let mut block = [[0; 3]; BLOCK];
            for (number, layer) in self.layers.iter().enumerate().filter(|layer| layer.1.is_used) {
                let dot = layer.dots[place];
                if !dot.is_nothing() && !is_cut(layer) {
                    block = [dot.color(); BLOCK];
                    last = number;
                    break;
                } else if number == BACK {
                    // It is only one element.
                    block = [dot.color(); BLOCK];
                    layer.each_cut::<SCALE>(place, |at, other, part| {
                        block[at] = mixed(block[at], other.color(), part);
                    });
                    last = number;
                }
            }
            for layer in self.layers[..last].iter().rev() {
                if layer.is_used && is_cut(layer) {
                    let front = layer.block::<SCALE>(place);
                    for (color, front) in block.iter_mut().zip(&front).take(SCALE * SCALE) {
                        *color = mixed(*color, front.color, front.cover);
                    }
                }
            }
            put(x, &block);
        }
    }
}

fn put_block<const SCALE: usize>(rows: &mut [u8], stride: usize, x: usize, block: &[Rgb; BLOCK]) {
    for (row, colors) in rows.chunks_exact_mut(stride).zip(block.chunks_exact(SCALE)) {
        let pixels = &mut row[4 * SCALE * x..][..4 * SCALE];
        for (pixel, [red, green, blue]) in pixels.chunks_exact_mut(4).zip(colors) {
            pixel.copy_from_slice(&[*red, *green, *blue, 255]);
        }
    }
}

impl Canvas for Smoother {
    fn blends(&self) -> bool {
        self.blends
    }

    fn put(&mut self, place: usize, color: Rgb) {
        self.set(BACK, place, color, 0);
    }

    fn put_layers(
        &mut self,
        place: usize,
        front: impl FnOnce() -> Option<Rgb>,
        sprite: impl FnOnce() -> Option<(Rgb, u8)>,
        back: impl FnOnce() -> Rgb,
    ) {
        if let Some(color) = front() {
            self.set(FRONT, place, color, 0);
        }
        if let Some((color, palette)) = sprite() {
            self.set(SPRITES, place, color, palette);
        }
        self.set(BACK, place, back(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    const RED: Rgb = [240, 0, 0];
    const BLUE: Rgb = [0, 0, 240];
    const GREEN: Rgb = [0, 240, 0];

    /// A picture of 8 by 8 with some pixels of a sprite over blue.
    fn sprite(is_there: impl Fn(usize, usize) -> bool) -> Smoother {
        let mut smoother = Smoother::default();
        smoother.clear((8, 8), false);
        for place in 0..64 {
            smoother.set(BACK, place, BLUE, 0);
            if is_there(place % 8, place / 8) {
                smoother.set(SPRITES, place, RED, 3);
            }
        }
        smoother
    }

    fn picture(smoother: &mut Smoother, smoothing: Smoothing) -> Vec<Rgb> {
        let mut picture = vec![0; 8 * 8 * 4 * smoothing.scale().pow(2)];
        smoother.finish(smoothing, &mut picture);
        picture.chunks(4).map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect()
    }

    #[test]
    fn straight_edges_stay_as_they_are() {
        let mut smoother = sprite(|x, _| x >= 3);
        for smoothing in Smoothing::ALL {
            let scale = smoothing.scale();
            let expected = (0..64 * scale * scale)
                .map(|i| if i % (8 * scale) >= 3 * scale { RED } else { BLUE });
            assert!(picture(&mut smoother, smoothing).into_iter().eq(expected), "{smoothing:?}");
        }
    }

    #[test]
    fn a_diagonal_loses_its_steps() {
        let mut smoother = sprite(|x, y| x >= y);
        assert_eq!(picture(&mut smoother, Smoothing::Off)[8 * 4 + 3], BLUE);
        let soft = picture(&mut smoother, Smoothing::Soft);
        // Both sides of the edge have a bit of the other one, and nothing else changes.
        for (place, inside) in [(8 * 4 + 4, true), (8 * 4 + 3, false)] {
            let [red, green, blue] = soft[place];
            assert!(red > 0 && blue > 0 && green == 0 && (red > blue) == inside, "{place}");
        }
        assert_eq!((soft[8 * 4 + 6], soft[8 * 4 + 1]), (RED, BLUE));
        // The corner of the step, in the picture with more pixels.
        let big = picture(&mut smoother, Smoothing::Quadruple);
        assert_eq!((big[32 * 19 + 16], big[32 * 16 + 19]), (BLUE, RED));
    }

    #[test]
    fn all_corners_are_smoothed_alike() {
        let shapes: [fn(usize, usize) -> bool; 4] =
            [|x, y| x >= y, |x, y| 7 - y >= x, |x, y| y >= x, |x, y| x >= 7 - y];
        let turn = |picture: &[Rgb], side: usize| {
            (0..side * side).map(|i| picture[(side - 1 - i % side) * side + i / side]).collect()
        };
        for smoothing in Smoothing::ALL {
            let pictures = shapes.map(|shape| picture(&mut sprite(shape), smoothing));
            let side = 8 * smoothing.scale();
            // Each one is the one before it turned to the right.
            for (number, before) in [(3, 0), (2, 3), (1, 2)] {
                let turned: Vec<Rgb> = turn(&pictures[before], side);
                assert_eq!(turned, pictures[number], "{smoothing:?} {number}");
            }
        }
    }

    #[test]
    fn two_elements_are_not_mixed() {
        let mut smoother = Smoother::default();
        smoother.clear((8, 8), false);
        for place in 0..64 {
            let first = place % 8 >= place / 8;
            smoother.set(SPRITES, place, if first { RED } else { GREEN }, first.into());
        }
        for smoothing in [Smoothing::Double, Smoothing::Triple, Smoothing::Quadruple] {
            let picture = picture(&mut smoother, smoothing);
            assert!(picture.iter().all(|color| [RED, GREEN].contains(color)), "{smoothing:?}");
        }
    }

    #[test]
    fn what_is_in_front_hides_the_rest() {
        let mut smoother = sprite(|x, y| x >= y);
        for place in 0..64 {
            smoother.set(FRONT, place, GREEN, 0);
        }
        for smoothing in Smoothing::ALL {
            assert!(picture(&mut smoother, smoothing).iter().all(|color| *color == GREEN));
        }
    }
}

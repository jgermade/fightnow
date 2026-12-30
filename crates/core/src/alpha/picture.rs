//! What the second board of Capcom draws: three layers of tiles and a list of objects among them, each one with its priority.

use crate::{
    mesh::blend,
    palette::{Rgb, decode_color},
    smooth::{Canvas, Plain},
    training::Scene,
    video::{Object, ObjectLayer, SCREEN, SCREEN_ORIGIN, TileLayer},
};
use alloc::{vec, vec::Vec};

/// A layer as it is seen.
pub struct Seen<'a> {
    /// Its tiles.
    pub map: &'a TileLayer,
    /// The column of its tiles that is at the left of the picture...
    pub x: i32,
    /// ...and the row that is at the top.
    pub y: i32,
    /// How much farther each line goes, if they are not all the same.
    pub shifts: Vec<i16>,
}

/// Everything that a picture has.
pub struct Picture<'a> {
    /// The layers of 8, 16 and 32 pixels.
    pub layers: [Seen<'a>; 3],
    /// Which one is over which one, as [the hardware takes it](crate::alpha::stage::Stage::order): the order and the priorities.
    pub order: [u16; 2],
    /// From back to front. The three highest bits of the column are the priority of each one.
    pub objects: &'a [Object],
    /// The palettes: 32 for the objects and 32 for each layer.
    pub colors: &'a [u16],
    /// What is seen instead of the layers.
    pub room: Option<Scene<'a>>,
}

/// Palettes of the objects, and of each layer.
const PALETTES: usize = 32;
/// The color of what has nothing.
const BACKGROUND: usize = 0xBFF;

/// The layers from back to front, and for each priority of the objects, which of the layers with something hide them: a bit for each
/// way in which the three layers can have something in a pixel.
///
/// The hardware is described by what MAME does (`cps2.cpp`).
fn masks([order, priorities]: [u16; 2]) -> ([Option<usize>; 3], [u8; 8]) {
    // One of the four is for the objects, which here go by their own priorities.
    let all = [6, 8, 10, 12].map(|bit| usize::from(order >> bit & 3));
    let mut layers = [None; 3];
    for (to, layer) in layers.iter_mut().rev().zip(all.into_iter().rev().filter(|one| *one != 0)) {
        *to = Some(layer - 1);
    }
    let [back, middle, front] =
        layers.map(|layer| layer.map_or(0, |layer| priorities >> (4 * (layer + 1)) & 0xF));
    // What a layer hides is seen if another one in front of it does not hide it.
    let mut back_mask = 0b1010_1010;
    let mut middle_mask = 0b1100_1100;
    if back > middle {
        back_mask &= !0b1000_1000;
    }
    if back > front {
        back_mask &= !0b1010_0000;
    }
    if middle > front {
        middle_mask &= !0b1100_0000;
    }
    let mask = |priority: u16| {
        if priority == 0 {
            return 0xFF;
        }
        if priority <= back && priority <= middle && priority <= front {
            return 0xFE;
        }
        [(back, back_mask), (middle, middle_mask), (front, 0xF0)]
            .into_iter()
            .filter(|(layer, _)| priority <= *layer)
            .fold(0, |sum, (_, mask)| sum | mask)
    };
    (layers, core::array::from_fn(|priority| mask(priority as u16)))
}

/// What part of a picture is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Frame {
    /// How many columns it has.
    pub width: usize,
    /// The first one, from the left of what the original shows, so it is negative when there is something more there.
    pub left: i32,
    /// There is nothing more at the sides, so they are as the last column that there is.
    pub is_only: bool,
    /// The last layer has other pictures beside the one that is seen, so at the sides it goes on as in a mirror.
    pub has_neighbors: bool,
    /// How much light there is, and how much there can be.
    pub light: [u16; 2],
}

impl Frame {
    /// What the original shows.
    pub(crate) const ORIGINAL: Self =
        Self { width: SCREEN.0, left: 0, is_only: false, has_neighbors: false, light: [1; 2] };

    /// In a wide one, how far to the right what is always in the same place goes to stay in the middle.
    pub(crate) fn columns(&self) -> Option<i16> {
        (self.width > SCREEN.0).then(|| (self.left + (self.width - SCREEN.0) as i32 / 2) as i16)
    }

    fn lit(&self, color: Rgb) -> Rgb {
        let [light, full] = self.light;
        color.map(|channel| (u16::from(channel) * light / full) as u8)
    }
}

/// Which palettes are drawn as only one thing when the edges are smooth: the five of each player.
fn element(palette: u8) -> u8 {
    use super::scene::PALETTES;
    if palette < 2 * PALETTES { palette / PALETTES * PALETTES } else { palette }
}

/// Some stages have nothing where the original never gets, which are the first columns of this line: there, what is beside
/// is seen as in a mirror. Each one has what is seen, and in which layers there is something.
fn fill_holes(line: &mut [(usize, usize)], columns: usize) {
    const FARTHEST: usize = 0x80;
    let has_something = |one: &(usize, usize)| one.1 != 0;
    let mut place = 0;
    while place < columns {
        let farthest = (place + FARTHEST).min(line.len());
        let Some(hole) = line[place..farthest].iter().position(has_something) else {
            // Only what is farther could have something for the next ones.
            place += 1;
            continue;
        };
        let end = place + hole;
        for at in place..end.min(columns) {
            let there = line.get(2 * end - at).filter(|one| has_something(one));
            line[at] = *there.unwrap_or(&line[end]);
        }
        place = end + 1;
    }
}

impl Picture<'_> {
    /// Paints a part of it. `over` are the objects that cover the picture while the screen changes, as wide as it is.
    pub(crate) fn paint(
        &self,
        graphics: &[u8],
        frame: Frame,
        over: &[Object],
        canvas: &mut impl Canvas,
    ) {
        /// The priority of the players and almost everything else.
        const USUAL: usize = 7;
        /// The palette and the pen of the shadows on the floor.
        const SHADOW: (u8, u8) = (0x14, 14);
        const LAST: usize = 2;
        let shadow = canvas.blends().then_some(SHADOW);
        let left = frame.left as i16 + SCREEN_ORIGIN.0 as i16;
        let objects = ObjectLayer::with_priorities(graphics, self.objects, left, shadow);
        let over =
            (!over.is_empty()).then(|| ObjectLayer::with_priorities(graphics, over, 0, shadow));
        let (order, masks) = masks(self.order);
        let mut lit: Vec<_> = self.colors.iter().map(|one| frame.lit(decode_color(*one))).collect();
        lit.resize(lit.len().max(BACKGROUND + 1), frame.lit(decode_color(0)));
        let color = |index: usize| lit[index];
        let of_object = |palette: u8, pen: u8| color(16 * usize::from(palette) + usize::from(pen));
        // What there is of the layers, and in which of them.
        let read = |line: usize, stage: &mut [(usize, usize)]| {
            stage.fill((BACKGROUND, 0));
            let stage_width = stage.len();
            for (place, layer) in order.into_iter().enumerate() {
                let Some(index) = layer else { continue };
                let layer = &self.layers[index];
                let shift = layer.shifts.get(line).copied().unwrap_or(0);
                let is_mirrored = frame.has_neighbors && index == LAST;
                let (left, width) =
                    if is_mirrored { (0, SCREEN.0) } else { (frame.left, stage_width) };
                let x = layer.x + i32::from(shift) + left;
                let y = (layer.y + line as i32).rem_euclid(layer.map.height() as i32);
                layer.map.read_line(graphics, (x, y), width, |x, palette, pen| {
                    let mut put = |x: usize| {
                        let (top, has) = &mut stage[x];
                        *top =
                            16 * (PALETTES * (index + 1) + usize::from(palette)) + usize::from(pen);
                        *has |= 1 << place;
                    };
                    if !is_mirrored {
                        return put(x);
                    }
                    // It stays in the middle.
                    let beside = (stage_width - SCREEN.0) / 2;
                    put(beside + x);
                    if x < beside {
                        put(beside - 1 - x);
                    }
                    if SCREEN.0 - 1 - x < beside {
                        put(beside + 2 * SCREEN.0 - 1 - x);
                    }
                });
            }
        };
        let mut stage = vec![(BACKGROUND, 0); frame.width];
        for line in 0..SCREEN.1 {
            if self.room.is_none() {
                read(line, &mut stage);
            }
            if !frame.is_only && self.room.is_none() {
                let start = (-frame.left).clamp(0, frame.width as i32) as usize;
                let end = (SCREEN.0 as i32 - frame.left).clamp(0, frame.width as i32) as usize;
                fill_holes(&mut stage, start);
                stage.reverse();
                fill_holes(&mut stage, frame.width - end);
                stage.reverse();
            }
            for x in 0..frame.width {
                let place = line * frame.width + x;
                let column = frame.left + x as i32;
                let y = line + SCREEN_ORIGIN.1;
                let covered = x * SCREEN.0 / frame.width + SCREEN_ORIGIN.0;
                let covers = |behind: Rgb| {
                    let veils = over.iter().flat_map(|over| over.veils(covered, y));
                    veils.fold(behind, |behind, (palette, pen, _)| {
                        blend(behind, of_object(palette, pen))
                    })
                };
                if let Some(over) = &over
                    && let Some((palette, pen)) = over.get(covered, y)
                {
                    canvas.put(place, covers(of_object(palette, pen)));
                    continue;
                }
                let art = self.room.as_ref().map(|room| frame.lit(room.pixel(x, line)));
                let column =
                    if frame.is_only { column.clamp(0, SCREEN.0 as i32 - 1) } else { column };
                let x = (column - frame.left) as usize;
                let (top, has) = stage[x];
                let is_seen = |priority: u8| masks[usize::from(priority)] >> has & 1 == 0;
                let object =
                    objects.get_with_priority(x, y).filter(|(_, _, priority)| is_seen(*priority));
                let veiled = |behind: Rgb| {
                    let veils = objects.veils(x, y).filter(|(_, _, priority)| is_seen(*priority));
                    covers(veils.fold(behind, |behind, (palette, pen, _)| {
                        blend(behind, of_object(palette, pen))
                    }))
                };
                let hides = object.is_none() && masks[USUAL] >> has & 1 != 0;
                let behind = || art.unwrap_or_else(|| color(top));
                canvas.put_layers(
                    place,
                    || hides.then(|| veiled(behind())),
                    || {
                        object.map(|(palette, pen, _)| {
                            (veiled(of_object(palette, pen)), element(palette))
                        })
                    },
                    || veiled(behind()),
                );
            }
        }
    }

    /// Its pixels, row by row.
    pub fn draw(&self, graphics: &[u8]) -> Vec<Rgb> {
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        self.paint(graphics, Frame::ORIGINAL, &[], &mut Plain::new(&mut picture, false));
        picture.chunks_exact(4).map(|dot| [dot[0], dot[1], dot[2]]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_object_goes_between_two_layers() {
        // The layers of 32, 16 and 8 pixels, from back to front, with 1, 3 and 5.
        let (layers, masks) = masks([3 << 6 | 2 << 8 | 1 << 10, 0x1350]);
        assert_eq!(layers, [Some(2), Some(1), Some(0)]);
        // With 4, only the first layer hides it, whatever there is in the other ones.
        assert_eq!(masks[4], 0b1111_0000);
        assert_eq!(masks[2], 0b1111_1100);
        assert_eq!((masks[0], masks[1], masks[7]), (0xFF, 0xFE, 0));
    }

    #[test]
    fn a_layer_hides_an_object_only_if_nothing_is_in_front() {
        // The one at the back has the highest priority.
        let (_, masks) = masks([3 << 6 | 2 << 8 | 1 << 10, 0x5310]);
        assert_eq!(masks[4], 0b0000_0010);
    }
}

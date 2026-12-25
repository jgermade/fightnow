//! What the second board of Capcom draws: three layers of tiles and a list of objects among them, each one with its priority.

use crate::{
    palette::{Rgb, decode_color},
    video::{Object, ObjectLayer, SCREEN, SCREEN_ORIGIN, TileLayer},
};
use alloc::vec::Vec;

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

impl Picture<'_> {
    /// Its pixels, row by row.
    pub fn draw(&self, graphics: &[u8]) -> Vec<Rgb> {
        let (width, height) = SCREEN;
        let objects = ObjectLayer::with_priorities(graphics, self.objects);
        let (order, masks) = masks(self.order);
        let mut pixels = Vec::with_capacity(width * height);
        for line in 0..height {
            for column in 0..width {
                let mut color = BACKGROUND;
                let mut has = 0;
                for (place, layer) in order.into_iter().enumerate() {
                    let Some(index) = layer else { continue };
                    let layer = &self.layers[index];
                    let shift = layer.shifts.get(line).copied().unwrap_or(0);
                    let x = layer.x + i32::from(shift) + column as i32;
                    let y = (layer.y + line as i32).rem_euclid(layer.map.height() as i32);
                    if let Some((palette, pen)) = layer.map.get(graphics, x, y) {
                        color =
                            16 * (PALETTES * (index + 1) + usize::from(palette)) + usize::from(pen);
                        has |= 1 << place;
                    }
                }
                let at = (column + SCREEN_ORIGIN.0, line + SCREEN_ORIGIN.1);
                if let Some((palette, pen, priority)) = objects.get_with_priority(at.0, at.1)
                    && masks[usize::from(priority)] >> has & 1 == 0
                {
                    color = 16 * usize::from(palette) + usize::from(pen);
                }
                pixels.push(decode_color(self.colors.get(color).copied().unwrap_or(0)));
            }
        }
        pixels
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

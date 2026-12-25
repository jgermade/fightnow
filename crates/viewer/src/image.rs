//! Picture of a pose, as the viewer shows it.

use fightnow_core::{
    DataError,
    animation::Pose,
    rom::Program,
    sprite::{Placement, Sprite},
    video::{Object, ObjectLayer},
};

/// A pose drawn facing left, cropped to its contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoseImage {
    /// Position of the first column relative to the character's origin.
    pub left: i32,
    /// Position of the first row relative to the character's origin. It grows downwards.
    pub top: i32,
    /// Width in pixels.
    pub width: usize,
    /// Palette and pen of each pixel, row by row. `None` is transparent.
    pub pixels: Vec<Option<(u8, u8)>>,
}

impl PoseImage {
    /// Draws a pose with the graphics of the ROM.
    pub fn render(program: &Program, graphics: &[u8], pose: &Pose) -> Result<Self, DataError> {
        let sprite = Sprite::read(program, pose.sprite)?;
        Ok(Self::draw(graphics, |x, y| {
            sprite.compose(pose, &Placement { x, y, ..Placement::default() })
        }))
    }

    /// Draws the objects that a character has when it is at a place.
    pub fn draw(graphics: &[u8], compose: impl FnOnce(u16, u16) -> Vec<Object>) -> Self {
        // Far enough from every edge for any sprite.
        const ORIGIN: (u16, u16) = (256, 320);
        let layer = ObjectLayer::new(graphics, &compose(ORIGIN.0, ORIGIN.1));

        let range = || 0..ObjectLayer::SIZE;
        let row_used = |y: &usize| range().any(|x| layer.get(x, *y).is_some());
        let column_used = |x: &usize| range().any(|y| layer.get(*x, y).is_some());
        let (Some(top), Some(left)) = (range().find(row_used), range().find(column_used)) else {
            return Self { left: 0, top: 0, width: 0, pixels: Vec::new() };
        };
        let bottom = range().rfind(row_used).unwrap_or(top);
        let right = range().rfind(column_used).unwrap_or(left);
        Self {
            left: left as i32 - i32::from(ORIGIN.0),
            top: top as i32 - i32::from(ORIGIN.1),
            width: right - left + 1,
            pixels: (top..=bottom)
                .flat_map(|y| (left..=right).map(move |x| (x, y)))
                .map(|(x, y)| layer.get(x, y))
                .collect(),
        }
    }

    /// Visible pixels with their position relative to the origin, mirrored if `flip`.
    pub fn visible(&self, flip: bool) -> impl Iterator<Item = (i32, i32, (u8, u8))> {
        self.pixels.iter().enumerate().filter_map(move |(i, pixel)| {
            let x = self.left + (i % self.width) as i32;
            let y = self.top + (i / self.width) as i32;
            pixel.map(|color| (if flip { -1 - x } else { x }, y, color))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_to_the_contents_and_mirrors_around_the_origin() {
        // One sprite at address 0: a single tile, 8 pixels to the right and 16 up.
        const LAYOUT_SETS: usize = 0x7_F622;
        let mut program = vec![0; LAYOUT_SETS + 8];
        let words = [1u16, 5, 0, 0, 0, 1];
        program[..12].copy_from_slice(&words.map(u16::to_be_bytes).concat());
        program[LAYOUT_SETS + 2..][..2].copy_from_slice(&[1, 0]);
        program[0x100..][..6].copy_from_slice(&[0, 2, 0, 8, 0xFF, 0xF0]);
        // Tile 1 is transparent (pen 15) but for two pixels with pen 14 in its second row.
        let mut graphics = vec![0xFF; 256];
        graphics[128 + 8] = 0b1001_1111;
        let pose = Pose {
            address: 0,
            duration: 1,
            flags: 0,
            sprite: 0,
            boxes: [0; 6],
            flip: 0,
            flip_offset: 0,
            ..Pose::default()
        };

        let image = PoseImage::render(&Program::new(program), &graphics, &pose).unwrap();
        assert_eq!((image.left, image.top, image.width), (9, -15, 2));
        assert_eq!(image.pixels, [Some((5, 14)); 2]);
        assert_eq!(
            image.visible(true).collect::<Vec<_>>(),
            [(-10, -15, (5, 14)), (-11, -15, (5, 14))]
        );
    }
}

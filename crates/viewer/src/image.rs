//! Picture of a pose, as the viewer shows it.

use fightnow_core::{
    DataError,
    animation::Pose,
    rom::Program,
    sprite::{Placement, Sprite},
    video::ObjectLayer,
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
        // Far enough from every edge for any sprite.
        const ORIGIN: (u16, u16) = (256, 320);
        let sprite = Sprite::read(program, pose.sprite)?;
        let placement = Placement { x: ORIGIN.0, y: ORIGIN.1, ..Placement::default() };
        let layer = ObjectLayer::new(graphics, &sprite.compose(pose, &placement));

        let range = || 0..ObjectLayer::SIZE;
        let row_used = |y: &usize| range().any(|x| layer.get(x, *y).is_some());
        let column_used = |x: &usize| range().any(|y| layer.get(*x, y).is_some());
        let (Some(top), Some(left)) = (range().find(row_used), range().find(column_used)) else {
            return Ok(Self { left: 0, top: 0, width: 0, pixels: Vec::new() });
        };
        let bottom = range().rfind(row_used).unwrap_or(top);
        let right = range().rfind(column_used).unwrap_or(left);
        Ok(Self {
            left: left as i32 - i32::from(ORIGIN.0),
            top: top as i32 - i32::from(ORIGIN.1),
            width: right - left + 1,
            pixels: (top..=bottom)
                .flat_map(|y| (left..=right).map(move |x| (x, y)))
                .map(|(x, y)| layer.get(x, y))
                .collect(),
        })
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

//! What the prototype shows: Ryu and Ken, who can move but not attack yet.

use fightnow_core::{
    DataError,
    checksum::crc32,
    fight::{Fight, KEN, RYU, input},
    palette::{Rgb, SPRITE_PALETTES, common_sprite_palette, decode_color},
    rng::Rng,
    rom::RomSet,
    sprite::{Placement, Sprite},
    video::ObjectLayer,
};

/// Visible size of the arcade screen.
pub const SCREEN: (usize, usize) = (384, 224);
/// Object coordinates of the top left corner of the screen.
const SCREEN_ORIGIN: (usize, usize) = (64, 16);
const BACKGROUND: Rgb = [40, 44, 56];

/// Bits of the inputs of the second player, over those of the first one.
pub const SECOND_PLAYER: u32 = 4;

/// State of the prototype.
pub struct Demo {
    rom: RomSet,
    palettes: [[Rgb; 16]; SPRITE_PALETTES],
    fight: Fight,
}

impl Demo {
    /// Starts a fight between Ryu and Ken.
    pub fn new(rom: RomSet) -> Result<Self, DataError> {
        let mut palettes = [[[0; 3]; 16]; SPRITE_PALETTES];
        for (index, palette) in palettes.iter_mut().enumerate().take(SPRITE_PALETTES / 2) {
            *palette = common_sprite_palette(&rom.program, index as u8)?.map(decode_color);
        }
        Ok(Self { rom, palettes, fight: Fight::new([RYU, KEN], Rng::POWER_ON) })
    }

    /// Advances one frame. The inputs are those of [`fightnow_core::fight::input`].
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        let inputs = [inputs & 0xF, inputs >> SECOND_PLAYER & 0xF].map(|i| i as u16);
        self.fight.step(&self.rom.program, inputs)
    }

    /// Draws the frame as RGBA.
    pub fn draw(&self, picture: &mut [u8]) -> Result<(), DataError> {
        let camera = (self.fight.camera.x, self.fight.camera.y);
        let mut objects = Vec::new();
        for fighter in &self.fight.fighters {
            let sprite = Sprite::read(&self.rom.program, fighter.pose.sprite)?;
            let placement = Placement {
                flip: fighter.faces_right.into(),
                ..Placement::screen((fighter.pixel_x(), fighter.pixel_y()), camera)
            };
            objects.extend(sprite.compose(&fighter.pose, &placement));
        }
        let layer = ObjectLayer::new(&self.rom.graphics, &objects);
        for (i, pixel) in picture.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % SCREEN.0 + SCREEN_ORIGIN.0, i / SCREEN.0 + SCREEN_ORIGIN.1);
            let [red, green, blue] = layer.get(x, y).map_or(BACKGROUND, |(palette, pen)| {
                self.palettes[usize::from(palette)][usize::from(pen)]
            });
            pixel.copy_from_slice(&[red, green, blue, 255]);
        }
        Ok(())
    }

    /// Checksum of the pictures of a fixed sequence of inputs, to compare the web build with
    /// the native one.
    pub fn self_check(&mut self) -> Result<u32, DataError> {
        const SCRIPT: [u16; 8] = [
            0,
            input::RIGHT,
            input::DOWN,
            input::LEFT,
            input::UP,
            input::UP | input::RIGHT,
            input::LEFT << SECOND_PLAYER | input::RIGHT,
            input::UP << SECOND_PLAYER,
        ];
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        let mut checksums = Vec::new();
        for inputs in SCRIPT {
            for _ in 0..60 {
                self.step(inputs.into())?;
                self.draw(&mut picture)?;
                checksums.extend(crc32(&picture).to_le_bytes());
            }
        }
        Ok(crc32(&checksums))
    }
}

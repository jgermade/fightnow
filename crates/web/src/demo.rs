//! What the prototype shows: Ryu, moved with the arrow keys.
//!
//! The movement is a placeholder and does not follow the rules of the game. The animations,
//! their timing and the picture come from the ROM.

use fightnow_core::{
    DataError,
    animation::{Pose, RYU},
    checksum::crc32,
    palette::{Rgb, SPRITE_PALETTES, common_sprite_palette, decode_color},
    rom::RomSet,
    sprite::{Placement, Sprite},
    video::ObjectLayer,
};

/// Visible size of the arcade screen.
pub const SCREEN: (usize, usize) = (384, 224);
/// Object coordinates of the top left corner of the screen.
const SCREEN_ORIGIN: (usize, usize) = (64, 16);
const BACKGROUND: Rgb = [40, 44, 56];
const GROUND: i16 = 40;
/// Positions that keep Ryu inside the screen.
const RANGE: (i16, i16) = (32, 352);

/// Bit of the inputs for left.
pub const LEFT: u32 = 1;
/// Bit of the inputs for right.
pub const RIGHT: u32 = 2;
/// Bit of the inputs for down.
pub const DOWN: u32 = 4;
/// Bit of the inputs for the hadouken.
pub const PUNCH: u32 = 8;

/// Actions of Ryu's table that the demo uses.
const WALK: usize = 0;
const STAND: usize = 1;
const CROUCH: usize = 2;
const HADOUKEN: usize = 38;

/// State of the prototype.
pub struct Demo {
    rom: RomSet,
    actions: Vec<Vec<u32>>,
    palettes: [[Rgb; 16]; SPRITE_PALETTES],
    x: i16,
    faces_right: bool,
    animation: u32,
    pose: Pose,
    timer: u16,
    /// Frames left of an attack.
    busy: u32,
}

impl Demo {
    /// Starts with Ryu standing.
    pub fn new(rom: RomSet) -> Result<Self, DataError> {
        let actions = RYU.read(&rom.program)?;
        let mut palettes = [[[0; 3]; 16]; SPRITE_PALETTES];
        for (index, palette) in palettes.iter_mut().enumerate().take(SPRITE_PALETTES / 2) {
            *palette = common_sprite_palette(&rom.program, index as u8)?.map(decode_color);
        }
        let animation = actions[STAND][0];
        let pose = Pose::read(&rom.program, animation)?;
        let timer = pose.duration;
        Ok(Self {
            rom,
            actions,
            palettes,
            x: 192,
            faces_right: true,
            animation,
            pose,
            timer,
            busy: 0,
        })
    }

    /// Advances one frame.
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        let (left, right) = (inputs & LEFT != 0, inputs & RIGHT != 0);
        self.busy = self.busy.saturating_sub(1);
        let mut action = STAND;
        if self.busy > 0 {
            action = HADOUKEN;
        } else if inputs & PUNCH != 0 {
            self.busy = 50;
            action = HADOUKEN;
        } else if inputs & DOWN != 0 {
            action = CROUCH;
        } else if left != right {
            action = WALK;
            self.faces_right = right;
            self.x = (self.x + if right { 2 } else { -2 }).clamp(RANGE.0, RANGE.1);
        }

        let animation = self.actions[action][0];
        if animation != self.animation {
            self.animation = animation;
            self.enter(animation)
        } else if self.timer > 1 {
            self.timer -= 1;
            Ok(())
        } else {
            self.enter(self.pose.next(&self.rom.program)?)
        }
    }

    fn enter(&mut self, address: u32) -> Result<(), DataError> {
        self.pose = Pose::read(&self.rom.program, address)?;
        self.timer = self.pose.duration;
        Ok(())
    }

    /// Draws the frame as RGBA.
    pub fn draw(&self, picture: &mut [u8]) -> Result<(), DataError> {
        let sprite = Sprite::read(&self.rom.program, self.pose.sprite)?;
        let placement = Placement {
            flip: self.faces_right.into(),
            ..Placement::screen((self.x, GROUND), (0, 0))
        };
        let objects = sprite.compose(&self.pose, &placement);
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
        const SCRIPT: [u32; 6] = [0, RIGHT, DOWN, LEFT, PUNCH, 0];
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        let mut checksums = Vec::new();
        for inputs in SCRIPT {
            for _ in 0..60 {
                self.step(inputs)?;
                self.draw(&mut picture)?;
                checksums.extend(crc32(&picture).to_le_bytes());
            }
        }
        Ok(crc32(&checksums))
    }
}

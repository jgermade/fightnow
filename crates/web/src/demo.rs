//! What the prototype shows: Ryu and Ken, with all their moves.

use fightnow_core::{
    DataError,
    checksum::crc32,
    fight::{Fight, Fighter, KEN, RYU, State, input},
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
pub const SECOND_PLAYER: u32 = 16;

/// Palette of the fireballs that come out red.
const RED_FIREBALL: u16 = 15;

/// Steps from the end of a fight to the start of the next one.
const PAUSE: u32 = 180;
/// The health bars: distance to the center of the screen, top and height.
const BARS: (usize, usize, usize) = (12, 12, 8);
const HEALTH_COLORS: [Rgb; 2] = [[250, 210, 60], [150, 30, 30]];

/// State of the prototype.
pub struct Demo {
    rom: RomSet,
    palettes: [[Rgb; 16]; SPRITE_PALETTES],
    fight: Fight,
    /// Steps since somebody lost.
    ended: u32,
}

impl Demo {
    /// Starts a fight between Ryu and Ken.
    pub fn new(rom: RomSet) -> Result<Self, DataError> {
        let mut palettes = [[[0; 3]; 16]; SPRITE_PALETTES];
        for (index, palette) in palettes.iter_mut().enumerate().take(SPRITE_PALETTES / 2) {
            *palette = common_sprite_palette(&rom.program, index as u8)?.map(decode_color);
        }
        Ok(Self { rom, palettes, fight: Self::start(Rng::POWER_ON), ended: 0 })
    }

    fn start(rng: Rng) -> Fight {
        Fight::new([RYU, KEN], rng)
    }

    /// Advances one frame. The inputs are those of [`fightnow_core::fight::input`].
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        if self.fight.fighters.iter().any(|fighter| fighter.state == State::Defeated) {
            self.ended += 1;
            if self.ended > PAUSE {
                self.fight = Self::start(self.fight.rng);
                self.ended = 0;
            }
        }
        let inputs = [inputs, inputs >> SECOND_PLAYER].map(|i| i as u16);
        self.fight.frame(&self.rom.program, inputs)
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
        for projectile in self.fight.projectiles() {
            let sprite = Sprite::read(&self.rom.program, projectile.pose.sprite)?;
            let placement = Placement {
                flip: projectile.faces_right.into(),
                palette: projectile.red.then_some(RED_FIREBALL),
                ..Placement::screen((projectile.pixel_x(), projectile.pixel_y()), camera)
            };
            objects.extend(sprite.compose(&projectile.pose, &placement));
        }
        let layer = ObjectLayer::new(&self.rom.graphics, &objects);
        for (i, pixel) in picture.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % SCREEN.0 + SCREEN_ORIGIN.0, i / SCREEN.0 + SCREEN_ORIGIN.1);
            let color = self.health_bar(i % SCREEN.0, i / SCREEN.0).or_else(|| {
                let (palette, pen) = layer.get(x, y)?;
                Some(self.palettes[usize::from(palette)][usize::from(pen)])
            });
            let [red, green, blue] = color.unwrap_or(BACKGROUND);
            pixel.copy_from_slice(&[red, green, blue, 255]);
        }
        Ok(())
    }

    /// Color of a pixel of the health bars. They lose from the outside.
    fn health_bar(&self, x: usize, y: usize) -> Option<Rgb> {
        let (margin, top, height) = BARS;
        let center = SCREEN.0 / 2;
        let (fighter, from_center) = if x < center { (0, center - 1 - x) } else { (1, x - center) };
        let place = from_center.checked_sub(margin)?;
        if !(top..top + height).contains(&y) || place >= Fighter::HEALTH as usize {
            return None;
        }
        let lost = place as i16 >= self.fight.fighters[fighter].health;
        Some(HEALTH_COLORS[usize::from(lost)])
    }

    /// Checksum of the pictures of a fixed sequence of inputs, to compare the web build with
    /// the native one.
    pub fn self_check(&mut self) -> Result<u32, DataError> {
        // Frames, and what each player holds in them.
        const SCRIPT: [(u32, [u16; 2]); 17] = [
            (60, [0, 0]),
            (4, [input::DOWN, input::DOWN]),
            (4, [input::DOWN | input::RIGHT, input::DOWN | input::RIGHT]),
            (4, [input::RIGHT, input::RIGHT]),
            (4, [input::HIGH_PUNCH, input::LOW_KICK]),
            (120, [0, 0]),
            (60, [input::RIGHT, 0]),
            (60, [input::DOWN, 0]),
            (60, [input::UP, 0]),
            (60, [input::HIGH_KICK, 0]),
            (60, [input::RIGHT, input::LEFT]),
            (60, [input::RIGHT | input::MIDDLE_PUNCH, 0]),
            (60, [0, input::LEFT]),
            (60, [input::DOWN | input::HIGH_KICK, input::RIGHT]),
            (60, [input::UP | input::RIGHT, input::UP]),
            (60, [input::LOW_KICK, input::LOW_PUNCH]),
            (60, [0, 0]),
        ];
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        let mut checksums = Vec::new();
        for (frames, [one, two]) in SCRIPT {
            let inputs = u32::from(one) | u32::from(two) << SECOND_PLAYER;
            for _ in 0..frames {
                self.step(inputs)?;
                self.draw(&mut picture)?;
                checksums.extend(crc32(&picture).to_le_bytes());
            }
        }
        Ok(crc32(&checksums))
    }
}

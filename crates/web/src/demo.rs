//! What the prototype shows: Ryu and Ken, with all their moves.

use fightnow_core::{
    DataError,
    checksum::crc32,
    fight::{Fight, Fighter, KEN, RYU, input},
    palette::{self, Rgb, SPRITE_PALETTES, common_sprite_palette, decode_color},
    rng::Rng,
    rom::RomSet,
    sprite::{Placement, Sprite},
    stage::{self, Stage},
    video::{ObjectLayer, SCREEN_ORIGIN},
};

pub use fightnow_core::video::SCREEN;

/// Bits of the inputs of the second player, over those of the first one.
pub const SECOND_PLAYER: u32 = 16;

/// Palette of the fireballs that come out red.
const RED_FIREBALL: u16 = 15;

/// Frames before the players can move, and from the final pose to the next round.
const START: u32 = 60;
const PAUSE: u32 = 240;
/// The clock, between the health bars: top, width of a digit, distance between them, and how
/// many times bigger they are than here.
const CLOCK: (usize, usize, usize, usize) = (11, 3, 4, 2);
/// Rows of each digit, from the top. The highest bit is the left one.
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];
const CLOCK_COLOR: Rgb = [236, 238, 242];
/// Rounds to win a fight. Then the count starts again.
const ROUNDS_TO_WIN: u8 = 2;
/// The marks of the rounds won, below the health bars: top, size, and distance between them.
const MARKS: (usize, usize, usize) = (24, 6, 10);
/// The health bars: distance to the center of the screen, top and height.
const BARS: (usize, usize, usize) = (12, 12, 8);
const HEALTH_COLORS: [Rgb; 2] = [[250, 210, 60], [150, 30, 30]];

/// State of the prototype.
pub struct Demo {
    rom: RomSet,
    palettes: [[Rgb; 16]; SPRITE_PALETTES],
    fight: Fight,
    stage: Stage,
    /// Frames since the start of the round, up to [`START`], or since its end.
    frames: u32,
}

impl Demo {
    /// Starts a fight between Ryu and Ken.
    pub fn new(rom: RomSet) -> Result<Self, DataError> {
        let mut palettes = [[[0; 3]; 16]; SPRITE_PALETTES];
        for (index, palette) in palettes.iter_mut().enumerate().take(SPRITE_PALETTES / 2) {
            *palette = common_sprite_palette(&rom.program, index as u8)?.map(decode_color);
        }
        let of_stage = palette::stage_sprites(&rom.program, stage::NUMBER)?;
        palettes[SPRITE_PALETTES / 2..].copy_from_slice(&of_stage);
        let stage = Stage::new(&rom.program, true)?;
        Ok(Self { rom, palettes, fight: Fight::new([RYU, KEN], Rng::POWER_ON), stage, frames: 0 })
    }

    /// Advances one frame. The inputs are those of [`fightnow_core::fight::input`].
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        if self.fight.has_ended() {
            self.frames += 1;
            if self.frames > PAUSE {
                self.fight = self.fight.next_round();
                self.stage = Stage::new(&self.rom.program, false)?;
                if self.fight.wins.contains(&ROUNDS_TO_WIN) {
                    self.fight.wins = [0; 2];
                }
                self.frames = 0;
            }
        }
        if self.fight.outcome().is_none() {
            self.fight.waiting = self.frames < START;
            self.frames += u32::from(self.fight.waiting);
        } else if !self.fight.has_ended() {
            self.frames = 0;
        }
        let inputs = [inputs, inputs >> SECOND_PLAYER].map(|i| i as u16);
        if self.fight.frame(&self.rom.program, inputs)? {
            let (camera, shake) = (self.fight.camera, self.fight.shake_height());
            let cheering = self.fight.has_celebration();
            self.stage.step(&self.rom.program, (camera.x, camera.y), shake, cheering)?;
        }
        Ok(())
    }

    /// The current round.
    pub fn fight(&self) -> &Fight {
        &self.fight
    }

    /// Draws the frame as RGBA.
    pub fn draw(&self, picture: &mut [u8]) -> Result<(), DataError> {
        let camera = (self.fight.camera.x, self.fight.camera.y);
        let mut objects = self.stage.objects(&self.rom.program, true)?;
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
        for fighter in &self.fight.fighters {
            let Some(shadow) = fighter.pose.shadow(&self.rom.program)? else { continue };
            let sprite = Sprite::read(&self.rom.program, shadow.sprite)?;
            let placement = Placement {
                flip: fighter.faces_right.into(),
                ..Placement::screen((fighter.pixel_x(), Fighter::GROUND), camera)
            };
            objects.extend(sprite.compose(&shadow, &placement));
        }
        objects.extend(self.stage.objects(&self.rom.program, false)?);
        let layer = ObjectLayer::new(&self.rom.graphics, &objects);
        for (i, pixel) in picture.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % SCREEN.0 + SCREEN_ORIGIN.0, i / SCREEN.0 + SCREEN_ORIGIN.1);
            let color = self.health_bar(i % SCREEN.0, i / SCREEN.0);
            let color = color.or_else(|| self.mark(i % SCREEN.0, i / SCREEN.0));
            let color = color.or_else(|| self.clock(i % SCREEN.0, i / SCREEN.0)).or_else(|| {
                let (palette, pen) = layer.get(x, y)?;
                Some(self.palettes[usize::from(palette)][usize::from(pen)])
            });
            let color =
                color.or_else(|| self.stage.pixel(&self.rom.graphics, i % SCREEN.0, i / SCREEN.0));
            let [red, green, blue] = color.unwrap_or_default();
            pixel.copy_from_slice(&[red, green, blue, 255]);
        }
        Ok(())
    }

    /// Color of a pixel of the clock.
    fn clock(&self, x: usize, y: usize) -> Option<Rgb> {
        let (top, width, step, scale) = CLOCK;
        let left = (SCREEN.0 - (step + width) * scale) / 2;
        let (x, y) = (x.checked_sub(left)? / scale, y.checked_sub(top)? / scale);
        let time = self.fight.time_left();
        let digit = *[time / 10, time % 10].get(x / step)?;
        let row = DIGITS[usize::from(digit)].get(y)?;
        (x % step < width && row >> (width - 1 - x % step) & 1 != 0).then_some(CLOCK_COLOR)
    }

    /// Color of a pixel of the marks of the rounds won.
    fn mark(&self, x: usize, y: usize) -> Option<Rgb> {
        let (top, size, step) = MARKS;
        let center = SCREEN.0 / 2;
        let (player, from_center) = if x < center { (0, center - 1 - x) } else { (1, x - center) };
        let place = from_center.checked_sub(BARS.0)?;
        let inside = (top..top + size).contains(&y) && place % step < size;
        (inside && place / step < self.fight.wins[player].into()).then_some(HEALTH_COLORS[0])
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

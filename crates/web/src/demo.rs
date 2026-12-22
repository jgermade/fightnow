//! What the prototype shows: Ryu and Ken, with all their moves.

use fightnow_core::{
    DataError,
    checksum::crc32,
    fight::{Fight, KEN, RYU, input},
    hud::{Hud, Record},
    palette::{self, Rgb, SPRITE_PALETTES, common_sprite_palette, decode_color},
    rng::Rng,
    rom::RomSet,
    scene::Scene,
    stage::{self, Stage},
    video::{ObjectLayer, SCREEN_ORIGIN},
};

pub use fightnow_core::video::SCREEN;

/// Bits of the inputs of the second player, over those of the first one.
pub const SECOND_PLAYER: u32 = 16;

/// Rounds to win a fight. Then another one starts.
const ROUNDS_TO_WIN: u8 = 2;
/// Frames from the end of a round to the start of the next one, and those that the screen takes
/// to begin to fade.
const PAUSE: u32 = 55;
const FADE_DELAY: u32 = 2;
/// Levels of the light of the screen. The lowest one is not black (see
/// [`palette::decode_color`]).
const FULL_LIGHT: u32 = 15;
/// Frames that each level lasts while the screen fades.
const FADE_STEP: u32 = 2;

/// State of the prototype.
pub struct Demo {
    rom: RomSet,
    palettes: [[Rgb; 16]; SPRITE_PALETTES],
    fight: Fight,
    stage: Stage,
    hud: Hud,
    /// Frames since the start of the round, and since its end.
    frames: u32,
    ended: u32,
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
        let fight = Fight::new([RYU, KEN], Rng::POWER_ON);
        let hud = Hud::new(&rom.program, Record::new(&rom.program)?, &fight)?;
        Ok(Self { rom, palettes, fight, stage, hud, frames: 0, ended: 0 })
    }

    /// Advances one frame. The inputs are those of [`fightnow_core::fight::input`].
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        let inputs = [inputs, inputs >> SECOND_PLAYER].map(|i| i as u16);
        if self.hud.has_ended() {
            self.ended += 1;
            if self.ended < PAUSE {
                return Ok(());
            }
            self.start_round()?;
        } else {
            self.frames += 1;
        }
        self.advance(inputs)?;
        // The original does not wait for the screen, and it does about two steps per frame.
        let pressed = (inputs[0] | inputs[1]) & !input::DIRECTIONS != 0;
        if pressed && self.hud.can_hurry() {
            self.advance(inputs)?;
        }
        Ok(())
    }

    /// Starts the next round, or another fight if somebody has won this one.
    fn start_round(&mut self) -> Result<(), DataError> {
        let program = &self.rom.program;
        let mut record = self.hud.record().next_round();
        let clock = self.fight.clock;
        self.fight = if self.fight.wins.contains(&ROUNDS_TO_WIN) {
            record = record.next_fight();
            Fight::new([RYU, KEN], self.fight.rng)
        } else {
            self.fight.next_round()
        };
        self.fight.clock = clock;
        self.stage = Stage::new(program, record.round == 0)?;
        self.hud = Hud::new(program, record, &self.fight)?;
        (self.frames, self.ended) = (1, 0);
        Ok(())
    }

    fn advance(&mut self, inputs: [u16; 2]) -> Result<(), DataError> {
        let Self { rom, fight, stage, hud, .. } = self;
        let program = &rom.program;
        fight.waiting = hud.is_waiting();
        let has_step = fight.starts_step();
        hud.frame(program, fight)?;
        if has_step {
            fight.step(program, inputs)?;
            let camera = (fight.camera.x, fight.camera.y);
            stage.step(program, camera, fight.shake_height(), fight.has_celebration())?;
            hud.step(program, fight)?;
        } else {
            for (fighter, input) in fight.fighters.iter_mut().zip(inputs) {
                fighter.last_input = input;
            }
        }
        Ok(())
    }

    /// Level of the light of the screen, or nothing if it is black.
    fn light(&self) -> Option<u32> {
        if self.ended >= FADE_DELAY {
            (FULL_LIGHT - 1).checked_sub((self.ended - FADE_DELAY) / FADE_STEP)
        } else {
            Some(self.frames.div_ceil(FADE_STEP).min(FULL_LIGHT))
        }
    }

    /// The current round.
    pub fn fight(&self) -> &Fight {
        &self.fight
    }

    /// Draws the frame as RGBA.
    pub fn draw(&self, picture: &mut [u8]) -> Result<(), DataError> {
        let Some(light) = self.light() else {
            picture.chunks_exact_mut(4).for_each(|pixel| pixel.copy_from_slice(&[0, 0, 0, 255]));
            return Ok(());
        };
        let faded = |channel: u8| (u32::from(channel) * (15 + 2 * light) / 45) as u8;
        let scene = Scene::new(&self.rom.program, &self.fight, &self.stage, &self.hud)?;
        let layer = ObjectLayer::new(&self.rom.graphics, &scene.objects());
        for (i, pixel) in picture.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % SCREEN.0, i / SCREEN.0);
            let color = match layer.get(x + SCREEN_ORIGIN.0, y + SCREEN_ORIGIN.1) {
                Some((palette, pen)) => Some(self.palettes[usize::from(palette)][usize::from(pen)]),
                None => self.stage.pixel(&self.rom.graphics, x, y),
            };
            let [red, green, blue] = color.unwrap_or_default().map(faded);
            pixel.copy_from_slice(&[red, green, blue, 255]);
        }
        Ok(())
    }

    /// Checksum of the pictures of a fixed sequence of inputs, to compare the web build with
    /// the native one.
    pub fn self_check(&mut self) -> Result<u32, DataError> {
        // Frames, and what each player holds in them.
        const SCRIPT: [(u32, [u16; 2]); 17] = [
            (170, [0, 0]),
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

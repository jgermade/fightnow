//! The game that can be played for now: some of the players, one fight after another. It is the same
//! for the web and for the desktop, which give it the inputs and show what comes out.

use crate::{
    DataError,
    checksum::crc32,
    fight::{BLANKA, CHUN_LI, Character, DHALSIM, Fight, GUILE, HONDA, KEN, RYU, ZANGIEF, input},
    hud::{Hud, Record},
    palette::{self, Rgb, SPRITE_PALETTES},
    rng::Rng,
    rom::RomSet,
    scene::Scene,
    sound::{
        Board,
        orders::{self, Queue},
    },
    stage::{self, Stage},
    video::{ObjectLayer, SCREEN_ORIGIN, WIDE_SCREEN},
};

use alloc::{vec, vec::Vec};

pub use crate::video::SCREEN;

/// Bits of the inputs of the second player, over those of the first one.
pub const SECOND_PLAYER: u32 = 16;

/// Rounds to win a fight. Then another one starts.
const ROUNDS_TO_WIN: u8 = 2;
/// Frames from the end of a round to the start of the next one, and those that the screen takes
/// to begin to fade.
const PAUSE: u32 = 55;
const FADE_DELAY: u32 = 2;
/// Frames from the end of a round until its music stops.
const SILENCE_DELAY: u32 = 44;
/// Levels of the light of the screen. The lowest one is not black (see
/// [`palette::decode_color`]).
const FULL_LIGHT: u32 = 15;
/// Frames that each level lasts while the screen fades.
const FADE_STEP: u32 = 2;

/// The characters that can be chosen, by their numbers in the original.
pub const CHARACTERS: [Character; 8] = [RYU, HONDA, BLANKA, GUILE, KEN, CHUN_LI, ZANGIEF, DHALSIM];
/// The stages that there are. The original takes the stage from the list of opponents that the
/// machine has for the first player, which starts in one of several places.
pub const STAGES: [u32; 12] = [
    stage::RYU,
    stage::HONDA,
    stage::BLANKA,
    stage::GUILE,
    stage::KEN,
    stage::CHUN_LI,
    stage::ZANGIEF,
    stage::DHALSIM,
    stage::BISON,
    stage::SAGAT,
    stage::BALROG,
    stage::VEGA,
];

/// Who fights, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    /// Two of the [`CHARACTERS`]. In this version of the game they cannot be the same one.
    pub players: [Character; 2],
    /// One of the [`STAGES`].
    pub stage: u32,
}

impl Match {
    /// By the numbers of both characters and of the stage. Nothing if one of them is not in
    /// [`CHARACTERS`] or [`STAGES`], or if both characters are the same.
    pub fn choose(players: [u32; 2], stage: u32) -> Option<Self> {
        let find = |number| CHARACTERS.into_iter().find(|one| u32::from(one.index) == number);
        let playing = Self { players: [find(players[0])?, find(players[1])?], stage };
        (players[0] != players[1] && STAGES.contains(&stage)).then_some(playing)
    }
}

impl Default for Match {
    fn default() -> Self {
        Self { players: [RYU, KEN], stage: STAGES[0] }
    }
}

/// What is seen of the fight. It does not change what happens in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    /// What the arcade shows.
    #[default]
    Original,
    /// More of the stage to the sides, for a 16:9 screen.
    Wide,
}

impl View {
    /// Pixels of its picture. They are not square: those of the original view fill a 4:3 screen.
    pub fn size(self) -> (usize, usize) {
        match self {
            Self::Original => SCREEN,
            Self::Wide => WIDE_SCREEN,
        }
    }
}

/// The game, from the first round on.
pub struct Game {
    rom: RomSet,
    palettes: [[Rgb; 16]; SPRITE_PALETTES],
    playing: Match,
    fight: Fight,
    stage: Stage,
    hud: Hud,
    board: Board,
    orders: Queue,
    /// Frames since the start of the round, and since its end.
    frames: u32,
    ended: u32,
}

impl Game {
    /// Starts a fight.
    pub fn new(rom: RomSet, playing: Match) -> Result<Self, DataError> {
        let Match { players, stage: number } = playing;
        let palettes = palette::sprites(&rom.program, number)?;
        let fight = Fight::new(players, number, Rng::POWER_ON);
        let stage = Stage::new(&rom.program, number, true, fight.camera.x)?;
        let hud = Hud::new(&rom.program, Record::new(&rom.program)?, &fight)?;
        let board = Board::new(&rom.sound_program, &rom.samples);
        let mut orders = Queue::default();
        // The board misses the first one, as it is still starting.
        orders::SILENCE.into_iter().for_each(|order| orders.push(order));
        orders.push(orders::music(&rom.program, number)?);
        Ok(Self { rom, palettes, playing, fight, stage, hud, board, orders, frames: 0, ended: 0 })
    }

    /// Leaves the fight and starts another one.
    pub fn set_match(&mut self, playing: Match) -> Result<(), DataError> {
        let program = &self.rom.program;
        let mut fight = Fight::new(playing.players, playing.stage, self.fight.rng);
        fight.clock = self.fight.clock;
        self.hud = Hud::new(program, Record::new(program)?, &fight)?;
        self.palettes = palette::sprites(program, playing.stage)?;
        self.stage = Stage::new(program, playing.stage, true, fight.camera.x)?;
        (self.playing, self.fight, self.frames, self.ended) = (playing, fight, 0, 0);
        orders::SILENCE.into_iter().for_each(|order| self.orders.push(order));
        self.orders.push(orders::music(program, playing.stage)?);
        Ok(())
    }

    /// Who is playing.
    pub fn playing(&self) -> Match {
        self.playing
    }

    /// Advances one frame. The inputs are those of [`crate::fight::input`].
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        if let Some((order, fade)) = self.orders.pop() {
            self.board.send(order, fade);
        }
        self.play(inputs)?;
        self.fight.take_sounds().into_iter().for_each(|order| self.orders.push(order));
        self.board.frame();
        Ok(())
    }

    fn play(&mut self, inputs: u32) -> Result<(), DataError> {
        let inputs = [inputs, inputs >> SECOND_PLAYER].map(|i| i as u16);
        if self.hud.has_ended() {
            self.ended += 1;
            if self.ended == SILENCE_DELAY {
                orders::SILENCE.into_iter().for_each(|order| self.orders.push(order));
            }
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
        self.orders.push(orders::music(program, self.playing.stage)?);
        let mut record = self.hud.record().next_round();
        let clock = self.fight.clock;
        self.fight = if self.fight.wins.contains(&ROUNDS_TO_WIN) {
            record = record.next_fight();
            self.palettes = palette::sprites(program, self.playing.stage)?;
            Fight::new(self.playing.players, self.playing.stage, self.fight.rng)
        } else {
            self.fight.next_round()
        };
        self.fight.clock = clock;
        self.stage =
            Stage::new(program, self.playing.stage, record.round == 0, self.fight.camera.x)?;
        self.hud = Hud::new(program, record, &self.fight)?;
        (self.frames, self.ended) = (1, 0);
        Ok(())
    }

    fn advance(&mut self, inputs: [u16; 2]) -> Result<(), DataError> {
        let Self { rom, palettes, fight, stage, hud, .. } = self;
        let program = &rom.program;
        fight.waiting = hud.is_waiting();
        let has_step = fight.starts_step();
        hud.frame(program, fight)?;
        if has_step {
            let had_flames = fight.has_blue_flames();
            fight.step(program, inputs)?;
            if fight.has_blue_flames() && !had_flames {
                palettes[palette::BLUE_FLAMES] = palette::blue_flames(program)?;
            }
            let camera = (fight.camera.x, fight.camera.y);
            stage.step(
                program,
                camera,
                fight.has_quake(),
                fight.has_celebration(),
                fight.shown(),
            )?;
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

    /// Draws the frame as RGBA. The picture has to have the [size](View::size) of the view.
    pub fn draw(&self, view: View, picture: &mut [u8]) -> Result<(), DataError> {
        let Some(light) = self.light() else {
            picture.chunks_exact_mut(4).for_each(|pixel| pixel.copy_from_slice(&[0, 0, 0, 255]));
            return Ok(());
        };
        let faded = |channel: u8| (u32::from(channel) * (15 + 2 * light) / 45) as u8;
        let Self { rom, fight, stage, hud, .. } = self;
        let (left, layer, origin) = match view {
            View::Original => {
                let scene = Scene::new(&rom.program, fight, stage, hud)?;
                (0, ObjectLayer::new(&rom.graphics, &scene.objects()), SCREEN_ORIGIN.0)
            }
            View::Wide => {
                let left = stage.wide_left();
                let scene = Scene::wide(&rom.program, fight, stage, hud, left)?;
                let first = left as i16 + SCREEN_ORIGIN.0 as i16;
                (left, ObjectLayer::wide(&rom.graphics, &scene.objects(), first), 0)
            }
        };
        let width = view.size().0;
        for (i, pixel) in picture.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % width, i / width);
            let column = left + x as i32;
            let sprite =
                |(palette, pen): (u8, u8)| self.palettes[usize::from(palette)][usize::from(pen)];
            let color = stage
                .pixel_in_front(&rom.graphics, column, y)
                .or_else(|| layer.get(x + origin, y + SCREEN_ORIGIN.1).map(sprite))
                .or_else(|| stage.pixel(&rom.graphics, column, y));
            let [red, green, blue] = color.unwrap_or_default().map(faded);
            pixel.copy_from_slice(&[red, green, blue, 255]);
        }
        Ok(())
    }

    /// The sound since the last call: one channel, with
    /// [`SAMPLE_RATE`](crate::sound::SAMPLE_RATE) samples per second.
    pub fn take_samples(&mut self) -> Vec<i16> {
        self.board.take_samples()
    }

    /// Checksum of the pictures and the sound of a fixed sequence of inputs, to compare the web build with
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
                self.draw(View::Original, &mut picture)?;
                checksums.extend(crc32(&picture).to_le_bytes());
                checksums.extend(self.take_samples().into_iter().flat_map(i16::to_le_bytes));
            }
        }
        Ok(crc32(&checksums))
    }
}

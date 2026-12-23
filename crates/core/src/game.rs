//! The game that can be played for now: some of the players, one fight after another. It is the same
//! for the web and for the desktop, which give it the inputs and show what comes out.

use crate::{
    DataError,
    checksum::crc32,
    fight::{
        self, BALROG, BISON, BLANKA, CHUN_LI, Character, DHALSIM, Fight, GUILE, HONDA, KEN, RYU,
        Rank, SAGAT, VEGA, ZANGIEF, input, score,
    },
    hud::{Hud, Record},
    ladder::Ladder,
    palette::{self, Rgb, SPRITE_PALETTES},
    rng::Rng,
    rom::{Program, RomSet},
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
/// Points for playing again after losing. The last digit of the score tells how many times it was.
const CONTINUED: u32 = 1;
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
/// Those that only the computer uses.
pub const BOSSES: [Character; 4] = [BISON, SAGAT, BALROG, VEGA];
/// Instead of the number of an opponent: all of them, one after another, as in the arcade.
pub const EVERYONE: u32 = 12;
/// The levels of the computer go from zero to this one.
pub const HARDEST: u8 = 7;
/// Sets of scripts that the computer has against each opponent.
const SCRIPT_SETS: u8 = 8;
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
    /// Two of the [`CHARACTERS`]. In this version of the game they cannot be the same one. The second one
    /// can be one of the [`BOSSES`] if the computer plays.
    pub players: [Character; 2],
    /// One of the [`STAGES`]. The colors of a boss are among those of his stage, so he is always in it.
    pub stage: u32,
    /// Its level, up to the [`HARDEST`] one, if the computer moves the second player.
    pub computer: Option<u8>,
    /// The opponents are those of the [`Ladder`], each one in their stage. The second player and the
    /// stage that are here do not count.
    pub everyone: bool,
}

impl Match {
    /// By the numbers of both characters and of the stage. Nothing if one of them is not in
    /// [`CHARACTERS`] or [`STAGES`], if both characters are the same, or if a boss is not moved by the
    /// computer. The computer can also be [`EVERYONE`].
    pub fn choose(players: [u32; 2], stage: u32, computer: Option<u8>) -> Option<Self> {
        let is = |number| move |one: &Character| u32::from(one.index) == number;
        let find = |number| CHARACTERS.into_iter().find(is(number));
        let boss = computer.and_then(|_| BOSSES.into_iter().find(is(players[1])));
        if players[1] == EVERYONE {
            let level = computer.filter(|level| *level <= HARDEST)?;
            let one = find(players[0])?;
            return Some(Self {
                players: [one; 2],
                stage: 0,
                computer: Some(level),
                everyone: true,
            });
        }
        let characters = [find(players[0])?, boss.or_else(|| find(players[1]))?];
        let possible = players[0] != players[1]
            && STAGES.contains(&stage)
            && computer.is_none_or(|level| level <= HARDEST);
        let stage = boss.map_or(stage, |boss| boss.index.into());
        possible.then_some(Self { players: characters, stage, computer, everyone: false })
    }

    /// With the current opponent of a list.
    fn against(self, ladder: Option<Ladder>) -> Self {
        let Some(number) = ladder.map(|ladder| ladder.opponent()) else { return self };
        let mut all = CHARACTERS.into_iter().chain(BOSSES);
        let opponent = all.find(|one| one.index == number).unwrap_or(BISON);
        Self { players: [self.players[0], opponent], stage: opponent.index.into(), ..self }
    }

    fn ladder(self, program: &Program, rng: &mut Rng) -> Result<Option<Ladder>, DataError> {
        self.everyone.then(|| Ladder::new(program, self.players[0], rng)).transpose()
    }

    /// The first round. The computer goes on as it was in the `rank`, or as a new game starts.
    fn start(self, program: &Program, rng: Rng, rank: Option<Rank>) -> Result<Fight, DataError> {
        // It does not change the numbers that follow.
        let set = rng.clone().next() % SCRIPT_SETS;
        let mut fight = if fight::is_bonus(self.stage) {
            Fight::new_bonus(self.players[0], self.stage, rng)
        } else {
            Fight::new(self.players, self.stage, rng)
        };
        if let Some(level) = self.computer {
            fight.play_alone(rank.map_or_else(|| Rank::new(program, level), Ok)?, set);
        }
        Ok(fight)
    }
}

impl Default for Match {
    fn default() -> Self {
        Self { players: [RYU, KEN], stage: STAGES[0], computer: None, everyone: false }
    }
}

/// The bonus stage that comes after winning a fight, if any (`0x3CEA`): with those that have been played, the opponents
/// that have been beaten, and the last one of them.
fn next_bonus(played: usize, beaten: usize, last: u8) -> Option<u32> {
    match played {
        0 => (beaten == 3).then_some(stage::CAR),
        1 => (beaten == 6).then_some(stage::BARRELS),
        2 => (last == VEGA.index).then_some(stage::DRUMS),
        _ => None,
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
    /// What was chosen.
    playing: Match,
    /// Who is still left to beat.
    ladder: Option<Ladder>,
    /// How many bonus stages have been played.
    bonuses: usize,
    /// The fight that is going on.
    current: Match,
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
    /// Starts a fight as soon as the machine is turned on.
    pub fn new(rom: RomSet, playing: Match) -> Result<Self, DataError> {
        Self::with_luck(rom, playing, 0)
    }

    /// Starts a fight. Another `luck` gives other random numbers, and another order of the opponents.
    pub fn with_luck(rom: RomSet, playing: Match, luck: u16) -> Result<Self, DataError> {
        let mut rng = Rng::after(luck);
        let ladder = playing.ladder(&rom.program, &mut rng)?;
        let current = playing.against(ladder);
        let number = current.stage;
        let palettes = palette::sprites(&rom.program, number)?;
        let fight = current.start(&rom.program, rng, None)?;
        let stage = Stage::new(&rom.program, number, true, fight.camera.x)?;
        let hud = Hud::new(&rom.program, Record::new(&rom.program)?, &fight)?;
        let board = Board::new(&rom.sound_program, &rom.samples);
        let mut orders = Queue::default();
        // The board misses the first one, as it is still starting.
        orders::SILENCE.into_iter().for_each(|order| orders.push(order));
        orders.push(orders::music(&rom.program, number)?);
        let (frames, ended) = (0, 0);
        Ok(Self {
            rom,
            palettes,
            playing,
            ladder,
            bonuses: 0,
            current,
            fight,
            stage,
            hud,
            board,
            orders,
            frames,
            ended,
        })
    }

    /// Leaves the fight and starts another one.
    pub fn set_match(&mut self, playing: Match) -> Result<(), DataError> {
        let program = &self.rom.program;
        let mut rng = self.fight.rng;
        let ladder = playing.ladder(program, &mut rng)?;
        let current = playing.against(ladder);
        let mut fight = current.start(program, rng, None)?;
        fight.clock = self.fight.clock;
        self.hud = Hud::new(program, Record::new(program)?, &fight)?;
        self.palettes = palette::sprites(program, current.stage)?;
        self.stage = Stage::new(program, current.stage, true, fight.camera.x)?;
        (self.playing, self.ladder, self.bonuses, self.current) = (playing, ladder, 0, current);
        (self.fight, self.frames, self.ended) = (fight, 0, 0);
        orders::SILENCE.into_iter().for_each(|order| self.orders.push(order));
        self.orders.push(orders::music(program, current.stage)?);
        Ok(())
    }

    /// What was chosen.
    pub fn playing(&self) -> Match {
        self.playing
    }

    /// The list of opponents, if the match has it.
    pub fn ladder(&self) -> Option<Ladder> {
        self.ladder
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
        let mut record = self.hud.record().next_round();
        let clock = self.fight.clock;
        let was_bonus = self.fight.is_bonus();
        let is_over = was_bonus || self.fight.wins.contains(&ROUNDS_TO_WIN);
        let won = is_over.then_some(was_bonus || self.fight.wins[0] == ROUNDS_TO_WIN);
        let mut rank = self.fight.next_rank(program, won)?;
        self.fight = if let Some(won) = won {
            let mut score = self.fight.fighters[0].score;
            let mut bonus = None;
            record = record.next_fight();
            if !won {
                score::add(&mut score, CONTINUED);
            } else if let Some(ladder) = self.ladder.filter(|_| !was_bonus) {
                let last = ladder.opponent();
                self.ladder = ladder.next();
                if let Some(ladder) = self.ladder {
                    bonus = next_bonus(self.bonuses, ladder.beaten(), last);
                } else {
                    // There is no ending yet: another game starts.
                    self.ladder = self.playing.ladder(program, &mut self.fight.rng)?;
                    (score, rank, self.bonuses) = (0, None, 0);
                    record = record.next_game();
                }
            }
            self.current = self.playing.against(self.ladder);
            if let Some(stage) = bonus {
                self.bonuses += 1;
                self.current.stage = stage;
                // It does not count as another fight.
                record.battle -= 1;
            }
            self.palettes = palette::sprites(program, self.current.stage)?;
            let mut next = self.current.start(program, self.fight.rng, rank)?;
            if self.current.computer.is_some() {
                next.fighters[0].score = score;
            }
            next
        } else {
            let mut next = self.fight.next_round();
            if let (Some(now), Some(rank)) = (next.rank_mut(), rank) {
                *now = rank;
            }
            next
        };
        self.fight.clock = clock;
        self.stage =
            Stage::new(program, self.current.stage, record.round == 0, self.fight.camera.x)?;
        self.hud = Hud::new(program, record, &self.fight)?;
        self.orders.push(orders::music(program, self.current.stage)?);
        (self.frames, self.ended) = (1, 0);
        Ok(())
    }

    fn advance(&mut self, inputs: [u16; 2]) -> Result<(), DataError> {
        let Self { rom, palettes, fight, stage, hud, .. } = self;
        let program = &rom.program;
        fight.waiting = hud.is_waiting();
        fight.advance_rank(program)?;
        fight.count_presses(inputs);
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
            if stage.is_narrow() && !(0..SCREEN.0 as i32).contains(&column) {
                pixel.copy_from_slice(&[0, 0, 0, 255]);
                continue;
            }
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

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn everyone_needs_the_computer() {
        assert_eq!(Match::choose([4, EVERYONE], 0, None), None);
        assert_eq!(Match::choose([8, EVERYONE], 0, Some(3)), None);
        let all = Match::choose([4, EVERYONE], 2, Some(3)).unwrap();
        assert_eq!((all.players[0], all.computer, all.everyone), (KEN, Some(3), true));
        assert_eq!(Match::choose([4, 0], 2, Some(3)).map(|one| one.everyone), Some(false));
    }

    /// Lets the time of the current fight end until it is over, always with the same winner.
    fn finish(game: &mut Game, winner: usize) {
        let battle = game.hud.record().battle;
        let (ladder, bonus) = (game.ladder, game.fight.is_bonus());
        for _ in 0..8000 {
            let has_time = game.fight.time_left() > 1 && game.fight.outcome().is_none();
            if has_time && !game.hud.is_waiting() && game.frames > 200 {
                game.fight.end_soon(winner);
            }
            game.step(0).unwrap();
            if game.hud.record().battle != battle
                || game.ladder != ladder
                || game.fight.is_bonus() != bonus
            {
                return;
            }
        }
        panic!("the fight does not end");
    }

    #[test]
    #[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
    fn the_opponents_come_one_after_another() {
        let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
        let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
        let playing = Match::choose([4, EVERYONE], 0, Some(3)).unwrap();
        let mut game = Game::new(rom, playing).unwrap();
        let start = game.ladder.unwrap();
        let mut met = Vec::new();
        let score = |game: &Game| game.fight.fighters[0].score;
        let points = |game: &Game| game.fight.rank().unwrap().points();
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        let mut bonuses = Vec::new();
        for beaten in 0..Ladder::LENGTH {
            let ladder = game.ladder.unwrap();
            let opponent = game.fight.fighters[1].character;
            assert_eq!((ladder.beaten(), ladder.opponent()), (beaten, opponent.index));
            assert_eq!(game.fight.stage, u32::from(opponent.index));
            met.push(opponent);
            if beaten == 1 {
                // The same one again, with one more point.
                let before = (score(&game), points(&game));
                finish(&mut game, 1);
                assert_eq!((game.ladder, score(&game)), (Some(ladder), before.0 + 1));
                assert!(points(&game) <= before.1);
                assert_eq!(game.hud.record().battle, 3);
            }
            let before = score(&game);
            finish(&mut game, 0);
            game.draw(View::Original, &mut picture).unwrap();
            if game.fight.is_bonus() {
                bonuses.push((beaten + 1, game.fight.stage));
                assert_eq!(game.fight.fighters[0].character, KEN);
                let before = (score(&game), points(&game), game.hud.record().battle);
                // Nobody touches anything.
                finish(&mut game, 0);
                assert!(!game.fight.is_bonus());
                assert_eq!((score(&game), points(&game)), (before.0, before.1));
                assert_eq!(game.hud.record().battle, before.2 + 1);
            }
            if beaten + 1 < Ladder::LENGTH {
                assert!(score(&game) > before);
            }
        }
        assert_eq!(met[7..], [BALROG, VEGA, SAGAT, BISON]);
        assert_eq!(bonuses, [(3, stage::CAR), (6, stage::BARRELS), (9, stage::DRUMS)]);
        met[..7].sort_by_key(|one| one.index);
        assert_eq!(met[..7], [RYU, HONDA, BLANKA, GUILE, CHUN_LI, ZANGIEF, DHALSIM]);
        // Another game.
        assert_eq!((game.ladder.unwrap().beaten(), score(&game)), (0, 0));
        assert_eq!(game.hud.record().battle, 1);
        assert_eq!(points(&game), 56);
        // Not everybody gets the same order.
        let mut orders: Vec<_> = (0..20)
            .map(|luck| playing.ladder(&game.rom.program, &mut Rng::after(luck)).unwrap().unwrap())
            .collect();
        assert!(orders.contains(&start));
        orders.sort_by_key(Ladder::opponent);
        orders.dedup();
        assert_eq!(orders.len(), 4);
    }
}

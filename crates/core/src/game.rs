//! The game that can be played for now: one fight after another, with the screens of the arcade around them
//! or without them. It is the same for the web and for the desktop, which give it the inputs and show what
//! comes out.

use crate::{
    DataError,
    between::Art,
    checksum::crc32,
    fight::{
        self, BALROG, BISON, BLANKA, CAMMY, CHUN_LI, Character, DEE_JAY, DHALSIM, FEI_LONG, Fight,
        GUILE, HAWK, HONDA, KEN, RYU, Rank, SAGAT, VEGA, ZANGIEF, input, score,
    },
    hud::{Hud, Record},
    ladder::Ladder,
    mesh::blend,
    palette::{self, FULL_LIGHT, Rgb, SHADOW_PALETTE, SPRITE_PALETTES},
    rng::Rng,
    rom::{Program, RomSet, Variant},
    scene::{Place, Scene},
    screens::Ending,
    smooth::{Canvas, Look, Plain, Smoother, Smoothing},
    sound::{Format, Sound, orders},
    stage::{self, Stage},
    video::{ObjectLayer, SCREEN_ORIGIN, Stamp, WIDE_SCREEN},
};

use alloc::{rc::Rc, vec, vec::Vec};

pub use crate::video::SCREEN;

mod arcade;
mod attract;
mod seats;
mod training;
use arcade::Arcade;
use training::Training;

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
/// Frames that each level lasts while the screen fades.
const FADE_STEP: u32 = 2;

/// The characters that can be chosen, by their numbers in the original.
pub const CHARACTERS: [Character; 8] = [RYU, HONDA, BLANKA, GUILE, KEN, CHUN_LI, ZANGIEF, DHALSIM];
/// Those that only the computer uses in *The World Warrior*. In *Champion Edition* everybody can.
pub const BOSSES: [Character; 4] = [BISON, SAGAT, BALROG, VEGA];
/// Those that came with *Super Street Fighter II*.
pub const CHALLENGERS: [Character; 4] = [CAMMY, HAWK, FEI_LONG, DEE_JAY];
/// Instead of the number of an opponent: all of them, one after another, as in the arcade.
pub const EVERYONE: u32 = 0x40;
/// Instead of the number of the first player: the game as in the arcade, with its title.
pub const ARCADE: u32 = 0x41;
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

/// Those that came with *Super Street Fighter II*, besides them.
pub const CHALLENGER_STAGES: [u32; 4] =
    [stage::CAMMY, stage::HAWK, stage::FEI_LONG, stage::DEE_JAY];

/// What can be chosen in each variant of the game.
impl Variant {
    /// Those that only the computer has.
    fn bosses(self) -> &'static [Character] {
        if self == Self::WorldWarrior { &BOSSES } else { &[] }
    }

    /// Who the players can be.
    pub fn characters(self) -> impl Iterator<Item = Character> + Clone {
        let bosses = if self == Self::WorldWarrior { &[][..] } else { &BOSSES };
        let new = if self == Self::Super { &CHALLENGERS[..] } else { &[] };
        CHARACTERS.iter().chain(bosses).chain(new).copied()
    }

    /// Who the computer can be.
    pub fn opponents(self) -> impl Iterator<Item = Character> + Clone {
        self.characters().chain(self.bosses().iter().copied())
    }

    /// Whether only the computer has this one, who never leaves their stage.
    pub fn is_boss(self, number: u32) -> bool {
        self.bosses().iter().any(|one| u32::from(one.index) == number)
    }

    /// Both players can be the same one.
    pub fn has_mirrors(self) -> bool {
        self != Self::WorldWarrior
    }

    /// Where they can fight.
    pub fn stages(self) -> impl Iterator<Item = u32> + Clone {
        let new = if self == Self::Super { &CHALLENGER_STAGES[..] } else { &[] };
        STAGES.iter().chain(new).copied()
    }
}

/// What is played to compare builds: frames, and what each player holds in them.
pub(crate) const CHECKED: [(u32, [u16; 2]); 17] = [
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

/// Who fights, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    /// Two of the [`CHARACTERS`]. In *The World Warrior* they cannot be the same one, and the second one can be
    /// one of the [`BOSSES`] if the computer plays. In *Champion Edition* they are any of both lists.
    pub players: [Character; 2],
    /// Who wears the other colors, which only *Champion Edition* has. If both players have the same character and
    /// colors, the second one changes them.
    pub outfits: [u8; 2],
    /// One of the [`STAGES`]. The colors of a boss are among those of his stage, so he is always in it.
    pub stage: u32,
    /// Its level, up to the [`HARDEST`] one, if the computer moves the second player.
    pub computer: Option<u8>,
    /// The opponents are those of the [`Ladder`], each one in their stage. The second player and the
    /// stage that are here do not count.
    pub everyone: bool,
    /// The game starts with the title, where one or two players choose their characters. Only the level
    /// counts then.
    pub arcade: bool,
    /// Who plays alone is at the right, and the computer at the left. It happens in the arcade after beating the player
    /// that was there.
    pub at_right: bool,
}

impl Match {
    /// By the numbers of both characters and of the stage. Nothing if they are not possible in the
    /// variant of the game: see [`Match::players`].
    /// The computer can also be [`EVERYONE`], and the first player [`ARCADE`].
    pub fn choose(
        variant: Variant,
        players: [u32; 2],
        stage: u32,
        computer: Option<u8>,
    ) -> Option<Self> {
        if players[0] == ARCADE {
            return computer.filter(|level| *level <= HARDEST).map(Self::arcade);
        }
        let find = |number| variant.characters().find(|one| u32::from(one.index) == number);
        let boss = computer
            .and_then(|_| variant.bosses().iter().find(|one| u32::from(one.index) == players[1]))
            .copied();
        if players[1] == EVERYONE {
            let level = computer.filter(|level| *level <= HARDEST)?;
            let one = find(players[0])?;
            return Some(Self {
                players: [one; 2],
                outfits: [0; 2],
                stage: 0,
                computer: Some(level),
                everyone: true,
                arcade: false,
                at_right: false,
            });
        }
        let characters = [find(players[0])?, boss.or_else(|| find(players[1]))?];
        let possible = (variant.has_mirrors() || players[0] != players[1])
            && variant.stages().any(|one| one == stage)
            && computer.is_none_or(|level| level <= HARDEST);
        let stage = boss.map_or(stage, |boss| boss.index.into());
        possible.then_some(Self {
            players: characters,
            outfits: [0; 2],
            stage,
            computer,
            everyone: false,
            arcade: false,
            at_right: false,
        })
    }

    /// The game of the arcade, with a level for the computer.
    pub fn arcade(level: u8) -> Self {
        Self { computer: Some(level.min(HARDEST)), everyone: true, arcade: true, ..Self::default() }
    }

    /// One of all of them, by number.
    pub(crate) fn character(number: u8) -> Option<Character> {
        CHARACTERS.into_iter().chain(BOSSES).chain(CHALLENGERS).find(|one| one.index == number)
    }

    /// With the current opponent of a list.
    fn against(self, ladder: Option<Ladder>) -> Self {
        let Some(number) = ladder.map(|ladder| ladder.opponent()) else { return self };
        let opponent = Self::character(number).unwrap_or(BISON);
        let mut next = Self { stage: stage::from_super(opponent.index.into()), ..self };
        let computer = 1 - self.lone_player();
        (next.players[computer], next.outfits[computer]) = (opponent, 0);
        next
    }

    /// The number of who plays against the computer.
    fn lone_player(self) -> usize {
        self.at_right.into()
    }

    fn ladder(self, program: &Program, rng: &mut Rng) -> Result<Option<Ladder>, DataError> {
        (self.everyone && !self.arcade)
            .then(|| Ladder::new(program, self.players[0], rng))
            .transpose()
    }

    /// The first round. The computer goes on as it was in the `rank`, or as a new game starts.
    fn start(self, program: &Program, rng: Rng, rank: Option<Rank>) -> Result<Fight, DataError> {
        // It does not change the numbers that follow.
        let set = rng.clone().next() % SCRIPT_SETS;
        let mut fight = if fight::is_bonus(self.stage) {
            let player = self.lone_player();
            Fight::new_bonus(self.players[player], player, self.stage, rng)
        } else {
            Fight::new(self.players, self.stage, rng)
        };
        let [one, two] = &mut fight.fighters;
        (one.outfit, two.outfit) = self.outfits.into();
        if one.character == two.character && one.outfit == two.outfit {
            let (own, other) = if self.at_right { (two, one) } else { (one, two) };
            other.outfit = u8::from(own.outfit == 0);
        }
        if let Some(level) = self.computer {
            let rank = rank.map_or_else(|| Rank::new(program, level), Ok)?;
            fight.play_with_computer(1 - self.lone_player(), rank, set);
        }
        Ok(fight)
    }

    /// The first round after another fight. The points of the players of the arcade go on, and those of who plays alone.
    fn start_after(
        self,
        program: &Program,
        last: &Fight,
        rank: Option<Rank>,
    ) -> Result<Fight, DataError> {
        let mut fight = self.start(program, last.rng, rank)?;
        fight.clock = last.clock;
        for (player, fighter) in fight.fighters.iter_mut().enumerate() {
            let is_alone = self.computer.is_some();
            if if is_alone { player == self.lone_player() } else { self.arcade } {
                fighter.score = last.fighters[player].score;
            }
        }
        Ok(fight)
    }
}

impl Default for Match {
    fn default() -> Self {
        Self {
            players: [RYU, KEN],
            outfits: [0; 2],
            stage: STAGES[0],
            computer: None,
            everyone: false,
            arcade: false,
            at_right: false,
        }
    }
}

/// The bonus stage that comes after winning a fight, if any (`0x3CEA`): with those that have been played, and the
/// opponents that have been beaten.
fn next_bonus(played: usize, beaten: usize) -> Option<u32> {
    match played {
        0 => (beaten == 3).then_some(stage::CAR),
        1 => (beaten == 6).then_some(stage::BARRELS),
        2 => (beaten == 9).then_some(stage::DRUMS),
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
    /// See [`AnyGame::widen_walls`](crate::any::AnyGame::widen_walls).
    has_wide_walls: bool,
    hud: Hud,
    sound: Sound,
    /// How the computer is after the last fight.
    rank: Option<Rank>,
    /// The stage of the last fight that was not a bonus one.
    last_stage: u32,
    /// What there is around the fights, if it is not only them.
    arcade: Option<Arcade>,
    training: Option<Training>,
    /// Frames since the start of the round or the screen, and since its end.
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
        let mut palettes = palette::sprites(&rom.program, number)?;
        let fight = current.start(&rom.program, rng, None)?;
        fight.dress(&rom.program, &mut palettes)?;
        let stage = Stage::new(&rom.program, number, true, fight.camera.x)?;
        let hud = Hud::new(&rom.program, Record::new(&rom.program)?, &fight)?;
        let mut sound = Sound::new(&rom);
        // The board misses the first one, as it is still starting.
        orders::SILENCE.into_iter().for_each(|order| sound.ask(order));
        let arcade = playing.arcade.then(|| Arcade::new(&rom.program, &fight.rng)).transpose()?;
        if arcade.is_none() {
            sound.ask(orders::music(&rom.program, number)?);
        }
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
            has_wide_walls: false,
            hud,
            sound,
            rank: None,
            last_stage: number,
            arcade,
            training: None,
            frames,
            ended,
        })
    }

    /// See [`AnyGame::widen_walls`](crate::any::AnyGame::widen_walls).
    pub fn widen_walls(&mut self, are_wide: bool) {
        self.has_wide_walls = are_wide;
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
        fight.dress(program, &mut self.palettes)?;
        self.stage = Stage::new(program, current.stage, true, fight.camera.x)?;
        (self.playing, self.ladder, self.bonuses, self.current) = (playing, ladder, 0, current);
        (self.fight, self.frames, self.ended) = (fight, 0, 0);
        self.arcade = playing.arcade.then(|| Arcade::new(program, &self.fight.rng)).transpose()?;
        self.rank = None;
        orders::SILENCE.into_iter().for_each(|order| self.sound.ask(order));
        if self.arcade.is_none() {
            self.sound.ask(orders::music(program, current.stage)?);
        }
        self.forget_start();
        Ok(())
    }

    /// What was chosen.
    pub fn playing(&self) -> Match {
        self.playing
    }

    /// Which game it is.
    pub fn variant(&self) -> Variant {
        self.rom.program.variant()
    }

    /// There is a fight, and not one of the screens around it.
    pub fn is_fighting(&self) -> bool {
        self.arcade.as_ref().is_none_or(|arcade| arcade.screen.is_none())
    }

    /// It waits for somebody to press [`input::START`].
    pub fn waits_for_start(&self) -> bool {
        self.arcade.as_ref().is_some_and(Arcade::waits_for_start)
    }

    /// This player does not play, and can come to fight against who does with [`input::START`].
    pub fn is_invited(&self, player: usize) -> bool {
        self.arcade.as_ref().is_some_and(|arcade| arcade.is_invited(player))
    }

    /// The list of opponents, while somebody plays against them.
    pub fn ladder(&self) -> Option<Ladder> {
        self.ladder.filter(|_| self.current.computer.is_some())
    }

    /// Advances one frame. The inputs are those of [`crate::fight::input`].
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        self.sound.send();
        self.play(inputs)?;
        self.write_seats()?;
        self.fight.take_asked().into_iter().for_each(|order| self.sound.ask(order));
        self.sound.frame();
        Ok(())
    }

    fn play(&mut self, inputs: u32) -> Result<(), DataError> {
        // There is nothing more to show in a bonus stage, and the shows are only pictures.
        let can_be_wide = self.has_wide_walls && !self.stage.is_narrow() && !self.fight.is_show();
        self.fight.camera.wide = can_be_wide.then(|| self.stage.wide_left() as i16);
        self.show_room();
        let inputs = [inputs, inputs >> SECOND_PLAYER].map(|i| i as u16);
        let inputs = self.ask_partner(inputs);
        self.step_seats(inputs)?;
        let Some(inputs) = self.step_demo(inputs)? else { return Ok(()) };
        if self.step_screen(inputs)? {
            return Ok(());
        }
        let inputs = inputs.map(|input| input & !input::START);
        if self.hud.has_ended() {
            if self.starts_ending() {
                return self.start_ending();
            }
            self.ended += 1;
            if self.ended == SILENCE_DELAY {
                // In *Super Street Fighter II* the music goes on in the next round.
                let ends = !self.rom.program.is_super()
                    || self.fight.is_bonus()
                    || self.fight.wins.contains(&ROUNDS_TO_WIN);
                let orders = if ends { orders::SILENCE } else { orders::NEXT_ROUND };
                orders.into_iter().for_each(|order| self.sound.ask(order));
            }
            if self.ended < PAUSE {
                return Ok(());
            }
            self.start_round()?;
        } else {
            self.frames += 1;
        }
        self.advance(inputs)?;
        self.follow_training()?;
        // The original does not wait for the screen, and it does about two steps per frame.
        let pressed = (inputs[0] | inputs[1]) & !input::DIRECTIONS != 0;
        if pressed && self.hud.can_hurry() && !self.is_demo() {
            self.advance(inputs)?;
        }
        self.start_challenge();
        Ok(())
    }

    /// Starts the next round, or another fight if somebody has won this one.
    fn start_round(&mut self) -> Result<(), DataError> {
        let program = &self.rom.program;
        let mut record = self.hud.record().next_round();
        let was_bonus = self.fight.is_bonus();
        if let Some(arcade) = &mut self.arcade {
            let is_beaten = self.current.computer.is_some()
                && self.fight.wins[1 - self.current.lone_player()] > 0;
            arcade.has_lost |= !was_bonus && is_beaten;
        }
        let is_over = was_bonus
            || self.fight.wins.contains(&ROUNDS_TO_WIN)
            || self.fight.is_lost_by_both(program);
        if is_over && self.arcade.is_some() {
            return self.finish_fight(record);
        }
        if self.arcade.as_ref().is_some_and(Arcade::is_challenged) {
            let rank = self.fight.next_rank(program, None)?;
            if let (Some(now), Some(rank)) = (self.fight.rank_mut(), rank) {
                *now = rank;
            }
            return self.take_challenge().map(|_| ());
        }
        let won = is_over.then_some(was_bonus || self.fight.wins[0] == ROUNDS_TO_WIN);
        let mut rank = self.fight.next_rank(program, won)?;
        self.fight = if let Some(won) = won {
            let score = &mut self.fight.fighters[0].score;
            let mut bonus = None;
            record = record.next_fight();
            if !won {
                score::add(score, CONTINUED);
            } else if let Some(ladder) = self.ladder.filter(|_| !was_bonus) {
                self.ladder = ladder.next();
                if let Some(ladder) = self.ladder {
                    bonus = next_bonus(self.bonuses, ladder.beaten());
                } else {
                    // Another game starts.
                    (*score, rank, self.bonuses) = (0, None, 0);
                    self.ladder = self.playing.ladder(program, &mut self.fight.rng)?;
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
            self.current.start_after(program, &self.fight, rank)?
        } else {
            let mut next = self.fight.next_round(program);
            if let (Some(now), Some(rank)) = (next.rank_mut(), rank) {
                *now = rank;
            }
            next.clock = self.fight.clock;
            next
        };
        self.enter(record)
    }

    /// Shows the round that has just been made.
    fn enter(&mut self, record: Record) -> Result<(), DataError> {
        let program = &self.rom.program;
        if record.round == 0 {
            self.palettes = palette::sprites(program, self.current.stage)?;
            self.fight.dress(program, &mut self.palettes)?;
        }
        self.stage =
            Stage::new(program, self.current.stage, record.round == 0, self.fight.camera.x)?;
        let other = self.hud.has_other_music() || record.round == 0;
        self.hud = Hud::new(program, record, &self.fight)?;
        if other || !program.is_super() {
            self.sound.ask(orders::music(program, self.current.stage)?);
        }
        (self.frames, self.ended) = (1, 0);
        Ok(())
    }

    fn advance(&mut self, inputs: [u16; 2]) -> Result<(), DataError> {
        let Self { rom, palettes, fight, stage, hud, .. } = self;
        let program = &rom.program;
        fight.waiting = hud.is_waiting();
        fight.advance_rank(program)?;
        fight.count_presses(inputs);
        let has_step = fight.starts_step(program);
        hud.frame(program, fight)?;
        if has_step {
            fight.advance(program, inputs, palettes)?;
            let camera = (fight.camera.x, fight.camera.y);
            stage.step(
                program,
                camera,
                fight.has_quake(),
                fight.has_celebration(),
                fight.shown(),
            )?;
            for &(number, colors) in stage.sprite_colors() {
                palettes[number] = colors;
            }
            hud.step(program, fight)?;
        } else {
            if fight.goes_on(program) {
                stage.wait((fight.camera.x, fight.camera.y));
            }
            for (fighter, input) in fight.fighters.iter_mut().zip(inputs) {
                fighter.last_input = input;
            }
        }
        Ok(())
    }

    /// Level of the light of the screen, or nothing if it is black.
    fn light(&self) -> Option<u32> {
        if let Some(ending) = self.arcade.as_ref().and_then(Arcade::ending) {
            ending.light()
        } else if self.ended >= FADE_DELAY {
            (FULL_LIGHT - 1).checked_sub((self.ended - FADE_DELAY) / self.fade_step())
        } else {
            Some(self.frames.div_ceil(self.fade_step()).min(FULL_LIGHT))
        }
    }

    /// The current round.
    pub fn fight(&self) -> &Fight {
        &self.fight
    }

    /// Draws the frame as RGBA. The picture has to have the [size](View::size) of the view.
    pub fn draw(&self, view: View, picture: &mut [u8]) -> Result<(), DataError> {
        self.paint(view, &[None, None], &mut Plain::new(picture, false))
    }

    /// The same with its edges smoothed. The picture has the size of the view, as many times as
    /// the [scale](Smoothing::scale) to each side.
    pub fn draw_smooth(
        &self,
        view: View,
        look: impl Into<Look>,
        smoother: &mut Smoother,
        picture: &mut [u8],
    ) -> Result<(), DataError> {
        let Look { smoothing, blends, between } = look.into();
        let arts = if between {
            smoother.between.find(&self.rom, &self.palettes, &self.fight)?
        } else {
            [None, None]
        };
        if smoothing == Smoothing::Off {
            self.paint(view, &arts, &mut Plain::new(picture, blends))?;
        } else {
            smoother.clear(view.size(), blends);
            self.paint(view, &arts, smoother)?;
            smoother.finish(smoothing, picture);
        }
        self.draw_training(view, smoothing.scale(), picture)
    }

    /// `arts` is what the fighters look like, if it is not one of their drawings.
    fn paint(
        &self,
        view: View,
        arts: &[Option<Rc<Art>>; 2],
        canvas: &mut impl Canvas,
    ) -> Result<(), DataError> {
        let (width, height) = view.size();
        let Some(light) = self.light() else {
            for i in 0..width * height {
                canvas.put(i, self.lit_pixel(view, i).unwrap_or_default());
            }
            return Ok(());
        };
        let faded = |color: Rgb| palette::faded(color, light);
        if let Some(arcade) = &self.arcade
            && let Some(screen) = arcade.canvas(&self.rom.program)?
        {
            screen.draw(&self.rom.graphics, width, |i, color| canvas.put(i, faded(color)));
            return Ok(());
        }
        if let Some(ending) = self.arcade.as_ref().and_then(Arcade::ending)
            && !ending.shows_fight()
        {
            let program = &self.rom.program;
            return ending.draw(program, &self.rom.graphics, width, |i, color| {
                canvas.put(i, faded(color));
            });
        }
        let Self { rom, fight, stage, hud, .. } = self;
        let ending = self.arcade.as_ref().and_then(Arcade::ending);
        let camera = (fight.camera.x, fight.camera.y);
        let last = |ending: &Ending, left: Option<i32>| {
            let visitors = ending.visitors(&rom.program, camera, left.is_some())?;
            Scene::last(&rom.program, fight, stage, visitors, left)
        };
        let blends = canvas.blends();
        let shadow = blends.then_some((SHADOW_PALETTE as u8, 0));
        let sprites = |scene: Scene, left: Option<i16>| {
            let places = scene.fighters.clone().into_iter().zip(arts);
            let stamps: Vec<_> = places
                .filter_map(|(place, art)| {
                    let Place { objects, at, is_mirrored } = place?;
                    Some(Stamp { objects, art: art.as_deref()?, at, is_mirrored })
                })
                .collect();
            let objects = scene.objects();
            ObjectLayer::with_stamps(&rom.graphics, &objects, left, shadow, &stamps)
        };
        let (left, layer, origin) = match view {
            View::Original => {
                let scene = match ending {
                    Some(ending) => last(ending, None),
                    None => Scene::new(&rom.program, fight, stage, hud),
                }?;
                (0, sprites(scene, None), SCREEN_ORIGIN.0)
            }
            View::Wide => {
                let left = stage.wide_left();
                let scene = match ending {
                    Some(ending) => last(ending, Some(left)),
                    None => Scene::wide(&rom.program, fight, stage, hud, left),
                }?;
                let first = left as i16 + SCREEN_ORIGIN.0 as i16;
                (left, sprites(scene, Some(first)), 0)
            }
        };
        let art =
            self.art().map(|art| art.scene(i32::from(camera.0) + left, width, camera.1.into()));
        let margin = (width - SCREEN.0) / 2;
        let open = ending.map_or(0..SCREEN.1, Ending::open_lines);
        let words = ending.map(|ending| ending.words(&rom.program)).transpose()?;
        let words = ObjectLayer::new(&rom.graphics, &words.unwrap_or_default());
        for i in 0..width * height {
            let (x, y) = (i % width, i / width);
            let column = left + x as i32;
            if stage.is_narrow() && !(0..SCREEN.0 as i32).contains(&column) {
                canvas.put(i, [0; 3]);
                continue;
            }
            if let Some(color) = self.lit_pixel(view, i) {
                canvas.put(i, color);
                continue;
            }
            let color = |(palette, pen): (u8, u8)| {
                faded(self.palettes[usize::from(palette)][usize::from(pen)])
            };
            let word = || {
                let x = x.checked_sub(margin).filter(|x| *x < SCREEN.0)?;
                words.get(x + SCREEN_ORIGIN.0, y + SCREEN_ORIGIN.1).map(color)
            };
            if !open.contains(&y) {
                canvas.put(i, word().unwrap_or_default());
                continue;
            }
            let veiled = |behind: Rgb| {
                let veils = layer.veils(x + origin, y + SCREEN_ORIGIN.1);
                veils.fold(behind, |behind, (palette, pen, _)| blend(behind, color((palette, pen))))
            };
            let front = || {
                if art.is_some() {
                    return None;
                }
                Some(faded(stage.pixel_in_front(&rom.graphics, column, y)?))
            };
            let sprite = || {
                let dot = layer.get(x + origin, y + SCREEN_ORIGIN.1)?;
                Some((veiled(color(dot)), dot.0))
            };
            let back = || {
                if let Some(art) = &art {
                    return veiled(faded(art.pixel(x, y)));
                }
                let color = stage.pixel(&rom.graphics, column, y).map(faded);
                veiled(color.or_else(word).unwrap_or_default())
            };
            canvas.put_layers(i, front, sprite, back);
        }
        Ok(())
    }

    /// What is over everything, even if there is no light.
    fn lit_pixel(&self, view: View, place: usize) -> Option<Rgb> {
        let ending = self.arcade.as_ref().and_then(Arcade::ending)?;
        let width = view.size().0;
        let x = (place % width).checked_sub((width - SCREEN.0) / 2)?;
        ending.lit_pixel(&self.rom.graphics, x, place / width)
    }

    /// How the samples of [`take_samples`](Self::take_samples) are.
    pub fn sound_format(&self) -> Format {
        self.sound.format()
    }

    /// The sound since the last call.
    pub fn take_samples(&mut self) -> Vec<i16> {
        self.sound.take_samples()
    }

    /// Checksum of the pictures and the sound of a fixed sequence of inputs, to compare the web build with
    /// the native one.
    pub fn self_check(&mut self) -> Result<u32, DataError> {
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        let mut checksums = Vec::new();
        for (frames, [one, two]) in CHECKED {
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
    use super::arcade::Screen;
    use super::*;
    use crate::any::AnySet;
    use crate::fight::Fighter;
    use crate::fight::Outcome;

    const WW: Variant = Variant::WorldWarrior;
    const CE: Variant = Variant::ChampionEdition;

    #[test]
    fn in_champion_edition_anybody_can_be_chosen() {
        let characters = |variant, players, computer| {
            Match::choose(variant, players, 2, computer)
                .map(|one| (one.players.map(|one| one.index), one.stage))
        };
        assert_eq!(characters(WW, [9, 9], None), None);
        assert_eq!(characters(WW, [4, 4], None), None);
        assert_eq!(characters(CE, [9, 9], None), Some(([9, 9], 2)));
        assert_eq!(characters(CE, [4, 4], None), Some(([4, 4], 2)));
        // A boss of the computer is only in his stage in the first variant.
        assert_eq!(characters(WW, [0, 8], Some(3)), Some(([0, 8], 8)));
        assert_eq!(characters(CE, [0, 8], Some(3)), Some(([0, 8], 2)));
        assert_eq!(characters(CE, [12, 0], None), None);
        assert!(Match::choose(CE, [8, EVERYONE], 0, Some(3)).unwrap().everyone);
    }

    #[test]
    fn super_has_sixteen_characters_in_as_many_stages() {
        let choose = |variant, players, stage| Match::choose(variant, players, stage, None);
        let all = Variant::Super;
        let mut numbers: Vec<_> = all.characters().map(|one| one.index).collect();
        numbers.sort_unstable();
        assert!(numbers.into_iter().eq(0..16));
        assert_eq!((all.stages().count(), CE.stages().count()), (16, 12));
        for (number, stage) in (12..16).zip(CHALLENGER_STAGES) {
            assert_eq!(stage::from_super(number), stage);
            let playing = choose(all, [number; 2], stage).unwrap();
            assert_eq!((playing.players[1].index, playing.stage), (number as u8, stage));
            assert_eq!(choose(CE, [number, 0], 0), None);
            assert_eq!(choose(CE, [0, 4], stage), None);
        }
        // The bonus stages cannot be chosen.
        assert_eq!(choose(all, [0, 4], stage::CAR), None);
    }

    #[test]
    fn everyone_needs_the_computer() {
        assert_eq!(Match::choose(WW, [4, EVERYONE], 0, None), None);
        assert_eq!(Match::choose(WW, [8, EVERYONE], 0, Some(3)), None);
        let all = Match::choose(WW, [4, EVERYONE], 2, Some(3)).unwrap();
        assert_eq!((all.players[0], all.computer, all.everyone), (KEN, Some(3), true));
        assert_eq!(Match::choose(WW, [4, 0], 2, Some(3)).map(|one| one.everyone), Some(false));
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
    fn a_mod_of_colors_and_music_does_not_change_the_fight() {
        let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
        let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
        let playing = Match::choose(WW, [0, 4], 0, Some(3)).unwrap();
        let list = "fightnow-mod 1\ngame sf2\nname One\ncolors ryu - - - - - - - - 0f0\n\
                    music ryu a.wav";
        let sound = crate::sound::track::tests::wav(1, 16, 8000, &[0; 8000]);
        let files = [("mod.txt", list.as_bytes()), ("a.wav", &sound)];
        let one = crate::mods::Mod::from_zip(&crate::zip::tests::stored_zip(&files)).unwrap();
        let mut changed = AnySet::Street(rom.clone().into());
        one.apply(&mut changed);
        let AnySet::Street(changed) = changed else { panic!("it is still the same game") };
        let mut games = [rom, *changed].map(|rom| Game::new(rom, playing).unwrap());
        let mut loud = [0; 2];
        for frame in 0..600 {
            let states = games.each_mut().map(|game| {
                game.step(if frame % 50 < 25 { input::RIGHT } else { 0 }.into()).unwrap();
                game.fight.fighters.each_ref().map(|one| (one.pixel_x(), one.pixel_y(), one.health))
            });
            assert_eq!(states[0], states[1], "{frame}");
            for (loud, game) in loud.iter_mut().zip(&mut games) {
                *loud += game.take_samples().iter().map(|one| i64::from(one.abs())).sum::<i64>();
            }
        }
        // Its music is silence.
        assert!(loud[1] < loud[0] / 2, "{loud:?}");
        let pictures = games.each_ref().map(|game| {
            let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
            game.draw(View::Original, &mut picture).unwrap();
            picture.as_chunks::<4>().0.iter().filter(|one| **one == [0, 255, 0, 255]).count()
        });
        assert!(pictures[0] == 0 && pictures[1] > 100, "{pictures:?}");
    }

    /// The computer plays against itself everywhere, as far as the wide view shows.
    #[test]
    #[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
    fn the_walls_can_be_where_the_wide_view_ends() {
        let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
        let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
        let mut farthest = 0;
        for one in 0..12 {
            let playing = Match::choose(WW, [one % 8, (one + 3) % 12], one, Some(7)).unwrap();
            let mut game = Game::new(rom.clone(), playing).unwrap();
            game.widen_walls(true);
            let mut rng = Rng::POWER_ON;
            let mut pressed = 0;
            for frame in 0..4000 {
                if frame % 6 == 0 {
                    pressed = u32::from(u16::from_be_bytes([rng.next(), rng.next()])) & 0x077F;
                }
                game.step(pressed).unwrap_or_else(|e| panic!("{one} {frame}: {e}"));
                let [first, second] = game.fight.fighters.each_ref().map(|one| one.pixel_x());
                farthest = farthest.max((first - second).abs());
            }
        }
        assert!(farthest > SCREEN.0 as i16, "{farthest}");
    }

    #[test]
    #[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
    fn the_game_goes_on_with_its_bugs_fixed() {
        goes_on_with_its_bugs_fixed(env!("FIGHTNOW_ROM_PATH"));
    }

    #[test]
    #[cfg_attr(not(has_champion), ignore = "needs the user's ROM set in roms/sf2ce.zip")]
    fn champion_edition_goes_on_with_its_bugs_fixed() {
        goes_on_with_its_bugs_fixed(env!("FIGHTNOW_CHAMPION_ROM_PATH"));
    }

    #[test]
    #[cfg_attr(not(has_super), ignore = "needs the user's ROM set in roms/ssf2.zip")]
    fn super_goes_on_with_its_bugs_fixed() {
        goes_on_with_its_bugs_fixed(env!("FIGHTNOW_SUPER_ROM_PATH"));
    }

    /// Everybody does things all the time, with the mistakes of the original corrected.
    fn goes_on_with_its_bugs_fixed(path: &str) {
        let data = std::fs::read(path).unwrap();
        let mut set = AnySet::from_zip(&data, &[]).unwrap_or_else(|e| panic!("{e}"));
        set.fix_bugs();
        let AnySet::Street(rom) = set else { panic!("it is another game") };
        assert!(rom.program.fixes());
        let variant = rom.program.variant();
        let everybody: Vec<_> = variant.characters().map(|one| u32::from(one.index)).collect();
        for (at, one) in everybody.iter().copied().enumerate() {
            let other = everybody[everybody.len() - 1 - at];
            let computer = (at % 2 == 0).then_some(7);
            let playing = Match::choose(variant, [one, other], 0, computer).unwrap();
            let mut game = Game::new((*rom).clone(), playing).unwrap();
            let mut rng = Rng::POWER_ON;
            let mut pressed = 0;
            for frame in 0..3000 {
                if frame % 6 == 0 {
                    let mut number = || u32::from(u16::from_be_bytes([rng.next(), rng.next()]));
                    pressed = (number() | number() << 16) & 0x077F_077F;
                }
                game.step(pressed).unwrap_or_else(|e| panic!("{one} {frame}: {e}"));
            }
        }
    }

    #[test]
    #[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
    fn the_opponents_come_one_after_another() {
        let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
        let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
        let playing = Match::choose(WW, [4, EVERYONE], 0, Some(3)).unwrap();
        let mut game = Game::new(rom, playing).unwrap();
        let start = game.ladder.unwrap();
        let mut met = Vec::new();
        let score = |game: &Game| game.fight.fighters[0].score;
        let points = |game: &Game| game.fight.rank().unwrap().points();
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        let mut bonuses = Vec::new();
        for beaten in 0..start.length() {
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
            if beaten + 1 < start.length() {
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

    /// Beats the last opponent of the arcade with a character. The end starts.
    fn beat_everyone(rom: RomSet, character: Character) -> Game {
        let mut game = Game::with_luck(rom, Match::arcade(3), 0).unwrap();
        let program = &game.rom.program;
        let mut ladder = Ladder::new(program, character, &mut Rng::after(0)).unwrap();
        while let Some(next) = ladder.next() {
            ladder = next;
        }
        game.ladder = Some(ladder);
        game.current = Match { players: [character, BISON], ..game.playing }.against(game.ladder);
        game.fight = game.current.start(program, Rng::after(0), None).unwrap();
        game.arcade.as_mut().unwrap().screen = None;
        game.enter(Record::new(&game.rom.program).unwrap()).unwrap();
        for frame in 0..20_000 {
            if !game.is_fighting() {
                return game;
            }
            let [one, other] = &mut game.fight.fighters;
            if other.health > 0 {
                (one.health, other.health) = (Fighter::HEALTH, 1);
                // A blow that takes all of the health does not leave less than nothing.
                other.settled_health = 1;
                one.settled_health = one.health;
            }
            let side = if one.x < other.x { input::RIGHT } else { input::LEFT };
            let kick = if frame % 24 < 3 { input::HIGH_KICK } else { 0 };
            game.step((side | kick).into()).unwrap();
        }
        panic!("the last fight does not end");
    }

    #[test]
    #[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
    fn every_player_has_an_end() {
        let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
        let play = |character: u8| {
            let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
            let mut game = beat_everyone(rom, Match::character(character).unwrap());
            let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
            let mut wide = vec![0; WIDE_SCREEN.0 * WIDE_SCREEN.1 * 4];
            let mut frames = 0;
            while game.arcade.as_ref().unwrap().ending().is_some() {
                game.step(0).unwrap();
                frames += 1;
                if frames % 97 == 0 {
                    game.draw(View::Original, &mut picture).unwrap();
                    game.draw(View::Wide, &mut wide).unwrap();
                }
                assert!(frames < 20_000);
            }
            assert!(game.waits_for_start() && game.ladder.is_none());
            frames
        };
        // As in the original, with the 720 frames that it waits for the name of who does not write it.
        std::thread::scope(|scope| {
            let games = [0, 1, 2, 3, 4, 5, 6, 7].map(|one| scope.spawn(move || play(one)));
            let frames = games.map(|game| game.join().unwrap());
            assert_eq!(frames, [6293, 7647, 6735, 10175, 4859, 5407, 7169, 5013]);
        });
    }

    #[test]
    #[cfg_attr(not(has_champion), ignore = "needs the user's ROM set in roms/sf2ce.zip")]
    fn who_made_champion_edition_depends_on_having_lost() {
        let data = std::fs::read(env!("FIGHTNOW_CHAMPION_ROM_PATH")).unwrap();
        let play = |has_lost: bool| {
            let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
            let mut game = Game::with_luck(rom, Match::arcade(3), 0).unwrap();
            game.see_ending(BISON.index, has_lost).unwrap();
            let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
            let mut wide = vec![0; WIDE_SCREEN.0 * WIDE_SCREEN.1 * 4];
            let mut frames = 0;
            while game.arcade.as_ref().unwrap().ending().is_some() {
                game.step(0).unwrap();
                frames += 1;
                if frames % 97 == 0 {
                    game.draw(View::Original, &mut picture).unwrap();
                    game.draw(View::Wide, &mut wide).unwrap();
                }
                assert!(frames < 20_000);
            }
            assert!(game.waits_for_start());
            frames
        };
        std::thread::scope(|scope| {
            let games = [true, false].map(|has_lost| scope.spawn(move || play(has_lost)));
            assert_eq!(games.map(|game| game.join().unwrap()), [7342, 8390]);
        });
    }

    fn both([one, two]: [u16; 2]) -> u32 {
        u32::from(one) | u32::from(two) << 16
    }

    /// One frame with these buttons and the next one without them.
    fn press(game: &mut Game, inputs: [u16; 2]) {
        game.step(both(inputs)).unwrap();
        game.step(0).unwrap();
    }

    /// Goes on until something happens. The attacks of the first player hurry it.
    fn until(game: &mut Game, what: &str, is_there: impl Fn(&Game) -> bool) {
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        for frame in 0..6000 {
            if is_there(game) {
                game.draw(View::Original, &mut picture).unwrap();
                return;
            }
            if frame % 50 == 0 {
                game.draw(View::Original, &mut picture).unwrap();
            }
            // Everybody chooses who is under the cursor.
            let button = if frame % 8 == 0 { input::LOW_PUNCH } else { 0 };
            game.step(both([button; 2])).unwrap();
        }
        panic!("never {what}");
    }

    fn screen(game: &Game) -> Option<&Screen> {
        game.arcade.as_ref().unwrap().screen.as_ref()
    }

    fn fights(game: &Game) -> bool {
        screen(game).is_none() && game.is_fighting() && !game.hud.is_waiting()
    }

    /// Wins the current fight.
    fn win(game: &mut Game, winner: usize) {
        while screen(game).is_none() {
            until(game, "a round", fights);
            let round = game.hud.record().round;
            game.fight.end_soon(winner);
            while screen(game).is_none() && game.hud.record().round == round {
                game.step(0).unwrap();
            }
        }
    }

    /// Whether this player is moved by the computer.
    fn computers(game: &Game) -> [bool; 2] {
        game.fight.fighters.each_ref().map(|one| one.computer().is_some())
    }

    fn start_arcade(path: &str) -> Game {
        let rom = RomSet::from_zip(&std::fs::read(path).unwrap());
        let rom = rom.unwrap_or_else(|e| panic!("{e}"));
        let mut game = Game::with_luck(rom, Match::arcade(3), 0).unwrap();
        until(&mut game, "the title", |game| game.waits_for_start());
        press(&mut game, [0; 2]);
        press(&mut game, [input::START, 0]);
        until(&mut game, "a fight", fights);
        game
    }

    /// Loses with these points, and returns the game when the time to go on is over.
    fn lose_with(score: u32) -> Game {
        let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
        let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
        let mut game = Game::new(rom, Match::arcade(0)).unwrap();
        for frame in 0..40_000_u32 {
            let button = if frame < 80 { input::START } else { input::LOW_PUNCH };
            let input = if frame % 40 < 3 && frame < 400 { button } else { 0 };
            game.step(input.into()).unwrap();
            let arcade = game.arcade.as_ref().unwrap();
            if arcade.screen.is_none() && !game.is_demo() {
                game.fight.fighters[0].score = score;
                let has_time = game.fight.time_left() > 1 && game.fight.outcome().is_none();
                if has_time && !game.hud.is_waiting() && game.frames > 200 {
                    game.fight.end_soon(1);
                }
            }
            let arcade = game.arcade.as_ref().unwrap();
            if matches!(&arcade.screen, Some(Screen::Continue(one)) if one.is_flashing()) {
                return game;
            }
        }
        panic!("the time to go on does not end");
    }

    #[test]
    #[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
    fn the_best_ones_write_their_names() {
        let is_continue =
            |game: &Game| matches!(game.arcade.as_ref().unwrap().screen, Some(Screen::Continue(_)));
        let best = |game: &Game| {
            let tour = game.arcade.as_ref().unwrap().tour.as_ref().unwrap();
            tour.ranking.entries().map(|entry| (entry.score, entry.name))
        };
        // The same that was done in the original.
        let held = |frame: u32| match frame {
            60..64 | 170..174 | 220..224 | 300..304 => input::LOW_PUNCH,
            90..150 => input::RIGHT,
            200..204 => input::LEFT,
            _ => 0,
        };
        let mut game = lose_with(42_000);
        let before = best(&game);
        let mut frames = 0;
        while is_continue(&game) {
            game.step(held(frames).into()).unwrap();
            frames += 1;
        }
        let after = best(&game);
        assert_eq!((after[0], after[1], after[3]), (before[0], before[1], before[2]));
        assert_eq!(after[2], (42_000, *b"AIH"));
        // They are the 454 of the original, and the time that the light takes to go away.
        assert_eq!(frames, 487);
        assert!(game.waits_for_start());
        // Without so many points it takes only a moment.
        let mut game = lose_with(5_000);
        let mut frames = 0;
        while is_continue(&game) {
            game.step(0).unwrap();
            frames += 1;
        }
        assert!(frames < 200);
        assert_eq!(best(&game), before);
    }

    #[test]
    #[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
    fn a_fight_is_seen_while_nobody_plays() {
        let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
        let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
        let mut game = Game::new(rom, Match::arcade(0)).unwrap();
        let mut seen = Vec::new();
        for _ in 0..19_000 {
            game.step(0).unwrap();
            let arcade = game.arcade.as_ref().unwrap();
            if arcade.screen.is_none() {
                let who = game.fight.fighters.each_ref().map(|one| one.character.index);
                if seen.last() != Some(&(who, game.fight.stage)) {
                    seen.push((who, game.fight.stage));
                }
            }
        }
        // They are always the same four.
        assert_eq!(seen, [([2, 3], 3), ([7, 6], 7), ([5, 1], 1), ([4, 0], 0), ([2, 3], 3)]);
        // Anybody can start in the middle of it.
        while !(game.is_demo() && game.arcade.as_ref().unwrap().screen.is_none()) {
            game.step(0).unwrap();
        }
        game.step(input::START.into()).unwrap();
        assert!(!game.is_demo());
        assert!(matches!(game.arcade.as_ref().unwrap().screen, Some(Screen::Select(_))));
    }

    const START: [[u16; 2]; 2] = [[input::START, 0], [0, input::START]];

    #[test]
    #[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
    fn another_player_can_come_and_take_the_place() {
        take_the_place(env!("FIGHTNOW_ROM_PATH"));
    }

    #[test]
    #[cfg_attr(not(has_champion), ignore = "needs the user's ROM set in roms/sf2ce.zip")]
    fn another_player_can_take_the_place_in_champion_edition() {
        take_the_place(env!("FIGHTNOW_CHAMPION_ROM_PATH"));
    }

    #[test]
    #[cfg_attr(not(has_super), ignore = "needs the user's ROM set in roms/ssf2.zip")]
    fn another_player_can_take_the_place_in_super() {
        take_the_place(env!("FIGHTNOW_SUPER_ROM_PATH"));
    }

    fn take_the_place(path: &str) {
        let mut game = start_arcade(path);
        assert_eq!(computers(&game), [false, true]);
        let (stage, ladder) = (game.fight.stage, game.ladder.unwrap());
        let score = game.fight.fighters[0].score;
        press(&mut game, START[1]);
        assert!(matches!(screen(&game), Some(Screen::Challenge(_))));
        until(&mut game, "a selection", |game| matches!(screen(game), Some(Screen::Select(_))));
        until(&mut game, "a duel", fights);
        assert_eq!((computers(&game), game.fight.stage), ([false; 2], stage));
        assert_eq!(game.fight.fighters.each_ref().map(|one| one.score), [score + 1, 1]);
        // Nobody else can come.
        press(&mut game, [input::START; 2]);
        assert!(screen(&game).is_none());
        win(&mut game, 1);
        assert!(matches!(screen(&game), Some(Screen::Quote(..))));
        let points = game.fight.fighters[1].score;
        until(&mut game, "a fight", fights);
        // Who has won goes on at the same side against the opponent of before, unless it is who has lost.
        assert_eq!(computers(&game), [true, false]);
        assert_eq!(game.fight.stage == stage, ladder.opponent() != RYU.index);
        let next = game.ladder.unwrap();
        assert_eq!(game.fight.fighters[0].character.index, next.opponent());
        assert_eq!((game.fight.fighters[1].score, points > 1), (points, true));
        let is_champion = game.variant() != WW;
        // Ryu, who has lost, is crossed, and in the first edition does not count.
        assert_eq!(game.ladder.unwrap().wins(), usize::from(is_champion));
        assert!(game.fight.rank().is_some());
        win(&mut game, 1);
        until(&mut game, "another opponent", fights);
        assert_eq!(computers(&game), [true, false]);
        assert_ne!(game.ladder.unwrap().opponent(), next.opponent());
        // The computer wins, and the other one takes the place of who has lost.
        win(&mut game, 0);
        until(&mut game, "a countdown", |game| matches!(screen(game), Some(Screen::Continue(_))));
        let ladder = game.ladder;
        press(&mut game, START[0]);
        until(&mut game, "a fight", fights);
        assert_eq!((computers(&game), game.ladder), ([false, true], ladder));
        // Nobody sits there, and the machine asks for somebody again.
        win(&mut game, 1);
        until(&mut game, "the end of the game", Game::waits_for_start);
    }

    #[test]
    #[cfg_attr(not(has_champion), ignore = "needs the user's ROM set in roms/sf2ce.zip")]
    fn another_player_waits_for_the_moment() {
        let data = env!("FIGHTNOW_CHAMPION_ROM_PATH");
        // Between two rounds both choose again, and nobody has won.
        let mut game = start_arcade(data);
        let ladder = game.ladder;
        game.fight.end_soon(0);
        while game.fight.outcome().is_none() {
            game.step(0).unwrap();
        }
        press(&mut game, START[1]);
        assert!(screen(&game).is_none());
        until(&mut game, "a selection", |game| screen(game).is_some());
        assert!(matches!(screen(&game), Some(Screen::Select(_))));
        assert_eq!((game.ladder, game.hud.record().round), (ladder, 0));
        until(&mut game, "a duel", fights);
        assert_eq!((computers(&game), game.fight.wins), ([false; 2], [0; 2]));
        win(&mut game, 0);
        // After the last quote somebody comes over it.
        until(&mut game, "a fight", fights);
        win(&mut game, 0);
        press(&mut game, START[1]);
        assert!(matches!(screen(&game), Some(Screen::Quote(..))));
        until(&mut game, "a challenge", |game| matches!(screen(game), Some(Screen::Challenge(_))));
        until(&mut game, "a duel", fights);
        assert_eq!((computers(&game), game.ladder.unwrap().beaten()), ([false; 2], 1));
    }

    #[test]
    #[cfg_attr(
        not(all(has_rom, has_champion)),
        ignore = "needs both ROM sets of the user in roms/"
    )]
    fn the_last_round_decides_or_both_lose() {
        for (path, last) in
            [(env!("FIGHTNOW_ROM_PATH"), 9), (env!("FIGHTNOW_CHAMPION_ROM_PATH"), 3)]
        {
            let data = std::fs::read(path).unwrap();
            for outcome in [Outcome::Winner(0), Outcome::Draw] {
                let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
                let mut game = Game::with_luck(rom, Match::arcade(3), 0).unwrap();
                game.arcade.as_mut().unwrap().screen = None;
                game.enter(game.hud.record()).unwrap();
                let end = |game: &mut Game, outcome| {
                    while game.hud.is_waiting() {
                        game.step(0).unwrap();
                    }
                    if let Outcome::Winner(winner) = outcome {
                        game.fight.wins[usize::from(winner)] += 1;
                    }
                    game.fight.end_now(outcome);
                    let round = game.hud.record().round;
                    while game.is_fighting() && game.hud.record().round == round {
                        game.step(0).unwrap();
                    }
                };
                for round in 0..last {
                    assert_eq!((game.hud.record().round, game.fight.wins), (round, [0, 0]));
                    end(&mut game, Outcome::Draw);
                }
                assert_eq!((game.hud.record().round, game.fight.wins), (last, [1, 1]));
                let score = game.fight.fighters[0].score;
                end(&mut game, outcome);
                let is_champion = game.variant() != WW;
                match game.arcade.as_ref().unwrap().screen.as_ref().unwrap() {
                    Screen::Quote(..) => assert_eq!(outcome, Outcome::Winner(0)),
                    Screen::Continue(_) => assert_eq!(outcome, Outcome::Draw),
                    _ => panic!("another screen"),
                }
                // The points of the last round are only counted in *World Warrior*. Who loses has one point.
                let points = game.fight.fighters[0].score - score;
                assert_eq!(points > 1, outcome != Outcome::Draw && !is_champion);
            }
        }
    }

    #[test]
    #[cfg_attr(not(has_super), ignore = "needs the user's ROM set in roms/ssf2.zip")]
    fn the_wide_view_of_super_has_something_everywhere() {
        const LEFT: u32 = 0x2_0002;
        const RIGHT: u32 = 0x1_0001;
        let data = std::fs::read(env!("FIGHTNOW_SUPER_ROM_PATH")).unwrap();
        let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
        let variant = rom.program.variant();
        for number in variant.stages() {
            let playing = Match::choose(variant, [0, 4], number, None).unwrap();
            let mut game = Game::new(rom.clone(), playing).unwrap();
            for (pressed, steps) in [(0, 200), (LEFT, 400), (RIGHT, 350), (RIGHT, 450)] {
                (0..steps).for_each(|_| game.step(pressed).unwrap());
                let left = game.stage.wide_left();
                assert!((-128..=0).contains(&left), "{number}: {left}");
                let holes = |x| {
                    let pixel = |y| game.stage.pixel(&game.rom.graphics, x, y);
                    (0..SCREEN.1).filter(|y| pixel(*y).is_none()).count()
                };
                let seen = left..left + WIDE_SCREEN.0 as i32;
                let aside = seen.filter(|x| !(0..SCREEN.0 as i32).contains(x));
                let most = aside.map(holes).max().unwrap();
                // Some things of the stage, which are not in its layers, cover a few lines.
                assert!(most < 24, "{number} from {}: {most}", game.stage.camera_of(1).0);
            }
        }
    }
}

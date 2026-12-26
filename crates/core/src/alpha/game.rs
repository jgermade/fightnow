//! The game that can be played: two characters fight until one of them has won two rounds, and then again.

use super::{
    AlphaSet, Version,
    character::{Character, Style},
    fight::{Buttons, Computer, Controls, Fight, Phase, Random, Stick, Turn, Winner},
    ladder::Ladder,
    rank::{HARDEST, Rank},
    scene, sound,
    stage::{Mode, STAGES, Stage},
};
use crate::{
    DataError,
    checksum::crc32,
    fight::input,
    game,
    rom::Memory,
    smooth::{Canvas, Plain, Smoother, Smoothing},
    sound::{
        Format,
        qsound::Tables,
        second::{self, SecondBoard},
    },
    video::{SCREEN, WIDE_SCREEN},
};

use alloc::{vec, vec::Vec};

/// The characters that can be chosen, by their numbers in the original. Those that are left out are others with another
/// look, or only for the computer.
pub const CHARACTERS: [u8; 28] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 21, 22, 24, 25, 26, 27, 28, 29,
    30, 31,
];
/// Pictures from the end of a round to the start of the next one.
const PAUSE: u16 = 30;
/// Levels of the light of the screen, and pictures that each one lasts while it fades.
const FULL_LIGHT: u16 = 15;
const FADE_STEP: u16 = 2;
/// What the meter grows in each step before the first round (`0x9B96`).
const FILLS: u8 = 2;
const FULL_METER: u8 = 0x90;

/// Who fights, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    /// Two of the [`CHARACTERS`], and how they fight.
    pub players: [(u8, Style); 2],
    /// One of the [`STAGES`].
    pub stage: u8,
    /// Its level, up to the [`HARDEST`] one, if the computer moves the second player.
    pub computer: Option<u8>,
    /// The opponents are those of the [`Ladder`], each one in their stage. The second player and the stage that are here do
    /// not count, and the computer has to play.
    pub everyone: bool,
}

impl Default for Match {
    fn default() -> Self {
        Self { players: [(0, Style::A), (1, Style::A)], stage: 0, computer: None, everyone: false }
    }
}

impl Match {
    /// Whether the game has all of it.
    pub fn is_possible(&self) -> bool {
        self.players.iter().all(|(number, _)| CHARACTERS.contains(number))
            && self.stage < STAGES
            && self.computer.is_none_or(|level| level <= HARDEST)
            && (self.computer.is_some() || !self.everyone)
    }

    /// The fight with the current one of the opponents, if they are those of the list.
    fn against(self, ladder: Option<Ladder>) -> Self {
        let Some(ladder) = ladder else { return self };
        Self { players: [self.players[0], ladder.opponent()], stage: ladder.stage(), ..self }
    }

    fn ladder(self, program: &Memory, random: &mut Random) -> Result<Option<Ladder>, DataError> {
        self.everyone.then(|| Ladder::new(program, self.players[0].0, random)).transpose()
    }

    fn rank(self, program: &Memory) -> Result<Option<Rank>, DataError> {
        self.computer.map(|setting| Rank::new(program, setting)).transpose()
    }

    fn start(self, program: &Memory, random: Random, round: u8) -> Result<Fight, DataError> {
        let [first, second] =
            self.players.map(|(index, style)| Character { index, style, is_bare: false });
        let mut fight = Fight::new(program, [first, second])?;
        fight.random = random;
        fight.open(program, round)?;
        if self.computer.is_some() {
            // The level comes with the first step.
            fight.players[1].play_alone(Some(Computer::new(0)));
        }
        fight.players[1].has_kick_colors = first.index == second.index;
        Ok(fight)
    }
}

/// How fast the game goes. In some of the pictures there are two steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Pace {
    steps: u8,
    is_extra: bool,
}

impl Pace {
    /// The steps with another one in the same picture, as a bit for each one of 32 (`0x8BE2`), with the usual speed.
    const DOUBLE: u32 = 0x1084_1084;

    /// Starts a step, and says which one of its picture it is.
    fn step(&mut self, can_double: bool) -> Turn {
        self.steps = self.steps.wrapping_add(1);
        if core::mem::take(&mut self.is_extra) {
            return Turn::Extra;
        }
        self.is_extra = can_double && Self::DOUBLE >> (self.steps & 0x1F) & 1 != 0;
        if self.is_extra { Turn::Unseen } else { Turn::Only }
    }
}

/// A match that goes on for ever.
pub struct Game {
    set: AlphaSet,
    playing: Match,
    /// Who fights now.
    current: Match,
    /// Those that come, if they are chosen by the game, and the times that who plays alone has lost.
    ladder: Option<Ladder>,
    lost: u8,
    /// How well the computer plays.
    rank: Option<Rank>,
    fight: Fight,
    stage: Stage,
    pace: Pace,
    /// Rounds before this one.
    round: u8,
    /// Pictures since it started, and since it ended.
    pictures: u16,
    ended: u16,
    sound: SecondBoard,
}

impl Game {
    /// Starts with a match. The random numbers depend on the `luck`.
    pub fn new(set: AlphaSet, playing: Match, luck: u16) -> Result<Self, DataError> {
        let mut random = Random(luck);
        let ladder = playing.ladder(&set.program, &mut random)?;
        let mut rank = playing.rank(&set.program)?;
        if let Some(rank) = &mut rank {
            rank.meet(&set.program, 0)?;
        }
        let current = playing.against(ladder);
        let mut fight = current.start(&set.program, random, 0)?;
        fight.players.iter_mut().for_each(|one| one.meter = 0);
        let stage = new_stage(&set.program, current, &mut fight, 0)?;
        let mut sound = SecondBoard::new(&set.sound_program, &set.samples, Tables::new());
        sound.set_tracks(set.tracks.clone());
        sound.send(sound::orders::START);
        let pace = Pace::default();
        Ok(Self {
            set,
            playing,
            current,
            ladder,
            lost: 0,
            rank,
            fight,
            stage,
            pace,
            round: 0,
            pictures: 0,
            ended: 0,
            sound,
        })
    }

    /// Starts another match.
    pub fn set_match(&mut self, playing: Match) -> Result<(), DataError> {
        self.playing = playing;
        self.sound.send(sound::orders::START);
        self.start_game()?;
        self.start_match()
    }

    /// Nobody has been beaten yet.
    fn start_game(&mut self) -> Result<(), DataError> {
        self.ladder = self.playing.ladder(&self.set.program, &mut self.fight.random)?;
        self.rank = self.playing.rank(&self.set.program)?;
        self.lost = 0;
        (self.fight.players[0].score, self.fight.players[0].score_before) = (0, 0);
        self.fight.round.clean = 0;
        Ok(())
    }

    /// The opponents, while somebody plays against them.
    pub fn ladder(&self) -> Option<Ladder> {
        self.ladder
    }

    /// Who comes after a match that has ended.
    fn follow_match(&mut self) -> Result<(), DataError> {
        let program = &self.set.program;
        let has_won = self.fight.round.winner == Some(Winner::Player(0));
        let beaten = self.ladder.map_or(0, |ladder| ladder.beaten());
        if !has_won {
            if let Some(rank) = &mut self.rank {
                rank.go_on(program, beaten, self.lost, &mut self.fight.random)?;
            }
            self.lost = self.lost.saturating_add(1);
            // The last digits say how many times they have gone on (`0x8182`).
            const DIGITS: u32 = 100;
            let score = &mut self.fight.players[0].score;
            *score = (*score % DIGITS + 1).min(DIGITS - 1);
        } else if let Some(ladder) = self.ladder {
            self.ladder = ladder.next();
            if self.ladder.is_none() {
                self.start_game()?;
            }
        }
        Ok(())
    }

    /// What was chosen.
    pub fn playing(&self) -> Match {
        self.playing
    }

    /// The round that is going on.
    pub fn fight(&self) -> &Fight {
        &self.fight
    }

    fn start_match(&mut self) -> Result<(), DataError> {
        let program = &self.set.program;
        self.current = self.playing.against(self.ladder);
        if let Some(rank) = &mut self.rank {
            rank.meet(program, self.ladder.map_or(0, |ladder| ladder.beaten()))?;
        }
        let (streaks, clean) = (self.fight.round.streaks, self.fight.round.clean);
        let score = self.fight.players[0].score;
        self.fight = self.current.start(program, self.fight.random, 0)?;
        self.fight.round.streaks = streaks;
        self.fight.round.clean = clean;
        (self.fight.players[0].score, self.fight.players[0].score_before) = (score, score);
        self.fight.players.iter_mut().for_each(|one| one.meter = 0);
        self.stage = new_stage(program, self.current, &mut self.fight, 0)?;
        (self.round, self.pictures, self.ended) = (0, 0, 0);
        Ok(())
    }

    /// The next round of the same match (`0xA436`).
    fn start_round(&mut self) -> Result<(), DataError> {
        let program = &self.set.program;
        let round = self.round.saturating_add(1);
        let mut next = self.current.start(program, self.fight.random, round)?;
        for (player, before) in next.players.iter_mut().zip(&self.fight.players) {
            player.meter = before.meter;
            (player.score, player.score_before) = (before.score, before.score);
            player.longest_combo = before.longest_combo;
        }
        next.round.wins = self.fight.round.wins;
        next.round.marks = self.fight.round.marks;
        next.round.streaks = self.fight.round.streaks;
        next.round.clean = self.fight.round.clean;
        self.fight = next;
        self.round = round;
        self.stage = new_stage(program, self.current, &mut self.fight, self.round)?;
        (self.pictures, self.ended) = (0, 0);
        Ok(())
    }

    /// Goes on for a picture. The inputs are those of [`crate::fight::input`], with the second player over the first one.
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        if self.ended >= PAUSE {
            if self.fight.round.is_last() {
                self.follow_match()?;
                self.start_match()?;
            } else {
                self.start_round()?;
            }
        }
        self.pictures = self.pictures.saturating_add(1);
        if self.fight.round.phase == Phase::Over {
            if self.ended == 0 && self.fight.round.is_last() {
                self.sound.send(sound::orders::FADE_MUSIC);
            }
            self.ended += 1;
        }
        let controls =
            [inputs, inputs >> game::SECOND_PLAYER].map(|inputs| controls(inputs as u16));
        let view = &mut self.fight.view;
        view.pictures = view.pictures.wrapping_add(1);
        view.all_pictures = view.all_pictures.wrapping_add(1);
        loop {
            let was_opening = self.fight.round.phase == Phase::Opening;
            let was_fight = self.fight.round.phase == Phase::Fight;
            let turn = self.pace.step(self.fight.round.phase == Phase::Fight);
            if self.fight.round.phase == Phase::Opening
                && self.round == 0
                && !self.fight.is_coming_in()
            {
                for player in &mut self.fight.players {
                    player.meter = (player.meter + FILLS).min(FULL_METER);
                }
            }
            if let Some(rank) = self.rank {
                self.fight.players[1].set_level(rank.level());
            }
            self.fight.step_in(&self.set.program, controls, &mut self.stage, turn)?;
            let [credit, _] =
                self.fight.players.each_mut().map(|one| core::mem::take(&mut one.credit));
            if let Some(rank) = &mut self.rank {
                let Fight { round, random, players, .. } = &mut self.fight;
                if was_fight && round.phase != Phase::Fight {
                    let health = players.each_ref().map(|one| one.health);
                    rank.end_round(&self.set.program, round, health, random)?;
                }
                rank.step(credit);
            }
            if was_opening && self.fight.round.phase == Phase::Fight && self.round == 0 {
                self.sound.send(sound::orders::STOP_MUSIC);
                let owner = self.fight.players[0].character;
                self.sound.send(sound::orders::music(&self.set.program, owner)?);
            }
            self.fight.sounds.drain(..).for_each(|order| self.sound.send(order));
            if turn != Turn::Unseen {
                self.sound.frame();
                return Ok(());
            }
        }
    }

    /// How the samples of [`take_samples`](Self::take_samples) are.
    pub fn sound_format(&self) -> Format {
        Format { rate: second::SAMPLE_RATE, channels: 2 }
    }

    /// The sound since the last call.
    pub fn take_samples(&mut self) -> Vec<i16> {
        self.sound.take_samples()
    }

    /// Which set it has.
    pub fn version(&self) -> Version {
        self.set.version
    }

    /// Checksum of the pictures and the sound of a fixed sequence of inputs, to compare the web build with the native one.
    pub fn self_check(&mut self) -> Result<u32, DataError> {
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        let mut checksums = Vec::new();
        let none = &mut Smoother::default();
        for (pictures, [one, two]) in game::CHECKED {
            let inputs = u32::from(one) | u32::from(two) << game::SECOND_PLAYER;
            for _ in 0..pictures {
                self.step(inputs)?;
                self.draw_smooth(game::View::Original, Smoothing::Off, none, &mut picture)?;
                checksums.extend(crc32(&picture).to_le_bytes());
                let sound: Vec<_> =
                    self.take_samples().iter().flat_map(|one| one.to_le_bytes()).collect();
                checksums.extend(crc32(&sound).to_le_bytes());
            }
        }
        Ok(crc32(&checksums))
    }

    fn light(&self) -> u16 {
        let left = (PAUSE - self.ended.min(PAUSE)) / FADE_STEP;
        (self.pictures / FADE_STEP).min(left).min(FULL_LIGHT)
    }

    /// Draws the picture as RGBA. It has to have the [size](crate::game::View::size) of the view.
    pub fn draw_smooth(
        &self,
        view: game::View,
        smoothing: Smoothing,
        smoother: &mut Smoother,
        picture: &mut [u8],
    ) -> Result<(), DataError> {
        if smoothing == Smoothing::Off {
            return self.paint(view, &mut Plain(picture));
        }
        smoother.clear(view.size());
        self.paint(view, smoother)?;
        smoother.finish(smoothing, picture);
        Ok(())
    }

    fn paint(&self, view: game::View, canvas: &mut impl Canvas) -> Result<(), DataError> {
        let AlphaSet { program, graphics, .. } = &self.set;
        let colors = scene::draw(program, graphics, &self.fight, &self.stage)?;
        let light = self.light();
        let faded = |channel: u8| (u16::from(channel) * light / FULL_LIGHT) as u8;
        let width = view.size().0;
        let margin = (width.min(WIDE_SCREEN.0) - SCREEN.0) / 2;
        for (y, line) in colors.chunks_exact(SCREEN.0).enumerate() {
            for x in 0..width {
                let color = x.checked_sub(margin).and_then(|x| line.get(x));
                canvas.put(y * width + x, color.copied().unwrap_or_default().map(faded));
            }
        }
        Ok(())
    }
}

fn new_stage(
    program: &Memory,
    playing: Match,
    fight: &mut Fight,
    round: u8,
) -> Result<Stage, DataError> {
    let view = fight.view;
    let mode = if playing.computer.is_some() { Mode::Alone } else { Mode::Versus };
    Stage::new(program, playing.stage, mode, round == 0, &view, &mut fight.random)
}

/// What the inputs of a player are here.
fn controls(inputs: u16) -> Controls {
    let is_held = |bit| inputs & bit != 0;
    Controls {
        stick: Stick {
            right: is_held(input::RIGHT),
            left: is_held(input::LEFT),
            down: is_held(input::DOWN),
            up: is_held(input::UP),
        },
        buttons: Buttons((inputs >> 4) as u8 & 0x77),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_pictures_have_two_steps() {
        let mut pace = Pace::default();
        let turns: Vec<_> = (0..38).map(|_| pace.step(true)).collect();
        let count = |turn| turns.iter().filter(|one| **one == turn).count();
        // Six for each 32 steps, and each one with the next one.
        assert_eq!((count(Turn::Unseen), count(Turn::Extra)), (7, 7));
        assert!(turns.windows(2).all(|two| (two[0] == Turn::Unseen) == (two[1] == Turn::Extra)));
        let mut slow = Pace::default();
        assert!((0..64).all(|_| slow.step(false) == Turn::Only));
    }

    #[test]
    fn the_inputs_are_those_of_the_other_game() {
        let asked = controls(input::DOWN | input::RIGHT | input::LOW_PUNCH | input::HIGH_KICK);
        assert_eq!(asked.stick, Stick { down: true, right: true, ..Stick::default() });
        assert_eq!(asked.buttons, Buttons(0x41));
    }

    #[test]
    fn only_some_of_the_numbers_are_characters() {
        let playing =
            |one, stage| Match { players: [(one, Style::A); 2], stage, ..Match::default() };
        assert!(Match::default().is_possible() && playing(31, 31).is_possible());
        assert!(!playing(18, 0).is_possible() && !playing(0, 32).is_possible());
        let everyone = |computer| Match { computer, everyone: true, ..Match::default() };
        assert!(everyone(Some(7)).is_possible());
        assert!(!everyone(Some(8)).is_possible() && !everyone(None).is_possible());
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn everyone_comes_in_and_fights() {
        extern crate std;
        /// The longest one takes less than ten seconds.
        const LONGEST: u32 = 600;
        let read = |path| std::fs::read(path).unwrap();
        let data = read(env!("FIGHTNOW_ALPHA_ROM_PATH"));
        let keys = [read(env!("FIGHTNOW_ALPHA_KEY_PATH"))];
        let set = AlphaSet::from_zip_with(&data, &keys).unwrap_or_else(|e| panic!("{e}"));
        let next = CHARACTERS.iter().cycle().skip(1);
        for (computer, (one, other)) in [None, Some(3)]
            .into_iter()
            .flat_map(|one| CHARACTERS.iter().zip(next.clone()).map(move |two| (one, two)))
        {
            let players = [(*one, Style::V), (*other, Style::A)];
            let playing = Match { players, computer, ..Match::default() };
            let mut random = Random(u16::from(*one));
            let mut fight = playing.start(&set.program, random, 0).unwrap();
            let mut stage = new_stage(&set.program, playing, &mut fight, 0).unwrap();
            assert!(fight.is_coming_in());
            let pictures = (0..LONGEST).take_while(|_| {
                let controls = [0; 2].map(|_| controls(random.roll().into()));
                fight.step_in(&set.program, controls, &mut stage, Turn::default()).unwrap();
                fight.round.phase == Phase::Opening
            });
            assert!(pictures.count() < LONGEST as usize - 1, "{one} and {other}");
            assert!(!fight.is_coming_in());
        }
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn a_mod_of_colors_and_music_does_not_change_the_fight() {
        use crate::{any::AnySet, mods::Mod, sound::track::tests::wav, zip::tests::stored_zip};
        extern crate std;
        let read = |path| std::fs::read(path).unwrap();
        let data = read(env!("FIGHTNOW_ALPHA_ROM_PATH"));
        let keys = [read(env!("FIGHTNOW_ALPHA_KEY_PATH"))];
        let set = AlphaSet::from_zip_with(&data, &keys).unwrap_or_else(|e| panic!("{e}"));
        let list = "fightnow-mod 1\ngame sfa3\nname One\ncolors ryu - - - - - - - - 0f0\n\
                    music ryu a.wav";
        let files = [("mod.txt", list.as_bytes()), ("a.wav", &wav(1, 16, 8000, &[0; 8000]))];
        let mut changed = AnySet::Alpha(set.clone().into());
        Mod::from_zip(&stored_zip(&files)).unwrap().apply(&mut changed);
        let AnySet::Alpha(changed) = changed else { panic!("it is still the same game") };
        let playing = Match::default();
        let mut games = [set, *changed].map(|set| Game::new(set, playing, 1).unwrap());
        let (mut loud, mut green) = ([0; 2], [0; 2]);
        for frame in 0..500 {
            for (i, game) in games.iter_mut().enumerate() {
                game.step(if frame % 50 < 25 { input::RIGHT } else { 0 }.into()).unwrap();
                loud[i] += game.take_samples().iter().map(|one| i64::from(one.abs())).sum::<i64>();
            }
            let states = games
                .each_ref()
                .map(|game| game.fight.players.each_ref().map(|player| (player.x, player.health)));
            assert_eq!(states[0], states[1], "{frame}");
        }
        for (green, game) in green.iter_mut().zip(&games) {
            let AlphaSet { program, graphics, .. } = &game.set;
            let picture = scene::draw(program, graphics, &game.fight, &game.stage).unwrap();
            *green = picture.iter().filter(|one| **one == [0, 255, 0]).count();
        }
        // Its music is silence, so only what they do is heard.
        assert!(loud[1] < loud[0] / 4 * 3, "{loud:?}");
        // There was already some of it.
        assert!(green[1] > green[0] + 100, "{green:?}");
    }
}

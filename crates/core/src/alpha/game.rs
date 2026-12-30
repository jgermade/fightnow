//! The game that can be played: that of the arcade, or two characters who fight until one of them has won two rounds, and then
//! again.

mod arcade;
mod attract;
mod chat;
mod training;

use super::{
    AlphaSet, Version,
    character::{Character, Style},
    fight::{Buttons, Computer, Controls, Fight, Phase, Random, Stick, Turn, Winner},
    ladder::Ladder,
    picture::Frame,
    rank::{HARDEST, HARDEST_ROW, Rank},
    scene,
    secret::Secret,
    sound,
    stage::{STAGES, Stage},
};
use crate::{
    DataError,
    checksum::crc32,
    fight::input,
    game,
    rom::Memory,
    smooth::{Canvas, Look, Plain, Smoother, Smoothing},
    sound::{
        Format,
        qsound::Tables,
        second::{self, SecondBoard},
    },
    video::SCREEN,
};

use alloc::{boxed::Box, vec, vec::Vec};
use arcade::Arcade;
use training::Training;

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
/// The level of the computer when there are two friends (`0x20538`).
const HIGHEST: u8 = 0x1F;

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
    /// All of the game, from its title. The characters are chosen there, and only the level counts of what is here.
    pub arcade: bool,
}

impl Default for Match {
    fn default() -> Self {
        Self {
            players: [(0, Style::A), (1, Style::A)],
            stage: 0,
            computer: None,
            everyone: false,
            arcade: false,
        }
    }
}

impl Match {
    /// The game of the arcade, with a level up to the [`HARDEST`] one.
    pub fn arcade(level: u8) -> Self {
        Self { computer: Some(level), arcade: true, ..Self::default() }
    }

    /// Whether the game has all of it.
    pub fn is_possible(&self) -> bool {
        self.players.iter().all(|(number, _)| CHARACTERS.contains(number))
            && self.stage < STAGES
            && self.computer.is_none_or(|level| level <= HARDEST)
            && (self.computer.is_some() || !(self.everyone || self.arcade))
    }

    /// The fight with the current one of the opponents, if they are those of the list.
    fn against(self, ladder: Option<Ladder>) -> Bout {
        let mut players = self.players;
        let mut stage = self.stage;
        if let Some(ladder) = ladder {
            (players[1], stage) = (ladder.opponent(), ladder.stage());
        }
        let players = players.map(|(index, style)| Character { index, style, is_bare: false });
        Bout {
            players,
            partner: ladder.and_then(|one| partner(&one)),
            friend: None,
            kicks: [false, players[0].index == players[1].index],
            secrets: [None; 2],
            stage,
            computer: self.computer.map(|_| 1),
            is_special: ladder.is_some_and(|one| one.is_against_other()),
            survived: None,
        }
    }

    fn ladder(self, program: &Memory, random: &mut Random) -> Result<Option<Ladder>, DataError> {
        let has_ladder = self.everyone && !self.arcade;
        has_ladder.then(|| Ladder::new(program, self.players[0].0, random)).transpose()
    }

    fn rank(self, program: &Memory) -> Result<Option<Rank>, DataError> {
        self.computer.map(|setting| Rank::new(program, setting)).transpose()
    }
}

/// Who comes with the current opponent.
fn partner(ladder: &Ladder) -> Option<Character> {
    ladder.partner().map(|(index, style)| Character { index, style, is_bare: false })
}

/// Who goes with the player against each opponent (`$168`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Friend {
    character: Character,
    has_kick_colors: bool,
    /// Somebody else plays with them, and not the computer.
    is_person: bool,
}

/// Who fights now.
#[derive(Debug, Clone, Copy)]
struct Bout {
    players: [Character; 2],
    /// Who fights with the one that the computer moves.
    partner: Option<Character>,
    /// Who fights with the one that the computer does not move.
    friend: Option<Friend>,
    /// They have the colors of the kicks.
    kicks: [bool; 2],
    /// How they play.
    secrets: [Option<Secret>; 2],
    stage: u8,
    /// Which one of them the computer moves.
    computer: Option<usize>,
    /// One of the fights of a story that are not like the others.
    is_special: bool,
    /// How many have been beaten if they come one after another with a round for each one, and the health that is left.
    survived: Option<(u8, i16)>,
}

impl Bout {
    fn start(
        self,
        program: &Memory,
        random: Random,
        round: u8,
        rank: Option<(Rank, usize)>,
    ) -> Result<Fight, DataError> {
        let mut fight = Fight::new(program, self.players)?;
        if let Some((side, partner)) = self.computer.zip(self.partner) {
            fight.join(program, 1 - side, partner)?;
        }
        if let Some((side, friend)) = self.computer.zip(self.friend) {
            fight.join_friend(program, side, friend.character)?;
            if let Some(third) = &mut fight.players.third {
                third.has_kick_colors = friend.has_kick_colors;
            }
        }
        if let Some(((beaten, health), side)) = self.survived.zip(self.computer) {
            fight.survive(beaten, 1 - side, health);
        }
        fight.come_to(self.stage, self.is_special);
        fight.random = random;
        fight.open(program, round)?;
        if let Some(side) = self.computer {
            // The level comes with the first step.
            let mut computer = Computer::new(0);
            let is_usual = self.partner.is_none() && self.friend.is_none();
            if let Some((rank, beaten)) = rank.filter(|_| is_usual) {
                computer.row = rank.row(program, beaten, round, &mut fight.random)?;
            }
            if let Some(third) = &mut fight.players.third {
                computer.row = HARDEST_ROW;
                if self.friend.is_none_or(|friend| !friend.is_person) {
                    third.play_alone(Some(computer.clone()));
                }
            }
            if self.secrets[1 - side] == Some(Secret::Hardest) {
                computer.row = HARDEST_ROW;
            }
            fight.players[side].play_alone(Some(computer));
        }
        for (side, secret) in self.secrets.into_iter().enumerate() {
            if let Some(secret) = secret {
                fight.play_in(side, secret);
            }
        }
        for (player, has_kick_colors) in fight.players.iter_mut().zip(self.kicks) {
            player.has_kick_colors = has_kick_colors;
        }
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
    /// The steps with another one in the same picture, as a bit for each one of 32 (`0x8BE2`), with the usual speed and with
    /// the other one.
    const DOUBLE: [u32; 2] = [0x1084_1084, 0x2222_2222];

    /// Starts a step, and says which one of its picture it is.
    fn step(&mut self, can_double: bool, is_fast: bool) -> Turn {
        self.steps = self.steps.wrapping_add(1);
        if core::mem::take(&mut self.is_extra) {
            return Turn::Extra;
        }
        let double = Self::DOUBLE[usize::from(is_fast)];
        self.is_extra = can_double && double >> (self.steps & 0x1F) & 1 != 0;
        if self.is_extra { Turn::Unseen } else { Turn::Only }
    }
}

/// A match that goes on for ever.
pub struct Game {
    set: AlphaSet,
    playing: Match,
    /// Who fights now.
    current: Bout,
    /// Those that come, if they are chosen by the game, and the times that who plays alone has lost.
    ladder: Option<Ladder>,
    lost: u8,
    /// What there is around the fights, if it is the game of the arcade.
    arcade: Option<Box<Arcade>>,
    training: Option<Training>,
    /// How well the computer plays.
    rank: Option<Rank>,
    fight: Fight,
    stage: Stage,
    /// See [`AnyGame::widen_walls`](crate::any::AnyGame::widen_walls).
    has_wide_walls: bool,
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
        let mut random = Random::after(luck);
        let ladder = playing.ladder(&set.program, &mut random)?;
        let mut rank = playing.rank(&set.program)?;
        if let Some(rank) = &mut rank {
            rank.meet(&set.program, 0)?;
        }
        let current = playing.against(ladder);
        let mut fight = current.start(&set.program, random, 0, rank.map(|rank| (rank, 0)))?;
        fight.players.all_mut().for_each(|one| one.meter = 0);
        let stage = new_stage(&set.program, current, &mut fight, 0)?;
        let mut sound = SecondBoard::new(&set.sound_program, &set.samples, Tables::new());
        sound.set_tracks(set.tracks.clone());
        sound.send(sound::orders::START);
        let pace = Pace::default();
        let arcade = new_arcade(&set.program, playing)?;
        Ok(Self {
            set,
            playing,
            current,
            ladder,
            lost: 0,
            arcade,
            training: None,
            rank,
            fight,
            stage,
            has_wide_walls: false,
            pace,
            round: 0,
            pictures: 0,
            ended: 0,
            sound,
        })
    }

    /// See [`AnyGame::widen_walls`](crate::any::AnyGame::widen_walls).
    pub fn widen_walls(&mut self, are_wide: bool) {
        self.has_wide_walls = are_wide;
    }

    /// Starts another match.
    pub fn set_match(&mut self, playing: Match) -> Result<(), DataError> {
        self.playing = playing;
        self.forget_start();
        self.sound.send(sound::orders::START);
        self.arcade = new_arcade(&self.set.program, playing)?;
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
        self.arcade.as_ref().map_or(self.ladder, |arcade| arcade.ladder())
    }

    /// In the arcade, the story of a character ends now, as if they had just beaten the last one. Returns false if it is not
    /// the arcade.
    pub fn see_ending(&mut self, who: u8) -> Result<bool, DataError> {
        self.show_ending(who, 0)?;
        Ok(self.arcade.is_some())
    }

    /// In the arcade, the first player has beaten everybody in a secret mode, alone or with the second one.
    pub fn see_congratulations(&mut self, are_two: bool) -> Result<bool, DataError> {
        self.show_crowned(if are_two { &[0, 1] } else { &[0] })?;
        Ok(self.arcade.is_some())
    }

    /// In the arcade, the first player is with a character, in style A, in front of the opponent who comes after having beaten
    /// so many. Returns false if there is none.
    pub fn see_opponent(&mut self, who: u8, beaten: usize) -> Result<bool, DataError> {
        self.meet_opponent(who, beaten)
    }

    /// It waits for somebody to press [`input::START`].
    pub fn waits_for_start(&self) -> bool {
        self.arcade.as_ref().is_some_and(|arcade| arcade.waits_for_start())
    }

    /// This player does not play, and can come to fight with [`input::START`].
    pub fn is_invited(&self, player: usize) -> bool {
        self.arcade.as_ref().is_some_and(|arcade| arcade.is_invited(player))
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
            count_lost(&mut self.fight.players[0].score);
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
        self.current = self.playing.against(self.ladder);
        self.start_bout()
    }

    fn start_bout(&mut self) -> Result<(), DataError> {
        let program = &self.set.program;
        let beaten = match self.current.survived {
            Some((beaten, _)) => Rank::of_survival(program, beaten.into())?,
            None => self.ladder().map_or(0, |ladder| ladder.beaten()),
        };
        if let Some(rank) = self.rank.as_mut().filter(|_| self.current.friend.is_none()) {
            rank.meet(program, beaten)?;
        }
        let (streaks, clean) = (self.fight.round.streaks, self.fight.round.clean);
        let scores = self.fight.players.each_ref().map(|one| one.score);
        let rank = self.rank.map(|rank| (rank, beaten));
        self.fight = self.current.start(program, self.fight.random, 0, rank)?;
        self.fight.round.streaks = streaks;
        self.fight.round.clean = clean;
        for (player, score) in self.fight.players.iter_mut().zip(scores) {
            (player.score, player.score_before) = (score, score);
        }
        self.fight.players.all_mut().for_each(|one| one.meter = 0);
        if self.current.computer.is_none() {
            self.fight.help_loser(program)?;
        }
        self.stage = new_stage(program, self.current, &mut self.fight, 0)?;
        (self.round, self.pictures, self.ended) = (0, 0, 0);
        Ok(())
    }

    /// The next round of the same match (`0xA436`).
    fn start_round(&mut self) -> Result<(), DataError> {
        let program = &self.set.program;
        let round = self.round.saturating_add(1);
        let beaten = self.ladder().map_or(0, |ladder| ladder.beaten());
        let rank = self.rank.map(|rank| (rank, beaten));
        let mut next = self.current.start(program, self.fight.random, round, rank)?;
        for (player, before) in next.players.all_mut().zip(self.fight.players.all()) {
            player.meter = before.meter;
            (player.score, player.score_before) = (before.score, before.score);
            player.longest_combo = before.longest_combo;
        }
        next.round.wins = self.fight.round.wins;
        next.round.marks = self.fight.round.marks;
        next.round.streaks = self.fight.round.streaks;
        next.round.clean = self.fight.round.clean;
        if next.round.is_final() {
            next.round.take_as_final();
            self.sound.send(sound::orders::STOP_MUSIC);
            self.sound.send(sound::orders::FINAL_MUSIC);
        }
        if self.current.computer.is_none() {
            next.help_loser(program)?;
        }
        self.fight = next;
        self.round = round;
        self.stage = new_stage(program, self.current, &mut self.fight, self.round)?;
        (self.pictures, self.ended) = (0, 0);
        Ok(())
    }

    /// Goes on for a picture. The inputs are those of [`crate::fight::input`], with the second player over the first one.
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        let inputs = [inputs, inputs >> game::SECOND_PLAYER].map(|inputs| inputs as u16);
        self.fight.view.is_wide = self.has_wide_walls;
        if self.step_screen(inputs)? {
            self.sound.frame();
            return Ok(());
        }
        self.show_room();
        let inputs = self.ask_partner(inputs);
        // Nobody plays then.
        let inputs = if self.is_demo() { [0; 2] } else { inputs };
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
            let is_last = self.ended == 0 && self.fight.round.is_last();
            let is_talking = self.is_chatting() || is_last && self.chat_after()?;
            if is_last && !is_talking {
                self.sound.send(sound::orders::FADE_MUSIC);
                if self.arcade.is_some() {
                    self.sound.frame();
                    return self.end_bout();
                }
            }
            self.ended += u16::from(!is_talking);
        }
        // The one who has not started does nothing.
        let controls = [0, 1].map(|side| {
            let is_idle = self.arcade.is_some() && self.current.computer == Some(side);
            controls(if is_idle { 0 } else { inputs[side] })
        });
        // The second person has the stick of the side where the opponent is.
        let friend = self.current.friend.filter(|friend| friend.is_person);
        if let Some(side) = self.current.computer.filter(|_| friend.is_some()) {
            self.fight.friend = self::controls(inputs[side]);
        }
        let view = &mut self.fight.view;
        view.pictures = view.pictures.wrapping_add(1);
        view.all_pictures = view.all_pictures.wrapping_add(1);
        let is_fast = self.arcade.as_ref().is_some_and(|arcade| arcade.speed() > 1);
        loop {
            let was_opening = self.fight.round.phase == Phase::Opening;
            let was_fight = self.fight.round.phase == Phase::Fight;
            let turn = self.pace.step(self.fight.round.phase == Phase::Fight, is_fast);
            if self.fight.round.phase == Phase::Opening
                && self.round == 0
                && !self.fight.is_coming_in()
            {
                for player in self.fight.players.all_mut() {
                    player.meter = (player.meter + FILLS).min(FULL_METER);
                }
            }
            if let Some(rank) = self.rank {
                // Two at once know half as much each (`0x20522`).
                let half = u8::from(self.fight.players.third.is_some());
                let level =
                    if self.current.friend.is_some() { HIGHEST } else { rank.level() >> half };
                let foes = self.fight.players.all_mut().filter(|one| one.is_alone());
                foes.for_each(|one| one.set_level(level));
            }
            self.step_chat()?;
            self.fight.step_in(&self.set.program, controls, &mut self.stage, turn)?;
            let credits = self.fight.players.each_mut().map(|one| core::mem::take(&mut one.credit));
            if let (Some(rank), Some(side)) = (&mut self.rank, self.current.computer) {
                let person = 1 - side;
                let Fight { round, random, players, .. } = &mut self.fight;
                if was_fight && round.phase != Phase::Fight && friend.is_none() {
                    let health = players[person].health;
                    rank.end_round(&self.set.program, round, person, health, random)?;
                }
                rank.step(credits[person]);
            }
            if was_opening && self.fight.round.phase == Phase::Fight && self.round == 0 {
                self.sound.send(sound::orders::STOP_MUSIC);
                let owner = self.fight.players[0].character;
                let music = match self.arcade_music()? {
                    Some(music) => music,
                    None => sound::orders::music(&self.set.program, owner)?,
                };
                self.sound.send(music);
            }
            self.follow_training()?;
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
        // In the arcade another screen gives way to the first one.
        let is_open = self.arcade.is_some() && self.round == 0;
        let pictures = if is_open { u16::MAX } else { self.pictures };
        (pictures / FADE_STEP).min(left).min(FULL_LIGHT)
    }

    /// Draws the picture as RGBA. It has to have the [size](crate::game::View::size) of the view.
    pub fn draw_smooth(
        &self,
        view: game::View,
        look: impl Into<Look>,
        smoother: &mut Smoother,
        picture: &mut [u8],
    ) -> Result<(), DataError> {
        let Look { smoothing, blends } = look.into();
        if smoothing == Smoothing::Off {
            self.paint(view, &mut Plain::new(picture, blends))?;
        } else {
            smoother.clear(view.size(), blends);
            self.paint(view, smoother)?;
            smoother.finish(smoothing, picture);
        }
        self.draw_training(view, smoothing.scale(), picture)
    }

    fn paint(&self, view: game::View, canvas: &mut impl Canvas) -> Result<(), DataError> {
        let width = view.size().0;
        let left = if width > SCREEN.0 { scene::wide_left(&self.fight) } else { 0 };
        let mut frame = Frame { width, left, ..Frame::ORIGINAL };
        if self.paint_screen(frame, canvas)? {
            return Ok(());
        }
        if self.fight.white.is_seen() {
            paint_white(frame, canvas);
            return Ok(());
        }
        frame.light = [self.light(), FULL_LIGHT];
        let Self { set, fight, stage, .. } = self;
        let objects = scene::list(&set.program, fight, stage, frame.columns())?;
        let colors = scene::colors(&set.program, fight, stage)?;
        // What hides the stage also hides the room.
        let room = self.art().filter(|_| fight.cover().is_none()).map(|art| {
            let (x, y) = (i32::from(fight.view.x), i32::from(fight.view.y - stage.shaken));
            art.scene(x + left, width, y, self.room_time())
        });
        scene::paint(set, (stage, fight.cover(), room), [&objects, &[]], colors, frame, canvas)
    }
}

/// All of the colors are white.
fn paint_white(frame: Frame, canvas: &mut impl Canvas) {
    for place in 0..frame.width * SCREEN.1 {
        canvas.put(place, [0xFF; 3]);
    }
}

fn new_arcade(program: &Memory, playing: Match) -> Result<Option<Box<Arcade>>, DataError> {
    playing.arcade.then(|| Arcade::new(program).map(Box::new)).transpose()
}

/// The last digits of the score say how many times they have gone on (`0x8182`).
fn count_lost(score: &mut u32) {
    const DIGITS: u32 = 100;
    *score = (*score % DIGITS + 1).min(DIGITS - 1);
}

fn new_stage(
    program: &Memory,
    playing: Bout,
    fight: &mut Fight,
    round: u8,
) -> Result<Stage, DataError> {
    let view = fight.view;
    Stage::new(program, playing.stage, playing.stage_mode(), round == 0, &view, &mut fight.random)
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
        let turns: Vec<_> = (0..38).map(|_| pace.step(true, false)).collect();
        let count = |turn| turns.iter().filter(|one| **one == turn).count();
        // Six for each 32 steps, and each one with the next one.
        assert_eq!((count(Turn::Unseen), count(Turn::Extra)), (7, 7));
        assert!(turns.windows(2).all(|two| (two[0] == Turn::Unseen) == (two[1] == Turn::Extra)));
        let mut slow = Pace::default();
        assert!((0..64).all(|_| slow.step(false, false) == Turn::Only));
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
        assert!(Match::arcade(7).is_possible() && !Match::arcade(8).is_possible());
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
            let playing = Match { players, computer, ..Match::default() }.against(None);
            let mut random = Random(u16::from(*one));
            let mut fight = playing.start(&set.program, random, 0, None).unwrap();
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
            let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
            let none = &mut Smoother::default();
            game.draw_smooth(game::View::Original, Smoothing::Off, none, &mut picture).unwrap();
            *green = picture.chunks_exact(4).filter(|one| one[..3] == [0, 255, 0]).count();
        }
        // Its music is silence, so only what they do is heard.
        assert!(loud[1] < loud[0] / 4 * 3, "{loud:?}");
        // There was already some of it.
        assert!(green[1] > green[0] + 100, "{green:?}");
    }

    /// Everybody plays against the computer, as far as the wide view shows.
    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn the_walls_can_be_where_the_wide_view_ends() {
        use crate::rng::Rng;
        extern crate std;
        let read = |path| std::fs::read(path).unwrap();
        let keys = [read(env!("FIGHTNOW_ALPHA_KEY_PATH"))];
        let set = AlphaSet::from_zip_with(&read(env!("FIGHTNOW_ALPHA_ROM_PATH")), &keys)
            .unwrap_or_else(|e| panic!("{e}"));
        let mut game = Game::new(set, Match::default(), 1).unwrap();
        game.widen_walls(true);
        let mut farthest = 0;
        let who = (0..32).filter(|one| ![18, 19, 20, 23].contains(one));
        for (number, one) in who.enumerate() {
            let styles = [Style::ALL[number % 3], Style::ALL[(number + 1) % 3]];
            let other = if one == 28 { 10 } else { 28 };
            let players = [(other, styles[0]), (one, styles[1])];
            game.set_match(Match { players, computer: Some(7), ..Match::default() }).unwrap();
            let mut rng = Rng::POWER_ON;
            let mut pressed = 0;
            for frame in 0..2000 {
                if frame % 6 == 0 {
                    pressed = u32::from(u16::from_be_bytes([rng.next(), rng.next()])) & 0x077F;
                }
                game.step(pressed).unwrap_or_else(|e| panic!("{players:?} {frame}: {e}"));
                let [first, second] = game.fight.players.each_ref().map(|one| one.column());
                farthest = farthest.max((first - second).abs());
            }
        }
        assert!(farthest > SCREEN.0 as i16, "{farthest}");
    }

    /// *Cammy*, *Blanka* and others do things all the time, with the mistakes of the original corrected.
    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn the_game_goes_on_with_its_bugs_fixed() {
        use crate::{any::AnySet, rng::Rng};
        extern crate std;
        let read = |path| std::fs::read(path).unwrap();
        let keys = [read(env!("FIGHTNOW_ALPHA_KEY_PATH"))];
        let mut set = AnySet::from_zip(&read(env!("FIGHTNOW_ALPHA_ROM_PATH")), &keys)
            .unwrap_or_else(|e| panic!("{e}"));
        set.fix_bugs();
        let AnySet::Alpha(set) = set else { panic!("it is another game") };
        assert!(set.program.fixes());
        let mut game = Game::new(*set, Match::default(), 1).unwrap();
        for players in [
            [(22, Style::A), (25, Style::X)],
            [(25, Style::V), (22, Style::A)],
            [(17, Style::V), (28, Style::X)],
        ] {
            let one = Match { players, ..Match::default() };
            game.set_match(one).unwrap();
            let mut rng = Rng::POWER_ON;
            let mut pressed = 0;
            for frame in 0..3000 {
                if frame % 6 == 0 {
                    let mut number = || u32::from(u16::from_be_bytes([rng.next(), rng.next()]));
                    pressed = (number() | number() << 16) & 0x077F_077F;
                }
                game.step(pressed).unwrap_or_else(|e| panic!("{players:?} {frame}: {e}"));
            }
        }
    }
}

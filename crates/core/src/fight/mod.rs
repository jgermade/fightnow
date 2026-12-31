//! The simulation of a fight, one step at a time.
//!
//! It follows the order of the original routine (`0x283F2`), because the order changes the
//! results. A [`Fight`] is one round, with the scene that follows it.

mod attack;
mod barrel;
mod bath;
mod bats;
mod blanka;
mod bonus;
mod bosses;
mod car;
mod casino;
mod cast;
mod chosen;
mod chun_li;
mod colors;
mod cpu;
mod crates;
mod dhalsim;
mod drums;
pub(crate) mod effects;
mod elephants;
pub(crate) mod feats;
mod fighter;
mod guile;
mod hit;
mod honda;
mod hurt;
mod motion;
mod numbered;
mod projectile;
mod push;
mod rank;
mod revised;
mod reworked;
mod scenery;
pub(crate) mod scenes;
pub(crate) mod score;
mod ship;
mod special;
mod street;
mod training;
mod verdict;
mod victory;
mod zangief;

pub use bath::{Droplet, Water};
use bonus::Bonus;
pub use bonus::is_bonus;
pub use car::Car;
pub use casino::Walker;
pub(crate) use cast::{Act, TARGET_PALETTE};
pub(crate) use colors::super_colors_at;
pub use cpu::Skill;
pub use crates::Crate;
pub(crate) use effects::Seen;
pub use effects::{Effect, Layer};
pub use fighter::{
    AirThrowPhase, Attack, BALROG, BISON, BLANKA, CAMMY, CHUN_LI, Character, DEE_JAY, DHALSIM,
    DefeatPhase, FEI_LONG, Fighter, GUILE, HAWK, HONDA, HurtPhase, JumpPhase, KEN, RYU, SAGAT,
    State, ThrowPhase, VEGA, VictoryPhase, Wall, ZANGIEF,
};
pub use motion::Motion;
pub use projectile::Projectile;
use scenery::Scenery;
pub use scenery::{BrokenBarrels, DrumPose, Performer, Shown};
pub use scenes::Actor;
pub use special::{Special, SpecialPhase};

use effects::{Effects, Kind, Surroundings};
use feats::Feat;
use fighter::Grip;
use motion::Buttons;
use projectile::Projectiles;
use push::Contact;
pub use rank::Rank;

use crate::{
    DataError,
    edges::Edges,
    palette::{self, Rgb, SPRITE_PALETTES},
    rng::Rng,
    rom::Program,
    sound::orders::{self, Asked, Asking, Speaker},
    stage,
};
use alloc::vec::Vec;

/// Input words of a player, as the original keeps them.
pub mod input {
    /// Right.
    pub const RIGHT: u16 = 1;
    /// Left.
    pub const LEFT: u16 = 2;
    /// Down.
    pub const DOWN: u16 = 4;
    /// Up.
    pub const UP: u16 = 8;
    /// Jab.
    pub const LOW_PUNCH: u16 = 0x10;
    /// Strong.
    pub const MIDDLE_PUNCH: u16 = 0x20;
    /// Fierce.
    pub const HIGH_PUNCH: u16 = 0x40;
    /// Short.
    pub const LOW_KICK: u16 = 0x100;
    /// Forward.
    pub const MIDDLE_KICK: u16 = 0x200;
    /// Roundhouse.
    pub const HIGH_KICK: u16 = 0x400;
    /// The button to play. The fights do not use it.
    pub const START: u16 = 0x1000;

    /// All the directions.
    pub const DIRECTIONS: u16 = 0xF;
    pub(super) const PUNCHES: u16 = 0x70;
    pub(super) const KICKS: u16 = 0x700;
    pub(crate) const ATTACKS: u16 = PUNCHES | KICKS;

    /// Strength of an attack, from 0 to 2. Punches, and then the weakest, go first.
    pub(super) const fn strength(buttons: u16) -> u8 {
        let same = if buttons & PUNCHES != 0 { buttons >> 4 } else { buttons >> 8 };
        same.trailing_zeros() as u8
    }

    /// The button of an attack.
    pub(super) const fn attack(kick: bool, strength: u8) -> u16 {
        (if kick { LOW_KICK } else { LOW_PUNCH }) << strength
    }
}

/// Width of the part of the stage that is seen.
const SCREEN_WIDTH: i16 = Edges::WIDTH;

/// Reads a word of the program ROM.
fn word(program: &Program, address: u32) -> Result<u16, DataError> {
    program.u16(address).ok_or(DataError { address })
}

/// Swaps left and right in an input word if the fighter faces right.
fn mirror(held: u16, faces_right: bool) -> u16 {
    let swapped = held & !3 | (held & 1) << 1 | held >> 1 & 1;
    if faces_right { swapped } else { held }
}

/// What a fighter needs to advance one step, besides the opponent.
struct World<'a> {
    program: &'a Program,
    rng: &'a mut Rng,
    buttons: Buttons,
    /// What the opponent has just pressed.
    opponent_pressed: u16,
    /// To the opponent, without the room that they take.
    distance: i16,
    /// The same for the opponent.
    opponent_distance: i16,
    /// Difference between the heights of both.
    height: i16,
    /// See [`Fight::contact`].
    contact: &'a mut Contact,
    /// Somebody is holding the opponent.
    throwing: bool,
    /// See [`Fight::hold`].
    hold: &'a mut u8,
    /// See [`Fight::effects`].
    effects: &'a mut Effects,
    /// See [`Fight::quake`].
    quake: &'a mut Option<Quake>,
    projectiles: &'a mut Projectiles,
    /// See [`Fight::take_sounds`].
    sounds: &'a mut Asked,
    /// See [`Fight::waiting`].
    waiting: bool,
    /// See [`Fight::entrance`].
    entrance: Entrance,
    /// See [`Fight::outcome`].
    outcome: Option<Outcome>,
    /// See [`Fight::is_time_over`].
    time_over: bool,
    /// See [`Fight::time_left`].
    time_left: u8,
    /// See [`Fight::is_show`].
    is_show: bool,
    /// What is seen of the stage.
    camera: Camera,
    /// See [`Fight::clock`].
    clock: u8,
    /// The slow motion before this step.
    slow_motion: SlowMotion,
    /// See [`Fight::wins`].
    wins: u8,
    /// In a bonus stage, whether everything was broken.
    perfect: Option<bool>,
    /// See [`Fight::stage`].
    stage: u32,
}

/// What M. Bison does with his cape before the fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entrance {
    /// Nothing: it is not the first round.
    None,
    /// He has it on until this ends.
    Waiting,
    /// He throws it.
    Ready,
    /// It flies.
    Thrown,
}

/// Who won a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The player with this index.
    Winner(u8),
    /// Both lost at the same time.
    Draw,
}

impl World<'_> {
    /// Those of these buttons pressed in this step or, without any, the released ones.
    fn pressed_or_released(&self, buttons: u16) -> u16 {
        let pressed = self.buttons.pressed & buttons;
        if pressed != 0 { pressed } else { self.buttons.released & buttons }
    }

    fn down(&self) -> bool {
        self.buttons.held & input::DOWN != 0
    }

    fn up(&self) -> bool {
        self.buttons.held & input::UP != 0
    }

    /// Somebody falls with all their weight (`0x1DB30`).
    fn shake_ground(&mut self) {
        if !self.is_show {
            start_quake(self.quake, self.effects);
        }
    }

    fn sideways(&self) -> bool {
        self.buttons.held & (input::LEFT | input::RIGHT) != 0
    }
}

fn start_quake(quake: &mut Option<Quake>, effects: &mut Effects) {
    if quake.is_none()
        && let Some(place) = effects.take_place()
    {
        *quake = Some(Quake::default());
        effects.put(place, Effect::hidden(Kind::Quake, 0));
    }
}

/// The camera going up and down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Quake {
    steps: u8,
    /// How many there are, or the usual ones without it.
    all: Option<u8>,
    /// Where the camera goes back to.
    camera_y: i16,
}

impl Quake {
    pub const STEPS: u8 = 64;
    /// Those of the cage of Vega.
    pub const CAGE_STEPS: u8 = 40;
    pub const HEIGHT: i16 = 3;

    fn all(&self) -> u8 {
        self.all.unwrap_or(Self::STEPS)
    }
}

/// Shakes the camera when somebody falls with all their weight (`0x1DB56`). Returns true
/// in the steps in which it is out of its place.
fn shake(quake: &mut Option<Quake>, camera: &mut Camera) -> bool {
    let Some(now) = quake else { return false };
    // There cannot be another one until the step after the last one.
    if now.steps > now.all() {
        *quake = None;
        return false;
    }
    let shakes = now.steps > 0 && now.steps < now.all() && now.steps % 2 == 0;
    if now.steps > 0 && !shakes {
        camera.y = now.camera_y;
    } else {
        now.camera_y = camera.y;
    }
    if shakes {
        camera.y += Quake::HEIGHT;
    }
    now.steps += 1;
    shakes
}

/// After a fireball hits, only one frame of every two has a step, and after the last hit of a
/// round, one of every three (`0x1E024` and `0x805E`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct SlowMotion {
    /// Frames left.
    frames: u8,
    /// Frames until the next step.
    wait: u8,
    /// Frames from a step to the next one.
    every: u8,
    /// A hit has asked for it, and it has not ended.
    expected: bool,
}

impl SlowMotion {
    fn start(&mut self, last_hit: bool) {
        let (frames, every) = if last_hit { (180, 3) } else { (60, 2) };
        *self = Self { frames, wait: every, every, ..*self };
    }

    /// Starts a frame. Returns true if it has a step.
    fn next_frame(&mut self) -> bool {
        if self.frames == 0 {
            return true;
        }
        self.frames -= 1;
        self.expected &= self.frames > 0;
        self.wait -= 1;
        if self.wait == 0 {
            self.wait = self.every;
            return true;
        }
        false
    }
}

/// The time left in a round (`0x90EC`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Clock {
    seconds: u8,
    /// Frames until the next second.
    frames: u8,
    /// The time has ended.
    ended: bool,
}

impl Clock {
    /// The first second is longer than the others. None of them is a real one.
    const START: Self = Self { seconds: 99, frames: 40, ended: false };
    /// In the bonus stages all are like the first one (`0x7FE0`).
    const BONUS: Self = Self { seconds: 40, frames: 40, ended: false };

    /// How many frames the others take.
    fn frames(program: &Program) -> u8 {
        if program.is_champion() { 40 } else { 30 }
    }

    fn advance(&mut self, frames: u8) {
        self.frames -= 1;
        if self.frames > 0 {
            return;
        }
        self.frames = frames;
        if self.seconds == 0 {
            self.ended = true;
        } else {
            self.seconds -= 1;
        }
    }
}

/// The part of the stage that is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Camera {
    /// Left edge.
    pub x: i16,
    /// How much it has gone up.
    pub y: i16,
    /// Lowest and highest `x`.
    pub x_range: (i16, i16),
    /// Lowest and highest `y`.
    pub y_range: (i16, i16),
    /// Where a wide view starts, from [`x`](Self::x), if the players can go as far as it shows. See
    /// [`AnyGame::widen_walls`](crate::any::AnyGame::widen_walls).
    pub wide: Option<i16>,
}

/// Everything that changes during a fight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    /// Both players.
    pub fighters: [Fighter; 2],
    /// The camera, which also sets how far the players can go.
    pub camera: Camera,
    /// The random numbers.
    pub rng: Rng,
    /// Steps done, or frames in the original. Projectiles look at whether it is odd.
    pub clock: u8,
    /// Rounds won by each player, with this one if it has ended.
    pub wins: [u8; 2],
    /// The people have already cheered the winner.
    cheered: bool,
    /// How many rounds came before, with those that nobody won.
    round: u8,
    /// The players cannot move yet. The stick movements that they start already count.
    pub waiting: bool,
    /// What there is instead of an opponent.
    bonus: Option<Bonus>,
    entrance: Entrance,
    /// See [`Fight::has_blue_flames`].
    blue_flames: bool,
    /// See [`rank`](Self::rank).
    rank: Option<Rank>,
    /// See [`is_show`](Self::is_show).
    is_show: bool,
    time: Clock,
    outcome: Option<Outcome>,
    /// See [`has_ended`](Self::has_ended).
    ended: bool,
    /// See [`shake_height`](Self::shake_height).
    shaken: bool,
    /// See [`Shown::camera_y`].
    stage_camera_y: i16,
    /// See [`health_before_hits`](Self::health_before_hits).
    health: [i16; 2],
    /// Distance from each player to the other in the last step that measured it.
    distance: [i16; 2],
    /// Difference of their heights, then.
    height: i16,
    contact: Contact,
    /// Steps left before the camera moves.
    camera_rest: u8,
    /// Steps left, after a throw, in which the players neither turn nor push each other.
    hold: u8,
    /// See [`effects`](Self::effects).
    effects: Effects,
    /// See [`first_in_front`](Self::first_in_front).
    first_in_front: bool,
    /// The same, for when both poses say the same.
    usually_first: bool,
    /// The ground shakes.
    quake: Option<Quake>,
    /// That of Vega, which shakes the ground when it falls.
    cage: Option<stage::Cage>,
    projectiles: Projectiles,
    slow_motion: SlowMotion,
    /// Number of the stage, one of those of [`stage`].
    pub stage: u32,
    /// Read in the first step.
    crates: Option<Vec<Crate>>,
    /// See [`shown`](Self::shown). Read in the first step.
    scenery: Option<Scenery>,
    /// See [`take_sounds`](Self::take_sounds).
    pub(crate) sounds: Asked,
    prepared: bool,
}

impl Fight {
    /// The start of a round in a stage.
    pub fn new(characters: [Character; 2], stage: u32, rng: Rng) -> Self {
        let [one, two] = characters;
        let fighters = [Fighter::ready(one, 552, true), Fighter::ready(two, 728, false)];
        // Between what both of them take, but only if it is enough for the camera to do that.
        let (left, right) = (552 - one.half_width, 728 + two.half_width);
        let x = if right - left < CENTERED { MIDDLE } else { (left + right - SCREEN_WIDTH) / 2 };
        let camera = Camera { x, y: 0, x_range: (256, 640), y_range: (0, 16), wide: None };
        Self::resume(fighters, camera, stage, rng)
    }

    /// Continues with players who are both ready.
    pub fn resume(fighters: [Fighter; 2], camera: Camera, stage: u32, rng: Rng) -> Self {
        let places = stage::layout(stage).places;
        let mut fight = Self {
            fighters,
            camera,
            rng,
            clock: 0,
            wins: [0; 2],
            cheered: false,
            round: 0,
            waiting: false,
            bonus: bonus::is_bonus(stage).then(|| Bonus::new(stage)),
            entrance: Entrance::Waiting,
            blue_flames: false,
            rank: None,
            is_show: false,
            time: match stage {
                // There it counts them.
                stage::BARRELS => Clock { seconds: barrel::ALL, ..Clock::BONUS },
                _ if bonus::is_bonus(stage) => Clock::BONUS,
                _ => Clock::START,
            },
            outcome: None,
            ended: false,
            shaken: false,
            stage_camera_y: 0,
            health: [Fighter::HEALTH; 2],
            distance: [0; 2],
            height: 0,
            contact: Contact::default(),
            camera_rest: 0,
            hold: 0,
            effects: Effects::new(places, !bonus::is_bonus(stage)),
            stage,
            crates: None,
            scenery: None,
            first_in_front: true,
            usually_first: true,
            quake: None,
            cage: None,
            projectiles: Projectiles::new(),
            slow_motion: SlowMotion::default(),
            sounds: Asked::default(),
            prepared: false,
        };
        fight.fighters[1].player = 1;
        if fight.bonus.is_some() {
            fight.prepare_bonus();
        } else {
            fight.measure();
        }
        fight
    }

    /// The number of the last round that can be played, from zero (`0x8D32`).
    pub(crate) fn last_round(program: &Program) -> u8 {
        if program.is_champion() { 3 } else { 9 }
    }

    /// Nobody has won the last round, so both players lose.
    pub(crate) fn is_lost_by_both(&self, program: &Program) -> bool {
        self.round >= Self::last_round(program) && self.outcome == Some(Outcome::Draw)
    }

    /// The next round of the same players.
    pub fn next_round(&self, program: &Program) -> Self {
        let characters = [0, 1].map(|i| self.fighters[i].character);
        let is_last = self.round + 1 == Self::last_round(program);
        // Who wins the last round wins the fight. *World Warrior* forgets it if somebody has won the one before.
        let evens = is_last
            && (program.is_champion() || program.fixes() || self.outcome == Some(Outcome::Draw));
        let mut next = Self {
            wins: if evens { [1; 2] } else { self.wins },
            clock: self.clock,
            blue_flames: self.blue_flames,
            rank: self.rank,
            ..Self::new(characters, self.stage, self.rng)
        };
        next.camera.x = MIDDLE;
        next.rest_camera();
        next.round = self.round.saturating_add(1);
        for (index, fighter) in next.fighters.iter_mut().enumerate() {
            let last = &self.fighters[index];
            fighter.score = last.score;
            fighter.outfit = last.outfit;
            fighter.cpu = last.cpu.for_next_round();
            fighter.cpu.remember(next.round, next.wins[index] > 0);
        }
        next
    }

    /// The cape of M. Bison is gone, and its palette in the sprites is now that of the flames of his
    /// psycho crusher ([`palette::BLUE_FLAMES`](crate::palette::BLUE_FLAMES)).
    pub fn has_blue_flames(&self) -> bool {
        self.blue_flames
    }

    /// `FIGHT` comes after the number of the round.
    pub(crate) fn announce(&mut self) {
        if self.entrance == Entrance::Waiting {
            self.entrance = Entrance::Ready;
        }
    }

    /// In the rounds after the first one, the camera does not go to its place until some steps
    /// later.
    pub fn rest_camera(&mut self) {
        self.camera_rest = CAMERA_REST;
        self.round = self.round.max(1);
        self.entrance = Entrance::None;
    }

    /// The crates of the stage, if it has any.
    pub fn crates(&self) -> impl DoubleEndedIterator<Item = &Crate> {
        self.crates.iter().flatten()
    }

    /// What the stage has that depends on the random numbers of the fight.
    pub fn shown(&self) -> Shown<'_> {
        let shown = self.scenery.as_ref().map(Scenery::shown).unwrap_or_default();
        let [broken, noticed] = self.effects.broken_lamps();
        let wreck = self.stage == stage::CAR && self.is_perfect();
        let barrels = self.bonus.as_ref().and_then(|bonus| bonus.barrels.as_ref());
        let broken_barrels = barrels.map(|all| BrokenBarrels {
            broken: all.broken,
            jumped: all.jumped,
            clock: self.clock.wrapping_sub(1),
            ended: self.ended,
        });
        let camera_y = self.stage_camera_y;
        let drums = self.bonus.as_ref().and_then(|bonus| bonus.drums.as_ref());
        let drums = drums.map(|all| all.on_floor()).unwrap_or_default();
        Shown { camera_y, broken, noticed, wreck, broken_barrels, drums, ..shown }
    }

    /// The projectiles in the air.
    pub fn projectiles(&self) -> impl Iterator<Item = &Projectile> {
        self.projectiles
            .iter()
            .filter(|projectile| projectile.is_flying() || projectile.is_fading())
    }

    /// Advances one frame. In slow motion, some of them do nothing but read the input: then it
    /// returns false.
    pub fn frame(&mut self, program: &Program, inputs: [u16; 2]) -> Result<bool, DataError> {
        self.advance_rank(program)?;
        self.count_presses(inputs);
        if self.starts_step(program) {
            return self.step(program, inputs).map(|()| true);
        }
        for (fighter, input) in self.fighters.iter_mut().zip(inputs) {
            fighter.last_input = input;
        }
        Ok(false)
    }

    /// How much of the height of the camera comes from an earthquake.
    pub fn shake_height(&self) -> i16 {
        if self.shaken { Quake::HEIGHT } else { 0 }
    }

    /// The ground shakes after a heavy fall. It takes one step before and another one after it.
    pub fn has_quake(&self) -> bool {
        self.quake.is_some_and(|quake| quake.steps > 0)
    }

    /// Somebody is in the pose of the winner.
    pub fn has_celebration(&self) -> bool {
        let pose = State::Victory(VictoryPhase::Pose);
        // Some start with another one, and only then does their scene end.
        let starts = |fighter: &Fighter| {
            let style = fighter.character.style;
            matches!(
                style,
                fighter::Style::ChunLi | fighter::Style::FeiLong | fighter::Style::DeeJay
            ) && !fighter.scene_ended
        };
        self.fighters.iter().any(|fighter| fighter.state == pose && !starts(fighter))
    }

    /// Ends the round at once.
    #[cfg(test)]
    pub(crate) fn end_now(&mut self, outcome: Outcome) {
        (self.outcome, self.ended) = (Some(outcome), true);
    }

    /// The computer plays with both, only to be seen: nobody loses, and it goes on for as long as it is asked to. How well
    /// they play comes from a rank, which [`rank`](Self::rank) returns later. The first step only shows them. It
    /// comes after another fight, which leaves some things as they were.
    pub fn show(characters: [Character; 2], stage: u32, rank: Rank, last: &Self) -> Self {
        let clock = last.clock;
        Self { clock, ..Self::new(characters, stage, last.rng) }.into_show(rank, Some(last))
    }

    /// The same from any fight that has not started.
    #[doc(hidden)]
    pub fn into_show(mut self, rank: Rank, last: Option<&Self>) -> Self {
        (self.is_show, self.waiting, self.entrance) = (true, true, Entrance::None);
        // The stage is only a picture, and the camera does not move.
        self.camera.x = MIDDLE;
        self.effects = Effects::new(0, false);
        self.effects.leave_place(effects::STAGE_END + 1);
        (self.crates, self.scenery) = (Some(Vec::new()), Some(Scenery::Nothing));
        if let Some(last) = last {
            (self.hold, self.contact) = (last.hold, last.contact);
        }
        // While a throw of the last one keeps them from being measured, they seem to be together.
        self.distance = [0; 2];
        let sets = [1, 0].map(|i: usize| self.fighters[i].character.index % 8);
        for (fighter, set) in self.fighters.iter_mut().zip(sets) {
            fighter.give_to_computer(Skill { difficulty: 0, set });
            (fighter.health, fighter.settled_health) = (1, 1);
        }
        self.rank = Some(rank);
        self
    }

    /// Goes on, and gives the players the colors that they need.
    pub(crate) fn advance(
        &mut self,
        program: &Program,
        inputs: [u16; 2],
        colors: &mut [[Rgb; 16]; SPRITE_PALETTES],
    ) -> Result<(), DataError> {
        let had_flames = self.has_blue_flames();
        self.step(program, inputs)?;
        if self.has_blue_flames() && !had_flames {
            colors[palette::BLUE_FLAMES] = palette::blue_flames(program)?;
        }
        Ok(())
    }

    /// See [`show`](Self::show).
    pub fn is_show(&self) -> bool {
        self.is_show
    }

    /// Starts a frame, and returns true if it has a step. [`frame`](Self::frame) does it.
    pub fn starts_step(&mut self, program: &Program) -> bool {
        if self.is_show {
            return true;
        }
        if self.outcome.is_none() {
            if !self.waiting {
                if self.bonus.is_some() {
                    if self.stage != stage::BARRELS {
                        self.time.advance(Clock::BONUS.frames);
                    }
                    self.decide_bonus();
                } else {
                    self.time.advance(Clock::frames(program));
                    self.decide();
                }
            }
        } else if !self.ended
            && self.fighters.iter().all(|fighter| fighter.scene_ended || fighter.absent)
        {
            // This frame has a step, even in slow motion (`0x8040`).
            self.ended = true;
            return true;
        }
        let has_step = self.slow_motion.next_frame();
        if !has_step && self.goes_on(program) {
            let throwing = self.holder().is_some();
            self.camera.follow(&self.fighters, throwing || self.shaken, program.fixes());
        }
        has_step
    }

    /// Whether the camera also moves without a step. See [`Stage::follow`](stage::Stage::follow).
    pub fn goes_on(&self, program: &Program) -> bool {
        program.is_super() && self.stage == stage::CAMMY
    }

    /// Ends the round when somebody has no health left, or the time does (`0x8F12`). Then the
    /// one with more health wins.
    fn decide(&mut self) {
        let lost = [0, 1].map(|i| self.fighters[i].health < 0);
        let [one, two] = [0, 1].map(|i| self.fighters[i].health);
        self.outcome = if !self.time.ended && lost == [false, false] {
            None
        } else if one == two {
            Some(Outcome::Draw)
        } else {
            Some(Outcome::Winner((one < two).into()))
        };
        if let Some(Outcome::Winner(winner)) = self.outcome {
            self.wins[usize::from(winner)] += 1;
        }
    }

    /// Leaves one second, with a player clearly ahead.
    #[cfg(test)]
    pub(crate) fn end_soon(&mut self, winner: usize) {
        self.time.seconds = 1;
        for (i, fighter) in self.fighters.iter_mut().enumerate() {
            fighter.health = if i == winner { Fighter::HEALTH } else { 16 };
            // It is not a hit.
            fighter.settled_health = fighter.health;
        }
    }

    /// The time left, as the original shows it: from 99 to 0.
    pub fn time_left(&self) -> u8 {
        self.time.seconds
    }

    /// The same, with the frames until the next second.
    pub fn time_and_frames(&self) -> (u8, u8) {
        (self.time.seconds, self.time.frames)
    }

    /// The round ended because the time did.
    pub fn is_time_over(&self) -> bool {
        self.time.ended
    }

    /// Health of the players in the last step, before looking for hits. The original draws it.
    pub fn health_before_hits(&self) -> [i16; 2] {
        self.health
    }

    /// Sparks, dust and stars, in the order of their places in memory. The last ones are drawn
    /// over the others.
    pub fn effects(&self) -> impl DoubleEndedIterator<Item = (u8, &Effect)> {
        self.effects.iter()
    }

    /// The free places in memory for the [effects](Self::effects) and some of the texts. The last
    /// one is the first to be used.
    pub fn free_places(&self) -> &[u8] {
        self.effects.free()
    }

    /// Takes a place in memory for a text.
    pub(crate) fn take_place(&mut self) -> Option<u8> {
        let place = self.effects.take_place()?;
        self.effects.put(place, Effect::hidden(Kind::Text, 0));
        Some(place)
    }

    /// Moves what took a place, with 16 fractional bits, and returns where it is. A place keeps the fraction
    /// of who had it before.
    pub(crate) fn move_text(&mut self, place: u8, (x, y): (i32, i32)) -> (i16, i16) {
        let Some(at) = self.effects.position_mut(place) else { return (0, 0) };
        *at.0 += x;
        *at.1 += y;
        ((*at.0 >> 16) as i16, (*at.1 >> 16) as i16)
    }

    /// `ROUND` leaves the first place, which it took before the stage.
    pub fn leave_first_place(&mut self) {
        self.effects.leave_place(effects::STAGE_END + u8::from(self.is_bonus()));
    }

    /// Leaves it, in the next step.
    pub(crate) fn leave_place(&mut self, place: u8) {
        self.effects.end(place);
    }

    /// The orders for the sound board since the last call, in the order of the original. They
    /// have to go to a [`Queue`](orders::Queue).
    pub fn take_sounds(&mut self) -> Vec<u16> {
        self.take_asked().into_iter().map(|asked| asked.order).collect()
    }

    /// The same, with who asks for each one.
    pub fn take_asked(&mut self) -> Vec<Asking> {
        self.sounds.take()
    }

    /// Whether the first player is drawn over the second one.
    pub fn first_in_front(&self) -> bool {
        self.first_in_front
    }

    /// Who won, once the round is over.
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// The loser is on the floor and the winner celebrates. The fight can go on for as long as
    /// that has to be seen.
    pub fn has_ended(&self) -> bool {
        self.ended
    }

    /// Frames of slow motion left.
    pub fn slow_frames(&self) -> u8 {
        self.slow_motion.frames
    }

    /// Before the first step, what *Champion Edition* has from there on and the other variant does not. Doing it
    /// again changes nothing.
    pub fn prepare(&mut self, program: &Program) {
        if core::mem::replace(&mut self.prepared, true) || !program.is_champion() {
            return;
        }
        let is_super = program.is_super();
        if is_super && !self.is_show && self.bonus.is_none() {
            // There is always one more thing, which says what the last hits were, and the bars take another place.
            self.effects = Effects::new(stage::places(program, self.stage) + 2, true);
            self.cage =
                (self.stage == stage::VEGA && self.round == 0).then_some(stage::Cage::START);
        }
        // It took one of the props of a stage, and two of another one.
        let left = match self.stage {
            stage::BARRELS => 1,
            _ if is_super => 0,
            stage::SAGAT => 2,
            _ => 0,
        };
        for _ in 0..left {
            self.effects.leave_place(self.effects.free().len() as u8);
        }
        for (owner, fighter) in self.fighters.iter().enumerate() {
            if fighter.character == fighter::HONDA {
                self.effects.push(Effect::trail(owner));
            }
            if fighter.character == fighter::DEE_JAY {
                Effect::hands(owner).into_iter().for_each(|one| self.effects.push(one));
            }
        }
    }

    /// Advances one step with the input words of both players. The computer does not read its own.
    pub fn step(&mut self, program: &Program, inputs: [u16; 2]) -> Result<(), DataError> {
        self.prepare(program);
        let is_first = self.is_show && self.waiting;
        let inputs = [0, 1].map(|i| if self.fighters[i].cpu.plays { 0 } else { inputs[i] });
        let before = [self.fighters[0].x, self.fighters[1].x];
        self.update_rank(program)?;
        for (fighter, input) in self.fighters.iter_mut().zip(inputs) {
            fighter.count_standing_still(program, input, &mut self.rng)?;
            fighter.throw_wait = fighter.throw_wait.saturating_sub(1);
            fighter.boss.was_airborne = fighter.airborne;
            (fighter.last_y, fighter.first_y) = (fighter.first_y, fighter.y);
        }
        let buttons = [0, 1].map(|i| {
            let (held, last) = (inputs[i], self.fighters[i].last_input);
            // In *Champion Edition* what counts is where the opponent is (`0x21F4` there).
            let to_right = if program.is_champion() && self.bonus.is_none() {
                before[i] >> 16 < before[1 - i] >> 16
            } else {
                self.fighters[i].faces_right
            };
            let mirrored = |input| mirror(input, to_right) & input::DIRECTIONS;
            Buttons {
                held,
                pressed: held & !last,
                released: last & !held,
                mirrored: mirrored(held),
                mirrored_last: mirrored(last),
            }
        });
        // The slow motion is expected only from the hit on.
        let asked = [0, 1].map(|i| self.fighters[i].slows_down);
        self.step_fighters(program, buttons, before)?;
        let throwing = self.holder().is_some();
        self.projectiles.step(
            program,
            &mut self.fighters,
            &self.camera,
            !self.clock.is_multiple_of(2),
            throwing,
            (&mut self.rng, &mut self.effects, &mut self.sounds),
        )?;
        let crates = match &mut self.crates {
            Some(crates) => crates,
            none => none.insert(Crate::all(program, self.stage)?),
        };
        for one in crates {
            let shown = (&mut self.rng, &mut self.effects, &mut self.sounds);
            one.step(program, (self.stage, &self.camera), &mut self.fighters, shown)?;
        }
        self.step_bonus(program)?;
        self.clock = self.clock.wrapping_add(1);
        for (fighter, asked) in self.fighters.iter_mut().zip(asked) {
            if core::mem::take(&mut fighter.hushed) {
                self.sounds.push_from(fighter.speaker(&self.camera), orders::HUSH);
            }
            self.slow_motion.expected |= fighter.slows_down && !asked;
            fighter.lost_with_hit |= fighter.slows_down && fighter.health < 0;
            // It waits for the pause of the hit to end.
            if (fighter.hitstop == 0 || fighter.grip_ended)
                && core::mem::take(&mut fighter.slows_down)
            {
                self.slow_motion.start(core::mem::take(&mut fighter.lost_with_hit));
            }
        }
        let camera = self.camera;
        let around = Surroundings {
            program,
            fighters: &self.fighters,
            camera: &camera,
            clock: self.clock.wrapping_sub(1),
            shaking: self.quake.is_some_and(|quake| quake.steps <= quake.all()),
            cheering: self.has_celebration(),
            is_over: self.outcome.is_some(),
            in_bath: self.stage == stage::HONDA,
        };
        // What the stage does goes between the others and the place that `ROUND` had.
        let quakes_first = self.effects.quakes_first();
        self.effects.step(0..effects::STAGE_END, &around, (&mut self.rng, &mut self.sounds))?;
        if quakes_first {
            self.shaken = shake(&mut self.quake, &mut self.camera);
        }
        self.stage_camera_y = self.camera.y;
        self.sounds.start_stage();
        let cheering = self.has_celebration();
        let scenery = match &mut self.scenery {
            Some(scenery) => scenery,
            none => none.insert(Scenery::new(program, self.stage)?),
        };
        let shown = (&mut self.rng, &mut self.effects, &mut self.sounds);
        scenery.step(program, cheering, shown)?;
        if program.is_super() {
            if let Scenery::Scene(scene) = scenery {
                for x in scene.take_hoots().into_iter().flatten() {
                    let x = self.camera.place(x);
                    let speaker = Speaker { x, ..self.fighters[0].speaker(&self.camera) };
                    if (-16..SCREEN_WIDTH + 16).contains(&x) {
                        let hoot = if cheering { 0x19A } else { 0x1A6 };
                        self.sounds.push_from(speaker, orders::OWN | hoot);
                    }
                }
            }
            if cheering && !self.cheered {
                self.sounds.push(orders::CHEER + self.stage as u16);
            }
            self.cheered = cheering;
        }
        self.sounds.end_stage();
        let shown = (&mut self.rng, &mut self.sounds);
        self.effects.step(effects::STAGE_END..u8::MAX, &around, shown)?;
        match (self.entrance, self.effects.has_cape()) {
            (Entrance::Ready, true) => self.entrance = Entrance::Thrown,
            (Entrance::Thrown, false) => {
                (self.entrance, self.blue_flames) = (Entrance::None, true);
            }
            _ => {}
        }
        if !quakes_first {
            self.shaken = shake(&mut self.quake, &mut self.camera);
        }
        if self.camera_rest > 0 {
            self.camera_rest -= 1;
        } else if self.stage != stage::CAR && !self.is_show {
            self.camera.follow(&self.fighters, throwing || self.shaken, program.fixes());
        }
        if self.cage.as_mut().is_some_and(stage::Cage::falls) {
            self.cage = None;
            self.sounds.push(orders::CAGE);
            let another = self.quake.is_some();
            start_quake(&mut self.quake, &mut self.effects);
            if let Some(quake) = self.quake.as_mut().filter(|_| !another) {
                quake.all = Some(Quake::CAGE_STEPS);
            }
        }
        self.health = [0, 1].map(|i| self.fighters[i].health);
        if !throwing && !self.ended && self.bonus.is_none() {
            let [one, two] = &mut self.fighters;
            if let Some(hit) = hit::test(program, one, two, &mut self.rng)? {
                self.sounds.push_from(one.speaker(&self.camera), hit.sound);
                self.effects.push_hit(hit);
            }
            if let Some(hit) = hit::test(program, two, one, &mut self.rng)? {
                self.sounds.push_from(two.speaker(&self.camera), hit.sound);
                self.effects.push_hit(hit);
            }
        }
        for i in 0..2 {
            let points = core::mem::take(&mut self.fighters[i].given_points);
            // The computer does not score, and nobody does in the last round of *Champion Edition* (`$a53`).
            let is_scored = !program.is_champion() || self.round < Self::last_round(program);
            if is_scored && !self.fighters[1 - i].cpu.plays {
                score::add(&mut self.fighters[1 - i].score, points);
            }
        }
        for (fighter, asked) in self.fighters.iter_mut().zip(asked) {
            self.slow_motion.expected |= fighter.slows_down && !asked;
            fighter.lost_with_hit |= fighter.slows_down && fighter.health < 0;
        }
        for (fighter, input) in self.fighters.iter_mut().zip(inputs) {
            fighter.last_input = input;
        }
        self.waiting &= !is_first;
        self.update_rank(program)
    }

    /// The part of a step that moves the players.
    fn step_fighters(
        &mut self,
        program: &Program,
        buttons: [Buttons; 2],
        before: [i32; 2],
    ) -> Result<(), DataError> {
        if let Some(holder) = self.holder() {
            self.step_fighter(program, buttons, holder)?;
            self.step_fighter(program, buttons, 1 - holder)?;
            self.order_held(holder);
            return Ok(());
        }
        // Who goes first is drawn on every step (`0x28446`).
        let first = if self.rng.next().is_multiple_of(2) { 1 } else { 0 };
        for i in [first, 1 - first] {
            self.step_fighter(program, buttons, i)?;
            if self.holder().is_some() {
                self.count_attack(i);
                // A throw starts: the one who throws goes again, and then the other one.
                self.step_fighter(program, buttons, i)?;
                self.step_fighter(program, buttons, 1 - i)?;
                self.order_held(i);
                return Ok(());
            }
        }
        if self.hold > 0 {
            self.hold -= 1;
            self.contact.touching = false;
            return Ok(());
        }
        if self.bonus.is_some() {
            if !self.waiting {
                self.face_stick(buttons);
            }
            self.measure_bonus();
            return Ok(());
        }
        self.update_order();
        let fraction = if program.is_champion() { 8 } else { 16 };
        self.contact.moved = [0, 1].map(|i| ((self.fighters[i].x - before[i]) >> fraction) as i16);
        let [one, two] = &mut self.fighters;
        self.contact.update_sides(one, two);
        self.contact.separate(program, one, two)?;
        self.measure();
        Ok(())
    }

    fn step_fighter(
        &mut self,
        program: &Program,
        buttons: [Buttons; 2],
        index: usize,
    ) -> Result<(), DataError> {
        if self.fighters[index].absent {
            return Ok(());
        }
        let mut world = World {
            program,
            rng: &mut self.rng,
            buttons: buttons[index],
            opponent_pressed: buttons[1 - index].pressed,
            distance: self.distance[index],
            opponent_distance: self.distance[1 - index],
            height: self.height,
            contact: &mut self.contact,
            throwing: self.fighters.iter().any(|fighter| fighter.grip != Grip::None),
            hold: &mut self.hold,
            effects: &mut self.effects,
            quake: &mut self.quake,
            projectiles: &mut self.projectiles,
            sounds: &mut self.sounds,
            waiting: self.waiting,
            entrance: self.entrance,
            outcome: self.outcome,
            time_over: self.time.ended,
            time_left: self.time.seconds,
            is_show: self.is_show,
            camera: self.camera,
            clock: self.clock,
            slow_motion: self.slow_motion,
            wins: self.wins[index],
            perfect: self.bonus.as_ref().map(|bonus| bonus.perfect),
            stage: self.stage,
        };
        if world.perfect.is_some() || self.is_show {
            let fighter = &mut self.fighters[index];
            fighter.shelter = fighter.shelter.saturating_sub(1);
            if fighter.health != fighter.settled_health {
                // Here it only says that something has hit them (`0x2ABC4`).
                fighter.health = fighter.settled_health ^ 1;
            }
        }
        let [one, two] = &mut self.fighters;
        let (fighter, opponent) = if index == 0 { (one, two) } else { (two, one) };
        fighter.step(&mut world, opponent)?;
        fighter.keep_on_screen(opponent, self.camera.edges());
        self.update_rank(program)
    }

    /// Somebody hits or holds the opponent.
    fn count_attack(&mut self, player: usize) {
        if !core::mem::replace(&mut self.contact.attacked, true) {
            self.fighters[player].feat = Some(Feat::FirstAttack);
        }
    }

    /// See [`Feat`]. It goes with the points of a combo. Only in *Super Street Fighter II*.
    pub(crate) fn take_feat(&mut self, player: usize) -> Option<(Feat, u32)> {
        let [one, two] = &mut self.fighters;
        let (fighter, opponent) = if player == 0 { (one, two) } else { (two, one) };
        fighter.take_feat(opponent)
    }

    /// Who is throwing the opponent.
    fn holder(&self) -> Option<usize> {
        self.fighters.iter().position(|fighter| fighter.grip == Grip::Holding)
    }

    /// Measures the distance between the players (`0x28694`).
    fn measure(&mut self) {
        let [one, two] = &self.fighters;
        let distance = (one.pixel_x() - two.pixel_x()).abs();
        self.distance = [two, one].map(|other| (distance - other.half_width()).max(0));
        self.height = (one.pixel_y() - two.pixel_y()).abs();
    }

    /// Chooses who is drawn over the other one (`0x28566`).
    fn update_order(&mut self) {
        let [one, two] = [0, 1].map(|i| self.fighters[i].pose.front);
        if one != two {
            self.usually_first = one > two;
        }
        self.first_in_front = self.usually_first;
    }

    /// The same during a throw (`0x3554`).
    fn order_held(&mut self, holder: usize) {
        self.first_in_front = self.fighters[1 - holder].held_in_front == (holder == 1);
    }
}

/// Where the camera is at the start of a round, and the steps it waits there after the first one.
const MIDDLE: i16 = 448;
const CAMERA_REST: u8 = 3;
/// How far apart the players have to be for the camera to look between them.
const CENTERED: i16 = 0x100;

impl Camera {
    /// Where the players have to stop.
    pub(crate) fn edges(&self) -> Edges {
        match self.wide {
            Some(left) => Edges::wide(self.x + left),
            None => Edges::original(self.x),
        }
    }

    /// The place in the screen of the original for a column of the stage. See [`Edges::place`].
    fn place(&self, column: i16) -> i16 {
        self.edges().place(column)
    }

    /// Moves after the players (`0x83620`).
    fn follow(&mut self, fighters: &[Fighter; 2], steady: bool, fixes: bool) {
        let [one, two] = fighters;
        let (left, right) = if two.pixel_x() > one.pixel_x() { (one, two) } else { (two, one) };
        let left = left.pixel_x() - left.half_width();
        let right = right.pixel_x() + right.half_width();
        let center = SCREEN_WIDTH / 2;
        let wanted = match right - left {
            // Far apart: look at the point between them.
            0x180.. if self.wide.is_none() => 0,
            CENTERED.. => (left + right) / 2 - self.x - center,
            // Otherwise keep both away from the edges.
            _ if right - self.x >= SCREEN_WIDTH - 0x40 => right - self.x - (SCREEN_WIDTH - 0x40),
            _ => (left - self.x - 0x40).min(0),
        };
        self.x = (self.x + wanted.clamp(-6, 6)).clamp(self.x_range.0, self.x_range.1);

        // During a throw or a quake it does not go up or down.
        if steady {
            return;
        }
        // The original forgets the sign. It goes up if both are under the floor, or if one is a lot, as below zero is the
        // highest of all.
        let [one, two] = [one, two].map(|fighter| {
            let height = fighter.height();
            (if fixes { height.max(Fighter::GROUND) } else { height }) as u16
        });
        let height = one.max(two).min(0xA8).wrapping_sub(Fighter::GROUND as u16) / 8;
        let wanted = match height as i16 - self.y {
            3.. => 2,
            ..=-3 => -2,
            near => near,
        };
        self.y = (self.y + wanted).clamp(self.y_range.0, self.y_range.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::orders;
    use alloc::{vec, vec::Vec};

    fn fight(one: i16, two: i16) -> Fight {
        let mut fight = Fight::new([RYU, KEN], stage::BLANKA, Rng::POWER_ON);
        fight.fighters = [Fighter::ready(RYU, one, true), Fighter::ready(KEN, two, false)];
        fight
    }

    fn follow(one: i16, two: i16) -> i16 {
        let mut fight = fight(one, two);
        fight.camera.follow(&fight.fighters, false, false);
        fight.camera.x - 448
    }

    #[test]
    fn the_camera_keeps_the_players_away_from_the_edges() {
        assert_eq!(follow(552, 728), 0);
        assert_eq!(follow(448 + 0x40 + 40 - 3, 600), -3);
        assert_eq!(follow(448, 600), -6);
        assert_eq!(follow(650, 448 + 320 - 40 + 5), 5);
        // Far apart, their center: (500 + 740) / 2 is 20 to the left of the middle.
        assert_eq!(follow(500, 740), -6);
        assert_eq!(follow(518, 760), -1);
        // As far as the screen allows.
        assert_eq!(follow(488, 792), 0);
    }

    #[test]
    fn the_camera_stops_at_the_ends_of_the_stage() {
        let mut fight = fight(300, 400);
        fight.camera.x = 258;
        fight.camera.follow(&fight.fighters, false, false);
        assert_eq!(fight.camera.x, 256);
    }

    #[test]
    fn the_camera_goes_up_if_both_are_under_the_floor() {
        let mut fight = fight(552, 728);
        let mut look = |one, two| {
            fight.fighters[0].y = one << 16;
            fight.fighters[1].y = two << 16;
            fight.camera.follow(&fight.fighters, false, false);
            fight.camera.y
        };
        assert_eq!(look(40, 104), 2);
        assert_eq!(look(40, 20), 0);
        assert_eq!(look(33, 20), 2);
        assert_eq!(look(40, 20), 0);
        assert_eq!(look(40, -7), 2);
        assert_eq!(look(40, 20), 0);
    }

    #[test]
    fn the_camera_can_stay_down_if_somebody_is_under_the_floor() {
        for (one, two, fixed, original) in [(33, 20, 0, 2), (40, -7, 0, 2), (40, 104, 2, 2)] {
            for (fixes, expected) in [(true, fixed), (false, original)] {
                let mut fight = fight(552, 728);
                (fight.fighters[0].y, fight.fighters[1].y) = (one << 16, two << 16);
                fight.camera.follow(&fight.fighters, false, fixes);
                assert_eq!(fight.camera.y, expected, "{one} {two} {fixes}");
            }
        }
    }

    #[test]
    fn the_players_turn_only_when_far_enough() {
        for (x, sides) in
            [(625, [true, false]), (624, [true, false]), (576, [true, false]), (575, [false, true])]
        {
            let mut fight = fight(600, x);
            let [one, two] = &mut fight.fighters;
            fight.contact.update_sides(one, two);
            assert_eq!(fight.fighters.map(|f| f.opponent_at_right), sides, "{x}");
        }
    }

    #[test]
    fn without_floor_they_fall() {
        // From the poses standing and crouching, and before celebrating.
        let states = [
            State::Stand,
            State::Crouch { rising: false },
            State::Crouch { rising: true },
            State::Regret(VictoryPhase::Stand),
        ];
        for state in states {
            for held in [true, false] {
                let mut fight = fight(600, 700);
                let one = &mut fight.fighters[0];
                one.set_pixel_y(94);
                one.down_timer = 9;
                (one.state, one.held_before, one.held) = (state, true, held);
                fight.step(&test_program(), [0; 2]).unwrap();
                let one = &fight.fighters[0];
                assert_eq!(one.state == State::Jump(JumpPhase::Air), !held, "{state:?}");
                assert_eq!(one.held_before, held);
            }
        }
    }

    #[test]
    fn holding_a_direction_walks_and_holding_up_jumps() {
        let program = test_program();
        let mut fight = Fight::new([fighter::TEST, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
        let mut play = |inputs, steps| {
            (0..steps).for_each(|_| fight.step(&program, inputs).unwrap());
            fight.fighters.clone().map(|f| (f.pixel_x(), f.pixel_y(), f.state))
        };
        assert_eq!(play([0, 0], 5), [(552, 40, State::Stand), (728, 40, State::Stand)]);
        // Forward 2 pixels, back 3.
        let walked = play([input::RIGHT, input::RIGHT], 10);
        assert_eq!(walked, [(572, 40, State::Stand), (758, 40, State::Stand)]);
        let crouched = State::Crouch { rising: false };
        let [one, two] = play([input::DOWN, input::UP], 1);
        assert_eq!((one.2, two.2), (crouched, State::Jump(JumpPhase::Start)));
        // One step to leave the ground and 15 in the air, with a velocity of 8 - n pixels.
        assert_eq!(play([0, 0], 8)[1].1, 40 + 7 + 6 + 5 + 4 + 3 + 2 + 1);
        assert_eq!(play([0, 0], 8)[1].1, 41 - 1);
        assert_eq!(play([0, 0], 1)[1].2, State::Jump(JumpPhase::Landing(7)));
        assert_eq!(play([0, 0], 7)[1], (758, 40, State::Stand));
    }

    #[test]
    fn the_edge_of_the_screen_stops_the_players() {
        let program = test_program();
        let mut fight = Fight::new([fighter::TEST, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
        for _ in 0..200 {
            fight.step(&program, [input::LEFT, input::RIGHT]).unwrap();
        }
        let [one, two] = &fight.fighters;
        assert_eq!((one.wall, two.wall), (Some(Wall::Left), Some(Wall::Right)));
        assert_eq!(two.pixel_x() - one.pixel_x(), SCREEN_WIDTH - 80);
    }

    #[test]
    fn the_players_can_go_as_far_as_a_wide_view_shows() {
        let program = test_program();
        let mut fight = Fight::new([fighter::TEST, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
        fight.camera.wide = Some(-64);
        for _ in 0..200 {
            fight.step(&program, [input::LEFT, input::RIGHT]).unwrap();
        }
        let ends = |fight: &Fight| fight.fighters.each_ref().map(Fighter::pixel_x);
        assert_eq!((fight.camera.x, ends(&fight)), (448, [384 + 40, 896 - 40]));
        // The camera stays between both, who stop at the end of the stage.
        for _ in 0..200 {
            fight.step(&program, [0, input::LEFT]).unwrap();
        }
        for _ in 0..300 {
            fight.camera.wide = Some((256 - fight.camera.x).max(-64));
            fight.step(&program, [input::LEFT; 2]).unwrap();
        }
        assert_eq!((fight.camera.x, ends(&fight)[0]), (256, 256 + 40));
        assert_eq!(fight.fighters[0].wall, Some(Wall::Left));
        // Again as in the original, whoever is farther comes back.
        for _ in 0..200 {
            fight.camera.wide = Some((256 - fight.camera.x).max(-64));
            fight.step(&program, [input::LEFT, input::RIGHT]).unwrap();
        }
        assert_eq!(ends(&fight)[1] - ends(&fight)[0], 512 - 80);
        fight.camera.wide = None;
        for _ in 0..60 {
            fight.step(&program, [0; 2]).unwrap();
        }
        assert_eq!(ends(&fight)[1] - ends(&fight)[0], SCREEN_WIDTH - 80);
    }

    /// Two players near each other, already standing.
    fn close_fight(distance: i16) -> (Program, Fight) {
        let program = test_program();
        let mut fight = Fight::new([fighter::TEST, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
        fight.fighters[1].x = fight.fighters[0].x + (i32::from(distance) << 16);
        fight.step(&program, [0, 0]).unwrap();
        (program, fight)
    }

    #[test]
    fn a_punch_hurts_and_pushes_back() {
        let (program, mut fight) = close_fight(90);
        let mut play = |inputs, steps| {
            (0..steps).for_each(|_| fight.step(&program, inputs).unwrap());
            fight.fighters.clone().map(|f| (f.health, f.pixel_x(), f.state))
        };
        let attack = |started| State::Attack { kind: Attack::Standing, started };
        assert_eq!(play([input::LOW_PUNCH, 0], 1)[0], (144, 552, attack(false)));
        // It touches as soon as it is shown, and hits only once.
        assert_eq!(play([0, 0], 1), [(144, 552, attack(true)), (134, 642, State::Stand)]);
        assert_eq!(play([0, 0], 1)[1], (134, 642, State::Hurt(HurtPhase::Start)));
        // Both stop for 14 steps. Then the one who was hit goes back 3 and 2 pixels.
        let hurt = State::Hurt(HurtPhase::Recoil);
        assert_eq!(play([0, 0], 15)[1], (134, 642, hurt));
        assert_eq!(play([0, 0], 2)[1], (134, 647, hurt));
        assert_eq!(play([0, 0], 1), [(144, 552, State::Stand), (134, 647, State::Stand)]);
    }

    /// What is asked for in some steps, with the inputs only in the first one.
    fn sounds(program: &Program, fight: &mut Fight, input: u16, steps: usize) -> Vec<u16> {
        for step in 0..steps {
            fight.step(program, [if step == 0 { input } else { 0 }, 0]).unwrap();
        }
        fight.take_sounds()
    }

    #[test]
    fn moves_and_hits_have_sounds() {
        use orders::{BLOCKED, DEFEAT, FALL, LAND, SWING, THROW};
        let (program, mut fight) = close_fight(90);
        // The sound of the hit is in the made-up box.
        assert_eq!(sounds(&program, &mut fight, input::LOW_PUNCH, 40), [SWING, 0x33]);
        assert_eq!(sounds(&program, &mut fight, 0, 40), []);
        let (_, mut fight) = close_fight(90);
        fight.step(&program, [input::LOW_PUNCH, 0]).unwrap();
        fight.fighters[1].state = State::Guard { crouching: false, ending: false };
        fight.fighters[1].pose.guard = 1;
        (0..5).for_each(|_| fight.step(&program, [0, input::RIGHT]).unwrap());
        assert_eq!(fight.take_sounds(), [SWING, BLOCKED]);
        let (_, mut fight) = close_fight(300);
        assert_eq!(sounds(&program, &mut fight, input::UP, 90), [LAND]);
        let (_, mut fight) = close_fight(50);
        let throw = input::RIGHT | input::MIDDLE_PUNCH;
        assert_eq!(sounds(&program, &mut fight, throw, 200), [THROW, FALL]);
        let (_, mut fight) = close_fight(90);
        (fight.fighters[1].health, fight.fighters[1].settled_health) = (5, 5);
        assert_eq!(
            sounds(&program, &mut fight, input::LOW_PUNCH, 200),
            [SWING, 0x33, DEFEAT, FALL]
        );
    }

    #[test]
    fn special_moves_have_sounds() {
        use orders::{DRAGON_PUNCH, FIREBALL, HURRICANE_KICK, LAND};
        for (special, first, last) in [
            (Special::DragonPunch, DRAGON_PUNCH, LAND),
            (Special::HurricaneKick, HURRICANE_KICK, LAND),
            // Its hit has no sound here.
            (Special::Fireball, FIREBALL, 0),
        ] {
            let (program, mut fight) = close_fight(300);
            fight.fighters[0].start_special(special);
            let sounds = sounds(&program, &mut fight, 0, 100);
            assert_eq!((sounds.first(), sounds.last()), (Some(&first), Some(&last)), "{special:?}");
        }
    }

    #[test]
    fn holding_away_from_an_attack_blocks_it() {
        let (program, mut fight) = close_fight(90);
        fight.step(&program, [input::LOW_PUNCH, 0]).unwrap();
        fight.fighters[1].state = State::Guard { crouching: false, ending: false };
        fight.fighters[1].pose.guard = 1;
        let mut seen = Vec::new();
        for _ in 0..40 {
            fight.step(&program, [0, input::RIGHT]).unwrap();
            seen.push(matches!(fight.fighters[1].state, State::Hurt(_)));
        }
        assert!(seen.contains(&true));
        assert_eq!(fight.fighters[1].health, 144);
        // The guard ends with the attack.
        assert_eq!(fight.fighters[1].state, State::Stand);
    }

    #[test]
    fn the_winner_celebrates_when_the_loser_is_on_the_floor() {
        let (program, mut fight) = close_fight(90);
        (fight.fighters[1].health, fight.fighters[1].settled_health) = (5, 5);
        let mut slow = 0;
        for frame in 0..600 {
            let punch = if frame == 0 { input::LOW_PUNCH } else { 0 };
            fight.frame(&program, [punch, 0]).unwrap();
            slow = slow.max(fight.slow_frames());
            if fight.has_ended() {
                break;
            }
        }
        assert!(fight.has_ended());
        assert_eq!((fight.outcome(), fight.wins, slow), (Some(Outcome::Winner(0)), [1, 0], 180));
        let [one, two] = &fight.fighters;
        assert_eq!(one.state, State::Victory(VictoryPhase::Pose));
        assert_eq!((two.health, two.state), (-1, State::Defeated(DefeatPhase::Down)));

        let next = fight.next_round(&program);
        assert_eq!((next.outcome(), next.wins), (None, [1, 0]));
        assert!(next.fighters.iter().all(|fighter| fighter.health == Fighter::HEALTH));
    }

    #[test]
    fn a_hit_in_the_last_step_of_a_slow_motion_is_not_waited_for() {
        let mut slow = SlowMotion { expected: true, ..SlowMotion::default() };
        slow.start(false);
        assert_eq!((0..59).filter(|_| slow.next_frame()).count(), 29);
        assert!(slow.expected);
        // The one of the next hit starts later, and that does not ask for it again.
        slow.next_frame();
        slow.start(true);
        assert_eq!((slow.frames, slow.expected), (180, false));
    }

    #[test]
    fn chun_li_spins_after_holding_down() {
        let mut data = test_data();
        // The steps from down to up.
        data[0x2_F0B0..][..32].fill(5);
        let program = Program::new(data);
        let mut chun_li = fighter::TEST;
        chun_li.style = fighter::Style::ChunLi;
        let does = |steps, wait| {
            let mut fight = Fight::new([chun_li, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
            let play = [(input::DOWN, steps), (0, wait), (input::UP | input::LOW_KICK, 1)];
            for (input, steps) in play {
                (0..steps).for_each(|_| fight.step(&program, [input, 0]).unwrap());
            }
            matches!(fight.fighters[0].state, State::Special { kind: Special::SpinningKick, .. })
        };
        assert!(does(61, 1) && does(61, 4));
        // Too short, and too late.
        assert!(!does(60, 1) && !does(61, 5));
    }

    #[test]
    fn zangief_turns_the_stick_to_hold_the_opponent() {
        let mut data = test_data();
        // The steps between two directions.
        data[0x2_EBEA..][..32].fill(8);
        let program = Program::new(data);
        let mut zangief = fighter::TEST;
        zangief.style = fighter::Style::Zangief;
        let does = |distance: i32, inputs: &[u16]| {
            let mut fight = Fight::new([zangief, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
            fight.fighters[1].x = fight.fighters[0].x + (distance << 16);
            fight.step(&program, [0, 0]).unwrap();
            for &input in inputs {
                fight.step(&program, [input, 0]).unwrap();
            }
            matches!(fight.fighters[0].state, State::Special { kind: Special::Piledriver, .. })
        };
        use input::{DOWN, HIGH_PUNCH, LEFT, RIGHT, UP};
        assert!(does(50, &[DOWN, LEFT, UP, RIGHT | HIGH_PUNCH]));
        // Not from far, nor without a part of the turn.
        assert!(!does(200, &[DOWN, LEFT, UP, RIGHT | HIGH_PUNCH]));
        assert!(!does(50, &[DOWN, LEFT, RIGHT | HIGH_PUNCH]));
    }

    #[test]
    fn chun_li_starts_to_celebrate_before_the_people_do() {
        let mut fight = Fight::new([CHUN_LI, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
        fight.fighters[0].state = State::Victory(VictoryPhase::Pose);
        assert!(!fight.has_celebration());
        fight.fighters[0].scene_ended = true;
        assert!(fight.has_celebration());
        fight.fighters.swap(0, 1);
        fight.fighters[0].state = State::Victory(VictoryPhase::Pose);
        fight.fighters[1].state = State::Stand;
        assert!(fight.has_celebration());
    }

    #[test]
    fn a_shock_shakes_before_the_last_fall() {
        let (program, mut fight) = close_fight(90);
        fight.fighters[1].health = -1;
        fight.fighters[1].next_impact.reaction = hit::reaction::SHOCKED;
        let mut phases = Vec::new();
        for _ in 0..200 {
            fight.step(&program, [0, 0]).unwrap();
            if let State::Defeated(phase) = fight.fighters[1].state {
                phases.push(phase);
            }
        }
        let count = |phase| phases.iter().filter(|other| **other == phase).count();
        assert_eq!((count(DefeatPhase::Start), count(DefeatPhase::Shock)), (1, 60));
        assert_eq!(phases.last(), Some(&DefeatPhase::Down));
    }

    #[test]
    fn the_camera_waits_in_the_next_rounds() {
        let program = test_program();
        let fight = Fight::new([BLANKA, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
        // The wider player leaves less room at the left.
        assert_eq!(fight.camera.x, 441);
        // Chun-Li and somebody else do not take enough for that.
        for characters in [[CHUN_LI, RYU], [RYU, CHUN_LI], [RYU, KEN]] {
            assert_eq!(Fight::new(characters, stage::BLANKA, Rng::POWER_ON).camera.x, 448);
        }
        let last = Fight::new([fighter::TEST; 2], stage::BLANKA, Rng::POWER_ON);
        let mut next = last.next_round(&program);
        // Far enough for the camera to go after them.
        next.fighters[0].x -= 20 << 16;
        let seen = [0; 5].map(|_| {
            next.step(&program, [0, 0]).unwrap();
            next.camera.x
        });
        assert_eq!(seen, [448, 448, 448, 442, 438]);
    }

    #[test]
    fn nobody_wins_when_both_lose_at_the_same_time() {
        let (program, mut fight) = close_fight(90);
        for fighter in &mut fight.fighters {
            fighter.health = -1;
        }
        for _ in 0..200 {
            fight.frame(&program, [0, 0]).unwrap();
        }
        assert!(fight.has_ended());
        assert_eq!((fight.outcome(), fight.wins), (Some(Outcome::Draw), [0, 0]));
    }

    #[test]
    fn the_last_round_starts_even_and_can_be_lost_by_both() {
        // Only *Champion Edition* takes a round from who has won one.
        for (program, last, wins) in
            [(Program::new(vec![]), 9, [1, 0]), (Program::champion(vec![]), 3, [1, 1])]
        {
            for (outcome, expected) in [(Outcome::Draw, [1, 1]), (Outcome::Winner(0), wins)] {
                let mut fight = Fight::new([RYU, KEN], crate::stage::BLANKA, Rng::POWER_ON);
                for round in 0..last {
                    assert_eq!((fight.round, fight.wins), (round, [0, 0]));
                    fight.end_now(if round + 1 == last { outcome } else { Outcome::Draw });
                    assert!(!fight.is_lost_by_both(&program));
                    if fight.outcome() == Some(Outcome::Winner(0)) {
                        fight.wins[0] += 1;
                    }
                    fight = fight.next_round(&program);
                }
                assert_eq!((fight.round, fight.wins), (last, expected));
                fight.end_now(Outcome::Draw);
                assert!(fight.is_lost_by_both(&program));
            }
        }
    }

    #[test]
    fn who_wins_the_last_round_can_always_win() {
        let mut program = Program::new(vec![]);
        for expected in [[1, 0], [1, 1]] {
            let mut fight = Fight::new([RYU, KEN], crate::stage::BLANKA, Rng::POWER_ON);
            (fight.round, fight.wins) = (Fight::last_round(&program) - 1, [1, 0]);
            fight.end_now(Outcome::Winner(0));
            assert_eq!(fight.next_round(&program).wins, expected);
            program.fix();
        }
    }

    #[test]
    fn when_the_time_ends_the_one_with_more_health_wins() {
        for (health, outcome) in [(100, Outcome::Winner(1)), (144, Outcome::Draw)] {
            let (program, mut fight) = close_fight(90);
            (fight.fighters[0].health, fight.fighters[0].settled_health) = (health, health);
            let mut times = Vec::new();
            for _ in 0..3009 {
                fight.frame(&program, [0, 0]).unwrap();
                times.push(fight.time_left());
            }
            assert_eq!((times[38], times[39], times[69], times[3008]), (99, 98, 97, 0));
            assert_eq!(fight.outcome(), None);
            fight.frame(&program, [0, 0]).unwrap();
            assert_eq!(fight.outcome(), Some(outcome));
            for _ in 0..100 {
                fight.frame(&program, [0, 0]).unwrap();
            }
            assert!(fight.has_ended());
            assert_eq!(fight.fighters[0].state, State::Regret(VictoryPhase::Pose));
        }
    }

    #[test]
    fn the_players_wait_for_the_round_to_start() {
        let program = test_program();
        let mut fight = Fight::new([fighter::TEST, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
        fight.waiting = true;
        for _ in 0..5 {
            fight.frame(&program, [input::RIGHT, input::UP]).unwrap();
        }
        assert_eq!(
            fight.fighters.clone().map(|f| (f.pixel_x(), f.state)),
            [(552, State::Ready), (728, State::Ready)]
        );
        fight.waiting = false;
        fight.frame(&program, [input::RIGHT, input::UP]).unwrap();
        assert_eq!(fight.fighters[1].state, State::Jump(JumpPhase::Start));
    }

    #[test]
    fn a_direction_and_a_button_throw_from_near() {
        for (distance, throws) in [(50, true), (90, false)] {
            let (program, mut fight) = close_fight(distance);
            fight.step(&program, [input::RIGHT | input::MIDDLE_PUNCH, 0]).unwrap();
            let state = fight.fighters[0].state;
            let throwing = matches!(state, State::Attack { kind: Attack::Throw(_), .. });
            assert_eq!(throwing, throws, "{distance}: {state:?}");
            if throws {
                // Throws start with the opponent behind.
                let [one, two] = &fight.fighters;
                assert_eq!(two.pixel_x() - one.pixel_x(), -20);
                (0..200).for_each(|_| fight.step(&program, [0, 0]).unwrap());
                let [one, two] = &fight.fighters;
                assert_eq!((one.state, two.state), (State::Stand, State::Stand));
                assert_eq!((one.health, two.health), (144, 144 - 30));
            }
        }
    }

    #[test]
    fn a_fireball_hits_from_far_and_slows_the_fight() {
        let (program, mut fight) = close_fight(170);
        fight.fighters[0].start_special(Special::Fireball);
        let mut lost = Vec::new();
        for _ in 0..100 {
            fight.step(&program, [0, 0]).unwrap();
            lost.extend((fight.fighters[1].health < 144).then_some(fight.projectiles().count()));
            if fight.slow_frames() > 0 {
                break;
            }
        }
        assert_eq!((fight.fighters[0].health, fight.fighters[1].health), (144, 134));
        // It goes away when it hits, and time slows down when the pause ends.
        assert_eq!(lost[..14], [0; 14]);
        assert!(lost.len() < 20);
        let steps = (0..60).filter(|_| fight.starts_step(&program)).count();
        assert_eq!((steps, fight.slow_frames()), (30, 0));
    }

    #[test]
    fn two_fireballs_stop_each_other() {
        let (program, mut fight) = close_fight(300);
        for fighter in &mut fight.fighters {
            fighter.start_special(Special::Fireball);
        }
        let mut seen = Vec::new();
        for _ in 0..100 {
            fight.step(&program, [0, 0]).unwrap();
            seen.push(fight.projectiles().count());
        }
        assert!(seen.contains(&2));
        assert_eq!(seen[99], 0);
        assert_eq!(fight.projectiles.iter().count(), 0);
        assert_eq!(fight.fighters.map(|f| f.health), [144, 144]);
    }

    #[test]
    fn a_player_has_only_one_fireball() {
        let (program, mut fight) = close_fight(300);
        let free = |fight: &mut Fight| {
            fight.step(&program, [0, 0]).unwrap();
            fight.projectiles.of(0).is_none()
        };
        assert!(free(&mut fight));
        fight.fighters[0].start_special(Special::Fireball);
        // Two steps to throw it.
        assert_eq!([free(&mut fight), free(&mut fight), free(&mut fight)], [true, false, false]);
        assert!((0..150).any(|_| free(&mut fight)));
    }

    #[test]
    fn the_other_special_moves_go_through_the_air() {
        for special in [Special::DragonPunch, Special::HurricaneKick] {
            let (program, mut fight) = close_fight(300);
            let start = fight.fighters[0].pixel_x();
            fight.fighters[0].start_special(special);
            let mut highest = 0;
            while matches!(fight.fighters[0].state, State::Special { .. }) {
                fight.step(&program, [0, 0]).unwrap();
                highest = highest.max(fight.fighters[0].pixel_y());
            }
            (0..10).for_each(|_| fight.step(&program, [0, 0]).unwrap());
            let one = &fight.fighters[0];
            assert!(highest > Fighter::GROUND + 10 && one.pixel_x() > start + 10, "{special:?}");
            assert_eq!((one.pixel_y(), one.airborne), (Fighter::GROUND, false));
            assert_eq!((one.state, one.attacking), (State::Stand, false), "{special:?}");
        }
    }

    #[test]
    fn the_quake_puts_the_camera_back() {
        let (_, mut fight) = close_fight(90);
        fight.quake = Some(Quake::default());
        let heights: Vec<_> = (0..70)
            .map(|_| {
                shake(&mut fight.quake, &mut fight.camera);
                fight.camera.y
            })
            .collect();
        assert_eq!(heights[..6], [0, 0, 3, 0, 3, 0]);
        assert_eq!(heights[61..], [0, 3, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(fight.quake, None);
    }

    #[test]
    fn the_pose_says_who_is_drawn_in_front() {
        let mut fight = Fight::new([fighter::TEST, fighter::TEST], stage::BLANKA, Rng::POWER_ON);
        for (fronts, first) in [([0, 1], false), ([1, 1], false), ([2, 1], true), ([0, 0], true)] {
            for (fighter, front) in fight.fighters.iter_mut().zip(fronts) {
                fighter.pose.front = front;
            }
            fight.update_order();
            assert_eq!(fight.first_in_front(), first, "{fronts:?}");
        }
        for (holder, held, first) in [(0, true, false), (0, false, true), (1, true, true)] {
            fight.fighters[1 - holder].held_in_front = held;
            fight.order_held(holder);
            assert_eq!(fight.first_in_front(), first);
        }
    }

    #[test]
    fn some_hits_to_the_body_lose_a_place_in_memory() {
        // What the table of the game says for every random number: a pose, or nothing.
        for (variant, left) in [(1, 0), (0, 1)] {
            let (program, mut fight) = close_fight(90);
            let mut data: Vec<_> = (0..0x10_0000).map(|at| program.u8(at).unwrap()).collect();
            data[0x1_E700..][..32].fill(variant);
            let program = Program::new(data);
            let free = fight.free_places().len();
            fight.fighters[1].impact.reaction = 2;
            fight.fighters[1].impact.strength = 2;
            fight.fighters[1].state = State::Hurt(HurtPhase::Start);
            fight.step(&program, [0, 0]).unwrap();
            fight.step(&program, [0, 0]).unwrap();
            let lost = free - fight.free_places().len() - fight.effects().count();
            assert_eq!(lost, left);
        }
    }

    #[test]
    fn those_who_are_hit_shake_and_a_spark_is_seen() {
        let (mut program, mut fight) = close_fight(90);
        // One pixel to each side, and it ends.
        program = {
            let mut data: Vec<_> = (0..0x10_0000).map(|at| program.u8(at).unwrap()).collect();
            data[0x2_B6CA..][..4].copy_from_slice(&[2, 0xFE, 2, 0x11]);
            Program::new(data)
        };
        let mut shaking = Vec::new();
        let mut effects = 0;
        for step in 0..30 {
            let inputs = if step == 0 { input::LOW_PUNCH } else { 0 };
            fight.step(&program, [inputs, 0]).unwrap();
            effects = effects.max(fight.effects().count());
            let two = &fight.fighters[1];
            let shake = two.drawn_x() - two.pixel_x();
            if shaking.last() != Some(&shake) {
                shaking.push(shake);
            }
        }
        assert_eq!(shaking, [0, 2, 0, 2, 0]);
        assert!(effects > 0);
        assert_eq!(fight.fighters[0].score, Fighter::FIRST_SCORE);
    }

    /// The same as [`test_data`], with what the moves of Guile need.
    fn guile_fight() -> (Program, Fight) {
        let mut data = test_data();
        // The opposite direction has to come before 8 steps.
        data[0x2_FF34..][..32].fill(8);
        // The sonic boom: its animation, and its boxes to meet others and to hit.
        for (address, words) in [
            (0x2_45B8, &[8, 8, 8][..]),
            (0x2_45C0, &[2, i16::MIN, 0, 0, 0, 0, 0x0101]),
            (0x2_45C0 + 24, &[2, 0x45C0]),
            (0x2_4A58, &[12, 12, 12, 12, 24, 12]),
            (0x2_4A58 + 12 + 4, &[0, 0x1010]),
            (0x2_4A58 + 24 + 12, &[0, 0x1020, 0x0101, 0, 0, 0]),
        ] {
            for (i, word) in words.iter().enumerate() {
                data[address + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        }
        (
            Program::new(data),
            Fight::new([fighter::TEST_GUILE, fighter::TEST], stage::BLANKA, Rng::POWER_ON),
        )
    }

    #[test]
    fn a_sonic_boom_needs_a_charge() {
        let is_special = |held, wait| {
            let (program, mut fight) = guile_fight();
            let mut play = |input, steps| {
                (0..steps).for_each(|_| fight.step(&program, [input, 0]).unwrap());
            };
            play(0, 1);
            play(input::LEFT, held);
            play(0, wait);
            play(input::RIGHT, 1);
            play(input::RIGHT | input::LOW_PUNCH, 1);
            matches!(fight.fighters[0].state, State::Special { kind: Special::SonicBoom, .. })
        };
        assert!(is_special(60, 3));
        assert!(!is_special(59, 3), "not enough");
        assert!(!is_special(60, 10), "too late");
    }

    /// Made-up data: every animation is one pose of 4 steps, and each one is a box of 80 by 80
    /// pixels where the attacks hit. Those of the attacks reach 60 pixels ahead.
    fn test_data() -> Vec<u8> {
        const ACTIONS: u32 = 0x100;
        let mut data = vec![0; 0x10_0000];
        let mut put = |address: u32, words: &[i16]| {
            for (i, word) in words.iter().enumerate() {
                data[address as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        // Lists of 4 equal variants: standing, attacking, and what ends a throw or a fall.
        for (kind, boxes) in [(0, [0x0001, 0, 1]), (1, [1, 0, 0x0101]), (2, [1, 0, 1])] {
            let list = ACTIONS + 0x60 + 0x40 * kind;
            let mark = if kind == 2 { i16::MIN + 1 } else { i16::MIN };
            put(list, &[8; 4]);
            put(list + 8, &[4, mark, 0, 0, boxes[0], boxes[1], boxes[2]]);
            put(list + 8 + 24, &[0, list as i16 + 8]);
        }
        put(ACTIONS, &[0x60; 43]);
        put(ACTIONS + 2 * 32, &[0xA0; 2]);
        put(ACTIONS + 2 * 20, &[0xE0]);
        put(ACTIONS + 2 * 42, &[0xE0]);
        // Character 0: speed forward and back, and jumps, facing left.
        put(0x2_D1E6, &[-0x200, 0, 0x300, 0]);
        put(0x2_D066 + 16, &[0, 0, 0x800, 0x100, 0, 0, 0x800, 0x100]);
        put(0x2_87A0, &[0x0808; 8]);
        put(0x3_2C38, &[0x0808; 49]);
        // Its boxes: a body, and an attack that does the damage number 1, with the
        // sound 33.
        put(0x3486, &[0, 0x4000, 20, 0]);
        put(0x4000, &[0x100, 0x20, 0x100, 0x100, 0x40, 0x60]);
        put(0x4000 + 0x20 + 4, &[0x0028, 0x2828]);
        put(0x4000 + 0x40 + 12, &[0xD028_u16 as i16, 0x0C28, 0x0101, 0x3300, 0, 0]);
        // Damage 1 and that of throws, and the guard of a standing pose.
        put(0x9_9E2A + 32, &[0x0A00]);
        put(0x9_9E2A + 32 * 13, &[0x1E00]);
        put(0x7_D95A, &[6, 22]);
        put(0x7_D95A + 22, &[0x0101; 8]);
        // Going back 3 and then 2 pixels.
        put(0x2_B6E2, &[6, 6, 6, 0x0302, -1]);
        // Throwing from 30 pixels, holding at 20.
        put(0x3_25AE, &[-30, 0, 20, 20]);
        put(0x9_392C, &[2, 2, 0xEC00_u16 as i16]);
        put(0x2_C502, &[1; 32]);
        // Fireballs: their speed, animation, and boxes to meet others and to hit.
        for strength in 0..3 {
            put(0x2_4362 + 4 * strength, &[2, 0x5000]);
        }
        put(0x2_5000, &[0x300, 0, -0x300, 0]);
        put(0x2_4402, &[8; 3]);
        put(0x2_440A, &[2, i16::MIN, 0, 0, 0, 0, 0x0101]);
        put(0x2_440A + 24, &[2, 0x440A]);
        put(0x2_49C0, &[12, 12, 12, 12, 24, 12]);
        put(0x2_49C0 + 12 + 4, &[0, 0x1010]);
        put(0x2_49C0 + 24 + 12, &[0, 0x1020, 0x0101, 0, 0, 0]);
        // A stage with a single thing, which is not a crate.
        put(stage::OBJECTS.0 + 4 * stage::BLANKA, &[8, 0x3000]);
        put(0x8_3000, &[0, 0x0800, 0x3300]);
        data
    }

    fn test_program() -> Program {
        Program::new(test_data())
    }
}

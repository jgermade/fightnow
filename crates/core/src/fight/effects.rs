//! What the fight shows besides the players and the projectiles: sparks, dust, what jumps from
//! those who are hit and the stars of those who are dizzy.
//!
//! None of it changes the fight, but some draw random numbers that the fight also uses.

mod debris;

mod barrel;
pub(super) mod car;
pub(super) mod drum;
mod flames;
mod hands;
mod stars;
pub(super) mod trail;
mod wild;
use super::{Camera, Fighter, State, word};
use crate::{
    DataError,
    animation::Pose,
    rng::Rng,
    rom::{Program, Table},
    sound::orders::{self, Asked, Speaker},
};
use alloc::vec::Vec;
use core::ops::Range;

/// Poses of the sparks, and how far they start from the hit, at random (`0x1F72E`).
const SPARKS: Table = Table(0x1_F7E4);
const SPARK_STARTS: Table = Table(0x1_F7B2);
/// Kinds of spark that are not the strength of a hit.
pub(super) const BLOCKED: u8 = 3;
pub(super) const FIREBALL: u8 = 4;
pub(super) const FIRE: u8 = 5;
/// Those of the projectiles of Ryu in *Super Street Fighter II*.
pub(super) const FIREBALL_SUPER: u8 = 6;
pub(super) const FIREBALL_RED: u8 = 7;
const RED_PALETTE: u16 = 0xF;
/// The spark of the strongest hits.
pub(super) const HIT_STRONG: u8 = 2;
/// Palettes of the sparks of each player.
const SPARK_PALETTES: [u16; 2] = [0xB, 0xE];

/// Poses of what jumps after a hit and of the stars, from where each character has them, and
/// how far from there at random (`0x1E784`).
const PIECES: Table = Table(0x1_EC3A);
const PLACES: Table = Table(0x1_EB50);
const JITTER: Table = Table(0x1_EC0A);
/// What comes out with a bite: its pose, where it starts, and how often it blinks (`0x1EA60`).
const BITE: u8 = 8;
const BITE_START: (i16, i16) = (-32, 0x45);
const BLINK: u8 = 3;
/// What comes out of a hit with the claw of Vega (`0x1EBB0`).
const SCRATCH: Table = Table(0x1_EEA6);
/// Where each star starts and its velocity, in both directions.
const STARS: Table = Table(0x1_E986);
const STAR_PALETTES: [u16; 4] = [7, 0xE, 0xB, 0xE];

/// Paths and poses of the dust (`0x1DCCE`).
/// The reaction with a dust of another color in *Super Street Fighter II* (`0x464EE`).
const BURNT: u8 = 0x2A;
const FALL_DUST: Table = Table(0x1_DD8A);
const SLIDE_DUST: Table = Table(0x1_DDEE);
const DUST: Table = Table(0x1_DE1A);
/// In the baths of E. Honda it is water.
const DUST_IN_BATH: Table = Table(0x1_DE26);
/// The palette of the dust of who falls in flames, and of the sparks of fire.
pub(super) const FIRE_PALETTE: u16 = 15;
/// That of the blue flames.
pub(super) const BLUE_FIRE_PALETTE: u16 = 17;
/// Steps from a hit to the dust, by its strength.
const SLIDE_TIMES: [u8; 3] = [0x10, 0x15, 0x18];

/// Poses of the pieces of the crates (`0x18134`), and lists of 8 numbers for their velocity, where
/// they start, the height where they bounce, and how much they go up then.
const SPLINTERS: Table = Table(0x1_8318);
const SPLINTER_SPEEDS: [Table; 2] = [Table(0x1_8274), Table(0x1_8284)];
const SPLINTER_STARTS: [Table; 2] = [Table(0x1_8294), Table(0x1_82A4)];
const SPLINTER_FLOORS: Table = Table(0x1_82B4);
const SPLINTER_BOUNCES: Table = Table(0x1_8304);
const SPLINTER_GRAVITY: i16 = 0x40;
const SPLINTER_STEPS: u8 = 80;
/// Which random numbers put a piece behind the stage.
const SPLINTERS_BEHIND: u16 = 0x9249;

/// The numbers of the pieces from this one on are those of [`LARGE_SPLINTERS`].
const SMALL_SPLINTERS: u8 = 5;
/// For which random numbers the bell of a bicycle sounds, one bit for each one (`0x22D84` in *Super Street
/// Fighter II*).
const BELL: u32 = 0x8_0008;
/// The pieces of the barrels that are always the same (`0x24C78` and `0x181BA`).
pub(super) const LARGE_SPLINTERS: [LargeSplinter; 4] = [
    LargeSplinter { shape: 5, from: (-0x10, 0x28), speed: (0x300, 0x580), behind: false },
    LargeSplinter { shape: 6, from: (-0x10, 0), speed: (0x200, 0x400), behind: false },
    LargeSplinter { shape: 5, from: (-0x30, 0x38), speed: (0x400, 0x680), behind: true },
    LargeSplinter { shape: 6, from: (-0x30, 0x10), speed: (0x300, 0x500), behind: true },
];

/// The pieces of the signs of Ryu's stage (`0x11AC2`): how many they are, their poses, and lists of their velocity
/// and of how far from the sign they start. They fall for some steps, and then blink for some more.
pub(super) const PLANKS: u8 = 4;
const PLANK_POSES: Table = Table(0x1_1B9E);
const PLANK_NUMBERS: [Table; 4] =
    [Table(0x1_1B54), Table(0x1_1B5C), Table(0x1_1B64), Table(0x1_1B6C)];
const PLANK_STEPS: u8 = 25;
const PLANK_BLINKS: u8 = 30;

/// The water that jumps in E. Honda's stage (`0x107FA`): its poses, before and after it falls, and lists of where they
/// start from the bath.
pub(super) const SPLASHES: u8 = 10;
const SPLASH_POSES: [Table; 2] = [Table(0x1_08C6), Table(0x1_08F6)];
const SPLASH_STARTS: [Table; 2] = [Table(0xD13C), Table(0xD150)];
const SPLASH_LINE: u16 = 0x60;
const SPLASH_GRAVITY: i16 = 0x20;

/// The bats of Ryu's stage (`0x110C8`): their poses, where they can start, and what they do: how many steps, how far
/// down in each one, with 16 fractional bits, and the number of the pose.
const BAT_POSES: Table = Table(0x1_12BA);
const BAT_STARTS: [Table; 2] = [Table(0x1_1122), Table(0x1_1132)];
const BAT_LINE: u16 = 0xF;
const BAT_MOVES: [(u8, i32, u8); 7] = [
    (0x20, 0x4000, 0),
    (0x10, 0x8000, 1),
    (0x18, 0x1_0000, 2),
    (0x80, 0, 3),
    (0x10, -0x1_0000, 2),
    (8, -0x1_0000, 1),
    (0x10, -0x8000, 0),
];

/// One of them.
pub(super) struct LargeSplinter {
    shape: u8,
    from: (i16, i16),
    speed: (i16, i16),
    behind: bool,
}

/// Something that is only seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effect {
    kind: Kind,
    /// The player it goes with.
    owner: usize,
    /// Position in the stage, with 16 fractional bits.
    x: i32,
    y: i32,
    pose: Pose,
    timer: u16,
    faces_right: bool,
    palette: Option<u16>,
    layer: Layer,
    phase: Phase,
    visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    Moving,
    /// It goes away in the next step.
    Ending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// See [`debris`].
    Debris(debris::Debris),
    /// See [`car`].
    Scrap(car::Scrap),
    CarPart(car::Part),
    CarShake(car::Shake),
    /// See [`barrel`].
    BarrelPiece(barrel::BarrelPiece),
    /// See [`drum`].
    DrumPiece(drum::DrumPiece),
    Embers(drum::Embers),
    /// 0 to 2 for the strength of the hit, or one of the constants.
    Spark(u8),
    /// From the head (0) or from the body (2 and 3), with the steps left and where the player
    /// was.
    Piece {
        pose: u8,
        steps: u8,
        last: (i16, i16),
    },
    /// From the mouth of Blanka. It is not seen in one of every few steps.
    Bite,
    /// A star around the head.
    Star {
        number: u8,
        long: bool,
        waits: bool,
        velocity: (i16, i16),
        center: (i16, i16),
        last: (i16, i16),
    },
    /// Not seen, but they take a place: the wait for the slow motion of a hit to the owner, and
    /// the shaking of the ground.
    SlowMotion,
    Quake,
    /// The same for a text of the [`Hud`](crate::hud::Hud), until it goes away.
    Text,
    /// A piece of a crate. It bounces on this height for some steps.
    Splinter {
        number: u8,
        velocity: (i16, i16),
        floor: i16,
        steps: u8,
    },
    /// Somebody who passes on a bicycle, or the bicycle, which knows the place of the other. With it, where
    /// everything was when it was decided if they are seen.
    Rider {
        body: Option<u8>,
        seen: Seen,
    },
    /// A piece of a sign, with the steps that it has left.
    Plank {
        number: u8,
        velocity: (i16, i16),
        steps: u8,
    },
    /// A bat, which does [these things](BAT_MOVES).
    Bat {
        does: u8,
        steps: u8,
        seen: Seen,
    },
    /// See [`wild`].
    Firefly(wild::Firefly),
    Bird(wild::Bird),
    /// A drop that jumps out of the water, and falls.
    Splash {
        phase: SplashPhase,
        steps: u8,
        velocity: i16,
        floor: i16,
        seen: Seen,
    },
    /// See [`trail`].
    Trail(trail::Trail),
    /// See [`flames`].
    Flame,
    /// See [`stars`].
    SmallStar {
        number: u8,
        angle: u8,
    },
    /// See [`hands`].
    Hand {
        behind: bool,
        marked: bool,
    },
    TrailDust {
        to_right: bool,
        cloud: u8,
    },
    /// Steps before it starts, for those who slide.
    Dust {
        path: u32,
        wait: Option<u8>,
        start: (i16, i16),
        to_right: bool,
    },
}

/// Those who pass on a bicycle in Chun-Li's stage (`0xF5B4`): the bicycle, the poses of who is on it, where they
/// start from the camera, going to the right and to the left, and how high.
const BICYCLE: Table = Table(0xF6B2);
const RIDERS: Table = Table(0xF962);
const RIDER_STARTS: (i16, i16) = (-0x50, 0x1D0);
const RIDER_HEIGHT: i16 = 0x40;
const RIDER_LINE: u16 = 0x40;
const RIDER_SPEED: i16 = 2;
/// Where who is on it is, going to the right.
const RIDER_PLACE: (i16, i16) = (8, 0x40);

/// What a splash does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SplashPhase {
    Growing,
    Waiting,
    Falling,
    Breaking,
}

/// Where something and the camera were when it was decided if it is seen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    pub x: i16,
    pub camera: i16,
}

/// Which things it is drawn over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// In front of the players.
    Front,
    /// Just before the player with this index.
    Player(usize),
    /// Behind both players, but this one's before that of the other one.
    Behind(usize),
    /// Behind the players.
    Back,
    /// Behind what the stage has there.
    Stage,
}

/// One of the 8 numbers of a list.
fn draw(program: &Program, rng: &mut Rng, list: u32) -> Result<i16, DataError> {
    word(program, list + u32::from(rng.next() & 0xE)).map(|number| number as i16)
}

/// How far something is from its place, at random.
fn jitter(program: &Program, rng: &mut Rng) -> Result<(i16, i16), DataError> {
    let number = u32::from(rng.next());
    let read = |number| {
        let address = program.at(JITTER) + number % 8;
        program.u8(address).ok_or(DataError { address }).map(|byte| i16::from(byte as i8))
    };
    Ok((read(number)?, read(number >> 3)?))
}

fn place(fighter: &Fighter) -> (i16, i16) {
    (fighter.pixel_x(), fighter.pixel_y())
}

impl Effect {
    fn new(kind: Kind, owner: usize, (x, y): (i16, i16), faces_right: bool) -> Self {
        Self {
            kind,
            owner,
            x: i32::from(x) << 16,
            y: i32::from(y) << 16,
            pose: Pose::default(),
            timer: 0,
            faces_right,
            palette: None,
            layer: Layer::Front,
            phase: Phase::New,
            visible: false,
        }
    }

    /// The same, in front of everybody.
    pub(super) fn in_front(self) -> Self {
        Self { layer: Layer::Front, ..self }
    }

    pub(super) fn with_palette(self, palette: u16) -> Self {
        Self { palette: Some(palette), ..self }
    }

    pub(super) fn hidden(kind: Kind, owner: usize) -> Self {
        Self::new(kind, owner, (0, 0), false)
    }

    /// The spark of a hit of a player at a point.
    pub(super) fn spark(kind: u8, owner: usize, at: (i16, i16), faces_right: bool) -> Self {
        Self::new(Kind::Spark(kind), owner, at, faces_right)
    }

    /// What jumps from the head of a player, or from the body.
    pub(super) fn piece(pose: u8, fighter: &Fighter) -> Self {
        let last = place(fighter);
        let kind = Kind::Piece { pose, steps: 30, last };
        Self::new(kind, fighter.player.into(), last, fighter.faces_right)
    }

    pub(super) fn scratch(at: (i16, i16), owner: usize, faces_right: bool) -> Self {
        // Unlike the other one, it already is where it goes.
        Self { timer: 1, ..Self::new(Kind::Bite, owner, at, faces_right) }
    }

    /// What comes out when a player bites.
    pub(super) fn bite(fighter: &Fighter) -> Self {
        let at = place(fighter);
        Self::new(Kind::Bite, fighter.player.into(), at, fighter.faces_right)
    }

    /// One of the three stars of a dizzy player. They are not the same if it takes long.
    pub(super) fn star(number: u8, long: bool, fighter: &Fighter) -> Self {
        let last = place(fighter);
        let kind = Kind::Star { number, long, waits: true, velocity: (0, 0), center: last, last };
        Self::new(kind, fighter.player.into(), last, fighter.faces_right)
    }

    /// The dust of somebody who falls.
    pub(super) fn fall_dust(program: &Program, fighter: &Fighter, palette: Option<u16>) -> Self {
        let start = place(fighter);
        let kind = Kind::Dust {
            path: program.at(FALL_DUST),
            wait: None,
            start,
            to_right: fighter.faces_right,
        };
        Self { palette, ..Self::new(kind, fighter.player.into(), start, false) }
    }

    /// The dust of somebody pushed back by a hit.
    pub(super) fn slide_dust(program: &Program, strength: u8, fighter: &Fighter) -> Self {
        let start = place(fighter);
        let wait = SLIDE_TIMES[usize::from(strength.min(2))];
        let kind = Kind::Dust {
            path: program.at(SLIDE_DUST),
            wait: Some(wait),
            start,
            to_right: fighter.faces_right,
        };
        let palette = (program.is_super() && fighter.impact.reaction == BURNT).then_some(0xF);
        Self { palette, ..Self::new(kind, fighter.player.into(), start, false) }
    }

    /// The dust of who turns, which follows them.
    pub(super) fn turn_dust(program: &Program, fighter: &Fighter) -> Self {
        let start = place(fighter);
        let path = program.at(SLIDE_DUST);
        let kind = Kind::Dust { path, wait: Some(0), start, to_right: fighter.faces_right };
        Self::new(kind, fighter.player.into(), start, false)
    }

    /// A piece of a crate that breaks, which flies to that side.
    pub(super) fn splinter(number: u8, at: (i16, i16), to_right: bool) -> Self {
        let kind = Kind::Splinter { number, velocity: (0, 0), floor: 0, steps: SPLINTER_STEPS };
        // They look to the other side.
        Self::new(kind, 0, at, !to_right)
    }

    /// One of the four pieces of the barrels that are always the same.
    pub(super) fn large_splinter(number: usize, at: (i16, i16), to_right: bool) -> Self {
        let LargeSplinter { from, behind, .. } = LARGE_SPLINTERS[number];
        let one = Self::splinter(
            SMALL_SPLINTERS + number as u8,
            (at.0 + from.0, at.1 + from.1),
            to_right,
        );
        Self { layer: if behind { Layer::Stage } else { Layer::Front }, ..one }
    }

    /// A piece of a sign.
    pub(super) fn plank(number: u8, at: (i16, i16)) -> Self {
        let kind = Kind::Plank { number, velocity: (0, 0), steps: 0 };
        Self { layer: Layer::Stage, ..Self::new(kind, 0, at, false) }
    }

    /// Some water that jumps out of the bath that is there.
    pub(super) fn splash(program: &Program, number: u8, at: (i16, i16)) -> Result<Self, DataError> {
        let from =
            SPLASH_STARTS.map(|list| word(program, program.at(list) + 2 * u32::from(number)));
        let at = (at.0 + from[0]? as i16, at.1 + from[1]? as i16);
        let (phase, seen) = (SplashPhase::Growing, Seen::default());
        let kind = Kind::Splash { phase, steps: 0, velocity: 0, floor: 0, seen };
        Ok(Self { layer: Layer::Stage, ..Self::new(kind, 0, at, false) })
    }

    /// A bat.
    pub(super) fn bat() -> Self {
        let kind = Kind::Bat { does: 0, steps: 0, seen: Seen::default() };
        Self { layer: Layer::Stage, ..Self::new(kind, 0, (0, 0), false) }
    }

    /// A bicycle, with the place of who is on it, or that somebody.
    pub(super) fn rider(body: Option<u8>, to_right: bool, palette: u16) -> Self {
        let kind = Kind::Rider { body, seen: Seen::default() };
        let layer = Layer::Stage;
        Self { palette: Some(palette), layer, ..Self::new(kind, 0, (0, 0), to_right) }
    }

    /// If it is in a line of the floor, which one, and where it was in its last step.
    pub(crate) fn line(&self) -> Option<(u16, Seen)> {
        match self.kind {
            Kind::Rider { seen, .. } => Some((RIDER_LINE, seen)),
            Kind::Bat { seen, .. } => Some((BAT_LINE, seen)),
            Kind::Firefly(one) => Some((BAT_LINE, one.seen)),
            Kind::Splash { seen, .. } => Some((SPLASH_LINE, seen)),
            _ => None,
        }
    }

    /// It does not move when the ground shakes.
    pub fn is_steady(&self) -> bool {
        matches!(self.kind, Kind::Bat { .. })
    }

    /// Like the original, it keeps the fractions.
    /// The layer that it moves with.
    pub(crate) fn anchor(&self) -> usize {
        match self.kind {
            Kind::Debris(debris) => debris.anchor(),
            Kind::Bird(_) => 2,
            _ => 1,
        }
    }

    fn place_at(&mut self, (x, y): (i16, i16)) {
        self.x = i32::from(x) << 16 | self.x & 0xFFFF;
        self.y = i32::from(y) << 16 | self.y & 0xFFFF;
    }

    /// Horizontal position without the fraction.
    pub fn pixel_x(&self) -> i16 {
        (self.x >> 16) as i16
    }

    /// Height without the fraction.
    pub fn pixel_y(&self) -> i16 {
        (self.y >> 16) as i16
    }

    /// What is shown, if it is seen.
    pub fn pose(&self) -> Option<&Pose> {
        self.visible.then_some(&self.pose)
    }

    /// Looking to the right.
    pub fn faces_right(&self) -> bool {
        self.faces_right
    }

    /// The palette, if it is not the one of the sprite.
    pub fn palette(&self) -> Option<u16> {
        self.palette
    }

    /// The same, when who it comes from may have [other colors](super::Fight::other_palettes).
    pub(crate) fn palette_with(&self, players: [Option<u16>; 2]) -> Option<u16> {
        let own = match self.kind {
            Kind::Debris(debris) => debris.is_of_player(),
            Kind::Trail(trail) => trail.palette(),
            Kind::Hand { marked, .. } => Some(Self::hand_palette(marked)),
            _ => None,
        };
        let first = players.get(self.owner).copied().flatten();
        first.zip(own).map(|(first, own)| first + own).or(self.palette)
    }

    /// Which things it is drawn over.
    pub fn layer(&self) -> Layer {
        self.layer
    }

    fn move_pixels(&mut self, (x, y): (i16, i16)) {
        self.x = self.x.wrapping_add(i32::from(x) << 16);
        self.y = self.y.wrapping_add(i32::from(y) << 16);
    }

    fn show(&mut self, program: &Program, table: u32, pose: u8) -> Result<(), DataError> {
        let address = table + u32::from(word(program, table + 2 * u32::from(pose))?);
        self.pose = Pose::read(program, address)?;
        self.timer = self.pose.duration;
        Ok(())
    }

    fn animate(&mut self, program: &Program) -> Result<(), DataError> {
        self.timer = self.timer.wrapping_sub(1);
        if self.timer == 0 {
            self.pose = Pose::read(program, self.pose.next(program)?)?;
            self.timer = self.pose.duration;
        }
        Ok(())
    }

    /// Goes to the head or the body of a player.
    fn go_to(&mut self, program: &Program, fighter: &Fighter, part: u8) -> Result<(), DataError> {
        let index = 2 * u32::from(fighter.character.index);
        let address = program.at(PLACES) + index;
        let table = program.list(PLACES, index).ok_or(DataError { address })?;
        let raw = word(program, table + u32::from(part))?;
        let [x, y] = raw.to_be_bytes().map(|byte| i16::from(byte as i8));
        let (from_x, from_y) = place(fighter);
        self.place_at((from_x + if fighter.faces_right { -x } else { x }, from_y + y));
        Ok(())
    }

    /// Advances one step. Returns false when it is no longer there.
    fn step(
        &mut self,
        place_number: u8,
        around: &Surroundings,
        (rng, sounds): (&mut Rng, &mut Asked),
        blink: &mut u8,
    ) -> Result<bool, DataError> {
        let &Surroundings { program, fighters, camera, clock, shaking, in_bath, .. } = around;
        // In *Super Street Fighter II* the last place is just after those of the stage.
        let place_number = place_number - u8::from(program.is_super() && place_number == STAGE_END);
        self.visible = false;
        let mut blinks = || {
            *blink = blink.wrapping_sub(1);
            let seen = *blink != 0;
            if !seen {
                *blink = BLINK;
            }
            seen
        };
        let fighter = &fighters[self.owner];
        let now = place(fighter);
        match (self.phase, self.kind) {
            (Phase::Ending, Kind::SmallStar { .. }) => {
                sounds.push_from(fighter.speaker(camera), orders::STARS_END);
                return Ok(false);
            }
            (Phase::Ending, _) => return Ok(false),
            (_, Kind::SlowMotion) => return Ok(fighter.slows_down),
            (_, Kind::Quake) => return Ok(shaking),
            (_, Kind::Text) => return Ok(true),
            (_, Kind::Debris(debris)) => {
                return self.step_debris(debris, place_number, around, (rng, sounds));
            }
            (_, Kind::Scrap(one)) => self.step_scrap(one, program, rng)?,
            (_, Kind::CarPart(one)) => self.step_car_part(one, program, clock, rng)?,
            (_, Kind::BarrelPiece(one)) => {
                self.step_barrel_piece(one, program, (clock, camera), rng)?;
            }
            (_, Kind::DrumPiece(one)) => self.step_drum_piece(one, program, rng)?,
            (_, Kind::Embers(one)) => self.step_embers(one, program)?,
            (_, Kind::Flame) => {
                let odd = !(clock ^ place_number).is_multiple_of(2);
                self.step_flame(program, fighter, odd, rng)?;
            }
            (_, Kind::SmallStar { number, angle }) => {
                self.step_small_star((number, angle), program, fighter, (clock, camera), sounds)?;
            }
            (_, Kind::Hand { behind, .. }) => self.step_hand(behind, program, fighter)?,
            (_, Kind::Trail(one)) => self.step_trail(one, program, fighter)?,
            (_, Kind::TrailDust { to_right, cloud }) => {
                let odd = !(clock ^ place_number).is_multiple_of(2);
                self.step_trail_dust(program, (to_right, cloud), (odd, in_bath))?;
            }
            // See [`Effects::step`].
            (_, Kind::CarShake(_)) => return Ok(true),
            (Phase::New, Kind::Spark(kind)) => {
                let start = program.at(SPARK_STARTS) + u32::from(rng.next() & 0xC);
                let start = [start, start + 2].map(|at| word(program, at));
                self.move_pixels((start[0]? as i16, start[1]? as i16));
                self.show(program, program.at(SPARKS), kind)?;
                self.phase = Phase::Moving;
            }
            (Phase::Moving, Kind::Spark(kind)) => {
                self.animate(program)?;
                if self.pose.flags & 0x8000 != 0 {
                    self.phase = Phase::Ending;
                } else {
                    let changes = kind < BLOCKED && self.pose.flags & 0xFF != 0;
                    self.palette = match kind {
                        // In *Champion Edition* its poses already have it.
                        FIREBALL_RED => Some(RED_PALETTE),
                        FIRE => (!program.is_champion()).then_some(FIRE_PALETTE),
                        _ => changes.then_some(SPARK_PALETTES[self.owner]),
                    };
                    self.visible = true;
                }
            }
            (Phase::New, Kind::Piece { pose, steps, .. }) => {
                self.show(program, program.at(PIECES), pose)?;
                self.go_to(program, fighter, pose & 2)?;
                self.faces_right = fighter.faces_right;
                let jitter = jitter(program, rng)?;
                self.move_pixels(jitter);
                self.kind = Kind::Piece { pose, steps, last: now };
                self.phase = Phase::Moving;
            }
            (Phase::Moving, Kind::Piece { pose, steps, last }) => {
                self.layer = Layer::Player(self.owner);
                self.move_pixels((now.0 - last.0, now.1 - last.1));
                self.kind = Kind::Piece { pose, steps: steps - 1, last: now };
                if self.pose.flags & 0xFF != 0 || steps == 1 {
                    self.phase = Phase::Ending;
                }
                self.animate(program)?;
                self.visible = pose & 2 != 0 || blinks();
            }
            (Phase::New, Kind::Bite) if self.timer != 0 => {
                self.faces_right = !self.faces_right;
                let jitter = jitter(program, rng)?;
                self.move_pixels(jitter);
                self.pose = Pose::read(program, program.at(SCRATCH))?;
                self.timer = self.pose.duration;
                *blink = BLINK;
                self.phase = Phase::Moving;
            }
            (Phase::New, Kind::Bite) => {
                self.faces_right = fighter.faces_right;
                self.place_at((now.0 + fighter.mirrored(BITE_START.0), now.1 + BITE_START.1));
                let jitter = jitter(program, rng)?;
                self.move_pixels(jitter);
                self.show(program, program.at(PIECES), BITE)?;
                *blink = BLINK;
                self.phase = Phase::Moving;
            }
            (Phase::Moving, Kind::Bite) => {
                if self.pose.flags & 0xFF != 0 {
                    self.phase = Phase::Ending;
                }
                self.animate(program)?;
                self.visible = blinks();
            }
            (Phase::New, Kind::Star { number, long, waits: true, velocity, center, last }) => {
                if program.is_champion() {
                    // It checks that nobody has changed the program, but only sometimes (`0x29552` there).
                    rng.next();
                }
                self.kind = Kind::Star { number, long, waits: false, velocity, center, last };
            }
            (Phase::New, Kind::Star { number, long, .. }) => {
                self.show(program, program.at(PIECES), 4 + u8::from(long))?;
                self.go_to(program, fighter, 4)?;
                let center = (self.pixel_x(), self.pixel_y());
                let start = program.at(STARS) + 8 * u32::from(number);
                let start = [0, 2, 4, 6].map(|at| word(program, start + at));
                let [x, speed_x, y, speed_y] = start;
                self.move_pixels((x? as i16, y? as i16));
                let velocity = (speed_x? as i16, speed_y? as i16);
                self.kind = Kind::Star { number, long, waits: false, velocity, center, last: now };
                self.phase = Phase::Moving;
            }
            (Phase::Moving, Kind::Star { number, long, waits, mut velocity, mut center, last }) => {
                if !fighter.dizzy || !matches!(fighter.state, State::Hurt(_) | State::Thrown(_)) {
                    self.phase = Phase::Ending;
                }
                velocity.0 += if self.pixel_x() < center.0 { 0x100 } else { -0x100 };
                velocity.1 += if self.pixel_y() < center.1 { 0x40 } else { -0x40 };
                let moved = (now.0 - last.0, now.1 - last.1);
                self.move_pixels(moved);
                center = (center.0 + moved.0, center.1 + moved.1);
                // They go in circles around the head.
                self.faces_right = velocity.0 >= 0;
                self.layer = if self.faces_right { Layer::Back } else { Layer::Front };
                let pose = 4 + 2 * u8::from(self.faces_right) + u8::from(long);
                self.show(program, program.at(PIECES), pose)?;
                self.x += i32::from(velocity.0) << 8;
                self.y += i32::from(velocity.1) << 8;
                if !long {
                    let first = if program.is_champion() { 0xB } else { STAR_PALETTES[0] };
                    let [_, second, third, fourth] = STAR_PALETTES;
                    let palettes = [first, second, third, fourth];
                    self.palette = Some(palettes[usize::from(clock / 2 % 4)]);
                }
                self.kind = Kind::Star { number, long, waits, velocity, center, last: now };
                self.visible = true;
            }
            (Phase::New, Kind::Splinter { number, steps, .. }) if steps == SPLINTER_STEPS => {
                let large = usize::from(number).checked_sub(SMALL_SPLINTERS.into());
                if large.is_none() && SPLINTERS_BEHIND >> (rng.next() % 16) & 1 != 0 {
                    self.layer = Layer::Stage;
                }
                // `0x2B4CC` there.
                self.palette = large.filter(|_| program.is_super()).map(|_| 0x1B);
                let shape = large.map_or(number, |large| LARGE_SPLINTERS[large].shape);
                self.show(program, program.at(SPLINTERS), shape)?;
                self.kind = Kind::Splinter { number, velocity: (0, 0), floor: 0, steps: 0 };
            }
            (Phase::New, Kind::Splinter { number, .. }) => {
                let mut draw = |list| draw(program, rng, list);
                let large = usize::from(number).checked_sub(SMALL_SPLINTERS.into());
                let (speed, start) = match large {
                    Some(large) => (LARGE_SPLINTERS[large].speed, (0, 0)),
                    None => (
                        (
                            draw(program.at(SPLINTER_SPEEDS[0]))?,
                            draw(program.at(SPLINTER_SPEEDS[1]))?,
                        ),
                        (
                            draw(program.at(SPLINTER_STARTS[0]))?,
                            draw(program.at(SPLINTER_STARTS[1]))?,
                        ),
                    ),
                };
                let floor = Fighter::GROUND + draw(program.at(SPLINTER_FLOORS))?;
                self.move_pixels(start);
                let velocity = (if self.faces_right { -speed.0 } else { speed.0 }, speed.1);
                self.kind = Kind::Splinter { number, velocity, floor, steps: SPLINTER_STEPS };
                self.phase = Phase::Moving;
                self.visible = !(clock ^ place_number).is_multiple_of(2);
            }
            (Phase::Moving, Kind::Splinter { number, mut velocity, floor, steps }) => {
                if steps == 1 {
                    self.phase = Phase::Ending;
                }
                velocity.1 -= SPLINTER_GRAVITY;
                self.x += i32::from(velocity.0) << 8;
                self.y += i32::from(velocity.1) << 8;
                if velocity.1 < 0 && self.pixel_y() <= floor {
                    velocity.1 = draw(program, rng, program.at(SPLINTER_BOUNCES))?;
                    self.place_at((self.pixel_x(), floor));
                }
                self.kind = Kind::Splinter { number, velocity, floor, steps: steps - 1 };
                self.visible = !(clock ^ place_number).is_multiple_of(2);
            }
            (Phase::New, Kind::Plank { number, steps: 0, .. }) => {
                self.show(program, program.at(PLANK_POSES), number)?;
                self.kind = Kind::Plank { number, velocity: (0, 0), steps: 1 };
            }
            (Phase::New, Kind::Plank { number, .. }) => {
                let of = PLANK_NUMBERS
                    .map(|list| word(program, program.at(list) + 2 * u32::from(number)));
                let [speed_x, speed_y, x, y] = of;
                self.move_pixels((x? as i16, y? as i16));
                let velocity = (speed_x? as i16, speed_y? as i16);
                self.kind = Kind::Plank { number, velocity, steps: PLANK_STEPS + PLANK_BLINKS };
                self.phase = Phase::Moving;
                self.visible = true;
            }
            (Phase::Moving, Kind::Plank { number, mut velocity, steps }) => {
                let steps = steps - 1;
                if steps == 0 {
                    self.phase = Phase::Ending;
                }
                velocity.1 -= SPLINTER_GRAVITY;
                self.x += i32::from(velocity.0) << 8;
                self.y += i32::from(velocity.1) << 8;
                self.kind = Kind::Plank { number, velocity, steps };
                self.visible = steps > PLANK_BLINKS || steps.is_multiple_of(2);
            }
            (Phase::New, Kind::Splash { .. }) => {
                self.pose = Pose::read(program, program.at(SPLASH_POSES[0]))?;
                self.timer = self.pose.duration;
                self.phase = Phase::Moving;
            }
            (Phase::Moving, Kind::Splash { mut phase, steps, mut velocity, mut floor, .. }) => {
                let mut steps = steps.wrapping_sub(1);
                match phase {
                    SplashPhase::Growing => {
                        self.animate(program)?;
                        if self.pose.flags != 0 {
                            (phase, velocity) = (SplashPhase::Waiting, -0x80);
                            steps = rng.next() % 8 + 1;
                        }
                    }
                    SplashPhase::Waiting if steps == 0 => {
                        phase = SplashPhase::Falling;
                        floor = 0x3F - i16::from(rng.next() % 4);
                    }
                    SplashPhase::Waiting => {}
                    SplashPhase::Falling => {
                        velocity -= SPLASH_GRAVITY;
                        self.y += i32::from(velocity) << 8;
                        if self.pixel_y() <= floor {
                            (phase, steps) = (SplashPhase::Breaking, 15);
                            self.place_at((self.pixel_x(), floor));
                            self.pose = Pose::read(program, program.at(SPLASH_POSES[1]))?;
                            self.timer = self.pose.duration;
                        }
                    }
                    SplashPhase::Breaking => {
                        if steps == 0 {
                            self.phase = Phase::Ending;
                        }
                        self.animate(program)?;
                    }
                }
                let seen = Seen { x: self.pixel_x(), camera: camera.x };
                self.kind = Kind::Splash { phase, steps, velocity, floor, seen };
                self.visible = true;
                return Ok(true);
            }
            (Phase::New | Phase::Moving, Kind::Firefly(one)) => {
                return self.step_firefly(one, around, rng);
            }
            (Phase::New | Phase::Moving, Kind::Bird(one)) => {
                self.step_bird(one, around, rng)?;
            }
            (Phase::New, Kind::Bat { .. }) => {
                let number = u32::from(rng.next() & 0x1E);
                let at = BAT_STARTS.map(|list| word(program, program.at(list) + number));
                self.place_at((at[0]? as i16, at[1]? as i16));
                self.show(program, program.at(BAT_POSES), BAT_MOVES[0].2)?;
                self.kind = Kind::Bat { does: 0, steps: BAT_MOVES[0].0, seen: Seen::default() };
                self.phase = Phase::Moving;
            }
            (Phase::Moving, Kind::Bat { mut does, steps, .. }) => {
                let mut steps = steps - 1;
                if steps > 0 {
                    self.y -= BAT_MOVES[usize::from(does)].1;
                    self.animate(program)?;
                    self.visible = true;
                } else {
                    does += 1;
                    if let Some(&(all, _, pose)) = BAT_MOVES.get(usize::from(does)) {
                        steps = all;
                        self.show(program, program.at(BAT_POSES), pose)?;
                    } else {
                        self.phase = Phase::Ending;
                    }
                }
                let seen = Seen { x: self.pixel_x(), camera: camera.x };
                self.kind = Kind::Bat { does, steps, seen };
                return Ok(true);
            }
            (Phase::New, Kind::Rider { body, .. }) => {
                let start = if self.faces_right { RIDER_STARTS.0 } else { RIDER_STARTS.1 };
                self.place_at((camera.edges().column(start), RIDER_HEIGHT));
                if body.is_some() {
                    self.pose = Pose::read(program, program.at(BICYCLE))?;
                    self.timer = self.pose.duration;
                } else {
                    self.show(program, program.at(RIDERS), rng.next() % 8)?;
                }
                self.phase = Phase::Moving;
            }
            (Phase::Moving, Kind::Rider { body, .. }) => {
                self.visible = true;
                if body.is_none() {
                    let seen = Seen { x: self.pixel_x(), camera: camera.x };
                    self.kind = Kind::Rider { body, seen };
                    return Ok(true);
                }
                let far = !(-0x60..=0x1E0).contains(&camera.place(self.pixel_x()));
                // The original looks every 8 steps, not all of them in the same one.
                let turn = clock.wrapping_add(STAGE_END + 1 - place_number);
                if turn.is_multiple_of(8) && far {
                    self.phase = Phase::Ending;
                }
                self.move_pixels((if self.faces_right { RIDER_SPEED } else { -RIDER_SPEED }, 0));
                let seen = Seen { x: self.pixel_x(), camera: camera.x };
                self.kind = Kind::Rider { body, seen };
                self.animate(program)?;
                // The bell of the bicycle may sound (`0x22D50` in *Super Street Fighter II*).
                let ends = self.pose.flags & 0x8000 != 0;
                if program.is_super()
                    && ends
                    && !around.is_over
                    && BELL >> (rng.next() % 32) & 1 != 0
                {
                    let speaker =
                        Speaker { x: camera.place(self.pixel_x()), ..fighter.speaker(camera) };
                    sounds.push_from(speaker, orders::OWN | 0x197);
                }
                return Ok(true);
            }
            (Phase::New, Kind::Dust { path, wait: Some(wait), start, to_right }) if wait > 0 => {
                self.kind = Kind::Dust { path, wait: Some(wait - 1), start, to_right };
                if wait == 1 {
                    self.phase = Phase::Moving;
                }
            }
            (Phase::New, Kind::Dust { .. }) => self.phase = Phase::Moving,
            (Phase::Moving, Kind::Dust { path, wait, start, to_right }) => {
                let start = if wait.is_some() { now } else { start };
                let [x, y, pose] = program.bytes::<3>(path).ok_or(DataError { address: path })?;
                let x = i16::from(x as i8);
                let x = start.0 + if to_right { x } else { -x };
                self.place_at((x, start.1 + i16::from(y as i8)));
                self.kind = Kind::Dust { path: path + 3, wait, start, to_right };
                match pose as i8 {
                    0 => {}
                    1.. => {
                        self.show(
                            program,
                            if in_bath { program.at(DUST_IN_BATH) } else { program.at(DUST) },
                            pose,
                        )?;
                        self.visible = true;
                    }
                    _ => self.phase = Phase::Ending,
                }
            }
        }
        self.hide_if_far(camera);
        Ok(true)
    }

    fn is_near(&self, camera: &Camera) -> bool {
        (-0x40..=0x1C0).contains(&camera.place(self.pixel_x()))
            && (-0x40..=0x140).contains(&(self.pixel_y() - camera.y))
    }

    fn hide_if_far(&mut self, camera: &Camera) {
        // The others are looked at with the camera of their layer, when they are drawn.
        self.visible &= self.anchor() != 1 || self.is_near(camera);
    }
}

/// The places of what the stage has over the background end here.
pub(crate) const STAGE_END: u8 = 58;

const EVERY_PLACE: usize = STAGE_END as usize + 2;

/// All of them, each one with a place in memory (`0x2370`). The places say in which order they
/// go and are drawn. The one that was freed last is used first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Effects {
    /// In the order of their places.
    placed: Vec<(u8, Effect)>,
    free: Vec<u8>,
    /// The fractions of the positions that the last ones left in each place. The original only
    /// writes the whole part, except in the stars.
    fractions: [(i32, i32); EVERY_PLACE],
    /// Steps left until what is in each place is not seen in one, if it blinks. What jumps from a
    /// head only does it after something else has left a number there: from 0 it takes 256.
    blinks: [u8; EVERY_PLACE],
    /// See [`take_push`](Self::take_push).
    push: (i16, i16),
    car_is_still: bool,
}

/// What effects can look at.
pub(super) struct Surroundings<'a> {
    pub program: &'a Program,
    pub fighters: &'a [Fighter; 2],
    pub camera: &'a Camera,
    pub clock: u8,
    /// The ground goes on shaking.
    pub shaking: bool,
    /// Somebody is in the pose of the winner.
    pub cheering: bool,
    /// Somebody has won, or nobody can any more.
    pub is_over: bool,
    /// In the stage of E. Honda.
    pub in_bath: bool,
}

impl Effects {
    /// The free places when a fight starts. The stage and the health bars have the others, and `ROUND`
    /// the one of [`STAGE_END`]. Without health bars there is another one.
    pub fn new(stage: u8, has_bars: bool) -> Self {
        Self::with_places(STAGE_END + u8::from(!has_bars) - stage)
    }

    /// Without anything else.
    pub fn empty() -> Self {
        Self::with_places(EVERY_PLACE as u8)
    }

    fn with_places(count: u8) -> Self {
        Self {
            placed: Vec::new(),
            free: (0..count).collect(),
            fractions: [(0, 0); EVERY_PLACE],
            blinks: [0; EVERY_PLACE],
            push: (0, 0),
            car_is_still: false,
        }
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (u8, &Effect)> {
        self.placed.iter().map(|(place, effect)| (*place, effect))
    }

    /// The free places, from the last one that will be used.
    pub fn free(&self) -> &[u8] {
        &self.free
    }

    /// Takes the next free place, if there is any.
    pub fn take_place(&mut self) -> Option<u8> {
        self.free.pop()
    }

    /// Something that is not an effect leaves its place.
    pub fn leave_place(&mut self, place: u8) {
        self.free.push(place);
    }

    /// Starts an effect in a place that was taken.
    pub fn put(&mut self, place: u8, mut effect: Effect) {
        if !matches!(effect.kind, Kind::Star { .. }) {
            let (x, y) = self.fractions[usize::from(place)];
            effect.x |= x;
            effect.y |= y;
        }
        let at = self.placed.partition_point(|(other, _)| *other < place);
        self.placed.insert(at, (place, effect));
    }

    /// Nothing starts without a free place.
    pub fn push(&mut self, effect: Effect) {
        if let Some(place) = self.take_place() {
            self.put(place, effect);
        }
    }

    /// The position of what is in a place, with 16 fractional bits.
    pub fn position_mut(&mut self, place: u8) -> Option<(&mut i32, &mut i32)> {
        let (_, effect) = self.placed.iter_mut().find(|(other, _)| *other == place)?;
        Some((&mut effect.x, &mut effect.y))
    }

    /// Ends what is in a place, in its next step.
    pub fn end(&mut self, place: u8) {
        for (_, effect) in self.placed.iter_mut().filter(|(other, _)| *other == place) {
            effect.phase = Phase::Ending;
        }
    }

    /// The effects of a hit.
    pub fn push_hit(&mut self, hit: Hit) {
        if hit.slows_down {
            self.push(Effect::hidden(Kind::SlowMotion, hit.victim));
        }
        self.push(hit.spark);
        if let Some(scratch) = hit.scratch {
            self.push(scratch);
        }
    }

    /// How many bicycles there are.
    pub fn riders(&self) -> usize {
        let is_rider = |effect: &Effect| matches!(effect.kind, Kind::Rider { body: Some(_), .. });
        self.placed.iter().filter(|(_, effect)| is_rider(effect)).count()
    }

    /// Whether the ground shakes before the turn of the stage.
    pub fn quakes_first(&self) -> bool {
        let quakes =
            |(place, effect): &(u8, Effect)| *place < STAGE_END && effect.kind == Kind::Quake;
        self.placed.iter().any(quakes)
    }

    /// How many bats there are.
    pub fn bats(&self) -> usize {
        self.placed.iter().filter(|(_, effect)| matches!(effect.kind, Kind::Bat { .. })).count()
    }

    /// How many fireflies there are.
    pub fn fireflies(&self) -> usize {
        self.placed.iter().filter(|(_, effect)| matches!(effect.kind, Kind::Firefly(_))).count()
    }

    /// How many birds there are that have not flown away.
    pub fn birds(&self) -> usize {
        let stays = |effect: &Effect| matches!(effect.kind, Kind::Bird(one) if !one.is_leaving());
        self.placed.iter().filter(|(_, effect)| stays(effect)).count()
    }

    /// Advances one step what is in some of the places.
    pub fn step(
        &mut self,
        places: Range<u8>,
        around: &Surroundings,
        (rng, sounds): (&mut Rng, &mut Asked),
    ) -> Result<(), DataError> {
        let mut next = self.placed.partition_point(|(place, _)| *place < places.start);
        while self.placed.get(next).is_some_and(|(place, _)| *place < places.end) {
            let (place, effect) = &mut self.placed[next];
            let place = *place;
            let moves = effect.phase == Phase::Moving;
            let stays = if let (Kind::CarShake(shake), false) =
                (effect.kind, effect.phase == Phase::Ending)
            {
                let starts = effect.phase == Phase::New && self.car_is_still;
                if !starts {
                    let (right, down) = effect.step_car_shake(shake, around.program)?;
                    self.push = (self.push.0 + right, self.push.1 + down);
                }
                !starts
            } else {
                let blink = &mut self.blinks[usize::from(place)];
                effect.step(place, around, (rng, sounds), blink)?
            };
            if let Some(lamp) = effect.breaks_lamp() {
                self.break_lamp(around.program, lamp, rng)?;
                next = self.placed.partition_point(|(other, _)| *other <= place);
                continue;
            }
            if let Some(dust) = effect.raises_dust(around.program, &around.fighters[effect.owner]) {
                self.push(dust);
                next = self.placed.partition_point(|(other, _)| *other <= place);
                continue;
            }
            if let Kind::Rider { body: Some(body), .. } = effect.kind {
                let ahead = if effect.faces_right { RIDER_PLACE.0 } else { -RIDER_PLACE.0 };
                let at = (effect.pixel_x() + ahead, effect.pixel_y() + RIDER_PLACE.1);
                if let Some((_, other)) = self.placed.iter_mut().find(|(at, _)| *at == body) {
                    if moves {
                        other.place_at(at);
                    } else if !stays {
                        other.phase = Phase::Ending;
                    }
                }
            }
            if stays {
                next += 1;
            } else {
                let (_, effect) = self.placed.remove(next);
                self.fractions[usize::from(place)] = (effect.x & 0xFFFF, effect.y & 0xFFFF);
                self.free.push(place);
            }
        }
        Ok(())
    }
}

/// What a hit shows.
pub(super) struct Hit {
    pub spark: Effect,
    /// That of the claw of Vega, which has one more.
    pub scratch: Option<Effect>,
    /// Order for the sound board.
    pub sound: u16,
    pub victim: usize,
    pub slows_down: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::{Fight, fighter},
        stage,
    };
    use alloc::vec;

    /// Every pose lasts one step, and the second one of a spark is the last. The dust goes 5
    /// pixels ahead and 2 up.
    fn program() -> Program {
        let mut data = vec![0; 0x2_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(SPARK_STARTS.0, &[3, 4, 3, 4, 3, 4, 3, 4]);
        put(SPARKS.0, &[0x40; 5]);
        put(SPARKS.0 + 0x40, &[1, 0]);
        put(SPARKS.0 + 0x40 + 24, &[2, 1]);
        put(SPARKS.0 + 0x40 + 48, &[1, 0x8000]);
        put(SLIDE_DUST.0, &[0x0502, 0x0105, 0x02FF]);
        put(DUST.0, &[0x20, 0x20]);
        put(DUST.0 + 0x20, &[9]);
        Program::new(data)
    }

    fn step(
        effects: &mut Effects,
        program: &Program,
        fighters: &[Fighter; 2],
        camera_x: i16,
    ) -> Option<(i16, i16, Option<u16>)> {
        let camera = Camera {
            x: camera_x,
            ..Fight::new([fighter::TEST; 2], stage::BLANKA, Rng::POWER_ON).camera
        };
        let around = Surroundings {
            program,
            fighters,
            camera: &camera,
            clock: 0,
            shaking: false,
            cheering: false,
            is_over: false,
            in_bath: false,
        };
        effects
            .step(0..u8::MAX, &around, (&mut Rng::POWER_ON.clone(), &mut Asked::default()))
            .unwrap();
        let (_, one) = effects.iter().next()?;
        one.pose().map(|_| (one.pixel_x(), one.pixel_y(), one.palette()))
    }

    #[test]
    fn a_spark_appears_near_the_hit_and_ends_with_its_poses() {
        let program = program();
        let fighters = Fight::new([fighter::TEST; 2], stage::BLANKA, Rng::POWER_ON).fighters;
        for (kind, palette) in [(0, Some(0xE)), (BLOCKED, None)] {
            let mut effects = Effects::new(17, true);
            effects.leave_place(STAGE_END);
            effects.push(Effect::spark(kind, 1, (600, 100), true));
            let mut seen = Vec::new();
            while effects.iter().next().is_some() {
                seen.push(step(&mut effects, &program, &fighters, 448));
            }
            let at = Some((603, 104, palette));
            assert_eq!(seen, [None, at, at, None, None]);
        }
        // Too far to be seen.
        let mut effects = Effects::new(17, true);
        effects.leave_place(STAGE_END);
        effects.push(Effect::spark(0, 1, (600, 100), true));
        assert!((0..4).all(|_| step(&mut effects, &program, &fighters, 0).is_none()));
    }

    #[test]
    fn dust_follows_who_slides_after_a_while() {
        let program = program();
        let mut fighters = Fight::new([fighter::TEST; 2], stage::BLANKA, Rng::POWER_ON).fighters;
        let mut effects = Effects::new(17, true);
        effects.leave_place(STAGE_END);
        effects.push(Effect::slide_dust(&program, 0, &fighters[1]));
        for _ in 0..SLIDE_TIMES[0] {
            assert_eq!(step(&mut effects, &program, &fighters, 448), None);
        }
        fighters[1].x += 10 << 16;
        let x = fighters[1].pixel_x() + if fighters[1].faces_right { 5 } else { -5 };
        assert_eq!(step(&mut effects, &program, &fighters, 448), Some((x, 42, None)));
    }

    #[test]
    fn the_place_that_was_freed_last_is_used_first() {
        let program = program();
        let mut fighters = Fight::new([fighter::TEST; 2], stage::BLANKA, Rng::POWER_ON).fighters;
        fighters[0].slows_down = true;
        let mut effects = Effects::new(17, true);
        effects.leave_place(STAGE_END);
        let places = |effects: &Effects| effects.iter().map(|(at, _)| at).collect::<Vec<_>>();
        for owner in [0, 1, 0] {
            effects.push(Effect::hidden(Kind::SlowMotion, owner));
        }
        assert_eq!(places(&effects), [39, 40, 58]);
        // The one of the player who is not waiting ends.
        step(&mut effects, &program, &fighters, 448);
        assert_eq!(places(&effects), [39, 58]);
        assert_eq!(effects.take_place(), Some(40));
        effects.push(Effect::hidden(Kind::SlowMotion, 0));
        assert_eq!(places(&effects), [38, 39, 58]);
        // What is put there ends when it is told to.
        effects.put(40, Effect::hidden(Kind::Text, 0));
        step(&mut effects, &program, &fighters, 448);
        assert_eq!(places(&effects), [38, 39, 40, 58]);
        effects.end(40);
        step(&mut effects, &program, &fighters, 448);
        assert_eq!((places(&effects), effects.free().last()), (vec![38, 39, 58], Some(&40)));
        (0..100).for_each(|_| effects.push(Effect::hidden(Kind::SlowMotion, 0)));
        assert_eq!(effects.iter().count(), 42);
    }

    /// All the numbers of the lists are zero but the bounce and the start of the jump.
    #[test]
    fn a_splinter_jumps_and_bounces_until_its_time_ends() {
        let mut data = vec![0; 0x2_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(SPLINTER_SPEEDS[0].0, &[0x80; 8]);
        put(SPLINTER_SPEEDS[1].0, &[0x200; 8]);
        put(SPLINTER_BOUNCES.0, &[0x100; 8]);
        put(SPLINTERS.0, &[0x20]);
        put(SPLINTERS.0 + 0x20, &[0xFFFF]);
        let program = Program::new(data);
        let fighters = Fight::new([fighter::TEST; 2], stage::BLANKA, Rng::POWER_ON).fighters;
        let mut effects = Effects::new(17, true);
        effects.leave_place(STAGE_END);
        effects.push(Effect::splinter(0, (600, 50), false));
        let mut seen = Vec::new();
        while !effects.placed.is_empty() {
            let (_, one) = &effects.placed[0];
            seen.push((one.pixel_x(), one.pixel_y()));
            step(&mut effects, &program, &fighters, 448);
        }
        // Two steps to start, the last one is only to leave, and it moves in all the others.
        assert_eq!(seen.len(), 2 + usize::from(SPLINTER_STEPS) + 1);
        assert_eq!((seen[2], *seen.last().unwrap()), ((600, 50), (560, seen.last().unwrap().1)));
        let heights: Vec<_> = seen.iter().map(|(_, y)| *y).collect();
        assert_eq!(*heights.iter().max().unwrap(), 57);
        assert!(
            heights.iter().all(|y| *y >= Fighter::GROUND) && heights.contains(&Fighter::GROUND)
        );
        // The other way.
        effects.push(Effect::splinter(0, (600, 50), true));
        for _ in 0..10 {
            step(&mut effects, &program, &fighters, 448);
        }
        assert!(effects.placed[0].1.pixel_x() > 600);
    }

    #[test]
    fn a_plank_falls_and_then_blinks() {
        let mut data = vec![0; 0x2_0000];
        // The second one goes to the right and up, from 8 pixels to the right.
        for (list, word) in PLANK_NUMBERS.into_iter().zip([0x100u16, 0x400, 8, 0]) {
            data[list.0 as usize + 2..][..2].copy_from_slice(&word.to_be_bytes());
        }
        let program = Program::new(data);
        let fighters = Fight::new([fighter::TEST; 2], stage::RYU, Rng::POWER_ON).fighters;
        let mut effects = Effects::new(3, true);
        effects.push(Effect::plank(1, (600, 50)));
        assert_eq!(step(&mut effects, &program, &fighters, 448), None);
        let seen: Vec<_> = core::iter::from_fn(|| {
            let seen = step(&mut effects, &program, &fighters, 448).map(|(x, ..)| x);
            (!effects.placed.is_empty()).then_some(seen)
        })
        .collect();
        assert_eq!(seen.len(), 1 + usize::from(PLANK_STEPS + PLANK_BLINKS));
        let last = usize::from(PLANK_STEPS);
        assert_eq!((seen[0], seen[last]), (Some(608), Some(608 + 25)));
        assert_eq!(seen[last + 1..last + 4], [None, Some(608 + 27), None]);
    }

    #[test]
    fn a_piece_blinks_where_something_that_blinked_was() {
        let program = program();
        let fighters = Fight::new([fighter::TEST; 2], stage::BLANKA, Rng::POWER_ON).fighters;
        let seen = |pose, blink| {
            let mut effects = Effects::new(17, true);
            effects.leave_place(STAGE_END);
            effects.blinks.fill(blink);
            effects.push(Effect::piece(pose, &fighters[0]));
            step(&mut effects, &program, &fighters, 448);
            [0; 6].map(|_| step(&mut effects, &program, &fighters, 448).is_some())
        };
        assert_eq!(seen(0, 0), [true; 6]);
        assert_eq!(seen(0, 2), [true, false, true, true, false, true]);
        assert_eq!(seen(2, 2), [true; 6]);
    }

    #[test]
    fn a_place_keeps_the_fractions_of_the_last_one() {
        let mut effects = Effects::new(17, true);
        effects.leave_place(STAGE_END);
        effects.fractions[58] = (0x8000, 0x4000);
        effects.push(Effect::splinter(0, (600, 50), false));
        let (place, one) = effects.iter().next().unwrap();
        assert_eq!((place, one.x, one.y), (58, 600 << 16 | 0x8000, 50 << 16 | 0x4000));
    }
}

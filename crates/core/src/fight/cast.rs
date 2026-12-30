//! What each character does in front of who made *Champion Edition*, for who has not lost any round (`0x2FCE0` there):
//! an attack that breaks something, and then they celebrate.

use super::{
    BALROG, BISON, BLANKA, CHUN_LI, Camera, Character, DHALSIM, Effect, Fighter, GUILE, HONDA, KEN,
    Layer, RYU, SAGAT, VEGA, ZANGIEF,
    cpu::byte,
    effects::{Effects, FIREBALL, Surroundings},
    hit::{self, Anchor},
    word,
};
use crate::{
    DataError,
    animation::Pose,
    boxes::{BoxKind, BoxTable},
    palette::{self, Rgb, SPRITE_PALETTES},
    rng::Rng,
    rom::{Program, Table},
    scene,
    sound::orders::Asked,
    sprite::{Drawn, Placement, Sprite},
    stage,
};
use alloc::vec::Vec;
use core::ops::Range;

/// All of them, by their number.
const CHARACTERS: [Character; 12] =
    [RYU, HONDA, BLANKA, GUILE, KEN, CHUN_LI, ZANGIEF, DHALSIM, BISON, SAGAT, BALROG, VEGA];
/// Where each one is, and the pose while they wait: an entry of their table and a variant.
const COLUMNS: Table = Table::champion(0x2_FD70);
const WAITING: (u16, u8) = (0, 3);
/// The palettes that the bosses bring, and where they go.
const FIRST_BOSS: u8 = 8;
const BOSS_COLORS: Table = Table::champion(0x3_0C34);
const BOSS_PALETTE: usize = 16;

/// How each one celebrates: the entry, and which random numbers give the second variant.
const VICTORIES: [u16; 12] =
    [0x52, 0x4C, 0x4C, 0x50, 0x52, 0x50, 0x4E, 0x4E, 0x40, 0x40, 0x4E, 0x40];
const SECOND_VICTORIES: u32 = 0x5555_5555;
/// Frames before that.
const REST: u8 = 0x2D;
/// What is heard when Sagat does the second one, and how Dhalsim floats in his.
const LAUGH: u16 = 0x4A;
const FLOATING: Table = Table::champion(0x10_F6F4);

/// The speed of Dhalsim in his drill, and the frames of the hits.
const DRILL: Table = Table::champion(0x10_FB20);
const PAUSE: u8 = 14;
/// How near they go to the edges.
const MARGIN: i16 = 0x20;
/// Frames that Balrog waits, by a random number.
const WAITS: Table = Table::champion(0x3_08DA);
/// When the lariat raises dust, and what is heard.
const LARIAT_DUST: u8 = 0x1C;
const LARIAT_SOUND: u16 = 0x3C;
const SLAPS_SOUND: u16 = 0x47;
const LANDS: u16 = 0x2F;

/// Something that starts at once.
#[derive(Debug, Clone, Copy)]
enum Do {
    Show(u16, u8),
    Sound(u16),
    /// The speed, and how much of it is lost in each frame.
    Fly((i16, i16), (i16, i16)),
    /// Looks to the right, or not.
    Face(bool),
    Turn,
    /// Throws the projectile of Ryu or that of Sagat.
    Throw(bool),
    /// Loses the horizontal speed.
    Stop,
    Hover,
    /// Falls again.
    Drop(i16),
    /// It is on the ground, whatever it does next.
    Ground,
    /// Also moves, or shows the next pose.
    Move,
    Step,
}

/// When something ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Until {
    /// After these frames.
    After(u8),
    /// The same, at random.
    AtRandom,
    /// The pose has a mark, or it has none.
    Mark(bool),
    /// It is the last pose.
    Last,
    /// The rest of the marks, or only that of the last one.
    Flag,
    OnlyLast,
    Lands,
    Falls,
    /// Falls below this height.
    Below(i16),
    Wall,
    /// It would go back.
    Back,
}

/// How they move meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moves {
    No,
    /// To the right, in 65536ths of a pixel.
    Right(i32),
    Flying,
    /// It only looks if something has happened before moving.
    FlyingAfter,
    /// Flies over the ground without landing.
    Skims,
    Drill,
}

/// When the pose does not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Still {
    Never,
    Always,
    /// While it has a mark and they fall.
    Marked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Heard {
    Nothing,
    Lariat,
    Slaps,
}

struct Beat {
    until: Until,
    moves: Moves,
    still: Still,
    heard: Heard,
    then: &'static [Do],
}

const fn beat(until: Until, then: &'static [Do]) -> Beat {
    Beat { until, moves: Moves::No, still: Still::Never, heard: Heard::Nothing, then }
}

const fn flying(until: Until, then: &'static [Do]) -> Beat {
    Beat { moves: Moves::Flying, ..beat(until, then) }
}

const fn still(until: Until, then: &'static [Do]) -> Beat {
    Beat { still: Still::Always, ..beat(until, then) }
}

use Do::{Drop, Face, Fly, Ground, Hover, Move, Show, Sound, Step, Stop, Throw, Turn};
use Until::{After, AtRandom, Back, Below, Falls, Flag, Lands, Last, Mark, OnlyLast, Wall};

/// Frames that they wait at first, and the frames in which they crouch after a jump.
const FIRST: Until = After(0x3E);
const CROUCHED: Until = After(7);
const CROUCHES: &[Do] = &[Sound(LANDS), Show(0xA, 0)];

/// What each one does (`0x2FDF0` there).
const ACTS: [&[Beat]; 12] = [
    // The fireball.
    &[
        beat(FIRST, &[Show(0x4C, 0)]),
        beat(Last, &[Throw(false), Sound(0x74)]),
        still(After(0x28), &[]),
    ],
    // The slaps, walking.
    &[
        beat(FIRST, &[Show(0x4E, 1)]),
        beat(Mark(true), &[Step]),
        Beat {
            moves: Moves::Right(0x1_2000),
            heard: Heard::Slaps,
            ..beat(After(0x37), &[Show(0x4E, 4)])
        },
        beat(OnlyLast, &[Step]),
    ],
    // Some steps and a blow.
    &[
        still(FIRST, &[Show(0, 0)]),
        Beat { moves: Moves::Right(0x2_4000), ..beat(After(0x2D), &[Show(0x42, 3)]) },
        beat(Flag, &[Step]),
    ],
    // A jump, a kick turning in the air, and back.
    &[
        beat(FIRST, &[Show(8, 0)]),
        beat(Mark(false), &[Fly((0x380, 0x6C0), (5, 0x48))]),
        flying(Lands, CROUCHES),
        still(CROUCHED, &[Fly((0x180, 0x900), (0, 0x60)), Show(0x4E, 1), Sound(0x2A), Step]),
        beat(Mark(true), &[Step]),
        Beat { still: Still::Marked, ..flying(Lands, &[Sound(LANDS), Step]) },
        beat(Last, &[Show(8, 1)]),
        beat(Mark(false), &[Fly((-0x400, 0x700), (-5, 0x48)), Step]),
        flying(Lands, CROUCHES),
        still(CROUCHED, &[]),
    ],
    // A jump, the rising punch, and back.
    &[
        beat(FIRST, &[Show(8, 0)]),
        beat(Mark(false), &[Fly((0x380, 0x700), (5, 0x50))]),
        flying(Lands, CROUCHES),
        still(CROUCHED, &[Sound(0x6A), Fly((0xB00, 0x900), (0x80, 0x60)), Show(0x4E, 1)]),
        beat(Mark(false), &[Step]),
        Beat { moves: Moves::FlyingAfter, ..beat(Back, &[Stop, Step]) },
        Beat { still: Still::Marked, ..flying(Lands, &[Sound(LANDS), Step]) },
        beat(Last, &[Show(8, 1), Fly((-0x400, 0x700), (-5, 0x48))]),
        beat(Mark(false), &[Step]),
        flying(Lands, CROUCHES),
        still(CROUCHED, &[]),
    ],
    // From one wall to the other.
    &[
        beat(FIRST, &[Show(8, 1)]),
        beat(Mark(false), &[Fly((-0x420, 0xA00), (-5, 0x70))]),
        flying(Wall, &[Sound(LANDS), Face(false), Show(0x4C, 0)]),
        beat(After(6), &[Fly((0x400, 0x600), (5, 0x48)), Turn, Show(0x4E, 0)]),
        flying(Below(0x88), &[Show(0x4A, 6), Sound(0x26), Step]),
        flying(Lands, CROUCHES),
        still(After(1), &[Show(8, 0)]),
        beat(Mark(false), &[Fly((0x420, 0xA00), (5, 0x70))]),
        flying(Wall, &[Sound(LANDS), Face(true), Show(0x4C, 0)]),
        still(After(6), &[Fly((-0x400, 0x600), (-5, 0x48)), Turn, Show(0x4E, 0)]),
        flying(Lands, &[Face(true), Sound(LANDS), Show(0xA, 0)]),
        still(CROUCHED, &[]),
    ],
    // The lariat.
    &[
        beat(FIRST, &[Show(0x40, 8), Sound(SLAPS_SOUND)]),
        Beat {
            moves: Moves::Right(0x1_8000),
            heard: Heard::Lariat,
            ..beat(After(0x46), &[Show(WAITING.0, WAITING.1)])
        },
    ],
    // A jump and the drill.
    &[
        beat(FIRST, &[Show(8, 2)]),
        beat(Mark(false), &[Fly((0, 0x600), (0, 0x30)), Step]),
        flying(Falls, &[Show(0x4A, 6)]),
        Beat { moves: Moves::Drill, ..beat(Lands, CROUCHES) },
        still(CROUCHED, &[]),
    ],
    // The crusher, and back.
    &[
        beat(FIRST, &[Show(0x52, 0)]),
        beat(Last, &[Fly((0x900, 0x400), (0, 0xC0)), Show(0x52, 1)]),
        Beat { moves: Moves::FlyingAfter, ..still(Falls, &[Hover, Show(0x52, 2)]) },
        Beat { moves: Moves::FlyingAfter, ..beat(After(0x10), &[Drop(0xC0), Show(0x52, 1)]) },
        Beat { moves: Moves::FlyingAfter, ..still(Lands, &[Step]) },
        beat(Last, &[Show(8, 1), Fly((-0x500, 0x900), (-5, 0x60)), Step]),
        beat(Mark(false), &[]),
        flying(Lands, CROUCHES),
        still(CROUCHED, &[]),
    ],
    // The low tiger.
    &[
        beat(FIRST, &[Show(0x4A, 1)]),
        beat(Last, &[Throw(true), Sound(0x76)]),
        still(After(0x28), &[]),
    ],
    // A rush.
    &[
        beat(FIRST, &[Show(0x48, 0)]),
        beat(Mark(true), &[]),
        still(AtRandom, &[Fly((0xA00, 0), (0x60, 0)), Sound(0x27), Step]),
        Beat { moves: Moves::FlyingAfter, ..beat(Last, &[]) },
    ],
    // Rolls.
    &[
        beat(FIRST, &[Fly((0x500, 0x800), (0, 0x100)), Show(0x52, 2)]),
        beat(Mark(false), &[Sound(0x27), Step]),
        Beat { moves: Moves::Skims, ..beat(Mark(true), &[Ground, Move, Ground, Step]) },
        beat(Flag, &[Step]),
    ],
];

/// The projectiles: their poses, boxes, speed, where they start and the palette (`0x30E4A` there).
struct Shot {
    poses: Table,
    boxes: Table,
    speed: i16,
    start: (i16, i16),
    palette: Option<u16>,
}

const FIREBALL_SHOT: Shot = Shot {
    poses: Table::champion(0x3_0F4E),
    boxes: Table::champion(0x3_1004),
    speed: 0x400,
    start: (0x50, 0x38),
    palette: Some(0xF),
};
const TIGER_SHOT: Shot = Shot {
    poses: Table::champion(0x3_107C),
    boxes: Table::champion(0x3_1120),
    speed: 0x500,
    start: (0x68, 0x26),
    palette: None,
};

struct Flying {
    shot: &'static Shot,
    place: u8,
    at: (i32, i32),
    pose: Pose,
    timer: u16,
    is_new: bool,
    /// Frames since it touched something.
    ends: Option<u8>,
}

/// What they break (`0x37166` there): a barrel or a crate.
struct Target {
    /// Its poses, or those once it is broken, if something stays there.
    whole: Table,
    broken: Option<Table>,
    boxes: Table,
    colors: Table,
    sound: u16,
}

const BARREL: Target = Target {
    whole: Table::champion(0x3_740A),
    broken: None,
    boxes: Table::champion(0x3_75A6),
    colors: Table::champion(0x3_71EE),
    sound: 0x33,
};
const CRATE: Target = Target {
    whole: Table::champion(0x3_7484),
    broken: Some(Table::champion(0x3_74E6)),
    boxes: Table::champion(0x3_75BA),
    colors: Table::champion(0x3_732A),
    sound: 0x32,
};
/// The look of the barrels, by a random number.
const LOOKS: Table = Table::champion(0x3_71DE);
const TARGET_AT: (i16, i16) = (0x120, 0x28);
/// Its palette.
pub(crate) const TARGET_PALETTE: usize = 30;
/// The pieces of a crate, by a random number, and where they start.
const PIECES: usize = 20;
const PIECE_KINDS: Table = Table::champion(0x3_73E0);
const PIECES_HEIGHT: i16 = 0x2D;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// The number of the beat, and the frames that it has lasted.
    Acts(usize, u8),
    /// Frames until they celebrate.
    Rests(u8),
    Celebrates {
        second: bool,
        frames: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    New,
    Whole,
    Hit(u8),
    Broken,
}

/// One of them in front of what they break.
pub(crate) struct Act {
    /// The second one is not there.
    fighters: [Fighter; 2],
    velocity: (i16, i16),
    pull: (i16, i16),
    phase: Phase,
    /// The one before the first frame, and the one of the first frame.
    starts: u8,
    /// Frames that the hit stops them.
    pause: u8,
    /// See [`Until::AtRandom`].
    wait: u8,
    /// They have celebrated.
    is_over: bool,
    flying: Option<Flying>,
    target: &'static Target,
    fate: Fate,
    is_open: bool,
    look: Pose,
    look_time: u16,
    effects: Effects,
    camera: Camera,
}

impl Act {
    pub fn new(program: &Program, character: u8) -> Result<Self, DataError> {
        let own = CHARACTERS[usize::from(character) % CHARACTERS.len()];
        let x = word(program, program.at(COLUMNS) + 4 * u32::from(own.index))? as i16;
        let mut other = Fighter::ready(RYU, 0, false);
        other.absent = true;
        let mut effects = Effects::empty();
        // Its own place, that of the shadow of the portrait and that of the name.
        for _ in 0..3 {
            effects.take_place();
        }
        let target = if character.is_multiple_of(2) { &BARREL } else { &CRATE };
        Ok(Self {
            fighters: [Fighter::ready(own, x, true), other],
            velocity: (0, 0),
            pull: (0, 0),
            phase: Phase::Acts(0, 0),
            starts: 3,
            pause: 0,
            wait: 0,
            is_over: false,
            flying: None,
            target,
            fate: Fate::New,
            is_open: false,
            look: Pose::default(),
            look_time: 0,
            effects,
            camera: Camera { x: 0, y: 0, x_range: (0, 0), y_range: (0, 0), wide: None },
        })
    }

    /// The palettes that they need.
    pub fn dress(
        &self,
        program: &Program,
        colors: &mut [[Rgb; 16]; SPRITE_PALETTES],
    ) -> Result<(), DataError> {
        colors[TARGET_PALETTE] = palette::read(program, program.at(self.target.colors))?;
        let index = self.fighters[0].character.index;
        if let Some(boss) = index.checked_sub(FIRST_BOSS) {
            let first = stage::entry(program, program.at(BOSS_COLORS), boss)?;
            let count = usize::from(word(program, first)?);
            let own = colors[BOSS_PALETTE..].iter_mut().take(count);
            for (color, address) in own.zip((first + 2..).step_by(32)) {
                *color = palette::read(program, address)?;
            }
        }
        Ok(())
    }

    /// The names can come.
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// The names can go away.
    pub fn is_over(&self) -> bool {
        self.is_over
    }

    pub fn step(
        &mut self,
        program: &Program,
        clock: u8,
        rng: &mut Rng,
        sounds: &mut Asked,
    ) -> Result<(), DataError> {
        // What comes from this one is not there until the next frame.
        let shot = self.flying.as_ref().map(|one| one.place);
        if let Some(place) = shot {
            self.step_effects(program, 0..place, clock, (rng, sounds))?;
            self.fly(program)?;
        }
        let first = shot.map_or(0, |place| place + 1);
        self.step_effects(program, first..u8::MAX, clock, (rng, sounds))?;
        self.act(program, clock, rng, sounds)?;
        self.step_target(program, rng, sounds)
    }

    fn step_effects(
        &mut self,
        program: &Program,
        places: Range<u8>,
        clock: u8,
        random: (&mut Rng, &mut Asked),
    ) -> Result<(), DataError> {
        let (fighters, camera) = (&self.fighters, &self.camera);
        let (shaking, in_bath) = (false, false);
        let cheering = false;
        let around = Surroundings {
            program,
            fighters,
            camera,
            clock,
            shaking,
            cheering,
            is_over: false,
            in_bath,
        };
        self.effects.step(places, &around, random)
    }

    fn act(
        &mut self,
        program: &Program,
        clock: u8,
        rng: &mut Rng,
        sounds: &mut Asked,
    ) -> Result<(), DataError> {
        if self.starts > 0 {
            self.starts -= 1;
            if self.starts == 1 {
                self.fighters[0].show_entry(program, WAITING.0, WAITING.1)?;
                if self.fighters[0].character == HONDA {
                    self.effects.push(Effect::trail(0).in_front());
                }
            }
            return Ok(());
        }
        self.fighters[0].hitstop = self.pause;
        if self.pause > 0 {
            self.pause -= 1;
            return Ok(());
        }
        let Phase::Acts(number, frames) = self.phase else {
            return self.celebrate(program, rng, sounds);
        };
        let index = usize::from(self.fighters[0].character.index);
        let beat = &ACTS[index][number];
        self.phase = Phase::Acts(number, frames + 1);
        let looks_first = !matches!(beat.moves, Moves::Flying | Moves::Drill);
        let mut is_met = looks_first && self.meets(beat, frames + 1);
        if !is_met {
            self.go(program, beat.moves)?;
            is_met = !looks_first && self.meets(beat, frames + 1);
        }
        if is_met {
            self.phase = if number + 1 < ACTS[index].len() {
                Phase::Acts(number + 1, 0)
            } else {
                Phase::Rests(0)
            };
            if number == 0 && index == usize::from(BALROG.index) {
                self.wait = byte(program, program.at(WAITS) + u32::from(rng.next() % 32))?;
            }
            for one in beat.then {
                self.start(*one, program, sounds)?;
            }
            return Ok(());
        }
        match beat.heard {
            Heard::Nothing => {}
            Heard::Lariat => {
                if frames + 1 == LARIAT_DUST {
                    self.effects.push(Effect::turn_dust(program, &self.fighters[0]));
                }
                if clock.is_multiple_of(16) {
                    sounds.push(LARIAT_SOUND);
                }
            }
            Heard::Slaps => {
                self.fighters[0].numbered.slides = Some(true);
                if self.fighters[0].animation_ended() {
                    sounds.push(SLAPS_SOUND);
                }
            }
        }
        let is_marked = self.fighters[0].pose_mark() != 0 && self.velocity.1 < 0;
        if beat.still == Still::Never || beat.still == Still::Marked && !is_marked {
            self.fighters[0].advance_pose(program)?;
        }
        Ok(())
    }

    /// Whether a beat ends. Landing, it also stays on the ground.
    fn meets(&mut self, beat: &Beat, frames: u8) -> bool {
        let fighter = &mut self.fighters[0];
        match beat.until {
            Until::After(all) => frames == all,
            Until::AtRandom => frames >= self.wait,
            Until::Mark(is_set) => (fighter.pose_mark() != 0) == is_set,
            Until::Last => fighter.animation_ended(),
            Until::Flag if fighter.character == BLANKA => fighter.pose.flags != 0,
            Until::Flag => fighter.pose.flags >> 8 != 0,
            Until::OnlyLast => fighter.pose.flags >> 8 == 0x80,
            Until::Falls => self.velocity.1 < 0,
            Until::Below(height) => self.velocity.1 < 0 && fighter.pixel_y() < height,
            Until::Back => self.velocity.0 < 0,
            Until::Lands => {
                let falls = beat.moves != Moves::Flying || self.velocity.1 < 0;
                falls && self.lands()
            }
            Until::Wall => {
                let end = 0x180 - MARGIN;
                let is_there = !(MARGIN + 1..end).contains(&fighter.pixel_x());
                let x = fighter.pixel_x().clamp(MARGIN, end);
                fighter.x = i32::from(x) << 16 | fighter.x & 0xFFFF;
                is_there
            }
        }
    }

    fn lands(&mut self) -> bool {
        let lands = self.fighters[0].pixel_y() < Fighter::GROUND;
        if lands {
            self.fighters[0].set_pixel_y(Fighter::GROUND);
        }
        lands
    }

    fn go(&mut self, program: &Program, moves: Moves) -> Result<(), DataError> {
        let fighter = &mut self.fighters[0];
        match moves {
            Moves::No => {}
            Moves::Right(speed) => fighter.x += speed,
            Moves::Drill => {
                fighter.x += i32::from(word(program, program.at(DRILL))? as i16) << 8;
                fighter.y += i32::from(word(program, program.at(DRILL) + 2)? as i16) << 8;
            }
            Moves::Flying | Moves::FlyingAfter | Moves::Skims => {
                self.velocity.0 -= self.pull.0;
                self.velocity.1 -= self.pull.1;
                fighter.x += i32::from(self.velocity.0) << 8;
                fighter.y += i32::from(self.velocity.1) << 8;
                if moves == Moves::Skims {
                    self.lands();
                }
            }
        }
        Ok(())
    }

    fn start(&mut self, what: Do, program: &Program, sounds: &mut Asked) -> Result<(), DataError> {
        let fighter = &mut self.fighters[0];
        match what {
            Do::Show(entry, variant) => {
                fighter.show_entry(program, entry, variant)?;
            }
            Do::Sound(sound) => sounds.push(sound),
            Do::Fly(velocity, pull) => (self.velocity, self.pull) = (velocity, pull),
            Do::Face(right) => fighter.faces_right = right,
            Do::Turn => fighter.faces_right = !fighter.faces_right,
            Do::Throw(is_tiger) => {
                let at = (fighter.x, fighter.y);
                let shot = if is_tiger { &TIGER_SHOT } else { &FIREBALL_SHOT };
                self.flying = self.effects.take_place().map(|place| Flying {
                    shot,
                    place,
                    at,
                    pose: Pose::default(),
                    timer: 0,
                    is_new: true,
                    ends: None,
                });
            }
            Do::Stop => (self.velocity.0, self.pull.0) = (0, 0),
            Do::Hover => (self.velocity.1, self.pull.1) = (0, 0),
            Do::Drop(pull) => self.pull.1 = pull,
            Do::Ground => fighter.set_pixel_y(Fighter::GROUND),
            Do::Move => self.go(program, Moves::Skims)?,
            Do::Step => fighter.advance_pose(program)?,
        }
        Ok(())
    }

    /// `0x309FA` there.
    fn celebrate(
        &mut self,
        program: &Program,
        rng: &mut Rng,
        sounds: &mut Asked,
    ) -> Result<(), DataError> {
        let fighter = &mut self.fighters[0];
        let index = fighter.character.index;
        match &mut self.phase {
            Phase::Acts(..) => {}
            Phase::Rests(0) => {
                self.phase = Phase::Rests(1);
                fighter.show_entry(program, WAITING.0, WAITING.1)?;
            }
            Phase::Rests(REST) => {
                let second = SECOND_VICTORIES >> (rng.next() % 32) & 1 != 0;
                self.phase = Phase::Celebrates { second, frames: 0 };
                fighter.show_entry(program, VICTORIES[usize::from(index)], second.into())?;
            }
            Phase::Rests(frames) => {
                *frames += 1;
                fighter.advance_pose(program)?;
            }
            Phase::Celebrates { second, frames } => {
                self.is_over |= fighter.animation_ended();
                let (second, mark) = (*second, fighter.pose_mark());
                match fighter.character {
                    HONDA | BLANKA | GUILE | ZANGIEF | VEGA if mark != 0 => {
                        sounds.push(mark.into());
                    }
                    CHUN_LI if (1..0x80).contains(&mark) => sounds.push(mark.into()),
                    DHALSIM if !second => fighter.faces_right ^= mark != 0,
                    DHALSIM if fighter.pose.flags >> 8 != 0 => {
                        let at = program.at(FLOATING) + 4 * u32::from(*frames % 32);
                        fighter.y += i32::from(word(program, at)? as i16) << 8;
                        *frames = (*frames + 1) % 32;
                    }
                    SAGAT if second && *frames == 0 => {
                        *frames = 1;
                        sounds.push(LAUGH);
                    }
                    // His gloves fall.
                    BALROG if !second && *frames == 0 && mark != 0 => {
                        *frames = 1;
                        for right in [true, false] {
                            self.effects.push(Effect::glove(right, fighter));
                        }
                    }
                    _ => {}
                }
                fighter.advance_pose(program)?;
            }
        }
        Ok(())
    }

    fn fly(&mut self, program: &Program) -> Result<(), DataError> {
        let Some(one) = &mut self.flying else { return Ok(()) };
        if core::mem::take(&mut one.is_new) {
            one.at.0 += i32::from(one.shot.start.0) << 16;
            one.at.1 += i32::from(one.shot.start.1) << 16;
            one.pose = Pose::read(program, program.at(one.shot.poses))?;
            one.timer = one.pose.duration;
            return Ok(());
        }
        match &mut one.ends {
            None => {
                one.at.0 += i32::from(one.shot.speed) << 8;
                one.timer = one.timer.wrapping_sub(1);
                if one.timer == 0 {
                    one.pose = Pose::read(program, one.pose.next(program)?)?;
                    one.timer = one.pose.duration;
                }
            }
            Some(0) => {
                one.ends = Some(1);
                let at = one.position();
                self.effects.push(Effect::spark(FIREBALL, 0, at, true));
            }
            Some(_) => {
                self.effects.leave_place(one.place);
                self.flying = None;
            }
        }
        Ok(())
    }

    fn step_target(
        &mut self,
        program: &Program,
        rng: &mut Rng,
        sounds: &mut Asked,
    ) -> Result<(), DataError> {
        match self.fate {
            Fate::New => {
                self.fate = Fate::Whole;
                let whole = program.at(self.target.whole);
                self.look = Pose::read(program, whole)?;
                if self.target.broken.is_none() {
                    let look = byte(program, program.at(LOOKS) + u32::from(rng.next() % 16))?;
                    self.look = Pose::read(program, stage::entry(program, whole, look)?)?;
                }
            }
            Fate::Whole => {
                self.hit_target(program, sounds)?;
                // From a crate the names come before it breaks. They take a place.
                if self.fate != Fate::Whole && self.target.broken.is_some() {
                    self.effects.take_place();
                    self.is_open = true;
                }
            }
            Fate::Hit(0) => {
                self.fate = Fate::Broken;
                if !self.is_open {
                    self.effects.take_place();
                    self.is_open = true;
                }
                sounds.push(self.target.sound);
                if let Some(broken) = self.target.broken {
                    for _ in 0..PIECES {
                        let kind =
                            byte(program, program.at(PIECE_KINDS) + u32::from(rng.next() % 16))?;
                        let at = (TARGET_AT.0, TARGET_AT.1 + PIECES_HEIGHT);
                        self.effects.push(
                            Effect::splinter(kind, at, false).with_palette(TARGET_PALETTE as u16),
                        );
                    }
                    self.look = Pose::read(program, program.at(broken))?;
                    self.look_time = self.look.duration;
                } else {
                    for number in 0..2 {
                        let piece = Effect::large_splinter(number, TARGET_AT, true);
                        self.effects.push(piece.with_palette(TARGET_PALETTE as u16));
                    }
                }
            }
            Fate::Hit(left) => self.fate = Fate::Hit(left - 1),
            Fate::Broken => {
                if self.target.broken.is_some() {
                    self.look_time -= 1;
                    if self.look_time == 0 {
                        self.look = Pose::read(program, self.look.next(program)?)?;
                        self.look_time = self.look.duration;
                    }
                }
            }
        }
        Ok(())
    }

    /// `0x375DA` there.
    fn hit_target(&mut self, program: &Program, sounds: &mut Asked) -> Result<(), DataError> {
        let fighter = &self.fighters[0];
        // Once something has been thrown, only that can hit.
        let (boxes, pose, from) = match &self.flying {
            Some(one) if one.is_new => return Ok(()),
            Some(one) => {
                let (x, y) = one.position();
                let from = Anchor { x, y, faces_right: true };
                (BoxTable::at(program.at(one.shot.boxes)), &one.pose, from)
            }
            None => (fighter.boxes(program)?, &fighter.pose, fighter.anchor()),
        };
        let Some((attack, effect)) = hit::attack_of(program, boxes, pose)? else {
            return Ok(());
        };
        let index = self.look.boxes[BoxKind::Push as usize];
        let own = BoxTable::at(program.at(self.target.boxes));
        let Some(own) = own.get(program, BoxKind::Push, index)? else { return Ok(()) };
        let here = Anchor { x: TARGET_AT.0, y: TARGET_AT.1, faces_right: true };
        if hit::overlap((from, attack), (here, own)).is_none() {
            return Ok(());
        }
        let between = hit::between((from, attack), (here, own));
        self.fate = Fate::Hit(PAUSE);
        sounds.push(effect.sound.into());
        if let Some(one) = &mut self.flying {
            one.ends = Some(0);
            return Ok(());
        }
        let to_right = fighter.faces_right;
        self.pause = PAUSE;
        self.effects.push(Effect::spark(effect.strength, 0, between, to_right));
        if fighter.character == VEGA && effect.claw {
            self.effects.push(Effect::scratch(between, 0, to_right));
        }
        Ok(())
    }

    /// What is seen, from front to back.
    pub fn draw(&self, program: &Program) -> Result<Vec<Drawn>, DataError> {
        let mut list = Vec::new();
        self.draw_effects(program, false, &mut list)?;
        if let Some(one) = self.flying.as_ref().filter(|one| !one.is_new && one.ends != Some(1)) {
            let sprite = Sprite::read(program, one.pose.sprite)?;
            let placement = Placement {
                flip: 1,
                palette: one.shot.palette,
                ..Placement::screen(one.position(), (0, 0))
            };
            list.push(sprite.draw(&one.pose, &placement));
        }
        if self.starts == 0 {
            let view = ((0, 0), false);
            scene::draw_claw(program, (&self.fighters[0], None), view, &mut list)?;
            scene::draw_fighter(program, (&self.fighters[0], None), view, &mut list)?;
        }
        if self.starts == 0 && (self.fate != Fate::Broken || self.target.broken.is_some()) {
            let sprite = Sprite::read(program, self.look.sprite)?;
            let placement = Placement { flip: 1, ..Placement::screen(TARGET_AT, (0, 0)) };
            list.push(sprite.draw(&self.look, &placement));
        }
        self.draw_effects(program, true, &mut list)?;
        Ok(list)
    }

    fn draw_effects(
        &self,
        program: &Program,
        behind: bool,
        list: &mut Vec<Drawn>,
    ) -> Result<(), DataError> {
        let seen = self.effects.iter().rev();
        for (_, effect) in seen.filter(|(_, one)| (one.layer() == Layer::Stage) == behind) {
            let at = (effect.pixel_x(), effect.pixel_y());
            scene::draw_effect(program, (effect, effect.palette()), at, ((0, 0), false), list)?;
        }
        Ok(())
    }
}

impl Flying {
    fn position(&self) -> (i16, i16) {
        ((self.at.0 >> 16) as i16, (self.at.1 >> 16) as i16)
    }
}

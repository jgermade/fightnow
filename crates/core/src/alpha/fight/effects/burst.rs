//! What covers the stage after a last blow with a super combo (`0x81146`): rays that change their colors, and what flies over them.

use super::{Animation, Effect, Kind, Random};
use crate::{
    DataError,
    alpha::{
        character::{byte, word},
        sound::orders,
    },
    rom::Memory,
    sound::second::Order,
};
use alloc::vec::Vec;

/// One of them, or of what comes with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Burst {
    /// Which one (`$3`).
    number: u8,
    /// Who has won looks to the right (`$3C`).
    way: bool,
    /// How they have won, or how fast it goes (`$31`).
    option: u8,
    speed: [i32; 2],
    left: i8,
    /// The next one that comes with it.
    next: u8,
    /// The colors that it has now.
    hue: Animation,
}

/// The one of the winner of everything.
const CROWNS: u8 = 7;
/// Another one, with letters that come one by one.
const LETTERS: u8 = 8;
/// The first one of those that fly.
const FLIES: u8 = 0x12;

/// A new one.
pub(in crate::alpha) fn burst(number: u8, way: bool, option: u8) -> Effect {
    /// Its palette, and that of all that comes with it.
    const PALETTE: u8 = 0x1E;
    let burst =
        Burst { number, way, option, speed: [0; 2], left: 0, next: 0, hue: Animation::default() };
    Effect {
        x: 0,
        y: 0,
        turns: [false; 2],
        row: 6,
        layer: None,
        palette: Some(super::Paint::Only(PALETTE)),
        ..Effect::plain(Kind::Burst(burst))
    }
}

/// Which one is seen for each way to win (`0x24016`).
pub(in crate::alpha) fn option_of(program: &Memory, victory: u8) -> Result<u8, DataError> {
    byte(program, Memory::encrypted(0x2_4016) + u32::from(victory & 0xF))
}

/// Where the third layer is seen meanwhile (`0x17FCE`).
pub(in crate::alpha) fn place(program: &Memory, number: u8) -> Result<[i16; 2], DataError> {
    const PLACES: u32 = Memory::encrypted(0x1_7FD0);
    let at = PLACES + 4 * u32::from(number);
    Ok([word(program, at)? as i16, word(program, at + 2)? as i16])
}

impl Burst {
    pub(super) fn start(
        &mut self,
        effect: &mut Effect,
        program: &Memory,
        random: &mut Random,
    ) -> Result<(), DataError> {
        const PICTURES: u32 = 0x2F_40CE;
        const SHOWS: u32 = Memory::encrypted(0x8_11D2);
        const PLACES: u32 = Memory::encrypted(0x8_11EA);
        const COLORS: u32 = 0x8_1522;
        const WHICH: u32 = Memory::encrypted(0x8_14BA);
        const BY_SIDE: u32 = WHICH + 0x18;
        const FIRST_ALONE: u8 = 8;
        const STEPS: i8 = 0x30;
        let number = u32::from(self.number);
        let which = byte(program, WHICH + number)?;
        if which < 0x80 {
            let which = if which < FIRST_ALONE {
                let by_side = BY_SIDE + 2 * u32::from(which) + u32::from(self.way);
                byte(program, by_side)? + self.option
            } else {
                which
            };
            self.hue = Animation::of(program, COLORS, which)?;
        }
        let mut show = byte(program, SHOWS + number)?;
        let at = PLACES + 4 * number;
        let [mut x, mut y] = [word(program, at)? as i16, word(program, at + 2)? as i16];
        if self.number >= FLIES {
            // The ones that are farther are also slower.
            let fast = |speed: i32| speed << self.option;
            let turn = |one: i16| if self.way { -one } else { one };
            let by_way = |one: i32| if self.way { -one } else { one };
            let more = i16::from(random.roll());
            match self.number - FLIES {
                kind @ 0..=1 => {
                    let (rise, from): (_, i16) =
                        if kind == 0 { (0x4_8000, -0x80) } else { (-0x4_8000, 0x80) };
                    self.speed = [by_way(fast(0x9_0000)), by_way(fast(rise))];
                    x += turn(-0x100);
                    y = more + turn(from);
                    effect.turns[0] = kind == 1;
                }
                kind @ 2..=3 => {
                    self.speed = [0, fast(if kind == 2 { -0x6_0000 } else { 0x6_0000 })];
                    x += more;
                }
                _ => {
                    self.speed = [by_way(fast(0x9_0000)), 0];
                    x += turn(-0x100);
                    y += more & 0x7F;
                }
            }
            show += self.option;
            self.left = STEPS;
        }
        [effect.x, effect.y] = [x, y].map(|one| i32::from(one) << 16);
        effect.animation = Animation::of(program, PICTURES, show)?;
        effect.is_seen = true;
        effect.kind = Kind::Burst(*self);
        Ok(())
    }

    /// Goes on for a step, and says whether it is still there.
    pub(super) fn step(
        &mut self,
        effect: &mut Effect,
        program: &Memory,
        pictures: u8,
        random: &mut Random,
        more: &mut Vec<Effect>,
    ) -> Result<bool, DataError> {
        /// Which ones come with it, after how many steps each one (`0x812E2`).
        const LATER: u32 = Memory::encrypted(0x8_12E2);
        const DONE: u8 = 0xFF;
        if self.number >= FLIES {
            self.left -= 1;
            if self.left < 0 {
                return Ok(false);
            }
            effect.x = effect.x.wrapping_add(self.speed[0]);
            effect.y = effect.y.wrapping_add(self.speed[1]);
        } else if self.number > LETTERS + 3 {
            effect.animation.step(program)?;
        } else {
            match self.number {
                1..=5 => self.spawn(program, pictures, random, more)?,
                LETTERS if self.next != DONE => {
                    self.left -= 1;
                    if self.left < 0 {
                        let at = LATER + u32::from(self.next);
                        self.left = byte(program, at)? as i8;
                        let which = byte(program, at + 1)?;
                        self.next = if which < 0x80 { self.next + 2 } else { DONE };
                        if which < 0x80 {
                            more.push(burst(which, false, 0));
                        }
                    }
                }
                _ => {}
            }
            effect.is_seen = matches!(self.number, CROWNS | LETTERS);
            self.hue.step(program)?;
        }
        effect.kind = Kind::Burst(*self);
        Ok(true)
    }

    /// Something flies over it (`0x81322`).
    fn spawn(
        self,
        program: &Memory,
        pictures: u8,
        random: &mut Random,
        more: &mut Vec<Effect>,
    ) -> Result<(), DataError> {
        const SPEEDS: u32 = Memory::encrypted(0x8_1374);
        const OFTEN: u8 = 2;
        const FIRST: u8 = 0x11;
        let [every, from]: [u8; 2] = if self.option == OFTEN { [0xF, 0] } else { [7, 8] };
        if self.option == 0 || pictures & every != 0 {
            return Ok(());
        }
        let which = u32::from(from + (random.roll() & 7));
        more.push(burst(FIRST + self.number, self.way, byte(program, SPEEDS + which)?));
        Ok(())
    }

    /// The list of its colors, if it is the one that has them.
    pub(super) fn colors(&self, program: &Memory) -> Result<Option<u32>, DataError> {
        if self.number > LETTERS + 3 { Ok(None) } else { self.hue.content(program).map(Some) }
    }
}

/// The same over a screen that has no fight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::alpha) struct Rays {
    burst: Burst,
    effect: Effect,
}

impl Rays {
    /// Those with a picture.
    pub const CROWNS: u8 = CROWNS;

    /// Some that nothing goes with.
    pub fn new(program: &Memory, number: u8, way: bool, option: u8) -> Result<Self, DataError> {
        let mut effect = burst(number, way, option);
        let mut burst = Burst {
            number,
            way,
            option,
            speed: [0; 2],
            left: 0,
            next: 0,
            hue: Animation::default(),
        };
        burst.start(&mut effect, program, &mut Random(0))?;
        Ok(Self { burst, effect })
    }

    /// Which ones they are.
    pub fn number(&self) -> u8 {
        self.burst.number
    }

    /// What is heard when they start.
    pub fn sound(&self) -> Order {
        const CROWNED: u16 = 0xE2;
        if self.burst.number == CROWNS {
            Order { sounds: [0, CROWNED], ..orders::FINISH }
        } else {
            orders::FINISH
        }
    }

    /// Goes on for a step.
    pub fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        self.burst.step(&mut self.effect, program, 1, &mut Random(0), &mut Vec::new())?;
        Ok(())
    }

    /// The list of their colors.
    pub fn colors(&self, program: &Memory) -> Result<u32, DataError> {
        self.burst.hue.content(program)
    }

    /// The picture over them, if they have one, and where it is.
    pub fn picture(&self) -> Option<(Animation, [i16; 2])> {
        let Effect { x, y, animation, .. } = self.effect;
        self.effect.is_seen.then_some((animation, [x, y].map(|at| (at >> 16) as i16)))
    }
}

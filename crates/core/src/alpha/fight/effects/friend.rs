//! Who comes with one of the players when they are going to talk (`0xA51F6`): somebody they hold, or who goes away when the
//! round starts.

use super::place_at;
use super::{Around, Effect, FRACTION, Kind, prop};
use crate::{
    DataError,
    alpha::{
        character::{Frame, byte, long, word},
        fight::{FLOOR, Player, player::Animation},
        scene::Paint,
    },
    rom::Memory,
};
use alloc::vec::Vec;

const KEN: u8 = 1;
const BISON: u8 = 10;
const ZANGIEF: u8 = 16;

/// The animations of each character.
const LISTS: u32 = 0xD_D412;
/// How each one is held: for each frame of who does it, where the other one is, how they look, and their own frame.
const HELD: u32 = 0x11_9582;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Friend {
    who: u8,
    pub look: Animation,
    part: u8,
    count: u8,
    /// The column where they were.
    from: i32,
    /// Forward and up, and how much faster each time.
    speed: [i32; 2],
    faster: [i32; 2],
}

/// The one of a player.
pub(in crate::alpha::fight) fn friend(by: &Player, who: u8) -> Effect {
    let friend = Friend {
        who,
        look: by.animation,
        part: 0,
        count: 0,
        from: 0,
        speed: [0; 2],
        faster: [0; 2],
    };
    Effect::new(Kind::Friend(friend), by)
}

impl Friend {
    /// One of their usual animations, or of their own ones.
    fn show(self, program: &Memory, is_own: bool, index: u8) -> Result<Animation, DataError> {
        let list = long(program, LISTS + 4 * u32::from(self.who))? + if is_own { 4 } else { 0 };
        let list = long(program, list)?;
        let offset = word(program, list + 2 * u32::from(index))? as i16;
        let first = list.wrapping_add_signed(offset.into());
        Ok(Animation::new(Frame::read(program, first)?))
    }

    pub(super) fn start(
        mut self,
        effect: &mut Effect,
        program: &Memory,
        around: &Around<'_>,
        more: &mut Vec<Effect>,
    ) -> Result<(), DataError> {
        const COLORS: u8 = 5;
        const OVER_FLOOR: i32 = 0x20 << 16;
        let owner = &around.players[usize::from(effect.side)];
        effect.turns = [owner.looks_right, false];
        effect.whose = Some(self.who);
        // Their colors are the second ones of the player.
        effect.palette = Some(Paint::Further(COLORS * effect.side + 1));
        effect.is_seen = true;
        effect.row = 4;
        place_at(&mut effect.y, FLOOR);
        // So far from the edge of the view.
        let place = |away: i16| {
            let away = if owner.looks_right { away } else { 0x180 - away };
            i32::from(around.view.column(away)) << 16
        };
        match self.who {
            KEN => {
                effect.row = 2;
                effect.x = owner.x;
                self.look = self.held(program, 0)?;
            }
            BISON => {
                place_at(&mut effect.x, place(0x30));
                effect.y += OVER_FLOOR;
                (self.speed, self.faster) = ([0, -0x8000], [0, 0x400]);
                self.count = 0x40;
                self.look = self.show(program, false, 0x22)?;
            }
            ZANGIEF => {
                place_at(&mut effect.x, place(0x28));
                self.look = self.show(program, false, 0)?;
            }
            _ => {
                place_at(&mut effect.x, place(0x30));
                self.look = self.show(program, false, 0)?;
            }
        }
        more.push(Effect {
            kind: prop::petal(self.who),
            is_new: true,
            whose: None,
            palette: None,
            ..effect.clone()
        });
        effect.kind = Kind::Friend(self);
        Ok(())
    }

    /// How they are while somebody holds them.
    fn held(self, program: &Memory, frame: u16) -> Result<Animation, DataError> {
        const USUAL: u16 = 0x140;
        let first = self.show(program, true, 0)?.frame.address;
        let frame = if frame == 0 { USUAL } else { frame };
        let frame = first.wrapping_add_signed((frame as i16).into());
        Ok(Animation::new(Frame::read(program, frame)?))
    }

    /// Goes on for a step, and says whether they are still there.
    pub(super) fn step(
        mut self,
        effect: &mut Effect,
        program: &Memory,
        around: &Around<'_>,
    ) -> Result<bool, DataError> {
        const FRAME: u32 = 0x10;
        /// The part in which they are going away, and then nothing else changes.
        const LEAVES: u8 = 10;
        let owner = &around.players[usize::from(effect.side)];
        let has_started = !owner.will_talk;
        let has_ended = self.look.is_over();
        let mut is_still = false;
        match (self.who, self.part) {
            (KEN, 0) if owner.animation.frame.mark == 0 => {
                (effect.x, effect.y) = (owner.x, FLOOR | effect.y & FRACTION);
                effect.turns[0] = !owner.looks_right;
                is_still = true;
                let number = byte(program, owner.animation.frame.address + FRAME)?;
                let mut frame = 0;
                if number != 0 {
                    let own = HELD + u32::from(word(program, HELD)?) + 8 * u32::from(number);
                    let [x, y, way] = [0, 2, 4].map(|at| word(program, own + at));
                    let [x, y] = [x? as i16, y? as i16].map(|at| i32::from(at) << 16);
                    let way = way?;
                    effect.x += if owner.looks_right { -x } else { x };
                    effect.y += y;
                    effect.row = if way >> 15 == 0 { 2 } else { 4 };
                    effect.turns = [way & 1 != 0, way & 2 != 0];
                    effect.turns[0] ^= owner.looks_right;
                    frame = word(program, own + 6)?;
                }
                self.look = self.held(program, frame)?;
            }
            (KEN, 0) => {
                const SPEED: i32 = 0xC << 16;
                self.part = LEAVES;
                // They go where the other one looks away from.
                effect.turns[0] = true;
                self.speed = [if owner.looks_right { -SPEED } else { SPEED }, 0x3_8000];
                self.faster = [0, -0x5800];
                self.look = self.show(program, true, 0x1D)?;
                is_still = true;
            }
            (BISON, 0) => {
                self.go(effect);
                self.count -= 1;
                if self.count == 0 {
                    self.faster[1] = -self.faster[1];
                    self.count = 0x40;
                }
                if has_started {
                    (self.part, self.count, self.from) = (2, 0, effect.x);
                }
            }
            (BISON, _) => {
                // From one side to the other one, farther each time.
                const TIMES: u8 = 0xE;
                let away = i32::from(self.count) * 2;
                let away = if self.count & 1 == 0 { -away } else { away };
                place_at(&mut effect.x, self.from + (away << 16));
                if self.count == TIMES {
                    return Ok(false);
                }
                self.count += 1;
            }
            (ZANGIEF, 0) if has_started => {
                self.part = 2;
                self.look = self.show(program, false, 0x10)?;
                is_still = true;
            }
            (ZANGIEF, 2) if has_ended => {
                self.part = LEAVES;
                (self.speed, self.faster) = ([-4 << 16, 0x7_8000], [0, -0x6000]);
                self.look = self.show(program, false, 0x14)?;
                is_still = true;
            }
            (_, 0) if has_started => {
                self.part = 2;
                effect.turns[0] = !effect.turns[0];
                self.look = self.show(program, false, 0xA)?;
                is_still = true;
            }
            (_, 2) if has_ended => {
                self.part = LEAVES;
                (self.speed, self.faster) = ([4 << 16, 0], [0; 2]);
                self.look = self.show(program, false, 2)?;
                is_still = true;
            }
            (_, LEAVES) => {
                self.go(effect);
                let column = (effect.x >> 16) as i16;
                let seen = around.view.place(column).wrapping_add(0x50) as u16;
                if seen > 0x220 {
                    return Ok(false);
                }
            }
            _ => {}
        }
        if !is_still {
            self.look.step_as_shot(program)?;
        }
        effect.kind = Kind::Friend(self);
        Ok(true)
    }

    /// To where they look.
    fn go(&mut self, effect: &mut Effect) {
        effect.x += if effect.turns[0] { self.speed[0] } else { -self.speed[0] };
        effect.y += self.speed[1];
        self.speed[0] += self.faster[0];
        self.speed[1] += self.faster[1];
    }
}

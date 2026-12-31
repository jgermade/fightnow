//! Blows that stop another one, or a jump.

use super::{GEN, OTHER_GEN, Player, Sight, long};
use crate::{
    DataError,
    alpha::character::{Area, Frame, List, byte, word},
    rom::Memory,
};

/// What each blow needs in `$80` to `$83`.
const BLOWS: u32 = 0x2_F300;

/// Of a usual blow: how long it takes to hit, how far who does it gets then, and how far it hits (`0x2F15C`).
#[derive(Debug, Clone, Copy, Default)]
struct Reach {
    steps: u16,
    body: u16,
    hits: u16,
}

/// The steps of the frames before one that hits, each of them with this many bytes, and where that one is.
fn wait(program: &Memory, mut frame: u32, bytes: u32) -> Result<Option<(u16, u32)>, DataError> {
    /// No blow takes so many.
    const MOST: u32 = 64;
    let mut steps = 0_u16;
    for _ in 0..MOST {
        if byte(program, frame + 9)? != 0 {
            return Ok(Some((steps, frame)));
        }
        steps = steps.wrapping_add(word(program, frame)?);
        if word(program, frame + 2)? & 0x8000 != 0 {
            break;
        }
        frame += bytes;
    }
    Ok(None)
}

impl Player {
    fn reach_of(&self, program: &Memory, index: u8) -> Result<Reach, DataError> {
        // *Gen* writes his own ones whenever he changes.
        let who = match self.reaches_as {
            Some(last) if !matches!(self.character.index, GEN | OTHER_GEN) => last,
            _ => self.character,
        };
        let start = who.first_frame(program, List::Fourth, index)?.address;
        let Some((steps, address)) = wait(program, start, 0x14)? else {
            return Ok(Reach::default());
        };
        let boxes = who.boxes(program, &Frame::read(program, address)?)?;
        let front = |area: &Area| area.width.wrapping_sub(area.x as u16);
        Ok(Reach {
            steps,
            body: boxes.weak.iter().flatten().map(front).max().unwrap_or(0),
            hits: boxes.attack.as_ref().map_or(0, front),
        })
    }

    /// A blow that hits before the one that the other one has started, and from farther (`0x2F256`).
    pub(super) fn stops_blow(&self, sight: &Sight<'_>) -> Result<Option<[u8; 4]>, DataError> {
        /// Who reads the frames of the other one goes too far for each of them.
        const TOO_FAR: u32 = 0x18;
        /// The order in which they are looked for, for who stands and for who is crouched.
        const ORDERS: u32 = Memory::encrypted(0x2_F2E8);
        const COUNT: u8 = 12;
        let Sight { program, other, .. } = *sight;
        let super::Action::Attack { blow, .. } = other.action else { return Ok(None) };
        let Some((steps, _)) = wait(program, other.animation.frame.address, TOO_FAR)? else {
            return Ok(None);
        };
        let which = blow.strength + 3 * u8::from(blow.is_low) + 6 * u8::from(blow.is_kick);
        let theirs = other.reach_of(program, which)?;
        let ahead = |player: &Self, far: u16| {
            let far = if player.looks_right { far } else { far.wrapping_neg() };
            (player.column() as u16).wrapping_add(far)
        };
        let edge = ahead(other, theirs.body);
        let mut can = [false; COUNT as usize];
        let mut place = 0;
        for index in 0..COUNT {
            if self.reach_of(program, index)?.steps > steps {
                continue;
            }
            // The game does not skip the reach of those that are too slow, so it looks at that of another one.
            let end = ahead(self, self.reach_of(program, place)?.hits);
            place += 1;
            can[usize::from(index)] = if self.looks_right { end >= edge } else { end <= edge };
        }
        let order = ORDERS + if blow.is_low { u32::from(COUNT) } else { 0 };
        for at in (0..u32::from(COUNT)).rev() {
            let index = byte(program, order + at)?;
            if can.get(usize::from(index)) == Some(&true) {
                return blow_at(program, index).map(Some);
            }
        }
        Ok(None)
    }

    /// A blow for who comes in the air, by where they are (`0x2F0D6`).
    pub(super) fn stops_jump(&self, sight: &Sight<'_>) -> Result<Option<[u8; 4]>, DataError> {
        const FAR: u16 = 0x100;
        const HIGH: u16 = 0x80;
        const TABLE: u32 = Memory::encrypted(0x2_F134);
        let across = (self.distance as u16).wrapping_add(0x10);
        let up = self.row().wrapping_sub(sight.other.row()).unsigned_abs();
        if across > FAR || up >= HIGH {
            return Ok(None);
        }
        let place = u32::from(across >> 5) + 4 * u32::from(up >> 4);
        let index = byte(sight.program, TABLE + place)?;
        if index & 0x80 != 0 { Ok(None) } else { blow_at(sight.program, index).map(Some) }
    }
}

fn blow_at(program: &Memory, index: u8) -> Result<[u8; 4], DataError> {
    Ok(long(program, BLOWS + 4 * u32::from(index))?.to_be_bytes())
}

//! What shines when all stops because of a super combo (`0x82A60`). The stronger it is, the more lights there are.

use super::{ANIMATIONS, Around, Effect, FRACTION, Kind, Player};
use crate::{
    DataError,
    alpha::{
        character::{Style, byte, long, word},
        stage::Animation,
    },
    rom::Memory,
};
use alloc::vec::Vec;

/// How it moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// The first level: it stays with them.
    One,
    /// The second one: there are two, which go around.
    Two,
    /// The third one: there are three.
    Three,
    /// The only one of style X.
    Plain,
    /// The one of the waves of *Ryu* in style X, which shines twice in the same place. The second time is the last one.
    Twice { is_last: bool },
}

/// One of the lights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Flash {
    form: Form,
    /// How far ahead of them and over them it is.
    away: [i16; 2],
    /// Which one of those that come together.
    index: u8,
    part: u8,
    /// Steps left for the next part.
    left: u8,
    /// How far it is of its middle, and how much more of that and of its speed there is in each step.
    path: [i32; 4],
    /// Where it is in the turn that the third level does.
    turn: u8,
    /// It is gone when it has waited, and does not shine at the end (`$31`).
    is_short: bool,
}

/// Those that are not like the others (`0x82F74`): the waves of *Ryu* and the last super combo of *Sagat*. They have no lights with the
/// first level, and the others end sooner.
fn is_short(who: u8, id: u8) -> bool {
    matches!((who, id), (0, 8) | (0xB, 0xC))
}

/// Where the lights are for each super combo of each character. They are written with the instructions of each one.
fn place(who: u8, id: u8, level: u8) -> [i16; 2] {
    let level = usize::from(level.min(2));
    match (who, id) {
        (0, 8) => [0x19, 0x3E],
        (0, 0xA) => [0x28, 0x3C],
        (0, 0x16) => [0x13, 0x3C],
        (1, 8 | 0xA) => [-0x18, 0x1C],
        (1, 0x16) => [0x1A, 0x1A],
        (2, 0xA) => [0x1E, 0x30],
        (2, 0xE) => [-0x12, 0x30],
        (2, 0x16) => [-0x10, 0x58],
        (2, 0x12) => [-0x34, 0x2C],
        (2, 0x13) => [-0x40, 0x2E],
        (3, 4) => [0xF, 0x4E],
        (3, 6) => [-0x18, 0x28],
        (3, 8) => [0x34, 0x4C],
        (4, 0xC) => [-6, 0x4A],
        (4, 0xE) => [0x32, 0x2F],
        (4, 0x10) => [-0x1A, 0x33],
        (5, 8 | 0xA) => [-0x10, 0x43],
        (6, 0 | 6) => [-0x26, 0x62],
        (6, _) => [-2, 0x5C],
        (7, 4) => [-0x28, 0x3C],
        (7, 0xA) => [0, 0x5C],
        (7, 0x14) => [0xA, 0x58],
        (8, 6) => [-0x10, 0x3C],
        (8, 8) => [-0xA, 0x72],
        (9, 8) => [[-0x1F, 0x2E], [-0x19, 0x31], [-0x2C, 0x40]][level],
        (9, 0xA) => [[0, 0x54], [-0xC, 0x3F], [0, 0x54]][level],
        (9, 0xC) => [0xE, 0x50],
        (0xA, 8) => [0x2F, 0x41],
        (0xA, 0xA) => [-0x19, 0x44],
        (0xB, 8) => [-0x28, 0x61],
        (0xB, 0xA) => [-0x28, 0x62],
        (0xB, 0xC) => [0x10, 0x47],
        (0xB, 0x16) => [-0xF, 0x62],
        (0xC, 8) => [0x1E, 0x57],
        (0xC, 0xC) => [-0x10, 0x2E],
        (0xC, 0x16) => [3, 0x55],
        (0xC, 0x18) => [-0x25, 0x41],
        (0xC, _) => [0x1F, 0x4B],
        (0xD, 0xC) => [0x11, 0x40],
        (0xD, 0xE) => [0xF, 0x44],
        (0xD, _) => [-0x1A, 0x44],
        (0xE, 8) => [-0x57, 0x31],
        (0xE, 0xA) => [-0x25, 0x3A],
        (0xE, _) => [-0x1D, 5],
        (0xF, 0xE) => [-0xE, 0x60],
        (0xF, 0x10) => [0, 0x61],
        (0xF, _) => [8, 0x4A],
        (0x10, 0x14) => [-0x24, 0x2B],
        (0x10, _) => [-0x13, 0x53],
        (0x11 | 0x13, 8) => [-6, 0x4F],
        (0x11 | 0x13, 0xA) => [0x28, 0x66],
        (0x11 | 0x13, 0xC) => [0xC, 0x4D],
        (0x11 | 0x13, _) => [-0x35, 0x37],
        (0x15, 0x12) => [-0x15, 0x58],
        (0x15, _) => [0x23, 0x44],
        (0x16, 0xC) | (0x1E | 0x1F, 0xC | 0x28) => [-6, 0x16],
        (0x16, 0x10) | (0x1E | 0x1F, 0x1E | 0x24) => [-0xE, 0x3C],
        (0x16, _) | (0x1E | 0x1F, 0x20) => [9, 0x4C],
        (0x18, 2) => [0, 0x5C],
        (0x18, 4) => [-0x26, 0x35],
        (0x18, _) => [-0x48, 0x42],
        (0x19, 0xA) => [-0x2A, 0x2B],
        (0x19, _) => [0, 0x28],
        (0x1A, 8) => [-0x1A, 0x48],
        (0x1A, 0x1C) => [0x20, 0x54],
        (0x1A, _) => [-0x24, 0x3E],
        (0x1B, _) => [-0x1E, 0x51],
        (0x1C, 0x12) => [0x23, 0x60],
        (0x1C, 0x14) => [-0x24, 0x72],
        (0x1C, 0x1A) => [9, 0x39],
        (0x1C, 0x1C) => [0xC, 0x41],
        (0x1C, _) => [-0x19, 0x65],
        (0x1D, 0x10) => [0, 0x38],
        (0x1D, _) => [-0x26, 0x39],
        (0x1E | 0x1F, 0x1C) => [0xB, 0x58],
        (0x1E | 0x1F, 0x22) => [-2, 0x1E],
        (0x1E | 0x1F, _) => [0, 0x5B],
        _ => [0, 0x48],
    }
}

/// Those of *Akuma* in the air when they come once more, which can be a bit further (`0x39050`).
pub(in crate::alpha::fight) fn flash_in_air(
    program: &Memory,
    by: &Player,
    is_further: bool,
) -> Result<Vec<Effect>, DataError> {
    /// No move of his has this number.
    const FURTHER: u8 = 0x13;
    flash(program, by, if is_further { FURTHER } else { FURTHER - 1 })
}

/// The lights of a super combo (`0x82E36`), the last one first.
pub(in crate::alpha::fight) fn flash(
    program: &Memory,
    by: &Player,
    id: u8,
) -> Result<Vec<Effect>, DataError> {
    const AKUMA: u8 = 2;
    const VEGA: u8 = 0x1C;
    let who = by.character.index;
    let level = by.last_strength / 2;
    let is_short = is_short(who, id);
    let new = |form, away, index, turn| {
        let flash = Flash { form, away, index, part: 0, left: 0, path: [0; 4], turn, is_short };
        Effect { row: 2, ..Effect::new(Kind::Flash(flash), by) }
    };
    let is_simple = by.character.style == Style::X;
    if is_short && level == 0 {
        return Ok(Vec::new());
    }
    if is_short && is_simple && who == 0 && level > 1 {
        let mut effect = new(Form::Twice { is_last: false }, place(who, id, level), 0, 0);
        effect.show = 0x51;
        effect.row = 0;
        return Ok([effect].into());
    }
    if is_simple && !is_short {
        // It is first in one place, and then in another one.
        const PLACES: u32 = Memory::encrypted(0x8_311E);
        const AWAY: u8 = 0x20;
        const SHOWS: [u8; 2] = [0x45, 0x46];
        let place = PLACES + 4 * u32::from(if who == VEGA { AWAY } else { who });
        let away = [word(program, place)? as i16, word(program, place + 2)? as i16];
        let mut effect = new(Form::Plain, away, 0, 0);
        effect.show = SHOWS[usize::from(who == VEGA)];
        effect.row = 0;
        return Ok([effect].into());
    }
    /// Where each one starts in the turn.
    const TURNS: [u8; 3] = [0x15, 0x1A, 0x20];
    let away = place(who, id, level);
    let mut all: Vec<_> = match level {
        // That of *Akuma* in the air is always alone (`0x82DF2`).
        _ if who == AKUMA && matches!(id, 0x12 | 0x13) => [new(Form::One, away, 0, 0)].into(),
        0 => [new(Form::One, away, 0, 0)].into(),
        1 => [1, 0].map(|index| new(Form::Two, away, index, 0)).into(),
        _ => [2, 1, 0].map(|index| new(Form::Three, away, index, TURNS[usize::from(index)])).into(),
    };
    if (who, id) == (AKUMA, 0xA) {
        // There is another one behind.
        all.push(new(Form::One, [-0x2C, 0x30], 0, 0));
    }
    Ok(all)
}

impl Flash {
    /// Which animations it shows: at the start, and at the end.
    const STARTS: u8 = 0x13;
    const ENDS: u8 = 0x14;

    /// How it starts.
    pub(super) fn start(self, effect: &mut Effect, program: &Memory) -> Result<(), DataError> {
        if matches!(self.form, Form::Plain | Form::Twice { .. }) {
            let player = [effect.x, effect.y];
            let y = player[1] + (i32::from(self.away[1]) << 16);
            effect.go_to([player[0] + self.ahead(effect), y]);
            if self.form != Form::Plain {
                effect.turns[0] = false;
            }
            effect.animation = Animation::of(program, ANIMATIONS, effect.show)?;
            return Ok(());
        }
        effect.animation = Animation::of(program, ANIMATIONS, Self::STARTS)?;
        Ok(())
    }

    fn ahead(self, effect: &Effect) -> i32 {
        let ahead = i32::from(self.away[0]) << 16;
        if effect.turns[0] { -ahead } else { ahead }
    }

    /// Goes with them.
    fn follow(self, effect: &mut Effect, by: &Player, [x, y]: [i32; 2]) {
        effect.turns[0] = by.looks_right;
        let far = [self.ahead(effect) + x, (i32::from(self.away[1]) << 16) + y];
        effect.go_to([by.column(), by.row()].map(|at| i32::from(at) << 16));
        effect.x += far[0] & !FRACTION;
        effect.y += far[1] & !FRACTION;
    }

    /// Goes on for a step, and says whether it is still there.
    pub(super) fn step(
        mut self,
        effect: &mut Effect,
        program: &Memory,
        around: &Around<'_>,
    ) -> Result<bool, DataError> {
        if effect.is_last {
            return Ok(false);
        }
        let by = &around.players[usize::from(effect.side)];
        effect.is_seen = true;
        match self.form {
            Form::One => self.stay(effect, program, by)?,
            Form::Two => self.cross(effect, program, by)?,
            Form::Three => self.turn(effect, program, by)?,
            Form::Plain => self.shine(effect, program, by)?,
            Form::Twice { is_last } => {
                effect.animation.step(program)?;
                if effect.animation.is_over() && is_last {
                    effect.is_last = true;
                } else if effect.animation.is_over() {
                    self.form = Form::Twice { is_last: true };
                    effect.animation = Animation::of(program, ANIMATIONS, effect.show)?;
                }
            }
        }
        effect.kind = Kind::Flash(self);
        Ok(true)
    }

    /// Goes to the next part when it has waited enough.
    fn waits(&mut self) -> bool {
        self.left = self.left.wrapping_sub(1);
        self.left < 0x80
    }

    fn end(effect: &mut Effect, program: &Memory) -> Result<(), DataError> {
        effect.animation = Animation::of(program, ANIMATIONS, Self::ENDS)?;
        Ok(())
    }

    fn stay(
        &mut self,
        effect: &mut Effect,
        program: &Memory,
        by: &Player,
    ) -> Result<(), DataError> {
        const LONG: u8 = 0x1D;
        match self.part {
            0 => {
                self.part = 1;
                self.left = LONG;
                effect.animation.step(program)?;
            }
            1 => {
                if self.waits() {
                    effect.animation.step(program)?;
                } else {
                    self.part = 2;
                    Self::end(effect, program)?;
                }
            }
            _ if effect.animation.is_over() => effect.is_last = true,
            _ => {
                effect.animation.step(program)?;
            }
        }
        self.follow(effect, by, [0; 2]);
        Ok(())
    }

    /// The two of the second level go to each side of each other.
    fn cross(
        &mut self,
        effect: &mut Effect,
        program: &Memory,
        by: &Player,
    ) -> Result<(), DataError> {
        const PATH: [i32; 4] = [0x3A_0000, -0x18_0000, -0x7_4000, 0x3_0000];
        const WAITS: u8 = 5;
        const LONG: u8 = 7;
        let goes = match self.part {
            0 => {
                self.part = 1;
                self.left = WAITS;
                effect.animation.step(program)?;
                self.path = if self.index == 0 { PATH } else { PATH.map(|one| -one) };
                true
            }
            1 => {
                if !self.waits() {
                    self.part = 2;
                    self.left = LONG;
                }
                effect.animation.step(program)?;
                false
            }
            2 | 3 => {
                if !self.waits() {
                    self.part += 1;
                    self.left = LONG;
                    self.path = if self.index == 0 { PATH } else { PATH.map(|one| -one) };
                }
                true
            }
            4 => {
                let waits = self.waits();
                if !waits && self.is_short {
                    effect.is_last = true;
                } else if !waits {
                    self.part = 5;
                    self.follow(effect, by, [0; 2]);
                    Self::end(effect, program)?;
                }
                waits
            }
            _ => {
                if effect.animation.is_over() {
                    effect.is_last = true;
                } else {
                    effect.animation.step(program)?;
                }
                false
            }
        };
        if goes {
            let [x, y, more_x, more_y] = self.path;
            self.follow(effect, by, [x & !0xFFFF, y & !0xFFFF]);
            self.path = [x + more_x, y + more_y, more_x, more_y];
        }
        Ok(())
    }

    /// Those of the third level come closer around them.
    fn turn(
        &mut self,
        effect: &mut Effect,
        program: &Memory,
        by: &Player,
    ) -> Result<(), DataError> {
        const WAITS: u8 = 5;
        const LONG: u8 = 0x17;
        match self.part {
            0 => {
                self.part = 1;
                self.left = WAITS;
                self.come_closer(effect, program, by)?;
                effect.animation.step(program)?;
            }
            1 => {
                if !self.waits() {
                    self.part = 2;
                    self.left = LONG;
                }
                effect.animation.step(program)?;
            }
            2 => {
                if !self.waits() {
                    if self.is_short {
                        effect.is_last = true;
                        return Ok(());
                    }
                    self.part = 3;
                    Self::end(effect, program)?;
                } else if self.turn == 0 && self.index == 0 {
                    effect.animation.step(program)?;
                } else {
                    self.come_closer(effect, program, by)?;
                }
            }
            _ if effect.animation.is_over() => effect.is_last = true,
            _ => {
                self.come_closer(effect, program, by)?;
                effect.animation.step(program)?;
            }
        }
        Ok(())
    }

    fn come_closer(
        &mut self,
        effect: &mut Effect,
        program: &Memory,
        by: &Player,
    ) -> Result<(), DataError> {
        const PLACES: u32 = 0x8_31A6;
        self.turn = self.turn.saturating_sub(1);
        let place = PLACES + 8 * u32::from(self.turn);
        let away = [long(program, place)? as i32, long(program, place + 4)? as i32];
        self.follow(effect, by, [0; 2]);
        // This one is exactly there, also after the point (`0x82D9A`).
        effect.x = (effect.x & !FRACTION) + away[0];
        effect.y = (effect.y & !FRACTION) + away[1];
        Ok(())
    }

    /// That of style X.
    fn shine(
        &mut self,
        effect: &mut Effect,
        program: &Memory,
        by: &Player,
    ) -> Result<(), DataError> {
        const PLACES: u32 = 0x8_32A6;
        const VEGA: u8 = 0x1C;
        /// Something of the frame that he shows: he may be with his face to the other side.
        const TURNED: u32 = 0x10;
        effect.animation.step(program)?;
        if self.part != 0 {
            effect.is_last = effect.animation.is_over();
            return Ok(());
        }
        let [moves, row] = effect.animation.mark;
        effect.row = row;
        if moves < 0x80 {
            return Ok(());
        }
        self.part = 1;
        let who = match by.character.index {
            VEGA if byte(program, by.animation.frame.address + TURNED)? != 0 => 0x21,
            VEGA => 0x20,
            who => who,
        };
        let place = PLACES + 4 * u32::from(who);
        self.away = [word(program, place)? as i16, word(program, place + 2)? as i16];
        self.follow(effect, by, [0; 2]);
        Ok(())
    }
}

//! What moves in the scenes of the second set.

use super::thing::{
    AMONG, ANIMATIONS, Act, DRAWING_PART, DRAWINGS, Done, LANGUAGE, NAMES, OVER, Pool, SECOND,
    STRIP_PART, STRIPS, THIRD, Thing, UNDER, VERSION, high,
};
use crate::{
    alpha::{
        character::{byte, long, part},
        scene::Paint,
    },
    rom::Memory,
};

const SET: usize = 1;
const CHAIN: u8 = 0x20;
const RIVAL: u8 = 0x21;

impl Pool {
    /// Two of them that go by, and what is written around (`0x63BA`).
    pub fn add_chains(&mut self, is_second: bool) {
        const NAMES: [u8; 4] = [0x10, 0xF, 3, 4];
        let [one, other] = if is_second { [0xF, 0x10] } else { [4, 3] };
        self.add(CHAIN, 0, one);
        self.add(CHAIN, 1, other);
        (0..3).rev().for_each(|way| self.add(CHAIN, 2, way));
        for (name, option) in NAMES.into_iter().zip((0..4).rev()) {
            if let Some(place) = self.take(CHAIN, 3, name) {
                self.things[place].option = option;
            }
        }
        self.add(CHAIN, 4, 0);
    }

    /// `0x65A0`.
    pub fn add_rivals(&mut self) {
        for (sub, way) in [(5, 0), (5, 1), (2, 0), (1, 0), (0, 0)] {
            self.add(RIVAL, sub, way);
        }
        (0..10).rev().for_each(|way| self.add(RIVAL, 4, way));
        self.add(RIVAL, 3, 0);
    }
}

impl Thing {
    /// `0xAFF98`.
    pub fn chain(&mut self, act: &mut Act) -> Done {
        const PATHS: u32 = Memory::encrypted(0xB_003A);
        const POSES: u32 = Memory::encrypted(0xB_009E);
        const LINES: u32 = Memory::encrypted(0xB_0202);
        const OTHER_LINES: u32 = Memory::encrypted(0xB_02C8);
        /// Bytes of a picture of the animations of the characters.
        const OWN_FRAME: u32 = 0x14;
        let program = act.program;
        match self.sub {
            0 | 1 => {
                let list = long(program, ANIMATIONS + 4 * u32::from(self.way))?;
                let list = long(program, list + 0xC)?;
                let mut pose = None;
                if act.is_first {
                    let [x, y, speed, _] = act.words(PATHS, self.sub.into())?;
                    self.priority = UNDER;
                    self.is_turned = self.sub != 0;
                    self.part = part(program, self.way)?;
                    self.speed[0] = speed;
                    self.put(x, y);
                    pose = Some(0);
                } else {
                    self.x += i32::from(self.speed[0]) << 8;
                    self.is_leaving = !(0..=0x210).contains(&(high(self.x) + 0x48));
                    if self.animation.is_over() {
                        const POSES: u8 = 6;
                        pose = Some((self.count + 1) % POSES);
                    } else {
                        self.animation.step_by(program, OWN_FRAME)?;
                    }
                }
                if let Some(pose) = pose {
                    self.count = pose;
                    let at = POSES + 8 * u32::from(self.way) + u32::from(pose);
                    self.show(act, list, byte(program, at)?)?;
                }
            }
            2 => {
                let index = 5 + VERSION;
                if act.is_first {
                    let [y, more] = act.words(LINES, self.way.into())?;
                    self.look_as_line(y, more);
                    return self.cut(act, NAMES, index, 0);
                }
                self.gone = (self.gone + (i32::from(self.more[0]) << 8)).rem_euclid(self.length());
                self.put(high(self.gone) & 0xF, high(self.y));
                self.cut(act, NAMES, index, (self.gone >> 20 & 0x7F) as u32)?;
            }
            3 => {
                if act.is_first {
                    let [y, more] = act.words(OTHER_LINES, self.option.into())?;
                    self.look_as_line(y, more);
                    return self.cut(act, STRIPS, 0xD + LANGUAGE, self.way.into());
                }
                self.x = (self.x + (i32::from(self.more[0]) << 8)).rem_euclid(self.length());
            }
            _ => {
                if act.is_first {
                    self.look_as_line(0xF0, 0);
                    self.priority = OVER;
                    self.put(0xC0, 0xF0);
                    self.cut(act, STRIPS, 9, 3)?;
                }
            }
        }
        self.draw(act, SET);
        Ok(())
    }

    fn look_as_line(&mut self, y: i16, more: i16) {
        self.priority = UNDER;
        self.part = STRIP_PART;
        self.paint = Some(Paint::Only(0));
        self.more[0] = more;
        self.put(0, y);
    }

    /// `0xB037A`.
    pub fn rival(&mut self, act: &mut Act) -> Done {
        const PLACES: u32 = Memory::encrypted(0xB_03FA);
        const FALLS: u8 = 0x80;
        let program = act.program;
        let has_fallen = act.world.signals[SET][2] & FALLS != 0;
        match self.sub {
            0..=3 if act.is_first => {
                self.layer = Some(SECOND);
                let ([x, y], index) = match self.sub {
                    2 => ([0x50, 0x1A0], 0x12),
                    3 => {
                        (self.layer, self.row, self.priority) = (Some(THIRD), 1, UNDER);
                        ([0x6C0, 0x340], 0xF)
                    }
                    sub => (act.words(PLACES, sub.into())?, 0x10 + sub),
                };
                self.put(x, y);
                return self.show(act, DRAWINGS, index);
            }
            0 | 1 => {
                self.animation.step(program)?;
            }
            2 => {
                if self.phase != 0 {
                    self.animation.step(program)?;
                } else if has_fallen {
                    self.phase = 1;
                }
            }
            3 => {}
            4 => {
                self.stone(act)?;
                if !self.is_drawn {
                    return Ok(());
                }
            }
            _ => {
                const WHERE: u32 = Memory::encrypted(0xB_074A);
                const PALETTE: u8 = 0xA;
                if act.is_first {
                    let [is_upside_down, y] = act.words(WHERE, self.way.into())?;
                    self.is_upside_down = is_upside_down != 0;
                    self.paint = Some(Paint::Only(PALETTE));
                    self.put(0xC0, y);
                    self.cut(act, STRIPS, 9, 0)?;
                } else if has_fallen {
                    self.is_leaving = true;
                    return Ok(());
                }
            }
        }
        self.draw_anywhere(act, SET);
        Ok(())
    }

    /// Something that goes by again and again, each time in another place (`0xB04F0`). It leaves whether it is drawn.
    fn stone(&mut self, act: &mut Act) -> Done {
        const PALETTES: u32 = Memory::encrypted(0xB_06A6);
        const SPEEDS: u32 = Memory::encrypted(0xB_06CE);
        const ROWS: [u32; 2] = [Memory::encrypted(0xB_05F6), Memory::encrypted(0xB_0652)];
        const FIRST: i16 = 0x280;
        const PICTURE: i16 = 0x180;
        const PLACES: u8 = 0x10;
        let program = act.program;
        if act.is_first {
            self.priority = AMONG;
            let palette = byte(program, PALETTES + u32::from(self.way))?;
            self.paint = Some(Paint::Further(palette));
            self.count = (act.roll() & 0x1F) as u8 + 1;
            return Ok(());
        }
        if self.phase != 0 {
            self.x += i32::from(self.speed[0]) << 8;
            if self.goal[0] <= high(self.x) {
                self.phase = 0;
                self.count = (act.roll() & 0xF) as u8;
            }
            self.is_drawn = true;
            return Ok(());
        }
        let x = high(act.world.sides[SET].places[1][0]);
        let [_, _, more, some] = act.world.signals[SET];
        let gone = u16::from_be_bytes([more, some]);
        if x != FIRST && gone >> self.way & 1 != 0 {
            self.is_leaving = true;
            return Ok(());
        }
        self.count = self.count.wrapping_sub(1);
        if self.count != 0 {
            return Ok(());
        }
        self.phase = 1;
        let is_other = act.world.clock.wrapping_add(PLACES - act.place as u8) & 1 != 0;
        let row = |act: &mut Act, most: i16| {
            let luck = act.roll() & most;
            byte(program, ROWS[usize::from(is_other)] + luck as u32)
        };
        if is_other {
            self.part = DRAWING_PART;
            let row = row(act, 0x1F)?;
            self.cut(act, DRAWINGS, 0x13, row.into())?;
        } else {
            self.part = STRIP_PART;
            let row = row(act, 0x3F)?;
            self.cut(act, STRIPS, 0xF + 2 * LANGUAGE + VERSION, row.into())?;
        }
        let width = i16::from(self.animation.mark[0]);
        self.goal[0] = PICTURE + width;
        // What is left of the last place goes on.
        let rest = self.x & 0xFFFF;
        let y = act.roll();
        self.put(-width, y);
        self.x |= rest;
        let [speed] = act.words(SPEEDS, self.way.into())?;
        self.speed[0] = speed + (act.roll() & 0x7F);
        self.is_drawn = true;
        Ok(())
    }
}

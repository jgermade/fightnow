//! The parts of the title (`0xA0D22`), which come to their places in three ways.

use super::thing::{Act, DRAWINGS, Done, Ends, LETTERS, Pool, Thing, VERSION, high, run};
use crate::{
    alpha::{
        character::{byte, word},
        scene::Paint,
        stage::{Animation, change_colors},
    },
    rom::Memory,
};
use alloc::vec::Vec;

const SET: usize = 0;
const KIND: u8 = 0x37;
/// Which ways the parts are seen (`$A`): one after another, along a path, and after the columns.
const IN_TURNS: u8 = 1;
const ALONG_PATHS: u8 = 2;
/// The first four are the parts of the name.
const NAMES: u8 = 4;
/// The number shines once everything is there.
const SHINES: u8 = 7;
const COLUMNS: u8 = 9;

impl Pool {
    pub fn add_part(&mut self, sub: u8, option: u8) {
        if let Some(place) = self.take(KIND, sub, 0) {
            self.things[place].option = option;
        }
    }

    /// `0x69F2`, `0x6D92` and `0x7088`.
    pub fn add_title(&mut self, arg: u8) {
        const FOLLOWERS: usize = 4;
        const COUNT: u8 = 11;
        match arg {
            0 => (0..8).for_each(|sub| self.add_part(sub, IN_TURNS)),
            1 => {
                for sub in 0..NAMES {
                    let mut places: Vec<_> =
                        (0..FOLLOWERS).filter_map(|_| self.take(KIND, sub, 0)).collect();
                    places.sort_unstable();
                    let mut leader = 0;
                    for (way, place) in places.into_iter().enumerate() {
                        let thing = &mut self.things[place];
                        (thing.way, thing.option, thing.leader) = (way as u8, ALONG_PATHS, leader);
                        leader = place;
                    }
                }
                (NAMES..8).for_each(|sub| self.add_part(sub, ALONG_PATHS));
            }
            _ => (0..COUNT).rev().for_each(|way| self.add(KIND, COLUMNS, way)),
        }
    }
}

impl Thing {
    pub fn letter(&mut self, act: &mut Act) -> Done {
        match self.sub {
            0..NAMES => self.part_of_name(act),
            NAMES..SHINES => {
                if act.is_first {
                    self.row = 3;
                    self.stand(act)?;
                }
                let bit = u8::from(self.sub != NAMES);
                if self.option != IN_TURNS || act.signals()[0] >> bit & 1 != 0 {
                    self.draw_anywhere(act, SET);
                }
                Ok(())
            }
            SHINES => self.shine(act),
            COLUMNS => self.column(act),
            _ => self.all_letters(act),
        }
    }

    /// Where each one is, and its picture (`0xA21F4` and `0xA2258`).
    fn stand(&mut self, act: &Act) -> Done {
        const PLACES: u32 = Memory::encrypted(0xA_2210);
        const PICTURES: u32 = Memory::encrypted(0xA_229C);
        let number = 2 * u32::from(self.sub) + u32::from(VERSION);
        let [x, y] = act.words(PLACES, number)?;
        let [_, index] = act.words(PICTURES, number)?;
        self.put(x, y);
        self.show(act, DRAWINGS, index as u8)
    }

    fn part_of_name(&mut self, act: &mut Act) -> Done {
        const PATHS: u32 = Memory::encrypted(0xA_0E74);
        if act.is_first {
            self.row = self.way;
            self.stand(act)?;
            if self.option == ALONG_PATHS {
                let number = u32::from(VERSION * NAMES + self.sub);
                let [x] = act.words(PATHS, number)?;
                self.paint = (self.way != 0).then_some(Paint::Further(self.way));
                self.put(x, 0x80);
                self.count = 8;
                self.trail = [Some([x, 0x80]); 8];
                self.last = 0;
            } else if self.option != IN_TURNS {
                act.signals()[3] |= 1 << self.sub;
            }
        } else if self.option == ALONG_PATHS {
            self.travel(act)?;
        }
        if self.option != IN_TURNS || act.signals()[0] & 2 != 0 {
            self.draw_anywhere(act, SET);
        }
        Ok(())
    }

    /// It goes from a place to another one, and the others go through its last places (`0xA0E84`).
    fn travel(&mut self, act: &mut Act) -> Done {
        const PATHS: u32 = Memory::encrypted(0xA_0F36);
        const LAST_FOLLOWER: u8 = 3;
        /// How many places it goes to.
        const STOPS: u8 = 4;
        let bit = 1 << self.sub;
        match self.phase {
            0 if self.way != 0 => {
                if act.signals()[3] & bit != 0 {
                    self.is_leaving = true;
                } else {
                    self.follow(&act.things[self.leader]);
                    if self.way == LAST_FOLLOWER && self.ends == Ends::Done {
                        act.signals()[0] |= bit;
                    }
                }
            }
            0 => {
                self.count -= 1;
                if self.count == 0 {
                    self.phase = 1;
                    let number = u32::from(VERSION * NAMES + self.sub);
                    let [x, y, more_x, more_y] =
                        act.words(PATHS, 4 * number + u32::from(self.beat))?;
                    self.goal = [x, y];
                    self.more = [more_x, more_y];
                    self.speed = [0; 2];
                    self.moves = self.more.map(|more| more != 0);
                }
            }
            1 => {
                let has_come = self.advance();
                if has_come {
                    (self.phase, self.count) = (2, 2);
                    act.signals()[1] |= bit;
                }
            }
            2 => {
                for way in 0..2 {
                    if self.moves[way] {
                        self.speed[way] = self.speed[way].wrapping_add(self.more[way]);
                        *self.axis(way) += i32::from(self.speed[way]) << 8;
                    }
                }
                self.count -= 1;
                if self.count == 0 {
                    // It comes back, half as fast.
                    (self.phase, self.count) = (3, 2);
                    for way in 0..2 {
                        if self.moves[way] && self.more[way] != 0 && self.speed[way] != 0 {
                            self.turns[way] = self.speed[way] > 0;
                            if self.turns[way] {
                                self.more[way] = -self.more[way];
                            } else {
                                self.speed[way] = -self.speed[way];
                            }
                            self.more[way] = self.more[way].wrapping_mul(2);
                        }
                    }
                }
            }
            3 => {
                if self.bounce() {
                    self.count -= 1;
                    if self.count == 0 {
                        self.phase = 4;
                        act.signals()[2] |= bit;
                    }
                }
            }
            4 if act.signals()[2] == 0 => {
                self.beat += 1;
                if self.beat < STOPS {
                    (self.phase, self.count) = (0, 2);
                } else {
                    self.phase = 5;
                    self.ends = Ends::Now;
                }
            }
            _ => {}
        }
        // It leaves its places for the next one.
        self.last = (self.last + 1) % 8;
        if self.ends != Ends::Done {
            self.trail[self.last] = Some([high(self.x), high(self.y)]);
            if self.ends == Ends::Now {
                self.trail[(self.last + 1) % 8] = None;
                self.ends = Ends::Done;
            }
        }
        Ok(())
    }

    fn axis(&mut self, way: usize) -> &mut i32 {
        if way == 0 { &mut self.x } else { &mut self.y }
    }

    /// It says whether it has got to its place in some of the ways.
    fn advance(&mut self) -> bool {
        let mut has_come = false;
        for way in 0..2 {
            if !self.moves[way] {
                continue;
            }
            let (more, goal) = (self.more[way], self.goal[way]);
            let mut speed = self.speed[way].wrapping_add(more);
            // The speed changes before it moves.
            self.speed[way] = speed;
            let at = self.axis(way);
            if run(at, &mut speed, 0, goal) {
                *at &= !0xFFFF;
                has_come = true;
            }
        }
        has_come
    }

    fn bounce(&mut self) -> bool {
        let mut has_come = false;
        for way in 0..2 {
            if !self.moves[way] {
                continue;
            }
            self.speed[way] = self.speed[way].wrapping_add(self.more[way]);
            let speed = self.speed[way];
            let goes = if self.turns[way] { -speed } else { speed };
            let goal = self.goal[way];
            let at = self.axis(way);
            *at += i32::from(goes) << 8;
            let left = high(*at).wrapping_sub(goal);
            if speed < 0 && (left == 0 || left ^ goes >= 0) {
                *at = i32::from(goal) << 16;
                self.speed[way] = -speed;
                has_come = true;
            }
        }
        has_come
    }

    /// `0xA1236`.
    fn follow(&mut self, leader: &Self) {
        const BEHIND: usize = 4;
        if self.ends == Ends::Done {
            return;
        }
        let at = (leader.last + 8 - BEHIND) % 8;
        if let Some([x, y]) = leader.trail[at] {
            self.x = i32::from(x) << 16 | self.x & 0xFFFF;
            self.y = i32::from(y) << 16 | self.y & 0xFFFF;
        }
        if leader.trail[(at + 1) % 8].is_none() {
            self.ends = Ends::Now;
        }
    }

    /// `0xA1384`.
    fn shine(&mut self, act: &mut Act) -> Done {
        const COLORS: u32 = 0xA_22E4;
        const TABLES: u32 = Memory::encrypted(0x1_B788);
        const ALL: u8 = 0xF;
        if act.is_first {
            self.row = 3;
            self.stand(act)?;
        }
        let is_seen = if self.option == IN_TURNS {
            act.signals()[0] & 4 != 0
        } else {
            act.signals()[3] == ALL
        };
        let mut is_new = false;
        if self.phase == 0 && is_seen {
            self.phase = 1;
            self.hue = Animation::of(act.program, COLORS, self.option)?;
            is_new = true;
        } else if self.phase == 1 {
            // The original puts it twice in the list then.
            self.is_twice = self.option == IN_TURNS;
            is_new = self.hue.step(act.program)?;
        }
        if is_new {
            let list = self.hue.content(act.program)?;
            change_colors(act.program, act.world.board.own_colors(), list, (TABLES, 0), 0)?;
        }
        if self.option != IN_TURNS || self.phase == 1 {
            self.draw_anywhere(act, SET);
        }
        Ok(())
    }

    /// Some letters that go round while they come (`0xA15D8`).
    fn column(&mut self, act: &mut Act) -> Done {
        const WAITS: u32 = Memory::encrypted(0xA_1634);
        const PATHS: u32 = Memory::encrypted(0xA_16A8);
        const OF_THIS: u32 = 6;
        /// The places are around a wheel.
        const WHEEL: i32 = 0x9C << 16;
        /// First it waits, and then it moves without changing its speed.
        const COMES: u8 = 1;
        const STOPS: u8 = 2;
        const STAYS: u8 = 3;
        if act.is_first {
            self.count = byte(act.program, WAITS + u32::from(self.way))?;
            if self.count != 0 {
                return Ok(());
            }
        }
        match self.phase {
            0 => {
                if self.count != 0 {
                    self.count -= 1;
                    if self.count != 0 {
                        return Ok(());
                    }
                }
                self.phase = COMES;
                let row = u32::from(self.way) + OF_THIS * u32::from(VERSION);
                let [x, turn, speed_x, more_x, speed_y, more_y, goal, steps] =
                    act.words(PATHS, row)?;
                self.put(x, 0);
                self.gone = i32::from(turn) << 16;
                (self.speed, self.more) = ([speed_x, speed_y], [more_x, more_y]);
                self.goal[0] = goal;
                self.count = steps as u8;
                return self.turn(act);
            }
            COMES => {
                self.x += i32::from(self.speed[0]) << 8;
                self.gone = (self.gone + (i32::from(self.speed[1]) << 8)).rem_euclid(WHEEL);
                self.count = self.count.wrapping_sub(1);
                if self.count == 0 {
                    self.phase = STOPS;
                }
            }
            STOPS => {
                let has_come = run(&mut self.x, &mut self.speed[0], self.more[0], self.goal[0]);
                self.gone = (self.gone + (i32::from(self.speed[1]) << 8)).rem_euclid(WHEEL);
                self.speed[1] = self.speed[1].wrapping_add(self.more[1]);
                if has_come {
                    self.phase = STAYS;
                    self.x = i32::from(self.goal[0]) << 16 | self.x & 0xFFFF;
                    let [high, low] = (1_u16 << self.way).to_be_bytes();
                    let signals = act.signals();
                    signals[0] |= high;
                    signals[1] |= low;
                }
            }
            _ => self.is_leaving = act.signals()[..2] == [0; 2],
        }
        self.turn(act)?;
        self.draw(act, SET);
        Ok(())
    }

    /// Which letter it is now, and how high (`0xA181E`).
    fn turn(&mut self, act: &Act) -> Done {
        const LETTER: i32 = 0x27;
        const FLOOR: i32 = 0x100;
        let at = self.gone >> 16;
        self.y = (at % LETTER + FLOOR) << 16 | self.y & 0xFFFF;
        self.cut(act, LETTERS, 1 + VERSION, (at / LETTER) as u32)
    }

    /// All the letters go away from the middle (`0xA18B0`).
    fn all_letters(&mut self, act: &mut Act) -> Done {
        /// Where the columns and the rows are, which are also how fast they go.
        const COLUMNS: (u32, u32) = (Memory::encrypted(0xA_1A36), 11);
        const ROWS: (u32, u32) = (Memory::encrypted(0xA_1A8A), 6);
        const PALETTE: u8 = 1;
        const WAITS: u8 = 0x10;
        /// How far they can go.
        const FARTHEST: [i32; 2] = [0x100, 0xA0];
        if act.is_first {
            self.paint = Some(Paint::Further(PALETTE));
            self.count = WAITS;
            self.put(0xC0, 0x80);
            for (table, count) in [COLUMNS, ROWS] {
                let start = |at| {
                    let place = i32::from(word(act.program, table + 2 * at)? as i16);
                    Ok([place << 16, 0, i32::from((place << 5) as i16)])
                };
                self.grid.push((0..count).map(start).collect::<Result<_, _>>()?);
            }
            return self.show(act, LETTERS, 3 + VERSION);
        }
        if self.phase == 0 {
            self.count -= 1;
            if self.count == 0 {
                self.phase = 1;
            }
        } else {
            let mut has_gone = false;
            for (lines, far) in self.grid.iter_mut().zip(FARTHEST) {
                let mut is_all = true;
                for [at, speed, more] in lines {
                    *at += *speed << 8;
                    *speed += *more;
                    if !(-far..=far).contains(&(*at >> 16)) {
                        [*at, *speed, *more] = [(far + 1) << 16, 0, 0];
                    } else {
                        is_all = false;
                    }
                }
                has_gone |= is_all;
            }
            if has_gone {
                self.is_leaving = true;
                act.signals()[0] = 0xFF;
            }
        }
        self.draw_anywhere(act, SET);
        Ok(())
    }

    /// Where each tile of the letters is. There are four in each one, and in some columns there is one letter less.
    pub(super) fn places(&self) -> Vec<[i16; 2]> {
        const TILES: [[i16; 2]; 4] = [[0, 0], [0x10, 0], [0, 0x20], [0x10, 0x20]];
        const MIDDLE: [i16; 2] = [0x12, 0x11];
        const MISSING: (core::ops::Range<usize>, usize) = (3..7, 2);
        let mut places = Vec::new();
        let [columns, rows] = self.grid.as_slice() else { return places };
        for (column, [x, ..]) in columns.iter().enumerate() {
            for (row, [y, ..]) in rows.iter().enumerate() {
                if row == MISSING.1 && MISSING.0.contains(&column) {
                    continue;
                }
                let at = [high(*x) - MIDDLE[0], high(*y) - MIDDLE[1]];
                places.extend(TILES.map(|[x, y]| [at[0] + x, at[1] + y]));
            }
        }
        places
    }
}

//! What moves in the scenes, besides the layers: bands, names, words, lights and the characters.

use super::World;
use crate::{
    DataError,
    alpha::{
        character::{byte, long, part, word},
        scene::{self, Paint},
        screens::piece::{ONE, Piece},
        sprite::Sprite,
        stage::{Animation, change_colors},
    },
    rom::Memory,
    video::Object,
};
use alloc::{vec, vec::Vec};

/// Lists of pictures: strips that are drawn in parts, names, drawings and portraits, and what is under the characters.
pub(super) const STRIPS: u32 = 0x9_87AA;
pub(super) const NAMES: u32 = 0x8_7352;
pub(super) const DRAWINGS: u32 = 0x2F_2DE8;
pub(super) const LETTERS: u32 = 0xA_2B90;
/// The animations of each character.
pub(super) const ANIMATIONS: u32 = 0xD_D412;
/// Where their graphics are.
pub(super) const STRIP_PART: u16 = 0x2000;
pub(super) const DRAWING_PART: u16 = 0x6000;
/// What goes over all of the layers, over almost all of them, and behind some.
pub(super) const OVER: u16 = 0xE000;
pub(super) const AMONG: u16 = 0xA000;
pub(super) const UNDER: u16 = 0x6000;
/// It moves with the second or with the third layer.
pub(super) const SECOND: usize = 1;
pub(super) const THIRD: usize = 2;
/// The strips and the names of this version come after those of the first one, and those of the other languages too.
pub(super) const VERSION: u8 = 1;
pub(super) const LANGUAGE: u8 = 1;

pub(super) type Done = Result<(), DataError>;

#[derive(Clone, Default)]
pub(super) struct Thing {
    pub is_there: bool,
    pub is_drawn: bool,
    pub is_twice: bool,
    pub kind: u8,
    /// Which one of its kind, and a number for those that are the same (`$3` and `$3C`).
    pub sub: u8,
    pub way: u8,
    /// How it comes to its place (`$A`).
    pub option: u8,
    /// It has not started yet, it has, or it goes away.
    pub is_ready: bool,
    pub is_leaving: bool,
    pub phase: u8,
    /// Those with a higher one are farther (`$9`).
    pub row: u8,
    pub is_turned: bool,
    pub is_upside_down: bool,
    pub paint: Option<Paint>,
    /// Which layer it moves with, if any.
    pub layer: Option<usize>,
    pub priority: u16,
    pub part: u16,
    pub x: i32,
    pub y: i32,
    pub animation: Animation,
    /// Of 256 parts, and what is added to it.
    pub speed: [i16; 2],
    pub more: [i16; 2],
    /// Where it stops.
    pub goal: [i16; 2],
    /// Which ways it still moves, and which ones it has turned back.
    pub moves: [bool; 2],
    pub turns: [bool; 2],
    /// How far a strip that repeats has gone, and other speeds with 16 bits of fraction.
    pub gone: i32,
    pub fast: [i32; 2],
    pub count: u8,
    pub beat: u8,
    /// The one that it goes with.
    pub leader: usize,
    /// Its last places, which others go through, and the last one of them.
    pub trail: [Option<[i16; 2]>; 8],
    pub last: usize,
    pub ends: Ends,
    /// Colors that change with it.
    pub hue: Animation,
    /// The places of the letters of the biggest one: of each column and of each row, with their speeds.
    pub grid: Vec<Vec<[i32; 3]>>,
}

/// Something that goes along a path tells it to those that follow.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Ends {
    #[default]
    No,
    Now,
    Done,
}

/// The things of a set.
pub(super) struct Pool {
    pub things: Vec<Thing>,
    /// The free places. The last one is the next to be taken.
    free: Vec<usize>,
}

impl Pool {
    pub fn new(count: usize) -> Self {
        Self { things: vec![Thing::default(); count], free: (0..count).collect() }
    }

    pub fn clear(&mut self) {
        *self = Self::new(self.things.len());
    }

    pub fn has_place(&self) -> bool {
        !self.free.is_empty()
    }

    pub fn take(&mut self, kind: u8, sub: u8, way: u8) -> Option<usize> {
        let place = self.free.pop()?;
        self.things[place] = Thing {
            is_there: true,
            kind,
            sub,
            way,
            priority: OVER,
            part: DRAWING_PART,
            ..Thing::default()
        };
        Some(place)
    }

    pub fn add(&mut self, kind: u8, sub: u8, way: u8) {
        self.take(kind, sub, way);
    }

    pub fn step(&mut self, program: &Memory, world: &mut World, set: usize) -> Done {
        for place in 0..self.things.len() {
            if !self.things[place].is_there {
                continue;
            }
            let mut thing = core::mem::take(&mut self.things[place]);
            thing.is_drawn = false;
            if thing.is_leaving {
                self.free.push(place);
                continue;
            }
            // Most of them do not do anything else in the first step.
            let is_first = !core::mem::replace(&mut thing.is_ready, true);
            let act = &mut Act { program, world, things: &self.things, place, is_first };
            match (set, thing.kind) {
                (0, 0x30) => thing.band(act),
                (0, 0x31) => thing.name(act),
                (0, 0x32) => thing.figure(act),
                (0, 0x33) => thing.word(act),
                (0, 0x34) => thing.light(act),
                (0, 0x35) => thing.strip(act),
                (0, _) => thing.letter(act),
                (_, 0x20) => thing.chain(act),
                _ => thing.rival(act),
            }?;
            self.things[place] = thing;
        }
        Ok(())
    }

    /// The objects of one of the rows. The first places are farther.
    pub fn list(&self, program: &Memory, world: &World, row: u8) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for thing in self.things.iter().filter(|one| one.is_there && one.is_drawn && one.row == row)
        {
            let list = thing.list(program, world)?;
            if thing.is_twice {
                objects.extend_from_slice(&list);
            }
            objects.extend(list);
        }
        Ok(objects)
    }

    /// The bands of the first scene, or those of the second one (`0x5540`).
    pub fn add_bands(&mut self, program: &Memory, is_second: bool) -> Done {
        const LIST: u32 = 0x5568;
        const COUNT: u32 = 6;
        let first = if is_second { COUNT } else { 0 };
        for band in first..first + COUNT {
            let [kind, sub] = word(program, LIST + 4 * band)?.to_be_bytes();
            self.add(kind, sub, byte(program, LIST + 4 * band + 3)?);
        }
        Ok(())
    }

    /// The two characters and what comes with them (`0x57C2`).
    pub fn add_figures(&mut self) {
        const KIND: u8 = 0x32;
        for (sub, way) in [(6, 0), (7, 0), (7, 1), (3, 0), (3, 1), (4, 0)] {
            self.add(KIND, sub, way);
        }
        let marks = [0, 0x10, 1, 0x11].map(|way| self.take(KIND, 5, way));
        for sub in [0, 1] {
            let shadow = self.take(KIND, 2, 0);
            let Some(who) = self.take(KIND, sub, 0) else { return };
            let marks = if sub == 0 { marks.as_slice() } else { &[] };
            for place in marks.iter().copied().chain([shadow]).flatten() {
                self.things[place].leader = who;
            }
        }
    }
}

/// What they need to go on.
pub(super) struct Act<'a> {
    pub program: &'a Memory,
    pub world: &'a mut World,
    pub things: &'a [Thing],
    pub place: usize,
    pub is_first: bool,
}

impl Act<'_> {
    /// What the scenes of the first set and its things tell each other.
    pub fn signals(&mut self) -> &mut [u8; 4] {
        &mut self.world.signals[0]
    }

    pub fn roll(&mut self) -> i16 {
        self.world.random.roll().into()
    }

    pub fn origin(&self, layer: usize) -> [i16; 2] {
        self.world.origins[layer]
    }

    /// Some words of a table that is among the code.
    pub fn words<const N: usize>(&self, table: u32, row: u32) -> Result<[i16; N], DataError> {
        let start = table + 2 * N as u32 * row;
        let mut words = [0; N];
        for (to, at) in words.iter_mut().zip((start..).step_by(2)) {
            *to = word(self.program, at)? as i16;
        }
        Ok(words)
    }
}

pub(super) fn high(place: i32) -> i16 {
    (place >> 16) as i16
}

/// It moves a step, and says whether it has got to its place or beyond.
pub(super) fn run(at: &mut i32, speed: &mut i16, more: i16, goal: i16) -> bool {
    *at = at.wrapping_add(i32::from(*speed) << 8);
    *speed = speed.wrapping_add(more);
    let left = high(*at).wrapping_sub(goal);
    left == 0 || left ^ *speed >= 0
}

impl Thing {
    pub fn show(&mut self, act: &Act, list: u32, index: u8) -> Done {
        self.animation = Animation::of(act.program, list, index)?;
        Ok(())
    }

    /// One of the parts of a strip (`0x9877A`).
    pub fn cut(&mut self, act: &Act, list: u32, index: u8, row: u32) -> Done {
        self.animation = Animation::row(act.program, list, index.into(), row)?;
        Ok(())
    }

    /// How long a strip is until it repeats.
    pub fn length(&self) -> i32 {
        i32::from(i16::from_be_bytes(self.animation.mark)) << 16
    }

    pub fn put(&mut self, x: i16, y: i16) {
        (self.x, self.y) = (i32::from(x) * ONE, i32::from(y) * ONE);
    }

    /// It is drawn if its set is seen and it is not too far (`0x1B4D0`).
    pub fn draw(&mut self, act: &Act, set: usize) {
        let left = self.layer.map_or(0, |layer| act.origin(layer)[0]);
        let column = high(self.x).wrapping_sub(left).wrapping_add(0x40);
        self.is_drawn = act.world.seen == set && (0..=0x200).contains(&column);
    }

    /// The same, wherever it is (`0x1B4EC`).
    pub fn draw_anywhere(&mut self, act: &Act, set: usize) {
        self.is_drawn = act.world.seen == set;
    }

    fn list(&self, program: &Memory, world: &World) -> Result<Vec<Object>, DataError> {
        let piece = Piece {
            animation: self.animation,
            x: self.x,
            y: self.y,
            looks_right: self.is_turned,
            is_upside_down: self.is_upside_down,
            part: self.part,
            paint: self.paint.unwrap_or(Paint::Own),
            row: self.row,
            priority: self.priority,
            origin: self.layer.map_or([0; 2], |layer| world.origins[layer]),
        };
        let content = self.animation.content(program)?;
        if !self.grid.is_empty() {
            return Ok(piece.draw(&Sprite::with_places(program, content, &self.places())?));
        }
        let mut objects = piece.list(program)?;
        for worn in self.worn(program, world, &piece)? {
            objects.extend(worn.list(program)?);
        }
        Ok(objects)
    }

    /// A band that comes from one of the sides, and what is written in it (`0x98392`).
    fn band(&mut self, act: &mut Act) -> Done {
        const ACROSS: [u32; 2] = [Memory::encrypted(0x9_8440), Memory::encrypted(0x9_8470)];
        const UPRIGHT: [u32; 2] = [Memory::encrypted(0x9_84C6), Memory::encrypted(0x9_84F6)];
        /// Two of each kind go one way, and the other three the other way.
        const KINDS: u8 = 3;
        let is_upright = self.sub >= KINDS;
        let kind = self.sub % KINDS;
        let number = 2 * kind + self.way;
        // Which way it comes, and which way what it has goes.
        let (way, other) = if is_upright { (1, 0) } else { (0, 1) };
        if act.is_first {
            self.layer = Some(SECOND);
            self.part = STRIP_PART;
            let [paths, slides] = if is_upright { UPRIGHT } else { ACROSS };
            let [from, goal, speed, more] = act.words(paths, number.into())?;
            let [start, slide] = act.words(slides, kind.into())?;
            (self.speed[way], self.more[way], self.goal[way]) = (speed, more, goal);
            self.more[other] = slide;
            let start = i32::from(start) * ONE;
            let from = i32::from(from) * ONE;
            (self.x, self.y) = if is_upright { (start, from) } else { (from, start) };
            self.gone = start;
        } else if self.phase == 0 {
            let at = if is_upright { &mut self.y } else { &mut self.x };
            if run(at, &mut self.speed[way], self.more[way], self.goal[way]) {
                self.phase = 1;
                *at = i32::from(self.goal[way]) * ONE;
                act.signals()[3] |= 1 << number;
            }
        }
        let first = if is_upright { 4 } else { 0 };
        let slide = i32::from(self.more[other]) << 8;
        let who = act.world.who[0];
        match kind {
            0 => {
                // It goes on and on, part by part.
                const PARTS: i32 = 0xF_FFFF;
                let mut row = 0;
                if !act.is_first {
                    self.gone = (self.gone + slide).rem_euclid(self.length());
                    row = (self.gone >> 20 & 0x7F) as u32;
                    let at = self.gone & PARTS & !0xFFFF;
                    let to = if is_upright { &mut self.x } else { &mut self.y };
                    *to = at | *to & 0xFFFF;
                }
                self.cut(act, STRIPS, first + 2 + VERSION, row)?;
            }
            1 if act.is_first => self.cut(act, STRIPS, first + LANGUAGE, who.into())?,
            1 => {
                let length = self.length();
                let at = if is_upright { &mut self.x } else { &mut self.y };
                *at = (*at + slide).rem_euclid(length);
            }
            _ => {
                // Only what is in the picture of it, and there is more of it the farther it gets.
                let (far, most, index, last) = if is_upright {
                    let top = act.origin(SECOND)[1];
                    let y = high(self.y);
                    let far = if self.way == 0 { top + 0x100 - y } else { y - top };
                    (far, 0x100, 9, 3)
                } else {
                    let left = act.origin(SECOND)[0];
                    let x = high(self.x);
                    let far = if self.way == 0 { x - left } else { left + 0x180 - x };
                    (far, 0x180, 8, 5)
                };
                let is_other = self.way == 0;
                [self.is_turned, self.is_upside_down] =
                    [is_other && !is_upright, is_other && is_upright];
                let row = match far {
                    ..=0 => 0,
                    far if far > most => last,
                    far => ((far - 1) >> 6) as u32,
                };
                self.cut(act, STRIPS, index, row)?;
            }
        }
        self.draw(act, 0);
        Ok(())
    }

    /// The names of all of them, that go by behind who is seen (`0xA0204`), and the colors of what is behind.
    fn name(&mut self, act: &mut Act) -> Done {
        const COLORS: u32 = 0xA_039A;
        const TABLES: u32 = Memory::encrypted(0x1_B788);
        if self.sub == 0 {
            let is_new = if act.is_first {
                self.hue = Animation::of(act.program, COLORS, 0)?;
                true
            } else {
                self.hue.step(act.program)?
            };
            if is_new {
                let list = self.hue.content(act.program)?;
                change_colors(act.program, act.world.board.own_colors(), list, (TABLES, 0), 0)?;
            }
            return Ok(());
        }
        const RIGHT: i16 = 0x198;
        const DOWN: i32 = 0x1_8000;
        const FAST: i32 = 0x10_0000;
        const SLOW: i32 = 0x2_0000;
        const LASTS: u8 = 0xC;
        const GONE: i16 = -0x18;
        if act.is_first {
            self.part = STRIP_PART;
            self.put(RIGHT, 0);
            self.fast = [FAST, DOWN];
            self.cut(act, STRIPS, LANGUAGE, self.way.into())?;
        }
        let [speed, more] = &mut self.fast;
        self.x -= *speed;
        match self.phase {
            0 => {
                *speed -= *more;
                if *speed <= SLOW {
                    (*speed, self.phase, self.count) = (SLOW, 1, LASTS);
                }
            }
            1 => {
                self.count -= 1;
                if self.count == 0 {
                    self.phase = 2;
                }
            }
            _ => {
                *speed += *more;
                self.is_leaving = high(self.x) <= GONE;
            }
        }
        let length = self.length();
        self.y = (self.y + DOWN).rem_euclid(length);
        // That of who is seen is in front of them.
        const LIT: u8 = 1;
        let is_who = act.signals()[3] == self.way;
        self.row = if is_who { 0 } else { 2 };
        (self.priority, self.paint) =
            if is_who { (OVER, Some(Paint::Further(LIT))) } else { (UNDER, None) };
        self.draw(act, 0);
        Ok(())
    }

    /// Two characters and what comes with them (`0xA03D8`).
    fn figure(&mut self, act: &mut Act) -> Done {
        let [_, now, arg, way] = *act.signals();
        let is_turned = way & 1 != 0;
        let program = act.program;
        let row = u32::from(arg / 2);
        match self.sub {
            0 | 1 => {
                const PLACES: [u32; 2] = [Memory::encrypted(0xA_0512), Memory::encrypted(0xA_05FE)];
                const POSE: u8 = 0x2C;
                let is_first = self.sub == 0;
                let who = act.world.who[usize::from(self.sub)];
                if act.is_first {
                    self.layer = Some(SECOND);
                    self.is_turned = is_turned != is_first;
                    self.way = who;
                    self.part = part(program, who)?;
                    let list = long(program, long(program, ANIMATIONS + 4 * u32::from(who))?)?;
                    let [x, mut y] = act.words(PLACES[usize::from(self.sub)], row)?;
                    if is_first {
                        // There is something else after it.
                        [y, _] = y.to_be_bytes().map(i16::from);
                    } else {
                        const OTHER: u8 = 5;
                        self.paint = Some(Paint::Further(OTHER));
                    }
                    self.put(x, y);
                    self.show(act, list, POSE)?;
                    paint_figure(act, who, !is_first)?;
                } else if now != 0 && !is_first {
                    self.is_leaving = true;
                    return Ok(());
                } else if now != 0 && self.phase == 0 {
                    self.phase = 1;
                    self.layer = None;
                    self.priority = AMONG;
                    let [left, bottom] = act.origin(SECOND);
                    self.x -= i32::from(left) * ONE;
                    self.y -= i32::from(bottom) * ONE;
                }
                self.draw(act, 0);
            }
            // The shadow.
            2 => {
                const FLOOR: i16 = 0x28;
                let leader = &act.things[self.leader];
                if act.is_first {
                    (self.layer, self.row) = (Some(SECOND), 1);
                } else if now != 0 {
                    self.is_leaving = true;
                    return Ok(());
                }
                let shadow = scene::shadow_picture(program, leader.way, leader.animation.frame)?;
                let Some((picture, away)) = shadow else { return Ok(()) };
                let away = if leader.is_turned { -away } else { away };
                self.animation = Animation::at(program, picture)?;
                self.put(high(leader.x) + away, FLOOR);
                if leader.is_drawn {
                    self.draw(act, 0);
                }
            }
            // The edges that close.
            3 => {
                const PATHS: u32 = Memory::encrypted(0xA_073A);
                const PALETTE: u8 = 6;
                if act.is_first {
                    let [from, goal, speed, more] = act.words(PATHS, self.way.into())?;
                    self.part = STRIP_PART;
                    self.paint = Some(Paint::Only(PALETTE));
                    self.is_upside_down = self.way != 0;
                    (self.speed[1], self.more[1], self.goal[1]) = (speed, more, goal);
                    self.put(0xC0, from);
                    self.show(act, STRIPS, 9)?;
                } else if self.phase == 0 {
                    if now != 0 {
                        self.phase = 1;
                        self.priority = AMONG;
                    }
                } else if self.phase == 1 {
                    self.close();
                }
                self.draw(act, 0);
            }
            4 => {
                const PLACES: u32 = Memory::encrypted(0xA_0826);
                const SPARKS: u32 = 0x2E_50A0;
                if act.is_first {
                    let [x, y] = act.words(PLACES, row)?;
                    self.layer = Some(SECOND);
                    self.is_turned = is_turned;
                    self.paint = (!is_turned).then_some(Paint::Further(2));
                    self.put(x, y);
                    self.show(act, SPARKS, 5)?;
                    self.is_leaving = y == 0;
                } else if now != 0 || self.animation.is_over() {
                    self.is_leaving = true;
                    return Ok(());
                } else {
                    self.animation.step(program)?;
                }
                self.draw(act, 0);
            }
            // The same figure again, which gets away.
            5 => {
                const SPEEDS: u32 = Memory::encrypted(0xA_08F0);
                const FIRST: u8 = 3;
                let leader = &act.things[self.leader];
                if act.is_first {
                    if now == 0 {
                        self.is_ready = false;
                        return Ok(());
                    }
                    let [number, side] = [self.way & 0xF, self.way >> 4];
                    let [speed] = act.words(SPEEDS, number.into())?;
                    let is_back = (side != 0) != leader.is_turned;
                    self.speed[0] = if is_back { -speed } else { speed };
                    self.paint = Some(Paint::Further(number + FIRST));
                    self.row = 1;
                    (self.layer, self.priority, self.part) =
                        (leader.layer, leader.priority, leader.part);
                    self.animation = leader.animation;
                } else {
                    self.gone += i32::from(self.speed[0]) << 8;
                }
                self.is_turned = leader.is_turned;
                self.put(high(leader.x) + high(self.gone), high(leader.y));
                self.draw(act, 0);
            }
            // The portrait's edges.
            _ => {
                const PATHS: u32 = Memory::encrypted(0xA_0A1A);
                const LINE: [i16; 2] = [0x1C0, 0x380];
                if act.is_first {
                    if now != 2 {
                        self.is_ready = false;
                        return Ok(());
                    }
                    self.priority = AMONG;
                    self.part = STRIP_PART;
                    if self.sub == 6 {
                        self.layer = Some(SECOND);
                        self.put(LINE[0], LINE[1]);
                        return self.show(act, STRIPS, 0xA);
                    }
                    let [from, goal, speed, more] = act.words(PATHS, self.way.into())?;
                    (self.speed[1], self.more[1], self.goal[1]) = (speed, more, goal);
                    self.paint = Some(Paint::Only(self.way + 7));
                    self.put(0, from);
                    let who = act.world.who[0].into();
                    return self.cut(act, STRIPS, 4 + LANGUAGE, who);
                }
                if self.sub != 6 && self.phase == 0 {
                    self.close();
                }
                self.draw(act, 0);
            }
        }
        Ok(())
    }

    /// It goes up or down to its place (`0xA0772`).
    fn close(&mut self) {
        let has_come = run(&mut self.y, &mut self.speed[1], self.more[1], self.goal[1]);
        if has_come || self.speed[1] == 0 {
            self.phase += 1;
            self.y = i32::from(self.goal[1]) * ONE;
        }
    }

    /// What somebody has in the hand, or in the face (`0xB2D2A`). It is always the same picture, as they do not move.
    fn worn(
        &self,
        program: &Memory,
        world: &World,
        piece: &Piece,
    ) -> Result<Vec<Piece>, DataError> {
        const FIGURE: u8 = 0x32;
        const PLACES: u32 = Memory::encrypted(0xA_0512);
        const NUMBER: u32 = 0x12;
        const PAIRS: u32 = 0xB_1910;
        const KNIFE_FAR: i32 = 0x50;
        let mut all = Vec::new();
        if self.kind != FIGURE || self.sub != 0 {
            return Ok(all);
        }
        let [_, now, arg, _] = world.signals[0];
        let kind = byte(program, PLACES + 2 * u32::from(arg) + 3)?;
        let at = self.animation.frame + NUMBER;
        let first = u16::from(byte(program, at)?);
        let pair = PAIRS + 4 * u32::from(word(program, at)?);
        // What is in each hand of *Vega* depends on both.
        let found: &[(u32, u16)] = &match kind {
            1 if now == 0 => [(0x27_6258, first), (0, 0)],
            2 => [(0x25_A5C0, first), (0, 0)],
            3 if pair != PAIRS => {
                [(0x2B_634E, word(program, pair + 2)?), (0x2B_55B0, word(program, pair)?)]
            }
            _ => [(0, 0); 2],
        };
        for (list, number) in found.iter().filter(|one| one.1 != 0) {
            let animation = Animation::row(program, *list, (*number).into(), 0)?;
            let mut worn = Piece { animation, priority: OVER, ..piece.clone() };
            match kind {
                1 => worn.x += if self.is_turned { KNIFE_FAR } else { -KNIFE_FAR } * ONE,
                2 => worn.looks_right = false,
                _ => {}
            }
            all.push(worn);
        }
        Ok(all)
    }

    /// One of the three words of a sign, that shakes when it is its turn (`0xA0A90`).
    fn word(&mut self, act: &mut Act) -> Done {
        const PLACES: u32 = Memory::encrypted(0xA_0AF0);
        const WORDS: u32 = Memory::encrypted(0xA_0AFC);
        const USUAL: u8 = 0x14;
        const BIG: u8 = 0x13;
        let [_, now, way, half] = *act.signals();
        if act.is_first {
            let at = WORDS + 4 * u32::from(way + half) + u32::from(self.sub);
            self.option = byte(act.program, at)?;
        }
        let [mut x, mut y] = act.words(PLACES, self.sub.into())?;
        let (mut list, mut palette) = (USUAL, 1);
        if now == self.sub {
            let far = act.roll();
            (x, y) = (x + (far >> 4 & 7) - 4, y + (far & 7) - 4);
            (list, palette) = (BIG, 0);
        }
        if self.way != 0 {
            palette = 2;
        }
        self.paint = Some(Paint::Only(palette));
        self.put(x, y);
        self.cut(act, DRAWINGS, list, self.option.into())?;
        self.draw(act, 0);
        Ok(())
    }

    /// The parts of those that throw fire, which appear when the scene says it (`0xA0B9A`).
    fn light(&mut self, act: &mut Act) -> Done {
        const WHAT: u32 = Memory::encrypted(0xA_0C14);
        const ALWAYS: u8 = 8;
        if act.is_first {
            let [x, y, speed, more] = act.words(WHAT, self.sub.into())?;
            let [index, layer] = more.to_be_bytes();
            self.priority = AMONG;
            self.speed[1] = speed;
            self.layer = (layer / 4).checked_sub(1).map(usize::from);
            self.paint = (self.sub == ALWAYS).then_some(Paint::Only(0));
            self.put(x, y);
            return self.show(act, DRAWINGS, index);
        }
        if self.sub != ALWAYS && act.signals()[3] >> self.sub & 1 == 0 {
            return Ok(());
        }
        self.y += i32::from(self.speed[1]) << 8;
        self.animation.step(act.program)?;
        self.draw(act, 0);
        Ok(())
    }

    /// The name of the game, in one of its forms (`0xA0C96`).
    fn strip(&mut self, act: &mut Act) -> Done {
        if act.is_first {
            const FIRST: u8 = 0xB;
            self.part = 0;
            self.put(0xC0, 0x80);
            self.cut(act, STRIPS, FIRST + VERSION, self.sub.into())?;
        }
        self.draw(act, 0);
        Ok(())
    }
}

/// The colors of who is in front, or those of the other one (`0xA04EA` and `0xA05D0`).
fn paint_figure(act: &mut Act, who: u8, is_other: bool) -> Done {
    const COLORS: u32 = 0x32_C094;
    /// The second ones that each one has.
    const USUAL: u32 = 0x140;
    const FIVE: usize = 5;
    /// One of them has another kind of colors.
    const DAN: u8 = 0xC;
    const OF_DAN: u32 = 0x33_29D4;
    let own = u32::from(word(act.program, COLORS + 2 * u32::from(who))?);
    let from = if is_other && who == DAN {
        OF_DAN + USUAL + u32::from(word(act.program, OF_DAN + 2 * u32::from(who))?)
    } else {
        COLORS + USUAL + own
    };
    let (to, count) = if is_other { (FIVE, 1) } else { (0, FIVE) };
    act.world.board.paint(act.program, 0, to, from, count)
}

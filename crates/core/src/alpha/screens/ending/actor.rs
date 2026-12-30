//! Who and what is seen in an ending. Each one waits for its cue, moves in its own way, and goes away with another cue.

use super::{World, people, pictures, scenery, signs, sparks};
use crate::{
    DataError,
    alpha::{
        character::{long, word},
        fight::Random,
        scene::Paint,
        sprite::Sprite,
        stage::Animation,
    },
    rom::Memory,
    video::{FLIP_X, FLIP_Y, Object},
};
use alloc::vec::Vec;

/// How many there can be at once.
pub(super) const PLACES: usize = 32;
/// How far an address in 16 bits of fraction is from a place.
pub(super) const ONE: i32 = 1 << 16;
/// Bytes of a picture of the animations of the characters. Those of the rest have [`Animation::FRAME`].
const OWN_FRAME: u32 = 0x14;

/// The kinds that there are.
pub(super) mod kind {
    /// Something shines around somebody.
    pub const GLOW: u8 = 0x07;
    /// Colors that change.
    pub const COLORS: u8 = 0x48;
    pub const PICTURE: u8 = 0x49;
    pub const PORTRAIT: u8 = 0x4A;
    /// Somebody, as in the fights.
    pub const PERSON: u8 = 0x4B;
    /// What *Vega* has in the hand and in the face.
    pub const WORN: u8 = 0x4C;
    pub const SPARK: u8 = 0x4D;
    /// A part of a portrait.
    pub const PART: u8 = 0x4E;
    pub const SCENERY: u8 = 0x4F;
    pub const SIGN: u8 = 0x50;
}

/// Where the arguments with its cues are.
pub(super) const FIRST: usize = 0;
pub(super) const LAST: usize = 1;
pub(super) const A: usize = 2;
pub(super) const B: usize = 3;
pub(super) const C: usize = 4;
pub(super) const D: usize = 5;
pub(super) const E: usize = 6;
/// Whose animations it has.
pub(super) const WHO: usize = 7;

/// What it is doing in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum State {
    #[default]
    Waits,
    Acts,
    Leaves,
}

/// The bits of what it still has to get to.
pub(super) const ACROSS: u8 = 1;
pub(super) const UPWARDS: u8 = 2;
pub(super) const BOTH: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Actor {
    pub is_there: bool,
    /// It is seen in this step, and it was in the last one in which it could (`$1`).
    pub is_drawn: bool,
    pub is_seen: bool,
    pub kind: u8,
    pub sub: u8,
    pub state: State,
    pub phase: u8,
    /// It looks to the right (`$B`).
    pub is_turned: bool,
    pub is_upside_down: bool,
    /// How its palette is changed (`$C`), and the palette (`$D`).
    pub paint: u8,
    pub palette: u8,
    /// The layer that it moves with, counted by four (`$E`), and the line of the floor (`$26`).
    pub layer: u8,
    pub line: i16,
    /// Those with a higher one are farther (`$9`).
    pub row: u8,
    /// With 16 bits of fraction.
    pub x: i32,
    pub y: i32,
    pub priority: u16,
    pub part: u16,
    pub animation: Animation,
    /// How fast it goes across and upwards (`$40` and `$44`), and what is added to it (`$48` and `$4C`).
    pub speed: [i32; 2],
    pub more: [i32; 2],
    /// The speed at which it turns back (`$54` and `$50`).
    pub ends: [i32; 2],
    /// Which one of its kind it is (`$70`).
    pub option: u8,
    /// Where it stops (`$72` and `$74`), which some of them use for something else.
    pub goal: [i16; 2],
    /// It starts as one of the players was (`$76`): 1 for who has won.
    pub source: u8,
    /// Its cues, and other numbers (`$78`).
    pub args: [u8; 8],
    /// Who it goes with (`$36`).
    pub leader: u8,
    /// How many steps are left (`$3A`). Some use both bytes on their own.
    pub count: [u8; 2],
    /// What it still has to get to (`$3C`).
    pub aim: u8,
    /// Something that is remembered (`$31`, `$38`, `$39`, `$59`, `$5B`, `$5F`, `$67` and `$6A`).
    pub mark: u8,
    pub blink: [u8; 2],
    pub noted: u8,
    pub signal: u8,
    pub beat: u8,
    pub is_held: bool,
    pub other: bool,
    /// The row where it started (`$64`).
    pub floor: i16,
    /// How many steps are left for each layer to be darker (`$60`).
    pub lefts: [u8; 4],
    /// Where the lists of what somebody has in the hand are (`$6A` and `$60`).
    pub held: [u32; 2],
    /// Which of the trails it leaves or follows (`$60`).
    pub trail: u8,
    /// Another animation, of colors (`$50`).
    pub hue: Animation,
    /// The views that a layer has in turns (`$40` to `$56`).
    pub views: [[i16; 2]; 6],
    /// Colors that appear: where they are, how much of them is seen, and how fast (`$50`, `$58` and `$54`).
    pub shade: [u16; 3],
    pub shade_from: u32,
}

/// The high word of a place.
pub(super) fn high(place: i32) -> i16 {
    (place >> 16) as i16
}

/// The same place with another high word: the fraction is still there.
pub(super) fn put(place: &mut i32, to: i16) {
    *place = i32::from(to) << 16 | *place & 0xFFFF;
}

pub(super) fn wide(number: i16) -> i32 {
    i32::from(number) << 16
}

/// Those that there are.
#[derive(Clone)]
pub(super) struct Cast {
    pub actors: Vec<Actor>,
    /// The free places. The last one is the next to be taken.
    free: Vec<u8>,
    /// The last one that a list has brought.
    last: u8,
}

/// What they need to act.
pub(super) struct Act<'a> {
    pub program: &'a Memory,
    pub random: &'a mut Random,
    pub world: &'a mut World,
    pub cast: &'a mut Cast,
    /// Which one is acting.
    pub place: u8,
}

pub(super) type Done = Result<(), DataError>;

impl Cast {
    pub fn new() -> Self {
        Self {
            actors: alloc::vec![Actor::default(); PLACES],
            free: (0..PLACES as u8).collect(),
            last: 0,
        }
    }

    /// Everybody goes away, and nothing is left of them (`0x1C0BA`).
    pub fn clear(&mut self) {
        *self = Self { last: self.last, ..Self::new() };
    }

    pub fn free_places(&self) -> usize {
        self.free.len()
    }

    /// Takes a place, if there is any, with what is left of who was there.
    pub fn take(&mut self, kind: u8, sub: u8) -> Option<&mut Actor> {
        let actor = &mut self.actors[usize::from(self.free.pop()?)];
        actor.is_there = true;
        (actor.kind, actor.sub) = (kind, sub);
        Some(actor)
    }

    /// Frees one (`0x1C2DE`). Something is still left of it.
    fn drop(&mut self, place: u8) {
        let actor = &mut self.actors[usize::from(place)];
        *actor = Actor {
            is_there: false,
            is_drawn: false,
            is_seen: false,
            kind: 0,
            sub: 0,
            state: State::Waits,
            phase: 0,
            is_turned: false,
            is_upside_down: false,
            paint: 0,
            palette: 0,
            layer: 0,
            line: 0,
            row: 0,
            ..actor.clone()
        };
        self.free.push(place);
    }

    /// Brings those of a list (`0x27556`). Each one goes with the one before.
    pub fn bring(&mut self, program: &Memory, ending: u8, list: u8) -> Done {
        const LISTS: u32 = 0x2_765E;
        const RECORD: usize = 0x20;
        self.clear();
        let list_start = long(program, LISTS + 4 * u32::from(ending))?;
        let row = u32::from(list).wrapping_sub(1);
        let own = list_start + u32::from(word(program, list_start + 2 * row)?);
        for address in (own..).step_by(RECORD) {
            let record: [u8; RECORD] = program.bytes(address).ok_or(DataError { address })?;
            if record[0] & 0x80 != 0 {
                break;
            }
            let number = |at: usize| i16::from_be_bytes([record[at], record[at + 1]]);
            let place = self.free.last().copied();
            let leader = self.last;
            let Some(actor) = self.take(record[0], record[1]) else { break };
            actor.is_turned = record[2] & 1 != 0;
            actor.is_upside_down = record[2] & 2 != 0;
            actor.option = record[3];
            actor.priority = u16::from(record[4]) << 8;
            actor.row = record[5];
            actor.palette = record[6];
            actor.source = record[7];
            put(&mut actor.x, number(8));
            put(&mut actor.y, number(10));
            actor.goal = [number(12), number(14)];
            for (to, at) in actor.speed.iter_mut().chain(&mut actor.more).zip([16, 18, 20, 22]) {
                put(to, number(at));
            }
            actor.args.copy_from_slice(&record[24..]);
            actor.paint = 0xFF;
            actor.leader = leader;
            self.last = place.unwrap_or(0);
        }
        Ok(())
    }

    /// All of them act for a step (`0x3330E`).
    pub fn step(&mut self, program: &Memory, world: &mut World, random: &mut Random) -> Done {
        for place in 0..PLACES as u8 {
            let own = usize::from(place);
            if !self.actors[own].is_there {
                continue;
            }
            let mut actor = core::mem::take(&mut self.actors[own]);
            actor.is_drawn = false;
            let is_leaving = actor.state == State::Leaves;
            if !is_leaving {
                let act = &mut Act { program, random, world, cast: self, place };
                actor.step(act)?;
            }
            self.actors[own] = actor;
            if is_leaving {
                self.drop(place);
            }
        }
        Ok(())
    }

    /// The objects of one of the rows: the first ones are farther.
    pub fn list(&self, program: &Memory, world: &World, row: u8) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for actor in self.actors.iter().filter(|one| one.is_there && one.is_drawn && one.row == row)
        {
            objects.extend(actor.list(program, world)?);
        }
        Ok(objects)
    }
}

impl Act<'_> {
    pub fn leader(&mut self, actor: &Actor) -> &mut Actor {
        &mut self.cast.actors[usize::from(actor.leader)]
    }

    pub fn roll(&mut self) -> i16 {
        self.random.roll().into()
    }
}

impl Actor {
    fn step(&mut self, act: &mut Act) -> Done {
        if self.kind == kind::GLOW {
            return sparks::glow(self, act);
        }
        if self.state == State::Waits && !matches!(self.kind, kind::PORTRAIT | kind::SPARK) {
            // It cannot be seen until its cue.
            if !self.hears(act, FIRST) {
                return Ok(());
            }
        }
        match self.kind {
            kind::COLORS => pictures::colors(self, act),
            kind::PICTURE => pictures::step(self, act),
            kind::PORTRAIT => pictures::portrait(self, act),
            kind::PERSON => people::step(self, act),
            kind::WORN => sparks::worn(self, act),
            kind::SPARK => sparks::step(self, act),
            kind::PART => pictures::part(self, act),
            kind::SCENERY => scenery::step(self, act),
            kind::SIGN => signs::step(self, act),
            _ => Ok(()),
        }
    }

    /// Whether the cue that one of its arguments says has already come.
    pub(super) fn hears(&self, act: &Act, argument: usize) -> bool {
        i16::from(self.args[argument]) <= act.world.cue
    }

    /// The last of its cues has come, so it leaves.
    pub fn has_to_leave(&mut self, act: &Act) -> bool {
        let has = self.hears(act, LAST);
        if has {
            self.leave();
        }
        has
    }

    pub fn leave(&mut self) {
        self.state = State::Leaves;
    }

    pub fn next(&mut self) {
        self.phase += 1;
    }

    /// Its speeds come in 256 parts (`0xAA5D2`).
    pub fn scale(&mut self) {
        self.speed.iter_mut().chain(&mut self.more).for_each(|one| *one = scaled(*one));
    }

    /// It is seen in this step.
    pub fn draw(&mut self) {
        self.is_drawn = true;
        self.is_seen = true;
    }

    /// The same, if it is not too far (`0x1B4D0`).
    pub fn draw_near(&mut self, act: &Act) {
        self.is_seen = (0..=0x200).contains(&(self.column(act) + 0x40));
        self.is_drawn = self.is_seen;
    }

    /// Where it is, from the left of the picture.
    pub fn column(&self, act: &Act) -> i16 {
        high(self.x).wrapping_sub(act.world.origin(self.layer)[0])
    }

    pub fn show(&mut self, program: &Memory, list: u32, index: u8) -> Done {
        self.animation = Animation::of(program, list, index)?;
        Ok(())
    }

    pub fn animate(&mut self, program: &Memory) -> Done {
        self.animation.step(program).map(|_| ())
    }

    /// The same for the animations of the characters (`0x1B692`).
    pub fn animate_body(&mut self, program: &Memory) -> Done {
        self.animation.step_by(program, OWN_FRAME).map(|_| ())
    }

    pub fn count_word(&self) -> i16 {
        i16::from_be_bytes(self.count)
    }

    pub fn wait(&mut self, steps: i16) {
        self.count = steps.to_be_bytes();
    }

    /// One step less in the word. It says whether there were none.
    pub fn count_down(&mut self) -> bool {
        let left = self.count_word().wrapping_sub(1);
        self.wait(left);
        left < 0
    }

    /// The same in one of the bytes.
    pub fn count_byte(&mut self, which: usize) -> bool {
        self.count[which] = self.count[which].wrapping_sub(1);
        self.count[which] >= 0x80
    }

    /// `0x1B0C4`.
    pub fn run(&mut self) {
        self.slide();
        self.rise();
    }

    pub fn slide(&mut self) {
        self.x = self.x.wrapping_add(self.speed[0]);
        self.speed[0] = self.speed[0].wrapping_add(self.more[0]);
    }

    pub fn rise(&mut self) {
        self.y = self.y.wrapping_add(self.speed[1]);
        self.speed[1] = self.speed[1].wrapping_add(self.more[1]);
    }

    /// It goes up and down (`0xA71CC`), from [`float`](Self::float).
    pub fn swing(&mut self) {
        self.y = self.y.wrapping_add(self.speed[1]);
        turn_back(&mut self.speed[1], &mut self.more[1], &mut self.ends[1]);
    }

    /// The same only with the speed (`0xABF7A`).
    pub fn swing_speed(&mut self) {
        turn_back(&mut self.speed[1], &mut self.more[1], &mut self.ends[1]);
    }

    /// It goes to one side and to the other (`0xA7196`), from [`sway`](Self::sway).
    pub fn swing_across(&mut self) {
        self.x = self.x.wrapping_add(self.speed[0]);
        turn_back(&mut self.speed[0], &mut self.more[0], &mut self.ends[0]);
    }

    pub fn float(&mut self) {
        self.ends[1] = self.speed[1].wrapping_neg();
    }

    pub fn sway(&mut self) {
        self.ends[0] = self.speed[0].wrapping_neg();
    }

    /// Whether it has got across to where it goes, or it does not have to (`0xA7202`).
    pub fn arrives_across(&mut self) -> bool {
        arrive(&mut self.aim, ACROSS, self.speed[0], self.more[0], &mut self.x, self.goal[0])
    }

    /// The same upwards (`0xA723C`).
    pub fn arrives_upwards(&mut self) -> bool {
        arrive(&mut self.aim, UPWARDS, self.speed[1], self.more[1], &mut self.y, self.goal[1])
    }

    /// It comes back down after the last jump. Both numbers count as positive.
    pub fn has_fallen(&self) -> bool {
        self.floor as u16 >= high(self.y) as u16
    }

    pub fn object_paint(&self) -> Paint {
        match self.paint {
            0 => Paint::Own,
            0x80.. => Paint::Further(self.palette),
            _ => Paint::Only(self.palette),
        }
    }

    pub fn list(&self, program: &Memory, world: &World) -> Result<Vec<Object>, DataError> {
        const LEFT: i16 = 0x40;
        const BOTTOM: i16 = 0x100;
        const PRIORITY: u16 = 0xE000;
        let sprite = Sprite::read(program, self.animation.content(program)?)?;
        let [left, bottom] = world.origin(self.layer);
        let x = high(self.x).wrapping_sub(left).wrapping_add(LEFT);
        let y = bottom.wrapping_sub(high(self.y)).wrapping_add(BOTTOM);
        let flip =
            if self.is_turned { FLIP_X } else { 0 } | if self.is_upside_down { FLIP_Y } else { 0 };
        let mut objects = sprite.compose((x, y), flip, self.part);
        for object in &mut objects {
            object.x |= self.priority & PRIORITY;
            object.attributes = self.object_paint().apply(object.attributes);
        }
        Ok(objects)
    }
}

pub(super) fn scaled(speed: i32) -> i32 {
    i32::from(high(speed)) << 8
}

/// The speed changes, and once it is that of the end, it starts to change to the other one.
pub(super) fn turn_back(speed: &mut i32, more: &mut i32, end: &mut i32) {
    *speed = speed.wrapping_add(*more);
    let is_past =
        if *more >= 0 { *end <= *speed } else { end.wrapping_neg() <= speed.wrapping_neg() };
    if is_past {
        *speed = *end;
        *more = more.wrapping_neg();
        *end = end.wrapping_neg();
    }
}

fn arrive(aim: &mut u8, bit: u8, speed: i32, more: i32, place: &mut i32, goal: i16) -> bool {
    if *aim & bit == 0 {
        return true;
    }
    if speed | more != 0 {
        let at = high(*place);
        let is_there = if speed >= 0 { goal <= at } else { at <= goal };
        if !is_there {
            return false;
        }
        put(place, goal);
    }
    *aim &= !bit;
    true
}

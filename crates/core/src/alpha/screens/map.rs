//! Where the next opponent is (`0x1EC32`): a map of the world with those who have already been beaten, and then the portrait of who plays.

use super::{
    Contender,
    backdrop::put_colors_of,
    piece::{self, COMMON, ONE, PORTRAITS, Path, Piece, Trip, put_colors},
};
use crate::{
    DataError,
    alpha::{
        character::{Character, long, word},
        scene::{OVER_ALL, Paint},
        sprite::{ADDED_PART, ADDED_TILES, Block, Sprite},
        stage::Animation,
    },
    rom::Memory,
    video::Object,
};
use alloc::vec::Vec;

/// What the map tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// Who plays, and at which side.
    pub player: Contender,
    /// Who fights with them, and whether they are the first one of both.
    pub friend: Option<(Contender, bool)>,
    /// The side where they are.
    pub side: u8,
    /// Its background.
    pub look: u8,
    /// Everybody that they have to beat, in order, and how many they have already beaten.
    pub opponents: Vec<u8>,
    /// How many of them have been beaten.
    pub beaten: u8,
    /// Where the next fight is, and where the last one was.
    pub stages: [u8; 2],
}

impl Route {
    /// The place of the last opponent.
    fn last(&self) -> usize {
        self.opponents.len().saturating_sub(1)
    }
}

/// The lists with the names of the places and the map, and with the strips.
const PLACES: u32 = 0x2F_357A;
const STRIPS: u32 = 0x8_EF60;
/// What moves with each layer counts from here.
const FIRST_LAYER: [i16; 2] = [0, 0x100];
const SECOND_LAYER: [i16; 2] = [0x40, 0x300];
const THIRD_LAYER: [i16; 2] = [0x40, 0x700];
const ORIGIN: [i16; 2] = [0; 2];
/// For the hardware.
const UNDER_SOME: u16 = 0xA000;
const UNDER_MOST: u16 = 0x6000;

/// What there is, with the bit that says that it has come, or that it has gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The lines that look for the place.
    Aim(Aim),
    /// The name of who plays, up and up.
    Name,
    /// The two layers of the map.
    World(Cycles),
    /// The name of the place.
    Place,
    /// Behind the opponents, their numbers, and something that goes down.
    Column,
    Numbers,
    Falling,
    /// Those who have been beaten, and how many are already seen.
    Beaten {
        left: u8,
        seen: u8,
    },
    /// Who comes now.
    Next,
    Portrait,
    /// The one of the friend, behind it.
    Friend,
    /// What goes across behind the portrait.
    Crossing(u8),
}

/// The lines that look for the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Aim {
    state: AimState,
    left: u8,
    /// Its picture (`0x8DEEE`) and how long it is seen.
    picture: u8,
    seen: u8,
    has_come: [bool; 2],
    trips: [Trip; 2],
    /// The place is not in the map.
    is_nowhere: bool,
    /// It is not seen in this step.
    is_off: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AimState {
    Waits,
    Goes,
    Blinks,
    Stays,
    Leaves,
}

/// Two palettes that change.
type Cycles = [Cycle; 2];

/// A palette that takes some colors, one after the other (`0x8ECFE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cycle {
    /// Where the list of colors is.
    from: u32,
    left: u16,
    index: u32,
    /// The palette, and where its colors are.
    palette: usize,
    colors: u32,
}

impl Cycle {
    fn new(program: &Memory, number: u32) -> Result<Self, DataError> {
        const LISTS: u32 = Memory::encrypted(0x8_ED4E);
        let from = LISTS + u32::from(word(program, LISTS + 2 * number)?);
        let mut cycle = Self { from, left: 1, index: 0, palette: 0, colors: 0 };
        cycle.step(program)?;
        Ok(cycle)
    }

    fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        const COLORS: u32 = 0x35_CC34;
        const NONE: u16 = 0x8000;
        self.left -= 1;
        if self.left != 0 {
            return Ok(());
        }
        self.left = word(program, self.from)?;
        self.palette = usize::from(word(program, self.from + 2)? / 32);
        let mut next = word(program, self.from + 4 + 2 * self.index)?;
        if next & NONE != 0 {
            self.index = 0;
            next = word(program, self.from + 4)?;
        }
        self.index += 1;
        self.colors = COLORS + u32::from(next);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Until this phase of the map.
    Waits(i8),
    Comes,
    Stays,
    Leaves,
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Thing {
    kind: Kind,
    state: State,
    piece: Piece,
    trip: Trip,
    /// How it leaves.
    back: Trip,
    is_seen: bool,
    bit: u8,
    waited: u8,
    /// How far what goes round and round is.
    round: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Until these ones have come.
    Phase,
    /// The portrait comes with its layer.
    Rises,
    Stays,
    Falls,
    Ends,
    Over,
}

/// The screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    route: Route,
    things: Vec<Thing>,
    step: Step,
    /// Which things come now (`$12`), or a negative number if they leave.
    phase: i8,
    /// What has already come, or gone (`$13`).
    come: u8,
    left: u8,
    /// How far the first layer is, with 16 bits of fraction, and how fast it goes.
    height: i32,
    speed: i32,
    is_hurried: bool,
    /// It has two pictures, one in each step.
    is_other: bool,
}

/// What each phase waits for.
const PHASES: [u8; 5] = [0b11, 0b11, 0b1111, 0x20, 0x40];
const LEAVES: i8 = -1;

impl Map {
    /// The one for the next fight. A strip has two ways, one picture after the other.
    pub fn new(program: &Memory, route: Route, way: u8) -> Result<Self, DataError> {
        const BOTTOM: i32 = 0x100;
        const SPEED: i32 = -0x1E_1E1E;
        let map = Self {
            things: things(program, &route, way & 1)?,
            route,
            step: Step::Phase,
            phase: 0,
            come: 0,
            left: 0,
            height: BOTTOM * ONE,
            speed: SPEED,
            is_hurried: false,
            is_other: true,
        };
        Ok(map)
    }

    /// Whether nothing is left.
    pub fn is_over(&self) -> bool {
        self.step == Step::Over
    }

    /// Where the first layer of the background is (`$214`).
    pub fn height(&self) -> i16 {
        (self.height >> 16) as i16
    }

    /// Whether it is the turn of the second picture of the [backdrop](super::Backdrop).
    pub fn is_other(&self) -> bool {
        self.is_other
    }

    /// Goes on for a step.
    pub fn step(&mut self, program: &Memory, is_pressed: bool) -> Result<(), DataError> {
        const LAST: i8 = PHASES.len() as i8;
        const FASTER: i32 = 0x1_E1E1;
        const STAYS: u8 = 0xC0;
        const TOP: i32 = 0x100 * ONE;
        const ALL: u8 = 0xFF;
        match self.step {
            Step::Phase | Step::Rises if is_pressed => {
                self.is_hurried = true;
                self.stay(STAYS);
            }
            Step::Phase => {
                if self.come == PHASES[self.phase as usize] {
                    self.phase += 1;
                    self.come = 0;
                    if self.phase == LAST {
                        self.step = Step::Rises;
                    }
                }
            }
            Step::Rises => {
                self.height += self.speed;
                self.speed += FASTER;
                if self.height >> 16 <= 0 {
                    self.stay(STAYS);
                }
            }
            Step::Stays => {
                self.left -= 1;
                if is_pressed || self.left == 0 {
                    self.step = Step::Falls;
                    self.phase = LEAVES;
                    self.come = 0;
                }
            }
            Step::Falls => {
                const BIT: u8 = 0x80;
                self.height += self.speed;
                self.speed += FASTER;
                if self.height >= TOP {
                    self.height = TOP;
                    self.come |= BIT;
                    self.step = Step::Ends;
                }
            }
            Step::Ends => {
                if self.come == ALL {
                    self.step = Step::Over;
                    self.things.clear();
                }
            }
            Step::Over => {}
        }
        self.is_other = !self.is_other;
        let origin = [FIRST_LAYER[0], self.height()];
        for thing in self.things.iter_mut().rev() {
            if matches!(thing.kind, Kind::Portrait | Kind::Friend | Kind::Crossing(_)) {
                thing.piece.origin = origin;
            }
            thing.step(program, &self.route, self.phase, &mut self.come, self.is_hurried)?;
        }
        Ok(())
    }

    fn stay(&mut self, steps: u8) {
        self.step = Step::Stays;
        self.left = steps;
        self.height = 0;
        self.speed = 0;
        self.come = 0;
    }

    /// The objects that draw it.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for thing in self.things.iter().rev().filter(|one| one.is_seen) {
            match thing.picture(program, &self.route)? {
                Some(picture) => objects.extend(thing.piece.draw(&picture)),
                None => objects.extend(piece::list(program, core::iter::once(&thing.piece))?),
            }
        }
        Ok(objects)
    }

    /// Puts its colors over the ones that there are (`0x1F07A`).
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        put_colors_of(program, colors, self.route.look)?;
        self.route.player.paint(program, colors, 0)?;
        if let Some((friend, _)) = self.route.friend {
            friend.paint(program, colors, FRIEND_COLORS)?;
        }
        for thing in self.things.iter().rev() {
            if let Kind::World(cycles) = thing.kind {
                for cycle in cycles {
                    put_colors(program, colors, cycle.palette, cycle.colors, 1)?;
                }
            }
        }
        Ok(())
    }
}

/// How high the number of a place in the list is (`0x8EC76`).
fn column(place: usize) -> i16 {
    0x80 - 8 * place as i16
}

/// Where each stage is in the map.
fn place(program: &Memory, stage: u8) -> Result<[i16; 2], DataError> {
    const PLACES: u32 = Memory::encrypted(0x8_DF4A);
    let at = PLACES + 4 * u32::from(stage);
    Ok([word(program, at)? as i16, word(program, at + 2)? as i16])
}

/// Those that are nowhere in the map.
fn is_nowhere(stage: u8) -> bool {
    matches!(stage, 10 | 21 | 23 | 30 | 31)
}

/// The palette of the portrait of a friend.
const FRIEND_COLORS: usize = 4;

impl Thing {
    /// One that comes in a phase, or that is already coming.
    fn new(kind: Kind, phase: i8, bit: u8, animation: Animation, at: [i16; 2]) -> Self {
        let state = if phase < 0 { State::Comes } else { State::Waits(phase) };
        let still = Trip::default();
        let piece = Piece::new(animation, at, PORTRAITS);
        Self {
            kind,
            state,
            piece,
            trip: still,
            back: still,
            is_seen: false,
            bit,
            waited: 0,
            round: 0,
        }
    }

    fn with(mut self, trip: Trip, back: Trip) -> Self {
        (self.trip, self.back) = (trip, back);
        self
    }
}

/// All that there is, from what is in front to what is behind.
fn things(program: &Memory, route: &Route, way: u8) -> Result<Vec<Thing>, DataError> {
    let side = usize::from(route.side & 1);
    let last = route.last();
    let of = |list, index, row| Animation::row(program, list, index, row);
    let empty = Animation::default();
    let across = |speed, more, stops| Trip { is_across: true, speed, more, stops };
    let mut things = Vec::new();

    // Who comes now, and the numbers of all of them.
    const NEXT: [Path; 2] = [[0x1D0, 0x150, -0x800, 0], [-0x50, 0x30, 0x800, 0]];
    const LEAVE: [(i16, i16); 2] = [(-0x2B4, -0x20), (0x2B4, 0x1A0)];
    let leaves = across(0, LEAVE[side].0, LEAVE[side].1);
    let height = column(last) + 0x10 * i16::from(route.beaten);
    let (at, trip) = Trip::across(NEXT[side], height);
    things.push(Thing::new(Kind::Next, 4, 6, empty, at).with(trip, leaves));
    const COLUMN: [Path; 2] = [[-0x20, 0x150, 0x2B4B, -0x2B4], [0x1A0, 0x30, -0x2B4B, 0x2B4]];
    let in_column = |kind, bit, animation, height| {
        let (at, trip) = Trip::across(COLUMN[side], height);
        let back = Trip { speed: 0, stops: at[0], ..trip };
        Thing::new(kind, 2, bit, animation, at).with(trip, back)
    };
    let height = if last & 1 == 0 { 0x88 } else { 0x80 };
    things.push(in_column(Kind::Column, 0, of(STRIPS, 5, 0)?, height));
    things.push(in_column(Kind::Numbers, 1, empty, column(last)));
    const MARKS: [i16; 2] = [0x150, 0x30];
    let kind = Kind::Beaten { left: 0x10, seen: 0 };
    let marks = Thing::new(kind, 3, 5, empty, [MARKS[side], column(last)]);
    things.push(marks.with(Trip::default(), leaves));
    things.push(in_column(Kind::Falling, 2, of(STRIPS, 4, 0)?, 0));

    // Who plays.
    const PORTRAIT: [i16; 2] = [0x40, 0x140];
    const PORTRAIT_HEIGHT: i16 = 0xD0;
    const LISTS: u32 = 0x30_1FA2;
    const FIRST: u32 = 7;
    let portrait = |kind, character: Character, x| {
        let list = FIRST + 2 * character.style.colors();
        let animation = of(LISTS, list, character.index.into())?;
        Ok::<_, DataError>(Thing::new(kind, 5, 0, animation, [x, PORTRAIT_HEIGHT]))
    };
    things.push(portrait(Kind::Portrait, route.player.character, PORTRAIT[side])?);
    if let Some((friend, _)) = route.friend {
        const PORTRAIT: [i16; 2] = [0x80, 0x100];
        let mut thing = portrait(Kind::Friend, friend.character, PORTRAIT[side])?;
        thing.piece.paint = Paint::Further(FRIEND_COLORS as u8);
        things.push(thing);
    }
    let animation = of(STRIPS, way.into(), 0)?;
    let mut crossing = Thing::new(Kind::Crossing(way), 5, 0, animation, [0, PORTRAIT_HEIGHT]);
    crossing.round = ROW;
    things.push(crossing);

    // Where they go.
    const PLACE: [i16; 2] = [0x78, 0x108];
    let (at, trip) = Trip::upright([PLACE[side], 0x11E, -0x1A5A, 0x1A5], 0x3E);
    let back = Trip { speed: 0, stops: at[1], ..trip };
    let animation = of(PLACES, 2 + side as u32, route.stages[0].into())?;
    let mut name = Thing::new(Kind::Place, 2, 3, animation, at).with(trip, back);
    name.piece.part = COMMON;
    things.push(name);
    const NAMES: [[Path; 2]; 2] = [
        [[-8, 0x18, 0x3C3, -0x3C], [0x188, 0x168, -0x3C3, 0x3C]],
        // The one of the second of two friends.
        [[-8, 0x28, 0x5C5, -0x5C], [0x188, 0x158, -0x5C5, 0x5C]],
    ];
    let is_second = route.friend.is_some_and(|(_, is_first)| is_first);
    let names = core::iter::once((route.player, is_second))
        .chain(route.friend.map(|(friend, is_first)| (friend, !is_first)));
    for (one, is_second) in names {
        let (at, trip) = Trip::across(NAMES[usize::from(is_second)][side], 0);
        let back = Trip { speed: 0, stops: at[0], ..trip };
        let animation = of(STRIPS, 3, one.character.index.into())?;
        things.push(Thing::new(Kind::Name, LEAVES, 1, animation, at).with(trip, back));
    }
    let from = if is_nowhere(route.stages[1]) { route.stages[0] } else { route.stages[1] };
    let (from, to) = (place(program, from)?, place(program, route.stages[0])?);
    let trips = [0, 1].map(|at| {
        // They stop in 33 steps, or before.
        let far = i32::from(to[at] - from[at]) << 16;
        let [speed, more] = [far * 32, -far].map(|far| (far / 0x2_1000) as i16);
        Trip { is_across: at == 0, speed, more, stops: to[at] }
    });
    let aim = Aim {
        state: AimState::Waits,
        left: 8,
        picture: 0,
        seen: 0,
        has_come: [false; 2],
        trips,
        is_nowhere: is_nowhere(route.stages[0]),
        is_off: false,
    };
    let mut aim = Thing::new(Kind::Aim(aim), LEAVES, 0, empty, from);
    aim.is_seen = !is_nowhere(route.stages[0]);
    things.push(aim);
    for (layer, height) in [0x380, 0x780].into_iter().enumerate() {
        let number = 4 * u32::from(route.look) + layer as u32;
        let kind = Kind::World([Cycle::new(program, number)?, Cycle::new(program, number + 2)?]);
        let animation = of(PLACES, 4 + layer as u32, route.stages[0].into())?;
        let mut world = Thing::new(kind, 1, layer as u8, animation, [0x100, height]);
        world.piece.part = COMMON;
        things.push(world);
    }
    for thing in &mut things {
        (thing.piece.priority, thing.piece.origin) = match thing.kind {
            Kind::Aim(_) => (UNDER_SOME, SECOND_LAYER),
            Kind::Name => (UNDER_SOME, ORIGIN),
            Kind::World(_) if thing.bit == 0 => (UNDER_SOME, SECOND_LAYER),
            Kind::World(_) => (UNDER_MOST, THIRD_LAYER),
            _ => (OVER_ALL, ORIGIN),
        };
        let is_portrait = matches!(thing.kind, Kind::Portrait | Kind::Friend);
        thing.piece.looks_right = is_portrait && side == 0;
    }
    Ok(things)
}

/// The rows of a list where a strip goes on.
const ROW: i16 = 0x10;

impl Thing {
    fn step(
        &mut self,
        program: &Memory,
        route: &Route,
        phase: i8,
        come: &mut u8,
        is_hurried: bool,
    ) -> Result<(), DataError> {
        let own = 1 << self.bit;
        if let Kind::Aim(aim) = &mut self.kind {
            if self.state != State::Gone {
                let is_over = aim.step(&mut self.piece, phase, is_hurried);
                self.is_seen = !aim.is_nowhere && !aim.is_off;
                if is_over {
                    *come |= own;
                    if aim.state == AimState::Leaves {
                        self.state = State::Gone;
                    }
                }
            } else {
                self.is_seen = false;
            }
            return Ok(());
        }
        let is_whole = matches!(self.kind, Kind::Portrait | Kind::Friend | Kind::Crossing(_));
        match self.state {
            State::Waits(needs) => {
                // What the portrait has moves with its layer, so it does not come on its own.
                if is_hurried {
                    self.arrive(route);
                } else if phase == needs {
                    self.state = State::Comes;
                }
                if is_whole && self.state != State::Waits(needs) {
                    self.state = State::Stays;
                }
                return Ok(());
            }
            State::Comes => {
                let has_come = is_hurried || self.come(route);
                if has_come {
                    self.arrive(route);
                    *come |= own;
                }
            }
            State::Stays => {
                if phase < 0 && (!is_whole || *come & 0x80 != 0) {
                    self.trip = self.back;
                    self.state = if self.trip.more == 0 { State::Gone } else { State::Leaves };
                    if matches!(self.kind, Kind::World(_)) && self.bit == 0 {
                        const FIRST: u8 = 1 << 2;
                        *come |= FIRST;
                    }
                }
            }
            State::Leaves => {
                if self.trip.step(&mut self.piece) {
                    self.state = State::Gone;
                    match self.kind {
                        Kind::Column => *come |= 1 << 4,
                        Kind::Numbers | Kind::Falling => {}
                        _ => *come |= own,
                    }
                }
            }
            State::Gone => {
                self.is_seen = false;
                return Ok(());
            }
        }
        self.is_seen = true;
        // How long the strip is.
        let size = i16::from_be_bytes(self.piece.animation.mark).max(1);
        match &mut self.kind {
            Kind::Name => {
                self.round = (self.round - 1).rem_euclid(size);
                self.piece.y = i32::from(self.round) * ONE;
            }
            Kind::Falling => {
                self.round = (self.round + 1).rem_euclid(size);
                self.piece.y = i32::from(self.round % ROW) * ONE;
                let row = (self.round / ROW) as u32;
                self.piece.animation = Animation::row(program, STRIPS, 4, row)?;
            }
            Kind::Crossing(way) => {
                self.round = (self.round - 1).rem_euclid(size);
                self.piece.x = i32::from(self.round % ROW) * ONE;
                let row = (self.round / ROW) as u32;
                self.piece.animation = Animation::row(program, STRIPS, (*way).into(), row)?;
            }
            Kind::World(cycles) => {
                for cycle in cycles {
                    cycle.step(program)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// It says whether it is already there.
    fn come(&mut self, route: &Route) -> bool {
        match &mut self.kind {
            Kind::World(_) => {
                self.waited += 1;
                self.waited == 0x10
            }
            Kind::Beaten { left, seen } => {
                *left -= 1;
                if *left == 0 {
                    *left = 4;
                    *seen = (*seen + 1).min(route.last() as u8 + 1);
                }
                *seen >= route.beaten
            }
            _ => self.trip.step(&mut self.piece),
        }
    }

    fn arrive(&mut self, route: &Route) {
        self.state = State::Stays;
        if self.trip != Trip::default() {
            self.trip.end(&mut self.piece);
        }
        if let Kind::Beaten { seen, .. } = &mut self.kind {
            *seen = route.beaten;
        }
    }

    /// Its picture, if it is made here and not in the program.
    fn picture(&self, program: &Memory, route: &Route) -> Result<Option<Sprite>, DataError> {
        const SIDES: u32 = 0x9_015A;
        const SIDE_BYTES: u32 = 0x30;
        let side = u32::from(route.side & 1);
        let place = |at: u32| -> Result<[i16; 2], DataError> {
            Ok([word(program, at)? as i16, word(program, at + 2)? as i16])
        };
        let block = |[x, y]: [i16; 2], code: u16, attributes| Block {
            x,
            y,
            code: code.wrapping_add(ADDED_TILES),
            attributes,
        };
        let mut blocks = Vec::new();
        match self.kind {
            Kind::Aim(aim) => aim.draw(program, &self.piece, &mut |at, code, attributes| {
                blocks.push(block(at, code, attributes));
            })?,
            Kind::Numbers => {
                const FIRST: u16 = 0x7C2;
                const ATTRIBUTES: u16 = 0xA;
                for (at, code) in (0..=route.last() as u32).zip(FIRST..) {
                    let place = place(SIDES + SIDE_BYTES * side + 4 * at)?;
                    blocks.push(block(place, code, ATTRIBUTES));
                }
            }
            Kind::Beaten { seen, .. } => {
                const PLACES: u32 = SIDES + 2 * SIDE_BYTES;
                const NAMES: u32 = Memory::encrypted(0x8_E7E4);
                const NOBODY: u16 = 0x7AA;
                const ATTRIBUTES: u16 = 0x30C;
                for (at, who) in route.opponents.iter().enumerate() {
                    let code = if at < usize::from(seen.min(route.beaten)) {
                        word(program, NAMES + 2 * u32::from(*who))?
                    } else {
                        NOBODY
                    };
                    blocks.push(block(place(PLACES + 4 * at as u32)?, code, ATTRIBUTES));
                }
            }
            Kind::Next => {
                const PLACES: u32 = SIDES + 3 * SIDE_BYTES;
                const CODES: u32 = Memory::encrypted(0x8_EA40);
                const NAMES: u32 = CODES + 0x70;
                /// Those whose name is longer.
                const LONG: u32 = Memory::encrypted(0x8_EAF4);
                const ENDS: [[u16; 2]; 2] = [[0x7B4, 0x7B4], [0x7B2, 0x7B3]];
                let who = u32::from(route.opponents[usize::from(route.beaten).min(route.last())]);
                let number = word(program, CODES + 2 * u32::from(route.beaten) + 0x18 * side)?;
                let is_long = long(program, LONG)? >> (who & 31) & 1 != 0;
                let [left, right] = ENDS[usize::from(is_long)];
                let name = word(program, NAMES + 2 * who)?;
                let all = [(number, 0x10B), (left, 0xB), (name, 0x30B), (right, 0xB)];
                for (at, (code, attributes)) in (0..).zip(all) {
                    blocks.push(block(place(PLACES + 0x10 * side + 4 * at)?, code, attributes));
                }
            }
            _ => return Ok(None),
        }
        Ok(Some(Sprite { x: 0, y: 0, part: Some(ADDED_PART), blocks }))
    }
}

impl Aim {
    /// It says whether it is already there, or whether it has gone.
    fn step(&mut self, piece: &mut Piece, phase: i8, is_hurried: bool) -> bool {
        const BLINKS: u8 = 0x10;
        self.is_off = false;
        if is_hurried && matches!(self.state, AimState::Waits | AimState::Goes | AimState::Blinks) {
            self.trips.iter().for_each(|trip| trip.end(piece));
            self.state = AimState::Stays;
            self.show(0);
            return false;
        }
        match self.state {
            AimState::Waits => {
                self.left -= 1;
                if self.left == 0 {
                    self.state = AimState::Goes;
                }
            }
            AimState::Goes => {
                for (trip, has_come) in self.trips.iter_mut().zip(&mut self.has_come) {
                    if !*has_come && trip.step(piece) {
                        trip.end(piece);
                        *has_come = true;
                    }
                }
                if self.has_come == [true; 2] {
                    self.state = AimState::Blinks;
                    self.left = BLINKS;
                    self.show(0);
                }
            }
            AimState::Blinks => {
                self.left -= 1;
                let has_come = self.left == 0;
                if has_come {
                    self.state = AimState::Stays;
                }
                self.blink();
                return has_come;
            }
            AimState::Stays => {
                if phase < 0 {
                    self.state = AimState::Leaves;
                    self.left = BLINKS;
                }
                self.blink();
            }
            AimState::Leaves => {
                self.left -= 1;
                self.is_off = self.left & 1 != 0;
                if !self.is_off {
                    self.blink();
                }
                return self.left == 0;
            }
        }
        false
    }

    /// Puts one of its pictures, which last different times.
    fn show(&mut self, picture: u8) {
        const TIMES: [u8; 8] = [8, 4, 5, 6, 7, 8, 9, 0xFF];
        self.picture = picture;
        self.seen = TIMES[usize::from(picture)];
    }

    fn blink(&mut self) {
        const FOREVER: u8 = 0x80;
        if self.seen & FOREVER == 0 {
            self.seen -= 1;
            if self.seen == 0 {
                self.show(self.picture + 1);
            }
        }
    }

    /// The square, and the lines all across the map (`0x8DD3A` and `0x8DE28`).
    fn draw(
        &self,
        program: &Memory,
        piece: &Piece,
        put: &mut dyn FnMut([i16; 2], u16, u16),
    ) -> Result<(), DataError> {
        const PICTURES: u32 = Memory::encrypted(0x8_DEF0);
        const PICTURE_BYTES: u32 = 10;
        const LINE: u16 = 0x11;
        const FIRST: [(u16, u16); 2] = [(0x140, 0x211), (0x143, 0x211)];
        let square = match self.state {
            AimState::Waits | AimState::Goes => FIRST,
            _ => {
                let from = PICTURES + PICTURE_BYTES * u32::from(self.picture);
                let at = |at| word(program, from + at);
                [(at(0)?, at(2)?), (at(4)?, at(6)?)]
            }
        };
        put([-0x18, -0x10], square[0].0, square[0].1);
        put([-0x18, 0], square[1].0, square[1].1);
        let [x, y] = [piece.x, piece.y].map(|at| (at >> 16) as i16);
        put([0, -0x20], 0x1F8, LINE);
        put([0x10, -0x20], 0x1E0 + (x & 0xF) as u16, LINE);
        put([-0x30, -0x10], 0x1F9, LINE);
        put([-0x20, -0x10], 0x1E0 + (y & 0xF) as u16, LINE);
        // Those that go up and down, and those that go across, with a hole for the square.
        const DOWN: usize = 13;
        const ACROSS: usize = 22;
        let mut at = ((y - SECOND_LAYER[1]) & !0xF) - 0xF0;
        for place in 0..DOWN {
            at += if place == 0 { 0 } else { 0x10 };
            while at > -0x20 && at < 0x10 {
                at += 0x10;
            }
            put([-0x10, at], 0x3FE, LINE);
        }
        let mut at = -((x + 8 - SECOND_LAYER[0]) & !0xF) - 8;
        for place in 0..ACROSS {
            at += if place == 0 { 0 } else { 0x10 };
            while at > -0x28 && at < 0x18 {
                at += 0x10;
            }
            put([at, -0x10], 0x3EE, LINE);
        }
        Ok(())
    }
}

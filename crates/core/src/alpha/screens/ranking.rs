//! The best players (`0x25838`): all of a table goes by, from the last one to the first one, who is seen better.

use super::{
    BRIGHT,
    backdrop::{Backdrop, put_plain_colors},
    body::Body,
    piece::{BEHIND, COMMON, FRONT, ONE, PORTRAITS, Piece, Trip, put_colors},
};
use crate::{
    DataError,
    alpha::{
        character::{Character, Style, byte, long, word},
        picture::Seen,
        records::{Record, Records, Which},
        scene::Paint,
        sound::orders,
        sprite::{ADDED_PART, ADDED_TILES, Block, Sprite},
        stage::Animation,
    },
    rom::Memory,
    sound::second::Order,
    video::Object,
};
use alloc::{vec, vec::Vec};

/// The screen.
#[derive(Clone)]
pub struct Ranking {
    which: Which,
    table: Vec<Record>,
    look: u8,
    /// How bright what is behind is.
    light: u8,
    backdrop: Backdrop,
    /// Where the view is, and where it was in the last steps.
    view: [i32; 2],
    before: [[i16; 2]; 2],
    phase: Phase,
    /// How long it still waits for who is new.
    waits: Option<u8>,
    is_shaking: bool,
    /// There is something in the first layer, behind who is the first one.
    has_first: bool,
    has_first_before: [bool; 2],
    rows: [Option<Row>; ROWS],
    free_rows: Vec<u8>,
    things: [Option<Thing>; THINGS],
    free: Vec<u8>,
    /// Which palette has the colors of whose eyes.
    eyes: Vec<(u8, u8)>,
    says: Vec<Order>,
}

const MIDDLE: i32 = 0xC0 * ONE;
const ROWS: usize = 7;
const THINGS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Starts,
    Climbs,
    Arrives,
    /// It is at the top for so many steps.
    Top(u16),
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Starts,
    /// Another one comes after it.
    Leads,
    /// It is new, and comes from a side for so many steps.
    Comes(u8),
    /// Until it is not seen.
    Goes,
    Ends,
    /// The first one of the table, before and after what is seen of them comes.
    First,
    Climbs,
    /// The same once everything is still.
    Still,
}

/// A place of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    place: u8,
    is_new: bool,
    is_dark: bool,
    x: i16,
    y: i16,
    way: Way,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// What goes with a row.
    Band,
    Portrait,
    /// Who is the first one, and all of them.
    Drawing,
    Fighter {
        body: Body,
        has_posed: bool,
    },
    /// The words at both sides.
    Side {
        trip: Trip,
        has_come: bool,
    },
    /// The name of the table, that goes across.
    Title(i16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Thing {
    kind: Kind,
    piece: Piece,
    /// Who it goes with.
    row: usize,
    is_new: bool,
    is_seen: bool,
}

/// The bands and the names of the tables.
const SHAPES: u32 = 0x9_48CE;
/// The other half of the palettes of the objects.
const NEXT_PALETTES: u8 = 0x10;
/// The first name, after those of the other version of the game (`$89`).
const NAMES: u8 = 7;
/// How far over the view a row starts.
const OVER: i16 = 0x104;

/// The number of a style among those of the lists of the screen.
fn style_number(style: Style) -> u32 {
    Which { is_beaten: false, style }.number() as u32
}

impl Ranking {
    /// The one of a table, of which some places are seen, over the background that the screens have.
    pub fn new(
        program: &Memory,
        records: &Records,
        which: Which,
        seen: usize,
        look: u8,
    ) -> Result<Self, DataError> {
        /// Where the view starts, with this many places or with fewer.
        const ALL: usize = 28;
        const FROM: i16 = 0x12A;
        const EACH: i16 = 0x2E;
        const MUSIC: u16 = 7;
        let from = FROM + EACH * (ALL - seen.min(ALL)) as i16;
        Ok(Self {
            which,
            table: records.table(which)[..seen].to_vec(),
            look,
            light: 0,
            backdrop: Backdrop::ranking(program)?,
            view: [0, i32::from(from) * ONE],
            before: [[0, from]; 2],
            phase: Phase::Starts,
            waits: None,
            is_shaking: false,
            has_first: false,
            has_first_before: [false; 2],
            rows: [None; ROWS],
            free_rows: (0..ROWS as u8).collect(),
            things: [const { None }; THINGS],
            free: (0..THINGS as u8).collect(),
            eyes: Vec::new(),
            says: vec![orders::track(MUSIC)],
        })
    }

    /// Whether it has been seen.
    pub fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    /// Where the picture with the name of a table is. It is for comparisons.
    pub fn name(program: &Memory, which: Which) -> Result<u32, DataError> {
        Ok(Animation::of(program, SHAPES, NAMES + which.number() as u8)?.frame)
    }

    /// Which table it is.
    pub fn which(&self) -> Which {
        self.which
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.says)
    }

    /// Goes on for a step.
    pub fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        const LASTS: u16 = 0xF0;
        const FADES: u16 = 0x3C;
        self.light = (self.light + 1).min(FULL);
        let [x, y] = self.place();
        // Only the low byte changes when it trembles.
        self.before = [self.before[1], [x & !0xFF | (x + i16::from(self.is_shaking)) & 0xFF, y]];
        self.has_first_before = [self.has_first_before[1], self.has_first];
        match &mut self.phase {
            Phase::Starts => {
                self.add_sides(program)?;
                self.add_row(self.table.len() as u8 - 1);
                self.phase = Phase::Climbs;
            }
            Phase::Climbs => match self.waits.take() {
                Some(left) if left > 1 => self.waits = Some(left - 1),
                _ => {
                    const SPEED: [i32; 2] = [ONE / 2, 2 * ONE];
                    self.view = [self.view[0] + SPEED[0], self.view[1] + SPEED[1]];
                    self.is_shaking = !self.is_shaking;
                }
            },
            Phase::Arrives => self.phase = Phase::Top(LASTS),
            Phase::Top(left) => {
                if *left == FADES {
                    self.says.push(orders::FADE_RANKING);
                }
                if *left == 0 {
                    self.phase = Phase::Over;
                } else {
                    *left -= 1;
                }
                self.is_shaking = !self.is_shaking;
            }
            Phase::Over => {}
        }
        for at in 0..ROWS {
            self.step_row(program, at)?;
        }
        for at in 0..THINGS {
            if let Some(mut thing) = self.things[at].take() {
                if self.step_thing(program, &mut thing)? {
                    self.things[at] = Some(thing);
                } else {
                    self.free.push(at as u8);
                }
            }
        }
        Ok(())
    }

    /// The names of the table and of the screen, at each side.
    fn add_sides(&mut self, program: &Memory) -> Result<(), DataError> {
        const LETTERS: u32 = 0x2F_3A88;
        const HEIGHT: i16 = 0x80;
        const FAR: u8 = 6;
        const PALETTE: u8 = 9;
        const SIDES: [(u8, [i16; 4]); 2] =
            [(5, [-0x40, 0x30, 0x400, -0x10]), (6, [0x1B0, 0x140, -0x400, 0x10])];
        for (number, path) in SIDES {
            let (place, trip) = Trip::across(path, HEIGHT);
            let animation = Animation::of(program, LETTERS, number)?;
            let paint = Paint::Further(NEXT_PALETTES);
            let piece = Piece { row: FAR, paint, ..Piece::new(animation, place, COMMON) };
            self.add(Kind::Side { trip, has_come: false }, piece, 0);
        }
        let number = NAMES + self.which.number() as u8;
        let animation = Animation::of(program, SHAPES, number)?;
        let from = if self.which.is_beaten { 0x160 } else { 0x1A0 };
        for (place, speed) in [([0, 0x18], 2), ([from, 0xE8], -2)] {
            let piece = Piece {
                row: FAR,
                paint: Paint::Only(PALETTE),
                ..Piece::new(animation, place, PORTRAITS)
            };
            self.add(Kind::Title(speed), piece, 0);
        }
        Ok(())
    }

    fn add(&mut self, kind: Kind, piece: Piece, row: usize) {
        if let Some(at) = self.free.pop() {
            let thing = Thing { kind, piece, row, is_new: true, is_seen: false };
            self.things[usize::from(at)] = Some(thing);
        }
    }

    /// A place of the table starts, over the view.
    fn add_row(&mut self, place: u8) {
        if let Some(at) = self.free_rows.pop() {
            self.rows[usize::from(at)] =
                Some(Row { place, is_new: false, is_dark: false, x: 0, y: 0, way: Way::Starts });
        }
    }

    fn step_row(&mut self, program: &Memory, at: usize) -> Result<(), DataError> {
        /// How long everything waits for who is new or the first one, and how long they come from the side, by so much.
        const WAITS: u8 = 0x78;
        const COMES: u8 = 0x30;
        const SPEED: i16 = 8;
        /// Where the next one starts, where one is not seen any more, and where the first one stops, all from the view.
        const NEXT: i16 = 0xD8;
        const END: i16 = 4;
        const TOP: i16 = 0x30;
        const PICTURES: u32 = 0x30_1FA2;
        let Some(mut row) = self.rows[at] else { return Ok(()) };
        let [_, height] = self.place();
        match row.way {
            Way::Starts => {
                const RIGHT: i16 = 0xE0;
                let new = &mut self.table[usize::from(row.place)].new;
                row.is_new = core::mem::take(new) != 0;
                let [x, y] = self.view.map(|at| (at >> 16) as i16);
                (row.x, row.y) = (x + RIGHT, y + OVER);
                row.way = Way::Leads;
                if row.place == 0 {
                    row.way = Way::First;
                    self.waits = Some(WAITS);
                }
                for kind in [Kind::Band, Kind::Portrait] {
                    self.add(kind, Piece::new(Animation::default(), [0; 2], COMMON), at);
                }
                if row.is_new && row.place != 0 {
                    row.x += SPEED * i16::from(COMES);
                }
            }
            Way::Leads if height + NEXT >= row.y => {
                row.way = Way::Goes;
                if !self.free_rows.is_empty() {
                    self.add_row(row.place - 1);
                    if row.is_new {
                        row.way = Way::Comes(COMES);
                        self.waits = Some(WAITS);
                    }
                }
            }
            Way::Leads | Way::Still => {}
            Way::Comes(left) => {
                row.is_dark = !row.is_dark && left > 1;
                row.x -= SPEED;
                row.way = if left > 1 { Way::Comes(left - 1) } else { Way::Goes };
            }
            Way::Goes if height + END >= row.y => row.way = Way::Ends,
            Way::Goes => {}
            Way::Ends => {
                self.rows[at] = None;
                self.free_rows.push(at as u8);
                return Ok(());
            }
            Way::First | Way::Climbs => {
                if row.way == Way::First {
                    self.has_first = true;
                    let first = self.table[0];
                    let list = 0xC + 2 * style_number(self.which.style);
                    let animation = Animation::row(program, PICTURES, list, first.who.into())?;
                    let piece = |animation, part| Piece::new(animation, [0; 2], part);
                    self.add(Kind::Drawing, piece(animation, PORTRAITS), at);
                    let character =
                        Character { index: first.who, style: self.which.style, is_bare: false };
                    let body = Body::new(program, character, 0)?;
                    let kind = Kind::Fighter { body, has_posed: false };
                    self.add(kind, piece(Animation::default(), COMMON), at);
                    row.way = Way::Climbs;
                }
                row.is_dark = !row.is_dark && row.is_new;
                if height + TOP >= row.y {
                    (row.y, row.way, row.is_dark) = (height + TOP, Way::Still, false);
                    self.phase = Phase::Arrives;
                }
            }
        }
        self.rows[at] = Some(row);
        Ok(())
    }

    /// It says whether it is still there.
    fn step_thing(&mut self, program: &Memory, thing: &mut Thing) -> Result<bool, DataError> {
        let is_new = core::mem::take(&mut thing.is_new);
        let piece = &mut thing.piece;
        let row = self.rows[thing.row];
        // What goes with a row, from it.
        let near = match thing.kind {
            Kind::Band | Kind::Portrait if is_new => Some([0x70, 0xC]),
            Kind::Band | Kind::Portrait => Some([0x80, 8]),
            Kind::Drawing => Some([0x1B, 0x60]),
            Kind::Fighter { .. } => Some([0xA0, 0x14]),
            _ => None,
        };
        if let Some([x, y]) = near {
            let Some(row) = row else { return Ok(false) };
            (piece.x, piece.y) = (i32::from(row.x + x) * ONE, i32::from(row.y + y) * ONE);
            if is_new {
                let place = row.place;
                let who = self.table[usize::from(place)].who;
                match thing.kind {
                    Kind::Band => {
                        (piece.animation, piece.part) =
                            (Animation::of(program, SHAPES, 0)?, PORTRAITS);
                        piece.row = BEHIND;
                        piece.paint = Paint::Further(NEXT_PALETTES);
                    }
                    Kind::Portrait => {
                        const EYES: u32 = Memory::encrypted(0x9_41BC);
                        const PICTURES: u32 = 0x30_1FA2;
                        const PALETTES: u32 = 0x9_4C5A;
                        let number = byte(program, EYES + u32::from(who))?;
                        let palette = byte(program, PALETTES + u32::from(place))?;
                        piece.animation = Animation::of(program, PICTURES, number)?;
                        piece.paint = Paint::Only(palette);
                        self.eyes.retain(|(one, _)| *one != palette);
                        self.eyes.push((palette, who));
                    }
                    Kind::Drawing => piece.row = BEHIND,
                    Kind::Fighter { .. } => {
                        const PALETTES: u8 = 0xF;
                        piece.paint = Paint::Further(PALETTES);
                    }
                    _ => {}
                }
            }
        }
        // The big drawing is only seen from its second step.
        thing.is_seen = !is_new || thing.kind != Kind::Drawing;
        if is_new {
            return Ok(true);
        }
        match &mut thing.kind {
            Kind::Band => {
                piece.animation.step(program)?;
            }
            Kind::Portrait | Kind::Drawing => {}
            Kind::Side { trip, has_come } => {
                if !*has_come && trip.step(piece) {
                    trip.end(piece);
                    *has_come = true;
                }
            }
            Kind::Title(speed) => {
                let width = i32::from(i16::from_be_bytes(piece.animation.mark)) * ONE;
                piece.x += i32::from(*speed) * ONE;
                if piece.x > width {
                    piece.x -= width;
                } else if piece.x < 0 {
                    piece.x += width;
                }
                piece.animation.step(program)?;
            }
            Kind::Fighter { body, has_posed } => {
                let is_there = matches!(self.phase, Phase::Arrives | Phase::Top(_) | Phase::Over);
                if is_there && !*has_posed {
                    const POSES: u32 = 0x9_48AE;
                    let first = self.table[0].who;
                    let pose = byte(program, POSES + u32::from(first))?;
                    let character =
                        Character { index: first, style: self.which.style, is_bare: false };
                    (*body, *has_posed) = (Body::new(program, character, pose)?, true);
                } else {
                    body.step(program)?;
                }
            }
        }
        Ok(true)
    }

    /// Where the view is.
    fn place(&self) -> [i16; 2] {
        self.view.map(|at| (at >> 16) as i16)
    }

    /// What is behind, which is seen two steps later than the rest, and the order of its layers.
    pub fn seen(&self) -> ([Seen<'_>; 3], [u16; 2]) {
        const TOP: i32 = 16;
        const BOTTOM: i32 = 0x100;
        let mut layers = self.backdrop.seen(0x100, !self.has_first_before[0]);
        let [x, y] = self.before[0].map(i32::from);
        (layers[0].x, layers[0].y) = (x, BOTTOM - y + TOP);
        (layers, self.backdrop.order)
    }

    /// The objects that draw it, with the sides so many columns farther.
    pub fn list(&self, program: &Memory, apart: i16) -> Result<Vec<Object>, DataError> {
        const FAR: u8 = 6;
        let place = self.place();
        let mut objects = Vec::new();
        for row in [FAR, BEHIND, FRONT] {
            if row == FRONT
                && let Some(Thing { kind: Kind::Fighter { body, .. }, piece, .. }) = self
                    .things
                    .iter()
                    .flatten()
                    .find(|one| matches!(one.kind, Kind::Fighter { .. }))
            {
                objects.extend(body.shadow(program, &Piece { origin: place, ..piece.clone() })?);
            }
            if row == BEHIND {
                for one in self.rows.iter().flatten().filter(|one| one.way != Way::Starts) {
                    objects.extend(self.row(program, one)?);
                }
            }
            for thing in
                self.things.iter().flatten().filter(|one| one.is_seen && one.piece.row == row)
            {
                let mut piece = thing.piece.clone();
                match &thing.kind {
                    Kind::Side { .. } => piece = piece.away(apart, thing.piece.x > MIDDLE),
                    Kind::Title(_) => {}
                    _ => piece.origin = place,
                }
                match &thing.kind {
                    Kind::Fighter { body, .. } => objects.extend(body.list(program, &piece, true)?),
                    Kind::Drawing => objects.extend(piece.list(program)?),
                    _ if is_near(&piece) => objects.extend(piece.list(program)?),
                    _ => {}
                }
            }
        }
        Ok(objects)
    }

    /// The place, the name and the points of a row (`0xB4666`).
    fn row(&self, program: &Memory, row: &Row) -> Result<Vec<Object>, DataError> {
        const SHAPE: u32 = 0xB_4B02;
        const PLACES: u32 = 0xB_4A22;
        const LETTERS: [u32; 2] = [0xB_493A, 0xB_48D2];
        const NAMES: u32 = 0xB_49E2;
        const DIGITS: u16 = 0x350;
        const EMPTY: u16 = 0x20;
        /// What comes after how many have been beaten.
        const WINS: [u16; 4] = [0x3D0, 0x3C2, 0x3C7, 0x3CC];
        /// Which ones of its blocks are the place, the letters, the points and the name.
        const PLACE: usize = 20;
        const NAME: usize = 23;
        const POINTS: usize = 29;
        const WHO: usize = 36;
        let one = self.table[usize::from(row.place)];
        let count = u32::from(word(program, SHAPE + 4)?) + 1;
        let places = long(program, SHAPE + 6)?;
        let mut blocks = Vec::new();
        for at in 0..count {
            let [x, y] = [0, 2].map(|more| word(program, places + 4 * at + more));
            let [code, attributes] = [0, 2].map(|more| word(program, SHAPE + 0xA + 4 * at + more));
            let (code, attributes) = (code?, attributes?);
            blocks.push(Block { x: x? as i16, y: y? as i16, code, attributes });
        }
        for at in 0..3 {
            blocks[PLACE + at].code =
                word(program, PLACES + 8 * u32::from(row.place) + 2 * at as u32)?;
        }
        for (at, letter) in one.name.into_iter().take(3).enumerate() {
            for (more, list) in LETTERS.into_iter().enumerate() {
                let code = word(program, list + 2 * u32::from(letter))?;
                blocks[NAME + 2 * at + more].code = code;
            }
        }
        let digit = |number: u32| DIGITS + (number % 10) as u16;
        if self.which.is_beaten {
            let beaten = u32::from(one.beaten);
            blocks[POINTS + 1].code = if beaten < 10 { EMPTY } else { digit(beaten / 10) };
            blocks[POINTS + 2].code = digit(beaten);
            for (block, code) in blocks[POINTS + 3..].iter_mut().zip(WINS) {
                block.code = code;
            }
        } else {
            let mut unit = 1_000_000;
            for block in &mut blocks[POINTS..WHO] {
                block.code =
                    if one.score < unit && unit > 1 { EMPTY } else { digit(one.score / unit) };
                unit /= 10;
            }
        }
        blocks[WHO].code = word(program, NAMES + 2 * u32::from(one.who))?;
        let dark = if row.is_dark { u16::from(NEXT_PALETTES) } else { 0 };
        for block in &mut blocks {
            block.code = block.code.wrapping_add(ADDED_TILES);
            block.attributes |= dark;
        }
        let picture = Sprite { x: 0, y: 0, part: Some(ADDED_PART), blocks };
        let mut piece = Piece::new(Animation::default(), [row.x, row.y], PORTRAITS);
        piece.origin = self.place();
        Ok(piece.draw(&picture))
    }

    /// Puts all its colors.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        const LOOKS: u32 = 0x36_2954;
        const DRAWINGS: u32 = 0x35_1F14;
        const SHAPES: u32 = 0x35_BB94;
        const OF_SHAPES: [u32; 3] = [0x880, 0x920, 0x9C0];
        const OF_LIGHT: [u32; 3] = [0x9C0, 0x880, 0x920];
        const OF_EYES: [u32; 3] = [0x360, 0xA60, 0xD80];
        const OF_NAMES: [u32; 3] = [0x2480, 0x24A0, 0x24C0];
        const PERSONS: u32 = Memory::encrypted(0x2_5AE6);
        const EYES: u32 = Memory::encrypted(0x9_486E);
        const TITLES: u32 = 0x35_CC34;
        let first = self.table[0];
        let style = style_number(self.which.style);
        put_plain_colors(program, colors)?;
        put_colors(program, colors, 32, LOOKS + 0x20 * u32::from(self.look), 1)?;
        let who = byte(program, PERSONS + u32::from(first.who))?;
        let own = long(program, DRAWINGS + 4 * u32::from(who))?;
        let set = 2 * style + u32::from(first.has_kick_colors);
        put_colors(program, colors, 0, own + (set << 8), 8)?;
        put_colors(program, colors, 10, SHAPES + OF_SHAPES[style as usize], 5)?;
        put_colors(program, colors, 26, SHAPES + OF_LIGHT[style as usize], 5)?;
        put_colors(program, colors, 64, 0x36_3EB4, 1)?;
        put_colors(program, colors, 96, 0x36_4CF4, 1)?;
        put_colors(program, colors, 9, TITLES + OF_NAMES[style as usize], 1)?;
        for (palette, who) in &self.eyes {
            let own = u32::from(word(program, EYES + 2 * u32::from(*who))?);
            let from = SHAPES + OF_EYES[style as usize] + own;
            put_colors(program, colors, (*palette).into(), from, 1)?;
        }
        if self.has_first {
            let character = Character { index: first.who, style: self.which.style, is_bare: false };
            let from = character.colors_at(program, first.has_kick_colors)?;
            put_colors(program, colors, 15, from, 5)?;
            // The shadow is black.
            const SHADOW: usize = 16 * 19 + 14;
            colors[SHADOW] &= BRIGHT;
        }
        const OBJECTS: usize = 16 * 32;
        for color in &mut colors[OBJECTS..] {
            *color = *color & !BRIGHT | u16::from(self.light) << 12;
        }
        Ok(())
    }
}

/// As bright as it can be.
const FULL: u8 = 0xF;

/// Whether any of it can be seen (`0x1B4D0`).
fn is_near(piece: &Piece) -> bool {
    const FAR: i16 = 0x200;
    (0..=FAR).contains(&piece.place().0)
}

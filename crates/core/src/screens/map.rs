//! The map with the flags of the characters, and the plane that flies between them. It is seen when the
//! characters are chosen and before each fight.

use super::{BACK_TOP, Canvas, Moving, Painted, entry, portraits, word};
use crate::{
    DataError,
    hud::bonus::{VELOCITIES, direction},
    ladder::Ladder,
    rom::{Program, Table},
    sound::orders,
    stage,
    video::{Tile, TileLayer},
};
use alloc::vec::Vec;
use core::cmp::Ordering;

/// The objects of each screen (`0x83098`): how many, and 12 bytes for each one.
const OBJECTS: Table = Table(0x8_3098);
const OBJECT_BYTES: u32 = 12;
const FLAG: u8 = 0x1E;
const FACE: u8 = 0x2C;

/// How the flags look, by character: the usual, that of who has a player on it, the ones where the first
/// and the second player have chosen, that of who has been beaten, and a mark that opens (`0x13CF2`). The
/// last one is also on the small faces of those that have been beaten.
const FLAGS: Table = Table(0x1_3CF2);
const POINTED: Table = Table(0x1_3D0A);
const CHOSEN: [Table; 2] = [Table(0x1_3D22), Table(0x1_3D32)];
const BEATEN: Table = Table(0x1_3D42);
const MARKS: Table = Table(0x1_4DC8);
/// Steps until each one of the first three bosses appears, and until its flag is as the others, from
/// Sagat on (`0x139F2`). Then, what is heard.
const REVEALS: Table = Table(0x1_39F2);
const REVEAL_SOUND: u16 = 0x23;
/// Steps that M. Bison takes to appear.
const LAST_REVEAL: u8 = 0xB4;
/// Steps until the plane can leave.
const FIRST_WAIT: u8 = 60;
/// The small faces of *Champion Edition*, by character: where they are in the third layer, and their palettes, of who has
/// been beaten and of the others (`0x23EBA` there).
const FACES: Table = Table::champion(0x2_3F1C);
const GRAY_FACES: Table = Table::champion(0x2_3F4C);
const USUAL_FACES: Table = Table::champion(0x2_3F64);
const FACES_TOP: u16 = 0x7E0;

/// In *Super Street Fighter II* the third layer is this much lower, and the first one too.
const SUPER_DROP: i32 = 0x10;
/// The title of the screen there and what is on the oceans, which are sprites (`0x4DFD6`).
const DECORATION: u8 = 0x57;
const DECORATIONS: Table = Table::only_super(0x4_E00E);
/// The opponents under the map before a fight, in order: how each one is seen before its fight, at that moment, and
/// after it (`0x54046`). Before them, a line of tiles is removed.
const OPPONENT: u8 = 0x62;
const UNKNOWN: Table = Table::only_super(0x5_409A);
const NEXT: Table = Table::only_super(0x5_409C);
const PAST: Table = Table::only_super(0x5_40BC);
const REMOVED: (u16, u16, u16) = (0x70, 0x770, 6);
const NO_TILE: Tile = Tile { code: 1, attributes: 0x17 };
/// How a flag looks if both players have chosen it, and that of the last boss when he appears.
const BOTH_CHOSEN: Table = Table::only_super(0x2_D6C2);
const LAST_FLAG: Table = Table::only_super(0x2_E28A);
const LAST_FLAG_REVEAL: u8 = 60;
/// The name of each country, in the first layer: how many tiles it takes, and where (`0x2C544`). They have the first of
/// these palettes while the flag has colors, and usually the second one.
const LABEL_SIZES: Table = Table::encrypted(0x2_C592);
const LABELS: Table = Table::encrypted(0x2_C5B2);
/// Where that part of the layer starts.
const LABELS_TOP: i32 = 0x600;
const LABEL_PALETTES: [u16; 2] = [0x10, 0x11];

/// The countries in the map (`0x13C08`), and how each one is called (`0x13C38`).
const COUNTRIES: Table = Table(0x1_3C08);
const COUNTRY_NAMES: Table = Table(0x1_3C38);
/// How the plane looks, by direction.
const PLANES: Table = Table(0x1_4B6A);
const PLANE_SOUND: u16 = 0x3D;
/// Steps until it moves, and from its arrival until the name of the country is said.
const PLANE_WAIT: u8 = 0x32;

const CHAMPIONS: usize = 12;
const BISON: u8 = 8;
const SAGAT: u8 = 9;
const BALROG: u8 = 10;
const CHARACTERS: usize = 16;

/// Who has been beaten, which changes what there is in the map.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Beaten {
    /// By character.
    pub who: [bool; CHARACTERS],
    /// The stage of the next fight.
    pub next: u8,
    /// The bosses are known.
    pub bosses: bool,
    /// M. Bison has already appeared.
    pub is_last_known: bool,
}

/// A player in the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pointer {
    pub character: u8,
    pub chosen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    /// It depends on who is there.
    Usual,
    /// The plane is there.
    Reached,
    /// M. Bison appears.
    LastReveal,
    LastWait(u8),
    /// The other bosses do it, one after another.
    Reveal,
    Hidden(u8, u8),
    Shown(u8),
    /// It does not change any more.
    Still,
    Gone,
}

struct Flag {
    character: u8,
    /// How it appears: 1 for the bosses the first time that they are seen, and 2 for the last one.
    kind: u8,
    at: (i16, i16),
    phase: Phase,
    /// Steps until the plane can leave. It is the first flag that counts them.
    wait: Option<u8>,
    look: Option<Moving>,
    /// Its picture had colors in the last frame.
    was_lit: bool,
    starts: bool,
}

struct Plane {
    /// In 65536ths of a pixel.
    at: (i32, i32),
    to: (i16, i16),
    country: u8,
    phase: PlanePhase,
    look: Moving,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlanePhase {
    Waiting(u8),
    Flying,
    Arrived(u8),
}

/// What the plane has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Travel {
    /// It cannot leave yet.
    Not,
    Ready,
    Arrived,
}

pub(crate) struct Map {
    land: TileLayer,
    /// The names of the countries, in *Super Street Fighter II*.
    labels: Option<TileLayer>,
    decorations: Vec<(Moving, (i16, i16))>,
    flags: Vec<Flag>,
    /// Those that have been beaten, over the small faces.
    marks: Vec<(u8, (i16, i16), Moving)>,
    plane: Option<Plane>,
    pub(super) travel: Travel,
    beaten: Beaten,
    /// In the place of the small faces.
    has_opponents: bool,
}

impl Map {
    /// `screen` is 1 to choose the characters, and 17 before a fight. Then, the opponents are those of the list.
    pub(super) fn new(
        program: &Program,
        screen: u32,
        beaten: Beaten,
        ladder: Option<&Ladder>,
    ) -> Result<Self, DataError> {
        let list = super::long(program, program.at(OBJECTS) + 4 * screen)?;
        let mut land = stage::far(program, portraits(program), 0)?;
        if program.is_super() && screen != 1 {
            let (x, y, count) = REMOVED;
            for column in x / 32..x / 32 + count {
                if let Some(tile) = land.tile_mut(column.into(), usize::from(!y % 0x100) / 32) {
                    *tile = NO_TILE;
                }
            }
        }
        let (mut flags, mut marks) = (Vec::new(), Vec::new());
        let mut decorations = Vec::new();
        for number in 0..=u32::from(word(program, list)?) {
            let address = list + 2 + OBJECT_BYTES * number;
            let bytes: [u8; 6] = program.bytes(address).ok_or(DataError { address })?;
            let [_, kind, object, starts, _, character] = bytes;
            let at = (word(program, address + 8)? as i16, word(program, address + 10)? as i16);
            match object {
                FLAG => flags.push(Flag {
                    character,
                    kind,
                    at,
                    phase: Phase::New,
                    wait: (character == 0 && (starts == 0 || program.is_champion()))
                        .then_some(FIRST_WAIT),
                    look: None,
                    was_lit: false,
                    starts: starts != 0,
                }),
                DECORATION if program.is_super() => {
                    decorations.push((Moving::of(program, program.at(DECORATIONS), kind)?, at));
                }
                OPPONENT if program.is_super() => {
                    if let Some(ladder) = ladder {
                        let frame = opponent(program, ladder, kind.into())?;
                        Painted::new(program, frame, at, &mut land)?;
                    }
                }
                // It moves with the third layer, which starts at this height.
                FACE if !program.is_champion() => marks.push((
                    character,
                    (at.0, at.1 - 0x700),
                    Moving::of(program, program.at(MARKS), character)?,
                )),
                _ => {}
            }
        }
        let labels = program
            .is_super()
            .then(|| stage::whole_sky(program, portraits(program)))
            .transpose()?;
        Ok(Self {
            land,
            labels,
            decorations,
            flags,
            marks,
            plane: None,
            travel: Travel::Not,
            beaten,
            has_opponents: program.is_super() && screen != 1,
        })
    }

    pub(super) fn set_next(&mut self, next: u8) {
        self.beaten.next = next;
    }

    /// The plane leaves from the country of a character to that of the next fight.
    pub(super) fn leave(&mut self, program: &Program, from: u8) -> Result<(), DataError> {
        let to = self.beaten.next;
        if from == to || program.is_super() && (from, to) == (SAGAT, BISON) {
            self.reach(to);
            return Ok(());
        }
        let place = |country: u8| {
            let address = program.at(COUNTRIES) + 4 * u32::from(country);
            Ok::<_, DataError>((word(program, address)? as i16, word(program, address + 2)? as i16))
        };
        let (start, to) = (place(from)?, place(to)?);
        let way = direction(start, to);
        let turn = if program.is_super() {
            way.wrapping_add(0x10) >> 5
        } else {
            (way.wrapping_add(2) >> 2).wrapping_add(1) >> 3
        };
        self.plane = Some(Plane {
            at: (i32::from(start.0) << 16, i32::from(start.1) << 16),
            to,
            country: self.beaten.next,
            phase: PlanePhase::Waiting(PLANE_WAIT),
            look: Moving::of(program, program.at(PLANES), turn)?,
        });
        Ok(())
    }

    fn reach(&mut self, country: u8) {
        self.travel = Travel::Arrived;
        for flag in self.flags.iter_mut().filter(|flag| flag.character == country) {
            // The one of M. Bison is in the same place as another one.
            if flag.phase == Phase::Usual {
                flag.phase = Phase::Reached;
            }
        }
    }

    pub(super) fn step(
        &mut self,
        program: &Program,
        players: [Option<Pointer>; 2],
        sounds: &mut Vec<u16>,
    ) -> Result<(), DataError> {
        if program.is_champion() && !self.has_opponents {
            self.color_faces(program, players)?;
        }
        for flag in &mut self.flags {
            flag.step(program, &self.beaten, players, &mut self.travel, sounds)?;
            if let Some(labels) = &mut self.labels {
                flag.color_label(program, labels)?;
            }
        }
        self.flags.retain(|flag| flag.phase != Phase::Gone);
        let Some(plane) = &mut self.plane else { return Ok(()) };
        if plane.step(program, sounds)? {
            let country = plane.country;
            self.reach(country);
        }
        Ok(())
    }

    /// Those that have been beaten lose their colors, unless somebody is on them.
    fn color_faces(
        &mut self,
        program: &Program,
        players: [Option<Pointer>; 2],
    ) -> Result<(), DataError> {
        let count = if program.is_super() { CHARACTERS } else { CHAMPIONS };
        for (character, is_beaten) in (0..).zip(self.beaten.who).take(count) {
            let is_there = players.iter().flatten().any(|one| one.character == character);
            let is_gray = is_beaten && !is_there && !program.is_super();
            let palettes = if is_gray { GRAY_FACES } else { USUAL_FACES };
            let index = u32::from(character);
            let palette = word(program, program.at(palettes) + 2 * index)?;
            let x = word(program, program.at(FACES) + 4 * index)?;
            let y = word(program, program.at(FACES) + 4 * index + 2)?;
            let (column, row) = (x / 32, (FACES_TOP | 0x1F).saturating_sub(y) / 32);
            if let Some(tile) = self.land.tile_mut(column.into(), row.into()) {
                tile.attributes = palette;
            }
        }
        Ok(())
    }

    pub(super) fn draw<'a>(
        &'a self,
        program: &Program,
        players: [Option<Pointer>; 2],
        canvas: &mut Canvas<'a>,
    ) -> Result<(), DataError> {
        let drop = if program.is_super() { SUPER_DROP } else { 0 };
        canvas.back = Some((&self.land, (0, BACK_TOP - drop)));
        canvas.front = self.labels.as_ref().map(|labels| (labels, LABELS_TOP - drop));
        if let Some(plane) = self.plane.as_ref().filter(|plane| plane.is_seen()) {
            canvas.sprite(program, &plane.look, plane.position())?;
        }
        for flag in &self.flags {
            if let (Some(look), false) = (&flag.look, matches!(flag.phase, Phase::Hidden(..))) {
                canvas.sprite(program, look, flag.at)?;
            }
        }
        for (look, at) in &self.decorations {
            canvas.sprite(program, look, *at)?;
        }
        for (character, at, look) in &self.marks {
            let is_there = players.iter().flatten().any(|one| one.character == *character);
            if self.beaten.who[usize::from(*character)] && !is_there {
                canvas.sprite(program, look, *at)?;
            }
        }
        Ok(())
    }
}

impl Flag {
    /// `0x13810`.
    fn step(
        &mut self,
        program: &Program,
        beaten: &Beaten,
        players: [Option<Pointer>; 2],
        travel: &mut Travel,
        sounds: &mut Vec<u16>,
    ) -> Result<(), DataError> {
        if self.phase == Phase::New {
            self.phase = if program.is_super() {
                let is_last = self.kind != 0 && beaten.next == BISON;
                let is_new = self.starts && is_last && !beaten.is_last_known;
                if is_new { Phase::LastReveal } else { Phase::Usual }
            } else if program.is_champion() {
                self.first_champion_phase(beaten)
            } else {
                self.first_phase(beaten)
            };
            self.look = match self.phase {
                Phase::Usual => Some(Moving::of(program, program.at(FLAGS), self.character)?),
                _ => None,
            };
            return Ok(());
        }
        // Before the first boss it is the bosses that let the plane leave.
        if let Some(wait) =
            self.wait.as_mut().filter(|_| program.is_champion() || beaten.next != BALROG)
        {
            *wait -= 1;
            if *wait == 0 {
                self.wait = None;
                *travel = Travel::Ready;
            }
        }
        let character = self.character;
        match &mut self.phase {
            Phase::Usual => {
                self.look = Some(Moving::new(program, self.usual(program, beaten, players)?)?);
            }
            Phase::Reached => {
                if let Some(look) = &mut self.look {
                    look.step(program)?;
                }
            }
            Phase::LastReveal => {
                (self.look, self.phase) = if program.is_super() {
                    let look = Moving::new(program, program.at(LAST_FLAG))?;
                    (Some(look), Phase::LastWait(LAST_FLAG_REVEAL))
                } else {
                    let look = Moving::of(program, program.at(MARKS), character)?;
                    (Some(look), Phase::LastWait(LAST_REVEAL))
                };
            }
            Phase::LastWait(left) => {
                *left -= 1;
                if *left == 0 {
                    self.phase = if program.is_super() {
                        self.look = Some(Moving::of(program, program.at(POINTED), character)?);
                        Phase::Reached
                    } else {
                        Phase::Still
                    };
                    // In *Champion Edition* the plane also flies to him.
                    if !program.is_champion() {
                        *travel = Travel::Arrived;
                    }
                }
            }
            Phase::Reveal => {
                let address = program.at(REVEALS) + 2 * u32::from(character - SAGAT);
                let [hidden, shown] = word(program, address)?.to_be_bytes();
                self.phase = Phase::Hidden(hidden, shown);
                self.look = Some(Moving::of(program, program.at(MARKS), character)?);
            }
            Phase::Hidden(hidden, shown) => {
                *hidden -= 1;
                if *hidden == 0 {
                    self.phase = Phase::Shown(*shown);
                    if !program.is_super() {
                        sounds.push(REVEAL_SOUND);
                    }
                }
            }
            Phase::Shown(left) => {
                *left -= 1;
                if *left == 0 {
                    self.phase = Phase::Usual;
                    self.look = Some(Moving::of(program, program.at(POINTED), character)?);
                    if character == SAGAT {
                        *travel = Travel::Ready;
                    }
                }
            }
            Phase::New | Phase::Still | Phase::Gone => {}
        }
        Ok(())
    }

    /// In *Champion Edition* all of them are seen, but M. Bison only when he comes (`0x23CF2` there).
    fn first_champion_phase(&self, beaten: &Beaten) -> Phase {
        match (self.character, self.kind) {
            (BISON, _) if beaten.next != BISON => Phase::Gone,
            (BISON, 1) if !beaten.is_last_known => Phase::LastReveal,
            _ => Phase::Usual,
        }
    }

    fn first_phase(&self, beaten: &Beaten) -> Phase {
        let is_last = beaten.next == BISON;
        // The last two are in the same country.
        let is_seen = match self.character {
            BISON => beaten.bosses && is_last,
            SAGAT => beaten.bosses && !(is_last && self.kind != 0),
            character => character < BISON || beaten.bosses,
        };
        match self.kind {
            _ if !is_seen => Phase::Gone,
            2 => Phase::LastReveal,
            1 if beaten.next == BALROG => Phase::Reveal,
            _ => Phase::Usual,
        }
    }

    /// The last two bosses share a flag there (`0x2C3B0` and `0x2C43A` there).
    fn super_usual(
        &self,
        program: &Program,
        beaten: &Beaten,
        players: [Option<Pointer>; 2],
    ) -> Result<u32, DataError> {
        let is_here =
            |character: u8| character == self.character || self.kind != 0 && character == BISON;
        let is_beaten = if self.kind != 0 {
            beaten.next != BISON
                && (beaten.who[usize::from(BISON)] || beaten.who[usize::from(SAGAT)])
        } else {
            beaten.who[usize::from(self.character)]
        };
        let mut table = if is_beaten { BEATEN } else { FLAGS };
        let mut has_chosen = false;
        for (player, chosen) in players.into_iter().zip(CHOSEN) {
            match player.filter(|player| is_here(player.character)) {
                Some(Pointer { chosen: true, .. }) => {
                    table = if has_chosen { BOTH_CHOSEN } else { chosen };
                    has_chosen = true;
                }
                Some(_) if !has_chosen => table = POINTED,
                _ => {}
            }
        }
        entry(program, program.at(table), self.character.into())
    }

    /// Gives its name the colors that go with the picture of the last frame.
    fn color_label(&mut self, program: &Program, labels: &mut TileLayer) -> Result<(), DataError> {
        let is_lit = self.look.is_some_and(|look| look.pose.flags & 0xFF != 0);
        let palette = LABEL_PALETTES[usize::from(!core::mem::replace(&mut self.was_lit, is_lit))];
        let index = u32::from(self.character);
        let size = word(program, program.at(LABEL_SIZES) + 2 * index)?;
        let place = program.at(LABELS) + 4 * index;
        let (x, y) = (word(program, place)?, word(program, place + 2)?);
        for column in x / 8..x / 8 + size {
            if let Some(tile) =
                labels.tile_mut(column.into(), (LABELS_TOP as usize + usize::from(!y % 0x100)) / 8)
            {
                tile.attributes = palette;
            }
        }
        Ok(())
    }

    /// `0x13916`.
    fn usual(
        &self,
        program: &Program,
        beaten: &Beaten,
        players: [Option<Pointer>; 2],
    ) -> Result<u32, DataError> {
        if program.is_super() {
            return self.super_usual(program, beaten, players);
        }
        let mut table = if beaten.who[usize::from(self.character)] {
            program.at(BEATEN)
        } else {
            program.at(FLAGS)
        };
        for (player, chosen) in players.into_iter().zip(CHOSEN) {
            match player.filter(|player| player.character == self.character) {
                Some(Pointer { chosen: true, .. }) => table = program.at(chosen),
                Some(_) => table = program.at(POINTED),
                None => {}
            }
        }
        entry(program, table, self.character.into())
    }
}

/// The first frame of one of the pictures of the opponents.
fn opponent(program: &Program, ladder: &Ladder, place: usize) -> Result<u32, DataError> {
    let character = u32::from(ladder.opponents().get(place).copied().unwrap_or_default());
    let (table, index) = match place.cmp(&ladder.beaten()) {
        Ordering::Less => (PAST, character),
        Ordering::Equal => (NEXT, character),
        Ordering::Greater => (UNKNOWN, 0),
    };
    entry(program, program.at(table), index)
}

impl Plane {
    fn position(&self) -> (i16, i16) {
        ((self.at.0 >> 16) as i16, (self.at.1 >> 16) as i16)
    }

    fn is_seen(&self) -> bool {
        !matches!(self.phase, PlanePhase::Waiting(_))
    }

    /// Returns whether it has just arrived (`0x13B5A`).
    fn step(&mut self, program: &Program, sounds: &mut Vec<u16>) -> Result<bool, DataError> {
        match &mut self.phase {
            PlanePhase::Waiting(left) => {
                *left -= 1;
                if *left == 0 {
                    self.phase = PlanePhase::Flying;
                    let way = direction(self.position(), self.to);
                    sounds.push(if program.is_super() {
                        orders::PLANES[usize::from(way >= 0x80)]
                    } else {
                        PLANE_SOUND
                    });
                }
            }
            PlanePhase::Flying => {
                let (x, y) = self.position();
                if (x - self.to.0).abs() <= 3 && (y - self.to.1).abs() <= 3 {
                    self.phase = PlanePhase::Arrived(PLANE_WAIT);
                    return Ok(true);
                }
                let way = u32::from(direction((x, y), self.to).wrapping_add(2) >> 2);
                let speed = |axis: u32| {
                    let speed = word(program, program.at(VELOCITIES) + 4 * way + 2 * axis)?;
                    Ok::<_, DataError>(i32::from(speed as i16) << 8)
                };
                self.at = (self.at.0 + speed(0)?, self.at.1 + speed(1)?);
            }
            PlanePhase::Arrived(left) => {
                *left = left.wrapping_sub(1);
                if *left == 0 {
                    sounds.push(word(
                        program,
                        program.at(COUNTRY_NAMES) + 2 * u32::from(self.country),
                    )?);
                }
            }
        }
        Ok(false)
    }
}

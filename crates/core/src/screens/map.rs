//! The map with the flags of the characters, and the plane that flies between them. It is seen when the
//! characters are chosen and before each fight.

use super::{Canvas, Moving, entry, word};
use crate::{
    DataError,
    hud::bonus::{VELOCITIES, direction},
    rom::{Program, Table},
    stage,
    video::TileLayer,
};
use alloc::vec::Vec;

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

/// The countries in the map (`0x13C08`), and how each one is called (`0x13C38`).
const COUNTRIES: Table = Table(0x1_3C08);
const COUNTRY_NAMES: Table = Table(0x1_3C38);
/// How the plane looks, by direction.
const PLANES: Table = Table(0x1_4B6A);
const PLANE_SOUND: u16 = 0x3D;
/// Steps until it moves, and from its arrival until the name of the country is said.
const PLANE_WAIT: u8 = 0x32;

const BISON: u8 = 8;
const SAGAT: u8 = 9;
const BALROG: u8 = 10;
const CHARACTERS: usize = 12;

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
    flags: Vec<Flag>,
    /// Those that have been beaten, over the small faces.
    marks: Vec<(u8, (i16, i16), Moving)>,
    plane: Option<Plane>,
    pub(super) travel: Travel,
    beaten: Beaten,
}

impl Map {
    /// `screen` is 1 to choose the characters, and 17 before a fight.
    pub(super) fn new(program: &Program, screen: u32, beaten: Beaten) -> Result<Self, DataError> {
        let list = super::long(program, program.at(OBJECTS) + 4 * screen)?;
        let (mut flags, mut marks) = (Vec::new(), Vec::new());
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
                }),
                // It moves with the third layer, which starts at this height.
                FACE if !program.is_champion() => marks.push((
                    character,
                    (at.0, at.1 - 0x700),
                    Moving::of(program, program.at(MARKS), character)?,
                )),
                _ => {}
            }
        }
        let land = stage::far(program, super::PORTRAITS, 0)?;
        Ok(Self { land, flags, marks, plane: None, travel: Travel::Not, beaten })
    }

    pub(super) fn set_next(&mut self, next: u8) {
        self.beaten.next = next;
    }

    /// The plane leaves from the country of a character to that of the next fight.
    pub(super) fn leave(&mut self, program: &Program, from: u8) -> Result<(), DataError> {
        let to = self.beaten.next;
        if from == to {
            self.reach(to);
            return Ok(());
        }
        let place = |country: u8| {
            let address = program.at(COUNTRIES) + 4 * u32::from(country);
            Ok::<_, DataError>((word(program, address)? as i16, word(program, address + 2)? as i16))
        };
        let (start, to) = (place(from)?, place(to)?);
        let turn = (direction(start, to).wrapping_add(2) >> 2).wrapping_add(1) >> 3;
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
        if program.is_champion() {
            self.color_faces(program, players)?;
        }
        for flag in &mut self.flags {
            flag.step(program, &self.beaten, players, &mut self.travel, sounds)?;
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
        for (character, is_beaten) in (0..).zip(self.beaten.who) {
            let is_there = players.iter().flatten().any(|one| one.character == character);
            let palettes = if is_beaten && !is_there { GRAY_FACES } else { USUAL_FACES };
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
        canvas.back = Some((&self.land, 0));
        if let Some(plane) = self.plane.as_ref().filter(|plane| plane.is_seen()) {
            canvas.sprite(program, &plane.look, plane.position())?;
        }
        for flag in &self.flags {
            if let (Some(look), false) = (&flag.look, matches!(flag.phase, Phase::Hidden(..))) {
                canvas.sprite(program, look, flag.at)?;
            }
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
            self.phase = if program.is_champion() {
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
                self.look = Some(Moving::of(program, program.at(MARKS), character)?);
                self.phase = Phase::LastWait(LAST_REVEAL);
            }
            Phase::LastWait(left) => {
                *left -= 1;
                if *left == 0 {
                    self.phase = Phase::Still;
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
                    sounds.push(REVEAL_SOUND);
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

    /// `0x13916`.
    fn usual(
        &self,
        program: &Program,
        beaten: &Beaten,
        players: [Option<Pointer>; 2],
    ) -> Result<u32, DataError> {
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
                    sounds.push(PLANE_SOUND);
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

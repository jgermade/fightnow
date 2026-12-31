//! The bars of a fight, the clock and the rounds that each one has won, as the original has them: some rows of objects
//! that always are in the same places, whose pictures change (pool `$5000`, `0x336D6`).

mod guard;
mod health;
mod meter;
mod rounds;

use super::{
    character::{Character, Style, byte, long, word},
    fight::HEALTH,
    scene::OVER_ALL,
};
use crate::{DataError, rom::Memory, video::Object};
use alloc::vec::Vec;

/// What the bars have to know of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// Who they are, and with which style.
    pub character: Character,
    /// It is less than zero for who is beaten (`$50`).
    pub health: i16,
    /// The one who fights with them, if there is somebody.
    pub partner: Option<Partner>,
    /// They are alone against two persons, or one with a friend.
    pub is_outnumbered: bool,
    /// `$11E`.
    pub meter: u8,
    /// It is only of use when it is full, as with style X, whatever the style is (`$123`).
    pub has_whole_meter: bool,
    /// Style V is active (`$B9`).
    pub is_free: bool,
    /// Nobody else moves (`$AB`).
    pub is_freezing: bool,
    /// The strength of the last blow that they started: 0, 2 or 4 (`$82`).
    pub strength: u8,
    /// What their guard can take, and what it has taken (`$24C`).
    pub guard: [u8; 2],
    /// What it could take before it broke for the last time (`$296`).
    pub guard_before: u8,
    /// It has broken since the last step (`$2C7`).
    pub has_broken: bool,
    /// They are lying (`$279`).
    pub is_lying: bool,
    /// How they won each round (`$12A`), as in [`won`].
    pub marks: Marks,
    /// Matches won in a row (`$130`).
    pub streak: u8,
    /// How many opponents they have beaten, if there is only a round with each one (`$114`).
    pub survived: Option<u8>,
    /// Their points, if they play against the computer.
    pub score: Option<u32>,
}

/// Who fights with somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Partner {
    /// *Juni* and *Juli*, who have the same face and name. This is the health of the second one.
    Twin(i16),
    /// A friend, with their own face and name, and their health. The first one of both can be any of them.
    Friend {
        /// Who they are, and with which style.
        character: Character,
        /// `$50`.
        health: i16,
        /// They are the first one of both.
        is_first: bool,
    },
}

impl Shown {
    /// The style whose meter is seen.
    const fn meter_style(&self) -> Style {
        if self.has_whole_meter { Style::X } else { self.character.style }
    }
}

/// How somebody won each of the rounds, or zero.
pub type Marks = [u8; 2];

/// Kinds of victories (`0x23FB6`).
pub mod won {
    /// The clock says who wins.
    pub const BY_TIME: u8 = 3;
    /// With style V active.
    pub const FREE: u8 = 8;
    /// This and the strength, for a super combo.
    pub const SUPER: u8 = 0xA;
    /// For style X, all the super combos.
    pub const SUPER_X: u8 = 9;
    /// The other one was covering.
    pub const COVERED: u8 = 0x20;
    /// Without losing health.
    pub const PERFECT: u8 = 0x40;
}

/// What else they have to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Around {
    /// Steps (`$B4`).
    pub steps: u8,
    /// Pictures (`$80`).
    pub pictures: u8,
    /// What the clock says.
    pub time: u8,
    /// The guards that are breaking now while the stage is hidden, as bits (`$170`).
    pub breaking: u8,
}

/// Tile, attributes, column and line.
type Place = [u16; 4];

/// A tile with nothing.
const EMPTY: u16 = 0x20;

/// Some objects.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row<const COUNT: usize>([Place; COUNT]);

impl<const COUNT: usize> Row<COUNT> {
    fn new() -> Self {
        Self([[0; 4]; COUNT])
    }

    /// As they are in the program.
    fn read(program: &Memory, address: u32) -> Result<Self, DataError> {
        let mut row = Self::new();
        for (number, at) in row.0.iter_mut().flatten().zip((address..).step_by(2)) {
            *number = word(program, at)?;
        }
        Ok(row)
    }

    /// A line of them, from one of the sides to the middle.
    fn line(side: usize, from: [u16; 2], attributes: u16, y: u16) -> Self {
        const WIDE: u16 = 0x10;
        let mut row = Self::new();
        for (away, place) in (0..).step_by(WIDE.into()).zip(&mut row.0) {
            let x = if side == 0 { from[0] + away } else { from[1] - away };
            *place = [EMPTY, attributes, x, y];
        }
        row
    }

    /// Changes the tiles of a bar for one of those of a list, by its value.
    fn fill(&mut self, program: &Memory, list: u32, value: i16) -> Result<(), DataError> {
        const BYTES: u32 = 18;
        let from = list + BYTES * u32::from(value.max(0) as u16);
        for (place, at) in self.0.iter_mut().zip((from..).step_by(2)) {
            place[0] = word(program, at)?;
        }
        Ok(())
    }

    fn set_attributes(&mut self, attributes: u16) {
        self.0.iter_mut().for_each(|place| place[1] = attributes);
    }
}

/// The colors that change: the palettes of each side, and one for both.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Colors([[u16; 16]; 3]);

impl Colors {
    /// The palette of the hardware where they are.
    const FIRST: usize = 27;
    const BOTH: usize = 2;

    /// Some of them from an address.
    fn put(
        &mut self,
        program: &Memory,
        palette: usize,
        places: core::ops::Range<usize>,
        from: u32,
    ) -> Result<(), DataError> {
        for (color, at) in self.0[palette][places].iter_mut().zip((from..).step_by(2)) {
            *color = word(program, at)?;
        }
        Ok(())
    }

    /// The same, from one of the addresses of a list.
    fn put_one(
        &mut self,
        program: &Memory,
        palette: usize,
        places: core::ops::Range<usize>,
        (list, index): (u32, u8),
    ) -> Result<(), DataError> {
        self.put(program, palette, places, long(program, list + 4 * u32::from(index))?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Rows {
    meters: meter::Meters,
    rounds: rounds::Rounds,
    /// There is none when there are three players.
    guards: Option<guard::Guards>,
    health: health::Bars,
    colors: Colors,
}

/// All of it. There is nothing until the first step.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hud {
    rows: Option<Rows>,
    /// What it saw of the players in the last step.
    pub seen: Option<[Shown; 2]>,
}

impl Hud {
    /// Goes on for a step.
    pub fn step(
        &mut self,
        program: &Memory,
        players: &[Shown; 2],
        around: Around,
    ) -> Result<(), DataError> {
        self.seen = Some(*players);
        let Some(rows) = &mut self.rows else {
            /// The colors of all that is the same in every fight.
            const COLORS: u32 = 0x33_BC14;
            let mut colors = Colors([[0; 16]; 3]);
            colors.put(program, Colors::BOTH, 0..16, COLORS)?;
            self.rows = Some(Rows {
                meters: meter::Meters::new(program, players, &mut colors)?,
                rounds: rounds::Rounds::new(program, players, around.pictures)?,
                guards: if players.iter().any(|one| one.partner.is_some()) {
                    None
                } else {
                    Some(guard::Guards::new(program, players)?)
                },
                health: health::Bars::new(program, players, around)?,
                colors,
            });
            return Ok(());
        };
        rows.meters.step(program, players, around, &mut rows.colors)?;
        rows.rounds.step(program, players, around.pictures)?;
        if let Some(guards) = &mut rows.guards {
            guards.step(program, players, around, &mut rows.colors)?;
        }
        rows.health.step(program, players, around)
    }

    /// What each of its parts has for the hardware, by the number that the original gives them.
    pub fn parts(&self) -> [(u8, Vec<[u16; 4]>); 4] {
        let rows = self.rows.as_ref();
        [
            (5, rows.map(|rows| rows.meters.list())),
            (2, rows.map(|rows| rows.rounds.list())),
            (
                9,
                rows.map(|rows| {
                    rows.guards.as_ref().map_or(guard::NONE.into(), guard::Guards::list)
                }),
            ),
            (6, rows.map(|rows| rows.health.list())),
        ]
        .map(|(kind, list)| (kind, list.unwrap_or_default()))
    }

    /// The objects that draw it, from back to front (`0x218D8`): the meters, which are over the players, or what is behind
    /// them.
    pub fn list(&self, is_front: bool) -> Vec<Object> {
        const METERS: u8 = 5;
        const TILES: u16 = 0x6C00;
        const PART: u16 = 0x2000;
        const PLACE: u16 = 0x3FF;
        const LEFT: u16 = 0x40;
        let parts = self.parts().into_iter().filter(|(kind, _)| (*kind == METERS) == is_front);
        parts
            .flat_map(|(_, list)| list)
            .map(|[tile, attributes, x, y]| Object {
                x: x.wrapping_add(LEFT) & PLACE | OVER_ALL,
                y: y & PLACE | PART,
                code: tile.wrapping_add(TILES),
                attributes,
            })
            .collect()
    }

    /// Its palettes: the number of the first one, and their colors.
    pub fn colors(&self) -> Option<(usize, &[[u16; 16]])> {
        self.rows.as_ref().map(|rows| (Colors::FIRST, &rows.colors.0[..]))
    }
}

/// Chooses between the lists of each style.
fn by_style<T: Copy>(style: Style, [x, a, v]: [T; 3]) -> T {
    match style {
        Style::X => x,
        Style::A => a,
        Style::V => v,
    }
}

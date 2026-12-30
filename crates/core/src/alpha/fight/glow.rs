//! The colors of the players change with what happens to them: they burn, shine, or are seen in only one color
//! (`0x2FF8A`).

use crate::{
    DataError,
    alpha::character::{Character, Style, byte, long, word},
    rom::Memory,
};

/// Palettes of each player.
const PALETTES: usize = 5;
type Palette = [u16; 16];

/// The usual colors of all the characters, those that they have when something happens to them, and some of their own. Each
/// list starts with the place of those of each one.
const USUAL: u32 = 0x32_C094;
const HARMED: u32 = 0x33_29D4;
const OWN: u32 = 0x34_A7B4;
const PALETTE_BYTES: u32 = 32;

/// The ones with a name of the ways of changing them. The rest are only of a move.
pub(super) mod glows {
    pub const NONE: u8 = 0;
    pub const BURNS: u8 = 2;
    pub const SHOCKED: u8 = 4;
    pub const THROWN_FAR: u8 = 6;
    /// Images follow them.
    pub const LEAVES_TRAIL: u8 = 8;
    /// Style V starts.
    pub const FREE: u8 = 0xA;
    /// They get control again in the air.
    pub const RECOVERS: u8 = 0xE;
    /// They press buttons to get free sooner.
    pub const MASHES: u8 = 0x10;
    /// Their blow wins to another one.
    pub const WINS: u8 = 0x12;
    /// They press something when they are hit, so it takes less from them.
    pub const RESISTS: u8 = 0x14;
    /// The same, when they guard.
    pub const GUARDS_WELL: u8 = 0x16;
    /// The guard is about to break.
    pub const WEAK_GUARD: u8 = 0x1A;
}

/// How the colors of a player are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glow {
    /// What they are like now (`$2A0`).
    pub kind: u8,
    /// What they are like for some steps, and how many (`$2AE` and `$2AD`).
    pub flash: [u8; 2],
    /// Steps for which they tremble (`$27B`).
    pub trembles: u8,
    /// The last one that was seen, if it goes on (`$2A1`).
    shown: Option<u8>,
    palettes: Option<[Palette; PALETTES]>,
}

impl Default for Glow {
    fn default() -> Self {
        Self { kind: glows::NONE, flash: [0; 2], trembles: 0, shown: None, palettes: None }
    }
}

/// Whose colors they are.
#[derive(Debug, Clone, Copy)]
pub(super) struct Whose {
    pub character: Character,
    pub has_kick_colors: bool,
    pub is_second: bool,
    /// Steps of the fight (`$B4`).
    pub steps: u8,
}

/// Where a palette comes from.
#[derive(Debug, Clone, Copy)]
enum Origin {
    /// So many of their usual ones.
    Base(usize),
    /// Of those for what happens to them.
    Harmed(u32),
    Own(u32),
    /// Of the usual ones of all of them, or their own ones, with whose they are.
    UsualOf(u32, u32),
    OwnOf(u32, u32),
    At(u32),
    /// All of it is of a color.
    Only(u16),
    Bright(usize),
}
use Origin::{At, Base, Bright, Harmed, Only, Own, OwnOf, UsualOf};

impl Glow {
    pub(super) fn flash(&mut self, kind: u8, steps: u8) {
        self.flash = [kind, steps];
    }

    /// The steps go on. It says how far to the side they are seen, if they tremble (`0x27DB4`).
    pub(super) fn pass_time(&mut self) -> i16 {
        if self.flash[1] != 0 {
            self.flash[1] -= 1;
            if self.flash[1] == 0 {
                self.flash[0] = glows::NONE;
                self.shown = None;
            }
        }
        if self.trembles == 0 {
            return 0;
        }
        self.trembles -= 1;
        if self.trembles & 1 != 0 { 1 } else { -1 }
    }

    /// Who starts to be hurt has only the colors of that (`0x2BAC0`).
    pub(super) fn start_hurt(&mut self) {
        if self.kind > glows::THROWN_FAR {
            self.kind = glows::NONE;
        }
    }

    /// The five palettes, if they are not the usual ones.
    pub fn palettes(&self) -> Option<&[Palette; PALETTES]> {
        self.palettes.as_ref()
    }

    /// Changes the colors for the next picture (`0x2FF8A`).
    pub(super) fn paint(&mut self, program: &Memory, whose: Whose) -> Result<(), DataError> {
        let kind = if self.flash[1] != 0 { self.flash[0] } else { self.kind };
        let is_always = matches!(kind, glows::BURNS | glows::SHOCKED | 0xC);
        let is_new = self.shown != Some(kind);
        self.shown = Some(self.kind);
        if !is_new && !is_always {
            return Ok(());
        }
        let mut palettes = match self.palettes {
            Some(palettes) => palettes,
            None => whose.usual(program)?,
        };
        let mut set = |to: usize, from: Origin| -> Result<(), DataError> {
            palettes[to] = whose.read(program, from)?;
            Ok(())
        };
        let mut base = |count: usize| (0..count).try_for_each(|one| set(one, Base(one)));
        let v = whose.number();
        let is_odd = u32::from(whose.steps & 1);
        // How many palettes have their body, and what else they have for that.
        let body = whose.body(program)?;
        let both = body >= 4;
        match kind {
            0 | 0xC => base(3)?,
            2 | 4 => {
                let one = u32::from(kind - 2) + is_odd;
                set(0, Harmed(if body == 2 { 0x18 + one } else { one }))?;
                match body {
                    4 | 6 => set(1, Harmed(0x18 + one))?,
                    8 => set(1, Harmed(one))?,
                    _ => {}
                }
            }
            6 => {
                set(4, Harmed(0xE))?;
                set(0, Harmed(8 + v))?;
            }
            8 => {
                base(2)?;
                set(3, Base(3))?;
                set(4, Base(4))?;
            }
            0xA => {
                base(2)?;
                let first = 4 + 2 * u32::from(whose.has_kick_colors);
                set(3, Harmed(first))?;
                set(4, Harmed(first + 1))?;
            }
            0xE | 0x18 => {
                let color = if kind == 0xE { 0xFFF } else { 0 };
                set(0, Only(color))?;
                if both {
                    set(1, Only(color))?;
                }
            }
            0x10 => {
                set(0, Bright(0))?;
                if both {
                    set(1, Bright(1))?;
                }
            }
            0x12 | 0x14 | 0x16 => {
                let one = u32::from(kind / 2) + 0xC;
                set(0, Harmed(if body == 2 { one + 7 } else { one }))?;
                match body {
                    4 | 6 => set(1, Harmed(one + 0xD))?,
                    8 => set(1, Harmed(one))?,
                    _ => {}
                }
            }
            // (`0x30250`) The next one would be code, so it is not one of them.
            0x1C => {
                const BLUE: u16 = 0x53F;
                set(0, Only(BLUE))?;
                if both {
                    set(1, Only(BLUE))?;
                }
            }
            0x1A => {
                const RED: u16 = 0xF00;
                base(2)?;
                set(3, Only(RED))?;
                if both {
                    set(4, Only(RED))?;
                }
            }
            0x20 => set(0, Own(v))?,
            0x22 => {
                set(0, Base(0))?;
                set(3, Own(5 * v + 3))?;
                set(4, Own(5 * v + 4))?;
            }
            0x24 | 0x26 | 0x28 => {
                set(0, Base(0))?;
                set(1, Own(u32::from(kind - 0x24) / 2 + 3 * v))?;
            }
            0x2A | 0x40 | 0x62 => set(1, Own(0))?,
            0x2C => {
                set(0, Base(0))?;
                set(2, Own(1))?;
            }
            0x2E => {
                set(0, Base(0))?;
                set(1, Own(0))?;
            }
            0x30..=0x38 => set(0, Own(u32::from(kind - 0x30) / 2 + 5 * v))?,
            0x3A => set(0, Own(v))?,
            0x3C => set(2, Own(v + 6))?,
            0x3E => set(0, Own(4 * v))?,
            0x42 => {
                set(0, Base(0))?;
                set(1, Own(whose.is_second.into()))?;
            }
            0x44 => {
                set(3, UsualOf(5 * v, 0xA))?;
                set(4, UsualOf(5 * v + 1, 0xA))?;
            }
            0x46 => {
                base(2)?;
                set(2, Own(0))?;
            }
            0x48..=0x4C => {
                let first = u32::from(kind - 0x48) + 6 * v + 1;
                set(0, Own(first))?;
                set(1, Own(first + 1))?;
            }
            0x4E => {
                base(2)?;
                for one in 0..3 {
                    set(2 + one as usize, Own(3 * v + 0x2B + one))?;
                }
            }
            0x50 => {
                set(1, UsualOf(1, 0xF))?;
                set(3, UsualOf(5 * v, 0x19))?;
                set(4, OwnOf(0xC, 0x19))?;
            }
            0x52 => {
                const SHOWN: u32 = 0x33_9774 + 0xF0;
                set(0, Base(0))?;
                set(3, At(long(program, SHOWN)?))?;
            }
            0x54 => set(1, UsualOf(5 * v, 1))?,
            0x56 => set(1, UsualOf(0xA, 0xA))?,
            0x58 => set(1, UsualOf(5 * v, 0x10))?,
            0x5A => set(1, UsualOf(5 * v, 0xD))?,
            0x5C => set(1, UsualOf(0xB, 0xA))?,
            0x5E | 0x60 => {
                let one = if kind == 0x5E { 0x29 } else { 0x2A };
                set(0, Own(one))?;
                set(1, Own(one))?;
                set(2, Own(0))?;
            }
            _ => {}
        }
        if kind == 0xC {
            self.kind = glows::NONE;
            self.shown = Some(glows::NONE);
        }
        self.palettes = Some(palettes);
        Ok(())
    }
}

impl Whose {
    /// Which of their sets of colors it is.
    fn number(&self) -> u32 {
        2 * self.character.style.colors() + u32::from(self.has_kick_colors)
    }

    /// Which palettes their body has (`0x2C0E4`).
    fn body(&self, program: &Memory) -> Result<u8, DataError> {
        const BODIES: u32 = Memory::encrypted(0x2_C0E4);
        let style = match self.character.style {
            Style::X => 0,
            Style::A => 1,
            Style::V => 2,
        };
        byte(program, BODIES + 4 * u32::from(self.character.index) + style)
    }

    pub(super) fn usual(&self, program: &Memory) -> Result<[Palette; PALETTES], DataError> {
        let mut palettes = [[0; 16]; PALETTES];
        for (index, palette) in palettes.iter_mut().enumerate() {
            *palette = self.read(program, Base(index))?;
        }
        Ok(palettes)
    }

    fn read(&self, program: &Memory, from: Origin) -> Result<Palette, DataError> {
        let own = u32::from(self.character.index);
        let of = |list, who, index| {
            Ok(list + u32::from(word(program, list + 2 * who)?) + PALETTE_BYTES * index)
        };
        let usual = |index| of(USUAL, own, PALETTES as u32 * self.number() + index as u32);
        let (address, is_bright) = match from {
            Base(index) => (usual(index)?, false),
            Bright(index) => (usual(index)?, true),
            Harmed(index) => (of(HARMED, own, index)?, false),
            Own(index) => (of(OWN, own, index)?, false),
            UsualOf(index, who) => (of(USUAL, who, index)?, false),
            OwnOf(index, who) => (of(OWN, who, index)?, false),
            At(address) => (address, false),
            Only(color) => return Ok([color; 16]),
        };
        let mut palette = [0; 16];
        for (color, at) in palette.iter_mut().zip((address..).step_by(2)) {
            *color = word(program, at)? & 0xFFF;
            if is_bright {
                *color = [8, 4, 0].into_iter().fold(0, |sum, place| {
                    sum | (*color >> place & 0xF).saturating_add(2).min(0xF) << place
                });
            }
        }
        Ok(palette)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flash_lasts_some_steps() {
        let mut glow = Glow { shown: Some(glows::WINS), ..Glow::default() };
        glow.flash(glows::WINS, 2);
        glow.pass_time();
        assert_eq!(glow.flash, [glows::WINS, 1]);
        glow.pass_time();
        assert_eq!(glow.flash, [glows::NONE, 0]);
        assert_eq!(glow.shown, None, "the colors have to be read again");
    }

    #[test]
    fn who_trembles_goes_to_both_sides() {
        let mut glow = Glow { trembles: 3, ..Glow::default() };
        assert_eq!([(); 4].map(|()| glow.pass_time()), [-1, 1, -1, 0]);
    }

    #[test]
    fn who_is_hurt_keeps_only_the_colors_of_that() {
        for (before, after) in [
            (glows::BURNS, glows::BURNS),
            (glows::THROWN_FAR, glows::THROWN_FAR),
            (glows::FREE, glows::NONE),
            (glows::WEAK_GUARD, glows::NONE),
        ] {
            let mut glow = Glow { kind: before, ..Glow::default() };
            glow.start_hurt();
            assert_eq!(glow.kind, after);
        }
    }
}

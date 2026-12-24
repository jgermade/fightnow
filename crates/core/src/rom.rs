//! The user's ROM set, of one of the [variants](Variant) of *Street Fighter II* or of *Super Street Fighter II*.
//!
//! Files are recognised by size and CRC-32. Their names do not matter.

use crate::{
    checksum::crc32,
    sound::track::Track,
    zip::{Zip, ZipError},
};
use alloc::{string::String, sync::Arc, vec, vec::Vec};
use core::fmt;

mod champion;
mod cipher;
mod super_game;

/// The variants of the game. The set tells which one is played.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Variant {
    /// *The World Warrior* (World 910522), `sf2` in MAME.
    #[default]
    WorldWarrior,
    /// *Champion Edition* (World 920313), `sf2ceea` in MAME.
    ChampionEdition,
    /// *Super Street Fighter II* (World 930911), `ssf2r1` in MAME. It is another game with the same engine.
    Super,
}

impl Variant {
    /// All of them, from the first one.
    pub const ALL: [Self; 3] = [Self::WorldWarrior, Self::ChampionEdition, Self::Super];

    fn chips(self) -> &'static [Chip] {
        match self {
            Self::WorldWarrior => &WORLD_WARRIOR,
            Self::ChampionEdition => &CHAMPION_EDITION,
            Self::Super => &SUPER,
        }
    }
}

impl fmt::Display for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WorldWarrior => "`sf2` set (Street Fighter II: The World Warrior, World 910522)",
            Self::ChampionEdition => {
                "`sf2ceea` set (Street Fighter II': Champion Edition, World 920313)"
            }
            Self::Super => "`ssf2r1` set (Super Street Fighter II, World 930911)",
        })
    }
}

/// Where the contents of a ROM chip go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    Program,
    /// What changes in the parts of the program that the processor runs, by exclusive or.
    Cipher,
    Graphics,
    SoundProgram,
    Samples,
}

/// One ROM chip. Its data is split in units of `unit` bytes, written every `stride` bytes.
#[derive(Debug, Clone, Copy)]
struct Chip {
    /// Usual name, only for messages.
    name: &'static str,
    size: u32,
    crc: u32,
    region: Region,
    offset: usize,
    unit: usize,
    stride: usize,
    /// The two bytes of each word are the other way round.
    swapped: bool,
}

const fn chip(name: &'static str, crc: u32, region: Region, offset: usize) -> Chip {
    let (size, unit, stride) = match region {
        Region::Program | Region::Cipher => (0x2_0000, 1, 2),
        Region::Graphics => (0x8_0000, 2, 8),
        Region::SoundProgram => (0x1_0000, 1, 1),
        Region::Samples => (0x2_0000, 1, 1),
    };
    Chip { name, size, crc, region, offset, unit, stride, swapped: false }
}

/// A chip with a part of the program on its own.
const fn whole(name: &'static str, crc: u32, offset: usize) -> Chip {
    Chip { size: 0x8_0000, stride: 1, swapped: true, ..chip(name, crc, Region::Program, offset) }
}

// The PLD dumps that some sets include are not needed.
const WORLD_WARRIOR: [Chip; 23] = [
    chip("sf2e_30g.11e", 0xFE39_EE33, Region::Program, 0x0_0000),
    chip("sf2e_37g.11f", 0xFB92_CD74, Region::Program, 0x0_0001),
    chip("sf2e_31g.12e", 0x69A0_A301, Region::Program, 0x4_0000),
    chip("sf2e_38g.12f", 0x5E22_DB70, Region::Program, 0x4_0001),
    chip("sf2e_28g.9e", 0x8BF9_F1E5, Region::Program, 0x8_0000),
    chip("sf2e_35g.9f", 0x626E_F934, Region::Program, 0x8_0001),
    chip("sf2_29b.10e", 0xBB4A_F315, Region::Program, 0xC_0000),
    chip("sf2_36b.10f", 0xC02A_13EB, Region::Program, 0xC_0001),
    chip("sf2-5m.4a", 0x22C9_CC8E, Region::Graphics, 0x00_0000),
    chip("sf2-7m.6a", 0x5721_3BE8, Region::Graphics, 0x00_0002),
    chip("sf2-1m.3a", 0xBA52_9B4F, Region::Graphics, 0x00_0004),
    chip("sf2-3m.5a", 0x4B1B_33A8, Region::Graphics, 0x00_0006),
    chip("sf2-6m.4c", 0x2C7E_2229, Region::Graphics, 0x20_0000),
    chip("sf2-8m.6c", 0xB554_8F17, Region::Graphics, 0x20_0002),
    chip("sf2-2m.3c", 0x14B8_4312, Region::Graphics, 0x20_0004),
    chip("sf2-4m.5c", 0x5E9C_D89A, Region::Graphics, 0x20_0006),
    chip("sf2-13m.4d", 0x994B_FA58, Region::Graphics, 0x40_0000),
    chip("sf2-15m.6d", 0x3E66_AD9D, Region::Graphics, 0x40_0002),
    chip("sf2-9m.3d", 0xC1BE_FAA8, Region::Graphics, 0x40_0004),
    chip("sf2-11m.5d", 0x0627_C831, Region::Graphics, 0x40_0006),
    chip("sf2_09.12a", 0xA482_3A1B, Region::SoundProgram, 0),
    chip("sf2_18.11c", 0x7F16_2009, Region::Samples, 0x0_0000),
    chip("sf2_19.12c", 0xBEAD_E53F, Region::Samples, 0x2_0000),
];

const CHAMPION_EDITION: [Chip; 18] = [
    whole("s92e_23a.8f", 0x3F84_6B74, 0x00_0000),
    whole("s92_22a.7f", 0x99F1_CCA4, 0x08_0000),
    whole("s92_21a.6f", 0x925A_7877, 0x10_0000),
    chip("s92-1m.3a", 0x03B0_D852, Region::Graphics, 0x00_0000),
    chip("s92-3m.5a", 0x8402_89EC, Region::Graphics, 0x00_0002),
    chip("s92-2m.4a", 0xCDB5_F027, Region::Graphics, 0x00_0004),
    chip("s92-4m.6a", 0xE279_9472, Region::Graphics, 0x00_0006),
    chip("s92-5m.7a", 0xBA8A_2761, Region::Graphics, 0x20_0000),
    chip("s92-7m.9a", 0xE584_BFB5, Region::Graphics, 0x20_0002),
    chip("s92-6m.8a", 0x21E3_F87D, Region::Graphics, 0x20_0004),
    chip("s92-8m.10a", 0xBEFC_47DF, Region::Graphics, 0x20_0006),
    chip("s92-10m.3c", 0x9606_87D5, Region::Graphics, 0x40_0000),
    chip("s92-12m.5c", 0x978E_CD18, Region::Graphics, 0x40_0002),
    chip("s92-11m.4c", 0xD6EC_9A0A, Region::Graphics, 0x40_0004),
    chip("s92-13m.6c", 0xED2C_67F6, Region::Graphics, 0x40_0006),
    chip("s92_09.11a", 0x08F6_B60E, Region::SoundProgram, 0),
    chip("s92_18.11c", 0x7F16_2009, Region::Samples, 0x0_0000),
    chip("s92_19.12c", 0xBEAD_E53F, Region::Samples, 0x2_0000),
];

/// A mask ROM with graphics of *Super Street Fighter II*.
const fn mask(name: &'static str, size: u32, crc: u32, offset: usize) -> Chip {
    Chip { size, ..chip(name, crc, Region::Graphics, offset) }
}

/// The same with the file that decrypts it.
const fn cipher(name: &'static str, crc: u32, offset: usize) -> Chip {
    Chip { region: Region::Cipher, ..whole(name, crc, offset) }
}

/// A chip of samples of that game.
const fn voice(name: &'static str, crc: u32, offset: usize) -> Chip {
    Chip { size: 0x8_0000, ..chip(name, crc, Region::Samples, offset) }
}

const SUPER: [Chip; 27] = [
    whole("ssfe.03", 0xA597_745D, 0x00_0000),
    whole("ssfe.04", 0xB082_AA67, 0x08_0000),
    whole("ssfe.05", 0x02B9_C137, 0x10_0000),
    whole("ssfe.06", 0x70D4_70C5, 0x18_0000),
    whole("ssfe.07", 0x2409_001D, 0x20_0000),
    cipher("ssfex.03", 0x2969_0C24, 0x00_0000),
    cipher("ssfex.04", 0xD001_E53A, 0x08_0000),
    cipher("ssfex.05", 0xA456_02E4, 0x10_0000),
    cipher("ssfex.06", 0xAE3C_8A14, 0x18_0000),
    cipher("ssfex.07", 0xF88F_584E, 0x20_0000),
    mask("ssf.13m", 0x20_0000, 0xCF94_D275, 0x00_0000),
    mask("ssf.15m", 0x20_0000, 0x5EB7_03AF, 0x00_0002),
    mask("ssf.17m", 0x20_0000, 0xFFA6_0E0F, 0x00_0004),
    mask("ssf.19m", 0x20_0000, 0x34E8_25C5, 0x00_0006),
    mask("ssf.14m", 0x10_0000, 0xB7CC_32E7, 0x80_0000),
    mask("ssf.16m", 0x10_0000, 0x8376_AD18, 0x80_0002),
    mask("ssf.18m", 0x10_0000, 0xF5B1_B336, 0x80_0004),
    mask("ssf.20m", 0x10_0000, 0x459D_5C6B, 0x80_0006),
    Chip { size: 0x2_0000, ..chip("ssf.01", 0xEB24_7E8C, Region::SoundProgram, 0) },
    voice("ssf.q01", 0xA6F9_DA5C, 0x00_0000),
    voice("ssf.q02", 0x8C66_AE26, 0x08_0000),
    voice("ssf.q03", 0x695C_C2CA, 0x10_0000),
    voice("ssf.q04", 0x9D9E_BE32, 0x18_0000),
    voice("ssf.q05", 0x4770_E7B7, 0x20_0000),
    voice("ssf.q06", 0x4E79_C951, 0x28_0000),
    voice("ssf.q07", 0xCDD1_4313, 0x30_0000),
    voice("ssf.q08", 0x6F5A_088C, 0x38_0000),
];

/// The key of its encryption, which the newer sets bring instead of the files of above.
const SUPER_KEY: Chip =
    Chip { size: cipher::KEY_BYTES as u32, ..chip("ssf2.key", 0xE469_CCBB, Region::Cipher, 0) };

/// The bytes that the graphics of the second board are ordered in, and what is read from them at once.
const SHUFFLED: (usize, usize) = (0x20_0000, 8);

/// Puts the graphics of the second board in the order of the first one: in each part, those in even places are first.
fn unshuffle(graphics: &mut [u8]) {
    let (size, unit) = SHUFFLED;
    for part in graphics.chunks_exact_mut(size) {
        let old = part.to_vec();
        let units = old.chunks_exact(unit);
        let evens = units.clone().step_by(2).chain(units.skip(1).step_by(2));
        part.chunks_exact_mut(unit).zip(evens).for_each(|(new, old)| new.copy_from_slice(old));
    }
}

/// A ROM chip that was not found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingChip {
    /// Usual file name of the chip.
    pub name: &'static str,
    /// Expected size in bytes.
    pub size: u32,
    /// Expected CRC-32.
    pub crc: u32,
    /// Size and CRC-32 of a supplied file that has the usual name but other contents.
    pub same_name: Option<(u32, u32)>,
}

/// Why a ROM set was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RomError {
    /// The zip file as a whole could not be read.
    Zip(ZipError),
    /// One file of the zip could not be read.
    File(String, ZipError),
    /// These chips of that variant are missing.
    Missing(Variant, Vec<MissingChip>),
}

impl fmt::Display for RomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zip(error) => write!(f, "{error}"),
            Self::File(name, error) => write!(f, "{name}: {error}"),
            Self::Missing(variant, chips) => {
                write!(
                    f,
                    "this is not a complete {variant}; {} of {} files are missing:",
                    chips.len(),
                    variant.chips().len()
                )?;
                for chip in chips {
                    write!(f, "\n  {} ({} bytes, CRC-32 {:08x})", chip.name, chip.size, chip.crc)?;
                    if let Some((size, crc)) = chip.same_name {
                        write!(
                            f,
                            ": the supplied file with this name is different ({size} bytes, \
                             CRC-32 {crc:08x})"
                        )?;
                    }
                }
                Ok(())
            }
        }
    }
}

impl core::error::Error for RomError {}

/// A complete ROM set, with the chips combined into the regions the hardware sees.
#[derive(Clone, PartialEq, Eq)]
pub struct RomSet {
    /// 68000 program and game data, from 1 MiB to 2.5 MiB, big-endian.
    pub program: Program,
    /// Graphics, 6 MiB or 12 MiB, in the byte order the video hardware reads.
    pub graphics: Vec<u8>,
    /// Z80 sound program, 64 KiB.
    pub sound_program: Vec<u8>,
    /// OKI MSM6295 samples, 256 KiB.
    pub samples: Vec<u8>,
    /// Music that a [mod](crate::mods) brings, and the orders whose place it takes.
    pub tracks: Vec<(u8, Arc<Track>)>,
}

struct Candidate {
    name: String,
    size: u32,
    crc: u32,
}

impl Candidate {
    fn is(&self, chip: &Chip) -> bool {
        (self.size, self.crc) == (chip.size, chip.crc)
    }
}

/// The variant that has more of its chips there.
fn find_variant(candidates: &[Candidate]) -> Variant {
    let found = |variant: &Variant| {
        variant.chips().iter().filter(|chip| candidates.iter().any(|c| c.is(chip))).count()
    };
    // The first one if none does better.
    Variant::ALL.into_iter().rev().max_by_key(found).unwrap_or_default()
}

impl RomSet {
    /// Reads a set from the bytes of a zip file.
    pub fn from_zip(data: &[u8]) -> Result<Self, RomError> {
        let zip = Zip::new(data).map_err(RomError::Zip)?;
        let candidates: Vec<_> = zip
            .entries()
            .iter()
            .map(|e| Candidate { name: e.name.clone(), size: e.size, crc: e.crc })
            .collect();
        Self::assemble(find_variant(&candidates), &candidates, |i| {
            let entry = &zip.entries()[i];
            zip.read(entry).map_err(|error| RomError::File(entry.name.clone(), error))
        })
    }

    /// Reads a set from loose files, given as name and contents.
    pub fn from_files(files: &[(String, Vec<u8>)]) -> Result<Self, RomError> {
        let candidates: Vec<_> = files
            .iter()
            .map(|(name, data)| Candidate {
                name: name.clone(),
                size: data.len() as u32,
                crc: crc32(data),
            })
            .collect();
        Self::assemble(find_variant(&candidates), &candidates, |i| Ok(files[i].1.clone()))
    }

    fn assemble(
        variant: Variant,
        candidates: &[Candidate],
        read: impl Fn(usize) -> Result<Vec<u8>, RomError>,
    ) -> Result<Self, RomError> {
        Self::combine(variant, variant.chips(), candidates, read)
    }

    fn combine(
        variant: Variant,
        chips: &[Chip],
        candidates: &[Candidate],
        read: impl Fn(usize) -> Result<Vec<u8>, RomError>,
    ) -> Result<Self, RomError> {
        let find = |chip: &Chip| candidates.iter().position(|one| one.is(chip));
        // The older sets bring the program also without encrypting, more or less, and the newer ones the key.
        let is_cipher = |chip: &&Chip| chip.region == Region::Cipher;
        let has_ciphers = chips.iter().filter(is_cipher).all(|chip| find(chip).is_some());
        let key = if has_ciphers { None } else { find(&SUPER_KEY) };
        // Without either of them, the key is what is missing.
        let needed = chips.iter().filter(|chip| has_ciphers || !is_cipher(chip));
        let no_key = (!has_ciphers && key.is_none()).then_some(&SUPER_KEY);
        let missing: Vec<_> = needed
            .chain(no_key)
            .filter(|chip| find(chip).is_none())
            .map(|chip| MissingChip {
                name: chip.name,
                size: chip.size,
                crc: chip.crc,
                same_name: candidates
                    .iter()
                    .find(|c| {
                        c.name.rsplit(['/', '\\']).next().is_some_and(|name| name == chip.name)
                    })
                    .map(|c| (c.size, c.crc)),
            })
            .collect();
        if !missing.is_empty() {
            return Err(RomError::Missing(variant, missing));
        }

        let region = |region| -> Result<Vec<u8>, RomError> {
            let chips = || chips.iter().filter(|c| c.region == region);
            let mut out = vec![0; chips().map(|c| c.size as usize).sum()];
            for chip in chips() {
                let mut data = read(find(chip).expect("missing chips were reported above"))?;
                if chip.swapped {
                    data.chunks_exact_mut(2).for_each(|word| word.swap(0, 1));
                }
                for (i, unit) in data.chunks_exact(chip.unit).enumerate() {
                    let at = chip.offset + i * chip.stride;
                    out[at..at + chip.unit].copy_from_slice(unit);
                }
            }
            Ok(out)
        };
        let data = region(Region::Program)?;
        let code = match key {
            Some(i) => cipher::decrypt(&data, &read(i)?.try_into().expect("its size is known")),
            None => {
                region(Region::Cipher)?.iter().zip(&data).map(|(one, other)| one ^ other).collect()
            }
        };
        let mut graphics = region(Region::Graphics)?;
        if variant == Variant::Super {
            unshuffle(&mut graphics);
        }
        Ok(Self {
            program: Program { data, code, variant },
            graphics,
            sound_program: region(Region::SoundProgram)?,
            samples: region(Region::Samples)?,
            tracks: Vec::new(),
        })
    }
}

/// This is added to the addresses that are already those of *Champion Edition*.
const ONLY_CHAMPION: u32 = 0x4000_0000;
/// This is added to the addresses that are already those of *Super Street Fighter II*.
const ONLY_SUPER: u32 = 0x2000_0000;
/// This is added to the address of what is encrypted, because the processor reads it as a part of the program.
const ENCRYPTED: u32 = 0x1000_0000;
/// This is added to the address of a table that the program does not have.
const NOWHERE: u32 = 0x8000_0000;

/// Where something is in the program of *The World Warrior*. [`Program::at`] says where it is in the
/// variant that is being played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Table(pub u32);

impl Table {
    /// Something that is only in *Champion Edition*, where it is in its program.
    pub const fn champion(address: u32) -> Self {
        Self(ONLY_CHAMPION | address)
    }

    /// Something that is only in *Super Street Fighter II*, where it is in its program.
    pub const fn only_super(address: u32) -> Self {
        Self(ONLY_SUPER | address)
    }

    /// The same, if it is encrypted.
    pub const fn encrypted(address: u32) -> Self {
        Self(ONLY_SUPER | ENCRYPTED | address)
    }
}

/// The 68000 program ROM: code and all the game data tables.
///
/// Addresses are the ones the 68000 uses. Reads outside of the ROM return `None`.
#[derive(Clone, PartialEq, Eq)]
pub struct Program {
    data: Vec<u8>,
    /// The same after decrypting it, which only has a meaning in the code and what is among it.
    code: Vec<u8>,
    variant: Variant,
}

impl Program {
    /// Wraps an already combined program image.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, code: Vec::new(), variant: Variant::WorldWarrior }
    }

    /// The same as if it were *Champion Edition*.
    #[cfg(test)]
    pub(crate) fn champion(data: Vec<u8>) -> Self {
        Self { data, code: Vec::new(), variant: Variant::ChampionEdition }
    }

    /// The same as if it were *Super Street Fighter II*, with nothing encrypted.
    #[cfg(test)]
    pub(crate) fn super_game(data: Vec<u8>) -> Self {
        Self { code: data.clone(), data, variant: Variant::Super }
    }

    /// All of it, to change it.
    pub(crate) fn all_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// The variant of the game that it is.
    pub fn variant(&self) -> Variant {
        self.variant
    }

    /// Whether it is *Champion Edition*, or what came from it.
    pub fn is_champion(&self) -> bool {
        self.variant != Variant::WorldWarrior
    }

    /// Whether it is *Champion Edition* itself.
    pub fn is_only_champion(&self) -> bool {
        self.variant == Variant::ChampionEdition
    }

    /// Whether it is *Super Street Fighter II*.
    pub fn is_super(&self) -> bool {
        self.variant == Variant::Super
    }

    /// Where a table is in this program. If it does not have it, that is out of the program.
    pub fn at(&self, table: Table) -> u32 {
        match self.variant {
            Variant::WorldWarrior => table.0,
            Variant::ChampionEdition if table.0 & ONLY_CHAMPION != 0 => table.0 ^ ONLY_CHAMPION,
            Variant::ChampionEdition => champion::TABLES
                .binary_search_by_key(&table.0, |&(address, _)| address)
                .map_or(NOWHERE | table.0, |i| champion::TABLES[i].1),
            Variant::Super if table.0 & ONLY_SUPER != 0 => table.0 ^ ONLY_SUPER,
            Variant::Super => super_game::TABLES
                .binary_search_by_key(&table.0, |&(address, _)| address)
                .map_or(NOWHERE | table.0, |i| super_game::TABLES[i].1),
        }
    }

    /// The address that a word of a table gives, from the start of that table.
    pub fn list(&self, table: Table, offset: u32) -> Option<u32> {
        let table = self.at(table);
        // Only the word can be encrypted, because the rest is read through a register.
        Some((table & !ENCRYPTED) + u32::from(self.u16(table + offset)?))
    }

    /// `N` consecutive bytes.
    pub fn bytes<const N: usize>(&self, address: u32) -> Option<[u8; N]> {
        let from = if address & ENCRYPTED == 0 { &self.data } else { &self.code };
        from.get((address & !ENCRYPTED) as usize..)?.first_chunk().copied()
    }

    /// An unsigned byte.
    pub fn u8(&self, address: u32) -> Option<u8> {
        self.bytes::<1>(address).map(|[byte]| byte)
    }

    /// A big-endian unsigned word.
    pub fn u16(&self, address: u32) -> Option<u16> {
        self.bytes(address).map(u16::from_be_bytes)
    }

    /// A big-endian signed word.
    pub fn i16(&self, address: u32) -> Option<i16> {
        self.bytes(address).map(i16::from_be_bytes)
    }

    /// A big-endian long word.
    pub fn u32(&self, address: u32) -> Option<u32> {
        self.bytes(address).map(u32::from_be_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip::tests::stored_zip;
    use alloc::{borrow::ToOwned, string::ToString};

    fn test_chip(name: &'static str, data: &[u8], region: Region, offset: usize) -> Chip {
        Chip { size: data.len() as u32, ..chip(name, crc32(data), region, offset) }
    }

    fn from_test_files(chips: &[Chip], files: &[(&str, &[u8])]) -> Result<RomSet, RomError> {
        let candidates: Vec<_> = files
            .iter()
            .map(|(name, data)| Candidate {
                name: (*name).to_owned(),
                size: data.len() as u32,
                crc: crc32(data),
            })
            .collect();
        RomSet::combine(Variant::WorldWarrior, chips, &candidates, |i| Ok(files[i].1.to_vec()))
    }

    #[test]
    fn combines_chips_whatever_their_names() {
        let chips = [
            test_chip("even", &[0x12, 0x56], Region::Program, 0),
            test_chip("odd", &[0x34, 0x78], Region::Program, 1),
            test_chip("g0", &[0, 1, 8, 9], Region::Graphics, 0),
            test_chip("g1", &[2, 3, 10, 11], Region::Graphics, 2),
            test_chip("g2", &[4, 5, 12, 13], Region::Graphics, 4),
            test_chip("g3", &[6, 7, 14, 15], Region::Graphics, 6),
        ];
        let set = from_test_files(
            &chips,
            &[
                ("z", &[6, 7, 14, 15]),
                ("y", &[4, 5, 12, 13]),
                ("x", &[2, 3, 10, 11]),
                ("w", &[0, 1, 8, 9]),
                ("unrelated", &[1, 2, 3]),
                ("v", &[0x34, 0x78]),
                ("u", &[0x12, 0x56]),
            ],
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(set.program.u32(0), Some(0x1234_5678));
        assert_eq!(set.program.i16(2), Some(0x5678));
        assert_eq!(set.program.u16(3), None);
        assert_eq!(set.graphics, (0..16).collect::<Vec<u8>>());
    }

    #[test]
    fn swaps_the_bytes_of_the_chips_that_have_them_so() {
        let data = [0x34, 0x12, 0x78, 0x56];
        let half = Chip { stride: 1, swapped: true, ..test_chip("p", &data, Region::Program, 0) };
        let set = from_test_files(&[half], &[("p", &data)]).unwrap();
        assert_eq!(set.program.u32(0), Some(0x1234_5678));
    }

    #[test]
    fn the_files_tell_the_variant() {
        let like = |chips: &[Chip]| {
            let own = |c: &Chip| Candidate { name: String::new(), size: c.size, crc: c.crc };
            find_variant(&chips.iter().map(own).collect::<Vec<_>>())
        };
        assert_eq!(like(&WORLD_WARRIOR[..3]), Variant::WorldWarrior);
        assert_eq!(like(&CHAMPION_EDITION[..3]), Variant::ChampionEdition);
        assert_eq!(like(&[]), Variant::WorldWarrior);
        // The samples are the same in both.
        assert_eq!(like(&CHAMPION_EDITION[16..]), Variant::WorldWarrior);
    }

    #[test]
    fn tables_are_somewhere_else_in_champion_edition() {
        let mut program = Program::new(vec![0; 4]);
        let (table, there) = champion::TABLES[3];
        assert_eq!(program.at(Table(table)), table);
        program.variant = Variant::ChampionEdition;
        assert_eq!(program.at(Table(table)), there);
        assert_eq!(program.at(Table::champion(0x1234)), 0x1234);
        assert_eq!(program.at(Table(1)), NOWHERE | 1);
        assert!(champion::TABLES.is_sorted_by_key(|&(table, _)| table));
    }

    #[test]
    fn super_has_tables_that_are_encrypted_and_tables_that_are_not() {
        let mut program = Program::new(vec![0, 2, 0, 4, 0, 6]);
        program.code = vec![0, 1, 0, 3, 0, 5];
        program.variant = Variant::Super;
        let (plain, encrypted) = (Table::only_super(2), Table::encrypted(2));
        assert_eq!(program.u16(program.at(plain)), Some(4));
        assert_eq!(program.u16(program.at(encrypted)), Some(3));
        // The lists start at the table in both cases.
        assert_eq!(program.list(plain, 2), Some(2 + 6));
        assert_eq!(program.list(encrypted, 2), Some(2 + 5));
        assert!(super_game::TABLES.is_sorted_by_key(|&(table, _)| table));
    }

    #[test]
    fn reports_what_is_missing() {
        let chips = [
            test_chip("one", &[1], Region::Program, 0),
            test_chip("two", &[2], Region::Program, 1),
            test_chip("three", &[3], Region::Samples, 0),
        ];
        let Err(RomError::Missing(_, missing)) =
            from_test_files(&chips, &[("one", &[1]), ("dir/two", &[9, 9])])
        else {
            panic!("the set should be incomplete");
        };
        assert_eq!(missing.iter().map(|m| m.name).collect::<Vec<_>>(), ["two", "three"]);
        assert_eq!(missing[0].same_name, Some((2, crc32(&[9, 9]))));
        assert_eq!(missing[1].same_name, None);
    }

    #[test]
    fn a_zip_of_something_else_gives_a_readable_error() {
        let data = stored_zip(&[("readme.txt", b"hello"), ("sf2_09.12a", b"not it")]);
        let message = RomSet::from_zip(&data).err().unwrap().to_string();
        assert!(message.contains("23 of 23 files are missing"), "{message}");
        assert!(message.contains("sf2_09.12a (65536 bytes, CRC-32 a4823a1b): the supplied file"));
        assert_eq!(RomSet::from_zip(b"junk").err(), Some(RomError::Zip(ZipError::NotAZip)));
    }
}

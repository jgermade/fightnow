//! The user's ROM set, of one of the [variants](Variant) of *Street Fighter II* or of *Super Street Fighter II*, or of
//! [*Street Fighter Alpha 3*](crate::alpha).
//!
//! Files are recognised by size and CRC-32. Their names do not matter.

use crate::{
    alpha::Version,
    checksum::crc32,
    sound::track::Track,
    zip::{Zip, ZipError},
};
use alloc::{string::String, sync::Arc, vec, vec::Vec};
use core::{fmt, ops::Deref};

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
}

/// What a set can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// *Street Fighter II*, or what came from it.
    Street(Variant),
    /// *Street Fighter Alpha 3*.
    Alpha(Version),
}

impl Default for Kind {
    fn default() -> Self {
        Self::Street(Variant::default())
    }
}

/// Whether a file is as large as the keys of the encrypted games, which can come apart from the rest.
pub fn is_key(data: &[u8]) -> bool {
    data.len() == ALPHA_WORLD_KEY.size as usize
}

impl Kind {
    fn all() -> impl DoubleEndedIterator<Item = Self> {
        let alpha = Version::ALL.into_iter().map(Self::Alpha);
        Variant::ALL.into_iter().map(Self::Street).chain(alpha)
    }

    fn chips(self) -> &'static [Chip] {
        match self {
            Self::Street(Variant::WorldWarrior) => &WORLD_WARRIOR,
            Self::Street(Variant::ChampionEdition) => &CHAMPION_EDITION,
            Self::Street(Variant::Super) => &SUPER,
            Self::Alpha(Version::World) => &ALPHA_WORLD,
            Self::Alpha(Version::Usa) => &ALPHA_USA,
        }
    }

    /// The key of the games of the second board.
    fn key(self) -> Option<&'static Chip> {
        match self {
            Self::Street(Variant::WorldWarrior | Variant::ChampionEdition) => None,
            Self::Street(Variant::Super) => Some(&SUPER_KEY),
            Self::Alpha(Version::World) => Some(&ALPHA_WORLD_KEY),
            Self::Alpha(Version::Usa) => Some(&ALPHA_USA_KEY),
        }
    }

    /// The one that has more of its chips there.
    fn find(candidates: &[Candidate]) -> Self {
        let found = |kind: &Self| {
            kind.chips().iter().filter(|chip| candidates.iter().any(|c| c.is(chip))).count()
        };
        // The first one if none does better.
        Self::all().rev().max_by_key(found).unwrap_or_default()
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Street(variant) => write!(f, "{variant}"),
            Self::Alpha(version) => write!(f, "{version}"),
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

/// A mask ROM with graphics of the second board.
const fn mask(name: &'static str, size: u32, crc: u32, offset: usize) -> Chip {
    Chip { size, ..chip(name, crc, Region::Graphics, offset) }
}

/// The same with the file that decrypts it.
const fn cipher(name: &'static str, crc: u32, offset: usize) -> Chip {
    Chip { region: Region::Cipher, ..whole(name, crc, offset) }
}

/// A chip of samples of *Super Street Fighter II*.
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

/// A key of the encryption.
const fn key(name: &'static str, crc: u32) -> Chip {
    Chip { size: cipher::KEY_BYTES as u32, ..chip(name, crc, Region::Cipher, 0) }
}

/// The newer sets bring it instead of the files of above.
const SUPER_KEY: Chip = key("ssf2.key", 0xE469_CCBB);
const ALPHA_WORLD_KEY: Chip = key("sfa3.key", 0x54FA_39C6);
const ALPHA_USA_KEY: Chip = key("sfa3u.key", 0x4A8F_98C1);

/// *Street Fighter Alpha 3*, whose versions only have different two of the chips of the program.
const fn alpha(first: Chip, second: Chip) -> [Chip; 20] {
    const MASK: u32 = 0x40_0000;
    const fn sounds(name: &'static str, crc: u32, offset: usize) -> Chip {
        Chip { size: MASK, swapped: true, ..chip(name, crc, Region::Samples, offset) }
    }
    const fn sound_program(name: &'static str, crc: u32, offset: usize) -> Chip {
        Chip { size: 0x2_0000, ..chip(name, crc, Region::SoundProgram, offset) }
    }
    [
        first,
        second,
        whole("sz3.05c", 0x57FD_0A40, 0x10_0000),
        whole("sz3.06c", 0xF630_5F8B, 0x18_0000),
        whole("sz3.07c", 0x6EAB_0F6F, 0x20_0000),
        whole("sz3.08c", 0x910C_4A3B, 0x28_0000),
        whole("sz3.09c", 0xB29E_5199, 0x30_0000),
        whole("sz3.10b", 0xDEB2_FF52, 0x38_0000),
        mask("sz3.13m", MASK, 0x0F7A_60D9, 0x000_0000),
        mask("sz3.15m", MASK, 0x8E93_3741, 0x000_0002),
        mask("sz3.17m", MASK, 0xD6E9_8147, 0x000_0004),
        mask("sz3.19m", MASK, 0xF31A_728A, 0x000_0006),
        mask("sz3.14m", MASK, 0x5FF9_8297, 0x100_0000),
        mask("sz3.16m", MASK, 0x52B5_BDEE, 0x100_0002),
        mask("sz3.18m", MASK, 0x4063_1ED5, 0x100_0004),
        mask("sz3.20m", MASK, 0x7634_09B4, 0x100_0006),
        sound_program("sz3.01", 0xDE81_0084, 0x0_0000),
        sound_program("sz3.02", 0x7244_5DC4, 0x2_0000),
        sounds("sz3.11m", 0x1C89_EED1, 0x00_0000),
        sounds("sz3.12m", 0xF392_B13A, 0x40_0000),
    ]
}

const ALPHA_WORLD: [Chip; 20] =
    alpha(whole("sz3e.03c", 0x9762_B206, 0x00_0000), whole("sz3e.04c", 0x5AD3_F721, 0x08_0000));
const ALPHA_USA: [Chip; 20] =
    alpha(whole("sz3u.03c", 0xE007_DA2E, 0x00_0000), whole("sz3u.04c", 0x5F78_F0E7, 0x08_0000));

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
    /// These chips of that game are missing.
    Missing(Kind, Vec<MissingChip>),
    /// It is another game than the one that was asked for.
    Another(Kind),
}

impl fmt::Display for RomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zip(error) => write!(f, "{error}"),
            Self::File(name, error) => write!(f, "{name}: {error}"),
            Self::Another(kind @ Kind::Alpha(_)) => {
                write!(f, "this is the {kind}, which has another engine")
            }
            Self::Another(kind) => write!(f, "this is the {kind}, which is another game"),
            Self::Missing(kind, chips) => {
                write!(
                    f,
                    "this is not a complete {kind}; {} of {} files are missing:",
                    chips.len(),
                    kind.chips().len()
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

/// The contents of the chips of a set, in the order that the hardware sees them.
pub(crate) struct Contents {
    pub kind: Kind,
    pub memory: Memory,
    pub graphics: Vec<u8>,
    pub sound_program: Vec<u8>,
    pub samples: Vec<u8>,
}

impl Contents {
    /// The keys are those that are not in the file, if it needs one of them.
    pub fn from_zip(data: &[u8], keys: &[Vec<u8>]) -> Result<Self, RomError> {
        let zip = Zip::new(data).map_err(RomError::Zip)?;
        let mut candidates: Vec<_> = zip
            .entries()
            .iter()
            .map(|e| Candidate { name: e.name.clone(), size: e.size, crc: e.crc })
            .collect();
        let kind = Kind::find(&candidates);
        let inside = candidates.len();
        candidates.extend(keys.iter().map(|key| Candidate {
            name: String::new(),
            size: key.len() as u32,
            crc: crc32(key),
        }));
        Self::assemble(kind, &candidates, |i| {
            if let Some(i) = i.checked_sub(inside) {
                return Ok(keys[i].clone());
            }
            let entry = &zip.entries()[i];
            zip.read(entry).map_err(|error| RomError::File(entry.name.clone(), error))
        })
    }

    pub fn from_files(files: &[(String, Vec<u8>)]) -> Result<Self, RomError> {
        let candidates: Vec<_> = files
            .iter()
            .map(|(name, data)| Candidate {
                name: name.clone(),
                size: data.len() as u32,
                crc: crc32(data),
            })
            .collect();
        Self::assemble(Kind::find(&candidates), &candidates, |i| Ok(files[i].1.clone()))
    }

    fn assemble(
        kind: Kind,
        candidates: &[Candidate],
        read: impl Fn(usize) -> Result<Vec<u8>, RomError>,
    ) -> Result<Self, RomError> {
        Self::combine(kind, kind.chips(), candidates, read)
    }

    fn combine(
        kind: Kind,
        chips: &[Chip],
        candidates: &[Candidate],
        read: impl Fn(usize) -> Result<Vec<u8>, RomError>,
    ) -> Result<Self, RomError> {
        let find = |chip: &Chip| candidates.iter().position(|one| one.is(chip));
        // The older sets bring the program also without encrypting, more or less, and the newer ones the key.
        let is_cipher = |chip: &&Chip| chip.region == Region::Cipher;
        let has_ciphers = kind.key().is_none()
            || chips.iter().any(|chip| is_cipher(&chip))
                && chips.iter().filter(is_cipher).all(|chip| find(chip).is_some());
        let needed_key = kind.key().filter(|_| !has_ciphers);
        // Without either of them, the key is what is missing.
        let needed = chips.iter().filter(|chip| has_ciphers || !is_cipher(chip));
        let missing: Vec<_> = needed
            .chain(needed_key)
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
            return Err(RomError::Missing(kind, missing));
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
        let code = match needed_key.and_then(find) {
            Some(i) => cipher::decrypt(&data, &read(i)?.try_into().expect("its size is known")),
            None => {
                region(Region::Cipher)?.iter().zip(&data).map(|(one, other)| one ^ other).collect()
            }
        };
        let mut graphics = region(Region::Graphics)?;
        if kind.key().is_some() {
            unshuffle(&mut graphics);
        }
        Ok(Self {
            kind,
            memory: Memory { data, code, fixes: false },
            graphics,
            sound_program: region(Region::SoundProgram)?,
            samples: region(Region::Samples)?,
        })
    }
}

impl RomSet {
    /// Reads a set from the bytes of a zip file.
    pub fn from_zip(data: &[u8]) -> Result<Self, RomError> {
        Self::from_zip_with(data, &[])
    }

    /// The same, with the keys that could be missing in the file.
    pub fn from_zip_with(data: &[u8], keys: &[Vec<u8>]) -> Result<Self, RomError> {
        Self::new(Contents::from_zip(data, keys))
    }

    /// Reads a set from loose files, given as name and contents.
    pub fn from_files(files: &[(String, Vec<u8>)]) -> Result<Self, RomError> {
        Self::new(Contents::from_files(files))
    }

    fn new(contents: Result<Contents, RomError>) -> Result<Self, RomError> {
        let contents = contents.map_err(|error| match error {
            // What it lacks does not matter.
            RomError::Missing(kind @ Kind::Alpha(_), _) => RomError::Another(kind),
            _ => error,
        })?;
        let Contents { kind, memory, graphics, sound_program, samples } = contents;
        let Kind::Street(variant) = kind else { return Err(RomError::Another(kind)) };
        let program = Program { memory, variant };
        Ok(Self { program, graphics, sound_program, samples, tracks: Vec::new() })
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

/// The ROM of the 68000: code and all the game data tables.
///
/// Addresses are the ones the 68000 uses. Reads outside of the ROM return `None`.
#[derive(Clone, PartialEq, Eq)]
pub struct Memory {
    data: Vec<u8>,
    /// The same after decrypting it, which only has a meaning in the code and what is among it.
    code: Vec<u8>,
    /// See [`fixes`](Self::fixes).
    fixes: bool,
}

/// The program of one of the [variants](Variant) of *Street Fighter II*.
#[derive(Clone, PartialEq, Eq)]
pub struct Program {
    memory: Memory,
    variant: Variant,
}

impl Deref for Program {
    type Target = Memory;

    fn deref(&self) -> &Memory {
        &self.memory
    }
}

impl Program {
    /// Wraps an already combined program image.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            memory: Memory { data, code: Vec::new(), fixes: false },
            variant: Variant::WorldWarrior,
        }
    }

    /// The same as if it were *Champion Edition*.
    #[cfg(test)]
    pub(crate) fn champion(data: Vec<u8>) -> Self {
        Self { variant: Variant::ChampionEdition, ..Self::new(data) }
    }

    /// The same as if it were *Super Street Fighter II*, with nothing encrypted.
    #[cfg(test)]
    pub(crate) fn super_game(data: Vec<u8>) -> Self {
        Self { memory: Memory::plain(data), variant: Variant::Super }
    }

    /// See [`Memory::change`].
    pub(crate) fn change(&mut self, at: usize, bytes: &[u8]) {
        self.memory.change(at, bytes);
    }

    /// See [`Memory::fixes`].
    pub(crate) fn fix(&mut self) {
        self.memory.fix();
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
}

impl Memory {
    /// One without anything encrypted.
    #[cfg(test)]
    pub(crate) fn plain(data: Vec<u8>) -> Self {
        Self { code: data.clone(), data, fixes: false }
    }

    /// One where what is encrypted has nothing to do with the rest.
    #[cfg(test)]
    pub(crate) fn with_code(data: Vec<u8>, code: Vec<u8>) -> Self {
        Self { data, code, fixes: false }
    }

    /// Whether the known mistakes of the original are corrected, which nobody does if they are not asked to.
    pub fn fixes(&self) -> bool {
        self.fixes
    }

    /// See [`fixes`](Self::fixes).
    pub(crate) fn fix(&mut self) {
        self.fixes = true;
    }

    /// Puts something in place of what there is, however the program reads it.
    pub(crate) fn change(&mut self, at: usize, bytes: &[u8]) {
        for all in [&mut self.data, &mut self.code] {
            if let Some(place) = at.checked_add(bytes.len()).and_then(|end| all.get_mut(at..end)) {
                place.copy_from_slice(bytes);
            }
        }
    }

    /// The address of something that is read as a part of the program, and so is encrypted.
    pub(crate) const fn encrypted(address: u32) -> u32 {
        ENCRYPTED | address
    }

    /// `N` consecutive bytes.
    pub fn bytes<const N: usize>(&self, address: u32) -> Option<[u8; N]> {
        let from = if address & ENCRYPTED == 0 { &self.data } else { &self.code };
        from.get((address & !ENCRYPTED) as usize..)?.first_chunk().copied()
    }

    /// The whole program, as the processor runs it and as it reads its data. The first one is empty if nothing is encrypted.
    pub fn code_and_data(&self) -> (&[u8], &[u8]) {
        (&self.code, &self.data)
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

    fn from_test_files(chips: &[Chip], files: &[(&str, &[u8])]) -> Result<Contents, RomError> {
        let candidates: Vec<_> = files
            .iter()
            .map(|(name, data)| Candidate {
                name: (*name).to_owned(),
                size: data.len() as u32,
                crc: crc32(data),
            })
            .collect();
        Contents::combine(Kind::default(), chips, &candidates, |i| Ok(files[i].1.to_vec()))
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
        assert_eq!(set.memory.u32(0), Some(0x1234_5678));
        assert_eq!(set.memory.i16(2), Some(0x5678));
        assert_eq!(set.memory.u16(3), None);
        assert_eq!(set.graphics, (0..16).collect::<Vec<u8>>());
    }

    #[test]
    fn swaps_the_bytes_of_the_chips_that_have_them_so() {
        let data = [0x34, 0x12, 0x78, 0x56];
        let half = Chip { stride: 1, swapped: true, ..test_chip("p", &data, Region::Program, 0) };
        let set = from_test_files(&[half], &[("p", &data)]).unwrap();
        assert_eq!(set.memory.u32(0), Some(0x1234_5678));
    }

    #[test]
    fn the_files_tell_the_variant() {
        let like = |chips: &[Chip]| {
            let own = |c: &Chip| Candidate { name: String::new(), size: c.size, crc: c.crc };
            Kind::find(&chips.iter().map(own).collect::<Vec<_>>())
        };
        assert_eq!(like(&WORLD_WARRIOR[..3]), Kind::Street(Variant::WorldWarrior));
        assert_eq!(like(&CHAMPION_EDITION[..3]), Kind::Street(Variant::ChampionEdition));
        assert_eq!(like(&[]), Kind::Street(Variant::WorldWarrior));
        assert_eq!(like(&ALPHA_USA[..2]), Kind::Alpha(Version::Usa));
        // Both have the rest.
        assert_eq!(like(&ALPHA_USA[2..]), Kind::Alpha(Version::World));
        // The samples are the same in both.
        assert_eq!(like(&CHAMPION_EDITION[16..]), Kind::Street(Variant::WorldWarrior));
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
    fn mistakes_are_only_corrected_if_somebody_asks() {
        let mut program = Program::new(vec![]);
        assert!(!program.fixes());
        program.fix();
        assert!(program.fixes() && program.clone().fixes());
    }

    #[test]
    fn super_has_tables_that_are_encrypted_and_tables_that_are_not() {
        let mut program = Program::new(vec![0, 2, 0, 4, 0, 6]);
        program.memory.code = vec![0, 1, 0, 3, 0, 5];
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

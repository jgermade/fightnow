//! What comes after a fight: what the winner says (`0x81C6`), the seconds to go on playing (`0x8290`) and the
//! end of the game (`0x856A`).

use super::{
    CORNER_PLACES, Canvas, Colors, Flames, Moving, PORTRAIT_CORNERS, PORTRAITS, SHADOW_PLACES,
    Shown, entry, long, portraits, versus::SUPER_FACES, word,
};
use crate::{
    DataError,
    animation::Pose,
    fight::input,
    palette::{self, decode_color},
    rng::Rng,
    rom::{Program, Table},
    sound::orders,
    sprite::{Placement, Sprite},
    video::Object,
};
use alloc::vec::Vec;

/// The portraits of the winners (`0x151B2`), and those of the losers, five for each one (`0x152D2`).
const WINNERS: [Table; 2] = [Table(0x1_51B2), Table::champion(0x1_D824)];
const LOSERS: [Table; 2] = [Table(0x1_52D2), Table::champion(0x1_DA0A)];
/// In *Super Street Fighter II* those of each side have other palettes. The winners are as before the fight.
const SUPER_LOSERS: [Table; 2] = [Table::only_super(0x3_A73E), Table::only_super(0x3_A7DE)];
const LOSER_FACES: u32 = 5;
/// Where the flames of M. Bison are, by side, and while he can go on.
const FLAMES_AT: [(i16, i16); 2] = [(0x10, 0xC8), (0xF0, 0xC8)];
const WAITING_FLAMES_AT: (i16, i16) = (0x30, 0xB8);
const FACES_AT: [(i16, i16); 2] = [(0x10, 0xC0), (0xF0, 0xC0)];
const SHADOWS_AT: [(u16, u16); 2] = [(0x10, 0x70), (0xF0, 0x70)];
const SHADOWS_WIDTH: u16 = 0x70;
const SHADOW_TILE: u16 = 0x7FD5;
/// Chun-Li is not as wide when she loses, and *Champion Edition* knows it (`0x1D87C` there).
const NARROW_SHADOWS_AT: [(u16, u16); 2] = [(0x10, 0x70), (0x100, 0x70)];
const NARROW_SHADOWS_WIDTH: u16 = 0x60;
/// What each character says when they win: 8 texts to choose from, which are always the same one.
const PHRASES: Table = Table(0x1_50D0);
/// There are 16 of them there, of the versions that are not Japanese (`0x401CE` there), and they are only of the
/// winner. The new characters have two.
const SUPER_PHRASES: Table = Table::only_super(0x4_0472);
/// Frames that each letter takes, and those that the whole text is seen.
const LETTER: usize = 2;
const SUPER_LETTER: usize = 3;
const READING: u8 = 180;
const QUOTE_MUSIC: u16 = 0x10;
const SUPER_QUOTE_MUSIC: u16 = orders::OWN | 0x36;

/// The face of who can go on: the pictures that it changes between (`0x158EE`), that of when they do
/// (`0x158CC`), where it is, and the frames of each picture by the seconds that are left (`0x1587C`).
/// The second tables have those with the other colors.
const WAITING_FACES: [Table; 2] = [Table(0x1_58EE), Table::champion(0x1_E5C6)];
const SUPER_WAITING_FACES: Table = Table::only_super(0x3_A8BE);
const SUPER_READY_FACES: Table = Table::only_super(0x3_A87E);
const READY_FACES: [Table; 2] = [Table(0x1_58CC), Table::champion(0x1_E56C)];
const FACE_AT: (i16, i16) = (0x30, 0xB0);
const FACE_SHADOW: (u16, u16) = (0x30, 0x60);
const FACE_WAITS: Table = Table(0x1_587C);
/// Its colors (`0x15686`), and those that the sprites have before them.
const FACE_COLORS: [Table; 2] = [Table(0x1_5686), Table::champion(0x1_E11A)];
const OWN_COLORS: usize = 17;
/// Which palettes go to the gray in *Champion Edition*, by character (`0x1E236` there): those of the sprites, and
/// those of the faces.
const FADING: [(&[usize], &[usize]); 12] = [
    (&[17], &[0, 16, 13]),
    (&[18, 25], &[1, 17]),
    (&[19], &[2, 18]),
    (&[20], &[3, 19]),
    (&[5], &[4, 20]),
    (&[22], &[5, 21]),
    (&[23], &[6, 22, 15]),
    (&[24], &[12, 7, 28, 23, 29]),
    (&[], &[8, 14, 24, 30]),
    (&[], &[9, 25]),
    (&[], &[10, 26]),
    (&[], &[11, 27]),
];
/// The other colors of the sprite of E. Honda, by their place after those of [`FACE_COLORS`].
const HONDA_COLORS: usize = 8;
/// The bosses have no small sprites.
const FIRST_BOSS: u8 = 8;
/// Small sprites over the faces: place in the list, position, count, attributes, layout and codes.
const DETAILS: Table = Table(0x8_E6D8);
/// Which one goes with each picture, by character. The last one is for the first picture, but at the start.
const BLANKA_DETAILS: [u32; 4] = [12, 12, 13, 11];
const GUILE_DETAILS: [u32; 3] = [9, 10, 9];
const CHUN_LI_DETAILS: [u32; 11] = [14, 14, 14, 14, 14, 14, 14, 15, 14, 15, 14];
const HONDA_DETAIL: u32 = 8;
/// In *Super Street Fighter II* the first ones are always there, and each of the others goes with its picture. When
/// they go on there is the first one of these.
type SuperDetails = (&'static [u32], &'static [[u32; 4]]);
const SUPER_DETAILS: [SuperDetails; 16] = [
    (&[0x19], &[[0x1A, 0x1B, 0x1C, 0x1B]]),
    (&[], &[]),
    (&[0x3D], &[]),
    (&[0x1D], &[[0x1E, 0x1F, 0x20, 0x1F]]),
    (&[], &[[0x3A, 0x3B, 0x3C, 0x3B]]),
    (&[0xE], &[]),
    (&[0x3E], &[[0x3F, 0x40, 0x41, 0x40]]),
    (&[0x21], &[[0x24, 0x23, 0x22, 0x23]]),
    (&[], &[]),
    (&[0x25], &[[0x26, 0x27, 0x28, 0x27]]),
    (&[0x32], &[[0x33, 0x34, 0x35, 0x34]]),
    (&[], &[]),
    (&[], &[[0x11, 0x12, 0x13, 0x12]]),
    (&[], &[]),
    (&[0x36], &[[0x37, 0x38, 0x39, 0x38]]),
    (&[0x29], &[[0x2A, 0x2B, 0x2C, 0x2B], [0x2D, 0x2E, 0x2F, 0x2E]]),
];
/// Their small sprite while the eyes shine there (`0x91F26` there).
const SHINING: Table = Table::only_super(0x1009_1F26);
/// Their colors, those of the sprites, by character and set (`0x323A2` there), and how many.
const SUPER_FACE_COLORS: Table = Table::only_super(0x3_23A2);
const SUPER_FACE_PALETTES: usize = 4;
/// Frames before the next picture that the sprite changes.
const DETAIL_AHEAD: u8 = 2;

/// The large digits (`0x184E0`), where they are and who says them (`0x184C8`).
const DIGITS: Table = Table(0x1_84E0);
const DIGITS_AT: (i16, i16) = (0x110, 0x50);
const VOICES: Table = Table(0x1_84C8);
/// Seconds, the frames of each one, and from which one on a button makes them shorter.
const SECONDS: u8 = 9;
const SECOND: u8 = 0x50;
const CAN_HURRY: u8 = 7;
const CONTINUE_MUSIC: u16 = 0x11;
const SUPER_CONTINUE_MUSIC: u16 = orders::OWN | 0x37;
const TICK: u16 = 0x23;
/// What is heard when somebody goes on, by character (`0x8526`).
const READY_VOICES: Table = Table(0x8526);
/// Then their eyes shine: where (`0x7D188`), and the tiles of each step, from the last one.
const EYES_X: Table = Table(0x7_D188);
const EYES_Y: Table = Table(0x7_D198);
const SHINES: Table = Table(0x7_D1A8);
const SHINE_PLACE: usize = 18;
const SUPER_SHINE_PLACE: usize = 88;
const SHINE_STEPS: u8 = 3;
const SHINE_STEP: u8 = 8;
/// Frames until the characters are chosen.
const READY_WAIT: u8 = 0x40;

/// Frames of the flash at the end of the game, and how much everything moves.
const FLASH: u8 = 12;
const SHAKE: usize = 8;
const RED: [u8; 3] = [255, 0, 0];
const WHITE: [u8; 3] = [255; 3];
/// The text of the end, and how long it is seen.
const GAME_OVER: u32 = 0x15;
const OVER_WAIT: u8 = 150;
const OVER_MUSIC: u16 = 0x13;
const SUPER_OVER_MUSIC: u16 = orders::OWN | 0x39;
const CHUN_LI: u8 = 5;
/// The shout of the end: that of Chun-Li, and that of the others.
const SHOUTS: [u16; 2] = [0x45, 0x43];
/// The voices of *Super Street Fighter II*: of who goes on, and of who does not.
const SUPER_READY_VOICES: Table = Table::encrypted(0xC87E);
const SUPER_SHOUTS: Table = Table::encrypted(0xC83E);

/// The voice that says the seconds. In *Super Street Fighter II* there is none for the last one.
fn count(program: &Program, seconds: u8) -> Result<Option<u16>, DataError> {
    let voice = word(program, program.at(VOICES) + 2 * u32::from(seconds))?;
    Ok(match program.is_super() {
        true if voice == 0 => None,
        true => Some(orders::COUNT | voice),
        false => Some(voice),
    })
}
/// How much a color goes to the gray, by its distance to it (`0x7D28A`), and how often.
const FADES: Table = Table(0x7_D28A);
const FADE_FRAMES: u8 = 8;

/// The winner speaks.
pub(crate) struct Quote {
    colors: Colors,
    /// The portraits, from left to right.
    faces: [u32; 2],
    /// Where there is a narrow one, if any.
    narrow: Option<usize>,
    text: u32,
    /// Those of the characters, for what covers the corners of the portraits.
    characters: [u8; 2],
    is_super: bool,
    flames: Option<Flames>,
    frames: usize,
    /// Frames since everything has been said.
    left: u8,
    /// Nobody speaks any more.
    is_silent: bool,
}

impl Quote {
    /// `players` are both of them, from left to right, and one of them has won.
    pub fn new(
        program: &Program,
        players: [Shown; 2],
        winner: usize,
        rng: &mut Rng,
        clock: u8,
    ) -> Result<Self, DataError> {
        let mut faces = [0; 2];
        let is_super = program.is_super();
        let mut colors = Colors::of_portraits(program)?;
        // There it is the last one that takes a number.
        let mut phrase = if is_super { 0 } else { u32::from(rng.next() >> 1 & 7) };
        for (player, face) in faces.iter_mut().enumerate() {
            let shown = players[player];
            let character = u32::from(shown.character);
            colors.dress(program, player, shown)?;
            *face = if is_super {
                let (table, index) = if player == winner {
                    (SUPER_FACES[player], character)
                } else {
                    let choice = u32::from((rng.next() & 0xE) + (clock & 6)) / 2 % LOSER_FACES;
                    (SUPER_LOSERS[player], LOSER_FACES * character + choice)
                };
                entry(program, program.at(table), index)?
            } else if player == winner {
                shown.portrait(program, WINNERS, character)?
            } else {
                let choice = u32::from((rng.next() & 0xE) + (clock & 6)) / 2 % LOSER_FACES;
                shown.portrait(program, LOSERS, LOSER_FACES * character + choice)?
            };
        }
        let (phrases, each) = if is_super { (SUPER_PHRASES, 32) } else { (PHRASES, 16) };
        if is_super {
            phrase = u32::from(rng.next() >> 1 & 0xF);
        }
        let address =
            program.at(phrases) + each * u32::from(players[winner].character) + 2 * phrase;
        let text = word(program, address)?.into();
        let loser = 1 - winner;
        let is_narrow = program.is_champion() && players[loser].character == CHUN_LI;
        Ok(Self {
            colors,
            faces,
            narrow: is_narrow.then_some(loser),
            text,
            characters: players.map(|shown| shown.character),
            is_super,
            flames: Flames::of(program, players[loser].character, FLAMES_AT[loser])?,
            frames: 0,
            left: READING,
            is_silent: false,
        })
    }

    pub fn music(&self) -> u16 {
        if self.is_super { SUPER_QUOTE_MUSIC } else { QUOTE_MUSIC }
    }

    /// Everything has been said.
    pub fn is_complete(&self) -> bool {
        self.left < READING
    }

    /// Only the portraits are left.
    pub fn be_silent(&mut self) {
        self.is_silent = true;
    }

    /// Returns whether it is over.
    pub fn step(&mut self, program: &Program) -> Result<bool, DataError> {
        self.frames += 1;
        if let Some(flames) = &mut self.flames {
            flames.step(program)?;
        }
        if self.canvas(program)?.1 {
            self.left = self.left.saturating_sub(1);
        }
        Ok(self.left == 0)
    }

    /// Returns also whether the text is complete.
    pub fn canvas(&self, program: &Program) -> Result<(Canvas<'_>, bool), DataError> {
        let mut canvas = Canvas::new(&self.colors);
        canvas.flames = self.flames.as_ref();
        for (player, face) in self.faces.into_iter().enumerate() {
            canvas.portrait(program, face, FACES_AT[player], player == 0)?;
            let (at, width) = if self.narrow == Some(player) {
                (NARROW_SHADOWS_AT[player], NARROW_SHADOWS_WIDTH)
            } else {
                (SHADOWS_AT[player], SHADOWS_WIDTH)
            };
            if self.is_super {
                let (place, character) = (CORNER_PLACES[player], self.characters[player]);
                let table = PORTRAIT_CORNERS;
                canvas.corners(program, table, place, at, character, player == 1)?;
            } else {
                canvas.shadows(SHADOW_PLACES[player], at, width, SHADOW_TILE);
            }
        }
        let is_complete = if self.is_silent {
            true
        } else if self.is_super {
            let letters = self.frames.div_ceil(SUPER_LETTER);
            canvas.board.quote_letters(program, self.text, letters)?
        } else {
            let letters = self.frames.div_ceil(LETTER);
            canvas.board.medium_letters(program, self.text, letters)?
        };
        Ok((canvas, is_complete))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Seconds, and frames of the current one.
    Counting(u8, u8),
    /// The player goes on.
    Ready(u8),
    Flash(u8),
    Over(u8),
}

/// What the screen asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    /// The player goes on.
    Continue,
    GameOver,
}

/// Where a palette is.
#[derive(Clone, Copy)]
enum Place {
    Sprites,
    Faces,
    Flames,
}

/// A color palette that goes to gray, with its place.
struct Fading {
    place: Place,
    index: usize,
    raw: [u16; 16],
}

/// The loser can go on playing.
pub(crate) struct Continue {
    colors: Colors,
    fading: Vec<Fading>,
    who: Shown,
    phase: Phase,
    digit: Moving,
    /// Number of the picture of the face, and the frames that are left.
    face: (u32, u8),
    details: Vec<u32>,
    /// Those of *Super Street Fighter II* stay in their places of the list until something else takes them.
    kept: Vec<(usize, Object)>,
    flames: Option<Flames>,
    held: u16,
    frames: u8,
}

impl Continue {
    pub fn new(program: &Program, who: Shown) -> Result<Self, DataError> {
        let (colors, fading) = if program.is_super() {
            Self::colors_of_super(program, who)?
        } else {
            Self::colors(program, who)?
        };
        let mut screen = Self {
            colors,
            fading,
            who,
            phase: Phase::Counting(SECONDS, SECOND),
            digit: Moving::of(program, program.at(DIGITS), SECONDS)?,
            face: (0, face_wait(program, SECONDS)?),
            details: if program.is_super() {
                super_details(who.character, 0)
            } else {
                detail(who.character, 0).into_iter().collect()
            },
            kept: Vec::new(),
            flames: Flames::of(program, who.character, WAITING_FLAMES_AT)?,
            held: !0,
            frames: 0,
        };
        if program.is_super() {
            screen.keep(program)?;
        }
        Ok(screen)
    }

    /// Puts the sprites of the face in their places.
    fn keep(&mut self, program: &Program) -> Result<(), DataError> {
        for &detail in &self.details {
            let first = place_of_detail(program, detail)?;
            for (place, object) in (first..).zip(draw_detail(program, detail)?) {
                self.kept.retain(|(other, _)| *other != place);
                self.kept.push((place, object));
            }
        }
        Ok(())
    }

    /// Those of *Super Street Fighter II*.
    fn colors_of_super(program: &Program, who: Shown) -> Result<(Colors, Vec<Fading>), DataError> {
        let mut colors = Colors::of_portraits(program)?;
        colors.dress(program, 0, who)?;
        let (character, outfit) = (u32::from(who.character), u32::from(who.outfit));
        let sprites = program.at(SUPER_FACE_COLORS) + 32 * (32 * character + 4 * outfit);
        let faces = Colors::own(program, who);
        let mut fading = Vec::new();
        for i in 0..SUPER_FACE_PALETTES {
            let raw = raw_palette(program, sprites + 32 * i as u32)?;
            colors.sprites[1 + i] = raw.map(decode_color);
            fading.push(Fading { place: Place::Sprites, index: 1 + i, raw });
            let raw = raw_palette(program, faces + 32 * i as u32)?;
            fading.push(Fading { place: Place::Faces, index: i, raw });
        }
        let index = Flames::PALETTE;
        let raw = palette::layer_address(program, portraits(program), 0) + 32 * index as u32;
        let raw = raw_palette(program, raw)?;
        fading.push(Fading { place: Place::Flames, index, raw });
        Ok((colors, fading))
    }

    fn colors(program: &Program, who: Shown) -> Result<(Colors, Vec<Fading>), DataError> {
        let mut colors = Colors::new(program, PORTRAITS)?;
        let character = who.character;
        let index = usize::from(character);
        // Some of the faces also have the colors of this one.
        const ALSO: usize = 12;
        let usual = [OWN_COLORS + index];
        let (sprites, layer): (&[_], &[_]) =
            if program.is_champion() { FADING[index] } else { (&usual, &[index, ALSO]) };
        let table = program.at(FACE_COLORS[who.table(program)]);
        if character < FIRST_BOSS {
            colors.sprites[OWN_COLORS + index] = palette::read(program, table + 32 * index as u32)?;
        }
        if program.is_champion() {
            let address = program.at(FACE_COLORS[0]) + 32 * HONDA_COLORS as u32;
            colors.sprites[OWN_COLORS + HONDA_COLORS] = palette::read(program, address)?;
        }
        let raw = |address| raw_palette(program, address);
        let mut fading = Vec::new();
        for &index in sprites {
            let raw = match index.checked_sub(OWN_COLORS) {
                Some(HONDA_COLORS) => raw(program.at(FACE_COLORS[0]) + 32 * HONDA_COLORS as u32)?,
                Some(own) => raw(table + 32 * own as u32)?,
                None => palette::common_sprite_palette(program, index as u8)?,
            };
            fading.push(Fading { place: Place::Sprites, index, raw });
        }
        for &index in layer {
            let address = palette::layer_address(program, PORTRAITS, 1) + 32 * index as u32;
            fading.push(Fading { place: Place::Faces, index, raw: raw(address)? });
        }
        Ok((colors, fading))
    }

    pub fn music(&self, program: &Program) -> u16 {
        if program.is_super() { SUPER_CONTINUE_MUSIC } else { CONTINUE_MUSIC }
    }

    /// The seconds and the frames that are left, if the player still has time.
    pub fn left(&self) -> Option<(u8, u8)> {
        match self.phase {
            Phase::Counting(seconds, frames) => Some((seconds, frames)),
            _ => None,
        }
    }

    /// There is no time left, and it does not say it yet.
    pub fn is_flashing(&self) -> bool {
        matches!(self.phase, Phase::Flash(_))
    }

    /// It does not end while the player writes their name.
    pub fn step(
        &mut self,
        program: &Program,
        input: u16,
        is_writing: bool,
        sounds: &mut Vec<u16>,
    ) -> Result<Option<Decision>, DataError> {
        let pressed = input & !core::mem::replace(&mut self.held, input);
        self.frames = self.frames.wrapping_add(1);
        if let Some(flames) = &mut self.flames {
            flames.step(program)?;
        }
        match &mut self.phase {
            Phase::Counting(seconds, left) => {
                if self.frames == 1 {
                    sounds.extend(count(program, *seconds)?);
                }
                if pressed & input::START != 0 {
                    let voices = if program.is_super() { SUPER_READY_VOICES } else { READY_VOICES };
                    let address = program.at(voices) + 2 * u32::from(self.who.character);
                    let mark = if program.is_super() { orders::ALOUD } else { 0 };
                    sounds.push(mark | word(program, address)?);
                    self.phase = Phase::Ready(READY_WAIT);
                    if program.is_super() {
                        let (_, moving) = SUPER_DETAILS[usize::from(self.who.character)];
                        self.details = moving.iter().map(|list| list[0]).collect();
                        self.keep(program)?;
                        self.colors.hide();
                    }
                    return Ok(None);
                }
                if *seconds < CAN_HURRY && pressed & !input::DIRECTIONS != 0 {
                    *left = 1;
                }
                *left -= 1;
                if *left == 0 {
                    if *seconds == 0 {
                        sounds.push(if program.is_super() {
                            let address = program.at(SUPER_SHOUTS);
                            let address = address + 2 * u32::from(self.who.character);
                            orders::ALOUD | word(program, address)?
                        } else {
                            SHOUTS[usize::from(self.who.character != CHUN_LI)]
                        });
                        self.phase = Phase::Flash(FLASH);
                        if program.is_super() {
                            self.colors.hide();
                        }
                        return Ok(None);
                    }
                    (*seconds, *left) = (*seconds - 1, SECOND);
                    if !program.is_super() {
                        sounds.push(TICK);
                    }
                    sounds.extend(count(program, *seconds)?);
                    self.digit = Moving::of(program, program.at(DIGITS), *seconds)?;
                }
                let seconds = *seconds;
                self.digit.step(program)?;
                self.move_face(program, seconds)?;
            }
            Phase::Ready(left) => {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    return Ok(Some(Decision::Continue));
                }
                if program.is_super() {
                    let shines = *left == READY_WAIT - FLASH;
                    self.digit.step(program)?;
                    if shines {
                        let address = program.at(SHINING) + u32::from(self.who.character);
                        let detail = program.u8(address).ok_or(DataError { address })?;
                        self.details = alloc::vec![detail.into()];
                        self.keep(program)?;
                    }
                }
            }
            Phase::Flash(left) => {
                *left = left.saturating_sub(1);
                if *left == 0 && !is_writing {
                    self.phase = Phase::Over(OVER_WAIT);
                    sounds.push(if program.is_super() { SUPER_OVER_MUSIC } else { OVER_MUSIC });
                } else if *left == 0 && self.frames.is_multiple_of(FADE_FRAMES) {
                    // The gray does not wait for the name.
                    self.fade(program)?;
                }
            }
            Phase::Over(left) => {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    return Ok(Some(Decision::GameOver));
                }
                if self.frames.is_multiple_of(FADE_FRAMES) {
                    self.fade(program)?;
                }
            }
        }
        Ok(None)
    }

    /// `0x7D0F6`.
    fn shine(&self, program: &Program, time: u8, canvas: &mut Canvas) -> Result<(), DataError> {
        let Some(step) = time.checked_sub(FLASH).map(|time| time / SHINE_STEP) else {
            return Ok(());
        };
        let character = u32::from(self.who.character);
        if self.who.character < FIRST_BOSS && !program.is_super() {
            canvas.objects.extend(draw_detail(program, character)?);
        }
        if let Some(step) = (SHINE_STEPS - 1).checked_sub(step) {
            let at = |table| word(program, table + 2 * character);
            let tile = word(program, program.at(SHINES) + 2 * u32::from(step))?;
            canvas.board.put(
                if program.is_super() { SUPER_SHINE_PLACE } else { SHINE_PLACE },
                (at(program.at(EYES_X))?, at(program.at(EYES_Y))?),
                tile,
                super::SHADOW,
            );
        }
        Ok(())
    }

    fn move_face(&mut self, program: &Program, seconds: u8) -> Result<(), DataError> {
        let (picture, left) = &mut self.face;
        *left -= 1;
        if *left == DETAIL_AHEAD
            && !program.is_super()
            && let Some(detail) = detail(self.who.character, *picture + 1)
        {
            self.details = alloc::vec![detail];
        }
        if *left == 0 {
            *picture += 1;
            *left = face_wait(program, seconds)?;
            let list = waiting_faces(program, self.who)?;
            if long(program, list + 4 * *picture)? == 0 {
                *picture = 0;
            }
            if program.is_super() {
                self.details = super_details(self.who.character, *picture as usize);
                self.keep(program)?;
            }
        }
        Ok(())
    }

    fn fade(&mut self, program: &Program) -> Result<(), DataError> {
        for Fading { place, index, raw } in &mut self.fading {
            for color in raw.iter_mut() {
                *color = grayer(program, *color)?;
            }
            let palettes: &mut [_] = match place {
                Place::Sprites => &mut self.colors.sprites,
                Place::Faces => &mut self.colors.portraits,
                Place::Flames => &mut self.colors.front,
            };
            palettes[*index] = raw.map(decode_color);
        }
        Ok(())
    }

    /// The color that covers everything, if any.
    fn flash(&self) -> Option<[u8; 3]> {
        match self.phase {
            Phase::Ready(left) => {
                let left = left.checked_sub(READY_WAIT - FLASH)?;
                (left % 4 == 0 && left > 0).then_some(WHITE)
            }
            Phase::Flash(left) => (left % 4 == 3).then_some(RED),
            _ => None,
        }
    }

    pub fn canvas(&self, program: &Program) -> Result<Canvas<'_>, DataError> {
        let mut canvas = Canvas::new(&self.colors);
        canvas.flash = self.flash();
        canvas.flames = self.flames.as_ref();
        self.kept.iter().for_each(|&(place, object)| canvas.board.set(place, object));
        let character = self.who.character;
        if program.is_super() {
            let place = CORNER_PLACES[0];
            canvas.corners(program, PORTRAIT_CORNERS, place, FACE_SHADOW, character, true)?;
        } else {
            canvas.shadows(SHADOW_PLACES[0], FACE_SHADOW, SHADOWS_WIDTH, SHADOW_TILE);
        }
        match self.phase {
            Phase::Over(_) => canvas.board.large_text(program, GAME_OVER)?,
            Phase::Ready(left) => self.shine(program, READY_WAIT - left, &mut canvas)?,
            Phase::Counting(..) | Phase::Flash(_) => {}
        }
        for &detail in self.details.iter().filter(|_| !program.is_super()) {
            canvas.objects.extend(draw_detail(program, detail)?);
        }
        let face = match self.phase {
            Phase::Ready(_) => {
                let table = if program.is_super() {
                    SUPER_READY_FACES
                } else {
                    READY_FACES[self.who.table(program)]
                };
                entry(program, program.at(table), character.into())?
            }
            _ => long(program, waiting_faces(program, self.who)? + 4 * self.face.0)?,
        };
        canvas.portrait(program, face, FACE_AT, false)?;
        canvas.sprite(program, &self.digit, DIGITS_AT)?;
        if let Phase::Flash(left) = self.phase {
            canvas.drop = if left % 2 == 1 { SHAKE } else { 0 };
        }
        Ok(canvas)
    }
}

/// The list of the faces of who can go on.
fn waiting_faces(program: &Program, who: Shown) -> Result<u32, DataError> {
    let table =
        if program.is_super() { SUPER_WAITING_FACES } else { WAITING_FACES[who.table(program)] };
    entry(program, program.at(table), who.character.into())
}

fn raw_palette(program: &Program, address: u32) -> Result<[u16; 16], DataError> {
    let mut raw = [0; 16];
    for (color, at) in raw.iter_mut().zip((address..).step_by(2)) {
        *color = word(program, at)? | 0xF000;
    }
    Ok(raw)
}

/// The sprites of a picture of the face in *Super Street Fighter II*.
fn super_details(character: u8, picture: usize) -> Vec<u32> {
    let (fixed, moving) = SUPER_DETAILS[usize::from(character)];
    fixed.iter().copied().chain(moving.iter().map(|list| list[picture % list.len()])).collect()
}

fn face_wait(program: &Program, seconds: u8) -> Result<u8, DataError> {
    let address = program.at(FACE_WAITS) + u32::from(seconds);
    program.u8(address).ok_or(DataError { address })
}

/// The sprite of a picture of the face.
fn detail(character: u8, picture: u32) -> Option<u32> {
    let list: &[u32] = match character {
        1 => return Some(HONDA_DETAIL),
        2 => &BLANKA_DETAILS,
        3 => &GUILE_DETAILS,
        CHUN_LI => &CHUN_LI_DETAILS,
        _ => return None,
    };
    list.get(picture as usize).copied()
}

/// The place in the list of the first of its sprites.
fn place_of_detail(program: &Program, index: u32) -> Result<usize, DataError> {
    Ok(usize::from(word(program, entry(program, program.at(DETAILS), index)?)? / 8))
}

/// `0x4D2C`.
fn draw_detail(program: &Program, index: u32) -> Result<Vec<Object>, DataError> {
    let address = entry(program, program.at(DETAILS), index)?;
    let part = |number: u32| word(program, address + 2 * number);
    let (x, y, count, attributes, layout) = (part(1)?, part(2)?, part(3)?, part(4)?, part(5)?);
    // With this mark each tile has its own attributes after it, only in *Super Street Fighter II*.
    let has_own = program.is_super() && count & 0x8000 != 0;
    let count = if has_own { count & 0xFF } else { count };
    // The places without a tile do not count.
    let (mut codes, mut own) = (Vec::new(), Vec::new());
    while own.len() < count.into() {
        let place = codes.len() as u32;
        let code = part(6 + if has_own { 2 * place } else { place })?;
        if code != 0 {
            own.push(if has_own { part(7 + 2 * place)? } else { attributes });
        }
        codes.push(code);
    }
    let sprite = Sprite::from_codes(program, attributes, layout, &codes)?;
    let at = Placement::screen((x as i16, y as i16), (0, 0));
    let mut objects: Vec<_> = sprite.compose(&Pose::default(), &at);
    if has_own {
        objects.iter_mut().zip(own).for_each(|(object, own)| object.attributes = own);
    }
    Ok(objects)
}

/// One step of a color towards the gray (`0x7D1E6`): the lowest channel goes up, and the others go down.
fn grayer(program: &Program, raw: u16) -> Result<u16, DataError> {
    let mut channels = [raw >> 8 & 0xF, raw >> 4 & 0xF, raw & 0xF];
    let least = channels[0].min(channels[1]).min(channels[2]);
    if channels.iter().all(|channel| *channel == least) {
        return Ok(raw);
    }
    // If two of them are the lowest ones, the red goes before the blue, and this one before the green.
    let lowest = [0, 2, 1].into_iter().find(|i| channels[*i] == least).unwrap_or(0);
    channels[lowest] += 1;
    let level = channels[lowest];
    for (i, channel) in channels.iter_mut().enumerate() {
        if i != lowest && *channel > level {
            let address = program.at(FADES) + u32::from(*channel - level);
            let change = program.u8(address).ok_or(DataError { address })?;
            *channel -= u16::from(change);
        }
    }
    Ok(raw & 0xF000 | channels[0] << 8 | channels[1] << 4 | channels[2])
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn sprites_of_the_faces_go_with_their_pictures() {
        // Zangief has something that is always there, and a hand that goes and comes back.
        let hands = [0, 1, 2, 3, 4].map(|picture| super_details(6, picture));
        assert_eq!(hands, [[0x3E, 0x3F], [0x3E, 0x40], [0x3E, 0x41], [0x3E, 0x40], [0x3E, 0x3F]]);
        assert!(super_details(1, 0).is_empty());
        assert_eq!(super_details(15, 2), [0x29, 0x2C, 0x2F]);
    }

    #[test]
    fn colors_end_in_gray() {
        let mut data = alloc::vec![0; FADES.0 as usize + 16];
        data[FADES.0 as usize + 1..]
            .copy_from_slice(&[1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 3, 3]);
        let program = Program::new(data);
        let step = |raw| grayer(&program, raw).unwrap();
        assert_eq!(step(0xF555), 0xF555);
        assert_eq!(step(0xF0F0), 0xF1C0);
        assert_eq!(step(0xF321), 0xF222);
        let mut color = 0xF0F8;
        for _ in 0..16 {
            color = step(color);
        }
        let [_, red, green, blue] = [12, 8, 4, 0].map(|shift| color >> shift & 0xF);
        assert!(red.abs_diff(green) <= 1 && green.abs_diff(blue) <= 1, "{color:x}");
    }

    #[test]
    #[cfg_attr(not(has_super), ignore = "needs the user's ROM set in roms/ssf2.zip")]
    fn the_faces_of_all_the_sixteen_fit_in_the_list() {
        let data = std::fs::read(env!("FIGHTNOW_SUPER_ROM_PATH")).unwrap();
        let rom = crate::rom::RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
        let program = &rom.program;
        let ends = (0..16).flat_map(|character| {
            let details = (0..20).flat_map(move |picture| super_details(character, picture));
            details.map(|detail| {
                let first = place_of_detail(program, detail).unwrap();
                first + draw_detail(program, detail).unwrap().len()
            })
        });
        assert!(ends.max().is_some_and(|end| end <= super::super::SUPER_PLACES));
    }
}

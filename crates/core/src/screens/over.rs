//! What comes after a fight: what the winner says (`0x81C6`), the seconds to go on playing (`0x8290`) and the
//! end of the game (`0x856A`).

use super::{Canvas, Colors, Moving, PORTRAITS, SHADOW_PLACES, Shown, entry, long, word};
use crate::{
    DataError,
    animation::Pose,
    fight::input,
    palette::{self, decode_color},
    rng::Rng,
    rom::{Program, Table},
    sprite::{Placement, Sprite},
};
use alloc::vec::Vec;

/// The portraits of the winners (`0x151B2`), and those of the losers, five for each one (`0x152D2`).
const WINNERS: [Table; 2] = [Table(0x1_51B2), Table::champion(0x1_D824)];
const LOSERS: [Table; 2] = [Table(0x1_52D2), Table::champion(0x1_DA0A)];
const LOSER_FACES: u32 = 5;
const FACES_AT: [(i16, i16); 2] = [(0x10, 0xC0), (0xF0, 0xC0)];
const SHADOWS_AT: [(u16, u16); 2] = [(0x10, 0x70), (0xF0, 0x70)];
const SHADOWS_WIDTH: u16 = 0x70;
const SHADOW_TILE: u16 = 0x7FD5;
/// Chun-Li is not as wide when she loses, and *Champion Edition* knows it (`0x1D87C` there).
const NARROW_SHADOWS_AT: [(u16, u16); 2] = [(0x10, 0x70), (0x100, 0x70)];
const NARROW_SHADOWS_WIDTH: u16 = 0x60;
/// What each character says when they win: 8 texts to choose from, which are always the same one.
const PHRASES: Table = Table(0x1_50D0);
/// Frames that each letter takes, and those that the whole text is seen.
const LETTER: usize = 2;
const READING: u8 = 180;
const QUOTE_MUSIC: u16 = 0x10;

/// The face of who can go on: the pictures that it changes between (`0x158EE`), that of when they do
/// (`0x158CC`), where it is, and the frames of each picture by the seconds that are left (`0x1587C`).
/// The second tables have those with the other colors.
const WAITING_FACES: [Table; 2] = [Table(0x1_58EE), Table::champion(0x1_E5C6)];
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
/// Frames before the next picture that the sprite changes.
const DETAIL_AHEAD: u8 = 2;

/// The large digits (`0x184E0`), where they are and who says them (`0x184C8`).
const DIGITS: Table = Table(0x1_84E0);
const DIGITS_AT: (i16, i16) = (0x110, 0x50);
const VOICES: Table = Table(0x1_84C8);
/// The text, with its own digit.
const CONTINUE: u32 = 0xC;
const SMALL_DIGIT: (usize, (u16, u16), u16) = (6, (0x68, 0xF0), 0x8100);
/// Seconds, the frames of each one, and from which one on a button makes them shorter.
const SECONDS: u8 = 9;
const SECOND: u8 = 0x50;
const CAN_HURRY: u8 = 7;
const CONTINUE_MUSIC: u16 = 0x11;
const TICK: u16 = 0x23;
/// What is heard when somebody goes on, by character (`0x8526`).
const READY_VOICES: Table = Table(0x8526);
/// Then their eyes shine: where (`0x7D188`), and the tiles of each step, from the last one.
const EYES_X: Table = Table(0x7_D188);
const EYES_Y: Table = Table(0x7_D198);
const SHINES: Table = Table(0x7_D1A8);
const SHINE_PLACE: usize = 18;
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
const CHUN_LI: u8 = 5;
/// The shout of the end: that of Chun-Li, and that of the others.
const SHOUTS: [u16; 2] = [0x45, 0x43];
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
    frames: usize,
    /// Frames since everything has been said.
    left: u8,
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
        let phrase = u32::from(rng.next() >> 1 & 7);
        for (player, face) in faces.iter_mut().enumerate() {
            let shown = players[player];
            let character = u32::from(shown.character);
            *face = if player == winner {
                shown.portrait(program, WINNERS, character)?
            } else {
                let choice = u32::from((rng.next() & 0xE) + (clock & 6)) / 2 % LOSER_FACES;
                shown.portrait(program, LOSERS, LOSER_FACES * character + choice)?
            };
        }
        let address = program.at(PHRASES) + 16 * u32::from(players[winner].character) + 2 * phrase;
        let text = word(program, address)?.into();
        let loser = 1 - winner;
        let is_narrow = program.is_champion() && players[loser].character == CHUN_LI;
        Ok(Self {
            colors: Colors::new(program, PORTRAITS)?,
            faces,
            narrow: is_narrow.then_some(loser),
            text,
            frames: 0,
            left: READING,
        })
    }

    pub fn music(&self) -> u16 {
        QUOTE_MUSIC
    }

    /// Returns whether it is over.
    pub fn step(&mut self, program: &Program) -> Result<bool, DataError> {
        self.frames += 1;
        if self.canvas(program)?.1 {
            self.left = self.left.saturating_sub(1);
        }
        Ok(self.left == 0)
    }

    /// Returns also whether the text is complete.
    pub fn canvas(&self, program: &Program) -> Result<(Canvas<'_>, bool), DataError> {
        let mut canvas = Canvas::new(&self.colors);
        for (player, face) in self.faces.into_iter().enumerate() {
            canvas.portrait(program, face, FACES_AT[player], player == 0)?;
            let (at, width) = if self.narrow == Some(player) {
                (NARROW_SHADOWS_AT[player], NARROW_SHADOWS_WIDTH)
            } else {
                (SHADOWS_AT[player], SHADOWS_WIDTH)
            };
            canvas.shadows(SHADOW_PLACES[player], at, width, SHADOW_TILE);
        }
        let letters = self.frames.div_ceil(LETTER);
        let is_complete = canvas.board.medium_letters(program, self.text, letters)?;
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

/// A color palette that goes to gray, with its place.
struct Fading {
    layer: bool,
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
    detail: Option<u32>,
    held: u16,
    frames: u8,
}

impl Continue {
    pub fn new(program: &Program, who: Shown) -> Result<Self, DataError> {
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
        let raw = |address: u32| {
            let mut raw = [0; 16];
            for (color, at) in raw.iter_mut().zip((address..).step_by(2)) {
                *color = word(program, at)? | 0xF000;
            }
            Ok::<_, DataError>(raw)
        };
        let mut fading = Vec::new();
        for &index in sprites {
            let raw = match index.checked_sub(OWN_COLORS) {
                Some(HONDA_COLORS) => raw(program.at(FACE_COLORS[0]) + 32 * HONDA_COLORS as u32)?,
                Some(own) => raw(table + 32 * own as u32)?,
                None => palette::common_sprite_palette(program, index as u8)?,
            };
            fading.push(Fading { layer: false, index, raw });
        }
        for &index in layer {
            let address = palette::layer_address(program, PORTRAITS, 1) + 32 * index as u32;
            fading.push(Fading { layer: true, index, raw: raw(address)? });
        }
        Ok(Self {
            colors,
            fading,
            who,
            phase: Phase::Counting(SECONDS, SECOND),
            digit: Moving::of(program, program.at(DIGITS), SECONDS)?,
            face: (0, face_wait(program, SECONDS)?),
            detail: detail(character, 0),
            held: !0,
            frames: 0,
        })
    }

    pub fn music(&self) -> u16 {
        CONTINUE_MUSIC
    }

    /// The player still has time.
    pub fn is_counting(&self) -> bool {
        matches!(self.phase, Phase::Counting(..))
    }

    pub fn step(
        &mut self,
        program: &Program,
        input: u16,
        sounds: &mut Vec<u16>,
    ) -> Result<Option<Decision>, DataError> {
        let pressed = input & !core::mem::replace(&mut self.held, input);
        self.frames = self.frames.wrapping_add(1);
        match &mut self.phase {
            Phase::Counting(seconds, left) => {
                if self.frames == 1 {
                    sounds.push(word(program, program.at(VOICES) + 2 * u32::from(*seconds))?);
                }
                if pressed & input::START != 0 {
                    let address = program.at(READY_VOICES) + 2 * u32::from(self.who.character);
                    sounds.push(word(program, address)?);
                    self.phase = Phase::Ready(READY_WAIT);
                    return Ok(None);
                }
                if *seconds < CAN_HURRY && pressed & !input::DIRECTIONS != 0 {
                    *left = 1;
                }
                *left -= 1;
                if *left == 0 {
                    if *seconds == 0 {
                        sounds.push(SHOUTS[usize::from(self.who.character != CHUN_LI)]);
                        self.phase = Phase::Flash(FLASH);
                        return Ok(None);
                    }
                    (*seconds, *left) = (*seconds - 1, SECOND);
                    sounds.push(TICK);
                    sounds.push(word(program, program.at(VOICES) + 2 * u32::from(*seconds))?);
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
            }
            Phase::Flash(left) => {
                *left -= 1;
                if *left == 0 {
                    self.phase = Phase::Over(OVER_WAIT);
                    sounds.push(OVER_MUSIC);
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
        if self.who.character < FIRST_BOSS {
            canvas.objects.extend(draw_detail(program, character)?);
        }
        if let Some(step) = (SHINE_STEPS - 1).checked_sub(step) {
            let at = |table| word(program, table + 2 * character);
            let tile = word(program, program.at(SHINES) + 2 * u32::from(step))?;
            canvas.board.put(
                SHINE_PLACE,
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
        if *left == DETAIL_AHEAD {
            self.detail = detail(self.who.character, *picture + 1).or(self.detail);
        }
        if *left == 0 {
            *picture += 1;
            *left = face_wait(program, seconds)?;
            let list = entry(
                program,
                program.at(WAITING_FACES[self.who.table(program)]),
                self.who.character.into(),
            )?;
            if long(program, list + 4 * *picture)? == 0 {
                *picture = 0;
            }
        }
        Ok(())
    }

    fn fade(&mut self, program: &Program) -> Result<(), DataError> {
        for Fading { layer, index, raw } in &mut self.fading {
            for color in raw.iter_mut() {
                *color = grayer(program, *color)?;
            }
            let palettes: &mut [_] =
                if *layer { &mut self.colors.portraits } else { &mut self.colors.sprites };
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
        canvas.shadows(SHADOW_PLACES[0], FACE_SHADOW, SHADOWS_WIDTH, SHADOW_TILE);
        match self.phase {
            Phase::Counting(seconds, _) => {
                canvas.board.large_text(program, CONTINUE)?;
                let (place, at, code) = SMALL_DIGIT;
                canvas.board.put(place, at, code + u16::from(seconds), 0);
            }
            Phase::Over(_) => canvas.board.large_text(program, GAME_OVER)?,
            Phase::Ready(left) => self.shine(program, READY_WAIT - left, &mut canvas)?,
            Phase::Flash(_) => {}
        }
        if let Some(detail) = self.detail {
            canvas.objects.extend(draw_detail(program, detail)?);
        }
        let list = |table| entry(program, table, self.who.character.into());
        let face = match self.phase {
            Phase::Ready(_) => list(program.at(READY_FACES[self.who.table(program)]))?,
            _ => long(
                program,
                list(program.at(WAITING_FACES[self.who.table(program)]))? + 4 * self.face.0,
            )?,
        };
        canvas.portrait(program, face, FACE_AT, false)?;
        canvas.sprite(program, &self.digit, DIGITS_AT)?;
        if let Phase::Flash(left) = self.phase {
            canvas.drop = if left % 2 == 1 { SHAKE } else { 0 };
        }
        Ok(canvas)
    }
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

/// `0x4D2C`.
fn draw_detail(program: &Program, index: u32) -> Result<Vec<crate::video::Object>, DataError> {
    let address = entry(program, program.at(DETAILS), index)?;
    let part = |number: u32| word(program, address + 2 * number);
    let (x, y, count, attributes, layout) = (part(1)?, part(2)?, part(3)?, part(4)?, part(5)?);
    // The places without a tile do not count.
    let mut codes = Vec::new();
    let mut found = 0;
    while found < count {
        let code = part(6 + codes.len() as u32)?;
        found += u16::from(code != 0);
        codes.push(code);
    }
    let sprite = Sprite::from_codes(program, attributes, layout, &codes)?;
    let at = Placement::screen((x as i16, y as i16), (0, 0));
    Ok(sprite.compose(&Pose::default(), &at))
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
    use super::*;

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
}

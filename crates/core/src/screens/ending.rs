//! What happens to each character after beating everybody: a few pictures with texts under them (`0x98AA`), and
//! then who made the game (`0xB0CA`).

use super::{
    Colors, Moving, Painted,
    cast::{self, Cast},
    entry, long,
    masters::{self, Masters},
    pictures::{Event, Mask, Part, SCENES, SUPER_SCENES, Scene, Travel},
    prologue::Prologue,
    roll::{self, Roll},
    shimmer::{self, Shimmer},
    staff::{self, Staff},
    word,
};
use crate::{
    DataError,
    fight::{Fight, TARGET_PALETTE, input},
    hud::{Board, SMALL_TEXTS},
    palette::{self, Rgb, SPRITE_PALETTES},
    rng::Rng,
    rom::{Program, Table},
    sound::orders,
    sprite::{Drawn, Placement, Sprite},
    stage::{self, Stage},
    video::{Object, ObjectLayer, SCREEN, SCREEN_ORIGIN, Tile, TileLayer},
};
use alloc::{boxed::Box, vec::Vec};
use core::ops::Range;

/// Levels of the light. The lowest one is not black.
const FULL_LIGHT: u32 = 15;
/// Frames that each level lasts, those that the lowest one does before everything is black, and those of the
/// whole change.
const FADE_STEP: u32 = 3;
const FADE_END: u32 = 48;
const FADE: u32 = 60;
/// Frames until the next one of the pages with the characters, since it is all black.
const FADE_STAYS: u32 = 10;
/// In the last picture of each character everything takes longer: the light, and what is seen before.
const LAST_FADE_STEP: u32 = 4;
const LAST_FADE: u32 = 65;
const LAST_WAIT: u32 = 601;
const DARK: u32 = 14;
/// The same two in *Super Street Fighter II*.
const SUPER_LAST_WAIT: u32 = 481;
const SUPER_DARK: u32 = 3;

/// The music of each character (`0xA9F6`), and what makes it stop.
const MUSIC: [u16; 8] = [0, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0, 0x1F];
/// The same in *Super Street Fighter II* (`0x12852` there).
const SUPER_MUSIC: [u16; 16] =
    [0x23, 0x24, 0x27, 0x29, 0x22, 0x25, 0, 0x2A, 0x2E, 0x2D, 0x2B, 0x2C, 0x30, 0x31, 0x2F, 0x32];
const FADE_MUSIC: u16 = 0x30F9;
const CREDITS_MUSIC: u16 = 0x11;

/// The numbers of the texts, by character and picture (`0x950D0`).
const TEXTS: Table = Table(0x9_50D0);
/// From this mark on there are no more texts, and with this one the first of them is written again.
const NO_MORE: u16 = 0x8000;
/// Frames that each letter takes, those that a text is seen, and those until the next one.
const LETTER: u32 = 8;
/// The same in *Super Street Fighter II*.
const SUPER_LETTER: u32 = 6;
const READING: u32 = 81;
const GAP: u32 = 11;
/// The mark of a silence, with its frames, and those that come after it.
const SILENCE: u16 = 0xC000;
const AFTER_SILENCE: u32 = 10;
/// Places of the object list for the texts.
const PLACES: usize = 256;

/// The objects of each picture (`0x83098`): how many, and 12 bytes for each one.
const OBJECTS: Table = Table(0x8_3098);
const OBJECT_BYTES: u32 = 12;

/// The side of the small tiles, and the part of the screen that they leave open.
const HOLE: ([i32; 2], [i32; 2]) = ([80, 304], [48, 160]);
/// How much each line moves in the hot air.
const HAZE: [i32; 4] = [0, 1, 1, 0];

/// How far the first picture of Ryu goes up, what is heard then, and the frames until the next one can come.
const RISE: u32 = 0x100;
/// Frames until the first movement is seen.
const LAG: u32 = 2;
const RISEN_MUSIC: u16 = 0x18;
const RISEN_WAIT: u32 = 0xB4;
/// The frames of the second one, and how much it moves in each of them.
const WALK: u32 = 0xC1;
const WALK_SPEED: i16 = 2;
/// The other picture of Ken, what is heard, and the frames until its colors change.
const WEDDING: ((i16, i16), (i16, i16)) = ((0x600, 0x500), (0x600, 0x300));
const WEDDING_SOUND: u16 = 0x34;
const WEDDING_WAIT: u32 = 0xF0;
/// The light takes longer before the last picture of Zangief, and there is no silence before its music.
const MARCH_FADE: u32 = 111;
const MARCH_FADE_STEP: u32 = 6;
const MARCH_MUSIC: u16 = 0x1E;
/// Those of *Super Street Fighter II*.
const SUPER_MARCH_MUSIC: u16 = orders::OWN | 0x28;
const SUPER_WEDDING_MUSIC: u16 = orders::OWN | 0x21;

/// The first line without a color in the pictures with a wide band.
const BAND_TOP: i32 = 16;
/// The color of what is around the pictures, in the last palette of the first layer.
const COVER_PEN: usize = 1;
/// Frames that each level of the light of what comes later lasts.
const DAWN_STEP: u32 = 8;
/// Frames that the player has to answer, and those from the answer until the end of the picture.
const ANSWER: u32 = 0x1E0;
const ANSWERED: u32 = 0x30;
const ANSWERS_LIST: u32 = 0x23;
/// The face of Fei Long has its own colors, in this palette.
const FEI_LONG: u8 = 14;
const FEI_LONG_COLORS: Table = Table::only_super(0x1_336A);
const FEI_LONG_PLACE: usize = 18;

/// Where the position of something is counted from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Anchor {
    Near,
    Far,
    Screen,
}

/// What moves in the pictures (`0x1B1F6` and `0x1BA5E`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    /// Only its poses.
    Pose,
    /// It turns around from time to time.
    Turns,
    /// Between two poses, at random.
    Blinks,
    /// The land behind goes up and down as they walk.
    Runs,
    /// Ken, whose clothes change.
    Wedding,
    /// The third layer jumps.
    Bounces,
    /// Part of the second layer changes.
    Patches,
    /// The colors change.
    Recolors,
    /// It waits until what is said wakes it up.
    Wakes,
    /// It gets darker from time to time.
    Dims,
    /// It is seen from this frame on, and does not move.
    Late(u8),
    /// It is part of one of the layers.
    Paints,
    /// The answers of who plays.
    Asks,
}

struct Actor {
    act: Act,
    at: (i16, i16),
    anchor: Anchor,
    /// Which of the [`ORDERS`] it has.
    order: u8,
    flipped: bool,
    palette: Option<u16>,
    look: Option<Moving>,
    painted: Option<Painted>,
    timer: u8,
    second: bool,
    is_new: bool,
    /// Frames since it is there, or since it moves.
    age: u32,
    /// How much darker it is.
    shade: u16,
}

/// Poses of the ones that only have an animation, from the kind 2 on, and of the second one of Ken.
const ANIMATIONS: Table = Table(0x1_B5A2);
const KEN_DRESSED: Table = Table(0x1_B856);
const KEN_AT: [(i16, i16); 2] = [(0x4C0, 0x750), (0x4B8, 0x750)];
const BLINKS: Table = Table(0x1_B87E);
const BLINK_WAITS: Table = Table(0x1_B3B4);
/// The two that are given a prize: their poses and palettes.
const WINNERS: Table = Table(0x1_B446);
const WINNER_PALETTES: Table = Table(0x1_B44E);
const PODIUM_AT: (i16, i16) = (0xF8, 0x40);
const TURN: u8 = 0x40;
/// The lists of what is drawn, from front to back.
const ORDERS: [u8; 4] = [2, 0, 4, 6];
/// Pieces of the second layer: how long each one lasts, whether it is the last one and where it is.
const PATCHES: Table = Table(0x1_B484);
/// The first code of the tiles of the second layer.
const PATCH_CODES: u16 = 0x2800;
/// How the third layer jumps, in 65536ths of a pixel per frame, and the frames until it does it again.
const BOUNCE: i32 = -0xA000;
const GRAVITY: i32 = 0x1000;
const BOUNCE_WAIT: u8 = 0x1E;
/// Where the land behind Ryu is. The last one is only in *Super Street Fighter II*.
const LANDS: [(i16, i16); 3] = [(0x400, 0x500), (0x400, 0x700), (0x600, 0x700)];

/// Those of *Super Street Fighter II*: what the third kind has, which of them do not come in the first frame, and
/// those in front of the rest.
const FIGURES: Table = Table::only_super(0x5_4C5C);
const LATE: [(u8, u8); 3] = [(0x13, 10), (0x14, 20), (0x15, 30)];
const AHEAD: [u8; 2] = [5, 6];
/// The one that gets darker, when, and the last palette.
const DIMS: u8 = 4;
const DIMS_AT: [u32; 5] = [60, 180, 360, 600, 900];
/// The frames from the word that wakes them up until they move.
const WAKING: u32 = 2;
/// Pieces of the layers, and people that do not move.
const PAINTINGS: Table = Table::only_super(0x5_43E8);
const PEOPLE: Table = Table::only_super(0x5_5AE4);
/// The answers of Chun-Li, and the first of those in English.
const ANSWERS: Table = Table::only_super(0x4_3184);
const ENGLISH: u32 = 2;
const ANSWERS_AT: (i16, i16) = (0, 0x2E);
const RAY: Table = Table::only_super(0x4_1922);
const RAY_AT: (i16, i16) = (0xC0, 0xC0);
/// Where the kind of an object is, and that of those that only change some colors. They are apart from the rest.
const APART: u8 = 0xA;
const FLASHES: u8 = 0x34;
const TURNING: u8 = 0x19;

impl Actor {
    /// Reads one of the 12 byte entries.
    fn read(program: &Program, address: u32) -> Result<Self, DataError> {
        let raw = program.bytes::<12>(address).ok_or(DataError { address })?;
        let position = |at: usize| i16::from_be_bytes([raw[at], raw[at + 1]]);
        let (number, kind, side) = (raw[1], raw[2], raw[5] != 0);
        let mut at = (position(8), position(10));
        let mut anchor = match raw[4] {
            0 => Anchor::Near,
            4 => Anchor::Far,
            _ => Anchor::Screen,
        };
        let mut palette = None;
        let mut flipped = false;
        let (act, pose, order) = match (kind, number) {
            (0x24, 0) => (Act::Bounces, None, 0),
            (0x24, 1) => (Act::Patches, None, 0),
            (0x24, 2..=4) => {
                (Act::Pose, Some(entry(program, program.at(ANIMATIONS), u32::from(number) - 2)?), 0)
            }
            (0x24, 5) => {
                at = KEN_AT[0];
                (Act::Wedding, Some(entry(program, program.at(ANIMATIONS), 3)?), 0)
            }
            (0x24, 6) => (Act::Blinks, Some(entry(program, program.at(BLINKS), 0)?), 0),
            (0x24, 7) => (Act::Pose, Some(program.at(Table(0x1_B9DE))), 0),
            (0x24, 8) => {
                flipped = side;
                let who = u32::from(side);
                palette = Some(word(program, program.at(WINNER_PALETTES) + 2 * who)?);
                (Act::Pose, Some(long(program, program.at(WINNERS) + 4 * who)?), 0)
            }
            (0x24, 10) => {
                (at, anchor) = (RAY_AT, Anchor::Screen);
                (Act::Pose, Some(program.at(RAY)), 2)
            }
            (0x24, _) => {
                (at, anchor) = (PODIUM_AT, Anchor::Screen);
                (Act::Pose, Some(program.at(Table(0x1_BA14))), 2)
            }
            (0x63, _) => (Act::Paints, None, 0),
            (0x64, _) => {
                anchor = match number {
                    2 | 13 => Anchor::Far,
                    16 => Anchor::Near,
                    _ => Anchor::Screen,
                };
                let act = match number {
                    0 | 1 => Act::Wakes,
                    2 | 8 => Act::Pose,
                    DIMS => Act::Dims,
                    _ => Act::Late(LATE.iter().find(|late| late.0 == number).map_or(1, |it| it.1)),
                };
                let order = if AHEAD.contains(&number) { 6 } else { 0 };
                flipped = raw[3] != 0;
                (act, Some(entry(program, program.at(FIGURES), number.into())?), order)
            }
            (0x68, _) => {
                (Act::Late(1), Some(entry(program, program.at(PEOPLE), number.into())?), 0)
            }
            (_, 0x10) => {
                (at, anchor) = (ANSWERS_AT, Anchor::Screen);
                (Act::Asks, Some(entry(program, program.at(ANSWERS), ENGLISH)?), 0)
            }
            (_, 0) => (Act::Recolors, None, 0),
            (_, 1) => (Act::Pose, Some(program.at(Table(0x1_BB24))), 0),
            (_, 2) => (Act::Pose, Some(program.at(Table(0x1_BBAC))), 0),
            (_, 3) => (Act::Pose, Some(program.at(Table(0x1_BD6E))), 0),
            (_, 4) => (Act::Pose, Some(program.at(Table(0x1_BDD0))), 6),
            (_, 5) => (Act::Runs, Some(program.at(Table(0x1_BE66))), 6),
            (_, 6) => {
                flipped = raw[3] != 0;
                (Act::Pose, Some(program.at(Table(0x1_BFFA))), 6)
            }
            (_, 7) => (Act::Turns, Some(program.at(Table(0x1_C130))), 6),
            (_, 8) => (Act::Turns, Some(program.at(Table(0x1_C23A))), 4),
            (_, _) => (Act::Turns, Some(program.at(Table(0x1_C9B6))), 0),
        };
        let look = pose.map(|address| Moving::new(program, address)).transpose()?;
        let (timer, second, is_new) = (TURN, false, true);
        let painted = (kind == 0x63)
            .then(|| {
                let frame = entry(program, program.at(PAINTINGS), number.into())?;
                Ok::<_, DataError>(Painted { frame, timer: 0 })
            })
            .transpose()?;
        Ok(Self {
            act,
            at,
            anchor,
            order,
            flipped,
            palette,
            look,
            painted,
            timer,
            second,
            is_new,
            age: 0,
            shade: 0,
        })
    }

    /// What there is in a list, and the colors that change with it.
    fn list(program: &Program, number: u32) -> Result<(Vec<Self>, Vec<Shimmer>), DataError> {
        let list = long(program, program.at(OBJECTS) + 4 * number)?;
        let count = u32::from(word(program, list)?) + 1;
        let (mut actors, mut shimmers) = (Vec::new(), Vec::new());
        for address in (0..count).map(|i| list + 2 + OBJECT_BYTES * i) {
            let [place, number, kind] = program.bytes(address).ok_or(DataError { address })?;
            let shimmer = match (place, kind, number) {
                (APART, _, TURNING) => shimmer::Kind::Turns,
                (APART, _, number) => shimmer::Kind::Lists(number),
                (_, FLASHES, _) if program.is_super() => shimmer::Kind::Flash,
                _ => {
                    actors.push(Self::read(program, address)?);
                    continue;
                }
            };
            shimmers.push(Shimmer::new(program, shimmer)?);
        }
        Ok((actors, shimmers))
    }

    /// How much its palette goes down.
    fn darken(&self, objects: &mut [Object]) {
        for object in objects {
            object.attributes =
                object.attributes & !0x1F | object.attributes.wrapping_sub(self.shade) & 0x1F;
        }
    }
}

/// What is said under a picture, letter by letter (`0x94C9E`).
struct Texts {
    /// Frames that each letter takes.
    letter: u32,
    /// Where the number of the current one is, and that of the first one.
    at: u32,
    first: u32,
    text: Option<u16>,
    /// Frames of silence before it.
    silence: u32,
    frames: u32,
    /// Letters of the current one, once they are all there, and since when.
    full: Option<u32>,
    /// It takes a frame.
    has_started: bool,
    /// They have all been said.
    ended: bool,
}

impl Texts {
    fn new(program: &Program, character: u8, page: u32) -> Result<Self, DataError> {
        let list = entry(program, program.at(TEXTS), character.into())?;
        let first = entry(program, list, page)?;
        let mut texts = Self {
            letter: if program.is_super() { SUPER_LETTER } else { LETTER },
            at: first,
            first,
            text: None,
            silence: 0,
            frames: 0,
            full: None,
            has_started: false,
            ended: false,
        };
        texts.text = Some(texts.next(program)?);
        Ok(texts)
    }

    /// What comes now, after the silences before it.
    fn next(&mut self, program: &Program) -> Result<u16, DataError> {
        loop {
            let next = word(program, self.at)?;
            if next & 0xFF00 != SILENCE {
                return Ok(next);
            }
            self.silence += u32::from(next & 0xFF) + AFTER_SILENCE;
            self.at += 2;
        }
    }

    fn step(&mut self, program: &Program) -> Result<(), DataError> {
        let Some(text) = self.text else { return Ok(()) };
        if self.silence > 0 {
            self.silence -= 1;
            return Ok(());
        }
        if core::mem::replace(&mut self.has_started, true) {
            self.frames += 1;
        }
        if self.full.is_none() {
            // Nothing is drawn: it only counts.
            let mut board = Board::new(PLACES);
            // The last letter waits as the others.
            let written = self.frames / self.letter;
            if board.ending_letters(program, text.into(), written as usize)? {
                self.full = Some(self.frames);
            }
        }
        if self.full.is_some_and(|full| !self.ended && self.frames == full + READING + GAP) {
            self.at += 2;
            let mut next = self.next(program)?;
            if next >= NO_MORE {
                self.ended = true;
                if next != NO_MORE {
                    self.text = None;
                    return Ok(());
                }
                self.at = self.first;
                next = word(program, self.at)?;
            }
            (self.text, self.frames, self.full) = (Some(next), 0, None);
        }
        Ok(())
    }

    fn write(&self, program: &Program, board: &mut Board) -> Result<(), DataError> {
        let Some(text) = self.text.filter(|_| self.silence == 0) else { return Ok(()) };
        let is_gone = !self.ended && self.full.is_some_and(|full| self.frames >= full + READING);
        if !is_gone {
            let letters = (self.frames / self.letter) as usize + usize::from(self.has_started);
            board.ending_letters(program, text.into(), letters)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Somebody comes to the last fight.
    Prologue,
    /// The light goes out: that of the fight, or that of a picture.
    Leaves(Option<usize>),
    Shows(usize),
    /// The last picture stays, and then it goes away.
    Stays,
    Fades,
    Dark,
    /// A page of the names, and how it goes away.
    Credits(u32),
    LeavesCredits(u32),
    Presents,
    LeavesPresents,
    /// The names of the makers in front of some fights.
    Staff,
    /// The same with each of the characters, and how a page goes away.
    Cast,
    LeavesCast,
    /// The names and everybody, in *Super Street Fighter II*.
    Roll,
    Over,
}

/// Pages of the names, and the stage that each one shows (`0xB150`).
const PAGES: u32 = 4;
const PAGE_STAGES: Table = Table(0xB150);
/// The palettes of the faces (`0x1FB2`), and where they go. The last ones are of another screen.
const FACE_COLORS: Table = Table(0x1FB2);
const FACE_PALETTES: core::ops::Range<usize> = 16..21;
/// The faces, and the names, by page.
const FACES: Table = Table(0x1_E2E2);
const FACES_AT: (i16, i16) = (0x120, 0x80);
const NAMES: u32 = 0x15;
/// The frames when the faces start to be seen, when they are in their places and when their names come.
const FACES_START: u32 = 5;
const FACES_END: u32 = 21;
const NAMES_START: u32 = 20;
/// Frames that a page is seen.
const PAGE: u32 = 249;
/// Who fights in each page (`0xB2F4`): their positions, tables and poses, and those that look to the right.
const FIGHTERS: Table = Table(0xB2F4);
const FIGHTERS_AT: Table = Table(0x2_2B8C);
const FIGHTER_TABLES: Table = Table(0x2_2BAC);
const FIGHTER_POSES: Table = Table(0x2_2BCC);
const FIGHTERS_FLIPPED: u8 = 0x8B;
const FIGHTERS_BEHIND: u8 = 0x74;
const POSE_BYTES: u32 = 0x18;
/// The part of the stage that is seen, and its first column.
const PAGE_WIDTH: i32 = 192;
const PAGE_LEFT: i32 = 0x180;
/// These texts are made of small tiles, which have these palettes. The first codes are the letters.
pub(super) const SIGN_STAGE: u32 = 0x13;
const SIGN_COLUMNS: usize = 64;
const SIGN_ROWS: usize = 32;
pub(super) const SIGN_CODES: u16 = 0x4000;
const SIGN_EMPTY: u16 = 0x4020;
/// `PRESENTED BY`, whose letters take these frames, and the name of who does it (`0xB224`).
const PRESENTED: u32 = 0x19;
const PRESENTED_LETTER: u32 = 2;
const PRESENTED_START: u32 = 53;
const PRESENTED_SOUND: u32 = 52;
const LOGO: Table = Table(0xB224);
pub(super) const LOGO_COLUMNS: usize = 16;
const LOGO_AT: (usize, usize) = (16, 14);
const LOGO_START: u32 = 4;
const LOGO_WAIT: u32 = 0x77;

/// The end of the game.
pub(crate) struct Ending {
    character: u8,
    is_super: bool,
    prologue: Option<Prologue>,
    phase: Phase,
    /// Frames of the phase.
    time: u32,
    colors: Colors,
    near: TileLayer,
    far: TileLayer,
    scene: Scene,
    /// Which part of the picture comes next.
    part: usize,
    /// How the layers move, since when, and where they are, in 65536ths.
    travel: Option<(Travel, u32)>,
    exact: [(i32, i32); 2],
    /// What had to wait moves.
    is_awake: bool,
    /// Frames since the second layer has its light.
    dawn: u32,
    /// Frames that the player has to answer, and what they have chosen.
    question: Option<u32>,
    answer: usize,
    held: u16,
    shimmers: Vec<Shimmer>,
    /// Where the positions are counted from, and what the layers show.
    cameras: [(i16, i16); 2],
    shown: [(i16, i16); 2],
    /// Height of the third layer and its speed while it jumps, in 65536ths.
    height: (i32, i32),
    actors: Vec<Actor>,
    texts: Option<Texts>,
    /// Frames of the picture, and those since the texts have ended.
    age: u32,
    after: u32,
    rng: Rng,
    /// What some things look at to blink.
    clock: u8,
    /// The only picture of the bosses.
    masters: Option<Box<Masters>>,
    /// Who made the game, for who does not see the ones above, and if they go up now.
    staff: Option<Box<Staff>>,
    /// The same for who has not lost.
    cast: Option<Box<Cast>>,
    roll: Option<Box<Roll>>,
    /// The number of the pictures, and what they are.
    number: u32,
    scenes: &'static [Scene],
    /// The small tiles, where the names are.
    signs: TileLayer,
    sign_colors: Vec<[Rgb; 16]>,
}

impl Ending {
    pub fn new(
        program: &Program,
        character: u8,
        (rng, clock): (Rng, u8),
        has_lost: bool,
    ) -> Result<Self, DataError> {
        let is_boss = program.is_champion() && !program.is_super() && character >= masters::FIRST;
        let all: &[_] = if program.is_super() { &SUPER_SCENES } else { &SCENES };
        let character = if is_boss { character } else { character % all.len() as u8 };
        let (number, scenes) =
            all.get(usize::from(character)).copied().unwrap_or((masters::PALETTES, &[]));
        let prologue = Prologue::new(program, character);
        let has_lost = program.is_champion() && has_lost;
        Ok(Self {
            character,
            is_super: program.is_super(),
            staff: has_lost.then(|| Staff::new(program).map(Box::new)).transpose()?,
            cast: None,
            roll: None,
            number,
            scenes,
            masters: is_boss.then(|| Masters::new(program, character).map(Box::new)).transpose()?,
            phase: if prologue.is_some() { Phase::Prologue } else { Phase::Leaves(None) },
            prologue,
            time: 0,
            colors: Colors::new(program, number)?,
            near: stage::whole(program, number, 1)?,
            far: stage::whole(program, number, 2)?,
            scene: Scene::PLAIN,
            part: 0,
            travel: None,
            exact: [(0, 0); 2],
            is_awake: false,
            dawn: 0,
            question: None,
            answer: 0,
            held: !0,
            shimmers: Vec::new(),
            cameras: [(0, 0); 2],
            shown: [(0, 0); 2],
            height: (0, 0),
            actors: Vec::new(),
            texts: None,
            age: 0,
            after: 0,
            rng,
            clock,
            signs: signs_of(SIGN_ROWS),
            sign_colors: palette::stage_layer(program, SIGN_STAGE, 0)?,
        })
    }

    /// What is heard from the start.
    pub fn music(&self) -> u16 {
        let all = if self.is_super { &SUPER_MUSIC[..] } else { &MUSIC };
        let music = all.get(usize::from(self.character)).copied().unwrap_or(masters::MUSIC);
        if self.is_super && music != 0 { orders::OWN | music } else { music }
    }

    /// The last fight is still there.
    pub fn shows_fight(&self) -> bool {
        matches!(self.phase, Phase::Prologue | Phase::Leaves(None) | Phase::Staff)
    }

    /// Those that come to the last fight, in front of the players and behind them.
    pub fn visitors(
        &self,
        program: &Program,
        camera: (i16, i16),
        wide: bool,
    ) -> Result<[Vec<Drawn>; 2], DataError> {
        let prologue = self.prologue.as_ref();
        Ok(prologue.map(|it| it.visitors(program, camera, wide)).transpose()?.unwrap_or_default())
    }

    /// The lines of the last fight that are seen. The rest are black, with the texts.
    pub fn open_lines(&self) -> Range<usize> {
        self.prologue.as_ref().map_or(0..SCREEN.1, Prologue::open)
    }

    /// What is said in the last fight.
    pub fn words(&self, program: &Program) -> Result<Vec<Object>, DataError> {
        let mut board = Board::new(PLACES);
        if let Some(texts) = &self.texts {
            texts.write(program, &mut board)?;
        }
        Ok(board.objects().collect())
    }

    /// What is seen in front of the fights, which does not change with the light.
    pub fn lit_pixel(&self, graphics: &[u8], x: usize, y: usize) -> Option<Rgb> {
        let staff = self.staff.as_ref().filter(|_| self.phase == Phase::Staff)?;
        staff.pixel(graphics, x, y)
    }

    /// What goes on in the last fight, before the [step](Self::step) of the frame.
    pub fn step_fight(
        &mut self,
        program: &Program,
        fight: &mut Fight,
        stage: &mut Stage,
        colors: &mut [[Rgb; 16]; SPRITE_PALETTES],
    ) -> Result<(), DataError> {
        if self.phase == Phase::Staff {
            if let Some(staff) = &mut self.staff
                && staff.step(program, fight, stage, colors, &self.colors.sprites)?
            {
                self.staff = None;
            }
            return Ok(());
        }
        if self.phase == Phase::Prologue
            && let Some(prologue) = &mut self.prologue
        {
            prologue.step(program, fight, colors)?;
        }
        let camera = (fight.camera.x, fight.camera.y);
        stage.step(program, camera, false, true, fight.shown())
    }

    /// Level of the light, or nothing if it is all black.
    pub fn light(&self) -> Option<u32> {
        let out = |time: u32, step: u32, end: u32| {
            (time < end).then(|| FULL_LIGHT - time.div_ceil(step).min(FULL_LIGHT))
        };
        let new = |time: u32| (time >= 2).then(|| (1 + (time - 2) / FADE_STEP).min(FULL_LIGHT));
        match self.phase {
            Phase::Leaves(Some(_)) if self.scene.event == Event::March => {
                out(self.time, MARCH_FADE_STEP, MARCH_FADE - FADE + FADE_END)
            }
            Phase::Leaves(_) => out(self.time, FADE_STEP, FADE_END),
            // The last level lasts longer here.
            Phase::LeavesCredits(_) | Phase::LeavesPresents | Phase::LeavesCast => {
                out(self.time, FADE_STEP, FADE_END + 2)
            }
            Phase::Shows(_) | Phase::Credits(_) | Phase::Cast => new(self.time),
            Phase::Prologue | Phase::Stays | Phase::Presents => Some(FULL_LIGHT),
            Phase::Fades => out(self.time, LAST_FADE_STEP, LAST_FADE),
            Phase::Staff => self.staff.as_ref().and_then(|staff| staff.light()),
            Phase::Roll => self.roll.as_ref().and_then(|roll| roll.light()),
            Phase::Dark | Phase::Over => None,
        }
    }

    /// A color whose light is a level behind while a page comes. It undoes part of what all of the picture has.
    fn behind(&self, color: Rgb) -> Rgb {
        let last = 2 + FADE_STEP * FULL_LIGHT;
        match (self.phase, self.light()) {
            (Phase::Cast, Some(1)) => Rgb::default(),
            (Phase::Cast, Some(light)) if self.time < last => {
                let shown = 15 + 2 * light;
                color.map(|channel| (u32::from(channel) * (shown - 2)).div_ceil(shown) as u8)
            }
            _ => color,
        }
    }

    fn go(&mut self, phase: Phase) {
        (self.phase, self.time) = (phase, 0);
    }

    fn open(&mut self, program: &Program, number: usize) -> Result<Option<u16>, DataError> {
        self.go(Phase::Shows(number));
        if self.masters.is_some() {
            return Ok(None);
        }
        self.scene = self.scenes[number];
        self.cameras = [self.scene.near, self.scene.far].map(Option::unwrap_or_default);
        self.shown = self.cameras;
        self.height = (i32::from(self.cameras[1].1) << 16, BOUNCE);
        self.exact = self.cameras.map(|(x, y)| (i32::from(x) << 16, i32::from(y) << 16));
        (self.actors, self.shimmers) = (Vec::new(), Vec::new());
        (self.part, self.is_awake, self.dawn, self.question) = (0, false, 0, None);
        self.travel = self.scene.travel.map(|travel| (travel, 0));
        if self.is_super && self.character == FEI_LONG {
            let address = program.at(FEI_LONG_COLORS);
            self.colors.sprites[FEI_LONG_PLACE] = palette::read(program, address)?;
        }
        self.bring(program, self.scene.objects)?;
        let page = |page| Texts::new(program, self.character, page);
        self.texts = self.scene.texts.map(page).transpose()?;
        (self.age, self.after) = (0, 0);
        Ok(match self.scene.event {
            Event::Sound(sound) if self.is_super => Some(orders::OWN | sound),
            Event::Sound(sound) => Some(sound),
            _ => None,
        })
    }

    /// More things come to the picture.
    fn bring(&mut self, program: &Program, list: Option<u32>) -> Result<(), DataError> {
        if let Some(list) = list {
            let (actors, shimmers) = Actor::list(program, list)?;
            self.actors.extend(actors);
            self.shimmers.extend(shimmers);
        }
        Ok(())
    }

    /// Everything has been said: the next part of the picture comes, if there is one.
    fn next_part(&mut self, program: &Program) -> Result<bool, DataError> {
        let Some(&part) = self.scene.parts.get(self.part) else { return Ok(false) };
        let Part { texts, objects, travel, wakes } = part;
        self.part += 1;
        self.is_awake |= wakes;
        self.travel = travel.map(|travel| (travel, 0));
        self.texts = Some(Texts::new(program, self.character, texts)?);
        self.bring(program, objects)?;
        Ok(true)
    }

    /// The layers go to their places (`0x1307E`). Returns whether they are there.
    fn travel(&mut self) -> bool {
        let Some((travel, time)) = &mut self.travel else { return true };
        *time += 1;
        if *time <= travel.wait {
            return false;
        }
        let (layer, end) = travel.end;
        if travel.wakes == Some(self.cameras[0].0) {
            self.is_awake = true;
        }
        if self.cameras[layer] == end {
            return true;
        }
        for ((exact, speed), camera) in
            self.exact.iter_mut().zip(travel.speeds).zip(&mut self.cameras)
        {
            *exact = (exact.0 + speed.0, exact.1 + speed.1);
            *camera = ((exact.0 >> 16) as i16, (exact.1 >> 16) as i16);
        }
        self.shown = self.cameras;
        false
    }

    /// The player chooses one of the two answers (`0x12028`). Returns whether it is over.
    fn ask(&mut self, program: &Program, pressed: u16) -> Result<bool, DataError> {
        let Some(left) = &mut self.question else {
            self.question = Some(ANSWER);
            self.bring(program, Some(ANSWERS_LIST))?;
            return Ok(false);
        };
        *left -= 1;
        if self.is_awake {
            return Ok(*left == 0);
        }
        if *left > 0 {
            if pressed & (input::LEFT | input::RIGHT) != 0 {
                self.answer ^= 1;
            }
            if pressed & !(input::DIRECTIONS | input::START) == 0 {
                return Ok(false);
            }
        }
        (self.is_awake, self.question) = (true, Some(ANSWERED));
        Ok(false)
    }

    /// The last picture of the story is seen.
    pub fn is_last(&self) -> bool {
        self.phase == Phase::Stays
    }

    /// It does not go on while the player writes their name. Returns whether it is over.
    pub fn step(
        &mut self,
        program: &Program,
        inputs: u16,
        is_writing: bool,
        sounds: &mut Vec<u16>,
    ) -> Result<bool, DataError> {
        let pressed = inputs & !core::mem::replace(&mut self.held, inputs);
        self.time += 1;
        self.clock = self.clock.wrapping_add(1);
        let has_answers = self.scenes.iter().any(|scene| scene.event == Event::Choice);
        let is_last = |number| number + 1 >= self.scenes.len() || has_answers && number > 0;
        match self.phase {
            Phase::Prologue => {
                let Some(prologue) = &mut self.prologue else { return Ok(false) };
                if prologue.is_closed() && self.texts.is_none() {
                    self.texts = Some(Texts::new(program, self.character, 0)?);
                }
                let mut is_over = false;
                if let Some(texts) = &mut self.texts {
                    texts.step(program)?;
                    is_over |= texts.ended;
                }
                self.after += u32::from(is_over);
                // What comes after a text waits a little.
                if prologue.is_over() || is_over && self.after > prologue.is_heard() {
                    (self.texts, self.after) = (None, 0);
                    self.go(Phase::Leaves(None));
                }
            }
            Phase::Leaves(last) => {
                let is_march = last.is_some() && self.scene.event == Event::March;
                if last.is_some() && self.scene.event == Event::Walk {
                    self.walk();
                }
                let wait = if is_march { MARCH_FADE } else { FADE + u32::from(last.is_some()) };
                if self.time >= wait {
                    let chosen = if has_answers { self.answer } else { 0 };
                    let next = last.map_or(0, |last| last + 1 + chosen);
                    sounds.extend(self.open(program, next)?);
                }
            }
            Phase::Shows(number) => {
                let is_last = is_last(number);
                if self.play(program, pressed, sounds)? {
                    if is_last {
                        self.go(Phase::Stays);
                    } else {
                        self.go(Phase::Leaves(Some(number)));
                        if self.scene.event == Event::March {
                            sounds.push(if self.is_super {
                                SUPER_MARCH_MUSIC
                            } else {
                                MARCH_MUSIC
                            });
                        }
                    }
                }
            }
            Phase::Stays => {
                self.play(program, 0, sounds)?;
                if is_writing {
                    self.time = 0;
                }
                if self.time >= if self.is_super { SUPER_LAST_WAIT } else { LAST_WAIT } {
                    self.go(Phase::Fades);
                    sounds.push(FADE_MUSIC);
                }
            }
            Phase::Fades => {
                self.play(program, 0, sounds)?;
                if self.time >= LAST_FADE {
                    self.go(Phase::Dark);
                }
            }
            Phase::Dark => {
                let dark = if self.is_super { SUPER_DARK } else { DARK };
                if self.time >= dark && self.staff.is_some() {
                    sounds.push(if self.is_super { roll::MUSIC } else { staff::MUSIC });
                    // The text of the bosses has left its colors in the place of others.
                    if self.masters.is_some() {
                        let sprites = &mut self.colors.sprites;
                        sprites[masters::FADING_COLORS] = sprites[masters::TEXT_COLORS];
                    }
                    self.go(Phase::Staff);
                } else if self.time >= dark && self.is_super {
                    sounds.push(roll::MUSIC);
                    self.roll = Some(Box::new(Roll::new(program)?));
                    self.colors.front = palette::stage_layer(program, roll::NAMES_COLORS, 0)?;
                    self.go(Phase::Roll);
                } else if self.time >= dark && program.is_champion() {
                    sounds.push(staff::MUSIC);
                    self.open_cast(program, 0)?;
                } else if self.time >= DARK {
                    sounds.push(CREDITS_MUSIC);
                    self.open_credits(program, 0)?;
                }
            }
            Phase::Credits(page) => {
                if self.time == NAMES_START {
                    write_sign(program, &mut self.signs, NAMES + page, usize::MAX)?;
                }
                if self.time >= PAGE {
                    self.go(Phase::LeavesCredits(page));
                }
            }
            Phase::LeavesCredits(page) => {
                if self.time >= FADE {
                    self.signs = signs_of(SIGN_ROWS);
                    if page + 1 == PAGES {
                        self.go(Phase::Presents);
                    } else {
                        self.open_credits(program, page + 1)?;
                    }
                }
            }
            Phase::Presents => {
                if self.time == PRESENTED_SOUND {
                    sounds.push(FADE_MUSIC);
                }
                let Some(time) = self.time.checked_sub(PRESENTED_START) else { return Ok(false) };
                let letters = (time / PRESENTED_LETTER + 1) as usize;
                if write_sign(program, &mut self.signs, PRESENTED, letters)? {
                    self.after += 1;
                    if self.after == LOGO_START {
                        self.write_logo(program)?;
                    }
                    if self.after > LOGO_START + LOGO_WAIT {
                        self.go(Phase::LeavesPresents);
                    }
                }
            }
            Phase::LeavesPresents => {
                if self.time >= FADE {
                    self.go(Phase::Over);
                }
            }
            Phase::Staff => match &self.staff {
                Some(staff) if staff.is_leaving() => {
                    sounds.push(FADE_MUSIC);
                }
                Some(_) => {}
                None => self.go(Phase::Over),
            },
            Phase::Cast => {
                let Some(cast) = &mut self.cast else { return Ok(true) };
                if cast.step(program, self.clock, &mut self.rng, sounds)? {
                    self.go(Phase::LeavesCast);
                } else if let Some(text) = cast.text() {
                    write_sign(program, &mut self.signs, text, usize::MAX)?;
                }
            }
            Phase::LeavesCast => {
                if self.time >= FADE_END + FADE_STAYS {
                    self.signs = signs_of(SIGN_ROWS);
                    let next = self.cast.as_ref().map_or(0, |cast| cast.page() + 1);
                    self.open_cast(program, next)?;
                }
            }
            Phase::Roll => {
                let Some(roll) = &mut self.roll else { return Ok(true) };
                if roll.step(program)? {
                    self.go(Phase::Over);
                    return Ok(true);
                }
                if roll.starts_last() {
                    sounds.push(FADE_MUSIC);
                }
                roll.colors(program, &mut self.colors.sprites)?;
            }
            Phase::Over => {}
        }
        Ok(self.phase == Phase::Over)
    }

    /// Opens one of the pages with the characters, or what comes after them.
    fn open_cast(&mut self, program: &Program, page: usize) -> Result<(), DataError> {
        self.cast = Cast::new(program, page, &mut self.colors)?.map(Box::new);
        self.after = 0;
        self.go(if self.cast.is_some() { Phase::Cast } else { Phase::Presents });
        Ok(())
    }

    fn walk(&mut self) {
        self.cameras[0].0 += WALK_SPEED;
        self.shown[0] = self.cameras[0];
    }

    /// A frame of a picture. Returns whether everything has been said.
    fn play(
        &mut self,
        program: &Program,
        pressed: u16,
        sounds: &mut Vec<u16>,
    ) -> Result<bool, DataError> {
        if let Some(masters) = &mut self.masters {
            masters.step(program)?;
            return Ok(masters.is_over());
        }
        self.age += 1;
        // What is seen comes after what is done.
        if self.age > LAG {
            self.act(program)?;
        }
        if let Some(texts) = &mut self.texts {
            texts.step(program)?;
        }
        self.dawn += u32::from(self.part > 0);
        for shimmer in &mut self.shimmers {
            shimmer.step(program, &mut self.colors, self.number, self.is_awake)?;
        }
        let is_there = self.travel();
        let mut is_said = is_there && self.texts.as_ref().is_none_or(|texts| texts.ended);
        if is_said && self.next_part(program)? {
            is_said = false;
        }
        let is_first = matches!(self.phase, Phase::Shows(_));
        Ok(match self.scene.event {
            Event::Rises => {
                if (LAG + 1..=LAG + RISE).contains(&self.age) {
                    self.cameras.iter_mut().for_each(|camera| camera.1 += 1);
                    self.shown = self.cameras;
                }
                if self.time == RISE && !self.is_super {
                    sounds.push(RISEN_MUSIC);
                }
                is_said && self.time > RISE + RISEN_WAIT
            }
            Event::Walk => {
                if self.age > LAG {
                    self.walk();
                }
                self.time >= WALK
            }
            Event::Choice if is_said && is_first => self.ask(program, pressed)?,
            Event::Wedding if is_said && is_first => {
                self.after += 1;
                if self.after == 1 {
                    self.shown = WEDDING.into();
                    sounds.push(if self.is_super { SUPER_WEDDING_MUSIC } else { WEDDING_SOUND });
                }
                self.after > WEDDING_WAIT
            }
            _ => is_said,
        })
    }

    /// What moves in the picture.
    fn act(&mut self, program: &Program) -> Result<(), DataError> {
        let is_wedding = self.scene.event == Event::Wedding && self.after > 0;
        for actor in &mut self.actors {
            if actor.painted.is_some() || !matches!(actor.act, Act::Pose) {
                actor.age += 1;
            }
            if let Some(painted) = &mut actor.painted {
                let layer =
                    if actor.anchor == Anchor::Far { &mut self.far } else { &mut self.near };
                if actor.is_new {
                    *painted = Painted::new(program, painted.frame, actor.at, layer)?;
                } else {
                    painted.step(program, actor.at, layer)?;
                }
            }
            if let Act::Late(first) = actor.act {
                actor.is_new = actor.age < first.into();
                continue;
            }
            if actor.act == Act::Asks {
                actor.is_new = false;
                let Some(look) = &mut actor.look else { continue };
                if self.is_awake {
                    look.step(program)?;
                } else {
                    let index = ENGLISH + self.answer as u32;
                    *look = Moving::new(program, entry(program, program.at(ANSWERS), index)?)?;
                }
                continue;
            }
            if core::mem::take(&mut actor.is_new) {
                if actor.act == Act::Patches {
                    patch(program, &mut self.near, program.at(PATCHES), actor.at)?;
                    actor.timer = 0;
                }
                if actor.act == Act::Blinks {
                    actor.timer = 0;
                }
                continue;
            }
            match actor.act {
                Act::Pose | Act::Turns | Act::Runs => {
                    if let Some(look) = &mut actor.look {
                        look.step(program)?;
                    }
                }
                _ => {}
            }
            match actor.act {
                Act::Pose | Act::Paints | Act::Late(_) | Act::Asks => {}
                Act::Wakes => {
                    if !self.is_awake {
                        actor.age = 0;
                    } else if actor.age > WAKING
                        && let Some(look) = &mut actor.look
                    {
                        look.step(program)?;
                    }
                }
                Act::Dims => {
                    actor.shade = DIMS_AT.iter().filter(|at| actor.age > **at).count() as u16;
                }
                Act::Turns => {
                    actor.timer -= 1;
                    if actor.timer == 0 {
                        actor.timer = TURN;
                        actor.flipped = !actor.flipped;
                    }
                }
                Act::Runs => {
                    let land = actor.look.map_or(0, |look| look.pose.flags & 0xFF);
                    self.shown[1] = LANDS[usize::from(land).min(LANDS.len() - 1)];
                }
                Act::Blinks => {
                    if actor.timer == 0 {
                        let choice = u32::from(self.rng.next() & 7);
                        let address = program.at(BLINK_WAITS) + choice;
                        actor.timer = program.u8(address).ok_or(DataError { address })?;
                        actor.look =
                            Some(Moving::of(program, program.at(BLINKS), actor.second.into())?);
                    } else {
                        actor.timer -= 1;
                        actor.second ^= actor.timer == 0;
                    }
                }
                Act::Wedding => {
                    if is_wedding && !actor.second {
                        actor.second = true;
                        actor.at = KEN_AT[1];
                        actor.look = Some(Moving::new(program, program.at(KEN_DRESSED))?);
                    }
                }
                Act::Bounces => {
                    if actor.timer != TURN {
                        actor.timer -= 1;
                        if actor.timer == 0 {
                            (actor.timer, self.height.1) = (TURN, BOUNCE);
                        }
                        continue;
                    }
                    let (height, speed) = &mut self.height;
                    *height += *speed;
                    *speed += GRAVITY;
                    // It lands in a round number.
                    let floor = i32::from(actor.start_height(self.scene)) << 16;
                    if *height >> 16 > floor >> 16 {
                        *height = floor;
                        actor.timer = BOUNCE_WAIT;
                    }
                    self.cameras[1].1 = (*height >> 16) as i16;
                    self.shown[1] = self.cameras[1];
                }
                Act::Patches => {
                    // The timer counts the pieces, which last the same.
                    let frames = word(program, program.at(PATCHES))?;
                    let total = self.age;
                    if total > 1 && (total - 1).is_multiple_of(frames.into()) {
                        let last =
                            word(program, program.at(PATCHES) + 8 * u32::from(actor.timer) + 2)?;
                        actor.timer = if last & 0x8000 != 0 { 0 } else { actor.timer + 1 };
                        let address = program.at(PATCHES) + 8 * u32::from(actor.timer);
                        patch(program, &mut self.near, address, actor.at)?;
                    }
                }
                Act::Recolors => {
                    if self.after > WEDDING_WAIT || !matches!(self.phase, Phase::Shows(_)) {
                        self.colors.sprites[16] = self.colors.sprites[17];
                        self.colors.portraits[1] = self.colors.portraits[2];
                        self.colors.back[1] = self.colors.back[2];
                    }
                }
            }
        }
        Ok(())
    }

    fn open_credits(&mut self, program: &Program, page: u32) -> Result<(), DataError> {
        self.go(Phase::Credits(page));
        let number = word(program, program.at(PAGE_STAGES) + 2 * page)?.into();
        // The sprites keep the common palettes.
        self.colors.portraits = palette::stage_layer(program, number, 1)?;
        self.colors.back = palette::stage_layer(program, number, 2)?;
        for (index, address) in FACE_PALETTES.zip((program.at(FACE_COLORS)..).step_by(32)) {
            self.colors.sprites[index] = palette::read(program, address)?;
        }
        self.near = stage::near(program, number)?;
        self.far = stage::far(program, number, 1)?;
        self.after = 0;
        Ok(())
    }

    fn write_logo(&mut self, program: &Program) -> Result<(), DataError> {
        for column in 0..LOGO_COLUMNS {
            for row in 0..2 {
                let code = word(program, program.at(LOGO) + 4 * column as u32 + 2 * row as u32)?;
                if let Some(tile) = self.signs.tile_mut(LOGO_AT.0 + column, LOGO_AT.1 + row) {
                    *tile = Tile { code: SIGN_CODES + code, attributes: 0 };
                }
            }
        }
        Ok(())
    }

    /// Everything that is drawn with sprites.
    pub fn list(&self, program: &Program) -> Result<Vec<Object>, DataError> {
        let mut board = Board::new(PLACES);
        let mut objects = Vec::new();
        match self.phase {
            Phase::Prologue
            | Phase::Leaves(None)
            | Phase::Dark
            | Phase::Presents
            | Phase::LeavesPresents
            | Phase::Staff
            | Phase::Over => {}
            Phase::Roll => {
                if let Some(roll) = &self.roll {
                    objects = roll.list(program)?;
                }
            }
            Phase::Cast | Phase::LeavesCast => {
                if let Some(cast) = &self.cast {
                    objects = cast.list(program)?;
                }
            }
            Phase::Credits(page) | Phase::LeavesCredits(page) => {
                let time = if self.phase == Phase::Credits(page) { self.time } else { PAGE };
                objects = page_objects(program, page, time)?;
            }
            _ => {
                if let Some(masters) = &self.masters {
                    return masters.list(program);
                }
                if let Some(texts) = &self.texts {
                    texts.write(program, &mut board)?;
                }
                let mut seen: Vec<_> = self.actors.iter().filter(|actor| !actor.is_new).collect();
                seen.sort_by_key(|actor| ORDERS.iter().position(|order| *order == actor.order));
                for actor in seen {
                    let Some(look) = &actor.look else { continue };
                    let camera = match actor.anchor {
                        Anchor::Near => self.cameras[0],
                        Anchor::Far => self.cameras[1],
                        Anchor::Screen => (0, 0),
                    };
                    let mut at = actor.at;
                    if actor.palette.is_some() {
                        // They are placed when the picture starts to rise.
                        let first = self.scene.near.unwrap_or_default();
                        at = (at.0 + first.0, at.1 + first.1 + 1);
                    }
                    let placement = Placement {
                        flip: actor.flipped.into(),
                        palette: actor.palette,
                        ..Placement::screen(at, camera)
                    };
                    let sprite = Sprite::read(program, look.pose.sprite)?;
                    let mut own = sprite.compose(&look.pose, &placement);
                    actor.darken(&mut own);
                    objects.extend(own);
                }
            }
        }
        Ok(board.objects().chain(objects).collect())
    }

    /// Gives the color of each pixel to this function, as [`super::Canvas::draw`] does. What is out of the
    /// screen is black.
    pub fn draw(
        &self,
        program: &Program,
        graphics: &[u8],
        width: usize,
        mut put: impl FnMut(usize, Rgb),
    ) -> Result<(), DataError> {
        let sprites = ObjectLayer::new(graphics, &self.list(program)?);
        let left = (width - SCREEN.0) / 2;
        for i in 0..width * SCREEN.1 {
            let (x, y) = ((i % width) as i32 - left as i32, i / width);
            let color = if (0..SCREEN.0 as i32).contains(&x) {
                self.pixel(graphics, &sprites, x, y as i32)
            } else {
                None
            };
            put(i, color.unwrap_or_default());
        }
        Ok(())
    }

    fn pixel(&self, graphics: &[u8], sprites: &ObjectLayer, x: i32, y: i32) -> Option<Rgb> {
        let color = |colors: &[[Rgb; 16]], (palette, pen): (u8, u8)| {
            colors[usize::from(palette)][usize::from(pen)]
        };
        let sprite = || {
            let at = (x as usize + SCREEN_ORIGIN.0, y as usize + SCREEN_ORIGIN.1);
            sprites.get(at.0, at.1).map(|pixel| {
                let color = color(&self.colors.sprites, pixel);
                if usize::from(pixel.0) == TARGET_PALETTE { self.behind(color) } else { color }
            })
        };
        let line = y + SCREEN_ORIGIN.1 as i32;
        let sign =
            || self.signs.get(graphics, x, line).map(|pixel| color(&self.sign_colors, pixel));
        match self.phase {
            Phase::Prologue | Phase::Leaves(None) | Phase::Dark | Phase::Staff | Phase::Over => {
                None
            }
            Phase::Credits(_) | Phase::LeavesCredits(_) => sprite().or_else(|| {
                if x >= PAGE_WIDTH {
                    return sign();
                }
                let near = self.near.get(graphics, PAGE_LEFT + x, 0x300 + line);
                near.map(|pixel| color(&self.colors.portraits, pixel)).or_else(|| {
                    let far = self.far.get(graphics, PAGE_LEFT + x, 0x700 + line)?;
                    Some(color(&self.colors.back, far))
                })
            }),
            Phase::Roll => {
                let names = self.roll.as_ref()?;
                names.pixel(graphics, &self.colors.front, x as usize, y as usize).or_else(sprite)
            }
            Phase::Presents | Phase::LeavesPresents => sign(),
            // The rest goes away before the objects.
            Phase::LeavesCast if self.time >= FADE_END => sprite(),
            Phase::Cast | Phase::LeavesCast => sign().or_else(sprite).or_else(|| {
                let layer = &self.cast.as_ref()?.portrait;
                let pixel = layer.get(graphics, x, cast::PORTRAIT_LINE + line)?;
                Some(color(&self.colors.portraits, pixel))
            }),
            _ => {
                if let Some(masters) = &self.masters {
                    return masters.pixel(graphics, sprites, &self.colors.portraits, (x, y));
                }
                let ([left, right], [top, bottom]) = HOLE;
                let mask = self.scene.mask;
                let is_beside = mask != Mask::Band && !(left..right).contains(&x);
                if y < top && mask != Mask::Window && !is_beside {
                    // The wide band starts under the first lines.
                    return self.cover().filter(|_| mask != Mask::Band || y < BAND_TOP);
                }
                let land = || {
                    let is_covered = is_beside || !(top..bottom).contains(&y);
                    if is_covered { self.cover() } else { self.land(graphics, x, line) }
                };
                sprite().or_else(land)
            }
        }
    }

    /// What covers the layers: nothing, or a color of its own in *Super Street Fighter II*.
    fn cover(&self) -> Option<Rgb> {
        // Without layers, there is nothing to cover.
        self.scene.near.or(self.scene.far)?;
        Some(self.colors.front.last()?[COVER_PEN])
    }

    /// A pixel of the layers of a picture.
    fn land(&self, graphics: &[u8], x: i32, line: i32) -> Option<Rgb> {
        let place = |(left, height): (i16, i16)| (i32::from(left) + x, 0x700 - i32::from(height));
        let near = || {
            self.scene.near?;
            let (mut x, top) = place(self.shown[0]);
            if self.scene.event == Event::Sunset {
                x += HAZE[(line + self.haze() as i32).rem_euclid(4) as usize];
            }
            let (palette, pen) = self.near.get(graphics, x, top + line)?;
            let color = self.colors.portraits[usize::from(palette)][usize::from(pen)];
            Some(if self.scene.event == Event::Dawn { self.dawned(color) } else { color })
        };
        let far = || {
            self.scene.far?;
            let (x, top) = place(self.shown[1]);
            let (palette, pen) = self.far.get(graphics, x, top + line)?;
            Some(self.colors.back[usize::from(palette)][usize::from(pen)])
        };
        if self.scene.is_far_in_front { far().or_else(near) } else { near().or_else(far) }
    }

    /// A color of what gets its light later than the rest.
    fn dawned(&self, color: Rgb) -> Rgb {
        let Some(time) = self.dawn.checked_sub(2) else { return Rgb::default() };
        let light = (1 + time / DAWN_STEP).min(FULL_LIGHT);
        color.map(|channel| (u32::from(channel) * (15 + 2 * light) / 45) as u8)
    }

    /// The hot air goes up a line every four frames.
    fn haze(&self) -> u32 {
        self.age.div_ceil(4)
    }
}

impl Actor {
    /// The height where the third layer lands: its first one, without the lowest digits.
    fn start_height(&self, scene: Scene) -> i16 {
        scene.far.map_or(0, |(_, height)| height & !0xFF)
    }
}

/// Writes a piece of the second layer (`0x489E`), from an entry of the list of pieces.
pub(super) fn patch(
    program: &Program,
    near: &mut TileLayer,
    entry: u32,
    at: (i16, i16),
) -> Result<(), DataError> {
    let mut address = long(program, entry + 4)?;
    let (columns, rows) = (word(program, address)?, word(program, address + 2)?);
    let has_attributes = word(program, address + 4)? != 0;
    address += 6;
    let first = if program.is_super() { 0 } else { PATCH_CODES };
    let (left, top) = (at.0 as usize / 16, (0x7FF - at.1 as usize) / 16);
    for column in 0..usize::from(columns) {
        for row in 0..usize::from(rows) {
            let code = word(program, address)?;
            let attributes =
                has_attributes.then(|| word(program, address + 2)).transpose()?.unwrap_or(0);
            address += if has_attributes { 4 } else { 2 };
            // Nothing goes there.
            if code & 0x8000 == 0
                && let Some(tile) = near.tile_mut(left + column, top + row)
            {
                *tile = Tile { code: first + code, attributes };
            }
        }
    }
    Ok(())
}

/// The layer of the small tiles, with nothing.
pub(super) fn signs_of(rows: usize) -> TileLayer {
    filled(rows, SIGN_EMPTY)
}

/// The same with another tile everywhere.
pub(super) fn filled(rows: usize, code: u16) -> TileLayer {
    let empty = |_, _| Ok::<_, core::convert::Infallible>(Tile { code, attributes: 0 });
    match TileLayer::new(8, (SIGN_COLUMNS, rows), 0, empty) {
        Ok(layer) => layer,
        Err(never) => match never {},
    }
}

/// Writes the first letters of a text of the small font with tiles (`0x4DE6`). Returns whether that is all.
fn write_sign(
    program: &Program,
    layer: &mut TileLayer,
    text: u32,
    mut left: usize,
) -> Result<bool, DataError> {
    let byte = |address| program.u8(address).ok_or(DataError { address });
    let mut at = entry(program, program.at(SMALL_TEXTS), text)? + 2;
    loop {
        let (mut column, row) = (usize::from(byte(at)?), usize::from(byte(at + 1)?) / 4);
        let attributes = byte(at + 2)?.into();
        at += 3;
        loop {
            let letter = byte(at)?;
            at += 1;
            match letter {
                0 => return Ok(true),
                b'/' => break,
                _ if left == 0 => return Ok(false),
                _ => {}
            }
            if let Some(tile) = layer.tile_mut(column, row) {
                *tile = Tile { code: SIGN_CODES + u16::from(letter), attributes };
            }
            column += 1;
            left -= 1;
        }
    }
}

/// What there is in a page of the names, but them: the faces and who fights.
fn page_objects(program: &Program, page: u32, time: u32) -> Result<Vec<Object>, DataError> {
    let mut objects = Vec::new();
    let faces = Moving::of(program, program.at(FACES), page as u8)?;
    let sprite = Sprite::read(program, faces.pose.sprite)?;
    let placement = Placement::screen(FACES_AT, (0, 0));
    if time >= FACES_START {
        // They open from the middle, or come around it.
        let left = FACES_END.saturating_sub(time) as u8;
        objects.extend(if page.is_multiple_of(2) {
            sprite.compose_spread(&placement, -i16::from(left))
        } else {
            sprite.compose_turned(program, &placement, (left, 0))?
        });
    }
    let mut fighters = Vec::new();
    for side in 0..2 {
        let address = program.at(FIGHTERS) + 2 * page + side;
        let number = program.u8(address).ok_or(DataError { address })?;
        let index = 4 * u32::from(number);
        let position = long(program, program.at(FIGHTERS_AT) + index)?;
        let table = long(program, program.at(FIGHTER_TABLES) + index)?;
        let action = word(program, program.at(FIGHTER_POSES) + index)?;
        let pose = word(program, program.at(FIGHTER_POSES) + index + 2)?;
        // These tables are after what they have.
        let offset = word(program, table + 2 * u32::from(action))? as i16;
        let first = table.wrapping_add_signed(offset.into());
        let look = Moving::new(program, first + POSE_BYTES * u32::from(pose))?;
        let at = ((position >> 16) as i16, position as i16);
        let placement =
            Placement { flip: FIGHTERS_FLIPPED >> number & 1, ..Placement::screen(at, (0, 0)) };
        let sprite = Sprite::read(program, look.pose.sprite)?;
        fighters.push((FIGHTERS_BEHIND >> number & 1, sprite.compose(&look.pose, &placement)));
    }
    fighters.sort_by_key(|(is_behind, _)| *is_behind);
    objects.extend(fighters.into_iter().flat_map(|(_, list)| list));
    Ok(objects)
}

//! What happens to each character after beating everybody: a few pictures with texts under them (`0x98AA`), and
//! then who made the game (`0xB0CA`).

use super::{
    Colors, Moving,
    cast::{self, Cast},
    entry, long,
    masters::{self, Masters},
    prologue::Prologue,
    staff::{self, Staff},
    word,
};
use crate::{
    DataError,
    fight::{Fight, TARGET_PALETTE},
    hud::{Board, SMALL_TEXTS},
    palette::{self, Rgb, SPRITE_PALETTES},
    rng::Rng,
    rom::{Program, Table},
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
/// Frames from the last words in the last fight until its light goes out.
const PROLOGUE_WAIT: u32 = 2;

/// The music of each character (`0xA9F6`), and what makes it stop.
const MUSIC: [u16; 8] = [0, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0, 0x1F];
const FADE_MUSIC: u16 = 0x30F9;
const CREDITS_MUSIC: u16 = 0x11;

/// The numbers of the texts, by character and picture (`0x950D0`).
const TEXTS: Table = Table(0x9_50D0);
/// From this mark on there are no more texts, and with this one the first of them is written again.
const NO_MORE: u16 = 0x8000;
/// Frames that each letter takes, those that a text is seen, and those until the next one.
const LETTER: u32 = 8;
const READING: u32 = 81;
const GAP: u32 = 11;
/// Places of the object list for the texts.
const PLACES: usize = 256;

/// The objects of each picture (`0x83098`): how many, and 12 bytes for each one.
const OBJECTS: Table = Table(0x8_3098);
const OBJECT_BYTES: u32 = 12;

/// The side of the small tiles, and the part of the screen that they leave open.
const HOLE: ([i32; 2], [i32; 2]) = ([80, 304], [48, 160]);
/// How much each line moves in the hot air.
const HAZE: [i32; 4] = [0, 1, 1, 0];

/// What the small tiles cover, which are black.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mask {
    /// All of the screen but a window.
    Window,
    /// The same, but what moves is also hidden over the window.
    Front,
    /// Only what is over and under the window. What moves is hidden over it.
    Band,
}

/// What else happens in a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Nothing,
    /// The picture rises before something is said.
    Rises,
    /// It goes sideways, and nothing is said.
    Walk,
    Sunset,
    /// Nobody else is in this one, which is only a text.
    Dark,
    /// The clothes change, and then all the colors.
    Wedding,
    /// It takes longer to disappear, with another music.
    March,
    /// Something is heard at the start.
    Sound(u16),
}

/// A picture.
#[derive(Debug, Clone, Copy)]
struct Scene {
    /// Its number in the list of objects.
    objects: Option<u32>,
    /// What is seen of each layer: the lowest corner, with a height that grows upwards.
    near: Option<(i16, i16)>,
    far: Option<(i16, i16)>,
    /// The third layer covers the second one.
    is_far_in_front: bool,
    mask: Mask,
    texts: Option<u32>,
    event: Event,
}

const PLAIN: Scene = Scene {
    objects: None,
    near: None,
    far: None,
    is_far_in_front: false,
    mask: Mask::Window,
    texts: None,
    event: Event::Nothing,
};

/// The palettes and the layers of each character, and the pictures (`0x98EA`).
const SCENES: [(u32, &[Scene]); 8] = [
    (0x12, &RYU),
    (0x12, &HONDA),
    (0x12, &BLANKA),
    (0x12, &GUILE),
    (0x13, &KEN),
    (0x13, &CHUN_LI),
    (0x13, &ZANGIEF),
    (0x13, &DHALSIM),
];
const RYU: [Scene; 3] = [
    Scene {
        objects: Some(16),
        near: Some((0, 0x618)),
        far: Some((0, 0x600)),
        mask: Mask::Band,
        texts: Some(0),
        event: Event::Rises,
        ..PLAIN
    },
    Scene { near: Some((0x200, 0x700)), far: Some((0x200, 0x700)), event: Event::Walk, ..PLAIN },
    Scene {
        objects: Some(9),
        near: Some((0x200, 0x600)),
        far: Some((0x400, 0x700)),
        texts: Some(2),
        event: Event::Sunset,
        ..PLAIN
    },
];
const HONDA: [Scene; 2] = [
    Scene {
        objects: Some(5),
        far: Some((0, 0x500)),
        is_far_in_front: true,
        mask: Mask::Front,
        texts: Some(0),
        ..PLAIN
    },
    Scene {
        objects: Some(4),
        near: Some((0, 0x500)),
        far: Some((0x200, 0x500)),
        texts: Some(1),
        ..PLAIN
    },
];
const BLANKA: [Scene; 2] = [
    Scene {
        objects: Some(7),
        near: Some((0, 0x300)),
        far: Some((-0x20, 0x300)),
        is_far_in_front: true,
        mask: Mask::Front,
        texts: Some(1),
        ..PLAIN
    },
    Scene {
        objects: Some(8),
        near: Some((0x200, 0x300)),
        far: Some((0x200, 0x300)),
        is_far_in_front: true,
        texts: Some(2),
        ..PLAIN
    },
];
const GUILE: [Scene; 2] = [
    Scene {
        objects: Some(6),
        near: Some((0x200, 0x100)),
        far: Some((0x200, 0x100)),
        is_far_in_front: true,
        mask: Mask::Front,
        texts: Some(1),
        ..PLAIN
    },
    Scene {
        objects: Some(10),
        near: Some((0, 0x100)),
        far: Some((0, 0x100)),
        texts: Some(2),
        ..PLAIN
    },
];
const KEN: [Scene; 1] = [Scene {
    objects: Some(3),
    near: Some((0x400, 0x700)),
    far: Some((0x420, 0x700)),
    is_far_in_front: true,
    texts: Some(1),
    event: Event::Wedding,
    ..PLAIN
}];
const CHUN_LI: [Scene; 2] = [
    Scene {
        near: Some((0, 0x500)),
        far: Some((0, 0x500)),
        mask: Mask::Front,
        texts: Some(0),
        ..PLAIN
    },
    Scene {
        near: Some((0x200, 0x500)),
        far: Some((0x600, 0x600)),
        is_far_in_front: true,
        texts: Some(1),
        event: Event::Sound(0x35),
        ..PLAIN
    },
];
const ZANGIEF: [Scene; 2] = [
    Scene {
        near: Some((0, 0x300)),
        far: Some((0x20, 0x300)),
        mask: Mask::Front,
        texts: Some(1),
        event: Event::March,
        ..PLAIN
    },
    Scene {
        objects: Some(11),
        near: Some((0x200, 0x300)),
        far: Some((0x200, 0x300)),
        texts: Some(2),
        ..PLAIN
    },
];
const DHALSIM: [Scene; 3] = [
    Scene {
        objects: Some(2),
        near: Some((0, 0x700)),
        far: Some((0, 0x710)),
        is_far_in_front: true,
        mask: Mask::Front,
        texts: Some(0),
        ..PLAIN
    },
    Scene { texts: Some(1), event: Event::Dark, ..PLAIN },
    Scene {
        near: Some((0x200, 0x700)),
        far: Some((0x200, 0x700)),
        is_far_in_front: true,
        texts: Some(2),
        ..PLAIN
    },
];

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
    timer: u8,
    second: bool,
    is_new: bool,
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
/// Heights of the land behind Ryu.
const LANDS: [i16; 2] = [0x500, 0x700];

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
            (0x24, _) => {
                (at, anchor) = (PODIUM_AT, Anchor::Screen);
                (Act::Pose, Some(program.at(Table(0x1_BA14))), 2)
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
        Ok(Self { act, at, anchor, order, flipped, palette, look, timer, second, is_new })
    }

    fn list(program: &Program, number: u32) -> Result<Vec<Self>, DataError> {
        let list = long(program, program.at(OBJECTS) + 4 * number)?;
        let count = u32::from(word(program, list)?) + 1;
        (0..count).map(|i| Self::read(program, list + 2 + OBJECT_BYTES * i)).collect()
    }
}

/// What is said under a picture, letter by letter (`0x94C9E`).
struct Texts {
    /// Where the number of the current one is, and that of the first one.
    at: u32,
    first: u32,
    text: Option<u16>,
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
        let text = Some(word(program, first)?);
        Ok(Self { at: first, first, text, frames: 0, full: None, has_started: false, ended: false })
    }

    fn step(&mut self, program: &Program) -> Result<(), DataError> {
        let Some(text) = self.text else { return Ok(()) };
        if core::mem::replace(&mut self.has_started, true) {
            self.frames += 1;
        }
        if self.full.is_none() {
            // Nothing is drawn: it only counts.
            let mut board = Board::new(PLACES);
            // The last letter waits as the others.
            let written = self.frames / LETTER;
            if board.ending_letters(program, text.into(), written as usize)? {
                self.full = Some(self.frames);
            }
        }
        if self.full.is_some_and(|full| !self.ended && self.frames == full + READING + GAP) {
            self.at += 2;
            let mut next = word(program, self.at)?;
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
        let Some(text) = self.text else { return Ok(()) };
        let is_gone = !self.ended && self.full.is_some_and(|full| self.frames >= full + READING);
        if !is_gone {
            let letters = (self.frames / LETTER) as usize + usize::from(self.has_started);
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
    prologue: Option<Prologue>,
    phase: Phase,
    /// Frames of the phase.
    time: u32,
    colors: Colors,
    near: TileLayer,
    far: TileLayer,
    scene: Scene,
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
        let is_boss = program.is_champion() && character >= masters::FIRST;
        let character = if is_boss { character } else { character % SCENES.len() as u8 };
        let number = SCENES.get(usize::from(character)).map_or(masters::PALETTES, |it| it.0);
        let prologue = Prologue::new(character);
        let has_lost = program.is_champion() && has_lost;
        Ok(Self {
            character,
            staff: has_lost.then(|| Staff::new(program).map(Box::new)).transpose()?,
            cast: None,
            masters: is_boss.then(|| Masters::new(program, character).map(Box::new)).transpose()?,
            phase: if prologue.is_some() { Phase::Prologue } else { Phase::Leaves(None) },
            prologue,
            time: 0,
            colors: Colors::new(program, number)?,
            near: stage::whole(program, number, 1)?,
            far: stage::whole(program, number, 2)?,
            scene: PLAIN,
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
        MUSIC.get(usize::from(self.character)).copied().unwrap_or(masters::MUSIC)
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
        self.scene = SCENES[usize::from(self.character)].1[number];
        self.cameras = [self.scene.near, self.scene.far].map(Option::unwrap_or_default);
        self.shown = self.cameras;
        self.height = (i32::from(self.cameras[1].1) << 16, BOUNCE);
        self.actors = self
            .scene
            .objects
            .map(|list| Actor::list(program, list))
            .transpose()?
            .unwrap_or_default();
        let page = |page| Texts::new(program, self.character, page);
        self.texts = self.scene.texts.map(page).transpose()?;
        (self.age, self.after) = (0, 0);
        Ok(match self.scene.event {
            Event::Sound(sound) => Some(sound),
            _ => None,
        })
    }

    /// Returns whether it is over.
    pub fn step(&mut self, program: &Program, sounds: &mut Vec<u16>) -> Result<bool, DataError> {
        self.time += 1;
        self.clock = self.clock.wrapping_add(1);
        let scenes = SCENES.get(usize::from(self.character)).map_or(1, |it| it.1.len());
        match self.phase {
            Phase::Prologue => {
                let Some(prologue) = &self.prologue else { return Ok(false) };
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
                if prologue.is_over() || self.after > PROLOGUE_WAIT {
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
                    sounds.extend(self.open(program, last.map_or(0, |last| last + 1))?);
                }
            }
            Phase::Shows(number) => {
                if self.play(program, sounds)? {
                    if number + 1 == scenes {
                        self.go(Phase::Stays);
                    } else {
                        self.go(Phase::Leaves(Some(number)));
                        if self.scene.event == Event::March {
                            sounds.push(MARCH_MUSIC);
                        }
                    }
                }
            }
            Phase::Stays => {
                self.play(program, sounds)?;
                if self.time >= LAST_WAIT {
                    self.go(Phase::Fades);
                    sounds.push(FADE_MUSIC);
                }
            }
            Phase::Fades => {
                self.play(program, sounds)?;
                if self.time >= LAST_FADE {
                    self.go(Phase::Dark);
                }
            }
            Phase::Dark => {
                if self.time >= DARK && self.staff.is_some() {
                    sounds.push(staff::MUSIC);
                    // The text of the bosses has left its colors in the place of others.
                    if self.masters.is_some() {
                        let sprites = &mut self.colors.sprites;
                        sprites[masters::FADING_COLORS] = sprites[masters::TEXT_COLORS];
                    }
                    self.go(Phase::Staff);
                } else if self.time >= DARK && program.is_champion() {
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
                Some(staff) if staff.is_leaving() => sounds.push(FADE_MUSIC),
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
    fn play(&mut self, program: &Program, sounds: &mut Vec<u16>) -> Result<bool, DataError> {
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
        let is_said = self.texts.as_ref().is_none_or(|texts| texts.ended);
        let is_first = matches!(self.phase, Phase::Shows(_));
        Ok(match self.scene.event {
            Event::Rises => {
                if (LAG + 1..=LAG + RISE).contains(&self.age) {
                    self.cameras.iter_mut().for_each(|camera| camera.1 += 1);
                    self.shown = self.cameras;
                }
                if self.time == RISE {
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
            Event::Wedding if is_said && is_first => {
                self.after += 1;
                if self.after == 1 {
                    self.shown = WEDDING.into();
                    sounds.push(WEDDING_SOUND);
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
                Act::Pose => {}
                Act::Turns => {
                    actor.timer -= 1;
                    if actor.timer == 0 {
                        actor.timer = TURN;
                        actor.flipped = !actor.flipped;
                    }
                }
                Act::Runs => {
                    let is_far = actor.look.is_some_and(|look| look.pose.flags & 0xFF != 0);
                    self.shown[1].1 = LANDS[usize::from(is_far)];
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
                    objects.extend(sprite.compose(&look.pose, &placement));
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
                    return None;
                }
                sprite().or_else(|| {
                    let is_covered = is_beside || !(top..bottom).contains(&y);
                    if is_covered { None } else { self.land(graphics, x, line) }
                })
            }
        }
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
            Some(self.colors.portraits[usize::from(palette)][usize::from(pen)])
        };
        let far = || {
            self.scene.far?;
            let (x, top) = place(self.shown[1]);
            let (palette, pen) = self.far.get(graphics, x, top + line)?;
            Some(self.colors.back[usize::from(palette)][usize::from(pen)])
        };
        if self.scene.is_far_in_front { far().or_else(near) } else { near().or_else(far) }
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
                *tile = Tile { code: PATCH_CODES + code, attributes };
            }
        }
    }
    Ok(())
}

/// The layer of the small tiles, with nothing.
pub(super) fn signs_of(rows: usize) -> TileLayer {
    let empty = |_, _| Ok::<_, core::convert::Infallible>(Tile { code: SIGN_EMPTY, attributes: 0 });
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

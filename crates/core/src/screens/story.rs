//! What is seen before the title in *The World Warrior* (`0x6674`): two people fight in front of a building, the
//! view climbs to the sign on it, and the sign becomes the title. After it, or alone, the best scores (`0x6B00`).

use super::{
    Canvas, Colors, Moving,
    title::{AUTHOR, COLORS, LETTERS, SUBTITLE},
};
use crate::{
    DataError,
    animation::Pose,
    hud::Board,
    palette::{FULL_LIGHT, faded},
    ranking::Ranking,
    rng::Rng,
    rom::{Program, Table},
    sprite::{Placement, Sprite},
    stage,
    video::{Object, TileLayer},
};
use alloc::vec::Vec;

/// Where the two layers are at the beginning, and where the farthest one stops. The other one goes half as fast.
const NEAR: (i32, i32) = (0, 0x500);
const FAR: (i32, i32) = (0, 0x600);
const FAR_END: i32 = 0x700;
/// The first line of a layer is this far from its height.
const TOP: i32 = 0x700;
/// Frames that the sign is seen before it moves, while the building fades with these ones for each level, and those
/// of the title.
const SIGN: u16 = 0xB4;
const FADE_STEP: u16 = 3;
const TITLE: u16 = 0x2EE;

/// The poses of the fighters, in order: the first ones of each of them, both together, and what they do after it.
const FIGHTERS: Table = Table(0x1_D5D6);
/// Frames until the punch, those that it takes, and those until the view starts to climb.
const BEFORE: u8 = 0xF0;
const PUNCH: u8 = 0xA;
const AFTER: u8 = 0x3D;
/// The one at the right, by what is going on.
const RIGHT: [(u8, (i16, i16)); 3] = [(0, (0x110, 0x60C)), (2, (0xC8, 0x60C)), (3, (0xB0, 0x610))];
const LEFT: (u8, (i16, i16)) = (1, (0x78, 0x60C));
/// What the punch sends away: its pose, its place and whether it leaves. The other one stays for some frames.
const THROWN: (u8, (i16, i16)) = (4, (0x58, 0x610));
const THROWN_ARM: (u8, (i16, i16)) = (5, (0x38, 0x640));
const BLOW: (u8, (i16, i16)) = (6, (0x40, 0x650));
const BLOW_TIME: u8 = 6;
const BLOW_SOUND: u16 = 0x2A;
/// The drops: the pose, the place, how fast each one goes to the left and up, and how the last speed changes.
const DROPS: (u8, (i16, i16)) = (7, (0x30, 0x640));
const DROP_SPEEDS: [(i32, i32); 4] =
    [(0x2_C000, 0x2_0000), (0x3_0000, 0x1_0000), (0x3_4000, 0x3_0000), (0x2_8000, 0)];
const DROP_WEIGHT: i32 = 0x4000;
/// The people that look at them.
const CROWD: Table = Table(0x1_FD9A);
const CROWD_AT: [(i16, i16); 3] = [(0x40, 0x610), (0xC0, 0x610), (0x140, 0x610)];

/// The sign, its height, and that of the title in the screen.
const SIGN_AT: (i16, i16) = (0xC0, 0x7A4);
const TITLE_Y: i16 = 0x798;
/// It can become the title in two ways, by a random number (`0x677A`).
const WAYS: Table = Table(0x677A);
const TURN: u8 = 2;
const WHOLE_TURN: u8 = 0x20;
const CLOSED: i16 = -0x10;
/// The small letters come from both sides, one frame from each one: how far they start, and how much nearer they are
/// each time.
const SUBTITLE_FAR: i32 = 0xB0_0000;
const SUBTITLE_SPEED: i32 = 0x2_5000;

/// Something that the punch sends away.
struct Drop {
    moving: Moving,
    /// With 16 bits after the point.
    at: (i32, i32),
    speed: (i32, i32),
}

/// How the sign becomes the title.
#[derive(Clone, Copy)]
enum Change {
    /// Nothing yet, or already done.
    None,
    /// It turns twice, and the second time it is the title. With the angle.
    Turns(bool, u8),
    /// It closes, and it opens as the title. With how much it is.
    Closes(bool, i16),
}

/// The small letters of the title.
#[derive(Clone, Copy)]
struct Subtitle {
    distance: i32,
    x: i32,
    is_left: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Fight,
    Climbs,
    /// The building fades, with the frames that are left.
    Sign(u16),
    Title(u16),
}

pub(crate) struct Story {
    colors: Colors,
    /// The colors of the building before it fades.
    lit: Colors,
    near: TileLayer,
    far: TileLayer,
    phase: Phase,
    /// The height of the farthest layer.
    height: i32,
    crowd: Moving,
    fighters: Vec<Pose>,
    /// Steps of the fight: 0 before the punch, 1 during it and 2 after it, with the frames that are left.
    blow: (usize, u8),
    /// Frames since the punch.
    since: u16,
    drops: Vec<Drop>,
    sign: [Pose; 2],
    sign_y: i16,
    turns: bool,
    change: Change,
    is_title: bool,
    /// They start to be seen the frame after they come.
    subtitle: Option<(Moving, Subtitle)>,
    author: Option<Moving>,
    comes: bool,
}

/// `0x2750`.
fn pose(program: &Program, table: Table, index: u8) -> Result<Pose, DataError> {
    Ok(Moving::of(program, program.at(table), index)?.pose)
}

/// The objects of a picture that go in the screen (`0x297A`).
fn draw(
    program: &Program,
    pose: &Pose,
    at: (i16, i16),
    height: i32,
) -> Result<Vec<Object>, DataError> {
    let (x, y) = (at.0.wrapping_add(0x40), at.1.wrapping_sub(height as i16).wrapping_add(0x60));
    if x as u16 > 0x280 || y as u16 > 0x280 {
        return Ok(Vec::new());
    }
    let place = Placement::screen(at, (0, height as i16));
    Ok(Sprite::read(program, pose.sprite)?.compose(pose, &place))
}

/// Here the layer that usually is behind is in front of the other one.
fn colors(program: &Program) -> Result<Colors, DataError> {
    let mut colors = Colors::new(program, COLORS)?;
    core::mem::swap(&mut colors.portraits, &mut colors.back);
    Ok(colors)
}

impl Story {
    pub const MUSIC: u16 = 0x16;

    pub fn new(program: &Program, rng: &mut Rng) -> Result<Self, DataError> {
        let colors = colors(program)?;
        let fighter = |index| pose(program, FIGHTERS, index);
        let way = program.at(WAYS) + u32::from(rng.next() & 0xF);
        Ok(Self {
            lit: colors.clone(),
            colors,
            near: stage::whole(program, COLORS, 1)?,
            far: stage::whole(program, COLORS, 2)?,
            phase: Phase::Fight,
            height: FAR.1,
            crowd: Moving::new(program, program.at(CROWD))?,
            fighters: (0..DROPS.0).map(fighter).collect::<Result<_, _>>()?,
            blow: (0, BEFORE),
            since: 0,
            drops: Vec::new(),
            sign: [pose(program, LETTERS.0, 0)?, pose(program, LETTERS.0, 1)?],
            sign_y: SIGN_AT.1,
            turns: program.u8(way).ok_or(DataError { address: way })? == 1,
            change: Change::None,
            is_title: false,
            subtitle: None,
            author: None,
            comes: false,
        })
    }

    /// Returns whether it is over.
    pub fn step(&mut self, program: &Program, sounds: &mut Vec<u16>) -> Result<bool, DataError> {
        // The clock of the punch goes on while the view climbs, and nobody looks at it any more.
        let climbs = self.phase == Phase::Fight && self.step_blow(program, sounds)?;
        self.step_drops(program)?;
        self.crowd.step(program)?;
        match &mut self.phase {
            Phase::Fight if climbs => self.phase = Phase::Climbs,
            Phase::Fight => {}
            Phase::Climbs => {
                self.height += 1;
                if self.height == FAR_END {
                    self.phase = Phase::Sign(SIGN);
                }
            }
            Phase::Sign(left) => {
                *left -= 1;
                let level = FULL_LIGHT.saturating_sub(u32::from((SIGN - *left) / FADE_STEP));
                if *left == 0 {
                    self.phase = Phase::Title(TITLE);
                    self.change =
                        if self.turns { Change::Turns(false, 0) } else { Change::Closes(false, 0) };
                    self.sign_y -= 1;
                } else {
                    self.fade(level);
                }
            }
            Phase::Title(left) => {
                *left -= 1;
                let is_over = *left == 0;
                self.step_title(program)?;
                return Ok(is_over);
            }
        }
        Ok(false)
    }

    /// The colors of the building.
    fn fade(&mut self, level: u32) {
        let layers = [
            (&self.lit.portraits, &mut self.colors.portraits),
            (&self.lit.back, &mut self.colors.back),
        ];
        for (lit, shown) in layers {
            for (lit, shown) in lit.iter().flatten().zip(shown.iter_mut().flatten()) {
                *shown = if level == 0 { [0; 3] } else { faded(*lit, level) };
            }
        }
    }

    /// Returns whether the view starts to climb (`0x1D25C`).
    fn step_blow(&mut self, program: &Program, sounds: &mut Vec<u16>) -> Result<bool, DataError> {
        self.since += u16::from(self.blow.0 == 2);
        self.blow.1 -= 1;
        if self.blow.1 > 0 {
            return Ok(false);
        }
        self.blow = match self.blow.0 {
            0 => (1, PUNCH),
            1 => {
                sounds.push(BLOW_SOUND);
                let (index, (x, y)) = DROPS;
                for speed in DROP_SPEEDS {
                    self.drops.push(Drop {
                        moving: Moving::of(program, program.at(FIGHTERS), index)?,
                        at: (i32::from(x) << 16, i32::from(y) << 16),
                        speed,
                    });
                }
                (2, AFTER)
            }
            _ => return Ok(true),
        };
        Ok(false)
    }

    /// `0x1D5B2`.
    fn step_drops(&mut self, program: &Program) -> Result<(), DataError> {
        if self.phase != Phase::Fight {
            self.since = self.since.saturating_add(1);
        }
        if self.since == 0 {
            return Ok(());
        }
        for Drop { moving, at, speed } in &mut self.drops {
            *at = (at.0.wrapping_sub(speed.0), at.1.wrapping_add(speed.1));
            speed.1 -= DROP_WEIGHT;
            moving.step(program)?;
        }
        // They would come back much later.
        self.drops.retain(|drop| drop.at.1 >> 16 > 0);
        Ok(())
    }

    /// `0x114BC` and `0x1156C`.
    fn step_title(&mut self, program: &Program) -> Result<(), DataError> {
        if core::mem::take(&mut self.comes) {
            let x = i32::from(SUBTITLE.1.0) << 16;
            let start = Subtitle { distance: SUBTITLE_FAR, x, is_left: false };
            self.subtitle = Some((Moving::new(program, program.at(SUBTITLE.0))?, start));
        }
        self.sign_y = (self.sign_y - 1).max(TITLE_Y);
        self.change = match self.change {
            Change::None => Change::None,
            Change::Turns(again, angle) => match (again, angle + TURN) {
                (true, WHOLE_TURN) => Change::None,
                (false, WHOLE_TURN) => {
                    (self.comes, self.is_title) = (true, true);
                    Change::Turns(true, 0)
                }
                (again, angle) => Change::Turns(again, angle),
            },
            Change::Closes(true, -1) => Change::None,
            Change::Closes(true, size) => Change::Closes(true, size + 1),
            Change::Closes(false, size) if size - 1 == CLOSED => {
                (self.comes, self.is_title) = (true, true);
                Change::Closes(true, CLOSED)
            }
            Change::Closes(false, size) => Change::Closes(false, size - 1),
        };
        let Some((_, subtitle)) = &mut self.subtitle else { return Ok(()) };
        if self.author.is_some() {
            return Ok(());
        }
        subtitle.x = subtitle.x & 0xFFFF | i32::from(SUBTITLE.1.0) << 16;
        subtitle.distance -= SUBTITLE_SPEED;
        if subtitle.distance < 0 {
            self.author = Some(Moving::of(program, program.at(AUTHOR.0), 0)?);
            return Ok(());
        }
        subtitle.is_left = !subtitle.is_left;
        let way = if subtitle.is_left { -subtitle.distance } else { subtitle.distance };
        subtitle.x += way;
        Ok(())
    }

    pub fn canvas(&self, program: &Program) -> Result<Canvas<'_>, DataError> {
        let mut canvas = Canvas::new(&self.colors);
        canvas.is_mirrored = true;
        let is_title = matches!(self.phase, Phase::Title(_));
        if !is_title {
            let near = NEAR.1 + (self.height - FAR.1) / 2;
            canvas.middle = Some((&self.far, (FAR.0, TOP - self.height)));
            canvas.back = Some((&self.near, (NEAR.0, TOP - near)));
        }
        if let Some(author) = &self.author {
            canvas.sprite(program, author, AUTHOR.1)?;
        }
        if let Some((moving, Subtitle { x, .. })) = &self.subtitle {
            canvas.sprite(program, moving, ((x >> 16) as i16, SUBTITLE.1.1))?;
        }
        if !is_title {
            self.draw_fight(program, &mut canvas.objects)?;
        }
        self.draw_sign(program, &mut canvas.objects)?;
        if !is_title {
            self.draw_crowd(program, &mut canvas.objects)?;
        }
        Ok(canvas)
    }

    /// Those that are in front of the sign and of the people.
    fn draw_fight(&self, program: &Program, objects: &mut Vec<Object>) -> Result<(), DataError> {
        let mut put = |pose: &Pose, at| {
            objects.extend(draw(program, pose, at, self.height)?);
            Ok::<_, DataError>(())
        };
        for Drop { moving, at, .. } in &self.drops {
            put(&moving.pose, ((at.0 >> 16) as i16, (at.1 >> 16) as i16))?;
        }
        let (part, clock) = self.blow;
        // They breathe.
        let up = |bit: u8| if part == 0 { i16::from(clock & bit) * 2 / i16::from(bit) } else { 0 };
        let mut fighter = |(index, (x, y)): (u8, (i16, i16)), up: i16| {
            put(&self.fighters[usize::from(index)], (x, y | up))
        };
        match part {
            0 => fighter(LEFT, up(0x20))?,
            1 => {}
            _ => fighter(self.thrown(THROWN), 0)?,
        }
        fighter(RIGHT[part], up(0x10))?;
        if part == 2 {
            // The first one has left when the time ends, and the other one goes on.
            if self.since <= u16::from(BLOW_TIME) {
                fighter(BLOW, 0)?;
            }
            fighter(self.thrown(THROWN_ARM), 0)?;
        }
        Ok(())
    }

    /// Where something that leaves is (`0x1D3E0`).
    fn thrown(&self, (index, (x, y)): (u8, (i16, i16))) -> (u8, (i16, i16)) {
        let far = self.since.saturating_sub(BLOW_TIME.into()) as i16;
        (index, (x - 2 * far, y - far))
    }

    fn draw_crowd(&self, program: &Program, objects: &mut Vec<Object>) -> Result<(), DataError> {
        for at in CROWD_AT {
            objects.extend(draw(program, &self.crowd.pose, at, self.height)?);
        }
        Ok(())
    }

    fn draw_sign(&self, program: &Program, objects: &mut Vec<Object>) -> Result<(), DataError> {
        let pose = &self.sign[usize::from(self.is_title)];
        let at = (SIGN_AT.0, self.sign_y);
        let (angle, spread) = match self.change {
            Change::None => {
                objects.extend(draw(program, pose, at, self.height)?);
                return Ok(());
            }
            Change::Turns(_, angle) => (angle, 0),
            Change::Closes(_, size) => (0, size),
        };
        let sprite = Sprite::read(program, pose.sprite)?;
        let mut place = Placement::screen(at, (0, self.height as i16));
        place.x = place.x.wrapping_sub_signed(sprite.offset.0);
        place.y = place.y.wrapping_add_signed(sprite.offset.1);
        objects.extend(sprite.compose_turned(program, &place, (angle, spread))?);
        Ok(())
    }
}

/// How long the best scores are seen.
const RANKING: u16 = 0xB4;
const RANKING_TITLE: u32 = 0xF;
/// Where the two layers are.
const ROOF: (i32, i32) = (0x200, TOP - 0x700);
/// The points and the names are in these columns, and each row is this much lower than the last one.
const POINTS_X: u16 = 0x8C;
const NAME_X: u16 = 0x100;
const FIRST_Y: u16 = 0xC0;
const ROW: u16 = 0x20;
const LETTER: u16 = 12;
const FONT: u16 = 0x8080;
const DIGITS: u16 = 0x80B0;
const POINTS: usize = 7;
/// Where the points start in the list, with room for each row.
const ROWS_FROM: usize = 0x24;

/// The best scores.
pub(crate) struct Best {
    colors: Colors,
    near: TileLayer,
    far: TileLayer,
    ranking: Ranking,
    left: u16,
}

impl Best {
    pub const MUSIC: u16 = 0x14;

    pub fn new(program: &Program, ranking: Ranking) -> Result<Self, DataError> {
        Ok(Self {
            colors: colors(program)?,
            near: stage::whole(program, COLORS, 1)?,
            far: stage::whole(program, COLORS, 2)?,
            ranking,
            left: RANKING,
        })
    }

    /// Returns whether it is over.
    pub fn step(&mut self) -> bool {
        self.left = self.left.saturating_sub(1);
        self.left == 0
    }

    pub fn canvas(&self, program: &Program) -> Result<Canvas<'_>, DataError> {
        let mut canvas = Canvas::new(&self.colors);
        canvas.is_mirrored = true;
        canvas.middle = Some((&self.far, ROOF));
        canvas.back = Some((&self.near, ROOF));
        self.write(program, &mut canvas.board)?;
        Ok(canvas)
    }

    /// `0x5C4E`.
    fn write(&self, program: &Program, board: &mut Board) -> Result<(), DataError> {
        board.medium_text(program, RANKING_TITLE)?;
        for (row, entry) in self.ranking.entries().iter().enumerate() {
            let y = FIRST_Y - ROW * row as u16;
            let place = ROWS_FROM + row * (POINTS + entry.name.len());
            for digit in 0..POINTS {
                let rest = entry.score / 10_u32.pow((POINTS - 1 - digit) as u32);
                if rest > 0 {
                    let x = POINTS_X + LETTER * digit as u16;
                    board.put(place + digit, (x, y), DIGITS + (rest % 10) as u16, 0);
                }
            }
            for (i, letter) in entry.name.into_iter().enumerate() {
                let x = NAME_X + LETTER * i as u16;
                board.put(place + POINTS + i, (x, y), FONT + u16::from(letter), 0);
            }
        }
        Ok(())
    }
}

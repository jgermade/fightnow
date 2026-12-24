//! What some characters do before the light of their last fight goes out (`0xA966`): somebody comes to see
//! them, while black bands close over the picture.

use super::Moving;
use crate::{
    DataError,
    fight::{Fight, Fighter},
    palette::{self, Rgb},
    rom::{Program, Table},
    sprite::{Drawn, Placement, Sprite},
    video::{SCREEN, WIDE_SCREEN},
};
use alloc::vec::Vec;
use core::ops::Range;

/// The black bands: the frames when the lower one and the upper one start, and the lines that they leave.
/// They grow this much in each frame.
#[derive(Debug, Clone)]
struct Bands {
    lower: u32,
    upper: u32,
    open: Range<usize>,
    /// The first frame when something can be said.
    said: u32,
    /// Lines in each frame.
    speed: usize,
}
const WIDE_BANDS: Bands = Bands { lower: 2, upper: 4, open: 32..176, said: 14, speed: 8 };
const NARROW_BANDS: Bands = Bands { lower: 4, upper: 4, open: 64..160, said: 16, speed: 8 };
/// Those of *Super Street Fighter II*.
const SUPER_WIDE_BANDS: Bands = Bands { lower: 5, upper: 5, open: 64..176, said: 30, speed: 2 };
const SUPER_NARROW_BANDS: Bands = Bands { lower: 5, upper: 5, open: 64..160, said: 38, speed: 2 };
/// How long before that they do something.
const AHEAD: u32 = 2;

/// Offsets in the tables of the actions, in bytes, and that of Blanka.
/// Frames from the last words until the light goes out.
const WAIT: u32 = 2;

const WALK: u16 = 0;
const KEN_WAITS: u16 = 0x56;
const BLANKA_ACTIONS: Table = Table(0x6_C5AA);
const BLANKA_MEETS: u32 = 0x4C;
const BLANKA_TURNS: u32 = 0x5E;
/// The one that Guile holds is not drawn as a player.
const GUILE_HOLDS: Table = Table(0x6_4E44);
const HELD: Table = Table(0x1_C8B0);
const HELD_STANDING: Table = Table(0x1_C8E8);
const HANDSHAKE: Table = Table(0x2_ED38);
/// The distances where they stop: Blanka, Ken and Guile.
/// What they do in *Super Street Fighter II*.
const SUPER_KEN_WAITS: u16 = 0x54;
const SUPER_BLANKA_MEETS: u16 = 0x54;
const SUPER_BLANKA_TURNS: u16 = 0x0C;
const SUPER_GUILE_HOLDS: u16 = 0x58;
const BLANKA_NEAR: i16 = 0x50;
const KEN_NEAR: i16 = 0x30;
const GUILE_NEAR: i16 = 0x20;
/// Pixels, and 65536ths of a pixel, that they walk in each frame.
const KEN_SPEED: i16 = 2;
const GUILE_SPEED: i32 = 0x3_6000;

/// Frames until the visitors come, and until the last ones are seen.
const ZANGIEF_START: u32 = 46;
const ZANGIEF_END: u32 = 304;
/// The visitors come from out of the screen, or from the other side if the player is there.
const FROM_LEFT: i16 = -0x20;
const FROM_RIGHT: i16 = 0x1A0;

/// The helicopter: how far it is from Zangief, unless he is so much to the right, and how it moves.
const HELICOPTER: Table = Table(0x1_CC16);
const HELICOPTER_AT: (i16, i16) = (0x80, 0xF0);
const HELICOPTER_SIDE: i16 = 0x90;
const HELICOPTER_LOW: i16 = 0x70;
const HELICOPTER_SPEED: i16 = 2;
const SHAKE: (u8, i16) = (10, 2);
const SHAKES: u8 = 6;
/// Its palettes, and where they go.
const HELICOPTER_COLORS: [(usize, Table); 2] = [(27, Table(0x1_CB60)), (28, Table(0x1_CB80))];
/// Who comes in it: how far over it, and how they jump twice.
const PRESIDENT: Table = Table(0x1_D114);
const PRESIDENT_OVER: i16 = 0x10;
const PRESIDENT_FLOOR: i16 = 0x24;
const JUMP: (i16, i16) = (0x180, 0);
const HOP: (i16, i16) = (0x200, 0x200);
const JUMP_FALL: i16 = 0x48;

/// Somebody who comes hopping.
#[derive(Debug, Clone, Copy)]
struct Walker {
    pose: Table,
    height: i16,
    /// They hop again from this height.
    floor: i16,
    speed: i16,
    slows: i16,
    /// How close they come, when they look to the same side as the player and when they do not.
    near: [i16; 2],
    /// Where the player is, from the left of the screen, when they come from the right.
    side: i16,
    waits: u8,
    in_front: bool,
    /// Its picture changes as it comes.
    is_animated: bool,
    falls: i16,
}

/// How they hop, in 256ths of a pixel.
/// Those that come later than the rest, and when.
const FAMILY_WAIT: u32 = 0x708;

/// The new ones: Cammy takes M. Bison from the floor, and Hawk does it higher.
#[derive(Debug, Clone, Copy)]
struct Taker {
    near: i16,
    /// The action and its entry.
    takes: (u16, u8),
    /// The other one, if they stand.
    held: Table,
    /// If they are on the floor.
    held_down: Table,
    colors: Option<Table>,
    /// Does not move any more then.
    is_still: bool,
}
const CAMMY: Taker = Taker {
    near: 0x30,
    takes: (0x52, 0),
    held: Table::only_super(0x4_4914),
    held_down: Table::only_super(0x4_48F8),
    colors: None,
    is_still: false,
};
const HAWK: Taker = Taker {
    near: 0x20,
    takes: (0x42, 7),
    held: Table::only_super(0x4_4808),
    held_down: Table::only_super(0x4_4808),
    colors: Some(Table::only_super(0x4_47E8)),
    is_still: true,
};
const TAKER_SPEED: i32 = 0x1_9000;

/// Fei Long speaks with somebody, and goes away in two jumps: their actions and entries, how fast each jump starts,
/// and how much it loses in each frame, in 65536ths of a pixel.
const FEI_LONG_SPEAKS: u16 = 0x4E;
const FEI_LONG_JUMPS: (u16, u8) = (8, 1);
const FEI_LONG_LANDS: u16 = 0xA;
const JUMPS: [((i32, i32), (i32, i32)); 2] =
    [((-0x2_0000, 0x3_A000), (-0x200, 0x2800)), ((0x4_0000, 0x7_4000), (0x500, 0x5000))];
const DIRECTOR: Walker = Walker {
    pose: Table::only_super(0x4_46A8),
    height: 0x30,
    floor: 0x30,
    speed: 0x100,
    slows: 0,
    near: [0x30; 2],
    is_animated: true,
    falls: 0x10,
    ..ELIZA
};
const DIRECTOR_WAITS: Table = Table::only_super(0x4_46DC);
const DIRECTOR_COLORS: Table = Table::only_super(0x4_460A);
/// Frames until the light goes out after what they say.
const FEI_LONG_WAIT: u32 = 0x78;

/// The colors of those that come in *Super Street Fighter II*, and where they go.
const VISITORS_PLACES: [usize; 2] = [29, 30];
const ELIZA_COLORS: Table = Table::only_super(0x4_2688);
const MOTHER_COLORS: Table = Table::only_super(0x4_27E2);
const DAUGHTER_COLORS: Table = Table::only_super(0x4_2954);
const WIFE_COLORS: Table = Table::only_super(0x4_2AD8);
const PRESIDENT_COLORS: Table = Table::only_super(0x4_2E5A);

const HOPS: i16 = 0x80;
const FALLS: i16 = 0xC;
const ELIZA: Walker = Walker {
    pose: Table(0x1_C48A),
    height: 0x40,
    floor: 0x3F,
    speed: 0x300,
    slows: 0x25,
    near: [KEN_NEAR - 1; 2],
    side: 0xC0,
    waits: 0,
    in_front: true,
    is_animated: false,
    falls: FALLS,
};
const MOTHER: Walker = Walker {
    pose: Table(0x1_C5B6),
    height: 0x30,
    floor: 0x30,
    near: [0x40; 2],
    in_front: false,
    ..ELIZA
};
const DAUGHTER: Walker = Walker {
    pose: Table(0x1_C6EE),
    height: 0x38,
    floor: 0x38,
    speed: 0x2C0,
    slows: 0x20,
    near: [0x30, 0x78],
    side: 0x90,
    waits: 0,
    in_front: false,
    ..ELIZA
};
const WIFE: Walker =
    Walker { pose: Table(0x1_C810), speed: 0x290, near: [0x58, 0xA0], waits: 0x3C, ..DAUGHTER };

#[derive(Debug, Clone, Copy)]
enum Role {
    Walks(Walker),
    /// They have come, or they are held.
    Stays,
    /// They have come, but they go on moving.
    Goes,
    /// The helicopter comes down, and then it shakes for these times.
    Lands,
    Shakes(u8),
    /// The one who is in it, who jumps to the floor and then to Zangief.
    Rides,
    Jumps,
    Hops,
}

/// Somebody who is not in the fight.
struct Visitor {
    role: Role,
    /// Position and speed, in 256ths of a pixel.
    at: (i32, i32),
    speed: (i16, i16),
    faces_right: bool,
    look: Moving,
    timer: u8,
    /// Frames since they are there. They are not seen in the first one.
    age: u32,
    in_front: bool,
    palette: Option<u16>,
}

impl Visitor {
    fn new(
        program: &Program,
        role: Role,
        pose: u32,
        (x, y): (i16, i16),
        faces_right: bool,
    ) -> Result<Self, DataError> {
        Ok(Self {
            role,
            at: (i32::from(x) << 8, i32::from(y) << 8),
            speed: (0, 0),
            faces_right,
            look: Moving::new(program, pose)?,
            timer: 0,
            age: 0,
            in_front: false,
            palette: None,
        })
    }

    fn walker(
        program: &Program,
        walker: Walker,
        camera: i16,
        player: &Fighter,
    ) -> Result<Self, DataError> {
        // The comparison has no sign.
        let faces_right = (player.pixel_x() - camera) as u16 > walker.side as u16;
        Self::walks(program, walker, camera, faces_right)
    }

    fn walks(
        program: &Program,
        walker: Walker,
        camera: i16,
        faces_right: bool,
    ) -> Result<Self, DataError> {
        let x = camera + if faces_right { FROM_LEFT } else { FROM_RIGHT };
        let mut one = Self::new(
            program,
            Role::Walks(walker),
            program.at(walker.pose),
            (x, walker.height),
            faces_right,
        )?;
        one.speed = (one.forward(walker.speed), HOPS);
        one.timer = walker.waits;
        one.in_front = walker.in_front;
        Ok(one)
    }

    fn x(&self) -> i16 {
        (self.at.0 >> 8) as i16
    }

    fn y(&self) -> i16 {
        (self.at.1 >> 8) as i16
    }

    fn set_y(&mut self, y: i16) {
        // The fraction stays.
        self.at.1 = i32::from(y) << 8 | self.at.1 & 0xFF;
    }

    fn forward(&self, value: i16) -> i16 {
        if self.faces_right { value } else { -value }
    }

    /// `0x27DC`.
    fn fly(&mut self, slows: i16, falls: i16) {
        self.speed.0 -= self.forward(slows);
        self.speed.1 -= falls;
        self.at.0 += i32::from(self.speed.0);
        self.at.1 += i32::from(self.speed.1);
    }

    fn step(&mut self, program: &Program, player: &Fighter) -> Result<(), DataError> {
        self.age += 1;
        if self.age == 1 {
            return Ok(());
        }
        match self.role {
            Role::Stays => {}
            Role::Goes => self.look.step(program)?,
            Role::Walks(_) if self.timer > 0 => self.timer -= 1,
            Role::Walks(walker) => {
                let is_opposite = self.faces_right != player.faces_right;
                let near = walker.near[usize::from(is_opposite)];
                if walker.is_animated {
                    self.look.step(program)?;
                }
                if (self.x() - player.pixel_x()).abs() <= near {
                    self.role = if walker.is_animated { Role::Goes } else { Role::Stays };
                    self.set_y(walker.height);
                } else {
                    // Each hop starts as the first one.
                    if self.y() <= walker.floor {
                        self.speed = (self.forward(walker.speed), HOPS);
                    }
                    self.fly(walker.slows, walker.falls);
                }
            }
            Role::Lands if self.y() > HELICOPTER_LOW => {
                self.at.1 -= i32::from(HELICOPTER_SPEED) << 8;
            }
            Role::Lands => (self.role, self.timer) = (Role::Shakes(SHAKES), SHAKE.0),
            Role::Shakes(left) => {
                self.timer -= 1;
                if self.timer == 0 {
                    self.timer = SHAKE.0;
                    self.set_y(self.y() ^ SHAKE.1);
                    self.role = Role::Shakes(left.saturating_sub(1));
                }
            }
            Role::Rides => {}
            Role::Jumps if self.y() >= PRESIDENT_FLOOR => self.fly(0, JUMP_FALL),
            Role::Jumps => {
                self.role = Role::Hops;
                self.set_y(PRESIDENT_FLOOR);
                self.speed = (self.forward(HOP.0), HOP.1);
                self.timer = SHAKE.0;
                self.fly(0, JUMP_FALL);
            }
            Role::Hops if self.timer > 0 => self.timer -= 1,
            Role::Hops if self.y() >= PRESIDENT_FLOOR => self.fly(0, JUMP_FALL),
            Role::Hops => {
                self.role = Role::Stays;
                self.set_y(PRESIDENT_FLOOR);
                self.look.step(program)?;
            }
        }
        Ok(())
    }

    fn draw(&self, program: &Program, camera: (i16, i16), wide: bool) -> Result<Drawn, DataError> {
        let mut x = self.x();
        if wide && let Role::Walks(_) | Role::Stays | Role::Goes = self.role {
            // They come from farther, so that they are not seen to appear.
            let margin = (WIDE_SCREEN.0 - SCREEN.0) as i16 / 2;
            x -= self.forward((margin - self.age.min(0x100) as i16).max(0));
        }
        let placement = Placement {
            flip: self.faces_right.into(),
            palette: self.palette,
            wide,
            ..Placement::screen((x, self.y()), camera)
        };
        Ok(Sprite::read(program, self.look.pose.sprite)?.draw(&self.look.pose, &placement))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Starts,
    /// Ken ends his pose, and then he walks.
    Waits,
    Walks,
    /// Fei Long jumps, and lands.
    Jumps,
    Lands,
    Done,
}

/// The end of the last fight.
pub(crate) struct Prologue {
    character: u8,
    is_super: bool,
    act: Act,
    time: u32,
    visitors: Vec<Visitor>,
    /// Frames since Guile has the other one.
    after: u32,
    /// Something has been said.
    is_said: bool,
    /// Who jumps: which of the jumps, their speed, and the height of the floor.
    jump: usize,
    speed: (i32, i32),
    floor: i32,
    /// The colors of the other one.
    palette: Option<u16>,
}

impl Prologue {
    /// The characters that have one.
    pub fn new(program: &Program, character: u8) -> Option<Self> {
        let is_new = program.is_super() && matches!(character, 12..=14);
        (is_new || matches!(character, 2 | 3 | 4 | 6)).then(|| Self {
            character,
            is_super: program.is_super(),
            act: Act::Starts,
            time: 0,
            visitors: Vec::new(),
            after: 0,
            is_said: false,
            jump: 0,
            speed: (0, 0),
            floor: 0,
            palette: None,
        })
    }

    fn bands(&self) -> Option<Bands> {
        let (wide, narrow) = if self.is_super {
            (SUPER_WIDE_BANDS, SUPER_NARROW_BANDS)
        } else {
            (WIDE_BANDS, NARROW_BANDS)
        };
        match self.character {
            2 | 3 | 12..=14 => Some(wide),
            4 => Some(narrow),
            _ => None,
        }
    }

    /// The frame when they start to do something.
    fn start(&self) -> u32 {
        self.bands().map_or(0, |bands| bands.said - AHEAD)
    }

    /// The lines of the screen without a black band.
    pub fn open(&self) -> Range<usize> {
        let Some(bands) = self.bands() else { return 0..SCREEN.1 };
        let grown = |first| (self.time + 1).saturating_sub(first) as usize * bands.speed;
        let bottom = SCREEN.1.saturating_sub(grown(bands.lower)).max(bands.open.end);
        grown(bands.upper).min(bands.open.start)..bottom
    }

    /// The bands are closed, and somebody can speak.
    pub fn is_closed(&self) -> bool {
        self.bands().is_some_and(|bands| self.time >= bands.said)
    }

    /// What has to be said has been said. Returns the frames until the light goes out.
    pub fn is_heard(&mut self) -> u32 {
        self.is_said = true;
        if self.character == 14 { FEI_LONG_WAIT } else { WAIT }
    }

    /// The one that does not speak has this time.
    pub fn is_over(&self) -> bool {
        self.bands().is_none() && self.time >= ZANGIEF_END
    }

    /// Those that are in front of the players, and those behind them.
    pub fn visitors(
        &self,
        program: &Program,
        camera: (i16, i16),
        wide: bool,
    ) -> Result<[Vec<Drawn>; 2], DataError> {
        let mut lists = [Vec::new(), Vec::new()];
        for one in self.visitors.iter().filter(|one| one.age > 0) {
            lists[usize::from(!one.in_front)].push(one.draw(program, camera, wide)?);
        }
        Ok(lists)
    }

    pub fn step(
        &mut self,
        program: &Program,
        fight: &mut Fight,
        colors: &mut [[Rgb; 16]],
    ) -> Result<(), DataError> {
        self.time += 1;
        let camera = fight.camera.x;
        let alone = fight.lone_player();
        if program.is_super() {
            self.palette = fight.other_palettes(program)[1 - alone];
        }
        let [one, two] = &mut fight.fighters;
        let (player, rival) = if alone == 1 { (two, one) } else { (one, two) };
        rival.advance_pose(program)?;
        match self.character {
            2 => self.blanka(program, camera, player)?,
            12 => self.take(program, CAMMY, player, rival, colors)?,
            13 => self.take(program, HAWK, player, rival, colors)?,
            14 => self.fei_long(program, camera, player)?,
            3 => self.guile(program, camera, player, rival)?,
            4 => self.ken(program, camera, player)?,
            _ => self.zangief(program, camera, player, colors)?,
        }
        if program.is_super() && !self.visitors.is_empty() {
            self.dress(program, colors)?;
        }
        let mut hangs = None;
        // It is seen in the next frame that the helicopter has ended.
        let jumps = self.visitors.iter().any(|one| matches!(one.role, Role::Shakes(0)));
        for one in &mut self.visitors {
            one.step(program, player)?;
            if let Role::Lands | Role::Shakes(_) = one.role {
                hangs = Some(one.y());
            }
        }
        // The one in the helicopter goes with it, and jumps after it has shaken.
        if let Some(height) = hangs {
            for one in self.visitors.iter_mut().filter(|one| matches!(one.role, Role::Rides)) {
                if jumps {
                    one.role = Role::Jumps;
                    one.speed = (one.forward(JUMP.0), JUMP.1);
                    one.look.step(program)?;
                } else {
                    one.set_y(height + PRESIDENT_OVER);
                }
            }
        }
        Ok(())
    }

    /// Those that come have their own colors.
    fn dress(&self, program: &Program, colors: &mut [[Rgb; 16]]) -> Result<(), DataError> {
        let own = match self.character {
            2 => [None, Some(MOTHER_COLORS)],
            3 => [Some(WIFE_COLORS), Some(DAUGHTER_COLORS)],
            4 => [None, Some(ELIZA_COLORS)],
            6 => [Some(PRESIDENT_COLORS), None],
            13 => [HAWK.colors, None],
            14 => [Some(DIRECTOR_COLORS), None],
            _ => [None; 2],
        };
        for (place, table) in VISITORS_PLACES.into_iter().zip(own) {
            if let Some(table) = table {
                colors[place] = palette::read(program, program.at(table))?;
            }
        }
        Ok(())
    }

    /// Cammy and T. Hawk go to the other one and take them (`0x7EE5C` in *Super Street Fighter II*).
    fn take(
        &mut self,
        program: &Program,
        taker: Taker,
        player: &mut Fighter,
        rival: &mut Fighter,
        colors: &mut [[Rgb; 16]],
    ) -> Result<(), DataError> {
        match self.act {
            Act::Starts if self.time == self.start() => {
                player.faces_right = player.pixel_x() < rival.pixel_x();
                self.act = Act::Walks;
                return player.show_entry(program, WALK, 0).map(drop);
            }
            Act::Walks => {
                player.x += if player.faces_right { TAKER_SPEED } else { -TAKER_SPEED };
                if (player.pixel_x() - rival.pixel_x()).abs() <= taker.near {
                    self.act = Act::Done;
                    let held = if rival.health < 0 { taker.held_down } else { taker.held };
                    let at = (player.pixel_x(), player.pixel_y());
                    let pose = program.at(held);
                    let mut one =
                        Visitor::new(program, Role::Stays, pose, at, !player.faces_right)?;
                    one.palette = self.palette;
                    rival.absent = true;
                    self.visitors.push(one);
                    self.dress(program, colors)?;
                    return player.show_entry(program, taker.takes.0, taker.takes.1).map(drop);
                }
            }
            Act::Done if taker.is_still => return Ok(()),
            _ => {}
        }
        player.advance_pose(program)
    }

    /// Fei Long says no to who comes (`0x810B6` in *Super Street Fighter II*).
    fn fei_long(
        &mut self,
        program: &Program,
        camera: i16,
        player: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.act {
            Act::Starts if self.time == self.start() => {
                player.faces_right = player.pixel_x() <= camera + DIRECTOR.side;
                let one = Visitor::walks(program, DIRECTOR, camera, !player.faces_right)?;
                self.visitors.push(one);
                self.act = Act::Waits;
                self.floor = player.y;
                return player.show_entry(program, FEI_LONG_SPEAKS, 0).map(drop);
            }
            Act::Waits if self.is_said => {
                self.act = Act::Jumps;
                self.speed = JUMPS[0].0;
                if let Some(one) = self.visitors.first_mut() {
                    one.role = Role::Stays;
                    one.look = Moving::new(program, program.at(DIRECTOR_WAITS))?;
                }
                let (action, entry) = FEI_LONG_JUMPS;
                return player.show_entry(program, action, entry).map(drop);
            }
            Act::Jumps => {
                let (slows, falls) = JUMPS[self.jump].1;
                self.speed = (self.speed.0 - slows, self.speed.1 - falls);
                player.x += if player.faces_right { self.speed.0 } else { -self.speed.0 };
                player.y += self.speed.1;
                if self.speed.1 < 0 && player.y < self.floor {
                    player.y = self.floor;
                    self.act = if self.jump == 0 { Act::Lands } else { Act::Done };
                    return player.show_entry(program, FEI_LONG_LANDS, 0).map(drop);
                }
            }
            Act::Lands => {
                player.advance_pose(program)?;
                if player.animation_ended() {
                    self.act = Act::Jumps;
                    self.jump = 1;
                    self.speed = JUMPS[1].0;
                    player.faces_right = !player.faces_right;
                    let (action, entry) = FEI_LONG_JUMPS;
                    player.show_entry(program, action, entry)?;
                }
                return Ok(());
            }
            _ => {}
        }
        player.advance_pose(program)
    }

    fn blanka(
        &mut self,
        program: &Program,
        camera: i16,
        player: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.time == self.start() {
            self.visitors.push(Visitor::walker(program, MOTHER, camera, player)?);
            self.act = Act::Waits;
        } else if self.act == Act::Waits
            && player.animation_ended()
            && let Some(one) = self.visitors.first()
            && (one.x() - player.pixel_x()).abs() <= BLANKA_NEAR
        {
            self.act = Act::Done;
            if program.is_super() {
                let same = player.faces_right == one.faces_right;
                player.faces_right ^= same;
                let action = if same { SUPER_BLANKA_TURNS } else { SUPER_BLANKA_MEETS };
                return player.show_entry(program, action, 0).map(drop);
            }
            let offset = if player.faces_right == one.faces_right {
                player.faces_right = !player.faces_right;
                BLANKA_TURNS
            } else {
                BLANKA_MEETS
            };
            let address = program.at(BLANKA_ACTIONS) + offset;
            let entry = program.i16(address).ok_or(DataError { address })?;
            return player
                .show_at(program, program.at(BLANKA_ACTIONS).wrapping_add_signed(entry.into()));
        }
        player.advance_pose(program)
    }

    fn ken(
        &mut self,
        program: &Program,
        camera: i16,
        player: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.act {
            Act::Starts if self.time == self.start() => {
                self.visitors.push(Visitor::walker(program, ELIZA, camera, player)?);
                player.faces_right = player.pixel_x() - camera <= ELIZA.side;
                self.act = Act::Waits;
                let waits = if program.is_super() { SUPER_KEN_WAITS } else { KEN_WAITS };
                return player.show_entry(program, waits, 0).map(drop);
            }
            Act::Waits if player.animation_ended() => {
                self.act = Act::Walks;
                player.show_entry(program, WALK, 0)?;
            }
            Act::Walks => {
                player.move_pixels(player.towards(KEN_SPEED));
                let distance = self.visitors.first().map_or(0, |one| one.x() - player.pixel_x());
                if (-KEN_NEAR..KEN_NEAR).contains(&distance) {
                    self.act = Act::Done;
                    return Ok(());
                }
            }
            Act::Done => return Ok(()),
            _ => {}
        }
        player.advance_pose(program)
    }

    fn guile(
        &mut self,
        program: &Program,
        camera: i16,
        player: &mut Fighter,
        rival: &mut Fighter,
    ) -> Result<(), DataError> {
        let distance = |player: &Fighter| player.pixel_x() - rival.pixel_x();
        match self.act {
            Act::Starts if self.time == self.start() => {
                player.faces_right = distance(player) < 0;
                self.act = Act::Walks;
                player.show_entry(program, WALK, 0)?;
            }
            Act::Walks => {
                player.x += if player.faces_right { GUILE_SPEED } else { -GUILE_SPEED };
                if (-GUILE_NEAR..=GUILE_NEAR).contains(&distance(player)) {
                    self.act = Act::Done;
                    self.hold(program, player, rival)?;
                    player.y -= 6 << 16;
                    if program.is_super() {
                        return player.show_entry(program, SUPER_GUILE_HOLDS, 0).map(drop);
                    }
                    self.visitors.push(Visitor::walker(program, DAUGHTER, camera, player)?);
                    self.visitors.push(Visitor::walker(program, WIFE, camera, player)?);
                    return player.show_at(program, program.at(GUILE_HOLDS));
                }
            }
            Act::Done if program.is_super() => {
                self.after += 1;
                if self.after == FAMILY_WAIT {
                    self.visitors.push(Visitor::walker(program, DAUGHTER, camera, player)?);
                    self.visitors.push(Visitor::walker(program, WIFE, camera, player)?);
                }
                return Ok(());
            }
            _ => {}
        }
        player.advance_pose(program)
    }

    /// Guile takes the other one from the floor, or as they stand.
    fn hold(
        &mut self,
        program: &Program,
        player: &Fighter,
        rival: &mut Fighter,
    ) -> Result<(), DataError> {
        let (x, y) = (player.pixel_x(), player.pixel_y());
        let (pose, at, faces_right) = if rival.health < 0 {
            let beside = if player.faces_right { 0x3D } else { -0x3D };
            (program.at(HELD), (x + beside, y + 0x16), player.faces_right)
        } else {
            (program.at(HELD_STANDING), (x, y - 0xC), !player.faces_right)
        };
        rival.absent = true;
        let one = Visitor::new(program, Role::Stays, pose, at, faces_right)?;
        self.visitors.push(Visitor { palette: self.palette, ..one });
        Ok(())
    }

    fn zangief(
        &mut self,
        program: &Program,
        camera: i16,
        player: &mut Fighter,
        colors: &mut [[Rgb; 16]],
    ) -> Result<(), DataError> {
        if self.time == ZANGIEF_START {
            let faces_right = (player.pixel_x() - camera) as u16 >= HELICOPTER_SIDE as u16;
            let beside = if faces_right { -HELICOPTER_AT.0 } else { HELICOPTER_AT.0 };
            let (x, y) = (player.pixel_x() + beside, HELICOPTER_AT.1);
            // In *Champion Edition* the stage already has them.
            let own = if program.is_champion() { &[][..] } else { &HELICOPTER_COLORS };
            for &(index, address) in own {
                colors[index] = palette::read(program, program.at(address))?;
            }
            let mut president = Visitor::new(
                program,
                Role::Rides,
                program.at(PRESIDENT),
                (x, y + PRESIDENT_OVER),
                faces_right,
            )?;
            president.in_front = true;
            let helicopter =
                Visitor::new(program, Role::Lands, program.at(HELICOPTER), (x, y), faces_right)?;
            self.visitors.extend([president, helicopter]);
        }
        let president = self.visitors.first().filter(|one| matches!(one.role, Role::Hops));
        match president {
            Some(one) if self.act == Act::Starts => {
                self.act = Act::Done;
                player.faces_right = !one.faces_right;
                player.show_at(program, program.at(HANDSHAKE))
            }
            _ if self.act == Act::Done => player.advance_pose(program),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::{BISON, Character, GUILE, KEN, ZANGIEF},
        palette::SPRITE_PALETTES,
        rng::Rng,
    };
    use alloc::vec;

    /// Where the players and the camera are, as in a run of the original.
    fn start(one: Character, [left, right]: [i16; 2], camera: i16) -> (Prologue, Fight) {
        let mut fight = Fight::new([one, BISON], 8, Rng::POWER_ON);
        fight.camera.x = camera;
        fight.fighters[0].x = i32::from(left) << 16;
        fight.fighters[1].x = i32::from(right) << 16;
        fight.fighters[1].health = -1;
        (Prologue::new(&Program::new(Vec::new()), one.index).unwrap(), fight)
    }

    fn run(prologue: &mut Prologue, fight: &mut Fight, until: u32) {
        let program = Program::new(vec![0; 0x8_0000]);
        let mut colors = [[[0; 3]; 16]; SPRITE_PALETTES];
        while prologue.time < until {
            prologue.step(&program, fight, &mut colors).unwrap();
        }
    }

    #[test]
    fn eliza_hops_until_they_meet() {
        let (mut prologue, mut fight) = start(KEN, [666, 950], 616);
        run(&mut prologue, &mut fight, 14);
        assert_eq!(prologue.visitors[0].at, (1032 << 8, 64 << 8));
        // What was in that place of the memory left it a fraction.
        prologue.visitors[0].at.1 += 0x70;
        run(&mut prologue, &mut fight, 38);
        assert_eq!(prologue.visitors[0].at, (997 << 8, 64 << 8 | 0x70));
        run(&mut prologue, &mut fight, 122);
        assert_eq!(prologue.visitors[0].at, (871 << 8 | 0x2D, 65 << 8 | 0x84));
        assert!(fight.fighters[0].faces_right && !prologue.visitors[0].faces_right);
    }

    #[test]
    fn guile_takes_bison_and_his_family_comes() {
        let (mut prologue, mut fight) = start(GUILE, [587, 348], 275);
        fight.fighters[0].x += 0xE000;
        run(&mut prologue, &mut fight, 73);
        assert_eq!((fight.fighters[0].pixel_x(), prologue.visitors.len()), (382, 0));
        run(&mut prologue, &mut fight, 88);
        assert_eq!((fight.fighters[0].pixel_x(), fight.fighters[0].pixel_y()), (378, 34));
        assert!(fight.fighters[1].absent);
        let at = |prologue: &Prologue, i: usize| prologue.visitors[i].at;
        assert_eq!(at(&prologue, 0), (317 << 8, 62 << 8));
        assert_eq!(at(&prologue, 1), (662 << 8 | 0x80, 59 << 8 | 0x40));
        assert_eq!(at(&prologue, 2), (691 << 8, 56 << 8));
        run(&mut prologue, &mut fight, 256);
        assert_eq!(at(&prologue, 1), (427 << 8 | 0xC0, 58 << 8 | 0x08));
        assert_eq!(at(&prologue, 2), (536 << 8 | 0x80, 57 << 8 | 0xB4));
        run(&mut prologue, &mut fight, 400);
        assert_eq!(at(&prologue, 2), (466 << 8 | 0x60, 56 << 8 | 0x1C));
    }

    #[test]
    fn the_president_jumps_from_the_helicopter() {
        let (mut prologue, mut fight) = start(ZANGIEF, [511, 747], 434);
        let at = |prologue: &Prologue| [prologue.visitors[0].at, prologue.visitors[1].at];
        run(&mut prologue, &mut fight, 46);
        assert_eq!(at(&prologue), [(639 << 8, 256 << 8), (639 << 8, 240 << 8)]);
        run(&mut prologue, &mut fight, 59);
        assert_eq!(at(&prologue), [(639 << 8, 230 << 8), (639 << 8, 214 << 8)]);
        run(&mut prologue, &mut fight, 151);
        assert_eq!(at(&prologue), [(639 << 8, 128 << 8), (639 << 8, 112 << 8)]);
        run(&mut prologue, &mut fight, 181);
        assert_eq!(at(&prologue)[0], (625 << 8 | 0x80, 115 << 8 | 0x58));
        run(&mut prologue, &mut fight, 197);
        assert_eq!(at(&prologue)[0], (601 << 8 | 0x80, 36 << 8 | 0x98));
        run(&mut prologue, &mut fight, 216);
        assert_eq!(at(&prologue)[0], (584 << 8, 42 << 8 | 0x28));
        run(&mut prologue, &mut fight, 300);
        assert_eq!(at(&prologue)[0], (572 << 8, 36 << 8 | 0xC0));
        assert!(!prologue.is_over());
    }

    #[test]
    fn the_bands_close_and_then_somebody_speaks() {
        let (mut prologue, _) = start(KEN, [0, 0], 0);
        let mut seen = |time| {
            prologue.time = time;
            (prologue.open(), prologue.is_closed())
        };
        assert_eq!(seen(3), (0..224, false));
        assert_eq!(seen(4), (8..216, false));
        assert_eq!(seen(10), (56..168, false));
        assert_eq!(seen(16), (64..160, true));
        assert!(Prologue::new(&Program::new(Vec::new()), KEN.index + 1).is_none());
    }

    #[test]
    fn three_of_the_new_ones_meet_somebody_and_only_in_their_game() {
        let of_super = Program::super_game(Vec::new());
        let new = |program: &Program| {
            (12..16).map(|one| Prologue::new(program, one).is_some()).collect::<Vec<_>>()
        };
        assert_eq!(new(&of_super), [true, true, true, false]);
        assert_eq!(new(&Program::new(Vec::new())), [false; 4]);
    }

    #[test]
    fn cammy_moves_beside_bison_and_hawk_holds_him_still() {
        let program = Program::super_game(vec![0; 0x20_0000]);
        for (taker, is_still) in [(CAMMY, false), (HAWK, true)] {
            let (_, mut fight) = start(GUILE, [100, 180], 0);
            let mut prologue = Prologue::new(&program, 12).unwrap();
            let mut colors = [[[0; 3]; 16]; SPRITE_PALETTES];
            let mut take = |prologue: &mut Prologue, fight: &mut Fight| {
                let [player, rival] = &mut fight.fighters;
                prologue.time += 1;
                prologue.take(&program, taker, player, rival, &mut colors).unwrap();
            };
            while prologue.act != Act::Done {
                take(&mut prologue, &mut fight);
            }
            assert!((fight.fighters[0].pixel_x() - 180).abs() <= taker.near);
            assert!(fight.fighters[1].absent);
            assert_eq!(prologue.visitors.len(), 1);
            fight.fighters[0].timer = 9;
            take(&mut prologue, &mut fight);
            assert_eq!(fight.fighters[0].timer == 9, is_still);
        }
    }
}

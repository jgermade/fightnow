//! What each kind of projectile has of its own.

use super::{Class, Flight, Shot, byte, long, word};
use crate::{
    DataError,
    alpha::{
        character::{Motion, Style, Way},
        fight::{
            Action, FLOOR, Player, Players, Random, View,
            effects::{self, Middle},
            hits::Strike,
            knife::Hand,
        },
        sound::Said,
    },
    rom::Memory,
};

/// The usual ones, of *Ryu* and others.
pub(crate) const WAVE: u8 = 0;
/// That of *Ken*.
const KEN: u8 = 1;
/// Those of *Akuma*. The variants are on the floor, down from the air, red, and both super combos.
pub(super) const AKUMA: u8 = 2;
/// That of *Charlie*. While the usual one flies, who presses back guards.
const CHARLIE: u8 = 3;
/// Those of *Chun-Li*. The usual one does not go far, and the other one is around her.
const CHUN_LI: u8 = 4;
const AROUND: u8 = 0x15;
/// That of *Rose*, which she carries for a while, and what she stops others with.
pub(crate) const SPARK: u8 = 9;
pub(crate) const REFLECT: u8 = 0x16;
/// That of *Sagat*, which can be high or low.
pub(crate) const TIGER: u8 = 0xB;
/// The ball of *M. Bison*.
pub(crate) const PSYCHO: u8 = 0xA;
/// Those of *Dan*, which go for less.
pub(crate) const SMALL_WAVE: u8 = 0xC;
/// Those of *Sakura*. The bigger they are, the less they go.
pub(crate) const GROWING: u8 = 0xD;
/// Those of *Dhalsim*: that of style X, and the others. What he breathes and what is around him stay with him.
pub(crate) const FIRE: u8 = 0xF;
pub(crate) const FIRE_X: u8 = 0x1C;
pub(crate) const FLAME: u8 = 0x19;
/// To where its first spark goes.
const FIRST_SPARK: i32 = 0x16;
pub(crate) const INFERNO: u8 = 0x1B;
pub(crate) const SUPER_FLAME: u8 = 0x1E;
/// The palm of *Zangief*, while it can hit.
pub(crate) const PALM: u8 = 0x10;
/// The fist of *Balrog* in his strongest move.
pub(crate) const GLOVE: u8 = 0x1D;
/// What is around the head of *E. Honda* in his strongest headbutt, and touches the other one for him.
pub(crate) const HEAD: u8 = 5;
/// What falls in the strongest move of *Blanka*. The second variant stays on the floor, and anybody can hit it.
pub(crate) const FRUIT: u8 = 0x20;
/// The stone that *Cody* throws. The other variant is his knife.
pub(crate) const STONE: u8 = 0x21;
pub(super) const KNIFE: [u8; 2] = [STONE, 6];
/// His tornado, which stays where it is.
pub(crate) const TORNADO: u8 = 0x24;
/// That of the strongest move of *Juli*, which goes along the floor even while she stops everything.
pub(crate) const BALL: u8 = 6;
/// What the last *M. Bison* becomes, as high as the view, which crosses all of it.
pub(crate) const WHOLE_CRUSHER: u8 = 0x23;
/// The blades of *Rolento*. Those of his super combo go up, and come down on the other one.
pub(crate) const STAFF: u8 = 0xE;
/// What he leaves behind in the other one, and what falls when he provokes.
pub(crate) const GRENADE: u8 = 0x18;
pub(crate) const WHISTLE: u8 = 0x1F;
/// How many times it goes up before it can hit.
const BOUNCES: u8 = 3;
/// Not a projectile, but the shadow of somebody with style V active.
pub(crate) const SHADOW: u8 = 0x22;
/// One of the two that *Rose* has for a while.
pub(crate) const DOUBLE: u8 = 0x17;
/// For how many steps the usual one goes.
const GOES: [u8; 3] = [0x4C, 0x36, 0x20];
const FIRE_SPEEDS: u32 = 0x7_8C62;

/// The part of the fruit that nobody has hit, when it disappears.
pub(super) const LEFT_ALONE: u8 = 5;
/// How the fruit falls.
const FRUIT_FALLS: i32 = -0x4800;

/// One of the speeds of a table, which is in the middle of the program.
fn speed(program: &Memory, table: u32, index: u8) -> Result<i32, DataError> {
    Ok(long(program, Memory::encrypted(table) + 4 * u32::from(index))? as i32)
}

/// Whether the original keeps the part of its end in another place (`$6`).
pub(super) fn ends_as_acts(kind: u8) -> bool {
    kind == CHARLIE
}

/// Whether its animation goes on while it waits after a hit.
pub(super) fn goes_on(kind: u8) -> bool {
    matches!(kind, SMALL_WAVE | GROWING)
}

/// Whether its animation goes on before it moves.
pub(super) fn is_seen_first(kind: u8) -> bool {
    kind == FIRE
}

/// Whether the computer does not count on it since it starts to end. It knows of the others until they are gone.
pub(super) fn is_forgotten_soon(kind: u8) -> bool {
    matches!(
        kind,
        WAVE | KEN
            | CHUN_LI
            | BALL
            | TIGER
            | SMALL_WAVE
            | GROWING
            | STAFF
            | FIRE
            | FIRE_X
            | WHISTLE
            | STONE
            | WHOLE_CRUSHER
            | TORNADO
    )
}

/// Whether its owner cannot throw another one because of it.
pub(super) fn is_counted(kind: u8) -> bool {
    is_forgotten_soon(kind)
        || matches!(kind, AKUMA | CHARLIE | SPARK | PSYCHO | FLAME | SUPER_FLAME)
}

/// Whether there are two of them with style V active. Some are not projectiles, or only of the other styles.
pub(super) fn comes_twice(kind: [u8; 2]) -> bool {
    let is_wave =
        matches!(kind[0], WAVE | KEN | AKUMA | CHARLIE | CHUN_LI | TIGER | SMALL_WAVE | GROWING);
    is_wave || matches!(kind[0], SPARK | PSYCHO | STAFF | FIRE) || kind == [STONE, 0]
}

/// Which boxes each frame of a kind has.
pub(super) fn frames(kind: u8) -> u32 {
    match kind {
        KEN => 0x7_3614,
        AKUMA => 0x7_3BA4,
        CHARLIE => 0x7_4E7C,
        CHUN_LI => 0x7_5208,
        HEAD => 0x7_53B0,
        BALL => 0x7_56D2,
        WHOLE_CRUSHER => 0x7_BE40,
        FRUIT => 0x7_B562,
        AROUND => 0x7_91A2,
        STONE => 0x7_B9A6,
        STAFF => 0x7_8A18,
        GRENADE => 0x7_98A4,
        WHISTLE => 0x7_AE0E,
        TORNADO => 0x7_C0F0,
        SPARK => 0x7_60B2,
        REFLECT => 0x7_9350,
        PSYCHO => 0x7_682A,
        TIGER => 0x7_6B94,
        SMALL_WAVE => 0x7_759E,
        GROWING => 0x7_7DB6,
        FIRE => 0x7_8E3E,
        FIRE_X => 0x7_A074,
        FLAME => 0x7_9A9C,
        INFERNO => 0x7_9F1C,
        PALM => 0x7_9092,
        GLOVE => 0x7_A222,
        SUPER_FLAME => 0x7_A456,
        _ => 0x7_2DC6,
    }
}

impl Shot {
    /// Its place and speeds.
    pub(super) fn start(&mut self, program: &Memory, owner: &mut Player) -> Result<(), DataError> {
        let is_x = owner.character.style == Style::X;
        match self.kind[0] {
            WAVE => {
                self.boxes = 0x7_2DCE;
                self.set_wave_boxes(program)?;
                let number = self.number / 2;
                self.motion.x = self.ahead(speed(program, 0x7_2C92, number)?);
                self.x += self.ahead(0x59) << 16;
                self.y += 0x36 << 16;
                self.show(program, if is_x { number + 0x11 } else { number })
            }
            KEN => {
                let number = self.number / 2;
                self.appear([0x7_361C, 0x7_357E], [0x59, 0x36], program)?;
                self.show(program, number)
            }
            PSYCHO => {
                self.appear([0x7_6832, 0x7_681A], [0x30, 0x46], program)?;
                self.show(program, self.number / 2)
            }
            AKUMA => {
                let number = self.number / 2;
                let from = match self.kind[1] {
                    0 => [0x59, 0x36],
                    2 | 8 => [0x3E, 0x31],
                    _ => [0x59, 0x36],
                };
                self.appear([0x7_3BAC, 0x7_37C0], from, program)?;
                self.motion.y = speed(program, 0x7_37FC, number)?;
                if self.kind[1] == 2 && owner.way == Way::Back {
                    self.motion.x -= self.ahead(1 << 16);
                }
                self.set_akuma_boxes(program)?;
                self.show(program, number)
            }
            CHARLIE => {
                /// How far they appear, for the marks of the frames of who throws them.
                const AWAY: [i32; 5] = [0x44, 0x44, 0x50, 0x7A, 0x75];
                let is_super = self.kind[1] != 0;
                let mark = if is_super { self.animation.frame.mark } else { 0 };
                let away = AWAY[usize::from(mark).min(AWAY.len() - 1)];
                self.appear([0x7_4E84, 0x7_4DCC], [away, 0x44], program)?;
                if is_super {
                    self.motion.x = self.ahead(5 << 16);
                }
                self.show(program, self.number / 2 + if is_super { 3 } else { 0 })
            }
            CHUN_LI => {
                self.appear([0x7_5210, 0x7_5136], [0x58, 0x38], program)?;
                self.go_some_steps(owner);
                self.show(program, self.number / 2)
            }
            AROUND => {
                self.number = 0;
                self.boxes = 0x7_91AA;
                self.show(program, 0)
            }
            SPARK => {
                const STRONG: u8 = 3;
                let speeds = if self.is_strong() { STRONG } else { self.number / 2 };
                self.motion.x = self.ahead(speed(program, 0x7_5B36, speeds)?);
                self.set_spark_boxes(program)?;
                self.carry(owner);
                self.show(program, 2)
            }
            GROWING => {
                self.appear([0x7_7DCA, 0x7_7C48], [0x59, 0x36], program)?;
                if self.kind[1] != 0 {
                    self.set_growing_boxes(program)?;
                }
                self.go_some_steps(owner);
                self.show(program, self.number / 2)
            }
            FIRE => {
                self.appear([0x7_8E46, FIRE_SPEEDS], [0x53, 0x39], program)?;
                self.show(program, 8 + self.number / 2)
            }
            FIRE_X => {
                self.appear([0x7_A07C, 0x7_9FE2], [0x53, 0x39], program)?;
                self.show(program, 0x12 + self.number / 2)
            }
            PALM => {
                self.boxes = 0x7_90A2;
                self.show(program, self.number / 2)
            }
            GLOVE => {
                self.boxes = 0x7_A22E;
                self.show(program, 0)
            }
            HEAD => {
                self.boxes = 0x7_53B8;
                self.show(program, 0)
            }
            BALL => {
                self.set_ball_boxes(program)?;
                self.motion.x = self.ahead(speed(program, 0x7_5406, self.number / 2)?);
                self.x += self.ahead(0x59) << 16;
                self.y = FLOOR | self.y & 0xFFFF;
                let at = [self.x, self.y];
                owner.made.extend(effects::inside_the_ball(
                    owner,
                    self.place[1],
                    at,
                    self.motion.x,
                ));
                self.show(program, 5)
            }
            WHOLE_CRUSHER => {
                self.set_crusher_boxes();
                self.motion.x = self.ahead(0x20 << 16);
                self.motion.more_x = self.ahead(0x1000);
                self.show(program, 4)
            }
            INFERNO => {
                self.boxes = 0x7_9F24;
                self.aim[0] = FIRST_SPARK;
                self.show(program, 0x19 + self.number / 2)
            }
            FLAME => {
                self.boxes = 0x7_9AB0;
                self.stay_ahead(owner);
                self.show(program, self.number / 2)
            }
            SUPER_FLAME => {
                self.set_flame_boxes(program)?;
                self.stay_ahead(owner);
                self.show(program, self.number / 2 + if self.kind[1] == 0 { 0x15 } else { 0x1C })
            }
            SMALL_WAVE => {
                self.boxes = 0x7_75A6;
                self.motion.x = self.ahead(3 << 16);
                self.x += self.ahead(0x5A) << 16;
                self.y += 0x44 << 16;
                if self.kind[1] != 0 {
                    self.set_small_boxes(program)?;
                }
                self.go_some_steps(owner);
                self.show(program, self.number / 2)
            }
            STONE => {
                const SPEEDS: u32 = 0x7_B7CC;
                let index = self.number + self.kind[1];
                let read = |one: u8| speed(program, SPEEDS + 8 * u32::from(index), one);
                self.boxes = 0x7_B9AE;
                // The longer he holds the button, the stronger it is.
                self.damage = 0x15 - 2 * self.goes;
                self.motion = Motion {
                    x: self.ahead(read(0)?),
                    more_x: self.ahead(read(1)?),
                    y: read(2)?,
                    more_y: read(3)?,
                };
                self.x += self.ahead(0x4D) << 16;
                self.y += 0x5B << 16;
                self.show(program, index / 2)
            }
            TORNADO => {
                self.set_tornado_boxes(program)?;
                self.x += self.ahead(0x3C) << 16;
                self.goes = self.number / 2;
                self.show(program, 6)
            }
            TIGER => {
                const LOW: core::ops::RangeInclusive<u8> = 6..=0xA;
                let from = if LOW.contains(&self.number) { [0x6A, 0x33] } else { [0x78, 0x56] };
                self.appear([0x7_6BB0, 0x7_69D6], from, program)?;
                self.set_tiger_boxes(program)?;
                self.show(program, self.number / 2)
            }
            STAFF => self.start_as_blade(program),
            REFLECT => {
                self.boxes = 0x7_9360;
                self.show(program, 8 + self.number / 2)
            }
            _ => Ok(()),
        }
    }

    /// With style X it goes until it finds something.
    pub(super) fn go_some_steps(&mut self, owner: &Player) {
        const SMALL: [u8; 6] = [4, 7, 0xA, 0x10, 0x20, 0x30];
        const GROWN: [u8; 6] = [0x2D, 0x1E, 0x14, 0xFF, 0xFF, 0xFF];
        if self.kind[0] == GROWING {
            self.goes = GROWN[usize::from(self.number / 2).min(GROWN.len() - 1)];
            return;
        }
        if self.kind[0] == SMALL_WAVE {
            self.goes = SMALL[usize::from(self.number / 2).min(SMALL.len() - 1)];
            return;
        }
        self.goes = if owner.character.style == Style::X {
            0xFF
        } else {
            GOES[usize::from(self.number / 2).min(2)]
        };
    }

    /// Its boxes and speed, and how far from its owner it appears.
    fn appear(
        &mut self,
        [boxes, speeds]: [u32; 2],
        [x, y]: [i32; 2],
        program: &Memory,
    ) -> Result<(), DataError> {
        self.boxes = boxes;
        self.motion.x = self.ahead(speed(program, speeds, self.number / 2)?);
        self.x += self.ahead(x) << 16;
        self.y += y << 16;
        Ok(())
    }

    /// Goes on. Says whether it does something else after this.
    pub(super) fn fly(&mut self, program: &Memory) -> Result<bool, DataError> {
        /// How far from the floor those that go down end.
        const NEAR: i32 = 0x10 << 16;
        if let [AKUMA, 2 | 8] = self.kind
            && self.y >> 16 <= (FLOOR + NEAR) >> 16
        {
            self.flight = Flight::End(false);
            self.y = FLOOR | self.y & 0xFFFF;
            self.show(program, 0x10)?;
            return Ok(false);
        }
        if self.kind[0] == STONE {
            self.x = self.x.wrapping_add(self.motion.x);
            self.motion.x = self.motion.x.wrapping_add(self.motion.more_x);
            self.y = self.y.wrapping_add(self.motion.y);
            self.motion.y = self.motion.y.wrapping_add(self.motion.more_y);
            if self.y >> 16 <= FLOOR >> 16 {
                self.flight = Flight::End(false);
            }
            return Ok(false);
        }
        if matches!(self.kind[0], CHUN_LI | SMALL_WAVE | GROWING) {
            let ends = if self.kind == [GROWING, 2] {
                self.animation.is_over()
            } else {
                self.goes = self.goes.wrapping_sub(1);
                self.goes == 0
            };
            if ends {
                self.flight = Flight::End(true);
                self.end(program)?;
                return Ok(true);
            }
        }
        if self.kind[0] == FIRE {
            self.animation.step_as_shot(program)?;
            if self.animation.frame.mark != 0 {
                self.animation.frame.mark = 0;
                self.motion.x >>= 1;
                self.motion.y >>= 1;
            }
            if self.animation.is_over() {
                self.flight = Flight::End(true);
                self.end(program)?;
                return Ok(true);
            }
        }
        self.go();
        Ok(false)
    }

    /// What *Dhalsim* breathes is at his mouth, or higher or lower.
    fn stay_ahead(&mut self, owner: &Player) {
        let [x, y] = match self.kind {
            [_, 0] => [0x6C, 0x40],
            [FLAME, _] => [0x4B, 0x80],
            _ => [0x4B, 0],
        };
        self.x = owner.x + (self.ahead(x) << 16);
        self.y = owner.y + (y << 16);
    }

    fn set_flame_boxes(&mut self, program: &Memory) -> Result<(), DataError> {
        let list = match self.number {
            0 => 0x7_A524,
            2 => 0x7_A728,
            _ => 0x7_A9D8,
        };
        self.set_boxes_by_hits(program, list)
    }

    /// What those of *Dhalsim* do in another way. Says whether that was all.
    pub(super) fn go_as_fire(
        &mut self,
        program: &Memory,
        owner: &Player,
    ) -> Result<bool, DataError> {
        match self.kind[0] {
            FIRE => self.return_fire(program),
            FLAME | SUPER_FLAME => self.go_as_flame(program, owner),
            _ => Ok(false),
        }
    }

    /// It is as fast as at first when somebody sends it back.
    fn return_fire(&mut self, program: &Memory) -> Result<bool, DataError> {
        const HIT: u8 = 2;
        const RISES: u32 = 0x7_8DE0;
        match self.flight {
            Flight::Returned(how @ (6 | 8), false) => {
                self.flight = Flight::Returned(how, true);
                self.looks_right ^= true;
                self.wait = HIT;
            }
            Flight::Returned(how @ (6 | 8), true) => {
                self.wait = self.wait.wrapping_sub(1);
                if self.wait == if how == 8 { 0xFF } else { 0 } {
                    self.is_ready = true;
                    self.flight = Flight::Fly;
                    let index = self.number / 2;
                    [self.motion.x, self.motion.y] = if how == 8 {
                        [
                            self.ahead(speed(program, FIRE_SPEEDS, index)?),
                            speed(program, RISES, index)?,
                        ]
                    } else {
                        [-self.motion.x, 0]
                    };
                    self.show(program, 8 + index)?;
                    return Ok(true);
                }
            }
            _ => return Ok(false),
        }
        self.animation.step_as_shot(program)?;
        Ok(true)
    }

    /// While he breathes it, it is with him.
    fn go_as_flame(&mut self, program: &Memory, owner: &Player) -> Result<bool, DataError> {
        const WAIT: u8 = 0xD;
        let is_super = self.kind[0] == SUPER_FLAME;
        let is_there =
            matches!(owner.action, Action::Special { special, .. } if special.is_super == is_super);
        match self.flight {
            Flight::Fly => {}
            Flight::Hit(_) | Flight::Returned(..) if is_super => {}
            _ => return Ok(false),
        }
        if !is_there {
            self.flight = Flight::End(true);
            self.end(program)?;
            return Ok(true);
        }
        match self.flight {
            Flight::Hit(false) => {
                self.flight = Flight::Hit(true);
                self.set_flame_boxes(program)?;
                self.stay_ahead(owner);
                self.wait = WAIT;
            }
            // It takes two steps in each one.
            Flight::Hit(true) => {
                self.wait -= 1;
                if self.wait != 0 {
                    self.wait -= 1;
                    return Ok(true);
                }
                self.is_ready = true;
                self.flight = Flight::Fly;
                self.part = 1;
            }
            Flight::Fly => {
                self.animation.step_as_shot(program)?;
                self.stay_ahead(owner);
                if self.animation.is_over() {
                    self.flight = Flight::End(true);
                    self.end(program)?;
                }
                return Ok(true);
            }
            _ => return Ok(false),
        }
        self.animation.step_as_shot(program)?;
        Ok(true)
    }

    /// The big one of *Chun-Li* is there while her frame has some light around. Says whether it is one of them.
    pub(super) fn stays_around(
        &mut self,
        program: &Memory,
        view: &View,
        owner: &mut Player,
    ) -> Result<bool, DataError> {
        const LIGHT: u32 = 0x12;
        if self.kind[0] == PALM {
            if self.flight != Flight::Fly || owner.animation.frame.attack == 0 {
                self.flight = Flight::End(self.flight != Flight::Fly);
            }
            return Ok(true);
        }
        if self.kind[0] == HEAD {
            let is_going =
                matches!(owner.action, Action::Special { special, .. } if special.is_super);
            if self.flight == Flight::Fly && is_going {
                self.x = owner.x & !0xFFFF | self.x & 0xFFFF;
                self.y = owner.y & !0xFFFF | self.y & 0xFFFF;
                self.is_ready = owner.animation.frame.stride != 0;
            } else {
                self.flight = Flight::End(self.flight != Flight::Fly);
            }
            return Ok(true);
        }
        if self.kind[0] == GLOVE {
            let is_going =
                matches!(owner.action, Action::Special { special, .. } if special.is_super);
            if self.flight == Flight::Fly && is_going {
                [self.x, self.y] = [owner.x & !0xFFFF, owner.y & !0xFFFF];
                let index = byte(program, owner.animation.frame.address + LIGHT)?;
                self.is_ready = index != 0;
                self.show(program, index)?;
            } else {
                self.flight = Flight::End(self.flight != Flight::Fly);
            }
            return Ok(true);
        }
        if !matches!(self.kind[0], AROUND | INFERNO) {
            return Ok(false);
        }
        match self.flight {
            Flight::Fly => {
                if byte(program, owner.animation.frame.address + LIGHT)? == 0 {
                    self.flight = Flight::End(false);
                }
            }
            Flight::Hit(_) | Flight::Returned(..) => {
                self.flight = Flight::Fly;
                self.is_ready = true;
                self.hits = 0xFF;
            }
            _ => {}
        }
        if self.kind[0] == INFERNO {
            self.animation.step_as_shot(program)?;
            self.throw_spark(program, view, owner)?;
        }
        Ok(true)
    }

    /// Sparks that go from the fire of *Dhalsim* one after another, each one to another side (`0x79D5E`).
    fn throw_spark(
        &mut self,
        program: &Memory,
        view: &View,
        owner: &mut Player,
    ) -> Result<(), DataError> {
        const WAYS: u32 = 0x7_9E1C;
        const TURN: i32 = 3;
        let mark = owner.animation.frame.mark;
        if view.steps.wrapping_add(owner.number) & 3 != 0 || mark == 0 {
            return Ok(());
        }
        self.aim[0] += if mark & 0x80 == 0 { -TURN } else { TURN };
        let way = WAYS + 4 * (self.aim[0] & 0x1F) as u32;
        let [x, y] = [0, 2].map(|at| word(program, way + at).map(|one| i32::from(one as i16) << 8));
        let speed = [owner.ahead(x?), y?];
        let at = [owner.x + (owner.ahead(0x28) << 16), owner.y + (0x3A << 16)];
        let at = [(at[0] & !0xFFFF) + (speed[0] << 3), (at[1] & !0xFFFF) + (speed[1] << 4)];
        owner.made.push(effects::spark_of_dhalsim(owner, at, speed));
        Ok(())
    }

    /// It ends also while nothing else moves.
    pub(super) fn always_goes_on(&self, owner: &Player) -> bool {
        match self.flight {
            Flight::Fly => matches!(self.kind[0], BALL | WHOLE_CRUSHER) && owner.doing.is_freezing,
            Flight::End(_) if self.kind[0] == WHOLE_CRUSHER => owner.doing.is_freezing,
            // That of *Charlie* only starts to end.
            Flight::End(has_started) => self.kind[0] != CHARLIE || !has_started,
            _ => false,
        }
    }

    /// The one that crosses the whole view starts to end while nothing moves, but it does not move either (`0x7BD22`).
    pub(super) fn starts_to_end_still(&mut self) {
        if self.kind[0] == WHOLE_CRUSHER && self.flight == Flight::End(false) {
            self.flight = Flight::End(true);
            self.is_ready = false;
        }
    }

    pub(super) fn is_gone(&self) -> bool {
        self.flight == Flight::Gone
            || matches!(self.kind[0], HEAD | PALM | GLOVE) && matches!(self.flight, Flight::End(_))
            || matches!(self.kind[0], AROUND | REFLECT | INFERNO)
                && self.flight == Flight::End(false)
    }

    /// It does nothing else in the step in which it starts.
    pub(super) fn waits_to_go(&self) -> bool {
        self.flight == Flight::Start && matches!(self.kind[0], SPARK | PSYCHO)
    }

    /// The spark of *Rose*, while she has it.
    pub(super) fn is_carried(&self) -> bool {
        self.kind[0] == SPARK && self.flight == Flight::Fly && self.part == 0
    }

    fn is_strong(&self) -> bool {
        self.class == Class::Strong
    }

    /// The boxes of the spark of *Rose* depend on how strong it is, or on how many more times it can hit.
    fn set_spark_boxes(&mut self, program: &Memory) -> Result<(), DataError> {
        const USUAL: u32 = 0x7_5E1A;
        const STRONG: u32 = 0x7_5E4A;
        let (list, index) = if self.is_strong() {
            (STRONG, 2 * u32::from(self.number) + self.hits as u32)
        } else {
            (USUAL, self.charge.into())
        };
        self.boxes = list + u32::from(word(program, Memory::encrypted(list) + 2 * index)?);
        Ok(())
    }

    fn show_spark(&mut self, program: &Memory) -> Result<(), DataError> {
        self.show(program, if self.is_strong() { 5 + self.number / 2 } else { 0 })
    }

    /// While she carries it, it goes with her a bit more ahead each time.
    fn carry(&mut self, owner: &Player) {
        const ROWS: i16 = 0x42;
        const AHEAD: [i16; 19] = [
            0, 0xA, 0x15, 0x1E, 0x27, 0x32, 0x3C, 0x46, 0x51, 0x5B, 0x65, 0x70, 0x7A, 0x84, 0x8F,
            0x99, 0xA3, 0xAE, 0xB8,
        ];
        let ahead = AHEAD[usize::from(self.wait).min(AHEAD.len() - 1)];
        let column = owner.column() + if self.looks_right { ahead } else { -ahead };
        self.x = i32::from(column) << 16 | self.x & 0xFFFF;
        self.y = i32::from(owner.row() + ROWS) << 16 | self.y & 0xFFFF;
    }

    /// What the spark of *Rose* does in another way. Says whether that was all.
    pub(super) fn go_as_spark(
        &mut self,
        program: &Memory,
        owner: &mut Player,
    ) -> Result<bool, DataError> {
        const MOST: u8 = 7;
        const HIT: u8 = 2;
        /// For how many steps she carries it, for each strength, and those of the super combo.
        const CARRIED: [[u8; 3]; 2] = [[0xA, 0xE, 0x12], [0xA, 0x12, 0xE]];
        /// When something starts to be seen around it.
        const FIRST: u8 = 12;
        const RISES: [i32; 4] = [0x1_8000, 0x2_0000, 0x2_8000, 0x2_8000];
        if self.kind[0] != SPARK {
            return Ok(false);
        }
        let index = usize::from(self.number / 2);
        match self.flight {
            Flight::Fly if self.part == 0 => {
                self.carry(owner);
                self.wait += 1;
                let is_long = self.wait >= FIRST && self.wait.is_multiple_of(2);
                if is_long && self.wait < CARRIED[usize::from(self.is_strong())][index] {
                    owner.counts[0] = owner.counts[0].wrapping_add(1);
                    owner.made.push(effects::held(owner, [self.x, self.y], owner.counts[0]));
                }
                if self.wait >= CARRIED[usize::from(self.is_strong())][index] {
                    self.part = 1;
                    self.show_spark(program)?;
                    self.set_spark_boxes(program)?;
                    return Ok(true);
                }
                if matches!(owner.action, Action::Hurt(_) | Action::Held { .. }) {
                    self.flight = Flight::Gone;
                }
            }
            Flight::Fly => {
                self.set_spark_boxes(program)?;
                return Ok(false);
            }
            Flight::Hit(false) => {
                self.flight = Flight::Hit(true);
                self.wait = HIT;
                self.show_spark(program)?;
                return Ok(true);
            }
            Flight::Hit(true) => {
                self.wait -= 1;
                if self.wait == 0 {
                    self.is_ready = true;
                    self.flight = Flight::Fly;
                    self.set_spark_boxes(program)?;
                }
            }
            Flight::Returned(how @ (6 | 8), false) => {
                self.flight = Flight::Returned(how, true);
                self.looks_right ^= true;
                self.wait = HIT;
                if how == 6 {
                    self.turns += 1;
                    self.show_spark(program)?;
                } else {
                    self.show(program, if self.is_strong() { 1 } else { 3 })?;
                }
                return Ok(true);
            }
            Flight::Returned(how @ (6 | 8), true) => {
                self.wait = self.wait.wrapping_sub(1);
                if self.wait == if how == 8 { 0xFF } else { 0 } {
                    self.is_ready = true;
                    self.flight = Flight::Fly;
                    self.motion.x = -self.motion.x;
                    if how == 8 {
                        self.motion.y = RISES[if self.is_strong() { 3 } else { index }];
                    } else if self.turns.is_multiple_of(2) {
                        // Faster and stronger each time that it comes back.
                        self.motion.x += self.motion.x >> 1;
                        if !self.is_strong() {
                            self.charge = (self.charge + 1).min(MOST);
                            self.set_spark_boxes(program)?;
                        }
                    }
                }
            }
            _ => return Ok(false),
        }
        self.animation.step_as_shot(program)?;
        Ok(true)
    }

    /// What *Rose* stops others with is with her while her frame has the top bit of its mark. Says whether it is it.
    pub(super) fn sends_back(
        &mut self,
        program: &Memory,
        owner: &mut Player,
    ) -> Result<bool, DataError> {
        const IS_TAKEN: u8 = 0x18;
        const GOES_BACK: u8 = 0x19;
        const TOP: u8 = 0x80;
        const MOST: u8 = 7;
        const TAKES: u8 = 0x12;
        const SENDS: u8 = 5;
        if self.kind[0] != REFLECT {
            return Ok(false);
        }
        let is_super = self.class == Class::ReturnsStrong;
        let is_there =
            matches!(owner.action, Action::Special { special, .. } if special.is_super == is_super);
        if is_there {
            self.x = i32::from(owner.column()) << 16 | self.x & 0xFFFF;
            self.y = i32::from(owner.row()) << 16 | self.y & 0xFFFF;
            self.looks_right = owner.looks_right;
        }
        match self.flight {
            _ if !is_there => {}
            Flight::Fly if owner.animation.frame.mark & TOP != 0 => return Ok(true),
            Flight::Returned(4, _) => {
                owner.charge = (owner.charge + 1).min(MOST);
                owner.gain(TAKES);
                owner.made.push(effects::returned(owner, self.met, true));
                self.say_voice(program, owner, IS_TAKEN)?;
            }
            Flight::Returned(..) => {
                owner.gain(SENDS);
                self.say_voice(program, owner, GOES_BACK)?;
            }
            Flight::Hit(_) => owner.gain(SENDS),
            _ => {}
        }
        self.flight = Flight::End(false);
        Ok(true)
    }

    /// What it changes of its owner, while it flies and when it is gone.
    pub(super) fn tell(&self, owner: &mut Player) {
        if self.kind[0] == CHARLIE {
            match self.flight {
                Flight::Fly => owner.doing.is_threat = true,
                Flight::Gone if self.kind[1] == 0 => owner.doing.is_threat = false,
                _ => {}
            }
        }
        if self.kind == KNIFE && self.flight == Flight::Gone {
            owner.hand = Hand::Empty;
            owner.knife_at = [self.x, self.y];
        }
        if self.kind[0] == CHUN_LI && matches!(self.flight, Flight::End(true) | Flight::Gone) {
            owner.doing.is_threat = false;
        }
    }

    /// When it hits, before it goes on.
    pub(super) fn has_hit(&mut self, program: &Memory) -> Result<(), DataError> {
        match self.kind[0] {
            WAVE => self.set_wave_boxes(program),
            AKUMA => self.set_akuma_boxes(program),
            TIGER => self.set_tiger_boxes(program),
            SMALL_WAVE => self.set_small_boxes(program),
            GROWING => self.set_growing_boxes(program),
            BALL => self.set_ball_boxes(program),
            _ => Ok(()),
        }
    }

    /// The animation that starts when another one sends it back, if there is one.
    pub(super) fn returned(&self, how: u8) -> Option<u8> {
        match (self.kind[0], how, self.number / 2) {
            (AKUMA, 6, number @ 3..=5) => Some(0x11 + number - 3),
            (AKUMA, 6, number @ 12..=14) => Some(0x17 + number - 12),
            (AKUMA, 8, number @ 0..=2) => Some(0x1A + number),
            (AKUMA, 8, number @ 3..=5) => Some(0x14 + number - 3),
            (AKUMA, 8, number @ 6..=8) => Some(0x1D + number - 6),
            (STONE, 8, number) => Some((number + self.kind[1] / 2).min(3)),
            (GROWING, 8, number @ 0..=2) => Some(0xC + number),
            (SMALL_WAVE, 8, number) => Some([7, 8, 9, 0xA][usize::from(number).min(3)]),
            _ => None,
        }
    }

    /// Starts the animation of its end.
    pub(super) fn end(&mut self, program: &Memory) -> Result<(), DataError> {
        match self.kind[0] {
            KEN | CHUN_LI | PSYCHO => self.show(program, 3),
            AKUMA if matches!(self.kind[1], 2 | 8) => self.show(program, 0x10),
            AKUMA => self.show(program, 0xF),
            TORNADO => self.show(program, 7),
            CHARLIE => self.show(program, 6),
            SPARK => self.show(program, 0xB),
            GROWING if self.kind[1] != 0 => self.show(program, 6 + self.animation.frame.mark),
            GROWING => self.show(program, 6 + self.number / 2),
            TIGER => self.show(program, 9),
            FIRE | FIRE_X => self.show(program, 0xB),
            FLAME => self.show(program, if self.kind[1] == 0 { 6 } else { 7 }),
            SUPER_FLAME => self.show(program, if self.kind[1] == 0 { 0x18 } else { 0x1F }),
            _ => self.show(program, 6),
        }
    }

    /// The fruit of *Blanka* (`0x7AE70`).
    fn light_up(
        &self,
        program: &Memory,
        players: &mut Players,
        number: u32,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let strike = Strike::read(program, self.list(program, 8)? + Strike::BYTES * number)?;
        let from =
            Middle { at: [self.column(), (self.y >> 16) as i16], looks_right: self.looks_right };
        let [by, to] = players.couple(self.owner.into());
        let light = effects::light_from(&strike, by, to, from, random);
        by.made.push(light);
        Ok(())
    }

    pub(super) fn go_as_fruit(
        &mut self,
        program: &Memory,
        players: &mut Players,
        view: &View,
        random: &mut Random,
        is_frozen: bool,
    ) -> Result<(), DataError> {
        const LYING: u32 = 0x7_B574;
        /// For how many steps it lies on the floor, and how long it takes to disappear.
        const LIES: u8 = 0xFF;
        const DISAPPEARS: u8 = 0x20;
        /// How soon it can be hit again.
        const AGAIN: u8 = 0x10;
        let is_loose = self.kind[1] != 0;
        // The other one lies a bit higher, as if it were farther.
        let floor = FLOOR + if is_loose { 0x10 << 16 } else { 0 };
        if !matches!(self.flight, Flight::Start | Flight::End(_)) && is_frozen {
            return Ok(());
        }
        self.is_unseen = self.flight == Flight::Start;
        match (self.flight, self.part) {
            (Flight::Start, _) => {
                self.start_fruit(program, view, random)?;
                if is_loose {
                    let owner = &mut players[usize::from(self.owner)];
                    owner.made.push(effects::shadow_of_fruit(owner, self.place[1]));
                }
                self.flight = Flight::Fly;
            }
            (Flight::Fly, 0) => {
                self.wait = self.wait.wrapping_sub(1);
                if self.wait > 0x7F {
                    self.part = 1;
                }
            }
            (Flight::Fly, 1) => {
                self.fall_as_fruit();
                if self.y >> 16 <= floor >> 16 {
                    self.y = floor | self.y & 0xFFFF;
                    if is_loose {
                        self.part = 2;
                        self.motion = Motion::default();
                        self.is_ready = false;
                        self.boxes = LYING;
                        self.wait = LIES;
                        self.light_up(program, players, 5, random)?;
                    } else {
                        self.end_fruit();
                    }
                }
                self.animation.step_as_shot(program)?;
            }
            (Flight::Fly, 2) => {
                if let Some(side) = self.is_hit_by(program, players)? {
                    self.part = 3;
                    self.is_ready = true;
                    self.owner = side;
                    let by = &players[usize::from(side)];
                    self.team = by.team;
                    self.looks_right = self.column().wrapping_sub(by.column()) >= 0;
                    self.goes = AGAIN;
                    self.launch_fruit(program, by, 0)?;
                    self.light_up(program, players, 4, random)?;
                }
                self.wait = self.wait.wrapping_sub(1);
                if self.wait == 0 {
                    self.end_fruit();
                    self.part = LEFT_ALONE;
                }
            }
            (Flight::Fly, part) => {
                self.goes = self.goes.saturating_sub(1);
                if part == 3
                    && self.goes == 0
                    && let Some(side) = self.is_hit_by(program, players)?
                {
                    self.part = 4;
                    self.is_ready = true;
                    let by = &players[usize::from(side)];
                    let how = match by.is_in_air {
                        false => 0,
                        true if by.motion.y >= 0 => 1,
                        true => 2,
                    };
                    self.launch_fruit(program, by, how)?;
                    self.light_up(program, players, 4, random)?;
                }
                self.x = self.x.wrapping_add(self.motion.x);
                self.motion.x = self.motion.x.wrapping_add(self.motion.more_x);
                self.fall_as_fruit();
                if self.motion.y < 0 && self.y >> 16 <= floor >> 16 {
                    self.end_fruit();
                }
                self.animation.step_as_shot(program)?;
            }
            (Flight::Hit(_) | Flight::Returned(..), _) => self.end_fruit(),
            // It has not been hit by anybody.
            (Flight::End(is_going), LEFT_ALONE) => {
                if !is_going {
                    self.flight = Flight::End(true);
                    self.wait = DISAPPEARS;
                }
                self.wait = self.wait.wrapping_sub(1);
                if self.wait > 0x7F {
                    self.flight = Flight::Gone;
                }
            }
            (Flight::End(is_going), _) => {
                if !is_going {
                    self.flight = Flight::End(true);
                    self.motion = Motion { y: 5 << 16, more_y: FRUIT_FALLS, ..Motion::default() };
                    self.is_ready = false;
                }
                self.fall_as_fruit();
                if self.motion.y < 0 && self.y >> 16 <= floor >> 16 {
                    self.flight = Flight::Gone;
                }
                self.animation.step_as_shot(program)?;
            }
            (Flight::Gone, _) => {}
        }
        Ok(())
    }

    fn start_fruit(
        &mut self,
        program: &Memory,
        view: &View,
        random: &mut Random,
    ) -> Result<(), DataError> {
        /// Which fruit, for each strength.
        const KINDS: [u8; 5] = [0, 6, 9, 0xC, 0xF];
        const WAITS: u8 = 0x3C;
        self.boxes = 0x7_B56A;
        self.motion = Motion { more_y: FRUIT_FALLS, ..Motion::default() };
        let luck = random.roll();
        let (column, row, first) = if self.kind[1] == 0 {
            let place = i16::from(self.goes);
            self.wait = 6 * (self.goes & 1);
            let ahead = 0x20 + 0x18 * place;
            let column = self.column() + if self.looks_right { ahead } else { -ahead };
            (column, 0xC8, KINDS[usize::from(luck & 0xF) % KINDS.len()])
        } else {
            self.hits = 3;
            self.wait = WAITS;
            (view.x + 0x40 + i16::from(luck), 0xD0, 3)
        };
        self.x = i32::from(column) << 16 | self.x & 0xFFFF;
        self.y = (FLOOR + (row << 16)) | self.y & 0xFFFF;
        self.show(program, first + self.number / 2)
    }

    fn fall_as_fruit(&mut self) {
        self.y = self.y.wrapping_add(self.motion.y);
        self.motion.y = self.motion.y.wrapping_add(self.motion.more_y);
    }

    fn end_fruit(&mut self) {
        self.flight = Flight::End(false);
        self.part = 0;
    }

    /// Who hits it now. While it flies, only who hit it before can.
    fn is_hit_by(&self, program: &Memory, players: &Players) -> Result<Option<u8>, DataError> {
        let Some(area) = self.weak(program)? else { return Ok(None) };
        let [x, y] = self.center(&area);
        for side in [self.owner, players.other_of(self.owner.into()) as u8] {
            if side != self.owner && self.is_ready {
                break;
            }
            let by = &players[usize::from(side)];
            let Some(strike) = by.character.strike(program, &by.animation.frame)? else { continue };
            let [their_x, their_y] = by.center(&strike.area);
            if their_y.wrapping_sub(y).unsigned_abs() < area.height + strike.area.height
                && their_x.wrapping_sub(x).unsigned_abs() <= area.width + strike.area.width
            {
                return Ok(Some(side));
            }
        }
        Ok(None)
    }

    /// Its speeds, for the strength of who hits it and how they do it: on the floor, going up or coming down.
    fn launch_fruit(&mut self, program: &Memory, by: &Player, how: u32) -> Result<(), DataError> {
        const SPEEDS: u32 = 0x7_B234;
        let at = SPEEDS + 0x40 * how + 8 * u32::from(by.last_strength & 6);
        let read = |index: u32| long(program, at + 4 * index).map(|speed| speed as i32);
        self.motion = Motion {
            x: self.ahead(read(0)?),
            more_x: self.ahead(read(1)?),
            y: read(2)?,
            more_y: read(3)?,
        };
        Ok(())
    }

    /// Whether the animation of its end is over.
    pub(super) fn has_ended(&self) -> bool {
        // That of Charlie does not wait for it.
        self.animation.is_over() != (self.kind[0] == CHARLIE)
    }

    /// Those of a super combo have others for each hit that is left (`0x72D92`).
    fn set_wave_boxes(&mut self, program: &Memory) -> Result<(), DataError> {
        let list = match self.number {
            6 => 0x7_2FE8,
            8 => 0x7_312C,
            10..0x16 => 0x7_32DC,
            _ => return Ok(()),
        };
        self.set_boxes_by_hits(program, list)
    }

    fn set_tornado_boxes(&mut self, program: &Memory) -> Result<(), DataError> {
        let list = match self.number {
            0 => 0x7_C132,
            2 => 0x7_C216,
            _ => 0x7_C346,
        };
        self.set_boxes_by_hits(program, list)
    }

    /// It ends when her move does, but goes on until it is not seen. Says whether that was all.
    pub(super) fn go_as_ball(
        &mut self,
        program: &Memory,
        view: &View,
        owner: &Player,
    ) -> Result<bool, DataError> {
        const STAYS: u8 = 0x80;
        if self.kind[0] != BALL || !matches!(self.flight, Flight::Fly | Flight::End(_)) {
            return Ok(false);
        }
        let is_there = matches!(owner.action, Action::Special { special, .. } if special.is_super);
        match self.flight {
            Flight::Fly if !is_there => {
                self.flight = Flight::End(false);
                self.is_ready = false;
            }
            Flight::End(false) => {
                self.flight = Flight::End(true);
                self.is_ready = false;
            }
            _ => {}
        }
        if self.animation.frame.mark & STAYS == 0 {
            self.x = self.x.wrapping_add(self.motion.x);
        }
        self.animation.step_as_shot(program)?;
        if !self.is_near(view) {
            self.flight = Flight::Gone;
        }
        Ok(true)
    }

    /// It starts out of the view, behind who throws it.
    pub(super) fn come_from_behind(&mut self, view: &View) {
        const ROW: i32 = 0x100;
        if self.kind[0] != WHOLE_CRUSHER {
            return;
        }
        let column = view.x.wrapping_add(if self.looks_right { -0x40 } else { 0x1C0 });
        self.x = i32::from(column) << 16 | self.x & 0xFFFF;
        self.y = ROW << 16 | self.y & 0xFFFF;
    }

    fn set_crusher_boxes(&mut self) {
        self.boxes = match self.number {
            0 => 0x7_BE82,
            2 => 0x7_BECC,
            _ => 0x7_BF16,
        };
    }

    /// It goes on until it is far, also when it cannot hit any more (`0x7BBD4`). Says whether that was all.
    pub(super) fn go_as_crusher(
        &mut self,
        program: &Memory,
        view: &View,
    ) -> Result<bool, DataError> {
        const HIT: u8 = 3;
        const FAR: i16 = 0x840;
        const WIDTH: u16 = 0x1200;
        if self.kind[0] != WHOLE_CRUSHER {
            return Ok(false);
        }
        match &mut self.flight {
            Flight::Fly => {}
            Flight::Hit(part) => {
                if core::mem::replace(part, true) {
                    self.wait -= 1;
                    if self.wait == 0 {
                        self.is_ready = true;
                        self.flight = Flight::Fly;
                    }
                } else {
                    self.wait = HIT;
                    self.set_crusher_boxes();
                }
                self.animation.step_as_shot(program)?;
                return Ok(true);
            }
            Flight::End(part) => {
                *part = true;
                self.is_ready = false;
            }
            _ => return Ok(false),
        }
        self.go();
        self.motion.x = self.motion.x.wrapping_add(self.motion.more_x);
        self.animation.step_as_shot(program)?;
        if self.column().wrapping_sub(view.x).wrapping_add(FAR) as u16 > WIDTH {
            self.flight = Flight::Gone;
        }
        Ok(true)
    }

    fn set_ball_boxes(&mut self, program: &Memory) -> Result<(), DataError> {
        let list = match self.number {
            0 => 0x7_5714,
            2 => 0x7_57F8,
            _ => 0x7_5928,
        };
        self.set_boxes_by_hits(program, list)
    }

    /// The tornado stays until it has turned some times, or something hits him.
    pub(super) fn go_as_tornado(
        &mut self,
        program: &Memory,
        owner: &Player,
    ) -> Result<bool, DataError> {
        const HIT: u8 = 2;
        if self.kind[0] != TORNADO {
            return Ok(false);
        }
        match &mut self.flight {
            Flight::Fly => {
                let has_turned = self.animation.is_over();
                if has_turned {
                    self.goes = self.goes.wrapping_sub(1);
                }
                if matches!(owner.action, Action::Hurt(_) | Action::Held { .. })
                    || has_turned && self.goes > 0x7F
                {
                    self.is_ready = false;
                    self.flight = Flight::End(false);
                }
            }
            Flight::Hit(part) | Flight::Returned(_, part) => {
                if core::mem::replace(part, true) {
                    self.wait -= 1;
                    if self.wait == 0 {
                        self.is_ready = true;
                        self.flight = Flight::Fly;
                    }
                    return Ok(true);
                }
                self.wait = HIT;
                self.set_tornado_boxes(program)?;
            }
            _ => return Ok(false),
        }
        self.animation.step_as_shot(program)?;
        Ok(true)
    }

    /// Where the blades of the super combo come down: the original has where each one goes, from the other player.
    pub(super) fn take_aim(&mut self, program: &Memory, theirs: i32) -> Result<(), DataError> {
        const PLACES: u32 = 0x5_0626;
        const EACH: u32 = 6;
        if self.kind[0] != STAFF || self.kind[1] == 0 {
            return Ok(());
        }
        let at = PLACES + EACH * u32::from(self.goes);
        let [x, y] = [word(program, at + 2)? as i16, word(program, at + 4)? as i16];
        let x = if self.looks_right { -x } else { x };
        let column = ((theirs >> 16) as i16).wrapping_add(x);
        self.aim = [i32::from(column) << 16, i32::from(y) << 16];
        self.is_ready = false;
        Ok(())
    }

    fn start_as_blade(&mut self, program: &Memory) -> Result<(), DataError> {
        const FROM: u32 = 0x7_86EE;
        const SPEEDS: u32 = 0x7_871E;
        const SHOWS: [u8; 6] = [0, 1, 2, 0x11, 0x12, 0x13];
        self.boxes = 0x7_8A20;
        let index = self.number / 2 + if self.kind[1] == 0 { 0 } else { 3 };
        let read = |one: u8| speed(program, SPEEDS + 16 * u32::from(index), one);
        let from = Memory::encrypted(FROM) + 2 * u32::from(self.kind[1]);
        let [x, y] = [word(program, from)? as i16, word(program, from + 2)? as i16];
        self.motion = Motion {
            x: self.ahead(read(0)?),
            y: read(1)?,
            more_x: self.ahead(read(2)?),
            more_y: read(3)?,
        };
        self.x += self.ahead(x.into()) << 16;
        self.y += i32::from(y) << 16;
        // Those from above turn one way or another by their place in the table.
        const PLACES: u8 = 12;
        let turns = self.kind[1] != 0 && (PLACES - self.place[1]) & 2 != 0;
        self.show(program, SHOWS[usize::from(index).min(5)] + if turns { 9 } else { 0 })
    }

    /// It only falls. The other number is how fast it comes back when somebody sends it back.
    pub(super) fn go_as_blade(&mut self) {
        if self.kind[1] != 0 && self.animation.frame.mark != 0 {
            self.is_ready = self.flight == Flight::Fly;
            self.animation.frame.mark = 0;
            self.x = self.aim[0] | self.x & 0xFFFF;
            self.y = self.y.wrapping_add(self.aim[1]);
        }
        self.go();
        self.motion.y = self.motion.y.wrapping_add(self.motion.more_y);
    }

    /// The blades of *Rolento* (`0x7860E`). They jump on the floor if they have not hit anybody.
    pub(super) fn go_as_staff(
        &mut self,
        program: &Memory,
        view: &View,
        owner: &mut Player,
    ) -> Result<bool, DataError> {
        /// When it jumps on the floor.
        const JUMPS: u8 = 0x1E;
        const RETURNED: [u8; 6] = [6, 7, 8, 0x14, 0x15, 0x16];
        const BACK: [u8; 6] = [9, 0xA, 0xB, 0x17, 0x18, 0x19];
        if self.kind[0] != STAFF {
            return Ok(false);
        }
        let is_down = |shot: &Self| shot.y >> 16 < FLOOR >> 16;
        let index = usize::from(self.number / 2 + if self.kind[1] == 0 { 0 } else { 3 }).min(5);
        match self.flight {
            Flight::Fly => {
                if is_down(self) {
                    self.y = FLOOR | self.y & 0xFFFF;
                    self.flight = Flight::End(false);
                }
                self.go_as_blade();
                self.animation.step_as_shot(program)?;
                if !self.is_near(view) {
                    self.flight = Flight::Gone;
                }
            }
            Flight::Returned(how @ (6 | 8), false) => {
                self.flight = Flight::Returned(how, true);
                self.looks_right ^= true;
                self.wait = 2;
                self.has_touched = false;
                let show = if how == 6 { RETURNED[index] } else { BACK[index] };
                self.show(program, show)?;
            }
            Flight::Returned(how @ (6 | 8), true) => {
                self.wait = self.wait.wrapping_sub(1);
                if self.wait == if how == 8 { 0xFF } else { 0 } {
                    self.is_ready = true;
                    self.flight = Flight::Fly;
                    self.motion.x = -self.motion.x;
                    if self.kind[1] != 0 {
                        self.motion.x = self.motion.more_x;
                        if owner.looks_right {
                            self.motion.x = -self.motion.x;
                        }
                    }
                    self.motion.y = if how == 8 { 4 << 16 } else { 0 };
                    self.motion.more_y = 0;
                }
                self.animation.step_as_shot(program)?;
            }
            Flight::End(false) if self.has_touched => {
                self.flight = Flight::Gone;
            }
            Flight::End(false) => {
                self.flight = Flight::End(true);
                self.part = 0;
                self.motion.y = 0xA << 16;
                self.motion.more_y = -0x1_0000;
                self.show(program, 3)?;
                self.say_voice(program, owner, JUMPS)?;
            }
            Flight::End(true) => {
                self.y = self.y.wrapping_add(self.motion.y);
                self.motion.y = self.motion.y.wrapping_add(self.motion.more_y);
                if is_down(self) {
                    if self.part != 0 {
                        self.flight = Flight::Gone;
                        self.y &= !0xFFFF;
                    } else {
                        self.part = 1;
                        self.y = FLOOR;
                        [self.motion.y, self.motion.more_y] = [2 << 16, -0x4000];
                    }
                }
                self.animation.step_as_shot(program)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The grenades of *Rolento* (`0x79648`) fall, wait on the floor and explode. Says whether this was one.
    pub(super) fn go_as_grenade(
        &mut self,
        program: &Memory,
        view: &View,
        random: &mut Random,
        owner: &mut Player,
        is_frozen: bool,
    ) -> Result<bool, DataError> {
        // The parts: it falls, it is on the floor, and it explodes.
        const FALLS: u8 = 0;
        const LIES: u8 = 1;
        if self.kind[0] != GRENADE {
            return Ok(false);
        }
        match self.flight {
            Flight::Start | Flight::Fly => {
                if self.flight == Flight::Start {
                    self.flight = Flight::Fly;
                    self.boxes = 0x7_98AC;
                    self.motion = Motion {
                        x: self.ahead(0x1_2000),
                        y: 16 << 16,
                        more_x: 0,
                        more_y: -0x1_8000,
                    };
                    self.x += 8 << 16;
                    self.y += 1 << 16;
                    self.show(program, 4)?;
                }
                if is_frozen {
                    return Ok(true);
                }
                if self.part != FALLS && self.animation.is_over() {
                    if self.part != LIES {
                        self.is_ready = false;
                        self.flight = Flight::End(false);
                        return Ok(true);
                    }
                    self.go_and_fall();
                    self.part += 1;
                    effects::explodes(program, owner, [self.x, self.y], random)?;
                    self.show(program, 0xC + self.number / 2)?;
                } else {
                    if self.part <= LIES {
                        self.go_and_fall();
                    }
                    if self.part == FALLS && self.y >> 16 < FLOOR >> 16 {
                        self.part = LIES;
                        self.y = FLOOR;
                        [self.motion.y, self.motion.more_y] = [0; 2];
                        self.show(program, 5)?;
                    } else {
                        self.animation.step_as_shot(program)?;
                    }
                }
                if !self.is_near(view) {
                    self.flight = Flight::Gone;
                }
            }
            Flight::End(_) => self.flight = Flight::Gone,
            Flight::Gone => {}
            _ => {
                self.is_ready = false;
                self.flight = Flight::End(false);
            }
        }
        Ok(true)
    }

    fn go_and_fall(&mut self) {
        self.x = self.x.wrapping_add(self.motion.x);
        self.y = self.y.wrapping_add(self.motion.y);
        self.motion.y = self.motion.y.wrapping_add(self.motion.more_y);
    }

    /// The bomb that falls when *Rolento* provokes (`0x7AD34`, with `0xA42FA`). It can hit after it has fallen three
    /// times.
    pub(super) fn go_as_whistle(
        &mut self,
        program: &Memory,
        is_frozen: bool,
    ) -> Result<bool, DataError> {
        if self.kind[0] != WHISTLE {
            return Ok(false);
        }
        match self.flight {
            Flight::Start => {
                self.flight = Flight::Fly;
                self.is_unseen = true;
                self.boxes = 0x7_AE16;
                self.aim = [(self.x & !0xFFFF) + (self.ahead(0x33) << 16), FLOOR + (0x3B << 16)];
                self.show(program, 0x10)?;
            }
            Flight::Fly => {
                if self.part == BOUNCES {
                    self.is_unseen = false;
                    self.x = self.aim[0] & !0xFFFF | self.x & 0xFFFF;
                    self.y = self.aim[1] & !0xFFFF | self.y & 0xFFFF;
                    if is_frozen {
                        return Ok(true);
                    }
                    if self.animation.is_over() {
                        self.is_ready = false;
                        self.flight = Flight::End(false);
                    } else {
                        self.animation.step_as_shot(program)?;
                    }
                    return Ok(true);
                }
            }
            Flight::End(_) => self.flight = Flight::Gone,
            Flight::Gone => {}
            _ => {
                self.is_ready = false;
                self.flight = Flight::End(false);
            }
        }
        Ok(true)
    }

    /// The bomb goes on by itself until it stops (`0xA471A`), once the players have pushed each other.
    pub(super) fn bounce(&mut self, players: &Players, is_frozen: bool) {
        if self.kind[0] != WHISTLE || self.flight != Flight::Fly || self.part == BOUNCES {
            return;
        }
        let away = |shift: u8| {
            let owner = usize::from(self.place[0]);
            let other = players.other_of(owner);
            players[other].x.wrapping_sub(players[owner].x) >> shift
        };
        let motion = |x, y, more_y| Motion { x, y, more_x: 0, more_y };
        // It has just started.
        if self.motion == Motion::default() {
            self.motion = motion(away(7), 3 << 16, -0xA000);
            return;
        }
        if is_frozen {
            return;
        }
        let [x, y] = &mut self.aim;
        *x = x.wrapping_add(self.motion.x);
        *y = y.wrapping_add(self.motion.y);
        self.motion.y += self.motion.more_y;
        if *y >> 16 < FLOOR >> 16 {
            *y = FLOOR;
            self.motion = match self.part {
                0 => motion(away(7), 4 << 16, -0x8000),
                1 => motion(away(8), 2 << 16, -0x4000),
                _ => Motion::default(),
            };
            self.part += 1;
        }
    }

    /// One of the sounds of who has thrown it, from where it is.
    fn say_voice(&self, program: &Memory, owner: &mut Player, number: u8) -> Result<(), DataError> {
        if let Some(sound) = owner.character.voice(program, number)? {
            let x = (self.x >> 16) as i16;
            owner.said.push(Said { sound, x, side: owner.side });
        }
        Ok(())
    }

    /// A stone goes up a bit when it ends, and the knife is on the floor again.
    pub(super) fn go_as_stone(
        &mut self,
        program: &Memory,
        owner: &mut Player,
    ) -> Result<bool, DataError> {
        const KNIFE_FALLS: u8 = 0x22;
        if self.kind[0] != STONE || !matches!(self.flight, Flight::End(_)) {
            return Ok(false);
        }
        if self.kind == KNIFE {
            self.flight = Flight::Gone;
            self.say_voice(program, owner, KNIFE_FALLS)?;
            return Ok(true);
        }
        let is_down = |shot: &Self| shot.y >> 16 < FLOOR >> 16;
        if self.flight == Flight::End(false) {
            self.flight = Flight::End(true);
            self.part = 0;
            self.is_ready = false;
            self.motion = Motion { y: 7 << 16, more_y: -0x1_0000, ..Motion::default() };
            return Ok(true);
        }
        self.y = self.y.wrapping_add(self.motion.y);
        self.motion.y = self.motion.y.wrapping_add(self.motion.more_y);
        if is_down(self) {
            if self.part != 0 {
                self.flight = Flight::Gone;
                self.y &= !0xFFFF;
            } else {
                self.part = 1;
                self.y = FLOOR;
                self.motion = Motion { y: 2 << 16, more_y: -0x4000, ..Motion::default() };
            }
        }
        self.animation.step_as_shot(program)?;
        Ok(true)
    }

    /// The blow of a player touches this stone, which ends (`0x251A8`).
    pub(super) fn is_struck(&self, program: &Memory, by: &Player) -> Result<bool, DataError> {
        if !matches!(self.kind[0], STONE | STAFF) || self.flight != Flight::Fly {
            return Ok(false);
        }
        let Some(mine) = self.strike(program)? else { return Ok(false) };
        let Some(strike) = by.character.strike(program, &by.animation.frame)? else {
            return Ok(false);
        };
        let [x, y] = self.center(&mine.area);
        let [their_x, their_y] = by.center(&strike.area);
        Ok(their_x.wrapping_sub(x).unsigned_abs() <= mine.area.width + strike.area.width
            && their_y.wrapping_sub(y).unsigned_abs() <= mine.area.height + strike.area.height)
    }

    fn set_growing_boxes(&mut self, program: &Memory) -> Result<(), DataError> {
        let list = match self.number {
            6 => 0x7_7EDC,
            8 => 0x7_8140,
            _ => 0x7_83A6,
        };
        self.set_boxes_by_hits(program, list)
    }

    fn set_small_boxes(&mut self, program: &Memory) -> Result<(), DataError> {
        let list = match self.number {
            6 => 0x7_76A0,
            8 => 0x7_77E4,
            _ => 0x7_7994,
        };
        self.set_boxes_by_hits(program, list)
    }

    /// Only those of the super combo change.
    fn set_tiger_boxes(&mut self, program: &Memory) -> Result<(), DataError> {
        const LISTS: u32 = 0x7_6BA4;
        let Some(number) = self.number.checked_sub(0xC) else { return Ok(()) };
        let list = long(program, LISTS + 2 * u32::from(number))?;
        self.set_boxes_by_hits(program, list)
    }

    fn set_akuma_boxes(&mut self, program: &Memory) -> Result<(), DataError> {
        let list = match self.number {
            6 => 0x7_4C46,
            8 => 0x7_4C92,
            0xA => 0x7_4CDE,
            0xC => 0x7_49A6,
            0xE => 0x7_4A2A,
            0x10 => 0x7_4B02,
            0x12 => 0x7_3CB6,
            0x14 => 0x7_3E66,
            0x16 => 0x7_40EE,
            0x18 => 0x7_444E,
            0x1A => 0x7_457E,
            0x1C => 0x7_4746,
            _ => return Ok(()),
        };
        self.set_boxes_by_hits(program, list)
    }

    fn set_boxes_by_hits(&mut self, program: &Memory, list: u32) -> Result<(), DataError> {
        let start = word(program, list + 2 * self.hits as u32)?;
        self.boxes = list + u32::from(start);
        Ok(())
    }
}

//! What *Dan* does with all of his meter: for a while he can only walk, jump and provoke, once for each button
//! (`0x4C51E`).

use super::super::{
    FLOOR, effects,
    player::Player,
    script::{Do::*, If::*, Part, Scene, Script},
};
use crate::{DataError, alpha::sound::common};

pub(super) const PROVOKE_WITH_ALL: Script = &[
    &[Call(go_on)],
    &[],
    &[
        When(Is(is_at::<0>), &[Call(start_all), Spend, Threaten, Show(0x1A)]),
        When(Is(is_at::<1>), &[Also(HasStride, &[Call(next), Freeze, Wait(0x3C)]), Step]),
        Step,
        When(
            HasWaited,
            &[Part(0), Call(can_do_all), Unfreeze, StopOther([0, 2, 5]), Safe([0x10; 3])],
        ),
    ],
    END_ALONE,
];
const END_ALONE: Part =
    &[Also(Marked, &[ClearMark, Call(shine)]), Tick, When(Is(goes_on), &[Step]), Stand];

// What is kept in `Doing::more`: what he does, how far it is, the time that is left, and the last button and way.
const DOES: usize = 0;
const AT: usize = 1;
const LEFT: usize = 2;
const BUTTON: usize = 3;
const WAY: usize = 4;
/// The time is over, in that of the time.
const LATE: i16 = -1;
const FOR_LONG: u8 = 0x3C;

const STAND: i16 = 0;
const GO_DOWN: i16 = 1;
const WALK: i16 = 2;
const JUMP: i16 = 3;
const TURN: i16 = 4;
const PROVOKE: i16 = 5;
const POSE: i16 = 7;

const BACK: u16 = 1;
const FORWARD: u16 = 2;
const DOWN: u16 = 4;
const UP: u16 = 8;
const BUTTONS: u16 = 0x7700;
const START: u16 = 0x8000;

fn is_at<const PART: i16>(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[AT] == PART
}
fn next(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[AT] += 1;
    Ok(false)
}
fn start_all(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const TIME: i16 = 0x4B0;
    player.has_hit = false;
    player.doing.more = [STAND, 1, TIME, 0, 0, 0];
    Ok(false)
}
fn can_do_all(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[AT] = 0;
    player.doing.is_threat = false;
    Ok(false)
}
fn shine(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.extend(effects::glint::<7, 0x52>(player));
    Ok(false)
}
fn goes_on(player: &mut Player, _: &mut Scene<'_>) -> bool {
    (player.hold.count as i8) >= 0
}

fn go_on(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.doing.more[LEFT] != LATE {
        player.doing.more[LEFT] -= 1;
        if player.doing.more[LEFT] == 0 {
            player.doing.more[LEFT] = LATE;
        }
    }
    let [does, at, ..] = player.doing.more;
    if player.pressed & START != 0 && !player.is_in_air && does != POSE {
        [player.doing.more[DOES], player.doing.more[AT]] = [POSE, 0];
        player.looks_right = player.wants_right;
    }
    Alone { player, scene }.go(does, at)?;
    Ok(true)
}

/// What he does in a step.
struct Alone<'a, 'b> {
    player: &'a mut Player,
    scene: &'a mut Scene<'b>,
}

impl Alone<'_, '_> {
    fn go(mut self, does: i16, at: i16) -> Result<(), DataError> {
        let [does, at] = if self.player.doing.more[DOES] == POSE && does != POSE {
            [POSE, 0]
        } else {
            [does, at]
        };
        match (does, at) {
            (STAND, 0) => {
                let is_low = self.player.is_low;
                self.player.doing.more[AT] = 1 + i16::from(is_low);
                self.usual(is_low.into())
            }
            (STAND, 1) => {
                self.player.is_low = false;
                let _ = self.can_end()
                    || self.turns()?
                    || self.provokes()?
                    || self.goes_down()?
                    || self.jumps()?
                    || self.walks()?
                    || self.step()?;
                Ok(())
            }
            (STAND, _) => {
                self.player.is_low = true;
                let _ = self.can_end()
                    || self.turns()?
                    || self.provokes()?
                    || self.gets_up()?
                    || self.step()?;
                Ok(())
            }
            (GO_DOWN, 0 | 1) => {
                self.player.doing.more[AT] = 1;
                if self.can_end() || self.provokes()? || self.jumps()? {
                    return Ok(());
                }
                if !self.asks(DOWN) {
                    if !self.walks()? {
                        self.other_way(2, 4)?;
                    }
                    return Ok(());
                }
                let _ = self.turns()? || self.waits_low()? || self.step()?;
                Ok(())
            }
            (GO_DOWN, _) => {
                self.player.doing.more[AT] = 3;
                if self.can_end() || self.provokes()? || self.jumps()? {
                    return Ok(());
                }
                if self.asks(DOWN) {
                    return self.other_way(0, 7);
                }
                let _ = self.turns()? || self.waits()? || self.step()?;
                Ok(())
            }
            (WALK, _) => {
                if self.can_end() || self.provokes()? || self.jumps()? || self.goes_down()? {
                    return Ok(());
                }
                if !self.asks(BACK | FORWARD) {
                    return self.stands();
                }
                if self.turns()? {
                    return Ok(());
                }
                // He sees that they want to go back, but not that they want to go forward again.
                if self.player.doing.more[WAY] == 0 && self.asks(BACK) {
                    self.walk()?;
                }
                self.player.x = self.player.x.wrapping_add(self.player.motion.x);
                self.step()?;
                Ok(())
            }
            (JUMP, at) => self.jump(at),
            (TURN, 0) => {
                if self.provokes()? || self.jumps()? || self.walks()? {
                    return Ok(());
                }
                if self.asks(DOWN) {
                    return self.other_way(1, 0xD);
                }
                if !self.waits()? {
                    self.player.looks_right = self.player.wants_right;
                    self.step()?;
                }
                Ok(())
            }
            (TURN, _) => {
                if self.provokes()? || self.jumps()? {
                    return Ok(());
                }
                if !self.asks(DOWN) {
                    return self.other_way(0, 0xA);
                }
                if !self.waits_low()? {
                    self.player.looks_right = self.player.wants_right;
                    self.step()?;
                }
                Ok(())
            }
            (PROVOKE, at) => self.provoke(at),
            (_, 0) => {
                self.player.doing.more[AT] = 1;
                self.player.hold.count = FOR_LONG;
                self.show(0x20)
            }
            _ => {
                if self.has_waited() {
                    self.stands()
                } else {
                    self.step().map(|_| ())
                }
            }
        }
    }

    fn show(&mut self, index: u8) -> Result<(), DataError> {
        self.player.follow_one(self.scene, Show(index)).map(|_| ())
    }

    fn usual(&mut self, index: u8) -> Result<(), DataError> {
        self.player.follow_one(self.scene, ShowUsual(index)).map(|_| ())
    }

    fn step(&mut self) -> Result<bool, DataError> {
        self.player.follow_one(self.scene, Step)?;
        Ok(true)
    }

    fn asks(&self, any: u16) -> bool {
        self.player.inputs[0] & any != 0
    }

    fn does(&mut self, does: i16, at: i16) {
        [self.player.doing.more[DOES], self.player.doing.more[AT]] = [does, at];
        self.player.is_low = false;
    }

    /// The other way of going down or turning. The mark says from where.
    fn other_way(&mut self, at: i16, first: u8) -> Result<(), DataError> {
        self.player.doing.more[AT] = at;
        self.usual(first.wrapping_add(self.player.animation.frame.mark))
    }

    fn has_waited(&mut self) -> bool {
        self.player.hold.count = self.player.hold.count.wrapping_sub(1);
        self.player.hold.count & 0x80 != 0
    }

    fn is_late(&self) -> bool {
        self.player.doing.more[LEFT] == LATE
    }

    fn end(&mut self) -> bool {
        // Nothing fails here, as he always has it.
        self.player.follow(self.scene, &[Part(6), Wait(FOR_LONG), Show(0x20)]).is_ok()
    }

    fn can_end(&mut self) -> bool {
        (self.player.ending.is_near() || self.is_late()) && self.end()
    }

    fn stands(&mut self) -> Result<(), DataError> {
        self.rests(false)
    }

    fn rests(&mut self, is_low: bool) -> Result<(), DataError> {
        if self.is_late() {
            self.end();
            return Ok(());
        }
        self.does(STAND, if is_low { 2 } else { 0 });
        self.player.is_low = is_low;
        self.player.is_attacking = false;
        self.player.doing.is_chained = false;
        self.usual(is_low.into())
    }

    fn waits(&mut self) -> Result<bool, DataError> {
        let is_over = self.player.animation.is_over();
        if is_over {
            self.rests(false)?;
        }
        Ok(is_over)
    }

    fn waits_low(&mut self) -> Result<bool, DataError> {
        let is_over = self.player.animation.is_over();
        if is_over {
            self.rests(true)?;
        }
        Ok(is_over)
    }

    fn turns(&mut self) -> Result<bool, DataError> {
        let turns = self.player.looks_right != self.player.wants_right;
        if turns {
            let is_low = self.player.is_low;
            self.player.looks_right = self.player.wants_right;
            [self.player.doing.more[DOES], self.player.doing.more[AT]] = [TURN, is_low.into()];
            self.usual(if is_low { 0xD } else { 0xA })?;
        }
        Ok(turns)
    }

    fn goes_down(&mut self) -> Result<bool, DataError> {
        let is_down = self.asks(DOWN);
        if is_down {
            self.does(GO_DOWN, 0);
            self.usual(7)?;
        }
        Ok(is_down)
    }

    fn gets_up(&mut self) -> Result<bool, DataError> {
        let is_down = self.asks(DOWN);
        if !is_down {
            self.does(GO_DOWN, 2);
            self.usual(4)?;
        }
        Ok(!is_down)
    }

    fn walks(&mut self) -> Result<bool, DataError> {
        let walks = matches!(self.player.inputs[0] & 0xF, BACK | FORWARD);
        if walks {
            self.walk()?;
        }
        Ok(walks)
    }

    fn walk(&mut self) -> Result<(), DataError> {
        let is_forward = self.asks(FORWARD);
        [self.player.doing.more[DOES], self.player.doing.more[AT]] = [WALK, 1];
        self.player.doing.more[WAY] = if is_forward { 0 } else { 2 };
        self.player.motion.x = self.player.ahead(if is_forward { 3 << 16 } else { -2 << 16 });
        self.usual(if is_forward { 2 } else { 3 })
    }

    fn jumps(&mut self) -> Result<bool, DataError> {
        let jumps = self.asks(UP);
        if jumps {
            self.does(JUMP, 0);
            self.player.harm.safe = 0;
            self.player.harm.safe_from_holds = 5;
            let [x, y, slows, way] = match self.player.inputs[0] {
                keys if keys & FORWARD != 0 => [0x3_8000, 7 << 16, -0x500, 1],
                keys if keys & BACK != 0 => [-4 << 16, 0x7_4000, 0x500, -1],
                _ => [0, 0x7_2000, 0, 0],
            };
            self.player.follow_one(self.scene, Speed([x, y, slows, -0x5000]))?;
            self.player.doing.more[WAY] = way as i16;
            self.usual(0x10)?;
        }
        Ok(jumps)
    }

    fn jump(&mut self, at: i16) -> Result<(), DataError> {
        const LANDS: u8 = 0x11;
        match at {
            0 => {
                if self.player.animation.is_over() {
                    self.player.doing.more[AT] = 1;
                    self.player.is_low = false;
                    self.player.is_in_air = true;
                    self.player.harm.safe_from_holds = 0;
                    let show = match self.player.doing.more[WAY] {
                        1 => 0x13,
                        -1 => 0x14,
                        _ => 0x12,
                    };
                    return self.usual(show);
                }
                self.step()?;
            }
            2 => {
                if self.can_end() || self.provokes()? || self.turns()? {
                    return Ok(());
                }
                if !self.player.animation.is_over() {
                    self.step()?;
                } else if !self.goes_down()? {
                    self.stands()?;
                }
            }
            _ => {
                self.player.move_freely();
                if self.player.y >= FLOOR || self.player.motion.y >= 0 {
                    if at == 1 && self.player.pressed & BUTTONS != 0 {
                        self.player.doing.more[AT] = 3;
                        self.player.is_attacking = true;
                        self.player.is_low = false;
                        self.player.has_hit = false;
                        self.player.last_strength = 0;
                        self.player.last_is_kick = false;
                        return self.show(0x1D);
                    }
                    self.step()?;
                    return Ok(());
                }
                self.player.y = FLOOR;
                self.player.is_in_air = false;
                self.player.is_attacking = false;
                self.player.say_on_floor(common::LAND);
                if at == 1 && (self.provokes()? || self.turns()?) {
                    return Ok(());
                }
                self.player.doing.more[AT] = 2;
                self.usual(LANDS)?;
            }
        }
        Ok(())
    }

    /// Which button they press: its strength, and whether it is a kick.
    fn take_button(&mut self) {
        let buttons = self.player.pressed >> 8;
        let first = [0, 1, 2, 4, 5, 6].into_iter().find(|bit| buttons >> bit & 1 != 0);
        let first = first.unwrap_or(6);
        self.player.last_strength = 2 * (first & 3);
        self.player.last_is_kick = first >= 4;
    }

    fn provokes(&mut self) -> Result<bool, DataError> {
        let provokes = self.player.pressed & BUTTONS != 0;
        if provokes {
            self.does(PROVOKE, 0);
            self.take_button();
            let is_low = self.asks(DOWN);
            self.provoke_with(0, is_low)?;
        }
        Ok(provokes)
    }

    fn provoke(&mut self, at: i16) -> Result<(), DataError> {
        let is_low = self.player.doing.more[BUTTON] & LOW != 0;
        self.provoke_with(at, is_low)
    }

    fn provoke_with(&mut self, at: i16, is_low: bool) -> Result<(), DataError> {
        const VOICES: [u8; 12] = [9, 9, 0xC, 0xC, 0xD, 0xD, 0xE, 0xE, 0xF, 0xF, 0x10, 0x10];
        const IN_AIR: [u8; 12] =
            [0x10, 0x10, 0x11, 0x11, 0x12, 0x12, 0x14, 0x14, 0x17, 0x17, 0x19, 0x19];
        self.player.is_low = is_low;
        if self.can_end() {
            return Ok(());
        }
        let kick = |player: &Player| if player.last_is_kick { 6 } else { 0 };
        match at {
            0 => {
                self.player.doing.more[AT] = 2;
                self.player.is_attacking = true;
                self.player.has_hit = false;
                self.player.is_low = false;
                self.player.doing.more[BUTTON] = self.button(is_low);
                let way = self.player.inputs[0] & (FORWARD | BACK);
                if is_low && way != 0 {
                    let is_forward = way & FORWARD != 0;
                    self.player.doing.more[AT] = 1;
                    self.player.is_in_air = true;
                    self.player.motion.x = if is_forward { 2 << 16 } else { -2 << 16 };
                    self.player.motion.more_x = 0;
                    return self.show(if is_forward { 0x12 } else { 0x13 });
                }
                let number = u8::from(is_low) + self.player.last_strength;
                let voice = VOICES[usize::from(number + kick(self.player))];
                self.player.follow_one(self.scene, Voice(voice))?;
                self.player.hold.count = FOR_LONG;
                self.show(0x2A + number)
            }
            1 => {
                // This speed is to where he looks.
                self.player.x += self.player.ahead(self.player.motion.x);
                if !self.player.animation.is_over() {
                    self.step()?;
                    return Ok(());
                }
                self.player.doing.more[AT] = 2;
                self.player.hold.count = FOR_LONG;
                self.player.is_in_air = false;
                let strength = self.player.last_strength;
                let back = u8::from(self.player.motion.x < 0);
                let voice = IN_AIR[usize::from(strength + kick(self.player) + back)];
                self.player.follow_one(self.scene, Voice(voice))?;
                self.show(0x2B + strength)
            }
            _ => {
                if self.jumps()? {
                    return Ok(());
                }
                if self.has_waited() {
                    return self.rests(is_low);
                }
                if self.player.animation.frame.mark != 0 && self.asks_again() {
                    self.player.doing.more[AT] = 0;
                }
                self.step()?;
                Ok(())
            }
        }
    }

    fn button(&self, is_low: bool) -> i16 {
        let kick = if self.player.last_is_kick { KICK } else { 0 };
        i16::from(self.player.last_strength) | kick | if is_low { LOW } else { 0 }
    }

    /// Another button, or the same in another way.
    fn asks_again(&mut self) -> bool {
        let asks =
            self.player.pressed & BUTTONS != 0 && !self.player.ending.is_near() && !self.is_late();
        self.player.doing.is_chained = asks;
        if !asks {
            return false;
        }
        self.player.looks_right = self.player.wants_right;
        let kept = (self.player.last_strength, self.player.last_is_kick);
        self.take_button();
        let is_low = self.asks(DOWN);
        let button = self.button(is_low);
        let is_other = button != self.player.doing.more[BUTTON];
        if is_other {
            self.player.doing.more[BUTTON] = button;
        } else {
            (self.player.last_strength, self.player.last_is_kick) = kept;
        }
        is_other
    }
}
const LOW: i16 = 0x10;
const KICK: i16 = 0x20;

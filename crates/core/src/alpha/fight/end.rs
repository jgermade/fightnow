//! What the players do when a round is over: a pose that depends on the button that they hold, or on their luck
//! (`0xDCE12`), or the shame of losing without falling (`0xDCE92`).

use super::{
    FLOOR, HEALTH, Random, View, effects,
    glow::glows,
    intro::TOLD,
    player::{Action, Player, animations},
};
use crate::{
    DataError,
    alpha::{
        character::{List, Motion, Style, word},
        hud::won,
        sound::common,
    },
    rom::Memory,
};

/// How they choose the pose, and for how long they do it.
struct Poses {
    /// The animations among which the luck chooses.
    luck: [u8; 16],
    /// Those of each button: weak, medium and strong punch, and the same for the kicks.
    buttons: [u8; 6],
    how: How,
}

/// The order in which they do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    /// They wait until nothing is slow, and then they choose the pose.
    Usual,
    /// The same, in a single step.
    Sooner,
    /// They choose before anything else, which takes a step for the luck, and they are done at once.
    Before,
    /// The same, but it lasts as in the others.
    BeforeForLong,
    /// They choose first, and start the pose in the next step.
    Later,
}

const fn poses(how: How, luck: [u8; 16], buttons: [u8; 6]) -> Poses {
    Poses { luck, buttons, how }
}

const AKUMA: u8 = 2;
const ADON: u8 = 5;
const BIRDIE: u8 = 8;
const GUY: u8 = 7;
const BISON: u8 = 10;
const KARIN: u8 = 29;
const BALROG: u8 = 21;
const SAKURA: u8 = 13;
const SODOM: u8 = 6;
const ROSE: u8 = 9;
const CHUN_LI: u8 = 4;
const RYU: u8 = 0;
const KEN: u8 = 1;
const SAGAT: u8 = 11;
const DAN: u8 = 12;
const ROLENTO: u8 = 14;
const DHALSIM: u8 = 15;
const ZANGIEF: u8 = 16;
const GEN: [u8; 2] = [17, 19];
const CAMMY: u8 = 22;
const BLANKA: u8 = 25;
const MIKA: u8 = 26;
const CODY: u8 = 27;
const VEGA: u8 = 28;
/// The first of what *Juni* and *Juli* do together.
const TOGETHER: u8 = 0x27;
/// What *Ryu* and *Ken* do together, which is not the number of an animation.
const MEETS: u8 = 0xFF;
/// Steps that a pose lasts at least.
const POSE: u8 = 0x3C;
/// What they have at the start of a round.
const WHOLE: i16 = 0x90;

/// Those of each character, where some of them also look at something else.
fn poses_of(character: u8) -> Poses {
    use How::{Before, BeforeForLong, Sooner, Usual};
    let by = |how, luck: &[u8], buttons| {
        // The first number of each one is 0x23.
        poses(how, core::array::from_fn(|at| 0x23 + luck[at % luck.len()]), buttons)
    };
    const TWO: [u8; 6] = [0x23, 0x24, 0x23, 0x24, 0x23, 0x24];
    const THREE: [u8; 6] = [0x23, 0x24, 0x25, 0x23, 0x24, 0x25];
    match character {
        1 => by(Usual, &[0, 1, 2], THREE),
        2 => by(Usual, &[0, 3, 1, 2, 0], [0x23, 0x25, 0x24, 0x26, 0x23, 0x24]),
        3 => by(Usual, &[0, 4, 3, 2, 1], [0x24, 0x25, 0x26, 0x27, 0x23, 0x24]),
        CHUN_LI => by(Usual, &[1, 2, 3], [0x24, 0x25, 0x26, 0x24, 0x25, 0x26]),
        5 => by(Before, &[0, 1, 2, 3, 4, 0xF], [0x23, 0x24, 0x25, 0x26, 0x27, 0x32]),
        SODOM => by(
            Usual,
            &[0, 1, 2, 3, 4, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2],
            [0x23, 0x24, 0x25, 0x26, 0x27, 0x23],
        ),
        7 => by(Before, &[0, 1], [0x23, 0x24, 0x25, 0x26, 0x27, 0x25]),
        8 => by(
            Usual,
            &[0, 0, 0, 3, 3, 3, 0xF, 0xF, 1, 1, 1, 1, 2, 2, 2, 2],
            [0x32, 0x24, 0x25, 0x26, 0x27, 0x31],
        ),
        ROSE => by(Sooner, &[0], [0x23, 0x24, 0x25, 0x26, 0x27, 0x33]),
        10 => by(Sooner, &[0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 0, 0, 1, 2], THREE),
        SAGAT => by(Usual, &[0, 1, 2, 1], THREE),
        DAN => by(Usual, &[0], [0x23, 0x24, 0x25, 0x26, 0x27, 0x23]),
        SAKURA => by(
            BeforeForLong,
            &[0, 1, 2, 3, 4, 0x11, 0, 1, 2, 3, 4, 0x11, 0, 2, 4, 0x11],
            [0x23, 0x24, 0x25, 0x26, 0x27, 0x34],
        ),
        ROLENTO => by(
            Sooner,
            &[0, 4, 3, 2, 1, 0xD, 0, 4, 3, 2, 1, 0xD, 0, 1, 1, 1],
            [0x23, 0x24, 0x25, 0x26, 0x27, 0x30],
        ),
        DHALSIM => by(
            Usual,
            &[0, 4, 3, 2, 1, 0, 4, 3, 2, 1, 0, 4, 4, 2, 1, 0],
            [0x23, 0x24, 0x25, 0x26, 0x27, 0x27],
        ),
        ZANGIEF => by(
            Usual,
            &[0, 0, 0, 4, 1, 1, 1, 4, 2, 2, 2, 4, 3, 3, 3, 4],
            [0x23, 0x24, 0x25, 0x26, 0x27, 0x27],
        ),
        17 | 19 => by(Usual, &[0, 1], TWO),
        21 => by(Before, &[1], [0x24, 0x24, 0x24, 0x24, 0x24, 0x23]),
        CAMMY => by(Before, &[0, 2, 3], [0x23, 0x24, 0x25, 0x26, 0x27, 0x23]),
        24 => by(Usual, &[0, 4, 3, 2, 1], [0x23, 0x24, 0x25, 0x26, 0x27, 0x23]),
        BLANKA => by(
            Before,
            &[1, 0, 4, 1, 2, 3, 0, 2, 4, 1, 0, 4, 0, 2, 3, 0],
            [0x24, 0x25, 0x27, 0x23, 0x23, 0x26],
        ),
        MIKA => by(BeforeForLong, &[1, 2, 3, 4], [0x24, 0x25, 0x26, 0x27, 0x25, 0x25]),
        CODY => by(
            BeforeForLong,
            &[0, 3, 3, 3, 3, 3, 0, 3, 3, 0, 3, 0, 0, 3, 0, 0],
            [0x26, 0x26, 0x26, 0x26, 0x23, 0x23],
        ),
        VEGA => by(Usual, &[0, 4, 3, 2, 2], [0x23, 0x25, 0x25, 0x26, 0x27, 0x23]),
        29 => by(
            Usual,
            &[0, 0, 0, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2],
            [0x23, 0x24, 0x25, 0x25, 0x25, 0x25],
        ),
        30 | 31 => by(How::Later, &[0, 1, 2, 3], [0x23, 0x24, 0x25, 0x26, 0x23, 0x24]),
        _ => by(Usual, &[0, 1, 0, 2, 1], THREE),
    }
}

/// What they do at the end (`$5`, `$6` and `$C4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    /// They have won. If not, the time is over, or nobody has.
    pub has_won: bool,
    /// How much of it they have done.
    pub part: u8,
    /// The pose that they have chosen, if they have, from 1 to 6 with a button.
    pub(super) button: u8,
    /// The animation of the pose, once they do it, and how far it is (`$7`).
    pub(super) pose: u8,
    pub(super) step: u8,
    /// Steps left for the next round to be able to start.
    pub(super) left: u8,
}

impl End {
    /// *Cody* comes back after he leaves, with the last button and with the last of his luck (`0x64FB6`).
    fn comes_back(self) -> bool {
        const BUTTON: u8 = 6;
        const LUCK: u8 = 7 + 0xF;
        matches!(self.button, BUTTON | LUCK)
    }

    /// The numbers that the original has for it.
    pub(super) fn numbers(self, character: u8) -> [u8; 2] {
        match poses_of(character).how {
            How::Before | How::BeforeForLong if self.has_won => [
                if character == BLANKA && self.part + self.step != 0 { 0xFF } else { 0 },
                self.part,
            ],
            _ => [self.part, self.step],
        }
    }
}

impl Player {
    /// Starts what they do at the end, if there is nothing else to do: the time is over, or the other one is on the floor
    /// (`0x2ACA0` and `0x2B002`).
    pub(super) fn end_round(&mut self, program: &Memory, other: &Self) -> Result<bool, DataError> {
        const PRICE: u8 = 0x48;
        let has_won = if self.ending.is_time_over {
            if self.shadows.is_some() {
                self.meter = self.meter.saturating_sub(PRICE);
            }
            self.ending.has_won && !self.ending.is_draw
        } else if other.is_dead() && other.is_company_dead {
            true
        } else {
            return Ok(false);
        };
        self.shadows = None;
        if self.ending.is_time_over {
            self.victory = won::BY_TIME;
        } else if self.health != HEALTH {
            self.victory &= !won::PERFECT;
        }
        self.has_posed = has_won;
        let button = if self.ending.is_time_over { 0 } else { self.held_button() };
        self.looks_right = self.wants_right;
        self.start(
            program,
            Action::End(End { has_won, part: 0, button, pose: 0, step: 0, left: 0 }),
            animations::STAND,
        )?;
        Ok(true)
    }

    /// Which button they hold: the punches first, and the weak ones before.
    fn held_button(&self) -> u8 {
        let buttons = (self.inputs[0] >> 8) as u8;
        [0, 1, 2, 4, 5, 6]
            .iter()
            .position(|bit| buttons >> bit & 1 != 0)
            .map_or(0, |at| at as u8 + 1)
    }

    /// Goes on with it for a step.
    pub(super) fn go_on_ending(
        &mut self,
        program: &Memory,
        end: End,
        other: &mut Self,
        random: &mut Random,
        view: &View,
    ) -> Result<(), DataError> {
        let mut end = end;
        let how = if end.has_won { poses_of(self.character.index).how } else { How::Usual };
        let chooses_first = matches!(how, How::Before | How::BeforeForLong);
        // *Cody* only does something special after the last round.
        let is_plain = self.character.index == CODY && !self.ending.is_last;
        if chooses_first && end.part == 0 && end.button == 0 && !is_plain {
            end.step = 1;
            if self.character.index == BLANKA && self.ending.is_time_over {
                // He does not leave it to his luck.
                end.button = 1;
            } else {
                end.button = 1 + 6 + (random.roll() & 0xF);
                self.action = Action::End(end);
                return Ok(());
            }
        }
        if self.character.index == CODY && end.has_won && end.part == 0 && !is_plain {
            const LEAVES: u8 = 0x23;
            // The others are chosen later, as after any other round.
            let mut chosen = end;
            if self.pose(&mut chosen, other, random, view) == LEAVES {
                end = End { part: 2, ..chosen };
                self.harm.holds_view = true;
                self.looks_right = self.wants_right;
                self.action = Action::End(end);
                return self.show(program, LEAVES);
            }
        }
        if end.pose != 0 {
            return self.go_on_posing(program, end, other, random, view);
        }
        let is_waiting = self.ending.is_slow || end.has_won && self.ending.is_covered;
        let shows = match end.part {
            0 => {
                end.part = 2;
                self.looks_right = self.wants_right;
                if self.character.index == MIKA
                    && matches!(end.button, 3 | 4 | 9 | 10 | 13 | 14 | 17 | 18 | 21 | 22)
                {
                    // In two of them she looks at the middle of the view.
                    self.looks_right = self.column().wrapping_sub(view.x) < View::WIDTH / 2;
                }
                Some(animations::STAND)
            }
            2 if is_waiting => None,
            2 => {
                end.part = 4;
                (how != How::Usual && how != How::Later)
                    .then(|| self.pose(&mut end, other, random, view))
            }
            4 if how == How::Usual => {
                let pose = self.pose(&mut end, other, random, view);
                let floats = !matches!((self.character.index, pose), (DHALSIM, 0x24 | 0x27));
                end.part = if floats { 6 } else { 0xC };
                Some(pose)
            }
            4 if how == How::Later => {
                if self.partner.is_some() && end.button == 0 {
                    end.button = 1 + 6 + (random.roll() & 0xF);
                }
                self.pose(&mut end, other, random, view);
                if self.partner.is_some() {
                    self.wait_partner(&mut end);
                } else {
                    end.part = 8;
                }
                None
            }
            _ => return self.go_on_posing(program, end, other, random, view),
        };
        self.action = Action::End(end);
        match shows {
            Some(index) => self.show(program, index),
            None => self.animation.step(program),
        }
    }

    /// Goes on with the pose. In some of them they move.
    fn go_on_posing(
        &mut self,
        program: &Memory,
        mut end: End,
        other: &mut Self,
        random: &mut Random,
        view: &View,
    ) -> Result<(), DataError> {
        let index = self.character.index;
        let is_marked = self.animation.frame.mark != 0;
        let mut goes_on = true;
        self.show_posing(&end);
        if index == ROSE && end.has_won && end.pose != 0x27 && self.animation.frame.mark == 2 {
            self.animation.frame.mark = 0;
            let thing = effects::pose_of_rose(self, end.pose);
            self.made.extend(thing);
        }
        if index != ROSE {
            self.glow_posing(program, &end, other)?;
        }
        if index == ZANGIEF && end.has_won {
            // The original does this twice.
            self.animation.step(program)?;
        }
        match (index, end.pose, end.part, end.step) {
            // *Rolento* blows himself up when nobody else does it.
            _ if !end.has_won => {
                if index == ROLENTO {
                    self.blow_up(program, &mut end)?;
                }
                self.count_end(&mut end, false);
            }
            // *Ryu* and *Ken* go to each other.
            (RYU | KEN, MEETS, _, step) => {
                goes_on = false;
                self.meet_rival(program, &mut end, step, other)?;
            }
            // *Adon* jumps.
            (ADON, 0x24, 4, _) => {
                goes_on = false;
                self.animation.step(program)?;
                if self.animation.frame.mark == 0 {
                    end.part = 6;
                    self.is_in_air = true;
                    [self.motion.y, self.motion.more_y] = [5 << 16, -0x4000];
                }
            }
            (ADON, 0x24, 6, _) => {
                self.y = self.y.wrapping_add(self.motion.y);
                self.motion.y += self.motion.more_y;
                if self.motion.y < 0 && self.row() <= (FLOOR >> 16) as i16 {
                    end.part = 8;
                    self.y = FLOOR;
                    self.is_in_air = false;
                    self.say_on_floor(common::LAND);
                }
                goes_on = !is_marked;
            }
            (ADON, 0x26, 4, _) => {
                const FAR: i32 = 0x2A << 16;
                goes_on = false;
                self.animation.step(program)?;
                if self.animation.frame.mark != 0 {
                    end.part = 6;
                    self.x += if self.looks_right { FAR } else { -FAR };
                }
            }
            (ADON, 0x26, 6, _) => {
                if self.animation.frame.stride != 0 {
                    end.part = 8;
                    self.made.extend(effects::glint::<7, 0x63>(self));
                }
                self.count_end(&mut end, true);
            }
            (ADON, 0x24 | 0x26, 10.., _) => {}
            // For most of those of *Sodom* the next round waits until their animation ends.
            (SODOM, 0x23, 6, _) => {
                end.part = 8;
                goes_on = false;
            }
            (SODOM, 0x24..=0x26, ..) => self.is_done |= self.animation.is_over(),
            // *Rose* steps back, or goes on with another one.
            (ROSE, 0x27, ..) => {
                const STEP: i32 = 8 << 16;
                goes_on = false;
                self.animation.step(program)?;
                if self.animation.frame.mark == 2 {
                    let thing = effects::pose_of_rose(self, end.pose);
                    self.made.extend(thing);
                }
                if self.animation.frame.mark == 3 {
                    self.animation.frame.mark = 0;
                    self.x += if self.looks_right { STEP } else { -STEP };
                }
                self.count_end(&mut end, false);
            }
            (ROSE, 0x26, ..) => {
                const AFTER: u8 = 0x32;
                if self.animation.frame.mark == 3 {
                    goes_on = false;
                    self.show(program, AFTER)?;
                }
                self.count_end(&mut end, false);
            }
            // *M. Bison* trembles in the air.
            (BISON, 0x25, _, 0) => {
                const ABOVE: i32 = 0x20 << 16;
                goes_on = false;
                self.animation.step(program)?;
                if self.animation.frame.mark == 1 {
                    self.glow.kind = 0x3E;
                }
                if self.animation.frame.mark == 2 {
                    self.glow.kind = glows::NONE;
                    end.step = 2;
                    end.button = 0;
                    self.y = FLOOR + ABOVE;
                    self.is_in_air = true;
                }
                self.count_end(&mut end, false);
            }
            (BISON, 0x25, _, _) => {
                /// How much he moves, with two sets for the luck.
                const MOVES: u32 = 0x4_71C2;
                goes_on = false;
                self.animation.step(program)?;
                end.button = (end.button + 1) & 0x3F;
                let set = if random.roll() & 1 != 0 { 0x40 } else { 0 };
                let at = MOVES + 2 * (u32::from(end.button) + set);
                self.y += i32::from(word(program, Memory::encrypted(at))?.cast_signed()) << 8;
                self.count_end(&mut end, false);
            }
            // *Rolento* hangs the other one from a wire, and lets them fall.
            (ROLENTO, 0x24, ..) => {
                self.hang(program, &mut end, other)?;
                self.count_end(&mut end, false);
            }
            // *Dhalsim* floats.
            (DHALSIM, 0x23 | 0x25 | 0x26, part, _) => {
                self.float(&mut end, part);
                self.count_end(&mut end, false);
            }
            // *Vega* takes his mask off.
            (VEGA, 0x25, ..) if end.left == POSE => {
                self.made.push(effects::unmasks(self));
                self.count_end(&mut end, false);
            }
            // *Vega* jumps, with this one.
            (VEGA, 0x26, _, step) => {
                match step {
                    0 if is_marked => {
                        end.step = 2;
                        self.is_in_air = true;
                        self.animation.frame.mark = 0;
                        self.motion = Motion { x: 0, y: 0x6_1000, more_x: 0, more_y: -0x5000 };
                    }
                    2 => {
                        self.fall();
                        if self.row() <= (FLOOR >> 16) as i16 {
                            end.step = 4;
                            self.y = FLOOR | self.y & 0xFFFF;
                            self.animation.steps = 1;
                        } else {
                            goes_on = !is_marked;
                        }
                    }
                    _ => {}
                }
                self.count_end(&mut end, false);
            }
            (SAKURA, 0x25, 4, _) => {
                goes_on = false;
                self.animation.step(program)?;
                if core::mem::take(&mut self.animation.frame.mark) != 0 {
                    self.made.push(effects::thrown_by_sakura(self));
                }
                self.count_end(&mut end, false);
            }
            // *Balrog* throws his gloves away, and they can make him go faster.
            (BALROG, 0x23, part, _) => {
                goes_on = false;
                if part >= 6
                    && (self.animation.frame.mark as i8) < 0
                    && !self.is_alone()
                    && self.pressed != 0
                {
                    self.animation.step(program)?;
                    self.animation.step(program)?;
                }
                self.count_end(&mut end, false);
                self.animation.step(program)?;
                if part < 6 && self.animation.frame.mark != 0 {
                    self.animation.frame.mark = 0;
                    end.part = 6;
                    self.made.extend(effects::gloves(self));
                }
            }
            // *Sakura* has two ways to go on with her first one, again and again.
            (SAKURA, 0x23, 4, _) if self.animation.is_over() => {
                let index = if random.roll() & 3 == 0 { 0x33 } else { 0x32 };
                self.show(program, index)?;
                self.count_end(&mut end, false);
            }
            // *Blanka* starts another one after it, and only then he is done.
            (BLANKA, 0x26, 4, _) => {
                const AFTER: [u8; 16] = [0, 1, 2, 3, 4, 5, 0, 1, 0, 1, 2, 3, 4, 5, 3, 4];
                if self.animation.is_over() {
                    end.part = 6;
                    goes_on = false;
                    end.button = AFTER[usize::from(random.roll() & 0xF)];
                    end.left = 0;
                    self.show(program, 0x31 + end.button)?;
                }
            }
            (BLANKA, 0x26, ..) => {
                // They can make him go faster.
                if self.shadows.is_none() && self.pressed != 0 {
                    self.animation.steps = 1;
                }
                self.is_done = true;
                goes_on = false;
                self.animation.step(program)?;
                if self.animation.frame.mark != 0 {
                    self.animation.frame.mark = 0;
                    self.made.push(effects::fruit(self, end.button, end.left));
                    end.left = end.left.wrapping_add(1);
                }
            }
            // *R. Mika* walks away.
            (MIKA, 0x27, part, _) => goes_on = self.walk_away(program, &mut end, part, view)?,
            // *Cody* too.
            (CODY, 0x23, part, _) => {
                goes_on = self.walk_out(program, &mut end, (part, other), random, view)?
            }
            (30 | 31, _, 6, _) => self.go_on_waiting_partner(&mut end),
            (30 | 31, TOGETHER.., ..) => goes_on = self.pose_together(program, &mut end, view)?,
            // The partners start in the step after they choose.
            (30 | 31, pose, _, 0) => {
                end.step = 2;
                goes_on = false;
                if pose == 0x26 {
                    self.looks_right = false;
                }
                self.show(program, pose.min(0x25))?;
            }
            (KARIN, 0x25, _, 0) => {
                let visit = effects::visits(self, end.button);
                end.step = if visit.is_some() { 2 } else { 0 };
                self.made.extend(visit);
                self.count_end(&mut end, false);
            }
            _ => {
                let counts_down = matches!(index, ADON | GUY | BLANKA | CAMMY);
                if !counts_down
                    || end.part <= 4
                    || index == ADON
                        && end.pose != 0
                        && end.part == 8
                        && matches!(end.pose, 0x24 | 0x26)
                {
                    self.count_end(&mut end, counts_down);
                }
            }
        }
        self.action = Action::End(end);
        if goes_on {
            self.animation.step(program)?;
        }
        if index == ROSE {
            self.glow_posing(program, &end, other)?;
        }
        Ok(())
    }

    /// What falls from them in some of the poses.
    fn show_posing(&mut self, end: &End) {
        use effects::Thing;
        let things: &[Thing] = match (self.character.index, end.has_won, end.pose) {
            _ if self.animation.frame.mark == 0 => return,
            (SODOM, false, _) => &[Thing::Drops],
            (DAN, false, _) => &[Thing::Other],
            (SODOM, _, 0x24) => &[Thing::Stays],
            (SODOM, _, 0x25) => &[Thing::Floats, Thing::FloatsToo],
            (SODOM, _, 0x26) if self.character.style == Style::X => &[Thing::Once],
            (SODOM, _, 0x26) => {
                self.animation.frame.mark = 0;
                self.made.push(effects::puff_at(self, 0xD, [7, 0x47]));
                return;
            }
            (SODOM, _, 0x27) => &[Thing::Bounces, Thing::BouncesToo],
            _ => return,
        };
        self.animation.frame.mark = 0;
        for thing in things {
            self.made.push(effects::falls_off(self, *thing));
        }
    }

    /// The colors of some of the poses.
    fn glow_posing(
        &mut self,
        program: &Memory,
        end: &End,
        other: &mut Self,
    ) -> Result<(), DataError> {
        const HONDA: u8 = 24;
        const PINK: u8 = 0x44;
        if !end.has_won {
            return Ok(());
        }
        let index = self.character.index;
        let frame = &mut self.animation.frame;
        let kind = match (index, end.pose, end.step) {
            // The other one burns while they fall from the wire.
            (ROLENTO, 0x24, 2) if frame.mark == 2 => 0x2E,
            (ROLENTO, 0x24, 4) if frame.mark == 3 => {
                other.glow.kind = glows::BURNS;
                let flames = effects::flames(other, effects::Cause::Wire);
                other.made.extend(flames);
                self.say(common::BURN);
                return Ok(());
            }
            (ROLENTO, 0x24, 6) if other.y.wrapping_add(self.motion.y) < FLOOR => {
                other.glow.kind = glows::NONE;
                glows::NONE
            }
            (ROLENTO, 0x24 | 0x30, _) => return Ok(()),
            (ROLENTO, ..) if frame.mark == 1 => {
                frame.mark = 0;
                let strip = effects::strip(program, self)?;
                self.made.push(strip);
                return Ok(());
            }
            (ROLENTO, ..) if frame.mark == 2 => {
                frame.mark = 0;
                0x2C
            }
            (ZANGIEF, 0x27, _) if frame.stride == 1 => {
                frame.stride = 0;
                self.made.extend(effects::company(self, end.button == 6));
                0x50
            }
            (ZANGIEF, 0x27, _) if frame.stride == 2 => {
                frame.stride = 0;
                self.made.push(effects::around_company(self));
                return Ok(());
            }
            (HONDA, ..) if frame.mark != 0 => {
                frame.mark = 0;
                if other.character.index == BISON {
                    return Ok(());
                }
                PINK
            }
            (CAMMY, ..) | (30 | 31, ..=0x25, _)
                if frame.mark == 1 && end.step != 0 || frame.mark != 0 && index == CAMMY =>
            {
                frame.mark = 0;
                if other.character.index == BISON {
                    return Ok(());
                }
                self.made.push(effects::floating_bison(self));
                PINK
            }
            (AKUMA, ..) if end.part >= 6 && frame.mark == 1 => {
                frame.mark = 0;
                self.shakes = 0x18;
                return Ok(());
            }
            (ROSE, 0x27, _) if frame.mark == 2 => {
                frame.mark = 0;
                0x20
            }
            _ => return Ok(()),
        };
        self.glow.kind = kind;
        Ok(())
    }

    /// *Juni* and *Juli* do the same when both are there. They wait for each other, but not for ever.
    fn wait_partner(&mut self, end: &mut End) {
        const LONGEST: i32 = 0x258 << 16;
        end.part = 6;
        // The original has a table for this, where each one is after the other.
        end.pose = TOGETHER
            + match end.button {
                button @ 1..=6 => (button - 1) % 3,
                luck => luck.wrapping_sub(7) % 3,
            };
        self.motion.x = LONGEST | self.motion.x & 0xFFFF;
    }

    /// *Juni* is who chooses for both, unless one of them has been beaten.
    fn go_on_waiting_partner(&mut self, end: &mut End) {
        const JUNI: u8 = 30;
        const ALONE: u8 = 0x23;
        self.motion.x -= 1 << 16;
        if self.motion.x < 0 {
            end.part = 8;
            end.pose = ALONE;
            return;
        }
        let Some(partner) = &mut self.partner else { return };
        if partner.is_dead() {
            end.part = 8;
        } else if self.character.index == JUNI
            && let Action::End(theirs) = &mut partner.action
            && theirs.has_won
            && theirs.pose != 0
        {
            theirs.pose = end.pose;
            theirs.part = 8;
            end.part = 8;
        }
    }

    /// What they do together (`0x6EEBA`). It says whether the animation goes on.
    fn pose_together(
        &mut self,
        program: &Memory,
        end: &mut End,
        view: &View,
    ) -> Result<bool, DataError> {
        const JUNI: u8 = 30;
        const LEAVES: u8 = 0x58;
        const COMES: u8 = 0x59;
        const STAYS: u8 = 0x27;
        let is_juni = self.character.index == JUNI;
        let is_over = self.animation.is_over();
        match (end.pose, end.step) {
            (TOGETHER, 0) => {
                let is_first =
                    self.partner.as_ref().is_none_or(|one| self.column() >= one.column());
                end.step = 2;
                self.looks_right = false;
                self.show(program, if is_first { 0x25 } else { 0x26 })?;
            }
            (TOGETHER, _) | (_, 6) => {
                self.count_end(end, false);
                return Ok(true);
            }
            (_, 0) => {
                end.step = 2;
                self.show_from(program, List::Third, LEAVES)?;
            }
            _ if !is_over => return Ok(true),
            (pose, 2) => {
                let column = match (pose == TOGETHER + 1, is_juni) {
                    (true, true) => 0xA0,
                    (false, true) => 0xE8,
                    (true, false) => 0xE0,
                    (false, false) => 0x98,
                };
                end.step = 4;
                self.x = i32::from(view.x + column) << 16 | self.x & 0xFFFF;
                self.looks_right = !is_juni;
                self.show_from(program, List::Third, COMES)?;
            }
            _ => {
                end.step = 6;
                self.show(program, STAYS)?;
            }
        }
        Ok(false)
    }

    /// One step less to be done. For some of them it is another part then.
    fn count_end(&mut self, end: &mut End, changes: bool) {
        let is_later = changes || end.has_won && matches!(self.character.index, BALROG | 30 | 31);
        if end.left != 0 {
            end.left -= 1;
            self.is_done |= end.left == 0 && !is_later;
        } else if is_later {
            self.is_done = true;
            end.part += if changes { 2 } else { 0 };
        }
    }

    /// `0x4F4AE`.
    fn blow_up(&mut self, program: &Memory, end: &mut End) -> Result<(), DataError> {
        const BURNS: u8 = 0x13;
        const LIES: u8 = 0x14;
        const BOUNCES: u8 = 0x15;
        const RESTS: u8 = 0x16;
        /// Steps on the floor before bouncing.
        const FLAT: u8 = 4;
        let mark = self.animation.frame.mark;
        match end.step {
            0 | 2 | 4 if mark == end.step / 2 + 1 => {
                self.animation.frame.mark = 0;
                match end.step {
                    0 => self.made.push(effects::bomb(self, effects::Falls::OnHim)),
                    2 => self.glow.kind = 0x2E,
                    _ => {
                        let flames = effects::flames(self, effects::Cause::Wire);
                        self.made.extend(flames);
                        self.say(common::BURN);
                        self.motion = Motion { x: 0, y: 0x5_C000, more_x: 0, more_y: -0x5400 };
                        self.is_in_air = true;
                        self.glow.kind = glows::BURNS;
                        self.show_own(program, BURNS)?;
                    }
                }
                end.step += 2;
            }
            6 | 10 => {
                self.y = self.y.wrapping_add(self.motion.y);
                self.motion.y += self.motion.more_y;
                if self.row() < (FLOOR >> 16) as i16 {
                    self.is_in_air = false;
                    self.y = FLOOR;
                    if end.step == 6 {
                        self.glow.kind = glows::NONE;
                        end.button = FLAT;
                    }
                    self.show_own(program, if end.step == 6 { LIES } else { RESTS })?;
                    end.step += 2;
                }
            }
            8 => {
                end.button -= 1;
                if end.button == 0 {
                    end.step = 10;
                    self.is_in_air = true;
                    [self.motion.y, self.motion.more_y] = [0x2_8000, -0x4800];
                    self.show_own(program, BOUNCES)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// `0x4F2AC`.
    fn hang(&mut self, program: &Memory, end: &mut End, other: &mut Self) -> Result<(), DataError> {
        const HELD: u8 = 0x13;
        const LIES: u8 = 0x14;
        const BOUNCES: u8 = 0x15;
        const RESTS: u8 = 0x16;
        /// Steps on the floor before bouncing.
        const FLAT: u8 = 4;
        let mark = self.animation.frame.mark;
        match end.step {
            0 | 2 | 4 if mark == end.step / 2 + 1 => {
                if end.step == 0 {
                    self.made.push(effects::bomb(self, effects::Falls::OnThem));
                }
                if end.step == 4 {
                    [self.motion.y, self.motion.more_y] = [0x5_C000, -0x5400];
                    other.is_in_air = true;
                    other.show_own(program, HELD)?;
                }
                end.step += 2;
                self.animation.frame.mark = 0;
            }
            6 | 10 => {
                other.y = other.y.wrapping_add(self.motion.y);
                self.motion.y += self.motion.more_y;
                if other.row() < (FLOOR >> 16) as i16 {
                    other.is_in_air = false;
                    other.y = FLOOR;
                    end.button = FLAT;
                    other.show_own(program, if end.step == 6 { LIES } else { RESTS })?;
                    end.step += 2;
                } else {
                    other.animation.step(program)?;
                }
            }
            8 => {
                end.button -= 1;
                if end.button == 0 {
                    end.step = 10;
                    other.is_in_air = true;
                    [self.motion.y, self.motion.more_y] = [0x2_8000, -0x4800];
                    other.show_own(program, BOUNCES)?;
                } else {
                    other.animation.step(program)?;
                }
            }
            12 => other.animation.step(program)?,
            _ => {}
        }
        Ok(())
    }

    /// Up and down (`0x53E7E`).
    fn float(&mut self, end: &mut End, part: u8) {
        const FAST: i32 = 0x1_8000;
        const SLOWER: i32 = 0x2000;
        match part {
            6 if self.animation.frame.mark == 1 => {
                end.part = 8;
                [self.motion.y, self.motion.more_y] = [FAST, -SLOWER];
            }
            8 | 10 => {
                self.y = self.y.wrapping_add(self.motion.y);
                self.motion.y += self.motion.more_y;
                if part == 8 && self.motion.y < 0 {
                    end.part = 10;
                    [self.motion.y, self.motion.more_y] = [-FAST, SLOWER];
                } else if part == 10 && self.motion.y >= 0 {
                    end.part = 8;
                    [self.motion.y, self.motion.more_y] = [FAST, -SLOWER];
                }
            }
            _ => {}
        }
    }

    /// `0x61C94`. Says whether the animation still has to go on.
    fn walk_away(
        &mut self,
        program: &Memory,
        end: &mut End,
        part: u8,
        view: &View,
    ) -> Result<bool, DataError> {
        const SPEED: i32 = 3 << 16;
        const GOES: u8 = 0x40;
        /// A friend comes from out of the view with this speed, to be as near as this, and helps her in some steps.
        const SPEED_OF_FRIEND: i16 = 5;
        const NEAR: i16 = 0x20;
        const HELPS: i16 = 21;
        /// How far from the view she stops, to the left and to the right.
        const FAR: core::ops::Range<i16> = -0x100..0x280;
        match part {
            4 => {
                let x = self.column().wrapping_sub(view.x);
                let far = if self.looks_right { 0x240 - x } else { x + 0x60 };
                let walks = (far - NEAR + SPEED_OF_FRIEND - 1) / SPEED_OF_FRIEND;
                end.step += 1;
                if i16::from(end.step) >= walks + HELPS {
                    end.part = 6;
                }
            }
            6 => {
                end.part = 8;
                self.harm.holds_view = true;
                // She starts backwards.
                self.motion.x = if self.looks_right { -SPEED } else { SPEED };
                self.show(program, GOES)?;
                return Ok(false);
            }
            8 => {
                self.count_end(end, false);
                self.animation.step(program)?;
                if self.animation.frame.mark != 0 {
                    end.part = 10;
                    self.looks_right = !self.looks_right;
                    self.x += self.motion.x;
                }
                return Ok(false);
            }
            _ => {
                self.count_end(end, false);
                self.x += self.motion.x;
                if !FAR.contains(&self.column().wrapping_sub(view.x)) {
                    self.motion.x = 0;
                }
            }
        }
        Ok(true)
    }

    /// A car takes him away (`0x65026`). Says whether the animation still has to go on.
    fn walk_out(
        &mut self,
        program: &Memory,
        end: &mut End,
        (part, other): (u8, &Self),
        random: &mut Random,
        view: &View,
    ) -> Result<bool, DataError> {
        match part {
            2 | 4 => {
                self.animation.step(program)?;
                if self.animation.frame.mark != 0 {
                    end.part += 2;
                    self.looks_right = !self.looks_right;
                    self.animation.frame.mark = 0;
                    if part == 4 {
                        [self.motion.x, self.motion.more_x] = [4 << 16, 0x4000];
                        self.doing.more[TOLD] = 0;
                        self.made.push(effects::car(self));
                    }
                }
                Ok(false)
            }
            6 => {
                self.x += if self.looks_right { self.motion.x } else { -self.motion.x };
                self.motion.x += self.motion.more_x;
                if !(-0x40..=0x1C0).contains(&self.column().wrapping_sub(view.x)) {
                    end.part = 8;
                    self.is_done = true;
                }
                Ok(true)
            }
            _ if end.comes_back() => self.walk_back(program, end, (part, other), random, view),
            _ => {
                let out = if self.looks_right { 0x1C0 } else { -0x40 };
                self.x = i32::from(view.x + out) << 16 | self.x & 0xFFFF;
                Ok(true)
            }
        }
    }

    /// He comes back to the middle once the car has gone, and hits it when it comes back too (`0x65118`).
    fn walk_back(
        &mut self,
        program: &Memory,
        end: &mut End,
        (part, other): (u8, &Self),
        random: &mut Random,
        view: &View,
    ) -> Result<bool, DataError> {
        const SPEED: i32 = 0xC << 16;
        const MIDDLE: i16 = 0xC0;
        const STAYS: u8 = 0xFF;
        match part {
            8 => {
                if self.doing.more[TOLD] != 0 {
                    end.part = 0xA;
                    self.looks_right = !self.looks_right;
                    self.motion = Motion { x: self.ahead(SPEED), ..Motion::default() };
                    self.made.push(effects::car_that_comes_back(self));
                }
                return Ok(false);
            }
            0xA => {
                self.x += self.motion.x;
                let left = view.x.wrapping_add(MIDDLE).wrapping_sub(self.column());
                if (left < 0) != (self.motion.x < 0) {
                    end.part = 0xC;
                    self.looks_right = !self.looks_right;
                    self.show(program, 0xA)?;
                    return Ok(false);
                }
            }
            0xC if self.animation.is_over() => {
                end.part = 0xE;
                end.step = 0;
                self.show_from(program, List::Fourth, 0x1F)?;
                return Ok(false);
            }
            0xE => {
                let hit = self.animation.frame.attack;
                if hit != 0 && end.step == 0 {
                    end.step = 1;
                    self.made.push(effects::light(program, self, other, hit, random)?);
                    self.whitens = true;
                }
                if self.animation.steps == STAYS {
                    end.part = 0x10;
                    self.animation.steps = 1;
                }
            }
            0x10 if self.animation.is_over() => {
                end.part = 0x12;
                self.show(program, 0x26)?;
                return Ok(false);
            }
            _ => {}
        }
        Ok(true)
    }

    /// The animation of the pose.
    fn pose(&mut self, end: &mut End, other: &Self, random: &mut Random, view: &View) -> u8 {
        const SHAME: u8 = 0x78;
        const LOST: u8 = 0x28;
        const NOBODY_WON: u8 = 0x29;
        const LOST_WITHOUT_MASK: u8 = 0x31;
        let index = self.character.index;
        if !end.has_won {
            end.left = SHAME;
            if index == AKUMA {
                self.looks_right = other.looks_right;
            }
            return if self.ending.is_draw {
                NOBODY_WON
            } else if index == VEGA && !self.has_mask {
                LOST_WITHOUT_MASK
            } else {
                LOST
            };
        }
        if self.asks_for_rival(end.button, other) {
            if self.can_meet_rival(other) {
                const WALKS: u8 = 2;
                const SPEED: i32 = 3 << 16;
                end.pose = MEETS;
                end.left = POSE;
                end.step = 0;
                self.looks_right = other.column() as u16 >= self.column() as u16;
                self.motion = Motion { x: self.ahead(SPEED), ..Motion::default() };
                return WALKS;
            }
            end.button = 1 + 6 + (random.roll() & 0xF);
        }
        let poses = poses_of(index);
        let is_whole = self.health == WHOLE;
        let pose = match end.button {
            _ if index == CODY && !self.ending.is_last => 0x26,
            0 if index == RYU && self.counts[0] != 0 => 0x26,
            _ if index == CHUN_LI && is_whole => 0x23,
            _ if index == ZANGIEF && other.character.index == BLANKA => 0x23,
            button @ 1..=6 => poses.buttons[usize::from(button) - 1],
            0 if index == ROSE => match self.health {
                ..0x1C => 0x23,
                0x1C..0x38 => 0x24,
                0x38..0x54 => 0x25,
                0x54..0x70 => 0x26,
                WHOLE => 0x27,
                _ => 0x33,
            },
            0 if index == DAN => self.pose_of_dan(other, random),
            0 if index == CHUN_LI || GEN.contains(&index) => {
                poses.luck[usize::from(view.steps & 0xF)]
            }
            0 if index == SODOM => {
                let luck = random.roll() & 0x3F;
                // The first one is much more seldom than the others.
                poses.luck[if luck == 0 { 4 } else { usize::from(luck & 0xF) }]
            }
            luck => {
                let luck = if luck == 0 { random.roll() & 0xF } else { luck - 7 };
                if index == KARIN {
                    end.button = 7 + luck;
                }
                poses.luck[usize::from(luck)]
            }
        };
        let pose = match index {
            ROLENTO if pose == 0x24 && self.ending.is_time_over => 0x30,
            // One of those of *Birdie* is only for who plays alone.
            BIRDIE if end.button == 6 && !(self.is_alone() || other.is_alone()) => 0x26,
            SODOM if self.character.style == Style::X && pose >= 0x26 => 0x26,
            VEGA if !self.has_mask && pose == 0x25 => 0x24,
            _ => pose,
        };
        end.pose = pose;
        end.left = POSE;
        end.step = 0;
        if index == MIKA {
            let helpers = effects::helpers(self, pose);
            self.made.extend(helpers);
        }
        pose
    }

    /// Whether *Ryu* or *Ken* wants to end with the other one: they hold a button for it, or it is what happens to a person who does
    /// not hold any against another person, or to the computer (`0x34026` and `0x35B3C`).
    fn asks_for_rival(&self, button: u8, other: &Self) -> bool {
        match (self.character.index, button) {
            (RYU, 5) | (KEN, 4) => true,
            (RYU, 0) => self.counts[0] == 0 && !other.is_alone(),
            (KEN, 0) => other.is_alone(),
            _ => false,
        }
    }

    /// It is only seen at the end of a match, when they are not too near.
    fn can_meet_rival(&self, other: &Self) -> bool {
        const NEAR: u16 = 0x70;
        const FAR: u16 = 0x100;
        let apart = other.column().wrapping_sub(self.column()).unsigned_abs();
        let is_time = match self.character.index {
            RYU => other.character.index == KEN && self.ending.is_last && self.meter == 0,
            _ => other.character.index == RYU && self.ending.is_final && apart <= FAR,
        };
        is_time
            && !self.ending.is_time_over
            && self.looks_right != other.looks_right
            && apart > NEAR
    }

    /// One of them walks to the other one, and then both do something together (`0x34166` and `0x35C72`).
    fn meet_rival(
        &mut self,
        program: &Memory,
        end: &mut End,
        step: u8,
        other: &mut Self,
    ) -> Result<(), DataError> {
        const NEAR: i16 = 0x50;
        const HELPS: u8 = 0x31;
        const IS_HELPED: u8 = 0x32;
        if step != 0 {
            self.count_end(end, false);
            self.animation.step(program)?;
            other.animation.step(program)?;
        } else if other.column().wrapping_sub(self.column()).unsigned_abs() > NEAR as u16 {
            self.x = self.x.wrapping_add(self.motion.x);
            self.animation.step(program)?;
        } else {
            let away = if self.looks_right { -NEAR } else { NEAR };
            self.x = i32::from(other.column() + away) << 16 | self.x & 0xFFFF;
            end.step = 2;
            self.show(program, HELPS)?;
            other.show(program, IS_HELPED)?;
        }
        Ok(())
    }

    /// *Dan* has another one for some of the others, and a very rare one (`0x4D072`).
    fn pose_of_dan(&self, other: &Self, random: &mut Random) -> u8 {
        const SAD: u8 = 0x23;
        const OTHERS: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 3, 1, 1, 3, 1, 1];
        const WELL: [u8; 16] = [0, 0, 1, 0, 0, 0, 1, 0, 1, 1, 3, 1, 1, 1, 1, 1];
        const BADLY: [u8; 32] = [
            0, 1, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0,
            1, 0, 1,
        ];
        const NEARLY_WHOLE: i16 = 0x80;
        let is_rival = matches!(other.character.index, SAGAT | BLANKA);
        if !is_rival && self.health >= WHOLE && random.roll() & 0x3F == 0 {
            return SAD + 2;
        }
        let luck = usize::from(random.roll() & 0x1F);
        SAD + if is_rival {
            OTHERS[luck & 0xF]
        } else if self.health >= NEARLY_WHOLE {
            WELL[luck & 0xF]
        } else {
            BADLY[luck]
        }
    }

    /// They cannot do anything else, as they have fallen for the last time.
    pub(super) fn is_dead(&self) -> bool {
        self.action == Action::Hurt(super::Hurt::Dead)
    }

    /// Nobody else waits for them (`$AB`).
    pub(super) fn stop_freezing(&mut self) {
        self.doing.is_freezing = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests, *};
    use crate::alpha::fight::Fight;

    /// *Ryu* and *Ken* after the last blow of a match that the first one has won, so far from each other.
    fn last_blow(program: &Memory, [winner, loser]: [u8; 2], apart: i32) -> Fight {
        let mut fight = tests::start(program);
        let [first, second] = &mut *fight.players;
        (first.character.index, second.character.index) = (winner, loser);
        second.x = first.x + (apart << 16);
        first.ending.is_last = true;
        first.ending.is_final = true;
        first.meter = 0;
        fight
    }

    #[test]
    fn ryu_and_ken_only_meet_when_there_is_room_for_it() {
        let program = tests::program();
        let can = |who, apart| {
            let fight = last_blow(&program, who, apart);
            fight.players[0].can_meet_rival(&fight.players[1])
        };
        assert_eq!(
            [0x70, 0x71, 0x100, 0x101].map(|far| can([RYU, KEN], far)),
            [false, true, true, true]
        );
        assert_eq!(
            [0x70, 0x71, 0x100, 0x101].map(|far| can([KEN, RYU], far)),
            [false, true, true, false]
        );
        assert!(!can([KEN, KEN], 0x90));
        let mut fight = last_blow(&program, [KEN, RYU], 0x90);
        fight.players[0].ending.is_final = false;
        assert!(!fight.players[0].can_meet_rival(&fight.players[1]), "there are more matches");
    }

    #[test]
    fn ryu_and_ken_have_a_button_to_meet() {
        let program = tests::program();
        let fight = last_blow(&program, [KEN, RYU], 0x90);
        let [ken, ryu] = &*fight.players;
        let asked = |one: &Player, other| {
            (1..=6).filter(|button| one.asks_for_rival(*button, other)).sum::<u8>()
        };
        assert_eq!([asked(ken, ryu), asked(ryu, ken)], [4, 5]);
    }

    #[test]
    fn who_wins_walks_to_the_rival_and_then_both_do_the_same() {
        let program = tests::program();
        let mut fight = last_blow(&program, [KEN, RYU], 0x90);
        let [ken, ryu] = &mut *fight.players;
        ken.motion.x = 3 << 16;
        let mut end = End { has_won: true, part: 4, button: 4, pose: MEETS, step: 0, left: POSE };
        let mut steps = 0;
        while end.step == 0 {
            ken.meet_rival(&program, &mut end, 0, ryu).unwrap();
            steps += 1;
            assert!(steps < 0x40, "they never meet");
        }
        // From 0x90 to 0x50, three at a time, and one more to stop there.
        assert_eq!((steps, ryu.column() - ken.column()), (23, 0x50));
        assert_eq!(end.left, POSE, "it is only counted from then on");
        ken.meet_rival(&program, &mut end, 2, ryu).unwrap();
        assert_eq!(end.left, POSE - 1);
    }

    /// How many effects are left after so many steps of a pose that has them.
    fn left_after(
        steps: usize,
        character: u8,
        effects: impl IntoIterator<Item = effects::Effect>,
    ) -> [usize; 2] {
        let program = tests::program();
        let mut fight = tests::start(&program);
        fight.players[0].character.index = character;
        let end = End { has_won: true, part: 4, button: 1, pose: 0x25, step: 2, left: POSE };
        fight.players[0].action = Action::End(end);
        fight.players[0].made.extend(effects);
        fight.collect_effects();
        let before = fight.effects.count();
        for _ in 0..steps {
            fight.players[0].action = Action::End(end);
            fight.step(&program, Default::default()).unwrap();
        }
        [before, fight.effects.count()]
    }

    #[test]
    fn the_friends_of_mika_go_past_or_stay() {
        let program = tests::program();
        let by = &tests::start(&program).players[0];
        let come = |pose| left_after(600, 0, effects::helpers(by, pose));
        assert_eq!([come(0x25), come(0x26)], [[2, 0], [2, 2]]);
        assert_eq!(come(0x27)[0], 3);
        assert_eq!(come(0x23), [0, 0]);
    }

    #[test]
    fn vega_has_the_mask_in_his_hand_for_all_of_the_pose() {
        let program = tests::program();
        let by = &tests::start(&program).players[0];
        assert_eq!(left_after(100, 0, [effects::unmasks(by)]), [1, 1]);
    }

    #[test]
    fn cody_only_comes_back_with_the_last_button_or_the_last_luck() {
        let end = |button| End { has_won: true, part: 8, button, pose: 0x23, step: 0, left: POSE };
        assert!((0..=22).filter(|button| end(*button).comes_back()).eq([6, 22]));
    }

    #[test]
    fn cody_waits_for_the_car_to_go_and_runs_back_to_the_middle() {
        let program = tests::program();
        let mut fight = tests::start(&program);
        let view = fight.view;
        let mut random = fight.random;
        let [cody, other] = &mut *fight.players;
        cody.looks_right = true;
        cody.x = i32::from(view.x + 0x1C8) << 16;
        let mut end = End { has_won: true, part: 8, button: 6, pose: 0x23, step: 0, left: POSE };
        let mut go = |cody: &mut Player, end: &mut End| {
            let part = end.part;
            cody.walk_out(&program, end, (part, other), &mut random, &view).unwrap()
        };
        assert!(!go(cody, &mut end), "he is still");
        assert_eq!((end.part, cody.made.len()), (8, 0));
        cody.doing.more[TOLD] = 1;
        go(cody, &mut end);
        assert_eq!((end.part, cody.looks_right, cody.made.len()), (0xA, false, 1));
        let steps = (1..).find(|_| {
            go(cody, &mut end);
            end.part == 0xC
        });
        // From 0x1C8 to 0xC0, twelve at a time.
        assert_eq!((steps, cody.column() - view.x), (Some(22), 0xC0));
        assert!(cody.looks_right);
    }

    #[test]
    fn the_waves_of_the_biggest_ball_go_a_little_and_end() {
        let program = tests::program();
        let by = &tests::start(&program).players[0];
        let left = |steps| left_after(steps, 0, effects::waves_of_ball(by));
        assert!(by.looks_right);
        // One to start, one for each column, and one more to be left.
        assert_eq!([left(0x21), left(0x22), left(0x23)], [[2, 2], [2, 2], [2, 0]]);
    }
}

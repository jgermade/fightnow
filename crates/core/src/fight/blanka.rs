//! What only Blanka does. All that he does is an attack with a number, also his special moves: the
//! electricity, the roll and the bite.

use super::{
    Attack, Effect, Fighter, HurtPhase, State, ThrowPhase, Wall, World,
    attack::Area,
    fighter::Grip,
    hit::{self, reaction},
    input,
};
use crate::{DataError, animation::Pose, rng::Rng, rom::Program, sound::orders};

/// The animation of each number.
const MOVES: u32 = 0x6_C5AA;
/// Attacks by button: standing, crouching, jumping straight up and jumping to a side. For each one,
/// up to which distance it is the close one, its sound, and the numbers of the close and far ones.
const ATTACKS: u32 = 0x3_19B8;
const CROUCHING: u32 = 1;
const JUMPING: u32 = 2;
/// Numbers of the moves with something more than an animation.
const CLOSE_HIGH_PUNCH: u16 = 0;
const LOW_PUNCHES: [u16; 2] = [0x04, 0x0A];
const CROUCHED_LOW_PUNCH: u16 = 0x28;
const HEADBUTT: u16 = 0x3C;
/// One for each strength.
const ELECTRICITY: [u16; 3] = [0x3E, 0x40, 0x42];
const BITE: u16 = 0x44;
const ROLL: [u16; 3] = [0x46, 0x48, 0x4A];
const VICTORIES: [u16; 2] = [0x76, 0x78];
const BITE_END: u16 = 0x7A;

/// Steps that away has to be held. When it is let go it takes longer.
const CHARGE: u8 = 60;
const CHARGE_AGAIN: u8 = 70;
/// How many steps can pass from there to the opposite direction, one of 32.
const RELEASE_WAITS: u32 = 0x3_1596;
const ROLL_SPEEDS: [i16; 3] = [0x600, 0x800, 0xA00];
/// Speeds and gravity after hitting somebody with it.
const REBOUND: (i16, i16) = (0x200, 0xA00);
const REBOUND_GRAVITY: i16 = 0x80;
/// Steps of the roll before it moves, and after that.
const ROLL_STEPS: [u8; 2] = [10, 40];

/// Steps that can pass between two presses of each punch, and how many of them it takes.
const PRESS_WAITS: [u8; 3] = [15, 10, 5];
const PRESSES: u8 = 10;
/// Steps that the electricity goes on without pressing, and with how many left the button of each
/// strength makes it start again.
const ELECTRICITY_STEPS: u8 = 15;
const ELECTRICITY_LEFT: [u8; 3] = [0, 5, 10];
const ELECTRICITY_SOUND: u16 = 0x87;
const ELECTRICITY_SOUND_STEPS: u8 = 8;
/// The random numbers that give a roll or the electricity by luck.
const LUCKY_ROLL: u16 = 0xFF;
const LUCKY_ELECTRICITY: u16 = 0x1FF;

/// Steps from the start of an attack in which a roll can replace it.
const CANCEL_STEPS: u8 = 5;
const HEADBUTT_DISTANCE: u16 = 0x60;
const BITE_AREA: Area = [-32, 53, 32, 16];
/// Entries of the table of damage for the first bite and the others.
const BITE_DAMAGE: [u8; 2] = [7, 10];
const BITE_SOUND: u16 = 0x27;
const BITE_PAUSE: u8 = 12;
/// The most steps it takes.
const BITE_STEPS: u8 = 0x82;
/// The efforts of the opponent to get away and of Blanka to bite again, and their random changes.
const EFFORTS: (i16, i16) = (0x23, 0x0C);
const EFFORT_CHANGES: (u32, u32) = (0x3B36, 0x3B56);
/// Displacements of who he bites.
const BITE_HOLDS: u32 = 0x9_3974;

/// Poses after winning one and two rounds: which of 16 random numbers choose the second one.
const SECOND_POSE: [u16; 2] = [0x0007, 0xFFF8];

/// What the original keeps for his moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Blanka {
    /// The number of what he is doing, and which part of it.
    number: u16,
    phase: u8,
    charge: ChargePhase,
    /// Steps left of it.
    wait: u8,
    /// Less with time: how strong the punch of a roll can still be.
    reach: u8,
    /// For each punch, steps left until its presses are forgotten, and how many.
    presses: [(u8, u8); 3],
    /// Drawn when a punch is pressed.
    luck: u16,
    /// Steps since the attack started.
    steps: u8,
    /// The buttons of the attack, and whether they start another one.
    buttons: u16,
    repeats: bool,
    /// The roll has hit somebody.
    rebounds: bool,
    timer: u8,
    sound_timer: u8,
    /// See [`EFFORTS`]. The last one is where his own starts again.
    efforts: (i16, i16),
    own_effort: i16,
    has_bitten: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChargePhase {
    Holding,
    Charged,
    /// The direction is no longer held.
    Released,
    /// The opposite one came. Only the button is missing.
    Button,
}

impl Default for Blanka {
    fn default() -> Self {
        Self {
            number: 0,
            phase: 0,
            charge: ChargePhase::Holding,
            wait: CHARGE,
            reach: 0,
            presses: [(1, 0); 3],
            luck: 0,
            steps: 0,
            buttons: 0,
            repeats: false,
            rebounds: false,
            timer: 0,
            sound_timer: 0,
            efforts: (0, 0),
            own_effort: 0,
            has_bitten: false,
        }
    }
}

impl Blanka {
    fn end_charge(&mut self) {
        (self.charge, self.wait) = (ChargePhase::Holding, CHARGE);
    }

    /// Follows the direction for a roll (`0x31536`).
    fn follow_charge(
        &mut self,
        program: &Program,
        rng: &mut Rng,
        direction: u16,
    ) -> Result<(), DataError> {
        let away = direction & input::RIGHT != 0;
        match self.charge {
            ChargePhase::Holding => {
                self.reach = 0;
                if away {
                    self.wait = self.wait.wrapping_sub(1);
                    if self.wait == 0 {
                        self.charge = ChargePhase::Charged;
                    }
                } else {
                    self.wait = CHARGE_AGAIN;
                }
            }
            ChargePhase::Charged if away => {}
            ChargePhase::Charged => {
                self.charge = ChargePhase::Released;
                self.wait = byte(program, RELEASE_WAITS + u32::from(rng.next() % 32))?;
            }
            ChargePhase::Released if direction & input::LEFT != 0 => {
                (self.charge, self.wait, self.reach) = (ChargePhase::Button, 8, 6);
            }
            ChargePhase::Released => {
                self.wait = self.wait.wrapping_sub(1);
                if self.wait == 0 {
                    self.end_charge();
                }
            }
            ChargePhase::Button => {
                self.wait -= 1;
                if self.wait == 0 {
                    (self.wait, self.reach) = (4, self.reach - 2);
                    if self.reach == 0 {
                        self.end_charge();
                    }
                }
            }
        }
        Ok(())
    }

    /// Counts the presses for the electricity (`0x31602`).
    fn count_presses(&mut self, pressed: u16) {
        for (strength, (left, count)) in self.presses.iter_mut().enumerate() {
            if pressed & input::attack(false, strength as u8) != 0 {
                (*left, *count) = (PRESS_WAITS[strength], count.wrapping_add(1));
            } else {
                *left = left.wrapping_sub(1);
                if *left == 0 {
                    (*left, *count) = (PRESS_WAITS[strength], 0);
                }
            }
        }
    }
}

fn byte(program: &Program, address: u32) -> Result<u8, DataError> {
    program.u8(address).ok_or(DataError { address })
}

/// Which button goes first, from the weakest punch to the strongest kick.
fn first_button(buttons: u16) -> Option<u32> {
    let buttons = buttons & input::ATTACKS;
    let place = |bit: u32| if bit >= 8 { bit - 5 } else { bit - 4 };
    (buttons != 0).then(|| place(buttons.trailing_zeros()))
}

/// How much somebody tries to get away or to go on, by what they press (`0x3BA8`).
fn effort(last: u16, pressed: u16) -> i16 {
    let stick = last & input::DIRECTIONS == 0 && pressed & input::DIRECTIONS != 0;
    3 * i16::from(stick) + i16::from(pressed & input::ATTACKS != 0)
}

impl Fighter {
    /// Follows the stick and the punches (`0x31464`).
    pub(super) fn follow_blanka(&mut self, world: &mut World) -> Result<(), DataError> {
        let buttons = world.buttons;
        self.blanka.follow_charge(world.program, world.rng, buttons.mirrored)?;
        self.blanka.count_presses(buttons.pressed);
        if buttons.pressed & input::PUNCHES != 0 {
            let numbers = [world.rng.next(), world.rng.next()];
            self.blanka.luck = u16::from_be_bytes(numbers) & LUCKY_ELECTRICITY;
        }
        Ok(())
    }

    /// Shows a move at an offset of its animation.
    fn show_move(&mut self, program: &Program, number: u16, offset: u16) -> Result<(), DataError> {
        let address = MOVES + u32::from(number);
        let start = program.i16(address).ok_or(DataError { address })?;
        let start = MOVES.wrapping_add_signed(start.into());
        self.pose = Pose::read(program, start + u32::from(offset))?;
        self.timer = self.pose.duration;
        Ok(())
    }

    fn start_move(&mut self, program: &Program, number: u16) -> Result<(), DataError> {
        self.blanka.number = number;
        (self.blanka.steps, self.blanka.rebounds) = (0, false);
        self.show_move(program, number, 0)
    }

    /// Starts a roll, if he can (`0x31624`).
    fn roll(&mut self, world: &World) -> Result<bool, DataError> {
        let punches = (world.buttons.pressed | world.buttons.released) & input::PUNCHES;
        if punches == 0 {
            return Ok(false);
        }
        let strength = input::strength(punches);
        let ready = 2 * strength + 2 <= self.blanka.reach || self.blanka.luck == LUCKY_ROLL;
        if !ready || !self.is_free(world) {
            return Ok(false);
        }
        self.velocity.0 = self.mirrored(-ROLL_SPEEDS[usize::from(strength)]);
        self.start_move(world.program, ROLL[usize::from(strength)])?;
        Ok(true)
    }

    /// Starts the electricity, if he can (`0x31684`).
    fn electrify(&mut self, world: &World) -> Result<bool, DataError> {
        let blanka = &self.blanka;
        let lucky = blanka.luck == LUCKY_ELECTRICITY;
        let strength = (0..3).find(|&strength| {
            let pressed = world.buttons.pressed & input::attack(false, strength) != 0;
            pressed && (blanka.presses[usize::from(strength)].1 >= PRESSES || lucky)
        });
        let Some(strength) = strength else { return Ok(false) };
        if !self.is_free(world) {
            return Ok(false);
        }
        (self.blanka.phase, self.blanka.sound_timer) = (0, 1);
        self.start_move(world.program, ELECTRICITY[usize::from(strength)])?;
        Ok(true)
    }

    /// Starts the attack of a button, from one of the lists of [`ATTACKS`] (`0x31940`).
    fn use_button(&mut self, world: &mut World, list: u32) -> Result<bool, DataError> {
        let blanka = &mut self.blanka;
        let again = core::mem::take(&mut blanka.repeats);
        let buttons = if again { blanka.buttons } else { world.buttons.pressed & input::ATTACKS };
        let Some(button) = first_button(buttons) else { return Ok(false) };
        blanka.buttons = buttons;
        let program = world.program;
        let list = ATTACKS + 4 * list;
        let address = program.u32(list).ok_or(DataError { address: list })? + 4 * button;
        let entry = program.bytes::<4>(address).ok_or(DataError { address })?;
        let [distance, sound, close, far] = entry;
        let near = world.distance as u16 <= distance as i8 as u16;
        world.sounds.push(orders::SWING + u16::from(sound) - 1);
        self.start_move(program, if near { close } else { far }.into())?;
        Ok(true)
    }

    /// Chooses an attack standing (`0x313E2`).
    pub(super) fn blanka_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        self.blanka.phase = 0;
        let program = world.program;
        let mut kind = Attack::Standing;
        if !self.roll(world)? && !self.electrify(world)? {
            let pressed = world.buttons.pressed;
            let aims = (world.sideways() || world.up()) && !world.down();
            let strength = if aims { first_button(pressed) } else { None };
            if strength == Some(1) && world.distance as u16 <= HEADBUTT_DISTANCE {
                world.sounds.push(orders::SWING + 1);
                self.start_move(program, HEADBUTT)?;
            } else if strength == Some(2) && self.grab(opponent, program, BITE_AREA, false)? {
                kind = Attack::Throw(ThrowPhase::Hold);
                self.start_move(program, BITE)?;
            } else if !self.use_button(world, 0)? {
                return Ok(false);
            }
        }
        self.start_attack(kind);
        Ok(true)
    }

    /// Chooses an attack crouching (`0x31424`).
    pub(super) fn blanka_crouching(&mut self, world: &mut World) -> Result<bool, DataError> {
        self.blanka.phase = 0;
        let starts = self.electrify(world)? || self.use_button(world, CROUCHING)?;
        if starts {
            self.start_attack(Attack::Crouching);
        }
        Ok(starts)
    }

    /// Chooses an attack in the air (`0x31450`).
    pub(super) fn blanka_in_air(&mut self, world: &mut World) -> Result<bool, DataError> {
        self.use_button(world, JUMPING + u32::from(self.velocity.0 != 0))
    }

    /// Advances an attack (`0x30F26`).
    pub(super) fn advance_blanka_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if let Attack::Throw(phase) = kind {
            return self.advance_bite(world, opponent, phase, started);
        }
        self.state = State::Attack { kind, started: true };
        let number = self.blanka.number;
        if ELECTRICITY.contains(&number) {
            return self.advance_electricity(world, opponent, kind);
        } else if ROLL.contains(&number) {
            return self.advance_roll_attack(world, opponent);
        } else if number == CLOSE_HIGH_PUNCH {
            return self.advance_high_punch(world, opponent);
        }
        let low_punch = LOW_PUNCHES.contains(&number);
        if low_punch && self.electrify(world)? {
            return Ok(());
        }
        if (low_punch || number == CROUCHED_LOW_PUNCH) && self.pose_mark() != 0 {
            let blanka = &mut self.blanka;
            let pressed = if blanka.repeats { blanka.buttons } else { world.buttons.pressed };
            if pressed & blanka.buttons != 0 {
                // The same button again starts another one, but only if something else ends this.
                let before = core::mem::replace(&mut blanka.repeats, true);
                if self.leave_attack(world, opponent, kind)? {
                    return Ok(());
                }
                self.blanka.repeats = before;
            }
        }
        if self.blanka.steps < CANCEL_STEPS {
            self.blanka.steps += 1;
            if self.roll(world)? {
                self.blanka.phase = 0;
                return Ok(());
            }
        }
        if self.animation_ended() {
            // The original adds up a part of the program, and with this version of the game the
            // result is not the one it expects. Then it draws a number that it does not use.
            world.rng.next();
            return self.end_blanka_attack(world, opponent, kind);
        }
        self.advance_pose(world.program)
    }

    fn end_blanka_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        self.blanka.repeats = false;
        if kind == Attack::Crouching {
            self.stay_down(world, opponent)
        } else {
            self.start_standing(world, opponent)
        }
    }

    /// The strongest punch, near. The button makes it hit again (`0x31076`).
    fn advance_high_punch(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let again = world.buttons.pressed & input::HIGH_PUNCH != 0;
        if self.pose_mark() != 0 && again {
            const SECOND_POSE: u16 = 0x18;
            return self.show_move(world.program, CLOSE_HIGH_PUNCH, SECOND_POSE);
        } else if self.pose_mark() != 0 || self.animation_ended() {
            return self.start_standing(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// The electricity (`0x311EC`).
    fn advance_electricity(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.blanka.phase {
            0 => {
                if self.pose.flags >> 8 == 0x80 {
                    self.blanka.phase = 2;
                    self.blanka.timer = ELECTRICITY_STEPS;
                    self.blanka.sound_timer = ELECTRICITY_SOUND_STEPS;
                }
            }
            // After a knockout it goes on for one step more.
            2 if world.time_over => return self.end_blanka_attack(world, opponent, kind),
            2 if world.outcome.is_some() => (self.blanka.phase, self.blanka.timer) = (4, 1),
            2 if self.pixel_y() > Self::GROUND => {
                world.sounds.push(ELECTRICITY_SOUND);
                return self.drop_down(world);
            }
            2 => {
                self.faces_right = self.opponent_at_right;
                let button = first_button(world.buttons.pressed).unwrap_or(3) as usize;
                let goes_on =
                    ELECTRICITY_LEFT.get(button).is_some_and(|left| *left < self.blanka.timer);
                if goes_on {
                    self.blanka.timer = ELECTRICITY_STEPS;
                    if ELECTRICITY[button] != self.blanka.number {
                        // It goes on from the matching pose of the other one.
                        self.blanka.number = ELECTRICITY[button];
                        let offset = self.pose.flags & 0x1FF;
                        return self.show_move(program, ELECTRICITY[button], offset);
                    }
                } else {
                    self.blanka.timer -= 1;
                    if self.blanka.timer == 0 {
                        return self.end_blanka_attack(world, opponent, kind);
                    }
                }
            }
            _ => {
                self.blanka.timer -= 1;
                if self.blanka.timer == 0 {
                    world.sounds.push(ELECTRICITY_SOUND);
                    return self.start_standing(world, opponent);
                }
            }
        }
        self.blanka.sound_timer -= 1;
        if self.blanka.sound_timer == 0 {
            self.blanka.sound_timer = ELECTRICITY_SOUND_STEPS;
            world.sounds.push(ELECTRICITY_SOUND);
        }
        self.advance_pose(program)
    }

    /// The roll (`0x310AE`).
    fn advance_roll_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let phase = self.blanka.phase;
        if phase == 0 {
            self.blanka.end_charge();
            self.airborne = true;
        }
        if phase < 8 && self.blanka.rebounds {
            self.rebound();
            return Ok(());
        }
        match phase {
            0 => {
                (self.blanka.phase, self.blanka.timer) = (4, ROLL_STEPS[0]);
                self.velocity.1 = 0;
            }
            4 => {
                self.blanka.timer -= 1;
                if self.blanka.timer == 0 {
                    (self.blanka.phase, self.blanka.timer) = (6, ROLL_STEPS[1]);
                }
            }
            6 => {
                let edge = if self.faces_right { Wall::Right } else { Wall::Left };
                if self.wall == Some(edge) {
                    return self.end_roll(world, opponent);
                }
                if world.touching {
                    self.rebound();
                    return Ok(());
                }
                self.blanka.timer -= 1;
                if self.blanka.timer == 0 {
                    return self.end_roll(world, opponent);
                }
            }
            _ => {
                self.move_in_air();
                if self.touches_ground() {
                    return self.end_roll(world, opponent);
                }
            }
        }
        if self.pose_mark() != 0 && self.timer == 1 {
            world.sounds.push(orders::SWING + 1);
        }
        self.advance_pose(world.program)?;
        if matches!(phase, 4 | 6) {
            self.x += i32::from(self.velocity.0) << 8;
            self.y += i32::from(self.velocity.1) << 8;
        }
        Ok(())
    }

    /// Goes back after touching somebody (`0x311AE`).
    fn rebound(&mut self) {
        self.blanka.phase = 8;
        self.velocity = (self.mirrored(REBOUND.0), REBOUND.1);
        self.deceleration = (0, REBOUND_GRAVITY);
    }

    fn end_roll(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        world.sounds.push(orders::LAND);
        self.velocity.0 = 0;
        self.blanka.rebounds = false;
        self.land_on_feet(world, opponent)
    }

    /// The bite (`0x312CE`), which goes on until the opponent gets away.
    fn advance_bite(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let state = |phase| State::Attack { kind: Attack::Throw(phase), started: true };
        if !started {
            self.state = state(ThrowPhase::Hold);
            let mut effort = |start, changes| -> Result<i16, DataError> {
                let change = byte(program, changes + u32::from(world.rng.next() % 32))?;
                Ok(start + i16::from(change as i8))
            };
            let theirs = effort(EFFORTS.0, EFFORT_CHANGES.0)?;
            let own = effort(EFFORTS.1, EFFORT_CHANGES.1)?;
            (self.blanka.efforts, self.blanka.own_effort) = ((theirs, own), own);
            self.blanka.has_bitten = false;
            self.blanka.timer = BITE_STEPS;
            return self.go_to_bitten(program, opponent);
        }
        if phase == ThrowPhase::End {
            if self.pose_mark() == 0 {
                return self.advance_pose(program);
            }
            world.sounds.push(orders::LAND);
            self.set_pixel_y(Self::GROUND);
            return self.start_standing(world, opponent);
        }
        self.blanka.timer -= 1;
        let mut ends = self.blanka.timer == 0;
        if !ends {
            self.blanka.efforts.0 -= effort(opponent.last_input, world.opponent_pressed);
            ends = world.outcome.is_some() || self.blanka.efforts.0 < 0;
        }
        if !ends {
            self.blanka.efforts.1 -= effort(self.last_input, world.buttons.pressed);
            if self.blanka.efforts.1 < 0 {
                self.blanka.efforts.1 = self.blanka.own_effort;
                self.timer = 1;
            }
            if self.pose_mark() == 0 || !self.bite(world, opponent)? {
                self.advance_pose(program)?;
                return self.go_to_bitten(program, opponent);
            }
        } else {
            // They fall like after a hit in the air.
            opponent.state = State::Hurt(HurtPhase::Start);
            opponent.impact.reaction =
                if opponent.stunned { reaction::TUMBLE } else { reaction::AIR };
            opponent.next_impact.reaction = opponent.impact.reaction;
            opponent.blocked = false;
            self.stop_biting(world, opponent);
        }
        self.state = state(ThrowPhase::End);
        self.show_move(program, BITE_END, 0)
    }

    fn stop_biting(&mut self, world: &mut World, opponent: &mut Fighter) {
        opponent.hit_to_right = self.faces_right;
        opponent.attacking = false;
        *world.hold = 28;
        (self.grip, opponent.grip) = (Grip::None, Grip::None);
    }

    /// Bites once (`0x2FD0`). Returns true if it is the last one, because the opponent loses.
    fn bite(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<bool, DataError> {
        world.effects.push(Effect::bite(self));
        self.hitstop = BITE_PAUSE;
        // This spark is too low to be seen.
        let at = (self.pixel_x(), self.pixel_y() - 0x100);
        world.effects.push(Effect::spark(0, self.player.into(), at, opponent.faces_right));
        world.sounds.push(BITE_SOUND);
        let again = core::mem::replace(&mut self.blanka.has_bitten, true);
        if world.outcome.is_none() {
            let entry = BITE_DAMAGE[usize::from(again)];
            let (damage, points) = self.throw_damage(world.program, opponent, entry)?;
            // With little health left, the original reduces it twice.
            let damage = hit::spare(world.program, damage, opponent.health)?;
            opponent.health -= damage;
            opponent.settled_health -= damage;
            opponent.given_points += points;
        }
        if opponent.health >= 0 {
            return Ok(false);
        }
        (opponent.health, opponent.settled_health) = (-1, -1);
        opponent.lose_by_throw(world);
        opponent.state = State::Defeated(super::DefeatPhase::Start);
        opponent.impact = Default::default();
        opponent.tumble_phase = 0;
        self.stop_biting(world, opponent);
        Ok(true)
    }

    /// Goes where the opponent is, and not the other way round (`0x313A2`).
    fn go_to_bitten(&mut self, program: &Program, opponent: &Fighter) -> Result<(), DataError> {
        let list = BITE_HOLDS + 2 * u32::from(opponent.character.index);
        let list = BITE_HOLDS + u32::from(super::word(program, list)?);
        let address = list + 4 * u32::from(self.pose.hold);
        let [x, y] = program.bytes::<2>(address).ok_or(DataError { address })?;
        self.set_pixel_x(opponent.pixel_x() - self.mirrored((x as i8).into()));
        self.set_pixel_y(opponent.pixel_y() - i16::from(y as i8));
        Ok(())
    }

    /// Celebrates (`0x317CC`).
    pub(super) fn show_blanka_victory(
        &mut self,
        world: &mut World,
        opponent_at_right: bool,
        wins: usize,
    ) -> Result<(), DataError> {
        let second = SECOND_POSE[wins] >> (world.rng.next() % 16) & 1;
        self.faces_right = opponent_at_right;
        self.show_move(world.program, VICTORIES[usize::from(second)], 0)
    }

    /// Stops for the pause of a hit, and remembers it.
    pub(super) fn feel_hit(&mut self) {
        self.blanka.rebounds = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_are_forgotten_and_the_weak_ones_wait_longer() {
        let mut blanka = Blanka::default();
        for _ in 0..9 {
            blanka.count_presses(input::LOW_PUNCH | input::HIGH_PUNCH);
            blanka.count_presses(0);
        }
        assert_eq!(blanka.presses.map(|(_, count)| count), [9, 0, 9]);
        for _ in 0..4 {
            blanka.count_presses(0);
        }
        assert_eq!(blanka.presses.map(|(_, count)| count), [9, 0, 0]);
    }

    #[test]
    fn a_roll_needs_away_for_a_while_and_then_forward() {
        let program = Program::new(alloc::vec![8; 0x3_1600]);
        let mut rng = Rng::POWER_ON;
        let mut blanka = Blanka::default();
        let mut hold = |blanka: &mut Blanka, direction, steps| {
            for _ in 0..steps {
                blanka.follow_charge(&program, &mut rng, direction).unwrap();
            }
            blanka.reach
        };
        assert_eq!(hold(&mut blanka, input::RIGHT, 59), 0);
        assert_eq!(hold(&mut blanka, input::LEFT, 1), 0);
        // After letting it go, it takes ten steps more.
        assert_eq!(hold(&mut blanka, input::RIGHT, 70), 0);
        assert_eq!(hold(&mut blanka, input::LEFT, 2), 6);
        assert_eq!(hold(&mut blanka, 0, 8), 4);
        assert_eq!(hold(&mut blanka, 0, 4), 2);
        assert_eq!(hold(&mut blanka, 0, 4), 0);
    }

    #[test]
    fn the_effort_counts_the_stick_only_from_the_center() {
        assert_eq!(effort(0, input::LEFT | input::LOW_KICK), 4);
        assert_eq!(effort(input::DOWN, input::LEFT), 0);
        assert_eq!(effort(input::DOWN, input::HIGH_PUNCH), 1);
    }
}

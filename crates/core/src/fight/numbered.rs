//! What Blanka and Honda share. All that they do is an attack with a number, also their special
//! moves: one that needs to charge, one that needs many presses, and holds that last until the
//! opponent gets away.

use super::{
    Attack, Effect, Fighter, HurtPhase, State, World, blanka,
    fighter::{Grip, Style},
    hit::{self, reaction},
    honda, input,
};
use crate::{
    DataError,
    rng::Rng,
    rom::{Program, Table},
    sound::orders,
};

/// What each one has in its own way.
pub(super) struct Kit {
    /// The table with the animation of each number.
    pub animations: Table,
    /// Attacks by button: standing, crouching, jumping straight up and jumping to a side. For each one,
    /// up to which distance it is the close one, its sound, and the numbers of the close and far ones.
    pub attacks: Table,
    /// Numbers of the move that needs to charge, one for each strength, and of the one that needs
    /// many presses.
    pub rush: [u16; 3],
    pub rapid: [u16; 3],
    /// Steps that the charge takes after letting go of it too early.
    pub charge_again: u8,
    /// How many steps can pass from the end of the charge to the opposite direction, one of 32.
    pub release_waits: Table,
    /// How many presses it takes.
    pub presses: u8,
    /// Entries of the table of damage for the first time that a hold hurts, and the others.
    pub hold_damage: [u8; 2],
    /// Poses after winning.
    pub victories: [u16; 2],
}

const CROUCHING: u32 = 1;
pub(super) const JUMPING: u32 = 2;

/// Steps that away has to be held.
const CHARGE: u8 = 60;
const RUSH_SPEEDS: [i16; 3] = [0x600, 0x800, 0xA00];

/// Steps that can pass between two presses of each punch.
pub(super) const PRESS_WAITS: [u8; 3] = [15, 10, 5];
/// Steps that the move goes on without pressing, and with how many left the button of each
/// strength makes it start again.
pub(super) const RAPID_STEPS: u8 = 15;
const RAPID_LEFT: [u8; 3] = [0, 5, 10];
/// The random numbers that give one of the moves by luck.
const LUCKY_RUSH: u16 = 0xFF;
const LUCKY_RAPID: u16 = 0x1FF;
/// Steps from the start of an attack in which a charged move can replace it.
const CANCEL_STEPS: u8 = 5;

/// The most steps that a hold takes, and the pause each time that it hurts.
const HOLD_STEPS: u16 = 0x82;
const HOLD_PAUSE: u8 = 12;
/// The efforts of the opponent to get away and of who holds to hurt again, and their random
/// changes.
const EFFORTS: (i16, i16) = (0x23, 0x0C);
const EFFORT_CHANGES: (Table, Table) = (Table(0x3B36), Table(0x3B56));

/// Poses after winning one and two rounds, and in a bonus stage: which of 16 random numbers choose the second one.
const SECOND_POSE: [u16; 3] = [0x0007, 0xFFF8, 0x00FF];

/// What the original keeps for these moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Numbered {
    /// The number of what they are doing, and which part of it.
    pub number: u16,
    pub phase: u8,
    charge: ChargePhase,
    /// Steps left of it.
    wait: u8,
    /// Less with time: how strong the punch of a charged move can still be.
    reach: u8,
    /// For each punch, steps left until its presses are forgotten, and how many.
    pub presses: [(u8, u8); 3],
    /// Drawn when a punch is pressed.
    luck: u16,
    /// Steps since the attack started.
    steps: u8,
    /// The buttons of the attack, and whether they start another one.
    buttons: u16,
    repeats: bool,
    /// The attack has hit somebody.
    pub has_hit: bool,
    pub timer: u8,
    /// Steps left of a hold.
    pub hold: u16,
    pub sound_timer: u8,
    /// See [`EFFORTS`]. The last one is where their own starts again.
    pub efforts: (i16, i16),
    own_effort: i16,
    /// For the special moves of *Champion Edition*: which one, and steps left before it starts.
    pub strength: u8,
    pub pause: u8,
    /// Honda is moving while he slaps, and to which side.
    pub slides: Option<bool>,
    has_hurt: bool,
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

impl Default for Numbered {
    fn default() -> Self {
        Self {
            number: 0,
            phase: 0,
            charge: ChargePhase::Holding,
            wait: 0,
            reach: 0,
            presses: [(1, 0); 3],
            luck: 0,
            steps: 0,
            buttons: 0,
            repeats: false,
            has_hit: false,
            timer: 0,
            hold: 0,
            sound_timer: 0,
            efforts: (0, 0),
            own_effort: 0,
            strength: 0,
            pause: 0,
            slides: None,
            has_hurt: false,
        }
    }
}

impl Numbered {
    /// At the start of a round. The original forgets to get the charge of E. Honda ready
    /// (`0x31F56`), so if he already holds away then, he has to wait much longer.
    pub fn new(style: Style) -> Self {
        let wait = if style == Style::Honda { 0 } else { CHARGE };
        Self { wait, ..Self::default() }
    }

    fn end_charge(&mut self) {
        self.charge_again(CHARGE);
    }

    /// Forgets the charge. The next one takes these steps.
    pub fn charge_again(&mut self, steps: u8) {
        (self.charge, self.wait) = (ChargePhase::Holding, steps);
    }

    /// Follows the direction for the charged move (`0x31536`, `0x3203A`).
    fn follow_charge(
        &mut self,
        program: &Program,
        kit: &Kit,
        rng: &mut Rng,
        direction: u16,
    ) -> Result<(), DataError> {
        let away = direction & input::RIGHT != 0;
        match self.charge {
            ChargePhase::Holding => {
                self.reach = 0;
                if self.wait == 0 && program.fixes() {
                    // See `new`.
                    self.wait = CHARGE;
                }
                if away {
                    self.wait = self.wait.wrapping_sub(1);
                    if self.wait == 0 {
                        self.charge = ChargePhase::Charged;
                    }
                } else {
                    self.wait = kit.charge_again;
                }
            }
            ChargePhase::Charged if away => {}
            ChargePhase::Charged => {
                self.charge = ChargePhase::Released;
                self.wait =
                    byte(program, program.at(kit.release_waits) + u32::from(rng.next() % 32))?;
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

    /// Counts the presses of each punch (`0x31602`, `0x32106`).
    pub(super) fn count_presses(&mut self, pressed: u16, kick: bool, waits: [u8; 3]) {
        for (strength, (left, count)) in self.presses.iter_mut().enumerate() {
            if pressed & input::attack(kick, strength as u8) != 0 {
                (*left, *count) = (waits[strength], count.wrapping_add(1));
            } else {
                *left = left.wrapping_sub(1);
                if *left == 0 {
                    (*left, *count) = (waits[strength], 0);
                }
            }
        }
    }
}

fn byte(program: &Program, address: u32) -> Result<u8, DataError> {
    program.u8(address).ok_or(DataError { address })
}

/// Which button goes first, from the weakest punch to the strongest kick.
pub(super) fn first_button(buttons: u16) -> Option<u32> {
    let buttons = buttons & input::ATTACKS;
    let place = |bit: u32| if bit >= 8 { bit - 5 } else { bit - 4 };
    (buttons != 0).then(|| place(buttons.trailing_zeros()))
}

/// How much somebody tries to get away or to go on, by what they press (`0x3BA8`).
fn effort(last: u16, pressed: u16) -> i16 {
    let stick = last & input::DIRECTIONS == 0 && pressed & input::DIRECTIONS != 0;
    3 * i16::from(stick) + i16::from(pressed & input::ATTACKS != 0)
}

impl Style {
    /// See [`Numbered`].
    pub(super) fn is_numbered(self) -> bool {
        matches!(self, Self::Blanka | Self::Honda)
    }
}

impl Fighter {
    pub(super) fn kit(&self) -> &'static Kit {
        if self.character.style == Style::Honda { &honda::KIT } else { &blanka::KIT }
    }

    /// Follows the stick and the punches (`0x31464`, `0x31F56`).
    pub(super) fn follow_numbered(&mut self, world: &mut World) -> Result<(), DataError> {
        let buttons = world.buttons;
        let kit = self.kit();
        self.numbered.follow_charge(world.program, kit, world.rng, buttons.mirrored)?;
        self.numbered.count_presses(buttons.pressed, false, PRESS_WAITS);
        // Honda draws when he does not press, probably by mistake.
        let presses = buttons.pressed & input::PUNCHES != 0;
        if presses != (self.character.style == Style::Honda) {
            let numbers = [world.rng.next(), world.rng.next()];
            self.numbered.luck = u16::from_be_bytes(numbers) & LUCKY_RAPID;
        }
        Ok(())
    }

    /// Shows a move at an offset of its animation.
    pub(super) fn show_move(
        &mut self,
        program: &Program,
        number: u16,
        offset: u16,
    ) -> Result<(), DataError> {
        let table = program.at(self.kit().animations);
        let address = table + u32::from(number);
        let start = program.i16(address).ok_or(DataError { address })?;
        let start = table.wrapping_add_signed(start.into());
        self.show_at(program, start + u32::from(offset))
    }

    pub(super) fn start_move(&mut self, program: &Program, number: u16) -> Result<(), DataError> {
        self.numbered.number = number;
        (self.numbered.steps, self.numbered.has_hit) = (0, false);
        self.show_move(program, number, 0)
    }

    /// Starts the charged move, if they can (`0x31624`, `0x32128`).
    pub(super) fn rush(&mut self, world: &World) -> Result<bool, DataError> {
        let punches = (world.buttons.pressed | world.buttons.released) & input::PUNCHES;
        if punches == 0 {
            return Ok(false);
        }
        let strength = input::strength(punches);
        let ready = 2 * strength + 2 <= self.numbered.reach || self.numbered.luck == LUCKY_RUSH;
        if !ready || !self.is_free(world) {
            return Ok(false);
        }
        self.start_rush(world.program, strength.into())?;
        self.count_attack();
        Ok(true)
    }

    pub(super) fn start_rush(
        &mut self,
        program: &Program,
        strength: usize,
    ) -> Result<(), DataError> {
        self.velocity.0 = self.mirrored(-RUSH_SPEEDS[strength]);
        self.start_move(program, self.kit().rush[strength])
    }

    /// Starts the move of many presses, if they can (`0x31684`, `0x32188`).
    pub(super) fn repeat_punch(&mut self, world: &World) -> Result<bool, DataError> {
        let (numbered, kit) = (&self.numbered, self.kit());
        let lucky = numbered.luck == LUCKY_RAPID;
        let strength = (0..3).find(|&strength| {
            let pressed = world.buttons.pressed & input::attack(false, strength) != 0;
            pressed && (numbered.presses[usize::from(strength)].1 >= kit.presses || lucky)
        });
        let Some(strength) = strength else { return Ok(false) };
        if self.character.style == Style::Blanka && !self.is_free(world) {
            return Ok(false);
        }
        (self.numbered.phase, self.numbered.sound_timer) = (0, 1);
        let rapid = kit.rapid[usize::from(strength)];
        self.count_attack();
        self.start_move(world.program, rapid)?;
        Ok(true)
    }

    /// Goes on with that move while the punches do.
    pub(super) fn go_on_repeating(
        &mut self,
        world: &World,
        offset: u16,
    ) -> Result<Repeat, DataError> {
        let rapid = self.kit().rapid;
        let button = first_button(world.buttons.pressed).unwrap_or(3) as usize;
        if RAPID_LEFT.get(button).is_some_and(|left| *left < self.numbered.timer) {
            self.numbered.timer = RAPID_STEPS;
            if rapid[button] == self.numbered.number {
                return Ok(Repeat::Same);
            }
            // It goes on from the matching pose of the other one.
            self.numbered.number = rapid[button];
            self.show_move(world.program, rapid[button], offset)?;
            return Ok(Repeat::Other);
        }
        self.numbered.timer -= 1;
        Ok(if self.numbered.timer == 0 { Repeat::Ended } else { Repeat::Same })
    }

    /// Starts the attack of a button, from one of the lists of [`Kit::attacks`] (`0x31940`,
    /// `0x3236C`).
    fn use_button(&mut self, world: &mut World, list: u32) -> Result<bool, DataError> {
        let numbered = &mut self.numbered;
        let again = core::mem::take(&mut numbered.repeats);
        let buttons = if again { numbered.buttons } else { world.buttons.pressed & input::ATTACKS };
        let Some(button) = first_button(buttons) else { return Ok(false) };
        numbered.buttons = buttons;
        self.start_button(world, list, button)?;
        Ok(true)
    }

    /// Starts the attack of a button, from one of the lists of the [`Kit`].
    pub(super) fn start_button(
        &mut self,
        world: &mut World,
        list: u32,
        button: u32,
    ) -> Result<(), DataError> {
        self.count_attack();
        let attacks = world.program.at(self.kit().attacks);
        let program = world.program;
        let list = attacks + 4 * list;
        let address = program.u32(list).ok_or(DataError { address: list })? + 4 * button;
        let entry = program.bytes::<4>(address).ok_or(DataError { address })?;
        let [distance, sound, close, far] = entry;
        let near = world.distance as u16 <= distance as i8 as u16;
        self.say(world, orders::SWING + u16::from(sound) - 1);
        self.start_move(program, if near { close } else { far }.into())
    }

    /// Chooses an attack standing (`0x313E2`, `0x31EF4`).
    pub(super) fn numbered_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        self.numbered.phase = 0;
        let mut kind = Attack::Standing;
        if !self.rush(world)? && !self.repeat_punch(world)? {
            let aims = (world.sideways() || world.up()) && !world.down();
            let button = if aims { first_button(world.buttons.pressed) } else { None };
            let near = if self.character.style == Style::Honda {
                self.start_honda_near(world, opponent, button)?
            } else {
                self.start_blanka_near(world, opponent, button)?
            };
            if let Some(near) = near {
                self.count_attack();
                kind = near;
            } else if !self.use_button(world, 0)? {
                return Ok(false);
            }
        }
        self.start_attack(kind);
        Ok(true)
    }

    /// Chooses an attack crouching (`0x31424`, `0x31F26`).
    pub(super) fn numbered_crouching(&mut self, world: &mut World) -> Result<bool, DataError> {
        self.numbered.phase = 0;
        let starts = self.repeat_punch(world)? || self.use_button(world, CROUCHING)?;
        if starts {
            self.start_attack(Attack::Crouching);
        }
        Ok(starts)
    }

    /// Chooses an attack in the air (`0x31450`, `0x31F42`).
    pub(super) fn numbered_in_air(&mut self, world: &mut World) -> Result<bool, DataError> {
        self.use_button(world, JUMPING + u32::from(self.velocity.0 != 0))
    }

    /// Advances an attack (`0x30F26`, `0x31AD8`).
    pub(super) fn advance_numbered_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        self.state = State::Attack { kind, started: true };
        if self.character.style == Style::Honda {
            self.advance_honda_attack(world, opponent, kind, started)
        } else {
            self.advance_blanka_attack(world, opponent, kind, started)
        }
    }

    /// Advances the attack of a button. Some of the weak ones start again with the same button.
    pub(super) fn advance_button(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        starts_again: bool,
    ) -> Result<(), DataError> {
        if starts_again && self.pose_mark() != 0 {
            let numbered = &mut self.numbered;
            let pressed = if numbered.repeats { numbered.buttons } else { world.buttons.pressed };
            if pressed & numbered.buttons != 0 {
                // The same button again starts another one, but only if something else ends this.
                let before = core::mem::replace(&mut numbered.repeats, true);
                if self.leave_attack(world, opponent, kind)? {
                    return Ok(());
                }
                self.numbered.repeats = before;
            }
        }
        if self.numbered.steps < CANCEL_STEPS {
            self.numbered.steps += 1;
            if self.rush(world)? {
                self.numbered.phase = 0;
                return Ok(());
            }
        }
        if self.animation_ended() {
            if self.character.style == Style::Blanka {
                // The original adds up a part of the program, and with this version of the game the
                // result is not the one it expects. Then it draws a number that it does not use.
                world.rng.next();
            }
            return self.end_numbered_attack(world, opponent, kind);
        }
        self.advance_pose(world.program)
    }

    pub(super) fn end_numbered_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        self.numbered.repeats = false;
        if kind == Attack::Crouching {
            self.stay_down(world, opponent)
        } else {
            self.start_standing(world, opponent)
        }
    }

    /// Starts to hold the opponent for a while (`0x3B00`).
    pub(super) fn start_hold(&mut self, world: &mut World) -> Result<(), DataError> {
        self.start_hold_for(world, EFFORTS.1, HOLD_STEPS)
    }

    /// The same with another effort, and for some steps.
    pub(super) fn start_hold_for(
        &mut self,
        world: &mut World,
        own: i16,
        steps: u16,
    ) -> Result<(), DataError> {
        let mut effort = |start, changes: Table| -> Result<i16, DataError> {
            let change =
                byte(world.program, world.program.at(changes) + u32::from(world.rng.next() % 32))?;
            Ok(start + i16::from(change as i8))
        };
        let theirs = effort(EFFORTS.0, EFFORT_CHANGES.0)?;
        let own = effort(own, EFFORT_CHANGES.1)?;
        (self.numbered.efforts, self.numbered.own_effort) = ((theirs, own), own);
        self.numbered.has_hurt = false;
        self.numbered.hold = steps;
        Ok(())
    }

    /// Returns false if the hold ends, because its time does or the opponent gets away. The
    /// buttons make the poses faster.
    pub(super) fn keeps_holding(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
    ) -> Result<bool, DataError> {
        self.numbered.hold -= 1;
        if self.numbered.hold == 0 || world.outcome.is_some() {
            return Ok(false);
        }
        // In *Super Street Fighter II* the computer waits until it hurts.
        let waits = world.program.is_super() && !self.numbered.has_hurt;
        self.numbered.efforts.0 -= if opponent.cpu.plays && waits {
            0
        } else if opponent.cpu.plays {
            opponent.draw_hold_effort(world, false)?.into()
        } else {
            effort(opponent.last_input, world.opponent_pressed)
        };
        if self.numbered.efforts.0 < 0 {
            return Ok(false);
        }
        self.numbered.efforts.1 -= if self.cpu.plays {
            self.draw_hold_effort(world, true)?.into()
        } else {
            effort(self.last_input, world.buttons.pressed)
        };
        if self.numbered.efforts.1 < 0 {
            self.numbered.efforts.1 = self.numbered.own_effort;
            self.timer = 1;
        }
        Ok(true)
    }

    pub(super) fn drop_held(&mut self, world: &mut World, opponent: &mut Fighter) {
        opponent.state = State::Hurt(HurtPhase::Start);
        opponent.impact.reaction = if opponent.stunned { reaction::TUMBLE } else { reaction::AIR };
        opponent.next_impact.reaction = opponent.impact.reaction;
        opponent.blocked = false;
        self.stop_holding(world, opponent);
    }

    fn stop_holding(&mut self, world: &mut World, opponent: &mut Fighter) {
        opponent.hit_to_right = self.faces_right;
        opponent.attacking = false;
        *world.hold = 28;
        (self.grip, opponent.grip) = (Grip::None, Grip::None);
    }

    /// Hurts who is held (`0x2FD0`), with a spark at a distance. Returns true if it is the last
    /// time, because the opponent loses. The damage is an entry of the table, for the first time and
    /// for the others.
    pub(super) fn hurt_held(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        (spark, (x, y), sound): (u8, (i16, i16), u16),
        damage: [u8; 2],
    ) -> Result<bool, DataError> {
        self.hitstop = HOLD_PAUSE;
        let at = (self.pixel_x() + x, self.pixel_y() + y);
        world.effects.push(Effect::spark(spark, self.player.into(), at, opponent.faces_right));
        self.say(world, sound);
        let again = core::mem::replace(&mut self.numbered.has_hurt, true);
        if world.outcome.is_none() && !world.is_show {
            let entry = damage[usize::from(again)];
            let (damage, points) = self.throw_damage(world.program, opponent, entry)?;
            // With little health left, *The World Warrior* reduces it twice.
            let damage = if world.program.is_champion() {
                damage
            } else {
                hit::spare(world.program, damage, opponent.health)?
            };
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
        self.stop_holding(world, opponent);
        Ok(true)
    }

    /// Celebrates (`0x317CC`, `0x322D4`).
    pub(super) fn show_numbered_victory(
        &mut self,
        world: &mut World,
        opponent_at_right: bool,
        wins: usize,
    ) -> Result<(), DataError> {
        let second = SECOND_POSE[wins] >> (world.rng.next() % 16) & 1;
        self.faces_right = opponent_at_right;
        self.show_move(world.program, self.kit().victories[usize::from(second)], 0)
    }

    /// Stops for the pause of a hit, and remembers it.
    pub(super) fn feel_hit(&mut self) {
        self.numbered.has_hit = true;
    }
}

/// See [`Fighter::go_on_repeating`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Repeat {
    Same,
    /// It has gone to the pose of another strength.
    Other,
    Ended,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_are_forgotten_and_the_weak_ones_wait_longer() {
        let mut numbered = Numbered::default();
        for _ in 0..9 {
            numbered.count_presses(input::LOW_PUNCH | input::HIGH_PUNCH, false, PRESS_WAITS);
            numbered.count_presses(0, false, PRESS_WAITS);
        }
        assert_eq!(numbered.presses.map(|(_, count)| count), [9, 0, 9]);
        for _ in 0..4 {
            numbered.count_presses(0, false, PRESS_WAITS);
        }
        assert_eq!(numbered.presses.map(|(_, count)| count), [9, 0, 0]);
    }

    #[test]
    fn the_charged_move_needs_away_for_a_while_and_then_forward() {
        const KIT: Kit = Kit { release_waits: Table(0x100), ..blanka::KIT };
        let program = Program::new(alloc::vec![8; 0x200]);
        let mut rng = Rng::POWER_ON;
        let mut numbered = Numbered::new(Style::Honda);
        let mut hold = |numbered: &mut Numbered, direction, steps| {
            for _ in 0..steps {
                numbered.follow_charge(&program, &KIT, &mut rng, direction).unwrap();
            }
            numbered.reach
        };
        let mut blanka = Numbered::new(Style::Blanka);
        hold(&mut blanka, input::RIGHT, 60);
        assert_eq!(hold(&mut blanka, input::LEFT, 2), 6);
        // That of Honda does not work from the first step of a fight.
        assert_eq!(hold(&mut numbered, input::RIGHT, 100), 0);
        assert_eq!(hold(&mut numbered, input::LEFT, 9), 0);
        assert_eq!(hold(&mut numbered, input::RIGHT, 59), 0);
        assert_eq!(hold(&mut numbered, input::LEFT, 1), 0);
        // After letting it go, it takes ten steps more.
        assert_eq!(hold(&mut numbered, input::RIGHT, 70), 0);
        assert_eq!(hold(&mut numbered, input::LEFT, 2), 6);
        assert_eq!(hold(&mut numbered, 0, 8), 4);
        assert_eq!(hold(&mut numbered, 0, 4), 2);
        assert_eq!(hold(&mut numbered, 0, 4), 0);
    }

    #[test]
    fn honda_can_charge_from_the_first_step() {
        const KIT: Kit = Kit { release_waits: Table(0x100), ..blanka::KIT };
        let mut program = Program::new(alloc::vec![8; 0x200]);
        for expected in [ChargePhase::Holding, ChargePhase::Charged] {
            let mut honda = Numbered::new(Style::Honda);
            for _ in 0..CHARGE {
                let rng = &mut Rng::POWER_ON.clone();
                honda.follow_charge(&program, &KIT, rng, input::RIGHT).unwrap();
            }
            assert_eq!(honda.charge, expected);
            program.fix();
        }
    }

    #[test]
    fn the_effort_counts_the_stick_only_from_the_center() {
        assert_eq!(effort(0, input::LEFT | input::LOW_KICK), 4);
        assert_eq!(effort(input::DOWN, input::LEFT), 0);
        assert_eq!(effort(input::DOWN, input::HIGH_PUNCH), 1);
    }
}

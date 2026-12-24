//! What only Blanka does. See [`numbered`](super::numbered) for the rest.

use super::{
    Attack, Effect, Fighter, State, ThrowPhase, Wall, World,
    attack::Area,
    input,
    numbered::{Kit, RAPID_STEPS, Repeat},
};
use crate::{
    DataError,
    rom::{Program, Table},
    sound::orders,
};

pub(super) const KIT: Kit = Kit {
    animations: Table(0x6_C5AA),
    attacks: Table(0x3_19B8),
    rush: [0x46, 0x48, 0x4A],
    rapid: [0x3E, 0x40, 0x42],
    charge_again: 70,
    release_waits: Table(0x3_1596),
    presses: 10,
    hold_damage: [7, 10],
    victories: [0x76, 0x78],
};
/// Numbers of the other moves with something more than an animation.
const CLOSE_HIGH_PUNCH: u16 = 0;
const LOW_PUNCHES: [u16; 2] = [0x04, 0x0A];
const CROUCHED_LOW_PUNCH: u16 = 0x28;
const HEADBUTT: u16 = 0x3C;
const BITE: u16 = 0x44;
const BITE_END: u16 = 0x7A;

/// Speeds and gravity after hitting somebody with a roll.
const REBOUND: (i16, i16) = (0x200, 0xA00);
const REBOUND_GRAVITY: i16 = 0x80;
/// Steps of the roll before it moves, and after that.
const ROLL_STEPS: [u8; 2] = [10, 40];
/// Steps to have away held again after a roll.
const CHARGE: u8 = 60;

const ELECTRICITY_SOUND: u16 = 0x87;
const ELECTRICITY_SOUND_STEPS: u8 = 8;

const HEADBUTT_DISTANCE: u16 = 0x60;
const BITE_AREA: Area = [-32, 53, 32, 16];
const BITE_SOUND: u16 = 0x27;
/// Displacements of who he bites.
const BITE_HOLDS: Table = Table(0x9_3974);

impl Fighter {
    /// Starts what he does from near with the stick and a button, if there is something.
    pub(super) fn start_blanka_near(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        button: Option<u32>,
    ) -> Result<Option<Attack>, DataError> {
        let program = world.program;
        if button == Some(1) && world.distance as u16 <= HEADBUTT_DISTANCE {
            world.sounds.push(orders::SWING + 1);
            self.start_move(program, HEADBUTT)?;
            return Ok(Some(Attack::Standing));
        } else if button == Some(2) && self.grab(opponent, program, BITE_AREA, false)? {
            self.start_move(program, BITE)?;
            return Ok(Some(Attack::Throw(ThrowPhase::Hold)));
        }
        Ok(None)
    }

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
        let number = self.numbered.number;
        if KIT.rapid.contains(&number) {
            return self.advance_electricity(world, opponent, kind);
        } else if KIT.rush.contains(&number) {
            return self.advance_roll_attack(world, opponent);
        } else if number == CLOSE_HIGH_PUNCH {
            return self.advance_high_punch(world, opponent);
        }
        let low_punch = LOW_PUNCHES.contains(&number);
        if low_punch && self.repeat_punch(world)? {
            return Ok(());
        }
        self.advance_button(world, opponent, kind, low_punch || number == CROUCHED_LOW_PUNCH)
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
        match self.numbered.phase {
            0 => {
                if self.pose.flags >> 8 == 0x80 {
                    self.numbered.phase = 2;
                    self.count_special();
                    self.numbered.timer = RAPID_STEPS;
                    self.numbered.sound_timer = ELECTRICITY_SOUND_STEPS;
                }
            }
            // After a knockout it goes on for one step more.
            2 if world.time_over => return self.end_numbered_attack(world, opponent, kind),
            2 if world.outcome.is_some() => (self.numbered.phase, self.numbered.timer) = (4, 1),
            2 => {
                if self.loses_floor() {
                    world.sounds.push(ELECTRICITY_SOUND);
                    return self.drop_down(world);
                }
                self.faces_right = self.opponent_at_right;
                match self.go_on_repeating(world, self.pose.flags & 0x1FF)? {
                    Repeat::Same => {}
                    Repeat::Other => return Ok(()),
                    Repeat::Ended => return self.end_numbered_attack(world, opponent, kind),
                }
            }
            _ => {
                self.numbered.timer -= 1;
                if self.numbered.timer == 0 {
                    world.sounds.push(ELECTRICITY_SOUND);
                    return self.start_standing(world, opponent);
                }
            }
        }
        self.numbered.sound_timer -= 1;
        if self.numbered.sound_timer == 0 {
            self.numbered.sound_timer = ELECTRICITY_SOUND_STEPS;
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
        let phase = self.numbered.phase;
        if phase == 0 {
            self.numbered.charge_again(CHARGE);
            self.count_special();
            self.airborne = true;
        }
        if phase < 8 && self.numbered.has_hit {
            self.rebound();
            return Ok(());
        }
        match phase {
            0 => {
                (self.numbered.phase, self.numbered.timer) = (4, ROLL_STEPS[0]);
                self.velocity.1 = 0;
            }
            4 => {
                self.numbered.timer -= 1;
                if self.numbered.timer == 0 {
                    (self.numbered.phase, self.numbered.timer) = (6, ROLL_STEPS[1]);
                }
            }
            6 => {
                let edge = if self.faces_right { Wall::Right } else { Wall::Left };
                if self.edge() == Some(edge) {
                    return self.end_roll(world, opponent);
                }
                if world.contact.touching {
                    self.rebound();
                    return Ok(());
                }
                self.numbered.timer -= 1;
                if self.numbered.timer == 0 {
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
            self.keep_moving();
        }
        Ok(())
    }

    /// Goes back after touching somebody (`0x311AE`).
    pub(super) fn rebound(&mut self) {
        self.numbered.phase = 8;
        self.velocity = (self.mirrored(REBOUND.0), REBOUND.1);
        self.deceleration = (0, REBOUND_GRAVITY);
    }

    fn end_roll(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        world.sounds.push(orders::LAND);
        self.velocity.0 = 0;
        self.numbered.has_hit = false;
        self.land_on_feet(world, opponent)
    }

    /// The bite (`0x312CE`), which goes on until the opponent gets away.
    pub(super) fn advance_bite(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        if !started {
            self.numbered.phase = 2;
            self.start_hold(world)?;
            return self.go_to_bitten(program, opponent);
        }
        if phase == ThrowPhase::End {
            if self.pose_mark() == 0 {
                return self.advance_pose(program);
            }
            world.sounds.push(orders::LAND);
            self.set_pixel_y(Self::GROUND);
            if self.cpu.plays {
                return self.end_cpu_attack(world, opponent);
            }
            return self.start_standing(world, opponent);
        }
        if !self.keeps_holding(world, opponent)? {
            self.drop_held(world, opponent);
        } else if self.pose_mark() == 0 || !self.bite(world, opponent)? {
            self.advance_pose(program)?;
            return self.go_to_bitten(program, opponent);
        }
        self.state = State::Attack { kind: Attack::Throw(ThrowPhase::End), started: true };
        self.show_move(program, BITE_END, 0)
    }

    /// Bites once. Returns true if it is the last time.
    pub(super) fn bite(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        world.effects.push(Effect::bite(self));
        // This spark is too low to be seen.
        self.hurt_held(world, opponent, (0, (0, -0x100), BITE_SOUND), KIT.hold_damage)
    }

    /// Goes where the opponent is, and not the other way round (`0x313A2`).
    pub(super) fn go_to_bitten(
        &mut self,
        program: &Program,
        opponent: &Fighter,
    ) -> Result<(), DataError> {
        let list = if program.is_super() {
            super::attack::holds(program, self, opponent)?
        } else {
            let list = program.at(BITE_HOLDS) + 2 * u32::from(opponent.character.index);
            program.at(BITE_HOLDS) + u32::from(super::word(program, list)?)
        };
        let address = list + 4 * u32::from(self.pose.hold);
        let [x, y] = program.bytes::<2>(address).ok_or(DataError { address })?;
        self.set_pixel_x(opponent.pixel_x() - self.mirrored((x as i8).into()));
        self.set_pixel_y(opponent.pixel_y() - i16::from(y as i8));
        Ok(())
    }
}

//! What Dhalsim does in *Super Street Fighter II*: he disappears and comes back somewhere else.

use crate::fight::{
    Fighter, Special, World,
    dhalsim::{Shape, fire_wait},
    input,
    motion::Motion,
    motion::Readiness,
};
use crate::rom::{Program, Table};
use crate::{DataError, rng::Rng, sound::orders};

const TELEPORT: u16 = 0x54;
const TELEPORT_WAITS: Table = Table::encrypted(0x7_8DBE);
/// Steps that he is away before he moves, and before he is seen again.
const AWAY_STEPS: u8 = 12;
const BACK_STEPS: u8 = 8;
/// Where he goes, from the opponent and looking from where he was.
const PLACES: [i16; 4] = [-192, -112, 112, 176];
/// Steps for the button after the last direction.
const WINDOW: u8 = 12;

/// The phases, after the first one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Leaves,
    Away,
    Moved,
    Comes,
}

/// What the original keeps for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::fight) struct Teleport {
    motion: Motion,
    /// The movement started away from where he looks, and to which side it goes.
    backwards: bool,
    to_right: bool,
    phase: Phase,
    /// Which of the places.
    pub(in crate::fight) place: u8,
    /// Where the opponent was when he left.
    around: i16,
    away: u8,
    back: u8,
}

/// Follows the stick for a fire. The last direction leaves some steps for the button. Returns the
/// strength of the button that ends it, if it comes soon enough.
fn follow_fire(
    program: &Program,
    motion: &mut Motion,
    shape: &Shape,
    (mirrored, button): (u16, u16),
    rng: &mut Rng,
) -> Result<Option<u8>, DataError> {
    if motion.done > 0 {
        motion.wait = motion.wait.wrapping_sub(1);
        if motion.wait == 0 {
            motion.done = 0;
            return Ok(None);
        }
    }
    let last = shape.directions.len() - 1;
    if let Some(&next) = shape.directions.get(usize::from(motion.done)) {
        if next != mirrored {
            return Ok(None);
        }
        motion.done += 1;
        if usize::from(motion.done) <= last {
            motion.wait = fire_wait(program, shape, rng)?;
            return Ok(None);
        }
        motion.wait = WINDOW;
    }
    let strength = input::strength(button);
    Ok((button != 0 && 2 * strength <= motion.wait).then_some(strength))
}

/// When he goes away, and when he comes back.
const FADE_SOUND: u16 = 0x191;

impl Fighter {
    /// Follows the stick and the buttons (`0x78C26`).
    pub(in crate::fight) fn follow_revised_dhalsim(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
        shapes: &[Shape; 2],
    ) -> Result<(), DataError> {
        self.follow_teleport(world, opponent)?;
        let button = world.pressed_or_released(input::PUNCHES);
        for (index, shape) in shapes.iter().enumerate() {
            let input = (world.buttons.mirrored, button);
            let motion = self.dhalsim.motion_of(index);
            let Some(strength) = follow_fire(world.program, motion, shape, input, world.rng)?
            else {
                continue;
            };
            if world.projectiles.of(self.player).is_some() {
                continue;
            }
            let button = input::attack(false, strength);
            match self.readiness(world) {
                Readiness::Free => {
                    self.dhalsim.motion_of(index).done = 0;
                    self.read_button(button);
                    self.start_dhalsim_special(shape.special);
                    self.attacking = true;
                }
                Readiness::Hurt => {
                    self.waiting_special = self.waiting_special.or(Some((shape.special, button)));
                }
                Readiness::Busy => {}
            }
        }
        Ok(())
    }

    /// `0x78C60`
    fn follow_teleport(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        let held = world.buttons.mirrored & input::DIRECTIONS;
        let teleport = &mut self.dhalsim.teleport;
        let motion = &mut teleport.motion;
        if motion.done > 0 {
            motion.wait -= 1;
            if motion.wait == 0 {
                motion.done = 0;
                return Ok(());
            }
        }
        let first = if teleport.backwards { input::RIGHT } else { input::LEFT };
        let goes_on = match motion.done {
            0 if held == input::LEFT || held == input::RIGHT => {
                teleport.backwards = held == input::RIGHT;
                teleport.to_right = teleport.backwards != self.faces_right;
                true
            }
            1 => held == input::DOWN,
            2 => held == input::DOWN | first,
            _ => false,
        };
        if goes_on {
            motion.done += 1;
            let address = world.program.at(TELEPORT_WAITS) + u32::from(world.rng.next() % 32);
            motion.wait = world.program.u8(address).ok_or(DataError { address })?;
        }
        if motion.done < 3 {
            return Ok(());
        }
        let all = |buttons| {
            world.buttons.pressed & buttons == buttons
                || world.buttons.released & buttons == buttons
        };
        let kick = !all(input::PUNCHES);
        if kick && !all(input::KICKS) {
            return Ok(());
        }
        let goes_right = teleport.to_right == (opponent.pixel_x() >= self.pixel_x());
        let place = match (goes_right, kick) {
            (true, false) => 2,
            (true, true) => 3,
            (false, false) => 1,
            (false, true) => 0,
        };
        match self.readiness(world) {
            Readiness::Free => {
                self.dhalsim.teleport.motion.done = 0;
                self.dhalsim.teleport.place = place;
                self.start_dhalsim_special(Special::Teleport);
                self.attacking = true;
            }
            // It goes where the last one went.
            Readiness::Hurt => {
                self.waiting_special =
                    self.waiting_special.or(Some((Special::Teleport, input::LOW_PUNCH)));
            }
            Readiness::Busy => {}
        }
        Ok(())
    }

    /// `0x79796`
    pub(in crate::fight) fn advance_teleport(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        if starts {
            self.dhalsim.teleport.phase = Phase::Leaves;
            self.dhalsim.teleport.around = opponent.pixel_x();
            self.say(world, orders::HURRICANE_KICK);
            self.say(world, orders::OWN | FADE_SOUND);
            self.show_entry(program, TELEPORT, 0)?;
        }
        let teleport = &mut self.dhalsim.teleport;
        match teleport.phase {
            Phase::Leaves => {
                self.advance_pose(program)?;
                if self.animation_ended() {
                    let teleport = &mut self.dhalsim.teleport;
                    teleport.phase = Phase::Away;
                    (teleport.away, teleport.back) = (AWAY_STEPS, BACK_STEPS);
                    self.show_entry(program, TELEPORT, 2)?;
                }
                Ok(())
            }
            Phase::Away | Phase::Moved => {
                if teleport.phase == Phase::Away {
                    teleport.away -= 1;
                    if teleport.away > 0 {
                        return Ok(());
                    }
                    teleport.phase = Phase::Moved;
                    let (around, place) = (teleport.around, PLACES[usize::from(teleport.place)]);
                    let is_left = around >= self.pixel_x();
                    self.set_pixel_x(around + if is_left { place } else { -place });
                    self.say(world, orders::OWN | FADE_SOUND);
                }
                let teleport = &mut self.dhalsim.teleport;
                teleport.back -= 1;
                if teleport.back == 0 {
                    teleport.phase = Phase::Comes;
                }
                Ok(())
            }
            Phase::Comes => {
                self.advance_pose(program)?;
                if self.animation_ended() {
                    return if self.cpu.plays {
                        self.end_as_computer(world, opponent)
                    } else {
                        self.start_standing(world, opponent)
                    };
                }
                Ok(())
            }
        }
    }
}

//! How the computer sees the attacks of its opponent.

use super::{Fighter, World, draw, long};
use crate::rom::Table;
use crate::{
    DataError,
    fight::{State, word},
};

/// How far each kind of attack is dangerous, by character.
const DANGERS: Table = Table(0x9_A0E4);
/// When it reacts at once, and otherwise, how many steps later.
const QUICK: Table = Table(0x9_8C56);
const REACTION_WAITS: Table = Table(0x2_9CCE);
/// When it attacks on seeing the opponent near, and otherwise, how many steps it does not.
const POUNCES: Table = Table(0x9_863E);
const RESTS: Table = Table(0x2_9C32);
/// Always the same in *Champion Edition*.
const REST: u8 = 0x1E;
/// Closer than this, everything is dangerous.
const VERY_NEAR: i16 = 0x10;
const NEAR: i16 = 0x40;

/// Kinds of attacks that are not dangerous on the ground.
const JUMP_ATTACK: u8 = 6;
const LONG_JUMP_ATTACK: u8 = 0x18;
/// Attacks of somebody who jumps away, near an edge of the screen.
const AWAY: u8 = 0x17;
/// The part of the screen in which that does not matter.
const MIDDLE: (i16, u16) = (0x60, 0xC0);
const RIGHT_EDGE: i16 = 0xE0;

/// How the computer reacts to the attacks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Attention {
    /// It does not.
    #[default]
    None,
    /// At once.
    Quick,
    /// Maybe some steps later.
    Slow,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Sight {
    pub attention: Attention,
    /// An attack is coming.
    pub is_threatened: bool,
    /// The last one.
    pub threat: u8,
    /// Steps left before it reacts.
    pub reaction_wait: u8,
    /// The opponent has been near for long enough, so it attacks.
    pub pounces: bool,
    /// Steps left before deciding that, and after having decided not to.
    pounce_wait: u8,
    rest: u8,
}

impl Sight {
    pub fn stop_waiting(&mut self) {
        (self.pounces, self.pounce_wait, self.rest) = (false, 0, 0);
    }
}

/// An attack that somebody could get.
struct Danger {
    kind: u8,
    x: i16,
    faces_right: bool,
    /// What the attacker takes. Projectiles do not count it.
    room: i16,
}

impl Fighter {
    /// Looks for an attack that comes (`0x29C76`).
    pub(super) fn look(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        if self.cpu.sight.attention == Attention::None || !self.sees_danger(world, opponent)? {
            (self.cpu.sight.reaction_wait, self.cpu.sight.is_threatened) = (0, false);
        } else if self.cpu.sight.reaction_wait > 0 {
            self.cpu.sight.reaction_wait -= 1;
            self.cpu.sight.is_threatened = false;
        } else if !self.cpu.sight.is_threatened
            && self.cpu.sight.attention == Attention::Slow
            && !self.is_lucky(world, world.program.at(QUICK))?
        {
            self.cpu.sight.reaction_wait =
                draw(world.program, world.rng, world.program.at(REACTION_WAITS))?;
        } else {
            self.cpu.sight.is_threatened = true;
        }
        Ok(())
    }

    /// Looks at the projectile of the opponent and then at their attack (`0x29CEE`).
    fn sees_danger(&mut self, world: &World, opponent: &Fighter) -> Result<bool, DataError> {
        if let Some(projectile) = world.projectiles.of(opponent.player)
            && projectile.has_flown()
        {
            let danger = Danger {
                kind: projectile.pose.threat,
                x: projectile.pixel_x(),
                faces_right: projectile.faces_right,
                room: 0,
            };
            if self.is_reached(world, &danger)? {
                self.cpu.sight.threat = danger.kind;
                return Ok(true);
            }
        }
        let danger = Danger {
            kind: opponent.pose.threat,
            x: opponent.pixel_x(),
            faces_right: opponent.faces_right,
            room: opponent.character.half_width,
        };
        let jumps = if opponent.cpu.plays {
            opponent.airborne && opponent.cpu.jump_threatens
        } else {
            matches!(opponent.state, State::Jump(phase) if phase.is_in_air())
        };
        if !(jumps || opponent.attacking)
            || danger.kind > 0x7F
            || !self.is_reached(world, &danger)?
        {
            return Ok(false);
        }
        let kind = self.jump_danger(world, opponent, danger.kind)?;
        self.cpu.sight.threat = kind.unwrap_or(self.cpu.sight.threat);
        Ok(kind.is_some())
    }

    /// How dangerous an attack of somebody who jumps is (`0x29D40`).
    fn jump_danger(
        &self,
        world: &World,
        opponent: &Fighter,
        kind: u8,
    ) -> Result<Option<u8>, DataError> {
        if !matches!(kind, JUMP_ATTACK | LONG_JUMP_ATTACK) {
            return Ok(Some(kind));
        } else if world.program.is_champion() {
            // The first of them read how far this attack reaches, but did not look at it.
            let is_near = if world.program.is_super() {
                let dangers = long(
                    world.program,
                    world.program.at(DANGERS) + 4 * u32::from(self.character.index),
                )?;
                word(world.program, dangers + 2 * u32::from(AWAY))?
                    >= world.opponent_distance as u16
            } else {
                world.camera.place(opponent.pixel_x()) as u16 >= world.opponent_distance as u16
            };
            let leaves = is_near && leaves_screen(world, opponent);
            return Ok(Some(if leaves { AWAY } else { kind }));
        } else if !opponent.airborne {
            return Ok(None);
        }
        let dangers = long(
            world.program,
            world.program.at(DANGERS) + 4 * u32::from(opponent.character.index),
        )?;
        if word(world.program, dangers + 2 * u32::from(AWAY))? < world.opponent_distance as u16 {
            return Ok(None);
        }
        let place = world.camera.place(opponent.pixel_x()).abs() - MIDDLE.0;
        let leaves = if (place as u16) < MIDDLE.1 {
            return Ok(Some(kind));
        } else if opponent.velocity.0 < 0 {
            place < 0
        } else {
            place >= RIGHT_EDGE
        };
        Ok(leaves.then_some(AWAY))
    }

    /// Whether an attack is near enough and goes towards the player (`0x2B4C`).
    fn is_reached(&self, world: &World, danger: &Danger) -> Result<bool, DataError> {
        let x = self.pixel_x();
        if (x - danger.x).abs() < self.character.half_width + VERY_NEAR {
            return Ok(true);
        }
        let dangers =
            long(world.program, world.program.at(DANGERS) + 4 * u32::from(self.character.index))?;
        let reach = word(world.program, dangers + 2 * u32::from(danger.kind))?;
        let front = danger.x + if danger.faces_right { danger.room } else { -danger.room };
        let distance = x - front;
        Ok(reach >= distance.unsigned_abs() && (distance >= 0) == danger.faces_right)
    }

    /// Decides whether to attack because the opponent is near (`0x29BCC`).
    pub(super) fn watch(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        // In *Champion Edition* Bison is also wider for this when he celebrates.
        let champion = world.program.is_champion();
        let width = if champion { self.half_width() } else { self.character.half_width };
        let near = width + NEAR;
        if (self.pixel_x() - opponent.pixel_x()).abs() > near {
            self.cpu.sight.stop_waiting();
            return Ok(());
        }
        let wait = self.cpu.waits[1];
        let sight = &mut self.cpu.sight;
        if sight.rest > 0 {
            sight.rest -= 1;
        } else if sight.pounces {
        } else if sight.pounce_wait == 0 {
            sight.pounce_wait = wait;
        } else {
            sight.pounce_wait -= 1;
            if sight.pounce_wait == 0 {
                if self.is_lucky(world, world.program.at(POUNCES))? {
                    self.cpu.sight.pounces = true;
                } else {
                    self.cpu.sight.stop_waiting();
                    self.cpu.sight.rest = if world.program.is_champion() {
                        REST
                    } else {
                        draw(world.program, world.rng, world.program.at(RESTS))?
                    };
                }
            }
        }
        Ok(())
    }

    /// Whether the attack that it sees is new, so it has to choose how to react (`0x29DAC`).
    pub(super) fn has_to_react(&mut self, world: &World) -> bool {
        if world.program.is_champion() {
            self.cpu.turn = self.choose_turn(world.program.is_super());
            return self.cpu.turn.is_some();
        }
        let cpu = &mut self.cpu;
        let reacts = !cpu.has_reacted
            && !cpu.plan.is_busy
            && if cpu.script.is_reacting {
                cpu.sight.threat != cpu.script.threat
            } else {
                cpu.sight.is_threatened
            };
        cpu.has_reacted |= reacts;
        reacts
    }

    fn sees_only_projectile(&self, world: &World) -> bool {
        if world.program.is_champion() {
            self.reacts_to_projectile(world.program)
        } else {
            self.cpu.script.reacts_to_projectile()
        }
    }

    /// The projectile of the opponent is nearer than them.
    pub(super) fn distance_to_danger(&self, world: &World, opponent: &Fighter) -> i16 {
        let distance = world.distance;
        match world.projectiles.of(opponent.player) {
            Some(projectile) if self.sees_only_projectile(world) => {
                (projectile.pixel_x() - self.pixel_x()).abs().min(distance)
            }
            _ => distance,
        }
    }
}

/// Whether somebody jumps out of the screen from near its edge. Only in *Champion Edition*, where
/// the others stay as dangerous (`0x3C1F4`).
fn leaves_screen(world: &World, opponent: &Fighter) -> bool {
    let place = world.camera.place(opponent.pixel_x()) as u16;
    let goes_out = if place < MIDDLE.0 as u16 {
        opponent.velocity.0 < 0
    } else {
        place >= MIDDLE.0 as u16 + MIDDLE.1 && opponent.velocity.0 >= 0
    };
    opponent.airborne && goes_out
}

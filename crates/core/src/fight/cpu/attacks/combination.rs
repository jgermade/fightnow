//! Attacks that the computer of *Champion Edition* cancels with a special move when they hit
//! (`0x468AE`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{Attack, State, fighter::Style, word},
    rom::Table,
    sound::orders,
};

/// By character and then by number, 16 bytes each.
const COMBINATIONS: Table = Table::champion(0x4_BDF4);

/// The one that goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight::cpu) struct Combination {
    /// The kind of the special move that follows. There may be none.
    next: Option<u8>,
    /// It needs that its last projectile is gone.
    needs_projectile: bool,
    /// The attack made both stop.
    has_hit: bool,
}

/// The number of the special moves that starts one.
fn number(style: Style) -> Option<u8> {
    match style {
        Style::Guile | Style::Zangief | Style::Dhalsim | Style::Blanka => Some(4),
        Style::Ryu | Style::Balrog | Style::Bison => Some(6),
        Style::Sagat | Style::Vega => Some(8),
        Style::Honda | Style::ChunLi => None,
        // The computer does not play with them yet.
        Style::Cammy | Style::Hawk | Style::FeiLong | Style::DeeJay => None,
    }
}

impl Fighter {
    /// Advances the combination, or starts it. Returns false if it does not follow any.
    pub(super) fn advance_combination(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<bool, DataError> {
        let asked = self.cpu.plan.attack;
        if !started {
            self.cpu.combination = None;
            let starts = world.program.is_champion()
                && asked.is_special
                && !matches!(kind, Attack::Throw(_))
                && number(self.character.style) == Some(asked.kind);
            if starts {
                self.state = State::Attack { kind, started: true };
                self.start_combination(world)?;
            }
            return Ok(starts);
        }
        let Some(combination) = self.cpu.combination else { return Ok(false) };
        if self.hitstop > 0 {
            self.hitstop -= 1;
            self.feel_hit();
            self.cpu.combination = Some(Combination { has_hit: true, ..combination });
            return Ok(true);
        }
        self.advance_pose(world.program)?;
        if self.animation_ended() {
            self.cpu.combination = None;
            self.forget_attack();
            if self.pose.crouched {
                self.crouch_again(world, opponent)?;
            } else {
                self.stand_again(world, opponent)?;
            }
            return Ok(true);
        } else if !combination.has_hit {
            return Ok(true);
        }
        let has_projectile = world.projectiles.of(self.player).is_some();
        match combination.next {
            Some(next)
                if opponent.health >= 0 && !(combination.needs_projectile && has_projectile) =>
            {
                self.cpu.combination = None;
                self.cpu.plan.attack.kind = next;
                self.state = State::Attack { kind, started: false };
                Ok(false)
            }
            _ => {
                self.cpu.combination = Some(Combination { has_hit: false, ..combination });
                Ok(true)
            }
        }
    }

    fn start_combination(&mut self, world: &mut World) -> Result<(), DataError> {
        let program = world.program;
        let list = program.at(COMBINATIONS);
        let list = list + u32::from(word(program, list + 2 * u32::from(self.character.index))?);
        let entry = list + 16 * u32::from(self.cpu.plan.attack.combination);
        let number = |i| word(program, entry + 2 * i);
        // The variant and the special move are not the same from far away.
        let far = u32::from(world.distance as u16 > number(0)?);
        let next = number(4 + far)? as i16;
        self.cpu.combination = Some(Combination {
            next: u8::try_from(next).ok().map(|next| 2 * next),
            needs_projectile: number(7)? != 0,
            has_hit: false,
        });
        self.show_entry(program, number(1)?, number(2 + far)? as u8)?;
        world.sounds.push(orders::SWING + number(6)?);
        Ok(())
    }
}

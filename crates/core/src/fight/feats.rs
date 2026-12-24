//! What *Super Street Fighter II* congratulates the players for, and gives them points for.

use super::{Fighter, State, hit::reaction, score};
use crate::{
    DataError,
    boxes::AttackEffect,
    rom::{Program, Table},
};

/// Something that is worth a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feat {
    /// Some hits in a row: how many after the second one.
    Combo(u8),
    /// The first one of the round to hit or hold the other.
    FirstAttack,
    /// Out of the dizziness without being hit.
    Recovery,
    /// A special move just after getting up or recovering from a hit.
    Reversal,
}

/// Points of each hit of a combo in decimal digits, by its strength, and when it is like the last one (`0x9247C`).
const POINTS: Table = Table::only_super(0x9_24D0);
/// That of the special moves.
const SPECIAL: u8 = 3;

/// The hits that somebody gets in a row (`0x9233E`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Streak {
    /// Those after the first one.
    hits: u8,
    /// Strength of the last one.
    strength: u8,
    /// Points for the opponent.
    points: u32,
}

impl Streak {
    fn add(&mut self, program: &Program, strength: u8) -> Result<(), DataError> {
        let address = program.at(POINTS) + 2 * u32::from(strength);
        let digits = program.u16(address).ok_or(DataError { address })?;
        self.points += score::decimal(digits.into());
        Ok(())
    }
}

impl Fighter {
    /// Counts a hit before its reaction starts.
    pub(super) fn count_hit(
        &mut self,
        program: &Program,
        effect: &AttackEffect,
    ) -> Result<(), DataError> {
        let strength = if effect.scores_more { SPECIAL } else { effect.strength };
        let guards = matches!(self.impact.reaction, reaction::GUARD | reaction::GUARD_LOW);
        if matches!(self.state, State::Hurt(_)) && !guards {
            if self.stunned || self.dizzy {
                self.streak.hits = 0;
            } else {
                self.streak.hits = self.streak.hits.saturating_add(1);
                let last = self.streak.strength;
                if self.streak.hits == 1 {
                    self.streak.add(program, last)?;
                }
                self.streak.add(program, if last == strength { strength + 4 } else { strength })?;
            }
        }
        self.streak.strength = strength;
        Ok(())
    }

    /// The hits in a row end, and the opponent can boast about them (`0x6B2B6`).
    pub(super) fn end_streak(&mut self, opponent: &mut Fighter) {
        if let Some(number) = core::mem::take(&mut self.streak.hits).checked_sub(1) {
            opponent.feat = Some(Feat::Combo(number));
        }
    }

    /// What there is to congratulate the player for, with the points of the hits of a combo.
    pub(super) fn take_feat(&mut self, opponent: &mut Fighter) -> Option<(Feat, u32)> {
        let feat = self.feat.take()?;
        let points = core::mem::take(&mut opponent.streak.points);
        Some((feat, if matches!(feat, Feat::Combo(_)) { points } else { 0 }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::fighter::{HurtPhase, TEST};
    use alloc::vec;

    #[test]
    fn the_hits_in_a_row_are_counted_after_the_second_one() {
        let mut data = vec![0; 0x9_2500];
        for (entry, digits) in [0x100_u16, 0x500, 0x1000, 0x2000, 0x100].into_iter().enumerate() {
            data[0x9_24D0 + 2 * entry..][..2].copy_from_slice(&digits.to_be_bytes());
        }
        let program = Program::super_game(data);
        let effect = |strength, scores_more| AttackEffect {
            claw: false,
            damage: 1,
            scores_more,
            id: 1,
            sound: 0,
            height: 0,
            stun: 0,
            strength,
            spread: 0,
            spread_hurt: 0,
            reaction: 0,
        };
        let [mut one, mut two] =
            [Fighter::ready(TEST, 500, true), Fighter::ready(TEST, 600, false)];
        two.count_hit(&program, &effect(0, false)).unwrap();
        two.end_streak(&mut one);
        assert_eq!(one.take_feat(&mut two), None);
        two.state = State::Hurt(HurtPhase::Recoil);
        two.count_hit(&program, &effect(0, false)).unwrap();
        two.count_hit(&program, &effect(0, true)).unwrap();
        two.end_streak(&mut one);
        assert_eq!(one.take_feat(&mut two), Some((Feat::Combo(1), 100 + 100 + 2000)));
        assert_eq!(one.take_feat(&mut two), None);
        // Those of who is dizzy do not count.
        two.count_hit(&program, &effect(0, false)).unwrap();
        two.dizzy = true;
        two.count_hit(&program, &effect(0, false)).unwrap();
        two.end_streak(&mut one);
        assert_eq!(one.take_feat(&mut two), None);
    }
}

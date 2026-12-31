//! What stops a hit and what it causes in *Super Street Fighter II* (`0x929B8` and `0x92A70`):
//! each kind of attack says both things with the number of its reaction.

use super::{
    Fighter,
    hit::{Guard, reaction},
};
use crate::boxes::AttackEffect;

/// How an attack has to be blocked.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Needs {
    /// Any guard, but the legs only crouching.
    Usual,
    Standing,
    Crouching,
    Any,
}

pub(super) fn needs(kind: u8) -> Needs {
    match kind {
        0x0C | 0x24 | 0x26 | 0x34 => Needs::Standing,
        0x0E | 0x28 => Needs::Crouching,
        0x14 | 0x18..=0x22 | 0x2A | 0x32 | 0x36 => Needs::Any,
        _ => Needs::Usual,
    }
}

/// Which guard stops an attack that touches a part: the head, the body or the legs. The special
/// moves always take some health.
pub(super) fn guard(effect: &AttackEffect, part: u8, victim: &Fighter) -> Guard {
    let crouching = match victim.pose.guard {
        0 => return Guard::Open,
        1 => false,
        _ => true,
    };
    let stops = match needs(effect.reaction) {
        Needs::Usual => crouching || part != 2,
        Needs::Standing => !crouching,
        Needs::Crouching => crouching,
        Needs::Any => true,
    };
    match (stops, effect.scores_more) {
        (false, _) => Guard::Open,
        (true, true) => Guard::Chip,
        (true, false) => Guard::Closed,
    }
}

/// The reaction to an attack, and whether it counts as that of a special move.
pub(super) fn react(effect: &AttackEffect, part: u8, victim: &Fighter) -> (u8, bool) {
    let (kind, crouched) = (effect.reaction, victim.pose.crouched);
    let guarded =
        victim.blocked.then_some(if crouched { reaction::GUARD_LOW } else { reaction::GUARD });
    let low = if crouched { reaction::CROUCHED } else { reaction::LOW };
    // In the air most of them are the same.
    let in_air = match kind {
        0..=0x10 | 0x1E => Some((reaction::AIR, true)),
        0x14 | 0x16 | 0x20 | 0x28 | 0x2C => Some((reaction::TUMBLE, false)),
        0x24 => Some((reaction::AIR, false)),
        0x2A | 0x30 | 0x32 | 0x36 => Some((reaction::BURNED, false)),
        _ => None,
    };
    if victim.airborne
        && let Some((reaction, counts)) = in_air
    {
        return (reaction, counts && effect.scores_more);
    }
    let reaction = match kind {
        0x10 | 0x12 => kind,
        0..=0x0A => guarded.unwrap_or(if crouched { reaction::CROUCHED } else { 2 * part }),
        0x0C => guarded.unwrap_or(low),
        0x24 => return (guarded.unwrap_or(low), false),
        0x2A | 0x30 if crouched => return (guarded.unwrap_or(0x30), false),
        0x32 | 0x36 if guarded.is_none() && part != 0 => 0x36,
        _ => guarded.unwrap_or(kind),
    };
    (reaction, effect.scores_more)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::fighter::TEST;

    const EFFECT: AttackEffect = AttackEffect {
        claw: false,
        damage: 1,
        scores_more: false,
        id: 1,
        sound: 0,
        height: 0,
        stun: 0,
        strength: 0,
        spread: 0,
        spread_hurt: 0,
        reaction: 0,
    };

    fn victim(guard: u8) -> Fighter {
        let mut victim = Fighter::ready(TEST, 600, true);
        victim.pose.guard = guard;
        victim
    }

    #[test]
    fn each_kind_of_attack_needs_a_guard() {
        let stopped = |kind, part| {
            let effect = AttackEffect { reaction: kind, ..EFFECT };
            [0, 1, 2].map(|pose| guard(&effect, part, &victim(pose)) == Guard::Closed)
        };
        assert_eq!(stopped(0, 0), [false, true, true]);
        assert_eq!(stopped(0, 2), [false, false, true]);
        assert_eq!(stopped(0x0C, 2), [false, true, false]);
        assert_eq!(stopped(0x0E, 0), [false, false, true]);
        assert_eq!(stopped(0x14, 2), [false, true, true]);
        let special = AttackEffect { scores_more: true, ..EFFECT };
        assert!(guard(&special, 0, &victim(1)) == Guard::Chip);
    }

    #[test]
    fn each_kind_of_attack_has_its_reaction() {
        let effect = |kind| AttackEffect { reaction: kind, scores_more: true, ..EFFECT };
        let mut standing = victim(0);
        assert_eq!(react(&effect(2), 1, &standing), (2, true));
        assert_eq!(react(&effect(0x32), 0, &standing), (0x32, true));
        assert_eq!(react(&effect(0x32), 2, &standing), (0x36, true));
        standing.airborne = true;
        assert_eq!(react(&effect(2), 1, &standing), (reaction::AIR, true));
        assert_eq!(react(&effect(0x2A), 1, &standing), (reaction::BURNED, false));
        let mut low = victim(2);
        low.pose.crouched = true;
        assert_eq!(react(&effect(0x2A), 1, &low), (0x30, false));
        low.blocked = true;
        assert_eq!(react(&effect(0x2A), 1, &low), (reaction::GUARD_LOW, false));
    }
}

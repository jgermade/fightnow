//! What the [training](crate::training) sees and changes in a fight.

use super::{Action, End, Fight, GUARDED, Hurt, Jump, Phase, Player};
use crate::{
    DataError,
    alpha::character::{Area, Frame},
    rom::Memory,
    training::{Kind, Mark, Need, Seen},
};
use alloc::vec::Vec;

/// The row of the picture where the feet of the players are when the view is not up, and their height in the stage then.
const GROUND: i32 = 240;
/// How far ahead the next blow is looked for, in frames.
const AHEAD: usize = 24;
const FULL_METER: u8 = 0x90;
const FULL_TIME: u8 = 99;

impl Fight {
    /// What both players do now.
    pub(in crate::alpha) fn seen(&self, program: &Memory) -> Result<[Seen; 2], DataError> {
        Ok([self.seen_of(program, 0)?, self.seen_of(program, 1)?])
    }

    fn seen_of(&self, program: &Memory, side: usize) -> Result<Seen, DataError> {
        let (own, other) = (&self.players[side], &self.players[1 - side]);
        let is_guarding = match own.action {
            Action::Hurt(Hurt::Start) => own.harm.reaction == GUARDED,
            Action::Hurt(Hurt::StopGuarding) => true,
            Action::Hurt(Hurt::End(end, _)) => matches!(end, End::Guarding | End::GuardingInAir),
            _ => false,
        };
        let is_struck = matches!(own.action, Action::Hurt(_) | Action::Held { .. });
        let is_attacking = matches!(
            own.action,
            Action::Attack { .. }
                | Action::Special { .. }
                | Action::Throw { .. }
                | Action::Jump(Jump::Attack)
        );
        let feared = self.shots.feared(other.team);
        let threat = other.is_in_danger(program, feared, own)?.then(|| own.need(program));
        Ok(Seen {
            opponent_at_right: own.wants_right,
            is_hurt: is_struck && !is_guarding,
            is_guarding,
            is_in_air: own.is_in_air,
            is_attacking,
            has_blow: own.is_attacking && own.boxes(program)?.attack.is_some(),
            has_shot: self.shots.iter().any(|shot| shot.is_ready && shot.owner == own.side),
            is_stopped: own.stop > 0,
            health: own.health,
            threat: threat.transpose()?,
        })
    }

    /// The boxes, in the picture of the original.
    pub(in crate::alpha) fn marks(&self, program: &Memory) -> Result<Vec<Mark>, DataError> {
        let mark = |kind, [x, y]: [i16; 2], area: Area| {
            let x = i32::from(x) - i32::from(self.view.x);
            let y = GROUND - (i32::from(y) - i32::from(self.view.y));
            Mark::around(kind, [x, y], [area.width, area.height].map(i32::from))
        };
        let (mut marks, mut attacks) = (Vec::new(), Vec::new());
        for own in self.players.all() {
            let boxes = own.boxes(program)?;
            let weak = boxes.weak.into_iter().flatten().map(|area| (Kind::Weak, area));
            for (kind, area) in boxes.push.map(|area| (Kind::Push, area)).into_iter().chain(weak) {
                marks.push(mark(kind, own.center(&area), area));
            }
            if let Some(area) = boxes.attack.filter(|_| own.is_attacking) {
                attacks.push(mark(Kind::Attack, own.center(&area), area));
            }
        }
        for shot in self.shots.iter() {
            if let Some((strike, _)) = shot.attack(program, &self.view)? {
                attacks.push(mark(Kind::Attack, shot.center(&strike.area), strike.area));
            }
        }
        marks.extend(attacks);
        Ok(marks)
    }

    /// Gives a player this health. If they are free, they also have all of the meter and of the guard again.
    pub(in crate::alpha) fn heal(&mut self, side: usize, health: i16, is_free: bool) {
        let own = &mut self.players[side];
        own.health = health;
        if is_free && own.shadows.is_none() {
            own.meter = FULL_METER;
            own.guard.used = 0;
        }
    }

    /// The time does not go on.
    pub(in crate::alpha) fn stop_clock(&mut self) {
        if self.round.phase == Phase::Fight {
            (self.round.time, self.round.ticks) = (FULL_TIME, self.round.second);
        }
    }
}

impl Player {
    /// How the blow that they are doing has to be guarded, also before it can hit.
    fn need(&self, program: &Memory) -> Result<Need, DataError> {
        let mut frame = self.animation.frame;
        for _ in 0..AHEAD {
            if let Some(strike) = self.character.strike(program, &frame)? {
                return Ok(strike.need());
            }
            let Some(next) = frame.next(program)? else { break };
            frame = Frame::read(program, next)?;
        }
        Ok(if self.has_to_be_guarded_low() { Need::Crouching } else { Need::Any })
    }
}

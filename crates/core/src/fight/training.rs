//! What the [training](crate::training) sees and changes in a fight.

use super::{
    Clock, Fight, Fighter, Scenery,
    fighter::{Grip, JumpPhase, State},
    hit,
};
use crate::{
    DataError,
    animation::Pose,
    boxes::{BoxKind, BoxTable, CollisionBox},
    rom::Program,
    sprite::Placement,
    training::{Kind, Mark, Need, Seen},
    video::SCREEN_ORIGIN,
};
use alloc::vec::Vec;

/// From where the other one guards (see [`Fighter::should_guard`]).
const NEAR: i16 = 0xE0;
/// How far ahead the next blow is looked for, in poses.
const AHEAD: usize = 24;
/// What goes no higher than this over the floor hits the legs.
const LOW: i16 = 48;

impl Fight {
    /// What both players do now.
    pub(crate) fn seen(&self, program: &Program) -> Result<[Seen; 2], DataError> {
        Ok([self.seen_of(program, 0)?, self.seen_of(program, 1)?])
    }

    fn seen_of(&self, program: &Program, side: usize) -> Result<Seen, DataError> {
        let own = &self.fighters[side];
        let is_struck = matches!(own.state, State::Hurt(_) | State::Thrown(_))
            || matches!(own.state, State::Defeated(_))
            || own.grip == Grip::Held
            // They do not know it yet.
            || own.health != own.settled_health;
        let is_held = own.grip == Grip::Held || matches!(own.state, State::Thrown(_));
        let is_guarding = is_struck && own.blocked && !is_held;
        let is_blow = matches!(
            own.state,
            State::Attack { .. } | State::Special { .. } | State::Jump(JumpPhase::Attack)
        );
        let shot = self.projectiles.of(own.player);
        let is_near = self.distance[1 - side] <= NEAR;
        let other = &self.fighters[1 - side];
        let threat = if own.attacking && is_near {
            Some(own.need(program)?)
        } else {
            let is_near = |x: i16| x.wrapping_sub(other.pixel_x()).abs() <= NEAR;
            shot.filter(|shot| is_near(shot.pixel_x())).map(|_| Need::Any)
        };
        Ok(Seen {
            opponent_at_right: own.opponent_at_right,
            is_hurt: is_struck && !is_guarding,
            is_guarding,
            is_in_air: own.airborne,
            is_attacking: !is_struck && (is_blow || own.grip == Grip::Holding),
            has_blow: hit::attack_of(program, own.boxes(program)?, &own.pose)?.is_some(),
            has_shot: shot.is_some(),
            is_stopped: own.hitstop > 0,
            health: own.health,
            threat,
        })
    }

    /// The boxes, in the picture of the original.
    pub(crate) fn marks(&self, program: &Program) -> Result<Vec<Mark>, DataError> {
        let mut marks = Vec::new();
        for own in &self.fighters {
            let boxes = own.boxes(program)?;
            for kind in BoxKind::ALL {
                let index = own.pose.boxes[kind as usize];
                let at = (own.pixel_x(), own.pixel_y());
                if let Some(area) = boxes.get(program, kind, index)? {
                    marks.push(self.mark(kind, area, at, own.faces_right));
                }
            }
        }
        for shot in self.projectiles() {
            if let Some((area, _)) = shot.attack(program)? {
                let at = (shot.pixel_x(), shot.pixel_y());
                marks.push(self.mark(BoxKind::Attack, area, at, shot.faces_right));
            }
        }
        // What hits is over the rest.
        marks.sort_by_key(|mark| match mark.kind {
            Kind::Push => 0,
            Kind::Weak => 1,
            Kind::Weaker => 2,
            Kind::Attack => 3,
        });
        Ok(marks)
    }

    fn mark(&self, kind: BoxKind, area: CollisionBox, at: (i16, i16), faces_right: bool) -> Mark {
        let kind = match kind {
            BoxKind::Head | BoxKind::Body | BoxKind::Legs => Kind::Weak,
            BoxKind::Weak => Kind::Weaker,
            BoxKind::Attack => Kind::Attack,
            BoxKind::Push => Kind::Push,
        };
        let placement = Placement::screen(at, (self.camera.x, self.camera.y));
        let x = if faces_right { -area.x } else { area.x };
        let middle = [placement.x as i16 + x, placement.y as i16 - area.y].map(i32::from);
        let [left, top] = [SCREEN_ORIGIN.0, SCREEN_ORIGIN.1].map(|one| one as i32);
        let size = [area.half_width, area.half_height].map(i32::from);
        Mark::around(kind, [middle[0] - left, middle[1] - top], size)
    }

    /// Gives a player this health, which is not because of a blow.
    pub(crate) fn heal(&mut self, side: usize, health: i16) {
        let own = &mut self.fighters[side];
        let more = health - own.health;
        own.health += more;
        own.settled_health += more;
    }

    /// Takes out what somebody could break and what the stage does, as it is not seen.
    pub(crate) fn clear_stage(&mut self) {
        (self.crates, self.scenery) = (Some(Vec::new()), Some(Scenery::Nothing));
    }

    /// The time does not go on.
    pub(crate) fn stop_clock(&mut self) {
        self.time = Clock::START;
    }
}

impl Fighter {
    /// How the blow that they are doing has to be guarded, also before it can hit.
    fn need(&self, program: &Program) -> Result<Need, DataError> {
        let boxes: BoxTable = self.boxes(program)?;
        let mut pose = self.pose;
        for _ in 0..AHEAD {
            if let Some((area, effect)) = hit::attack_of(program, boxes, &pose)? {
                let top = self.pixel_y() - Self::GROUND + area.y + area.half_height;
                return hit::need(program, &effect, top <= LOW);
            }
            pose = Pose::read(program, pose.next(program)?)?;
        }
        Ok(Need::Any)
    }
}

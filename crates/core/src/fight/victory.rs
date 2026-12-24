//! The scene after a round: the loser stays on the floor and the winner celebrates.

use super::{
    DefeatPhase, Fighter, Outcome, State, VictoryPhase, World,
    fighter::{Action, GuileAction, Style},
    guile,
    hit::reaction,
    hurt::Fall,
};
use crate::DataError;

/// Steps standing, before and after waiting for the slow motion.
const STAND: u8 = 5;
const WAIT: u8 = 40;
/// Which of 16 random numbers choose the second pose, after one and two rounds won.
const SECOND_POSE: [u16; 3] = [0x1082, 0xEF7D, 0xAAAA];

impl Fighter {
    /// Starts to celebrate if the round is over (`0x2CD9E`). Returns true if it is.
    pub(super) fn celebrate(&mut self, world: &World) -> Result<bool, DataError> {
        let Some(outcome) = world.outcome else { return Ok(false) };
        self.dizzy = false;
        let won = world.perfect.unwrap_or(outcome == Outcome::Winner(self.player));
        self.state = if won {
            State::Victory(VictoryPhase::Start)
        } else {
            State::Regret(VictoryPhase::Start)
        };
        if self.cpu.plays && world.program.is_super() {
            // The original forgets here that it was in the air (`0x6DEA8`).
            (self.airborne, self.boss.was_airborne) = (false, false);
        }
        self.show(world.program, Action::Won, 0)?;
        Ok(true)
    }

    /// Until they celebrate, players can still fall from where they are (`0x2BD42`).
    pub(super) fn advance_victory(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
        phase: VictoryPhase,
    ) -> Result<(), DataError> {
        self.go_on_celebrating(world, opponent, phase)?;
        let waits = match phase {
            // Without a winner, not in the first step (`0x2BDC4`).
            VictoryPhase::Start => {
                world.outcome != Some(Outcome::Draw) && world.perfect != Some(false)
            }
            VictoryPhase::Prepare | VictoryPhase::Pose => false,
            _ => !matches!(self.state, State::Regret(VictoryPhase::Pose)),
        };
        if waits && !self.cpu.plays && self.loses_floor() { self.drop_down(world) } else { Ok(()) }
    }

    fn go_on_celebrating(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
        phase: VictoryPhase,
    ) -> Result<(), DataError> {
        let guile = self.character.style == Style::Guile;
        let zangief = self.character.style == Style::Zangief;
        let dhalsim = self.character.style == Style::Dhalsim;
        let chun_li = self.character.style == Style::ChunLi;
        let numbered = self.character.style.is_numbered();
        let boss = self.character.style.is_boss() && self.character.style != Style::Sagat;
        let wins = match world.perfect {
            Some(_) => 2,
            None => usize::from(world.wins.clamp(1, 2) - 1),
        };
        let regrets = matches!(self.state, State::Regret(_));
        let next = match phase {
            VictoryPhase::Start => {
                self.down_timer = STAND;
                VictoryPhase::Stand
            }
            VictoryPhase::Stand | VictoryPhase::Wait => {
                self.down_timer -= 1;
                if self.down_timer > 0 {
                    return Ok(());
                }
                if phase == VictoryPhase::Stand {
                    VictoryPhase::SlowMotion
                } else if regrets {
                    self.scene_ended = true;
                    self.show(world.program, Action::Regret, 0)?;
                    self.state = State::Regret(VictoryPhase::Pose);
                    return Ok(());
                } else {
                    VictoryPhase::Prepare
                }
            }
            VictoryPhase::SlowMotion if world.slow_motion.expected => return Ok(()),
            VictoryPhase::SlowMotion => {
                self.down_timer = WAIT;
                VictoryPhase::Wait
            }
            VictoryPhase::Prepare if guile => {
                self.scene_ended = true;
                let number = world.rng.next() % 16;
                let second = guile::SECOND_POSE[wins] >> number & 1;
                self.state = State::Victory(VictoryPhase::Pose);
                return self.show_guile(world.program, GuileAction::Victory, second as u8);
            }
            VictoryPhase::Prepare if zangief => {
                self.scene_ended = true;
                self.state = State::Victory(VictoryPhase::Pose);
                return self.show_zangief_victory(world, wins);
            }
            VictoryPhase::Prepare if dhalsim => {
                if !self.show_dhalsim_victory(world, wins)? {
                    return Ok(());
                }
                self.scene_ended = true;
                if world.program.is_super() {
                    self.state = State::Victory(VictoryPhase::Pose);
                    return Ok(());
                }
                VictoryPhase::Pose
            }
            VictoryPhase::Prepare if chun_li => {
                self.state = State::Victory(VictoryPhase::Pose);
                return self.show_chun_li_victory(world, wins);
            }
            VictoryPhase::Prepare if numbered => {
                self.state = State::Victory(VictoryPhase::Pose);
                let at_right = opponent.pixel_x() > self.pixel_x();
                if world.program.is_champion() {
                    self.faces_right = at_right;
                    return self.show_reworked_victory(world, wins);
                }
                return self.show_numbered_victory(world, at_right, wins);
            }
            VictoryPhase::Prepare if boss => {
                self.scene_ended = self.character.style != Style::Vega;
                self.state = State::Victory(VictoryPhase::Pose);
                let at_right = opponent.pixel_x() > self.pixel_x();
                return self.show_boss_victory(world, at_right, wins);
            }
            VictoryPhase::Prepare if self.character.style.is_challenger() => {
                self.state = State::Victory(VictoryPhase::Pose);
                self.scene_ended = matches!(self.character.style, Style::Cammy | Style::Hawk);
                return self.show_challenger_victory(world, wins);
            }
            VictoryPhase::Prepare => {
                if world.slow_motion.frames == 0 {
                    self.special_timer += 1;
                }
                // *Super Street Fighter II* waits one step less, and does not advance the pose. Sagat waits as before.
                let waits = !world.program.is_super() || self.character.style == Style::Sagat;
                if self.special_timer < if waits { 2 } else { 1 } {
                    return Ok(());
                }
                self.scene_ended = true;
                if self.character.style == Style::Sagat {
                    self.state = State::Victory(VictoryPhase::Pose);
                    return self.show_boss_victory(world, false, wins);
                }
                self.faces_right = self.opponent_at_right;
                let number = world.rng.next() % 16;
                let second = SECOND_POSE[wins] >> number & 1;
                self.show(world.program, Action::Victory, second as u8)?;
                if world.program.is_super() {
                    self.state = State::Victory(VictoryPhase::Pose);
                    return Ok(());
                }
                VictoryPhase::Pose
            }
            // After a draw they do not move, and those who regret in a bonus stage do not either.
            VictoryPhase::Pose
                if world.outcome == Some(Outcome::Draw) || world.perfect == Some(false) =>
            {
                return Ok(());
            }
            VictoryPhase::Pose if chun_li && !regrets => {
                let mark = self.pose_mark();
                if self.scene_ended && (1..0x80).contains(&mark) {
                    world.sounds.push(mark.into());
                }
                self.advance_pose(world.program)?;
                self.scene_ended |= self.pose_mark() != 0;
                return Ok(());
            }
            VictoryPhase::Pose if dhalsim && !regrets => {
                return self.advance_dhalsim_pose(world.program);
            }
            VictoryPhase::Pose if self.character.style.is_challenger() && !regrets => {
                self.scene_ended = true;
                return self.advance_challenger_victory(world);
            }
            VictoryPhase::Pose => {
                self.scene_ended = true;
                if self.character.style == Style::Balrog && !regrets {
                    self.throw_gloves(world);
                }
                let vega = self.character.style == Style::Vega;
                if (guile || zangief || numbered || vega) && !regrets && self.pose_mark() != 0 {
                    world.sounds.push(self.pose_mark().into());
                }
                return self.advance_pose(world.program);
            }
        };
        self.state = if regrets { State::Regret(next) } else { State::Victory(next) };
        if next == VictoryPhase::Prepare {
            self.special_timer = 0;
        } else if next == VictoryPhase::Pose {
            self.advance_pose(world.program)?;
        }
        Ok(())
    }

    /// Falls after the last hit and stays on the floor (`0x2C1F4`).
    pub(super) fn advance_defeat(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: DefeatPhase,
    ) -> Result<(), DataError> {
        if phase == DefeatPhase::Start && world.program.is_super() {
            // Each of the new ones falls as an old one (`0x6D530`).
            self.impact.reaction = match self.impact.reaction {
                0x2A | 0x30 | 0x32 | 0x36 => reaction::BURNED,
                0x34 => reaction::LAUNCHED,
                0x24..=0x2E => reaction::TUMBLE,
                other => other,
            };
        }
        if phase == DefeatPhase::Start {
            self.end_streak(opponent);
        }
        match phase {
            DefeatPhase::Start if self.impact.reaction == reaction::SHOCKED => {
                world.sounds.push(self.shout());
                self.state = State::Defeated(DefeatPhase::Shock);
                self.start_shock(world.program)
            }
            DefeatPhase::Shock => {
                if self.shake_with_shock(world, Fall::LastHit)? {
                    self.state = State::Defeated(DefeatPhase::Fall);
                }
                Ok(())
            }
            DefeatPhase::Start | DefeatPhase::Fall => {
                if phase == DefeatPhase::Start {
                    world.sounds.push(self.shout());
                }
                self.state = State::Defeated(DefeatPhase::Fall);
                if self.tumble(world, Fall::LastHit)? {
                    self.state = State::Defeated(DefeatPhase::Down);
                    self.scene_ended = true;
                }
                Ok(())
            }
            DefeatPhase::Rest | DefeatPhase::Down => {
                self.state = State::Defeated(DefeatPhase::Down);
                self.scene_ended = true;
                self.advance_pose(world.program)
            }
        }
    }
}

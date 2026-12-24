//! What the four bosses keep during their moves, and how they celebrate. Their attacks are
//! with the [other ones of the computer](super::cpu), and those of a person who plays with them, in
//! [`chosen`](super::chosen).

use super::{
    Entrance, Fighter, World, effects::Effect, fighter::Style, revised::by_game, score, word,
};
use crate::{
    DataError,
    boxes::BoxTable,
    rom::{Program, Table},
    sound::orders,
};

/// For a boss, the actions of the table of animations from here on are not those of the others.
const VICTORY: u16 = 0x40;
const BALROG_VICTORY: u16 = 0x4E;
const REVISED_BALROG_VICTORY: u16 = 0x52;
/// Which random numbers choose the second pose, after one and two rounds won.
const BISON_SECOND: [u32; 2] = [0x1044, 0xEFBB];
const SAGAT_SECOND: [u32; 2] = [0x2210, 0xF77B];
const BALROG_SECOND: [u32; 2] = [0xEEEF, 0x1110];
const VEGA_SECOND: [u32; 2] = [0x0007, 0xFFF8];
/// The same in *Champion Edition*, out of 32.
const CHAMPION_VEGA_SECOND: [u32; 2] = [0x1084, 0xDEFB];
/// Sagat laughs.
const LAUGH: u16 = 0x4A;

/// Half of the width of M. Bison with his arms open.
const WIDE: i16 = 0x32;
/// M. Bison with his cape, and when he throws it.
const CAPE: u16 = 0x42;
/// What Vega has in the hand in each pose, and which random numbers do not break it after some hits.
const CLAWS: Table = Table(0x3_C890);
/// The table of boxes of Vega without his claw.
const BOXES_WITHOUT_CLAW: u32 = 0xA_AB44;
/// In *Super Street Fighter II*, they are after those of the sixteen characters.
const NUMBER_WITHOUT_CLAW: u8 = 16;
const CLAW_HITS: u8 = 8;
const CLAW_STAYS: u16 = 0xDFDF;
const CLAW_POINTS: u32 = 0x12;

/// A sprite and its place.
type Held = (u32, (i16, i16));

/// What the original keeps for the move that is going on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Boss {
    /// Vega chooses his moves with a number.
    pub number: u16,
    /// The move is one of those that go on in several phases.
    pub special: bool,
    pub phase: u8,
    pub step: u8,
    pub timer: u8,
    /// Where a rush started.
    pub start: i16,
    /// How a stomp of M. Bison ended, if it touched somebody.
    pub stomp: Stomp,
    /// Changes the vertical speed of the stomp, and whether it already goes down.
    pub pull: i16,
    pub falls: bool,
    /// What he does after it.
    pub leap: Leap,
    /// The opponent looked to the right then.
    pub stomped_right: bool,
    /// Steps to the next cloud of dust of a rush.
    pub dust: u8,
    /// Speed of a tiger uppercut, with 16 fractional bits.
    pub speed: (i32, i32),
    /// Vega has reached his wall, and has not dived yet.
    pub on_wall: bool,
    /// Whether he was in the air in the step before: his claw is drawn as it was then (`0x7EB00`).
    pub was_airborne: bool,
    /// Hits that Vega has taken with his claw on, up to a number, and whether he has lost it.
    pub claw_hits: u8,
    pub claw_lost: bool,
    /// M. Bison opens his arms when he wins.
    pub widened: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Stomp {
    #[default]
    Missed,
    /// On the head of somebody on the ground.
    Clean,
    /// Blocked, in the air, or the last hit.
    Other,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Leap {
    /// Falls on his feet.
    #[default]
    Away,
    /// Turns in the air.
    Back,
    /// Goes over the opponent, and slides.
    Over,
}

impl Style {
    /// Those that only the computer uses in *The World Warrior*.
    pub(super) fn is_boss(self) -> bool {
        matches!(self, Self::Balrog | Self::Bison | Self::Sagat | Self::Vega)
    }
}

impl Fighter {
    /// How far from the edges of the screen it stays.
    pub(super) fn half_width(&self) -> i16 {
        if self.boss.widened { WIDE } else { self.narrow.unwrap_or(self.character.half_width) }
    }

    /// The computer waits for the fight (`0x28822`).
    pub(super) fn wait_as_boss(&mut self, world: &mut World) -> Result<(), DataError> {
        if self.character.style != Style::Bison || world.entrance == Entrance::None {
            return self.advance_pose(world.program);
        }
        // His cape (`0x365C4`).
        match self.boss.phase {
            0 => {
                self.boss.phase = 1;
                return self.show_entry(world.program, CAPE, 0).map(drop);
            }
            1 if world.entrance == Entrance::Ready => {
                self.boss.phase = 2;
                return self.show_entry(world.program, CAPE, 1).map(drop);
            }
            2 if self.pose_mark() != 0 => {
                self.boss.phase = 3;
                if let Some(place) = world.effects.take_place() {
                    world.effects.put(place, Effect::cape(self));
                    world.sounds.push(orders::SWING + 2);
                }
            }
            _ => {}
        }
        self.advance_pose(world.program)
    }

    pub(crate) fn is_bison(&self) -> bool {
        self.character.style == Style::Bison
    }

    /// In his first pose, Balrog throws his gloves (`0x377F0`).
    pub(super) fn throw_gloves(&mut self, world: &mut World) {
        if self.boss.special && self.pose_mark() != 0 {
            self.boss.special = false;
            for right in [true, false] {
                let Some(place) = world.effects.take_place() else { break };
                world.effects.put(place, Effect::glove(right, self));
            }
        }
    }

    /// Vega can lose his claw when he is hit (`0x2CA78`).
    pub(super) fn risk_claw(&mut self, world: &mut World) -> Result<(), DataError> {
        if self.character.style != Style::Vega || self.boss.claw_lost {
        } else if self.boss.claw_hits < CLAW_HITS {
            self.boss.claw_hits += 1;
        } else if CLAW_STAYS >> (world.rng.next() % 16) & 1 == 0 {
            self.boss.claw_lost = true;
            if let Some(place) = world.effects.take_place() {
                world.effects.put(place, Effect::claw(self));
                self.given_points += score::points(world.program, CLAW_POINTS)?;
            }
        }
        Ok(())
    }

    /// The boxes of the character. In *Champion Edition*, Vega reaches less without his claw
    /// (`0x27C6A` there).
    pub(super) fn boxes(&self, program: &Program) -> Result<BoxTable, DataError> {
        if self.boss.claw_lost && program.is_super() {
            return BoxTable::for_character(program, NUMBER_WITHOUT_CLAW);
        } else if self.boss.claw_lost && program.is_champion() {
            return Ok(BoxTable::at(BOXES_WITHOUT_CLAW));
        }
        BoxTable::for_character(program, self.character.index)
    }

    /// What Vega has in the hand, or on the face, in this pose: a sprite and its place.
    pub(crate) fn claw(&self, program: &Program) -> Result<Option<Held>, DataError> {
        if self.character.style != Style::Vega || self.boss.claw_lost {
            return Ok(None);
        }
        let address = self.pose.address + if program.is_champion() { 0x15 } else { 0x16 };
        let number = program.u8(address).ok_or(DataError { address })?;
        if number == 0 {
            return Ok(None);
        }
        let at = program.at(CLAWS) + 8 * u32::from(number);
        let sprite = program.u32(at + 4).ok_or(DataError { address: at })?;
        Ok(Some((sprite, (word(program, at)? as i16, word(program, at + 2)? as i16))))
    }

    /// Celebrates (`0x36F0C`, `0x36F6A`, `0x3778A` and `0x3816C`).
    pub(super) fn show_boss_victory(
        &mut self,
        world: &mut World,
        opponent_at_right: bool,
        wins: usize,
    ) -> Result<(), DataError> {
        let program = world.program;
        let mut second = |numbers: [u32; 2], random: u8| {
            numbers[wins.min(1)] >> (world.rng.next() % random) & 1 != 0
        };
        match self.character.style {
            Style::Bison => {
                let second = second(BISON_SECOND, 16);
                self.faces_right = self.opponent_at_right;
                self.boss.widened = !second;
                self.show_entry(program, VICTORY, second.into())?;
            }
            Style::Sagat => {
                let second = second(SAGAT_SECOND, 32);
                self.faces_right = self.opponent_at_right;
                if second {
                    world.sounds.push(LAUGH);
                }
                self.show_entry(program, VICTORY, second.into())?;
                if !program.is_super() {
                    self.advance_pose(program)?;
                }
            }
            Style::Balrog => {
                let second = second(BALROG_SECOND, 16);
                self.boss.special = !second;
                let action = by_game(program, BALROG_VICTORY, REVISED_BALROG_VICTORY);
                self.show_entry(program, action, second.into())?;
                self.advance_pose(program)?;
            }
            _ => {
                let second = if program.is_champion() {
                    second(CHAMPION_VEGA_SECOND, 32)
                } else {
                    second(VEGA_SECOND, 16)
                };
                self.show_entry(program, VICTORY, second.into())?;
                self.faces_right = opponent_at_right;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        BISON, Camera, Fight, RYU, VEGA,
        effects::{STAGE_END, Surroundings},
    };
    use super::*;
    use crate::{rng::Rng, stage};
    use alloc::{vec, vec::Vec};

    const CLAW: usize = 0x3_9F16;
    const CLAW_WORTH: u32 = 3000;

    /// The poses of the debris never end, and a lost claw is worth something.
    fn program() -> Program {
        let mut data = vec![0; 0x8_0000];
        let mut put = |at: usize, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(CLAW, &[0x7FFF]);
        put(0x600E + CLAW_POINTS as usize, &[0x100]);
        put(0x610A, &[0, 0x3000]);
        Program::new(data)
    }

    fn fight() -> Fight {
        Fight::new([RYU, VEGA], stage::VEGA, Rng::POWER_ON)
    }

    fn hit(fight: &mut Fight, program: &Program) {
        let mut world = World {
            program,
            rng: &mut fight.rng,
            buttons: Default::default(),
            opponent_pressed: 0,
            distance: 0,
            opponent_distance: 0,
            height: 0,
            contact: &mut fight.contact,
            throwing: false,
            hold: &mut fight.hold,
            effects: &mut fight.effects,
            quake: &mut fight.quake,
            projectiles: &mut fight.projectiles,
            sounds: &mut fight.sounds,
            waiting: false,
            entrance: Entrance::None,
            outcome: None,
            time_over: false,
            time_left: 99,
            camera_y: 0,
            is_show: false,
            camera_x: 448,
            clock: 0,
            slow_motion: fight.slow_motion,
            wins: 0,
            perfect: None,
            stage: fight.stage,
        };
        fight.fighters.iter_mut().for_each(|fighter| fighter.risk_claw(&mut world).unwrap());
    }

    #[test]
    fn vega_loses_his_claw_after_some_hits() {
        let (program, mut fight) = (program(), fight());
        let before = fight.fighters[1].given_points;
        for _ in 0..CLAW_HITS {
            hit(&mut fight, &program);
        }
        // Until then there is no luck in it.
        assert_eq!(fight.rng, Rng::POWER_ON);
        assert!(!fight.fighters[1].boss.claw_lost);
        let more = (1..500).find(|_| {
            hit(&mut fight, &program);
            fight.fighters[1].boss.claw_lost
        });
        assert!(more.is_some());
        assert_eq!(fight.fighters[1].given_points - before, CLAW_WORTH);
        // It is lost only once, and the others have none.
        hit(&mut fight, &program);
        assert_eq!(fight.effects.iter().count(), 1);
        assert!(!fight.fighters[0].boss.claw_lost);
        assert_eq!(fight.fighters[1].claw(&program), Ok(None));
    }

    #[test]
    fn without_his_claw_vega_reaches_less() {
        let mut data = vec![0; 0xB_0000];
        let table = BOXES_WITHOUT_CLAW as usize;
        // The boxes of the head start here.
        data[table + 1] = 12;
        data[table + 16..table + 20].copy_from_slice(&[1, 2, 3, 4]);
        let mut fight = fight();
        let width = |fight: &Fight, program: &Program| {
            let boxes = fight.fighters[1].boxes(program).unwrap();
            boxes.get(program, crate::boxes::BoxKind::Head, 1).unwrap().unwrap().half_width
        };
        let (first, champion) = (Program::new(data.clone()), Program::champion(data));
        assert_eq!((width(&fight, &first), width(&fight, &champion)), (0, 0));
        fight.fighters[1].boss.claw_lost = true;
        assert_eq!((width(&fight, &first), width(&fight, &champion)), (0, 3));
    }

    /// Where the effects are in each step, while they are seen.
    fn follow(fight: &mut Fight, program: &Program, steps: usize) -> Vec<(i16, i16)> {
        let mut seen = Vec::new();
        for clock in 0..steps {
            let around = Surroundings {
                program,
                fighters: &fight.fighters,
                camera: &Camera { ..fight.camera },
                clock: clock as u8,
                shaking: false,
                cheering: false,
                is_over: false,
                in_bath: false,
            };
            fight.effects.step(0..u8::MAX, &around, (&mut fight.rng, &mut fight.sounds)).unwrap();
            let one = fight.effects.iter().next().map(|(_, one)| one);
            seen.extend(one.and_then(|one| one.pose().map(|_| (one.pixel_x(), one.pixel_y()))));
        }
        seen
    }

    #[test]
    fn a_lost_claw_bounces_and_then_goes() {
        let (program, mut fight) = (program(), fight());
        fight.camera.x = 448;
        fight.fighters[1].faces_right = true;
        fight.fighters[1].x = 700 << 16;
        let claw = Effect::claw(&fight.fighters[1]);
        fight.effects.push(claw);
        let seen = follow(&mut fight, &program, 300);
        assert!(seen.len() > 20 && seen.len() < 0x100, "{}", seen.len());
        // To the back of who had it.
        assert!(seen.windows(2).all(|two| two[1].0 < two[0].0));
        assert!(seen.iter().all(|(_, y)| *y >= Fighter::GROUND));
        let floor = seen.iter().position(|(_, y)| *y <= Fighter::GROUND + 1).unwrap();
        assert!(seen[floor..].iter().any(|(_, y)| *y > Fighter::GROUND + 10));
        assert_eq!(fight.effects.iter().count(), 0);
    }

    #[test]
    fn a_broken_lamp_is_noticed_later_by_what_goes_before_it() {
        let program = program();
        // The place of the lamp, and whether who looks at it sees it at once.
        for (place, at_once) in [(STAGE_END - 1, true), (STAGE_END, false)] {
            let mut fight = Fight::new([RYU, BISON], stage::BISON, Rng::POWER_ON);
            fight.effects.put(place, Effect::lamp(1));
            follow(&mut fight, &program, 1);
            assert_eq!(fight.effects.broken_lamps(), [[false; 2]; 2]);
            follow(&mut fight, &program, 1);
            assert_eq!(fight.effects.broken_lamps(), [[false, true], [false, at_once]]);
            assert!(fight.effects.iter().count() > 1);
            follow(&mut fight, &program, 1);
            assert_eq!(fight.effects.broken_lamps(), [[false, true]; 2]);
        }
    }

    #[test]
    fn m_bison_needs_more_room_with_his_arms_open() {
        let mut bison = Fighter::ready(BISON, 600, true);
        assert_eq!(bison.half_width(), BISON.half_width);
        bison.boss.widened = true;
        assert_eq!(bison.half_width(), WIDE);
    }
}

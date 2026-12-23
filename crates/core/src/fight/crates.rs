//! The crates of Guile's stage (`0x2778E`). They break when somebody who has been thrown or
//! knocked down flies into them. The rest of the time nobody touches them.

use super::{
    Fighter,
    effects::{Effect, Effects},
    hit::{self, Anchor},
    score,
};
use crate::{
    DataError,
    animation::Pose,
    boxes::{BoxKind, BoxTable},
    rng::Rng,
    rom::Program,
    sound::orders::Asked,
    stage,
};
use alloc::vec::Vec;

const WHOLE: u32 = 0x2_786A;
const BROKEN: u32 = 0x2_78CC;
const BOXES: u32 = 0x2_798C;
/// The pieces that jump, and how high they start.
const PIECES: usize = 20;
const PIECES_HEIGHT: i16 = 0x2D;
/// Which piece is each one, by a random number (`0x2784C`).
const PIECE_KINDS: u32 = 0x2_784C;
/// Steps that the crate takes to break. The player stops for the same time.
const PAUSE: u8 = 6;
const SOUND: u16 = 0x32;
/// Entry of the table of points. Both players win them.
const POINTS: u32 = 8;

/// One of them. It stays there when it is broken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crate {
    position: (i16, i16),
    faces_right: bool,
    phase: Phase,
    /// What is shown.
    pub pose: Pose,
    timer: u16,
    /// Near enough to the screen to be drawn.
    near: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// It is not seen until its second step.
    New,
    Whole,
    /// Steps left until it breaks.
    Hit(u8),
    Broken,
}

impl Crate {
    fn new(program: &Program, position: (i16, i16), faces_right: bool) -> Result<Self, DataError> {
        let pose = Pose::read(program, WHOLE)?;
        let timer = pose.duration;
        Ok(Self { position, faces_right, phase: Phase::New, pose, timer, near: false })
    }

    /// Those of a stage.
    pub(super) fn all(program: &Program, number: u32) -> Result<Vec<Self>, DataError> {
        let crates = stage::crates(program, number)?.into_iter();
        crates.map(|(position, faces_right)| Self::new(program, position, faces_right)).collect()
    }

    /// Where it is.
    pub fn position(&self) -> (i16, i16) {
        self.position
    }

    /// Looking to the right.
    pub fn faces_right(&self) -> bool {
        self.faces_right
    }

    /// Whether it is drawn. In a wide view, also out of the screen of the original.
    pub fn is_visible(&self, wide: bool) -> bool {
        self.phase != Phase::New && (self.near || wide)
    }

    /// Advances one step.
    pub(super) fn step(
        &mut self,
        program: &Program,
        camera_x: i16,
        fighters: &mut [Fighter; 2],
        (rng, effects, sounds): (&mut Rng, &mut Effects, &mut Asked),
    ) -> Result<(), DataError> {
        self.near = (-0x40..=0x1C0).contains(&(self.position.0 - camera_x));
        match self.phase {
            Phase::New => self.phase = Phase::Whole,
            Phase::Whole => {
                for fighter in fighters.iter_mut().filter(|fighter| fighter.is_thrown_away()) {
                    if self.touches(program, fighter)? {
                        self.phase = Phase::Hit(PAUSE);
                        fighter.wall_pause = PAUSE;
                        sounds.push(SOUND);
                        let points = score::points(program, POINTS)?;
                        fighters.iter_mut().for_each(|fighter| fighter.given_points += points);
                        break;
                    }
                }
            }
            Phase::Hit(0) => {
                self.phase = Phase::Broken;
                for _ in 0..PIECES {
                    // Without a free place there are no more pieces, and no more numbers.
                    let Some(place) = effects.take_place() else { break };
                    let address = PIECE_KINDS + u32::from(rng.next() % 16);
                    let kind = program.u8(address).ok_or(DataError { address })?;
                    let at = (self.position.0, self.position.1 + PIECES_HEIGHT);
                    effects.put(place, Effect::splinter(kind, at));
                }
                self.pose = Pose::read(program, BROKEN)?;
                self.timer = self.pose.duration;
            }
            Phase::Hit(left) => self.phase = Phase::Hit(left - 1),
            Phase::Broken => {
                self.timer -= 1;
                if self.timer == 0 {
                    self.pose = Pose::read(program, self.pose.next(program)?)?;
                    self.timer = self.pose.duration;
                }
            }
        }
        Ok(())
    }

    fn touches(&self, program: &Program, fighter: &Fighter) -> Result<bool, DataError> {
        let index = |pose: &Pose| pose.boxes[BoxKind::Push as usize];
        let own = BoxTable::at(BOXES).get(program, BoxKind::Push, index(&self.pose))?;
        let theirs = BoxTable::for_character(program, fighter.character.index)?;
        let theirs = theirs.get(program, BoxKind::Push, index(&fighter.pose))?;
        let (Some(own), Some(theirs)) = (own, theirs) else { return Ok(false) };
        let (x, y) = self.position;
        let at = Anchor { x, y, faces_right: self.faces_right };
        Ok(hit::overlap((fighter.anchor(), theirs), (at, own)).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::{HurtPhase, State, fighter};
    use alloc::vec;

    /// The boxes of the crates and those of the players, of 20 by 20 pixels.
    fn program() -> Program {
        let mut data = vec![0; 0x8_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        let push = 2 * BoxKind::Push as u32;
        put(WHOLE, &[0xFFFF, 0x8000, 0, 0, 0, 0, 1]);
        put(BROKEN, &[1, 0x8000]);
        put(BROKEN + 24, &[2, 0x786A]);
        put(BOXES + push, &[0x40]);
        put(BOXES + 0x44, &[0, 0x0A0A]);
        put(crate::boxes::CHARACTERS + 8 * u32::from(fighter::TEST.index), &[0, 0x4000]);
        put(0x4000 + push, &[0x40]);
        put(0x4044, &[0, 0x0A0A]);
        put(0x600E + POINTS, &[0x100]);
        put(0x610A, &[0, 0x1000]);
        Program::new(data)
    }

    #[test]
    fn it_breaks_when_somebody_flies_into_it() {
        let program = program();
        let mut one = Crate::new(&program, (500, 40), false).unwrap();
        let mut fighters = [400, 485].map(|x| Fighter::ready(fighter::TEST, x, true));
        for fighter in &mut fighters {
            fighter.pose.boxes[BoxKind::Push as usize] = 1;
        }
        let (mut rng, mut effects) = (Rng::POWER_ON, Effects::new(6));
        let mut sounds = Asked::default();
        let mut step = |one: &mut Crate, fighters: &mut _| {
            let shown = (&mut rng, &mut effects, &mut sounds);
            one.step(&program, 448, fighters, shown).unwrap();
            effects.iter().count()
        };
        // Whoever walks or jumps goes through it.
        (0..3).for_each(|_| assert_eq!(step(&mut one, &mut fighters), 0));
        fighters[1].airborne = true;
        step(&mut one, &mut fighters);
        assert_eq!(one.phase, Phase::Whole);
        fighters[1].state = State::Thrown(HurtPhase::Recoil);
        step(&mut one, &mut fighters);
        assert_eq!(fighters.each_ref().map(|fighter| fighter.given_points), [1000; 2]);
        assert_eq!(fighters.each_ref().map(|fighter| fighter.wall_pause), [0, PAUSE]);
        // It takes some time, and nobody can break it again.
        for _ in 0..PAUSE {
            assert_eq!(step(&mut one, &mut fighters), 0);
        }
        assert_eq!(step(&mut one, &mut fighters), PIECES);
        assert_eq!(step(&mut one, &mut fighters), PIECES);
        assert_eq!((one.phase, one.pose.address), (Phase::Broken, WHOLE));
        assert_eq!(fighters[0].given_points, 1000);
    }

    #[test]
    fn it_is_drawn_when_it_is_near() {
        let program = program();
        let mut one = Crate::new(&program, (500, 40), false).unwrap();
        let mut fighters = [400, 440].map(|x| Fighter::ready(fighter::TEST, x, true));
        assert!(!one.is_visible(true));
        for (camera_x, seen) in [(448, true), (0, false)] {
            let mut effects = Effects::new(6);
            let shown = (&mut { Rng::POWER_ON }, &mut effects, &mut Asked::default());
            one.step(&program, camera_x, &mut fighters, shown).unwrap();
            assert_eq!((one.is_visible(false), one.is_visible(true)), (seen, true));
        }
    }
}

//! The crates of Guile's stage (`0x2778E`), and the barrels of Ken's (`0x24BBE`). They break when somebody who has been thrown or
//! knocked down flies into them. The rest of the time nobody touches them.

use super::{
    Camera, Fighter,
    effects::{Effect, Effects, LARGE_SPLINTERS, PLANKS, Seen},
    hit::{self, Anchor},
    score,
};
use crate::{
    DataError,
    animation::Pose,
    boxes::{BoxKind, BoxTable},
    rng::Rng,
    rom::{Program, Table},
    sound::orders::Asked,
    stage::{self, Breakable},
};
use alloc::vec::Vec;

/// What the original has for each kind.
#[derive(Debug, PartialEq, Eq)]
struct Make {
    /// The poses, and the boxes.
    whole: Table,
    broken: Table,
    boxes: Table,
    /// The pieces that jump, and how many of the [large ones](LARGE_SPLINTERS).
    pieces: usize,
    large: usize,
    planks: u8,
    /// They fly like who breaks it, and not always to the left.
    follow: bool,
    sound: u16,
    /// The farthest from the left of the screen where it is drawn.
    last: i16,
}

const CRATE: Make = Make {
    whole: Table(0x2_786A),
    broken: Table(0x2_78CC),
    boxes: Table(0x2_798C),
    pieces: 20,
    large: 0,
    planks: 0,
    follow: false,
    sound: 0x32,
    last: 0x1C0,
};
const BARRELS: Make = Make {
    whole: Table(0x2_4E9E),
    broken: Table(0x2_4EBA),
    boxes: Table(0x2_5004),
    pieces: 18,
    large: LARGE_SPLINTERS.len(),
    planks: 0,
    follow: true,
    sound: 0x33,
    last: 0x200,
};
/// In *Champion Edition* nothing stays of them, and they break only in two pieces.
const CHAMPION_BARRELS: Make = Make { pieces: 0, large: 2, ..BARRELS };
/// Which pose they have there, by a random number, and the list of poses.
const BARRELS_LOOKS: (Table, Table) = (Table::champion(0x3_3A26), Table::champion(0x3_3B96));
const LAMP: Make = Make {
    whole: Table(0x2_509C),
    broken: Table(0x2_509C),
    boxes: Table(0x2_50C0),
    pieces: 0,
    large: 0,
    planks: 0,
    follow: false,
    sound: 0x32,
    last: 0x1C0,
};
const SIGN: Make = Make {
    whole: Table(0x2_4F64),
    broken: Table(0x2_4F80),
    boxes: Table(0x2_5024),
    pieces: 0,
    large: 0,
    planks: PLANKS,
    follow: false,
    sound: 0x32,
    last: 0x1C0,
};
/// How high the pieces start.
const PIECES_HEIGHT: i16 = 0x2D;
/// Which piece is each one, by a random number (`0x2784C`).
const PIECE_KINDS: Table = Table(0x2_784C);
/// Steps that the crate takes to break. The player stops for the same time.
const PAUSE: u8 = 6;
/// Entry of the table of points. Both players win them.
const POINTS: u32 = 8;

/// One of them. It stays there when it is broken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crate {
    make: &'static Make,
    /// It is a lamp, with its number.
    lamp: Option<u8>,
    position: (i16, i16),
    /// The line that it moves with, or zero, and where that left it in the last step.
    line: u16,
    seen: Seen,
    faces_right: bool,
    phase: Phase,
    /// What is shown.
    pub pose: Pose,
    timer: u16,
    /// Where the pieces fly.
    to_right: bool,
    /// Near enough to the screen to be drawn. It is not known until its second step.
    near: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    Whole,
    /// Steps left until it breaks.
    Hit(u8),
    Broken,
}

impl Crate {
    fn new(
        program: &Program,
        make: &'static Make,
        position: (i16, i16),
        faces_right: bool,
    ) -> Result<Self, DataError> {
        let pose = Pose::read(program, program.at(make.whole))?;
        let timer = pose.duration;
        Ok(Self {
            make,
            lamp: None,
            position,
            line: 0,
            seen: Seen { x: position.0, camera: 0 },
            faces_right,
            phase: Phase::New,
            pose,
            timer,
            to_right: false,
            near: None,
        })
    }

    /// Those of a stage.
    pub(super) fn all(program: &Program, number: u32) -> Result<Vec<Self>, DataError> {
        let crates = stage::crates(program, number)?.into_iter();
        crates
            .map(|(kind, position, faces_right, line)| {
                let make = match kind {
                    Breakable::Crate => &CRATE,
                    Breakable::Barrels if program.is_champion() => &CHAMPION_BARRELS,
                    Breakable::Barrels => &BARRELS,
                    Breakable::Sign => &SIGN,
                    Breakable::Lamp(_) => &LAMP,
                };
                let lamp = if let Breakable::Lamp(number) = kind { Some(number) } else { None };
                Ok(Self { lamp, line, ..Self::new(program, make, position, faces_right)? })
            })
            .collect()
    }

    /// Where it is.
    pub fn position(&self) -> (i16, i16) {
        self.position
    }

    /// The line that it moves with, if there is one.
    pub(crate) fn line(&self) -> Option<(u16, Seen)> {
        (self.line != 0).then_some((self.line, self.seen))
    }

    /// Looking to the right.
    pub fn faces_right(&self) -> bool {
        self.faces_right
    }

    /// Whether it is drawn. In a wide view, also out of the screen of the original.
    pub fn is_visible(&self, wide: bool) -> bool {
        self.near.is_some_and(|near| near || wide)
    }

    /// Advances one step.
    pub(super) fn step(
        &mut self,
        program: &Program,
        (stage, camera): (u32, &Camera),
        fighters: &mut [Fighter; 2],
        (rng, effects, sounds): (&mut Rng, &mut Effects, &mut Asked),
    ) -> Result<(), DataError> {
        let vanishes = self.lamp.is_some() || *self.make == CHAMPION_BARRELS;
        let gone = self.phase == Phase::Broken && vanishes;
        let before = self.seen;
        if self.line != 0 {
            let x = self.position.0 - stage::line_of(program, stage, self.line, camera.x)?;
            self.seen = Seen { x, camera: camera.x };
        }
        let x = self.seen.x;
        self.near = (self.phase != Phase::New && !gone)
            .then(|| (-0x40..=self.make.last).contains(&camera.place(x)));
        match self.phase {
            Phase::New => {
                self.phase = Phase::Whole;
                if *self.make == CHAMPION_BARRELS {
                    let address = program.at(BARRELS_LOOKS.0) + u32::from(rng.next() % 16);
                    let look = program.u8(address).ok_or(DataError { address })?;
                    let list = program.at(BARRELS_LOOKS.1);
                    self.pose = Pose::read(program, stage::entry(program, list, look)?)?;
                }
            }
            Phase::Whole => {
                for fighter in fighters.iter_mut().filter(|fighter| fighter.is_thrown_away()) {
                    if self.touches(program, fighter, before.x)? {
                        self.phase = Phase::Hit(PAUSE);
                        self.to_right = self.make.follow && fighter.hit_to_right;
                        fighter.wall_pause = PAUSE;
                        sounds.push(self.make.sound);
                        let points = score::points(program, POINTS)?;
                        fighters.iter_mut().for_each(|fighter| fighter.given_points += points);
                        // It is not there any more, but what breaks is something else (`0x1A92C`).
                        if let Some(number) = self.lamp {
                            self.phase = Phase::Broken;
                            effects.push(Effect::lamp(number));
                        }
                        break;
                    }
                }
            }
            Phase::Hit(0) => {
                self.phase = Phase::Broken;
                for _ in 0..self.make.pieces {
                    // Without a free place there are no more pieces, and no more numbers.
                    let Some(place) = effects.take_place() else { break };
                    let address = program.at(PIECE_KINDS) + u32::from(rng.next() % 16);
                    let kind = program.u8(address).ok_or(DataError { address })?;
                    let at = (self.position.0, self.position.1 + PIECES_HEIGHT);
                    effects.put(place, Effect::splinter(kind, at, self.to_right));
                }
                for number in 0..self.make.large {
                    let Some(place) = effects.take_place() else { break };
                    effects
                        .put(place, Effect::large_splinter(number, self.position, self.to_right));
                }
                for number in (0..self.make.planks).rev() {
                    let Some(place) = effects.take_place() else { break };
                    effects.put(place, Effect::plank(number, self.position));
                }
                if !vanishes {
                    self.pose = Pose::read(program, program.at(self.make.broken))?;
                    self.timer = self.pose.duration;
                }
            }
            Phase::Hit(left) => self.phase = Phase::Hit(left - 1),
            Phase::Broken if gone => {}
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

    fn touches(&self, program: &Program, fighter: &Fighter, x: i16) -> Result<bool, DataError> {
        let index = |pose: &Pose| pose.boxes[BoxKind::Push as usize];
        let own = BoxTable::at(program.at(self.make.boxes)).get(
            program,
            BoxKind::Push,
            index(&self.pose),
        )?;
        let theirs = fighter.boxes(program)?;
        let theirs = theirs.get(program, BoxKind::Push, index(&fighter.pose))?;
        let (Some(own), Some(theirs)) = (own, theirs) else { return Ok(false) };
        let at = Anchor { x, y: self.position.1, faces_right: self.faces_right };
        Ok(hit::overlap((fighter.anchor(), theirs), (at, own)).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::{HurtPhase, State, fighter};
    use alloc::vec;

    fn camera(x: i16) -> Camera {
        Camera { x, y: 0, x_range: (0, 640), y_range: (0, 0), wide: None }
    }

    /// The boxes of the crates and those of the players, of 20 by 20 pixels.
    fn program() -> Program {
        let mut data = vec![0; 0x8_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        let push = 2 * BoxKind::Push as u32;
        put(CRATE.whole.0, &[0xFFFF, 0x8000, 0, 0, 0, 0, 1]);
        put(CRATE.broken.0, &[1, 0x8000]);
        put(CRATE.broken.0 + 24, &[2, 0x786A]);
        put(CRATE.boxes.0 + push, &[0x40]);
        put(CRATE.boxes.0 + 0x44, &[0, 0x0A0A]);
        put(crate::boxes::CHARACTERS.0 + 8 * u32::from(fighter::TEST.index), &[0, 0x4000]);
        put(0x4000 + push, &[0x40]);
        put(0x4044, &[0, 0x0A0A]);
        put(0x600E + POINTS, &[0x100]);
        put(0x610A, &[0, 0x1000]);
        Program::new(data)
    }

    #[test]
    fn it_breaks_when_somebody_flies_into_it() {
        let program = program();
        let mut one = Crate::new(&program, &CRATE, (500, 40), false).unwrap();
        let mut fighters = [400, 485].map(|x| Fighter::ready(fighter::TEST, x, true));
        for fighter in &mut fighters {
            fighter.pose.boxes[BoxKind::Push as usize] = 1;
        }
        let (mut rng, mut effects) = (Rng::POWER_ON, Effects::new(6, true));
        let mut sounds = Asked::default();
        let mut step = |one: &mut Crate, fighters: &mut _| {
            let shown = (&mut rng, &mut effects, &mut sounds);
            one.step(&program, (stage::GUILE, &camera(448)), fighters, shown).unwrap();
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
        assert_eq!(step(&mut one, &mut fighters), CRATE.pieces);
        assert_eq!(step(&mut one, &mut fighters), CRATE.pieces);
        assert_eq!((one.phase, one.pose.address), (Phase::Broken, CRATE.whole.0));
        assert_eq!(fighters[0].given_points, 1000);
    }

    #[test]
    fn the_new_barrels_choose_how_they_look() {
        // Three poses, and which one for each random number.
        let mut data = vec![0; 0x8_0000];
        for look in 0..3u8 {
            let list = 0x3_3B96 + 2 * usize::from(look);
            data[list + 1] = 0x40 + 24 * look;
            data[0x3_3B96 + 0x40 + 24 * usize::from(look) + 1] = 1 + look;
        }
        (0..16).for_each(|i| data[0x3_3A26 + i] = i as u8 % 3);
        let program = Program::champion(data);
        let mut fighters = [400, 440].map(|x| Fighter::ready(fighter::TEST, x, true));
        let mut rng = Rng::POWER_ON;
        let look = u16::from(rng.clone().next() % 16 % 3);
        let mut one = Crate::new(&program, &CHAMPION_BARRELS, (500, 40), false).unwrap();
        let mut effects = Effects::new(6, true);
        let shown = (&mut rng, &mut effects, &mut Asked::default());
        one.step(&program, (stage::KEN, &camera(448)), &mut fighters, shown).unwrap();
        assert_eq!((one.pose.duration, one.phase), (1 + look, Phase::Whole));
        // Breaking, it is seen as it was for one more step, and then it is gone.
        one.phase = Phase::Hit(0);
        let places = effects.free().len();
        for seen in [true, false] {
            let shown = (&mut rng, &mut effects, &mut Asked::default());
            one.step(&program, (stage::KEN, &camera(448)), &mut fighters, shown).unwrap();
            assert_eq!((one.pose.duration, one.is_visible(true)), (1 + look, seen));
            assert_eq!(effects.free().len(), places - 2);
        }
    }

    #[test]
    fn it_is_drawn_when_it_is_near() {
        let program = program();
        let mut one = Crate::new(&program, &CRATE, (500, 40), false).unwrap();
        let mut fighters = [400, 440].map(|x| Fighter::ready(fighter::TEST, x, true));
        for (step, (camera_x, seen)) in
            [(448, false), (448, true), (0, false)].into_iter().enumerate()
        {
            let mut effects = Effects::new(6, true);
            let shown = (&mut { Rng::POWER_ON }, &mut effects, &mut Asked::default());
            one.step(&program, (stage::GUILE, &camera(camera_x)), &mut fighters, shown).unwrap();
            assert_eq!((one.is_visible(false), one.is_visible(true)), (seen, step > 0));
        }
    }
}

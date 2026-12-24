//! Those who throw money in Balrog's stage when somebody wins: two dancers who walk from side to side
//! (`0xFBBA`), and one of the public (`0xE790`).

use super::effects::{Effect, Effects};
use crate::{
    DataError,
    animation::Pose,
    rng::Rng,
    rom::{Program, Table},
    stage::{Animation, CASINO_PEOPLE, PROP_WALKS, PROPS, entry},
};

/// Where they start, and where they turn (`0xFC6A` and `0xFC86`).
const STARTS: [i16; 2] = [736, 768];
const HEIGHT: i16 = 64;
const ENDS: (i16, i16) = (0x2CB, 0x322);
/// How they are after somebody wins, and what they throw then.
const CHEERING: Table = Table(0xFEDE);
const BILLS: usize = 3;
const HAND: (i16, i16) = (0x14, 0x4B);
/// Which one of the public throws something, where, and the animations after somebody wins.
const THROWER: u8 = 4;
const THROWER_PLACE: (i16, i16) = (560 + 0x10, 144 + 4);
const THROWER_CHEERING: Table = Table(0xE77E);
const COINS: usize = 10;
/// In *Super Street Fighter II* they are not all in the same place (`0x235C2` there).
const SUPER_THROWER_PLACE: (i16, i16) = (592 - 0xD, 144 + 0xB);

/// One of the dancers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Walker {
    /// With 16 bits of fraction.
    x: i32,
    /// Looking to the right.
    pub faces_right: bool,
    /// What is shown.
    pub pose: Pose,
    timer: u16,
    phase: WalkerPhase,
    /// To the right, until the end of that side.
    to_right: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WalkerPhase {
    New,
    Ready,
    Walking,
    Cheering,
}

impl Walker {
    /// Where it is.
    pub fn pixel_x(&self) -> i16 {
        (self.x >> 16) as i16
    }

    /// One as it is in the original, for the comparison with it.
    pub fn showing(x: i16, faces_right: bool, pose: Pose) -> Self {
        Self { x: i32::from(x) << 16, faces_right, pose, ..Self::new(0) }
    }

    fn new(number: usize) -> Self {
        Self {
            x: i32::from(STARTS[number]) << 16,
            faces_right: false,
            pose: Pose::default(),
            timer: 0,
            phase: WalkerPhase::New,
            to_right: number == 0,
        }
    }

    fn show(&mut self, program: &Program, address: u32) -> Result<(), DataError> {
        self.pose = Pose::read(program, address)?;
        self.timer = self.pose.duration;
        Ok(())
    }

    fn step(
        &mut self,
        program: &Program,
        cheering: bool,
        effects: &mut Effects,
    ) -> Result<(), DataError> {
        match self.phase {
            WalkerPhase::New => {
                self.phase = WalkerPhase::Ready;
                let start = entry(program, program.at(PROPS), PROP_WALKS)?;
                return self.show(program, start);
            }
            WalkerPhase::Ready => {
                self.phase = WalkerPhase::Walking;
                self.faces_right = !self.to_right;
                return Ok(());
            }
            WalkerPhase::Walking => {
                self.x += if self.to_right { 1 << 16 } else { -1 << 16 };
                let x = self.pixel_x();
                if if self.to_right { x >= ENDS.1 } else { x < ENDS.0 } {
                    self.to_right = !self.to_right;
                    self.faces_right = !self.faces_right;
                }
                if cheering {
                    self.phase = WalkerPhase::Cheering;
                    let hand = if self.faces_right { -HAND.0 } else { HAND.0 };
                    for _ in 0..BILLS {
                        effects.push(Effect::bill((self.pixel_x() + hand, HEIGHT + HAND.1)));
                    }
                    return self.show(program, program.at(CHEERING));
                }
            }
            WalkerPhase::Cheering => {}
        }
        self.timer -= 1;
        if self.timer == 0 {
            self.show(program, self.pose.next(program)?)?;
        }
        Ok(())
    }
}

/// See the [module](self).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Casino {
    pub walkers: [Walker; 2],
    /// The one of the public goes like the stage shows it.
    thrower: Option<Animation>,
    cheers: bool,
    has_thrown: bool,
}

impl Casino {
    pub fn new() -> Self {
        let walkers = [0, 1].map(Walker::new);
        Self { walkers, thrower: None, cheers: false, has_thrown: false }
    }

    /// Advances one step. `cheering` says if somebody is in the pose of the winner.
    pub fn step(
        &mut self,
        program: &Program,
        cheering: bool,
        (rng, effects): (&mut Rng, &mut Effects),
    ) -> Result<(), DataError> {
        self.step_thrower(program, cheering, (rng, effects))?;
        // The last one of the list goes first.
        for walker in self.walkers.iter_mut().rev() {
            walker.step(program, cheering, effects)?;
        }
        Ok(())
    }

    fn step_thrower(
        &mut self,
        program: &Program,
        cheering: bool,
        (rng, effects): (&mut Rng, &mut Effects),
    ) -> Result<(), DataError> {
        let Some(animation) = &mut self.thrower else {
            self.thrower = Some(Animation::entry(program, program.at(CASINO_PEOPLE), THROWER)?);
            return Ok(());
        };
        if cheering && !self.cheers {
            self.cheers = true;
            *animation = Animation::entry(program, program.at(THROWER_CHEERING), THROWER)?;
            return Ok(());
        }
        if self.cheers {
            let address = animation.pose + 2;
            let mark = program.u16(address).ok_or(DataError { address })?;
            if self.has_thrown {
                self.has_thrown = mark >> 8 != 0;
            } else if mark != 0 {
                self.has_thrown = true;
                for _ in 0..COINS {
                    let Some(place) = effects.take_place() else { break };
                    let mut at = THROWER_PLACE;
                    if program.is_super() {
                        let (x, y) = SUPER_THROWER_PLACE;
                        at.0 = x + i16::from(rng.next() % 4);
                        at.1 = y + i16::from(rng.next() % 4);
                    }
                    effects.put(place, Effect::coin(at));
                }
            }
        }
        animation.step(program)
    }
}

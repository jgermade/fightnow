//! The ship behind Ken's stage, and who is on it (`0xF26A`). It goes up and down when a random number says
//! so.

use crate::{
    DataError,
    animation::Pose,
    rng::Rng,
    rom::{Program, Table},
};

const POSES: Table = Table(0xF2C4);
/// The random numbers that let the time go on.
const MOVES: u16 = 0x74F6;

/// See the [module](self).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Ship {
    pose: Option<Pose>,
    /// Steps until the next pose.
    timer: u16,
    /// It is not seen until its second step.
    seen: bool,
}

impl Ship {
    /// What is seen. Its flags say how high it is.
    pub fn pose(&self) -> Option<&Pose> {
        self.pose.as_ref().filter(|_| self.seen)
    }

    /// Advances one step.
    pub fn step(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        let next = match &self.pose {
            None => program.at(POSES),
            Some(pose) => {
                self.seen = true;
                if MOVES >> (rng.next() % 16) & 1 == 0 {
                    return Ok(());
                }
                self.timer -= 1;
                if self.timer > 0 {
                    return Ok(());
                }
                pose.next(program)?
            }
        };
        let pose = Pose::read(program, next)?;
        self.timer = pose.duration;
        self.pose = Some(pose);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn it_moves_when_the_random_numbers_say_so() {
        let mut data = vec![0; 0x1_0000];
        // Two poses of 2 steps.
        data[POSES.0 as usize + 1] = 2;
        data[POSES.0 as usize + 25] = 2;
        data[POSES.0 as usize + 27] = 3;
        let program = Program::new(data);
        let (mut ship, mut rng) = (Ship::default(), Rng::POWER_ON);
        ship.step(&program, &mut rng).unwrap();
        assert_eq!((ship.pose(), rng), (None, Rng::POWER_ON));
        let mut others = Rng::POWER_ON;
        let mut moves = 0;
        while moves < 2 {
            ship.step(&program, &mut rng).unwrap();
            moves += MOVES >> (others.next() % 16) & 1;
            let height = if moves < 2 { 0 } else { 3 };
            assert_eq!(ship.pose().unwrap().flags, height);
        }
        assert_eq!(rng, others);
    }
}

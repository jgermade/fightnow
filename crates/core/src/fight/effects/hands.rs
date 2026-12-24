//! What Dee Jay has in some of his poses in *Super Street Fighter II*, in front of him and behind him, which is not
//! part of their sprites (`0x55E2C`).

use super::{Effect, Fighter, Kind, Layer, Phase, place};
use crate::{
    DataError,
    rom::{Program, Table},
};

/// The poses of what is in front, usually and when a mark of the pose of Dee Jay says so, and behind.
const POSES: Table = Table::only_super(0x5_5F24);
const OTHER_POSES: Table = Table::only_super(0x5_5F56);
const POSES_BEHIND: Table = Table::only_super(0x5_5F62);
/// Where that mark is in his pose, and how many palettes later the colors are with it.
const MARK: u32 = 0x15;
const OTHER_PALETTE: u16 = 2;

impl Effect {
    /// Both of them, for this player.
    pub(in crate::fight) fn hands(owner: usize) -> [Self; 2] {
        let kind = |behind| Kind::Hand { behind, marked: false };
        [
            Self { layer: Layer::Player(owner), ..Self::hidden(kind(false), owner) },
            Self { layer: Layer::Behind(owner), ..Self::hidden(kind(true), owner) },
        ]
    }

    /// The palette from the first one of the player.
    pub(super) fn hand_palette(marked: bool) -> u16 {
        if marked { OTHER_PALETTE } else { 0 }
    }

    pub(super) fn step_hand(
        &mut self,
        behind: bool,
        program: &Program,
        fighter: &Fighter,
    ) -> Result<(), DataError> {
        self.phase = Phase::Moving;
        self.place_at(place(fighter));
        self.faces_right = fighter.faces_right;
        let numbers = fighter.pose.flags >> 8;
        let address = fighter.pose.address + MARK;
        let marked = !behind && program.u8(address).ok_or(DataError { address })? != 0;
        self.kind = Kind::Hand { behind, marked };
        let (table, number) = match (behind, marked) {
            (true, _) => (POSES_BEHIND, numbers >> 4 & 7),
            (false, true) => (OTHER_POSES, numbers & 0xF),
            // In a pause, the usual ones are not seen.
            (false, false) => (POSES, if fighter.hitstop == 0 { numbers & 0xF } else { 0 }),
        };
        if number != 0 {
            self.show(program, program.at(table), number as u8 - 1)?;
            self.visible = true;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::{Fight, fighter},
        rng::Rng,
        stage,
    };
    use alloc::vec;

    #[test]
    fn they_follow_the_pose_and_the_front_one_hides_in_a_pause() {
        const POSE: u32 = 0x5_0000;
        let mut data = vec![0; 0x6_0000];
        for (table, number) in [(0x5_5F24, 1), (0x5_5F56, 2), (0x5_5F62, 0)] {
            // The only pose of each table that is used tells them apart by its duration.
            data[table + 2 * number + 1] = 0x80;
            data[table + 0x81] = number as u8 + 1;
        }
        let program = Program::super_game(data.clone());
        data[(POSE + MARK) as usize] = 1;
        let marked = Program::super_game(data);

        let mut fight = Fight::new([fighter::DEE_JAY; 2], stage::RYU, Rng::POWER_ON);
        let him = &mut fight.fighters[1];
        him.pose.address = POSE;
        let step = |program, him: &Fighter| {
            Effect::hands(1).map(|mut one| {
                let behind = one.layer == Layer::Behind(1);
                one.step_hand(behind, program, him).unwrap();
                let palette = one.palette_with([Some(1), Some(0x10)]);
                one.pose().map(|pose| (pose.duration, palette.unwrap()))
            })
        };
        assert_eq!(step(&program, him), [None, None]);
        him.pose.flags = 0x1200;
        assert_eq!(step(&program, him), [Some((2, 0x10)), Some((1, 0x10))]);
        him.hitstop = 5;
        assert_eq!(step(&program, him), [None, Some((1, 0x10))]);
        him.pose.flags = 0x1300;
        assert_eq!(step(&marked, him), [Some((3, 0x12)), Some((1, 0x10))]);
    }
}

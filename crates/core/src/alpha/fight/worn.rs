//! What *Vega* wears, which falls to the floor when he is hit many times: his claw and his mask. He takes each one again
//! when he stands on it. Without the claw his boxes are others.

use super::{
    FLOOR, Player, Random, View,
    effects::{self, Effects},
};
use crate::{
    DataError,
    alpha::{
        character::{Motion, word},
        sound::Said,
        stage::Animation,
    },
    rom::Memory,
};

pub(super) const VEGA: u8 = 28;

/// One of the two things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Kind {
    /// Hits until it can fall.
    waits: u8,
    /// It falls when these bits of a random number are zero.
    chance: u8,
    /// Where it is for each mark of the frame when it falls, in columns and rows from his place.
    places: u32,
    /// How it falls, to the side where there is more of the stage to see.
    speed: Motion,
    /// It goes up once more from the floor, and then takes a random number to lie in one way or another.
    bounces: bool,
    /// How it is seen while it falls.
    show: u8,
}

const CLAW: Kind = Kind {
    waits: 8,
    chance: 3,
    places: Memory::encrypted(0xB_1880),
    speed: Motion { x: 0x1_0000, y: 0x4_0000, more_x: 0, more_y: -0x2000 },
    bounces: true,
    show: 2,
};
const MASK: Kind = Kind {
    waits: 0x20,
    chance: 0xF,
    places: Memory::encrypted(0xB_2036),
    speed: Motion { x: 0x8000, y: 0x2_0000, more_x: 0, more_y: -0x1000 },
    bounces: false,
    show: 0,
};

/// What each one does when it is not worn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Falls {
        motion: Motion,
        bounces: bool,
    },
    Lies,
    /// The round is over, and nobody takes it any more.
    Gone,
}

/// Something that lies on the floor, or falls to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loose {
    state: State,
    /// Place in the stage, with 16 bits of fraction.
    pub x: i32,
    /// Upwards, in the same way.
    pub y: i32,
    /// To where he looked when he lost it.
    pub looks_right: bool,
    /// Which one of its animations is seen.
    pub(super) show: u8,
    /// It says where it is, once it is on the floor (`0xB16A4`).
    pub(in crate::alpha) sign: Option<Animation>,
    is_new: bool,
}

/// One of the two things (`0xB173C` and `0xB1EFC`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    kind: Kind,
    waits: u8,
    /// They have hit him since the last step (`$6F` and `$70`).
    is_struck: bool,
    /// Where he was in the last step, and to where he looked.
    at: [i32; 2],
    looks_right: bool,
    loose: Option<Loose>,
}

/// The claw and the mask of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worn([Piece; 2]);

impl Worn {
    /// Those of a player who has them.
    pub(super) fn new(player: &Player) -> Option<Self> {
        let piece = |kind: Kind| Piece {
            kind,
            waits: kind.waits,
            is_struck: false,
            at: [player.x, player.y],
            looks_right: player.looks_right,
            loose: None,
        };
        (player.character.index == VEGA).then(|| Self([piece(CLAW), piece(MASK)]))
    }

    /// Something has hit him, in a step that was not played here. It is for comparisons.
    pub fn count_hit(&mut self) {
        for piece in &mut self.0 {
            piece.waits = piece.waits.saturating_sub(1);
        }
    }

    /// The claw and the mask, if they are not worn.
    pub fn loose(&self) -> [Option<Loose>; 2] {
        self.0.map(|piece| piece.loose)
    }

    pub(super) fn has_claw(&self) -> bool {
        self.0[0].loose.is_none()
    }

    /// What he has lost goes on for a step, even while all is frozen.
    pub(super) fn fall(
        &mut self,
        program: &Memory,
        player: &mut Player,
        is_still: bool,
        is_frozen: bool,
        random: &mut Random,
        effects: &Effects,
    ) -> Result<(), DataError> {
        const FALLS: u8 = 0x1F;
        const TAKES: u8 = 0x20;
        for (which, piece) in self.0.iter_mut().enumerate() {
            let side = effects.sounds_like(player.side, which);
            let Some(loose) = &mut piece.loose else { continue };
            if core::mem::take(&mut loose.is_new) {
                loose.say(program, player, FALLS, side)?;
            }
            if is_still {
                loose.state = State::Gone;
            }
            if loose.step(program, player, is_frozen, random)? {
                loose.say(program, player, TAKES, side)?;
                piece.loose = None;
            }
        }
        Ok(())
    }

    /// Goes on for a step.
    pub(super) fn step(
        &mut self,
        program: &Memory,
        player: &mut Player,
        view: &View,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let is_struck = core::mem::take(&mut player.is_struck);
        for (which, piece) in self.0.iter_mut().enumerate() {
            piece.is_struck |= is_struck;
            if piece.go_with(program, player, view, random)? {
                player.made.push(effects::dropped(player, which));
            }
        }
        player.character.is_bare = self.0[0].loose.is_some();
        player.has_mask = self.0[1].loose.is_none();
        Ok(())
    }
}

impl Piece {
    /// Says whether he has just lost it.
    fn go_with(
        &mut self,
        program: &Memory,
        player: &Player,
        view: &View,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        const IS_SEEN: u32 = 0x12;
        let mut is_lost = false;
        if self.loose.is_none() && core::mem::take(&mut self.is_struck) {
            if self.waits > 0 {
                self.waits -= 1;
            } else if random.roll() & self.kind.chance == 0 {
                self.waits = self.kind.waits;
                let place = self.kind.places + 4 * u32::from(player.animation.frame.mark);
                let [ahead, up] = [word(program, place)?, word(program, place + 2)?]
                    .map(|one| i32::from(one as i16) << 16);
                let x = self.at[0] + if self.looks_right { -ahead } else { ahead };
                let mut motion = self.kind.speed;
                if ((x >> 16) as i16).wrapping_sub(view.x) > View::WIDTH / 2 {
                    motion.x = -motion.x;
                }
                let state = State::Falls { motion, bounces: self.kind.bounces };
                self.loose = Some(Loose {
                    state,
                    x,
                    y: self.at[1] + up,
                    looks_right: self.looks_right,
                    show: self.kind.show,
                    sign: None,
                    is_new: true,
                });
                is_lost = true;
            }
        }
        if word(program, player.animation.frame.address + IS_SEEN)? != 0 {
            self.at = [player.x, player.y].map(|one| one & !0xFFFF);
            self.looks_right = player.looks_right;
        }
        Ok(is_lost)
    }
}

impl Loose {
    /// Whether it is still seen.
    pub(super) fn is_there(&self) -> bool {
        self.state != State::Gone
    }

    fn say(
        &self,
        program: &Memory,
        player: &mut Player,
        voice: u8,
        side: u8,
    ) -> Result<(), DataError> {
        if let Some(sound) = player.character.voice(program, voice)? {
            player.said.push(Said { sound, x: (self.x >> 16) as i16, side });
        }
        Ok(())
    }

    /// Goes on for a step. Says whether he has taken it.
    fn step(
        &mut self,
        program: &Memory,
        player: &Player,
        is_frozen: bool,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        const NEAR: i16 = 0x18;
        const SIGNS: u32 = 0x2F_3B20;
        const FIRST_SIGN: u8 = 0x20;
        if player.ending.is_near() {
            self.sign = None;
        } else if let Some(sign) = &mut self.sign {
            sign.step(program)?;
        }
        Ok(match &mut self.state {
            State::Falls { motion, bounces } => {
                self.x = self.x.wrapping_add(motion.x);
                self.y = self.y.wrapping_add(motion.y);
                motion.y = motion.y.wrapping_add(motion.more_y);
                if self.y >> 16 <= FLOOR >> 16 {
                    self.y = FLOOR;
                    if *bounces {
                        *bounces = false;
                        *motion = Motion {
                            x: 0,
                            y: -motion.y >> 1,
                            more_y: 2 * motion.more_y,
                            ..*motion
                        };
                    } else {
                        const LIES: u8 = 3;
                        // Only the claw has bounced, and it can be in one of two ways.
                        self.show =
                            if motion.x == 0 { LIES + (random.roll() & 1) } else { self.show + 1 };
                        self.state = State::Lies;
                        if !is_frozen {
                            let which = FIRST_SIGN + player.side;
                            let mut sign = Animation::of(program, SIGNS, which)?;
                            sign.step(program)?;
                            self.sign = Some(sign);
                        }
                    }
                }
                false
            }
            State::Lies => {
                let away = player.column().wrapping_sub((self.x >> 16) as i16);
                let is_still = player.action.state() == 0
                    && matches!(player.action.numbers(player.character.index)[0], 0 | 4);
                (-NEAR..=NEAR).contains(&away) && is_still && !player.is_low && !player.is_in_air
            }
            State::Gone => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::start, *};

    #[test]
    fn only_he_wears_them() {
        let mut fight = start(&super::super::tests::program());
        assert!(Worn::new(&fight.players[0]).is_none());
        fight.players[0].character.index = VEGA;
        assert_eq!(
            Worn::new(&fight.players[0]).unwrap().loose().map(|one| one.is_some()),
            [false; 2]
        );
    }

    #[test]
    fn the_claw_bounces_and_he_takes_it_again() {
        let program = super::super::tests::program();
        let fight = start(&program);
        let (player, mut random) = (&fight.players[0], Random(0));
        let mut goes_on =
            |claw: &mut Loose| claw.step(&program, player, true, &mut random).unwrap();
        let state = State::Falls { motion: CLAW.speed, bounces: true };
        let mut claw = Loose {
            state,
            x: player.x,
            y: FLOOR,
            looks_right: true,
            show: 2,
            sign: None,
            is_new: true,
        };
        let mut bounced = false;
        for _ in 0..200 {
            assert!(!goes_on(&mut claw));
            bounced |= matches!(claw.state, State::Falls { bounces: false, .. });
            if claw.state == State::Lies {
                break;
            }
        }
        assert!(bounced && claw.state == State::Lies && claw.y == FLOOR);
        // It is too far until he comes to it.
        claw.x = player.x + (0x19 << 16);
        assert!(!goes_on(&mut claw));
        claw.x = player.x - (0x18 << 16);
        assert!(goes_on(&mut claw));
    }
}

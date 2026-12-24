//! The car of the first bonus stage (`0x250E0`). Each side of it stands some hits, and what breaks it goes from
//! one picture to the next one. The players can stand on it.

use super::{
    Fighter,
    effects::{BLOCKED, Effect, Effects},
    fighter::Wall,
    hit::{self, Anchor, Blow},
    score,
};
use crate::{
    DataError,
    animation::Pose,
    boxes::{AttackEffect, BoxTable, CollisionBox},
    rng::Rng,
    rom::{Program, Table},
    sound::orders::{self, Asked},
};

/// Where it is.
const PLACE: (i16, i16) = (0xC0, 0x30);
const POSES: Table = Table(0x2_52E6);
const BOXES: Table = Table(0x2_54C8);
/// How many hits a side stands, by a random number (`0x2553E`).
const RESISTANCES: Table = Table(0x2_553E);
/// The [shakes](Effect::car_shake) of the hits, to the left and to the right, of who stands on it, and of who leaves it.
const HIT_LEFT: u8 = 1;
const HIT_RIGHT: u8 = 0;
const LANDS: u8 = 2;
const LEAVES: u8 = 5;
/// It is in pieces, and does not move any more.
const STILL: u8 = 0xF;
/// The pictures of a side broken, of both, and how far down the car goes at the end.
const RIGHT_BROKEN: u8 = 3;
const BOTH_BROKEN: u8 = 6;
const FALL: i16 = 0x18;
/// How many times it breaks after both sides.
const LAST: u8 = 9;

/// Half of it, and how high its top is.
const HALF_WIDTH: i16 = 0x48;
const TOP: i16 = 0x30;
/// Farther under it, nobody gets on it.
const DEEP: i16 = 0x20;

/// Entries of the table of points for the hits, and for each time that it breaks.
const HIT_POINTS: u32 = 2;
const BREAK_POINTS: Table = Table(0x7_DF2C);
const MOST_BREAKS: u8 = 0xE;

/// The pieces that jump with each break, or with a hit that does not break it (`0x19C40`): where, how many, which
/// ones, how they fly, and whether their number of steps is short, or `None` for a random one.
#[derive(Clone, Copy)]
struct Burst {
    at: Option<(i16, i16)>,
    count: u8,
    long: Option<bool>,
    shape: u8,
    way: u8,
}

const fn burst(x: i16, y: i16, count: u8, long: Option<bool>, shape: u8, way: u8) -> Burst {
    Burst { at: Some((x, y)), count, long, shape, way }
}

const BOTH: Option<bool> = None;
const SHORT: Option<bool> = Some(false);
const LONG: Option<bool> = Some(true);

/// The first ones, on the left and on the right.
const FIRST_BURSTS: [Burst; 2] =
    [burst(0x8B, 0x74, 10, BOTH, 0, 1), burst(0xE2, 0x74, 10, BOTH, 0, 1)];

/// The small and the large pieces of a break.
type Break = (&'static [Burst], &'static [(u8, u8)]);

/// Those of each break from the fourth one on, and larger pieces, with their number and which one of them it is.
const BURSTS: [Break; 11] = [
    (
        &[
            burst(0x9B, 0x71, 12, BOTH, 2, 2),
            burst(0xB6, 0x66, 12, BOTH, 1, 1),
            burst(0xE3, 0x58, 10, LONG, 2, 2),
        ],
        &[(0, 0), (8, 0), (8, 1)],
    ),
    (&[burst(0xA8, 0x6B, 7, SHORT, 0, 1)], &[]),
    (
        &[
            burst(0x65, 0x54, 5, LONG, 2, 2),
            burst(0x79, 0x6A, 3, SHORT, 2, 2),
            burst(0x95, 0x6D, 4, BOTH, 1, 1),
            burst(0xAC, 0x69, 4, BOTH, 1, 1),
        ],
        &[],
    ),
    (
        &[
            burst(0xED, 0x64, 5, LONG, 1, 1),
            burst(0xBD, 0x60, 4, LONG, 1, 1),
            burst(0xD9, 0x55, 4, LONG, 1, 1),
        ],
        &[],
    ),
    (
        &[
            burst(0x101, 0x5E, 5, LONG, 1, 1),
            burst(0x93, 0x67, 5, LONG, 1, 1),
            burst(0xB8, 0x5A, 4, LONG, 1, 1),
        ],
        &[],
    ),
    (
        &[
            burst(0xA2, 0x62, 5, LONG, 1, 1),
            burst(0xC0, 0x60, 4, LONG, 1, 1),
            burst(0xF9, 0x55, 4, LONG, 1, 1),
        ],
        &[],
    ),
    (
        &[
            burst(0x94, 0x61, 5, LONG, 1, 1),
            burst(0xB2, 0x5D, 5, LONG, 1, 1),
            burst(0xD5, 0x5D, 4, LONG, 1, 1),
            burst(0x101, 0x5D, 4, LONG, 1, 1),
        ],
        &[(1, SIDE)],
    ),
    (
        &[
            burst(0xCB, 0x50, 5, LONG, 1, 1),
            burst(0xAF, 0x64, 5, LONG, 1, 1),
            burst(0xA1, 0x59, 4, LONG, 1, 1),
            burst(0x101, 0x5D, 4, LONG, 1, 1),
        ],
        &[(3, 0), (2, 0), (2, 1)],
    ),
    (
        &[
            burst(0xCB, 0x50, 5, LONG, 1, 1),
            burst(0xB2, 0x5D, 5, LONG, 1, 1),
            burst(0xD5, 0x5D, 4, LONG, 1, 1),
            burst(0x101, 0x5D, 4, LONG, 1, 1),
        ],
        &[],
    ),
    (
        &[
            burst(0x80, 0x57, 5, LONG, 1, 1),
            burst(0xA1, 0x47, 5, LONG, 1, 1),
            burst(0xDA, 0x3D, 4, LONG, 1, 1),
            burst(0x101, 0x4A, 4, LONG, 1, 1),
        ],
        &[(4, OTHER_SIDE)],
    ),
    (
        &[
            burst(0x67, 0x56, 5, LONG, 2, 2),
            burst(0x9A, 0x6B, 2, SHORT, 0, 2),
            burst(0x86, 0x51, 5, LONG, 2, 2),
            burst(0xAF, 0x58, 5, LONG, 2, 2),
            burst(0xDB, 0x58, 3, LONG, 1, 2),
            burst(0x103, 0x63, 2, LONG, 2, 2),
        ],
        &[(7, 0), (7, 1), (6, 0), (6, 1), (6, 2), (5, 0), (5, 1), (5, 2), (5, 3)],
    ),
];
/// The piece goes where the hit does, or to the other side.
const SIDE: u8 = 0x10;
const OTHER_SIDE: u8 = 0x11;
/// In the last one, the large pieces come first.
const LAST_BREAK: usize = 10;

/// Which parts are broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Phase {
    /// After both sides, how many times it has broken.
    breaks: Option<u8>,
    /// The right side is broken.
    right: bool,
    left: u8,
}

/// The car.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Car {
    position: (i16, i16),
    /// What is shown.
    pub pose: Pose,
    /// The hits that each side stands. Below zero, it is broken.
    resistance: [i16; 2],
    phase: Phase,
    /// The numbers of the picture (`$91` and `$92`).
    picture: (u8, u8),
    /// How many times it has been broken.
    breaks: u8,
    /// The attack of each player that has already hit it, and of each projectile.
    hit_by: [[u8; 2]; 2],
    /// Which players stand on it, one bit each.
    carries: u8,
    new: bool,
}

/// What a hit on the car needs.
pub(super) struct Around<'a> {
    pub program: &'a Program,
    pub rng: &'a mut Rng,
    pub effects: &'a mut Effects,
    pub sounds: &'a mut Asked,
    /// What each player has scored by breaking it.
    pub points: &'a mut [u32; 2],
    /// How far the car moves in this step. See [`Effects::take_push`].
    pub push: (i16, i16),
    /// It cannot be broken any more.
    pub over: bool,
}

impl Car {
    pub(super) fn new(program: &Program, rng: &mut Rng) -> Result<Self, DataError> {
        let mut one = Self {
            position: PLACE,
            pose: Pose::default(),
            resistance: [0; 2],
            phase: Phase { breaks: None, right: false, left: 0 },
            picture: (0, 0),
            breaks: 0,
            hit_by: [[0; 2]; 2],
            carries: 0,
            new: true,
        };
        one.repair(program, rng, 0)?;
        one.repair(program, rng, 1)?;
        one.show(program)?;
        Ok(one)
    }

    /// Where it is.
    pub fn position(&self) -> (i16, i16) {
        self.position
    }

    /// The hits that each side stands, for the checks.
    pub fn resistance(&self) -> [i16; 2] {
        self.resistance
    }

    /// It is not drawn until its second step.
    pub(crate) fn is_visible(&self) -> bool {
        !self.new
    }

    fn repair(&mut self, program: &Program, rng: &mut Rng, side: usize) -> Result<(), DataError> {
        let address = program.at(RESISTANCES) + u32::from(rng.next() % 16);
        self.resistance[side] = program.u8(address).ok_or(DataError { address })?.into();
        Ok(())
    }

    fn show(&mut self, program: &Program) -> Result<(), DataError> {
        let number = program.at(POSES) + 2 * u32::from(self.picture.0 + self.picture.1);
        self.pose =
            Pose::read(program, program.at(POSES) + u32::from(super::word(program, number)?))?;
        Ok(())
    }

    /// Advances one step. Returns whether it is all broken now.
    pub(super) fn step(
        &mut self,
        fighters: &mut [Fighter; 2],
        projectiles: &mut super::Projectiles,
        mut around: Around,
    ) -> Result<bool, DataError> {
        self.new = false;
        let rises = [0, 1].map(|i| fighters[i].y > fighters[i].first_y);
        let (right, down) = around.push;
        self.position = (self.position.0 + right, self.position.1 - down);
        for (i, fighter) in fighters.iter_mut().enumerate() {
            if !fighter.absent && self.carries >> i & 1 != 0 && !fighter.airborne {
                fighter.move_pixels(right);
                fighter.y -= i32::from(down) << 16;
            }
        }
        self.carry(fighters, rises, &mut around);
        for i in 0..2 {
            if !fighters[i].absent {
                self.take_hit(&mut fighters[i], &mut around)?;
            }
            self.take_projectile(i, fighters, projectiles, &mut around)?;
        }
        self.advance(&mut around)
    }

    /// Who stands on it (`0x255B6`). Only one can play.
    fn carry(&mut self, fighters: &mut [Fighter; 2], rises: [bool; 2], around: &mut Around) {
        let before = self.carries;
        self.carries = 0;
        for (i, fighter) in fighters.iter_mut().enumerate().filter(|(_, one)| !one.absent) {
            if self.holds(fighter, rises[i]) {
                self.carries |= 1 << i;
            }
        }
        let shake = match (before, self.carries) {
            (0, 1..) => LANDS,
            (1.., 0) => LEAVES,
            _ => return,
        };
        around.effects.push(Effect::car_shake(shake));
    }

    /// Whether somebody stands on it. Otherwise they are pushed out of it (`0x257F2`).
    fn holds(&self, fighter: &mut Fighter, rises: bool) -> bool {
        (fighter.held, fighter.pushed) = (false, None);
        fighter.shadow_hidden = false;
        let room = fighter.half_width() + HALF_WIDTH;
        let distance = self.position.0 - fighter.pixel_x();
        if distance.abs() > room {
            return false;
        }
        let push = if distance < 0 { distance + room } else { distance - room };
        fighter.shadow_hidden = push != 0 && fighter.pixel_y() != Fighter::GROUND;
        let depth = self.position.1 + TOP - fighter.pixel_y();
        if depth < 0 {
            return false;
        }
        if depth > push.abs() || depth > DEEP || rises {
            fighter.move_pixels(push);
            // As if they were against the edge of the other side.
            let side = if push < 0 { Wall::Right } else { Wall::Left };
            fighter.pushed = (push != 0).then_some(side);
            return false;
        }
        fighter.set_pixel_y(self.position.1 + TOP);
        fighter.held = true;
        true
    }

    fn take_hit(&mut self, fighter: &mut Fighter, around: &mut Around) -> Result<(), DataError> {
        let player = usize::from(fighter.player);
        if fighter.held {
            self.hit_by[player][0] = 0;
            return Ok(());
        }
        let boxes = fighter.boxes(around.program)?;
        let attack = hit::attack_of(around.program, boxes, &fighter.pose)?;
        let blow = self.touch(around.program, (fighter.anchor(), attack), (player, 0))?;
        let Some((blow, effect)) = blow else { return Ok(()) };
        fighter.hitstop = hit::HITSTOP;
        self.suffer(fighter, blow, effect, (None, fighter.faces_right), around)
    }

    fn take_projectile(
        &mut self,
        owner: usize,
        fighters: &mut [Fighter; 2],
        projectiles: &mut super::Projectiles,
        around: &mut Around,
    ) -> Result<(), DataError> {
        let Some(one) = projectiles.of_mut(owner as u8) else {
            self.hit_by[owner][1] = 0;
            return Ok(());
        };
        let attack = one.attack(around.program)?;
        let blow = self.touch(around.program, (one.anchor(), attack), (owner, 1))?;
        let Some((blow, effect)) = blow else { return Ok(()) };
        one.end();
        let (spark, to_right) = (one.spark(), one.faces_right);
        self.suffer(&mut fighters[owner], blow, effect, (Some(spark), to_right), around)
    }

    /// The first time that an attack touches it.
    fn touch(
        &mut self,
        program: &Program,
        attack: (Anchor, Option<(CollisionBox, AttackEffect)>),
        (player, by): (usize, usize),
    ) -> Result<Option<(Blow, AttackEffect)>, DataError> {
        let anchor = Anchor { x: self.position.0, y: self.position.1, faces_right: false };
        let target = (anchor, BoxTable::at(program.at(BOXES)), &self.pose);
        hit::first_blow(program, &mut self.hit_by[player][by], attack, target)
    }

    /// What a hit does (`0x7DE10`).
    fn suffer(
        &mut self,
        fighter: &mut Fighter,
        blow: Blow,
        effect: AttackEffect,
        (flying, to_right): (Option<u8>, bool),
        around: &mut Around,
    ) -> Result<(), DataError> {
        let program = around.program;
        let owner = usize::from(fighter.player);
        let side = &mut self.resistance[usize::from(blow.part).min(1)];
        let useless = around.over || *side < 0;
        if !useless {
            *side = (*side - i16::from(effect.strength) - 1).max(-1);
        }
        let broken = !useless && *side < 0;
        around.sounds.push(if useless { orders::BLOCKED } else { orders::BREAK });
        let kind = if useless { BLOCKED } else { flying.unwrap_or(effect.strength) };
        around.effects.push(Effect::spark(kind, owner, blow.at, to_right));
        around.effects.push(Effect::car_shake(if to_right { HIT_RIGHT } else { HIT_LEFT }));
        if useless {
            return Ok(());
        }
        score::add(&mut fighter.score, score::attack_points(program, effect.damage, false)?);
        let entry = if broken {
            self.breaks = (self.breaks + 1).min(MOST_BREAKS);
            super::word(program, program.at(BREAK_POINTS) + 2 * u32::from(self.breaks))?.into()
        } else {
            HIT_POINTS
        };
        score::add(&mut around.points[owner], score::points(program, entry)?);
        self.burst(blow, broken, to_right, around);
        Ok(())
    }

    /// What jumps from it (`0x19C40`).
    fn burst(&self, blow: Blow, broken: bool, to_right: bool, around: &mut Around) {
        let Some(number) = usize::from(self.breaks).checked_sub(1) else { return };
        let small = |long| Burst { at: None, count: 3, long: Some(long), shape: 0, way: 0 };
        let (pieces, large): (&[Burst], &[(u8, u8)]) = match (number, broken) {
            (0..3, false) => (&[small(false)], &[]),
            (3..6, false) => return,
            (_, false) => (&[small(true)], &[]),
            (0..3, true) => (&FIRST_BURSTS[usize::from(blow.part > 0)..][..1], &[]),
            (_, true) => BURSTS[number - 3],
        };
        let mut large = large.iter().map(|&(number, which)| {
            let which = match which {
                SIDE => to_right.into(),
                OTHER_SIDE => (!to_right).into(),
                which => which,
            };
            Effect::car_part(number, which)
        });
        let mut small = pieces.iter().flat_map(|one| {
            let at = one.at.unwrap_or(blow.at);
            (0..one.count).map(move |_| Effect::scrap((one.long, one.shape, one.way), at))
        });
        let mut push = |effect| around.effects.push(effect);
        if number == LAST_BREAK + 3 {
            large.by_ref().for_each(&mut push);
        }
        small.by_ref().for_each(&mut push);
        large.for_each(push);
    }

    /// Changes the picture when a part breaks (`0x25158`).
    fn advance(&mut self, around: &mut Around) -> Result<bool, DataError> {
        let program = around.program;
        let [left, right] = self.resistance.map(|resistance| resistance < 0);
        let before = self.phase.left;
        match self.phase.breaks {
            None if !self.phase.right => {
                if left && before < 2 {
                    self.phase.left += 1;
                    self.picture.0 += 1;
                    if before == 0 {
                        self.repair(program, around.rng, 0)?;
                    }
                }
                if right {
                    self.phase.right = true;
                    self.picture.1 = RIGHT_BROKEN;
                    if before == 2 {
                        self.repair(program, around.rng, 0)?;
                        self.repair(program, around.rng, 1)?;
                    }
                }
            }
            None => {
                if self.phase.left < 2 {
                    if left {
                        self.phase.left += 1;
                        self.picture.0 += 1;
                        self.repair(program, around.rng, 0)?;
                        if self.phase.left == 2 {
                            self.repair(program, around.rng, 1)?;
                        }
                    }
                } else if left || right {
                    self.phase.breaks = Some(0);
                    self.picture = (BOTH_BROKEN, 0);
                    self.repair(program, around.rng, 0)?;
                }
            }
            Some(LAST) if left => {
                self.phase.breaks = Some(LAST + 1);
                self.position.1 -= FALL;
                around.sounds.push(orders::HEAVY_FALL);
                return Ok(true);
            }
            Some(breaks) if breaks < LAST && left => {
                self.phase.breaks = Some(breaks + 1);
                self.picture.0 += 1;
                if self.picture.0 == STILL {
                    around.effects.stop_car();
                }
                self.repair(program, around.rng, 0)?;
            }
            Some(_) => {}
        }
        self.show(program)?;
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::{Projectiles, fighter};
    use alloc::vec;

    struct Game {
        program: Program,
        rng: Rng,
        effects: Effects,
        points: [u32; 2],
        fighters: [Fighter; 2],
        car: Car,
    }

    impl Game {
        fn new(x: i16) -> Self {
            let (program, mut rng) = (Program::new(vec![0; 0xA_0000]), Rng::POWER_ON);
            let mut fighters = [x, 0x118].map(|x| Fighter::ready(fighter::TEST, x, true));
            fighters[1].absent = true;
            let car = Car::new(&program, &mut rng).unwrap();
            let effects = Effects::new(0, false);
            Self { program, rng, effects, points: [0; 2], fighters, car }
        }

        /// Advances one step, after a hit on a side.
        fn step(&mut self, hit: Option<u8>) -> bool {
            let Self { program, rng, effects, points, fighters, car } = self;
            let sounds = &mut Asked::default();
            let push = (0, 0);
            let mut around = Around { program, rng, effects, sounds, points, push, over: false };
            if let Some(part) = hit {
                let effect = AttackEffect {
                    claw: false,
                    damage: 0,
                    scores_more: false,
                    id: 1,
                    sound: 0,
                    height: 0,
                    stun: 0,
                    strength: 0,
                    spread: 0,
                    spread_hurt: 0,
                    reaction: 0,
                };
                let blow = Blow { part, at: car.position, weak: false };
                car.suffer(&mut fighters[0], blow, effect, (None, true), &mut around).unwrap();
            }
            car.step(fighters, &mut Projectiles::new(), around).unwrap()
        }
    }

    #[test]
    fn it_breaks_part_by_part() {
        let mut game = Game::new(0x20);
        let before = game.car.position;
        // Nothing here stands more than one hit.
        for _ in 0..2 {
            assert!(!game.step(Some(0)));
        }
        assert_eq!((game.car.phase.left, game.car.phase.right), (2, false));
        // That side is broken until the other one is.
        assert!(!game.step(Some(0)));
        assert!(!game.step(Some(1)));
        assert!(game.car.phase.right);
        assert_eq!(game.car.position, before);
        let hits = (1..50).find(|_| game.step(Some(0))).unwrap();
        assert_eq!(hits, 1 + usize::from(LAST) + 1);
        assert_eq!(game.car.position, (before.0, before.1 - FALL));
        assert!(!game.step(Some(0)));
    }

    #[test]
    fn players_stand_on_it() {
        let mut game = Game::new(PLACE.0);
        let top = PLACE.1 + TOP;
        game.fighters[0].set_pixel_y(top - 1);
        game.fighters[0].first_y = game.fighters[0].y;
        game.step(None);
        assert!(game.fighters[0].held);
        assert_eq!((game.fighters[0].pixel_y(), game.car.carries), (top, 1));
        // On the floor, they are pushed out of it.
        game.fighters[0].set_pixel_y(Fighter::GROUND);
        game.fighters[0].first_y = game.fighters[0].y;
        game.step(None);
        assert!(!game.fighters[0].held && game.fighters[0].pushed.is_some());
        let distance = (game.fighters[0].pixel_x() - PLACE.0).abs();
        assert_eq!((distance, game.car.carries), (game.fighters[0].half_width() + HALF_WIDTH, 0));
    }
}

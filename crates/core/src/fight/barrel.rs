//! The barrels of the bonus stage, and who throws them (`0x20912` and `0x279AC`).

use super::{
    Fighter, Projectiles,
    car::Around,
    effects::Effect,
    hit::{self, Anchor, Blow, reaction},
    score,
};
use crate::{
    DataError,
    animation::Pose,
    boxes::{AttackEffect, BoxTable},
    rng::Rng,
    rom::{Program, Table},
    sound::orders,
};
use alloc::vec::Vec;

/// How many there are at the same time, and in the whole stage.
const ROOM: usize = 8;
pub(super) const ALL: u8 = 20;
/// Steps after each one, by how many are left (`0x209B4`).
const WAITS: Table = Table(0x2_09B4);

const POSES: Table = Table(0x2_7D9E);
/// The pose of those that nobody has hit.
const ROLLED_AWAY: u8 = 3;
const BOXES: Table = Table(0x2_7FB4);
/// The hits that one stands, by a random number (`0x27A0C`).
const RESISTANCES: Table = Table(0x2_7A0C);

/// Where they come from: from the left and from the right.
const SIDES: [(i16, i16); 2] = [(0, 2), (0x180, -2)];
const SHELF: i16 = 0xD6;
/// They fall from the shelf between these.
const EDGES: core::ops::Range<i16> = 0xA0..0xE0;
/// Where they jump for the first time, and for the second one.
const FIRST_JUMP: i16 = 0xA0;
const FLOOR: i16 = 0x28;
const GRAVITY: i32 = -0x4000;
const FIRST_SPEED: i32 = 0x4_C000;
const SECOND_SPEED: i32 = 0x2_8000;
/// The speeds after each jump, by a random number. The first ones depend on the side they come from.
const FIRST_SPEEDS: [[i32; 2]; 2] = [[-0x1_8000, -0x8000], [0x8000, 0x1_8000]];
const SECOND_SPEEDS: [i32; 2] = [-0x2_0000, 0x2_0000];
/// When a hit does not break one.
const HIT_SPEED: i16 = 2;
const HIT_SPEEDS_UP: [i32; 2] = [0x4_0000, 0x3_0000];

/// Out of the way.
const AWAY: i16 = 0x100;
/// How near one has to be, for those who look at the distance.
const NEAR: i16 = 0x18;
/// Pieces that jump, after the largest one.
const PIECES: u8 = 6;
/// Entries of the table of points, for a hit and for a broken one.
const HIT_POINTS: u32 = 2;
const BREAK_POINTS: u32 = 8;
/// Steps after a hit without another one.
pub(super) const SHELTER: u8 = 0x78;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    /// It waits to be thrown.
    Waiting,
    Shelf,
    Falling,
    /// After the first jump, before it can hit anybody and then.
    Jumping {
        down: bool,
    },
    Bouncing,
    Rolling,
    Broken,
    Gone,
}

/// The start of the first jump.
const JUMPING: Phase = Phase::Jumping { down: false };

/// One of the barrels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Barrel {
    phase: Phase,
    /// It has been thrown.
    thrown: bool,
    /// From the right.
    side: usize,
    /// With 16 fractional bits. A place keeps the fraction of the one before.
    x: i32,
    y: i32,
    velocity: (i32, i32),
    resistance: i16,
    /// What it was before the last hit.
    settled: i16,
    faces_right: bool,
    hit_to_right: bool,
    /// It can be hit, and hits.
    active: bool,
    /// The player already got the points for breaking it.
    broken: bool,
    /// See [`Car`](super::Car).
    hit_by: [[u8; 2]; 2],
    /// How far each player is.
    distance: [i16; 2],
    pub(crate) pose: Pose,
    timer: u16,
    /// Near enough to the screen.
    near: bool,
    /// It is drawn, which is not in every step.
    drawn: bool,
    /// It is in front of the players.
    pub(crate) in_front: bool,
}

/// All of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Barrels {
    list: Vec<Barrel>,
    /// Those that have not been thrown.
    left: u8,
    /// Those that have not gone or been broken.
    pub count: u8,
    wait: u8,
    done: bool,
    /// Those that each player has broken.
    pub broken: [u8; 2],
    /// One has just jumped from the shelf.
    pub jumped: bool,
}

impl Barrels {
    pub fn new() -> Self {
        Self {
            list: Vec::new(),
            left: ALL,
            count: ALL,
            wait: 1,
            done: false,
            broken: [0; 2],
            jumped: false,
        }
    }

    pub fn has_started(&self) -> bool {
        !self.list.is_empty()
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Barrel> {
        self.list.iter()
    }

    /// How far the nearest one is from a player (`0x209EA`).
    pub fn distance(&self, player: usize) -> i16 {
        self.list.iter().map(|one| one.distance[player]).min().unwrap_or(AWAY).min(AWAY)
    }

    /// Advances one step.
    pub fn step(
        &mut self,
        fighters: &mut [Fighter; 2],
        projectiles: &mut Projectiles,
        around: &mut Around,
    ) -> Result<(), DataError> {
        if self.list.is_empty() {
            self.list = (0..ROOM).map(|_| Barrel::new()).collect();
        } else if !self.done {
            self.throw(around.program)?;
        }
        self.jumped = false;
        // The last one goes first.
        for one in self.list.iter_mut().rev() {
            let before = one.phase;
            if let Some(player) = one.step(fighters, projectiles, around)? {
                self.broken[player] += 1;
            }
            self.jumped |= (before, one.phase) == (Phase::Falling, JUMPING);
            if (before, one.phase) == (Phase::Gone, Phase::Waiting) {
                self.count -= 1;
            }
        }
        Ok(())
    }

    fn throw(&mut self, program: &Program) -> Result<(), DataError> {
        self.wait -= 1;
        if self.wait > 0 {
            return Ok(());
        }
        let Some(one) = self.list.iter_mut().find(|one| !one.thrown) else {
            self.wait = 1;
            return Ok(());
        };
        if self.left == 0 {
            self.done = true;
            return Ok(());
        }
        self.left -= 1;
        let address = program.at(WAITS) + u32::from(self.left);
        self.wait = program.u8(address).ok_or(DataError { address })?;
        (one.thrown, one.side) = (true, usize::from(!self.left.is_multiple_of(2)));
        Ok(())
    }
}

impl Barrel {
    fn new() -> Self {
        Self {
            phase: Phase::New,
            thrown: false,
            side: 0,
            x: 0,
            y: 0,
            velocity: (0, 0),
            resistance: 0,
            settled: 0,
            faces_right: false,
            hit_to_right: false,
            active: false,
            broken: false,
            hit_by: [[0; 2]; 2],
            distance: [AWAY; 2],
            pose: Pose::default(),
            timer: 0,
            near: false,
            drawn: false,
            in_front: false,
        }
    }

    pub(crate) fn position(&self) -> (i16, i16) {
        ((self.x >> 16) as i16, (self.y >> 16) as i16)
    }

    pub(crate) fn faces_right(&self) -> bool {
        self.faces_right
    }

    /// What it does, where it is, the hits that it stands and its pose, as the dumps of the original have them.
    pub fn describe(&self) -> alloc::string::String {
        let state = match self.phase {
            Phase::New => 0,
            Phase::Waiting => 0x02_0000,
            Phase::Shelf => 0x02_0200,
            Phase::Falling => 0x02_0400,
            Phase::Jumping { down } => 0x02_0600 + u32::from(down) * 2,
            Phase::Bouncing => 0x02_0800,
            Phase::Rolling => 0x02_0A00,
            Phase::Broken => 0x04_0000,
            Phase::Gone => 0x06_0000,
        };
        let part = |at: i32| alloc::format!("{}.{:04x}", at >> 16, at & 0xFFFF);
        let (x, y) = (part(self.x), part(self.y));
        alloc::format!("{state:06x}:{x}:{y}:{}:{:x}", self.resistance, self.pose.address)
    }

    pub(crate) fn is_visible(&self, wide: bool) -> bool {
        self.drawn && (self.near || wide)
    }

    fn anchor(&self) -> Anchor {
        let (x, y) = self.position();
        Anchor { x, y, faces_right: self.faces_right }
    }

    fn harden(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        let resistance =
            super::word(program, program.at(RESISTANCES) + u32::from(rng.next() & 0x1E))? as i16;
        (self.resistance, self.settled) = (resistance, resistance);
        Ok(())
    }

    fn show(&mut self, program: &Program, number: u8) -> Result<(), DataError> {
        let offset = super::word(program, program.at(POSES) + 2 * u32::from(number))?;
        self.pose = Pose::read(program, program.at(POSES) + u32::from(offset))?;
        self.timer = self.pose.duration;
        Ok(())
    }

    fn animate(&mut self, program: &Program) -> Result<(), DataError> {
        self.timer = self.timer.wrapping_sub(1);
        if self.timer == 0 {
            self.pose = Pose::read(program, self.pose.next(program)?)?;
            self.timer = self.pose.duration;
        }
        Ok(())
    }

    fn look_near(&mut self) {
        let (x, y) = self.position();
        self.near = (-0x40..=0x1C0).contains(&x) && (-0x40..=0x140).contains(&y);
        self.drawn = true;
    }

    /// Moves it. Returns whether it goes down.
    fn fall(&mut self) -> bool {
        self.y += self.velocity.1;
        self.velocity.1 += GRAVITY;
        self.velocity.1 < 0
    }

    /// Advances one step. Returns the player who has just broken it.
    fn step(
        &mut self,
        fighters: &mut [Fighter; 2],
        projectiles: &mut Projectiles,
        around: &mut Around,
    ) -> Result<Option<usize>, DataError> {
        let program = around.program;
        let mut broken_by = None;
        self.drawn = false;
        match self.phase {
            Phase::New => {
                self.harden(program, around.rng)?;
                self.phase = Phase::Waiting;
                return Ok(None);
            }
            Phase::Broken => {
                let (at, to_right) = (self.position(), self.faces_right);
                (0..=PIECES).for_each(|number| {
                    around.effects.push(Effect::barrel_piece(number > 0, at, to_right));
                });
                self.phase = Phase::Gone;
                return Ok(None);
            }
            Phase::Gone => {
                self.phase = Phase::Waiting;
                (self.thrown, self.broken, self.active) = (false, false, false);
                self.y = i32::from(AWAY) << 16 | self.y & 0xFFFF;
                return Ok(None);
            }
            _ if self.active => {
                self.bump(fighters, around)?;
                broken_by = self.take_hits(fighters, projectiles, around)?;
            }
            _ => {}
        }
        if self.resistance < 0 {
            self.phase = Phase::Broken;
            self.stop();
            return Ok(broken_by);
        }
        if self.resistance != self.settled {
            self.settled = self.resistance;
            let speed = if self.hit_to_right { HIT_SPEED } else { -HIT_SPEED };
            self.velocity.0 = i32::from(speed) << 16 | self.velocity.0 & 0xFFFF;
            self.faces_right = !self.hit_to_right;
            let low = matches!(self.phase, Phase::Bouncing | Phase::Rolling);
            self.velocity.1 = HIT_SPEEDS_UP[usize::from(low)];
            self.phase = if low { Phase::Bouncing } else { Phase::Jumping { down: true } };
        } else {
            self.distance = [0, 1].map(|i: usize| {
                if self.active && !fighters[i].absent {
                    let distance = (fighters[i].pixel_x() - self.position().0).abs();
                    (distance - NEAR).max(0)
                } else if self.active {
                    self.distance[i]
                } else {
                    AWAY
                }
            });
            if !self.go_on(around)? {
                return Ok(broken_by);
            }
        }
        self.animate(program)?;
        self.look_near();
        Ok(broken_by)
    }

    /// It has broken or gone.
    fn stop(&mut self) {
        (self.resistance, self.settled) = (0, 0);
        self.faces_right = self.hit_to_right;
        self.look_near();
    }

    /// Moves as each phase does. Returns whether its animation goes on.
    fn go_on(&mut self, around: &mut Around) -> Result<bool, DataError> {
        let program = around.program;
        let whole = |speed: i32| speed & !0xFFFF;
        match self.phase {
            Phase::Waiting if self.thrown => {
                let (x, speed) = SIDES[self.side];
                self.x = i32::from(x) << 16 | self.x & 0xFFFF;
                self.y = i32::from(SHELF) << 16 | self.y & 0xFFFF;
                self.velocity.0 = i32::from(speed) << 16 | self.velocity.0 & 0xFFFF;
                self.faces_right = speed < 0;
                self.in_front = false;
                self.phase = Phase::Shelf;
                self.harden(program, around.rng)?;
                self.show(program, 0)?;
                self.look_near();
                return Ok(false);
            }
            Phase::Waiting => return Ok(false),
            Phase::Shelf => {
                self.x += whole(self.velocity.0);
                if EDGES.contains(&self.position().0) {
                    self.phase = Phase::Falling;
                    self.velocity.1 = 0;
                }
            }
            Phase::Falling => {
                self.x += whole(self.velocity.0);
                self.fall();
                if self.position().1 < FIRST_JUMP {
                    self.phase = JUMPING;
                    let number = usize::from(around.rng.next() & 4 != 0);
                    self.velocity = (FIRST_SPEEDS[1 - self.side][number], FIRST_SPEED);
                }
            }
            Phase::Jumping { down } => {
                self.x += self.velocity.0;
                let falls = self.fall();
                if !down && falls {
                    self.phase = Phase::Jumping { down: true };
                    (self.in_front, self.active) = (true, true);
                } else if falls && self.position().1 < FLOOR {
                    self.phase = Phase::Bouncing;
                    let number = usize::from(around.rng.next() & 4 != 0);
                    self.velocity = (SECOND_SPEEDS[number], SECOND_SPEED);
                    self.faces_right = number == 0;
                }
            }
            Phase::Bouncing => {
                self.x += self.velocity.0;
                if self.fall() && self.position().1 < FLOOR {
                    self.phase = Phase::Rolling;
                    self.show(program, ROLLED_AWAY)?;
                }
            }
            Phase::Rolling if !self.near => {
                self.phase = Phase::Gone;
                self.stop();
                return Ok(false);
            }
            Phase::Rolling => self.x += whole(self.velocity.0),
            Phase::New | Phase::Broken | Phase::Gone => {}
        }
        Ok(true)
    }

    /// Hits who is on its way (`0x7D6BE`).
    fn bump(&self, fighters: &mut [Fighter; 2], around: &mut Around) -> Result<(), DataError> {
        let program = around.program;
        let Some(attack) = hit::attack_of(program, BoxTable::at(program.at(BOXES)), &self.pose)?
        else {
            return Ok(());
        };
        for fighter in fighters.iter_mut().filter(|one| !one.absent && one.shelter == 0) {
            let always = program.is_super().then(|| falls(fighter.airborne));
            let blow = hit::bump(program, (self.anchor(), attack), fighter, always)?;
            if let Some(Blow { at, .. }) = blow {
                fighter.shelter = SHELTER;
                around.sounds.push(orders::RUN_OVER);
                let (kind, player) = (attack.1.strength, fighter.player.into());
                around.effects.push(Effect::spark(kind, player, at, self.faces_right));
            }
        }
        Ok(())
    }

    /// The hits of the players and of what they throw (`0x7DF70`).
    fn take_hits(
        &mut self,
        fighters: &mut [Fighter; 2],
        projectiles: &mut Projectiles,
        around: &mut Around,
    ) -> Result<Option<usize>, DataError> {
        let program = around.program;
        let mut broken_by = None;
        for (player, fighter) in fighters.iter_mut().enumerate().filter(|(_, one)| !one.absent) {
            let boxes = fighter.boxes(program)?;
            let attack = hit::attack_of(program, boxes, &fighter.pose)?;
            let (at, pose) = (self.anchor(), self.pose);
            let target = (at, BoxTable::at(program.at(BOXES)), &pose);
            let last = &mut self.hit_by[player];
            let blow = hit::first_blow(program, &mut last[0], (fighter.anchor(), attack), target)?;
            if let Some(blow) = blow {
                fighter.hitstop = hit::HITSTOP;
                let to_right = fighter.faces_right;
                broken_by = self.suffer(fighter, blow, (None, to_right), around)?.or(broken_by);
            }
            let Some(one) = projectiles.of_mut(player as u8) else {
                self.hit_by[player][1] = 0;
                continue;
            };
            let attack = (one.anchor(), one.attack(program)?);
            let last = &mut self.hit_by[player];
            if let Some(blow) = hit::first_blow(program, &mut last[1], attack, target)? {
                one.end();
                let how = (Some(one.spark()), one.faces_right);
                broken_by = self.suffer(fighter, blow, how, around)?.or(broken_by);
            }
        }
        Ok(broken_by)
    }

    fn suffer(
        &mut self,
        fighter: &mut Fighter,
        (blow, effect): (Blow, AttackEffect),
        (flying, to_right): (Option<u8>, bool),
        around: &mut Around,
    ) -> Result<Option<usize>, DataError> {
        let program = around.program;
        let owner = usize::from(fighter.player);
        self.hit_to_right = to_right;
        self.resistance = (self.resistance - i16::from(effect.strength) - 1).max(-1);
        let breaks = self.resistance < 0;
        self.active &= !breaks;
        score::add(&mut fighter.score, score::attack_points(program, effect.damage, false)?);
        around.sounds.push(if breaks { orders::BROKEN } else { effect.sound.into() });
        let kind = flying.unwrap_or(effect.strength);
        around.effects.push(Effect::spark(kind, owner, blow.at, to_right));
        let entry = if breaks { BREAK_POINTS } else { HIT_POINTS };
        score::add(&mut around.points[owner], score::points(program, entry)?);
        let first = breaks && !self.broken;
        self.broken |= breaks;
        Ok(first.then_some(owner))
    }
}

/// The reaction to a barrel in *Super Street Fighter II*, wherever it touches (`0x92864` there).
fn falls(airborne: bool) -> u8 {
    if airborne { reaction::AIR } else { reaction::KNOCKDOWN }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        boxes::BoxKind,
        fight::{Effects, fighter},
        sound::orders::Asked,
    };
    use alloc::vec;

    /// Poses with a head and an attack of 40 by 40 pixels, for the barrels and the players.
    fn program(resistance: u16) -> Program {
        let mut data = vec![0; 0xA_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(WAITS.0, &[0x1010; 10]);
        put(POSES.0, &[0x10; 4]);
        put(POSES.0 + 0x10, &[0xFFFF, 0x8000]);
        put(RESISTANCES.0, &[resistance; 16]);
        put(crate::boxes::CHARACTERS.0 + 8 * u32::from(fighter::TEST.index), &[0, 0x4000]);
        for boxes in [BOXES.0, 0x4000] {
            put(boxes + 2 * BoxKind::Head as u32, &[0x40]);
            put(boxes + 2 * BoxKind::Attack as u32, &[0x80]);
            put(boxes + 0x44, &[0, 0x1414]);
            put(boxes + 0x8C, &[0, 0x1414, 0x0001, 0, 0, 0]);
        }
        Program::new(data)
    }

    struct Game {
        program: Program,
        barrels: Barrels,
        fighters: [Fighter; 2],
        projectiles: Projectiles,
        rng: Rng,
        effects: Effects,
        points: [u32; 2],
    }

    impl Game {
        fn new(resistance: u16) -> Self {
            let mut fighters = [0x40, 0x118].map(|x| Fighter::ready(fighter::TEST, x, true));
            fighters[1].absent = true;
            Self {
                program: program(resistance),
                barrels: Barrels::new(),
                fighters,
                projectiles: Projectiles::new(),
                rng: Rng::POWER_ON,
                effects: Effects::new(8, false),
                points: [0; 2],
            }
        }

        fn step(&mut self) {
            let mut around = Around {
                program: &self.program,
                rng: &mut self.rng,
                effects: &mut self.effects,
                sounds: &mut Asked::default(),
                points: &mut self.points,
                push: (0, 0),
                over: false,
            };
            self.barrels.step(&mut self.fighters, &mut self.projectiles, &mut around).unwrap();
        }
    }

    #[test]
    fn all_of_them_are_thrown_and_go() {
        let mut game = Game::new(1);
        let (mut jumps, mut steps, mut most) = (0, 0, 0);
        while game.barrels.count > 0 {
            game.step();
            jumps += u32::from(game.barrels.jumped);
            most = most.max(game.barrels.iter().filter(|one| one.thrown).count());
            steps += 1;
            assert!(steps < 5000);
        }
        assert_eq!((jumps, game.barrels.broken), (20, [0, 0]));
        assert!(most > 1);
        // Nobody throws any more.
        (0..100).for_each(|_| game.step());
        assert_eq!((game.barrels.count, game.barrels.left), (0, 0));
    }

    #[test]
    fn a_hit_moves_one_or_breaks_it() {
        let mut game = Game::new(0);
        while !game.barrels.iter().any(|one| one.active) {
            game.step();
        }
        let mut around = Around {
            program: &game.program,
            rng: &mut game.rng,
            effects: &mut game.effects,
            sounds: &mut Asked::default(),
            points: &mut game.points,
            push: (0, 0),
            over: false,
        };
        let one = game.barrels.list.iter_mut().find(|one| one.active).unwrap();
        (one.resistance, one.settled) = (1, 1);
        let blow = Blow { part: 0, at: one.position(), weak: false };
        let effect = AttackEffect {
            claw: false,
            damage: 0,
            scores_more: false,
            id: 1,
            sound: 7,
            height: 0,
            stun: 0,
            strength: 0,
            spread: 0,
            spread_hurt: 0,
            reaction: 0,
        };
        let fighters = &mut game.fighters;
        let how = (None, true);
        assert_eq!(one.suffer(&mut fighters[0], (blow, effect), how, &mut around), Ok(None));
        one.step(fighters, &mut game.projectiles, &mut around).unwrap();
        assert_eq!((one.velocity.0 >> 16, one.phase), (2, Phase::Jumping { down: true }));
        assert_eq!(one.suffer(&mut fighters[0], (blow, effect), how, &mut around), Ok(Some(0)));
        assert!(!one.active);
        for phase in [Phase::Broken, Phase::Gone, Phase::Waiting] {
            one.step(fighters, &mut game.projectiles, &mut around).unwrap();
            assert_eq!(one.phase, phase);
        }
        // All of its pieces, and the marks of both hits.
        assert_eq!(game.effects.iter().count(), usize::from(PIECES) + 3);
    }

    #[test]
    fn who_is_hit_is_safe_for_a_while() {
        let mut game = Game::new(3);
        while !game.barrels.iter().any(|one| one.active) {
            game.step();
        }
        let Game { program, rng, effects, points, fighters, barrels, .. } = &mut game;
        let sounds = &mut Asked::default();
        let push = (0, 0);
        let mut around = Around { program, rng, effects, sounds, points, push, over: false };
        let one = barrels.list.iter_mut().find(|one| one.active).unwrap();
        one.pose.boxes[BoxKind::Attack as usize] = 1;
        let mut player = fighters[0].clone();
        player.pose.boxes[BoxKind::Head as usize] = 1;
        let mut hit = |one: &Barrel, player: &mut Fighter| {
            let mut fighters = [player.clone(), fighters[1].clone()];
            fighters[0].hitstop = 0;
            one.bump(&mut fighters, &mut around).unwrap();
            *player = fighters[0].clone();
            player.hitstop > 0
        };
        // It is far away.
        let (x, y) = one.position();
        player.set_pixel_y(y);
        player.set_pixel_x(x - 60);
        assert!(!hit(one, &mut player));
        player.set_pixel_x(x - 10);
        assert!(hit(one, &mut player));
        assert_eq!((player.shelter, player.hit_from_far), (SHELTER, true));
        assert!(!hit(one, &mut player));
        player.shelter = 0;
        assert!(hit(one, &mut player));
        // Here the head is hit as by anybody, and in *Super Street Fighter II* they would fall.
        assert_eq!(player.next_impact.reaction, 0);
        assert_eq!([false, true].map(falls), [reaction::KNOCKDOWN, reaction::AIR]);
    }
}

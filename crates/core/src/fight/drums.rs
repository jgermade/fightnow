//! The drums of the last bonus stage (`0x26A82`), what holds them together (`0x219A6`), and their flames (`0x27FEC`).

use super::{
    DrumPose, Fighter, Projectiles,
    barrel::SHELTER,
    car::Around,
    effects::{Effect, FIRE, drum::SPLINTERS},
    fighter::Wall,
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

pub(super) const ALL: usize = 6;
/// Where they start, those that they stand on, at the right and at the left, if they are lit from the start,
/// and if they burn (`0x26B20`).
type Place = ((i16, i16), [Option<usize>; 2], bool, bool);
const PLACES: [Place; ALL] = [
    ((0xC0, 0xB8), [Some(1), Some(2)], true, false),
    ((0xA0, 0x70), [None, Some(4)], true, true),
    ((0xE0, 0x70), [Some(4), None], true, true),
    ((0x80, 0x28), [None, None], true, true),
    ((0xC0, 0x28), [None, None], false, false),
    ((0x100, 0x28), [None, None], true, true),
];
/// Those from this one on are drawn with the tiles of the stage.
pub(crate) const ON_FLOOR: usize = 3;
const POSES: Table = Table(0x2_72C0);
const BOXES: Table = Table(0x2_73E4);
/// The hits that one stands before each change, by a random number.
const RESISTANCES: Table = Table(0x2_6F56);
/// In this pose, the next change is the end, and it leaves larger pieces.
const LAST_MARK: u16 = 2;

/// Half of their sides.
const HALF_WIDTH: i16 = 0x1D;
const HEIGHT: i16 = 0x48;
/// The edges of what they can reach.
const EDGES: (i16, i16) = (0x1D, 0x163);
const GROUND: i16 = 0x28;
/// The speeds of the hits and of the falls, which change a bit at random.
const HIT_SPEED: (i16, i16) = (0x80, 0x400);
const FALL_SPEED: i16 = 0x600;
const SPEED_CHANGES: Table = Table(0x2_7286);
const GRAVITY: i16 = 0x30;
const BOUNCE: i16 = 0x200;
/// Bounces before it can stay somewhere.
const BOUNCES: u8 = 5;
/// It does not stay if it comes faster than this.
const FASTEST: i16 = -0x500;

/// Players below this height cannot go under one.
const LOWEST: i16 = 0x28;
/// How much of a player has to be under one, not to be pushed out.
const COVERED: i16 = 0x19;
/// The original does not want them there.
const FAR_EDGE: i16 = 0x180;
const FAR_LIFT: i16 = 0x48;

const FLAME_HEIGHT: i16 = 0x40;
const FLAME_POSES: Table = Table(0x2_80F0);
const FLAME_BOXES: Table = Table(0x2_83CE);
/// The poses of each flame, up to a negative one, and how long it rests then.
const FLAME_LIST: Table = Table(0x2_8088);
const FLAME_RESTS: Table = Table(0x2_80BC);
/// From here on they burn to the right.
const MIDDLE: i16 = 0xC0;

/// Entries of the table of points, for a hit and for a change.
const HIT_POINTS: u32 = 2;
const BREAK_POINTS: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    /// On the floor or on others. At first, some wait to be lit.
    Standing {
        lit: bool,
    },
    Falling,
    /// On another one, or on the floor.
    OnAnother,
    OnFloor,
    Broken,
    Gone,
}

/// A flame over one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Flame {
    at: (i16, i16),
    /// Steps until it burns again.
    rest: Option<u16>,
    new: bool,
    /// Which one of its list it shows, and if it has started.
    number: u8,
    started: bool,
    pose: Pose,
    timer: u16,
    drawn: bool,
}

/// One of the drums.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Drum {
    number: usize,
    phase: Phase,
    /// With 16 fractional bits.
    x: i32,
    y: i32,
    /// With 8.
    velocity: (i16, i16),
    gravity: i16,
    resistance: i16,
    /// What it was before the last hit.
    settled: i16,
    faces_right: bool,
    hit_to_right: bool,
    /// See [`PLACES`].
    under: [Option<usize>; 2],
    /// The side to which it has just pushed each player, since *Champion Edition*.
    pushes: [Option<Wall>; 2],
    /// Another one has broken near it.
    called: bool,
    bounces: u8,
    /// It hurts who touches it.
    rolls: bool,
    flame: Option<Flame>,
    /// See [`Car`](super::Car).
    hit_by: [[u8; 2]; 2],
    pose: Pose,
    timer: u16,
    /// The one of the original, by its height.
    layer: u8,
    near: bool,
    /// Times that it is drawn in this step.
    drawn: u8,
}

/// Something to draw, with its layer of the original.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shown<'a> {
    pub pose: &'a Pose,
    pub at: (i16, i16),
    pub faces_right: bool,
    pub layer: u8,
    pub near: bool,
}

/// All of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Drums {
    /// Steps since the start, as far as they matter.
    age: u8,
    list: Vec<Drum>,
    left: usize,
    /// What the ones that have others under them wait for.
    called: bool,
    linked: bool,
    ends: bool,
}

fn whole((x, y): (i32, i32)) -> (i16, i16) {
    ((x >> 16) as i16, (y >> 16) as i16)
}

fn set_pixel(at: &mut i32, pixel: i16) {
    *at = i32::from(pixel) << 16 | *at & 0xFFFF;
}

impl Drums {
    pub fn new() -> Self {
        Self { age: 0, list: Vec::new(), left: ALL, called: false, linked: false, ends: false }
    }

    /// Those that are drawn in this step.
    pub fn shown(&self) -> impl Iterator<Item = Shown<'_>> {
        let drums = self.list.iter().filter(|one| one.number < ON_FLOOR).flat_map(|one| {
            let shown = Shown {
                pose: &one.pose,
                at: one.position(),
                faces_right: one.faces_right,
                layer: one.layer,
                near: one.near,
            };
            (0..one.drawn).map(move |_| shown)
        });
        let flames = self.list.iter().filter_map(|one| one.flame.as_ref());
        let flames = flames.filter(|flame| flame.drawn).map(|flame| Shown {
            pose: &flame.pose,
            at: flame.at,
            faces_right: false,
            layer: 4,
            near: true,
        });
        flames.chain(drums)
    }

    /// The state of each one, for the checks.
    pub fn describe(&self) -> Vec<alloc::string::String> {
        self.list.iter().rev().map(Drum::describe).collect()
    }

    /// The ones that are part of the drawing of the stage.
    pub fn on_floor(&self) -> [Option<DrumPose>; ALL - ON_FLOOR] {
        let mut all = [None; ALL - ON_FLOOR];
        for one in self.list.iter().skip(ON_FLOOR).filter(|one| one.phase != Phase::New) {
            let mark = (one.pose.flags & 0xFF) as u8;
            all[one.number - ON_FLOOR] = Some(DrumPose { mark, faces_right: one.faces_right });
        }
        all
    }

    /// Advances one step the drums and their flames, and lowers `distances`, to each player. Returns whether
    /// they have just ended.
    pub fn step(
        &mut self,
        fighters: &mut [Fighter; 2],
        projectiles: &mut Projectiles,
        distances: &mut [i16; 2],
        around: &mut Around,
    ) -> Result<bool, DataError> {
        for fighter in fighters.iter_mut() {
            (fighter.held, fighter.covered, fighter.shadow_hidden) = (false, false, false);
        }
        // The last ones go first.
        for i in (0..self.list.len()).rev() {
            if self.list[i].phase == Phase::Gone {
                continue;
            }
            let before = self.list[i].clone();
            self.list[i].drawn = 0;
            if before.phase == Phase::New {
                self.list[i].start(around.program, around.rng)?;
                continue;
            }
            self.step_drum(i, fighters, projectiles, around)?;
            for (fighter, distance) in fighters.iter().zip(distances.iter_mut()) {
                if !fighter.absent {
                    let away = (self.list[i].position().0 - fighter.pixel_x()).abs();
                    let away = away - fighter.half_width() - HALF_WIDTH;
                    *distance = away.max(0).min(*distance);
                }
            }
        }
        for one in self.list.iter_mut().rev() {
            if one.phase == Phase::Gone {
                one.flame = None;
            } else if let Some(flame) = &mut one.flame {
                flame.step(fighters, around)?;
            }
        }
        if around.program.is_champion() {
            // The last one that pushes them (`0x49238` in *Super Street Fighter II*).
            for (i, fighter) in fighters.iter_mut().enumerate().filter(|(_, one)| !one.absent) {
                let there = self.list.iter().filter(|one| one.phase != Phase::Gone);
                fighter.pushed = there.filter_map(|one| one.pushes[i]).next_back();
            }
        }
        Ok(self.look())
    }

    /// What goes after them (`0x21A42`). Returns whether they have just ended.
    fn look(&mut self) -> bool {
        self.age = self.age.saturating_add(1);
        if self.age == 1 {
            return false;
        }
        if self.list.is_empty() {
            self.list = (0..ALL).map(Drum::new).collect();
            return false;
        }
        if core::mem::take(&mut self.ends) {
            return true;
        }
        let broken = |one: &Drum| matches!(one.phase, Phase::Broken | Phase::Gone);
        if !self.called && (broken(&self.list[3]) || broken(&self.list[5])) {
            self.list[4].called = true;
            self.called = true;
        }
        if !self.linked && self.list[0].has_moved() {
            self.list[1].under[0] = Some(3);
            self.list[2].under[1] = Some(5);
            self.linked = true;
        }
        if self.left == 0 {
            self.left = usize::MAX;
            self.ends = true;
        }
        false
    }

    fn step_drum(
        &mut self,
        i: usize,
        fighters: &mut [Fighter; 2],
        projectiles: &mut Projectiles,
        around: &mut Around,
    ) -> Result<(), DataError> {
        let program = around.program;
        let one = &mut self.list[i];
        one.burn(fighters, around)?;
        one.take_hits(fighters, projectiles, around)?;
        match one.phase {
            Phase::New | Phase::Gone => {}
            Phase::Standing { mut lit } => {
                if !lit && one.called {
                    lit = true;
                    one.phase = Phase::Standing { lit };
                    one.animate(program)?;
                }
                let under = one.under;
                let gone = under.into_iter().flatten().find(|&it| self.list[it].has_moved());
                if let Some(under) = gone {
                    let other = self.list[under].position().0;
                    self.list[i].lose_floor(program, around.rng, other)?;
                }
                let one = &mut self.list[i];
                if one.change(around)? == Some(true) {
                    one.phase = Phase::Broken;
                }
                let revised = program.is_champion();
                one.pushes = [0, 1].map(|i| {
                    one.push(&mut fighters[i], revised);
                    fighters[i].pushed
                });
                one.draw();
            }
            Phase::Falling => {
                one.rolls = true;
                match one.change(around)? {
                    Some(true) => {
                        one.phase = Phase::Broken;
                        return Ok(());
                    }
                    Some(false) => {
                        one.bounces = BOUNCES;
                        let (x, y) = HIT_SPEED;
                        one.velocity = (if one.hit_to_right { x } else { -x }, y);
                    }
                    None => {}
                }
                one.fall();
                let x = one.position().0;
                set_pixel(&mut one.x, x.clamp(EDGES.0, EDGES.1));
                one.arrange();
                if self.collide(i) {
                    self.list[i].phase = Phase::OnAnother;
                } else if self.list[i].touches_floor() {
                    self.list[i].phase = Phase::OnFloor;
                }
                let one = &mut self.list[i];
                one.move_flame();
                one.draw();
            }
            Phase::OnAnother => {
                if one.touches_floor() {
                    one.stay(around);
                    return Ok(());
                }
                self.look_under(i);
                let one = &mut self.list[i];
                let speed = if one.under[0].is_some() { -HIT_SPEED.0 } else { HIT_SPEED.0 };
                if one.under.iter().all(Option::is_some) {
                    one.stay(around);
                } else {
                    one.velocity.0 = speed;
                    one.bounce(around);
                }
            }
            Phase::OnFloor => {
                set_pixel(&mut one.y, GROUND);
                one.stay(around);
            }
            Phase::Broken => {
                one.phase = Phase::Gone;
                self.left -= 1;
            }
        }
        Ok(())
    }

    /// Does not let one enter another (`0x26F66`). Returns whether it has fallen on one.
    fn collide(&mut self, i: usize) -> bool {
        if self.list[i].velocity.1 >= 0 {
            return false;
        }
        let mut lands = false;
        for j in (0..ALL).rev().filter(|&j| j != i) {
            let other = &self.list[j];
            if matches!(other.phase, Phase::Broken | Phase::Gone) {
                continue;
            }
            let ((x, y), stands) = (other.position(), !other.has_moved());
            let one = &mut self.list[i];
            let at = one.position();
            let (dx, dy) = (x - at.0, y - at.1);
            let near = |distance: i16, most: i16| (-most..most).contains(&distance);
            if !near(dx, 2 * HALF_WIDTH) || !near(dy, HEIGHT) {
                continue;
            }
            if dy.abs() >= HEIGHT / 2 {
                set_pixel(&mut one.y, if dy >= 0 { y - HEIGHT } else { y + HEIGHT });
                lands |= dy < 0 && stands;
            } else {
                one.velocity.0 = -one.velocity.0;
                let away = if dx >= 0 { -2 * HALF_WIDTH } else { 2 * HALF_WIDTH };
                set_pixel(&mut one.x, x + away);
            }
        }
        lands
    }

    /// Looks for those that hold one (`0x2703C`).
    fn look_under(&mut self, i: usize) {
        self.list[i].under = [None; 2];
        let (x, y) = self.list[i].position();
        for j in (0..ALL).rev().filter(|&j| j != i) {
            let other = &self.list[j];
            let (dx, dy) = (other.position().0 - x, y - other.position().1);
            if other.has_moved() || dy != HEIGHT || !(-2 * HALF_WIDTH..2 * HALF_WIDTH).contains(&dx)
            {
                continue;
            }
            let middle = dx.abs() < HALF_WIDTH;
            let held = [dx >= 0 || middle, dx < 0 || middle];
            for (under, _) in self.list[i].under.iter_mut().zip(held).filter(|(_, held)| *held) {
                *under = Some(j);
            }
            if held == [true; 2] {
                return;
            }
        }
    }
}

impl Drum {
    fn new(number: usize) -> Self {
        Self {
            number,
            phase: Phase::New,
            x: 0,
            y: 0,
            velocity: (0, 0),
            gravity: 0,
            resistance: 0,
            settled: 0,
            faces_right: false,
            hit_to_right: false,
            under: [None; 2],
            pushes: [None; 2],
            called: false,
            bounces: 0,
            rolls: false,
            flame: None,
            hit_by: [[0; 2]; 2],
            pose: Pose::default(),
            timer: 0,
            layer: 0,
            near: false,
            drawn: 0,
        }
    }

    fn start(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        let ((x, y), under, lit, burns) = PLACES[self.number];
        self.harden(program, rng)?;
        (self.x, self.y) = (i32::from(x) << 16, i32::from(y) << 16);
        self.under = under;
        self.arrange();
        self.phase = Phase::Standing { lit };
        self.pose = Pose::read(program, program.at(POSES))?;
        self.timer = self.pose.duration;
        self.called = lit;
        if lit {
            self.animate(program)?;
        }
        self.flame = burns.then(|| Flame::new((x, y + FLAME_HEIGHT)));
        self.draw();
        Ok(())
    }

    fn describe(&self) -> alloc::string::String {
        let state = match self.phase {
            Phase::Standing { lit } => 0x02_0000 + u32::from(lit) * 2,
            Phase::Falling => 0x02_0200,
            Phase::OnAnother => 0x02_0202,
            Phase::OnFloor => 0x02_0204,
            Phase::Broken => 0x02_0400,
            Phase::New | Phase::Gone => return alloc::string::String::new(),
        };
        let part = |at: i32| alloc::format!("{}.{:04x}", at >> 16, at & 0xFFFF);
        let (x, y) = (part(self.x), part(self.y));
        let pose = self.pose.address;
        alloc::format!("5.{}:{state:06x}:{x}:{y}:{}:{pose:x}", self.number, self.resistance)
    }

    fn position(&self) -> (i16, i16) {
        whole((self.x, self.y))
    }

    /// Chooses the layer (`0x272A6`).
    fn arrange(&mut self) {
        self.layer = (self.position().1 as u16 >> 5 & 6).min(4) as u8;
    }

    fn anchor(&self) -> Anchor {
        let (x, y) = self.position();
        Anchor { x, y, faces_right: self.faces_right }
    }

    /// It is not where it was, so it holds nothing.
    fn has_moved(&self) -> bool {
        !matches!(self.phase, Phase::New | Phase::Standing { .. })
    }

    fn harden(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        let address = program.at(RESISTANCES) + u32::from(rng.next() % 16);
        let resistance = program.u8(address).ok_or(DataError { address })?;
        (self.resistance, self.settled) = (resistance.into(), resistance.into());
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

    fn draw(&mut self) {
        self.drawn += 1;
        let (x, y) = self.position();
        self.near = (-0x40..=0x1C0).contains(&x) && (-0x40..=0x140).contains(&y);
    }

    fn move_flame(&mut self) {
        let (x, y) = self.position();
        if let Some(flame) = &mut self.flame {
            flame.at = (x, y + FLAME_HEIGHT);
        }
    }

    /// Looks at what the last hits did (`0x26D26`). Returns whether it has broken, if there was any.
    fn change(&mut self, around: &mut Around) -> Result<Option<bool>, DataError> {
        if self.resistance == self.settled {
            return Ok(None);
        }
        around.sounds.push(orders::DRUM);
        if around.over {
            self.resistance = self.settled;
            return Ok(None);
        }
        self.faces_right = !self.hit_to_right;
        if self.resistance >= 0 {
            self.settled = self.resistance;
            return Ok(Some(false));
        }
        if let Some(flame) = self.flame.as_ref().filter(|flame| flame.rest.is_none()) {
            around.effects.push(Effect::embers(false, flame.at));
            around.effects.push(Effect::embers(true, flame.at));
        }
        self.harden(around.program, around.rng)?;
        self.animate(around.program)?;
        Ok(Some(self.pose.flags >> 8 != 0))
    }

    /// One of those under it is not there any more (`0x26F26`).
    fn lose_floor(
        &mut self,
        program: &Program,
        rng: &mut Rng,
        other: i16,
    ) -> Result<(), DataError> {
        self.bounces = BOUNCES;
        self.phase = Phase::Falling;
        self.under = [None; 2];
        self.gravity = GRAVITY;
        let random = rng.next();
        let change = |number: u8| {
            super::word(program, program.at(SPEED_CHANGES) + u32::from(number & 0x1E))
                .map(|it| it as i16)
        };
        let to_right = self.position().0 >= other;
        let speed = if to_right { HIT_SPEED.0 } else { -HIT_SPEED.0 };
        self.velocity = (speed + change(random)?, FALL_SPEED + change(random >> 4)?);
        self.draw();
        Ok(())
    }

    fn fall(&mut self) {
        self.velocity.1 -= self.gravity;
        self.x += i32::from(self.velocity.0) << 8;
        self.y += i32::from(self.velocity.1) << 8;
    }

    fn touches_floor(&mut self) -> bool {
        let touches = (self.position().1 as u16) < GROUND as u16;
        if touches {
            set_pixel(&mut self.y, GROUND);
        }
        touches
    }

    /// Jumps again, or stays if it has jumped enough and something holds it (`0x26CAC`).
    fn bounce(&mut self, around: &mut Around) {
        self.bounces -= 1;
        if self.bounces == 0 {
            if self.under != [None; 2] {
                return self.settle(around);
            }
            self.bounces = 1;
        }
        self.phase = Phase::Falling;
        self.under = [None; 2];
        self.velocity.1 = BOUNCE;
        around.sounds.push(orders::DRUM);
        self.draw();
    }

    /// Stays where it is, unless it comes too fast (`0x26CDE`).
    fn stay(&mut self, around: &mut Around) {
        if self.velocity.1 < FASTEST { self.bounce(around) } else { self.settle(around) }
    }

    fn settle(&mut self, around: &mut Around) {
        self.phase = Phase::Standing { lit: true };
        self.rolls = false;
        self.arrange();
        (self.velocity, self.gravity) = ((0, 0), 0);
        around.sounds.push(orders::DRUM);
        self.draw();
    }

    /// Does not let a player enter it (`0x27106`).
    fn push(&self, fighter: &mut Fighter, revised: bool) {
        if fighter.absent {
            return;
        }
        fighter.pushed = None;
        let ((x, y), room) = (self.position(), fighter.half_width() + HALF_WIDTH);
        let (dx, dy) = (fighter.pixel_x() - x, fighter.pixel_y() - y);
        if dx.abs() > room {
            return;
        }
        let (side, depth) = (room - dx.abs(), HEIGHT - dy.abs());
        let hides = |fighter: &mut Fighter| fighter.shadow_hidden |= fighter.pixel_y() > y;
        if depth < 0 {
            return hides(fighter);
        }
        if depth < side {
            if dy >= 0 {
                fighter.set_pixel_y(y + HEIGHT);
                fighter.held = true;
                return hides(fighter);
            }
            let covered = side >= COVERED;
            if covered {
                fighter.covered = true;
                fighter.velocity.1 = 0;
            }
            if covered || !fighter.airborne {
                fighter.set_pixel_y(y - HEIGHT);
                if y - HEIGHT >= LOWEST {
                    return;
                }
                fighter.set_pixel_y(LOWEST);
            }
        }
        let before = fighter.pixel_x();
        fighter.set_pixel_x(if dx < 0 { x - room } else { x + room });
        // Since *Champion Edition*, as if they were against the edge of the other side, and only if they have moved.
        let side = if (dx < 0) == revised { Wall::Right } else { Wall::Left };
        fighter.pushed = (!revised || fighter.pixel_x() != before).then_some(side);
        fighter.shadow_x = fighter.pixel_x();
        if !(0..FAR_EDGE).contains(&fighter.pixel_x()) {
            fighter.set_pixel_y(fighter.pixel_y() + FAR_LIFT);
        }
    }

    /// Hurts who touches it while it rolls (`0x7D62E`).
    fn burn(&self, fighters: &mut [Fighter; 2], around: &mut Around) -> Result<(), DataError> {
        if !self.rolls {
            return Ok(());
        }
        let program = around.program;
        let Some(attack) = hit::attack_of(program, BoxTable::at(program.at(BOXES)), &self.pose)?
        else {
            return Ok(());
        };
        for fighter in fighters.iter_mut().filter(|one| !one.absent && one.shelter == 0) {
            let blow = hit::bump(program, (self.anchor(), attack), fighter, Some(reaction::AIR))?;
            if let Some(Blow { at, .. }) = blow {
                fighter.shelter = SHELTER;
                around.sounds.push(orders::BURNS);
                let (kind, player) = (attack.1.strength, fighter.player.into());
                around.effects.push(Effect::spark(kind, player, at, self.faces_right));
            }
        }
        Ok(())
    }

    /// The hits of the players and of what they throw (`0x7E0BE`).
    fn take_hits(
        &mut self,
        fighters: &mut [Fighter; 2],
        projectiles: &mut Projectiles,
        around: &mut Around,
    ) -> Result<(), DataError> {
        let program = around.program;
        for (player, fighter) in fighters.iter_mut().enumerate().filter(|(_, one)| !one.absent) {
            let boxes = fighter.boxes(program)?;
            let attack = (fighter.anchor(), hit::attack_of(program, boxes, &fighter.pose)?);
            let target = (self.anchor(), BoxTable::at(program.at(BOXES)), &self.pose);
            let last = &mut self.hit_by[player];
            if let Some(blow) = hit::first_blow(program, &mut last[0], attack, target)? {
                fighter.hitstop = hit::HITSTOP;
                let to_right = fighter.faces_right;
                self.suffer(fighter, blow, (None, to_right), around)?;
            }
            let Some(one) = projectiles.of_mut(player as u8) else {
                self.hit_by[player][1] = 0;
                continue;
            };
            let attack = (one.anchor(), one.attack(program)?);
            let target = (self.anchor(), BoxTable::at(program.at(BOXES)), &self.pose);
            let last = &mut self.hit_by[player];
            if let Some(blow) = hit::first_blow(program, &mut last[1], attack, target)? {
                one.end();
                let how = (Some(one.spark()), one.faces_right);
                self.suffer(fighter, blow, how, around)?;
            }
        }
        Ok(())
    }

    fn suffer(
        &mut self,
        fighter: &mut Fighter,
        (blow, effect): (Blow, AttackEffect),
        (flying, to_right): (Option<u8>, bool),
        around: &mut Around,
    ) -> Result<(), DataError> {
        let program = around.program;
        let owner = usize::from(fighter.player);
        self.hit_to_right = to_right;
        self.resistance = (self.resistance - i16::from(effect.strength) - 1).max(-1);
        let breaks = self.resistance < 0;
        around.sounds.push(effect.sound.into());
        let kind = flying.unwrap_or(effect.strength);
        around.effects.push(Effect::spark(kind, owner, blow.at, to_right));
        if around.over {
            return Ok(());
        }
        score::add(&mut fighter.score, score::attack_points(program, effect.damage, false)?);
        if breaks && self.pose.flags & 0xFF == LAST_MARK {
            for number in 1..3 {
                around.effects.push(Effect::blue_splinter(number, self.position(), !to_right));
            }
        } else {
            for _ in 0..SPLINTERS {
                around.effects.push(Effect::blue_splinter(0, blow.at, !to_right));
            }
        }
        let entry = if breaks { BREAK_POINTS } else { HIT_POINTS };
        score::add(&mut around.points[owner], score::points(program, entry)?);
        Ok(())
    }
}

impl Flame {
    fn new(at: (i16, i16)) -> Self {
        Self {
            at,
            rest: None,
            new: true,
            number: 0,
            started: false,
            pose: Pose::default(),
            timer: 0,
            drawn: false,
        }
    }

    fn step(&mut self, fighters: &mut [Fighter; 2], around: &mut Around) -> Result<(), DataError> {
        let program = around.program;
        self.drawn = false;
        if core::mem::take(&mut self.new) {
            return Ok(());
        }
        if let Some(rest) = &mut self.rest {
            *rest -= 1;
            if *rest == 0 {
                (self.rest, self.number) = (None, 0);
            }
            return Ok(());
        }
        self.burn(fighters, around)?;
        if self.started && self.pose.flags & 0x8000 == 0 {
            self.timer = self.timer.wrapping_sub(1);
            if self.timer == 0 {
                self.pose = Pose::read(program, self.pose.next(program)?)?;
                self.timer = self.pose.duration;
            }
            self.drawn = true;
            return Ok(());
        }
        self.number += u8::from(self.started);
        self.started = true;
        let address = program.at(FLAME_LIST) + u32::from(self.number);
        let mut pose = program.u8(address).ok_or(DataError { address })?;
        self.drawn = pose < 0x80;
        if !self.drawn {
            pose = 0;
            self.started = false;
            let rest = program.at(FLAME_RESTS) + u32::from(around.rng.next() & 0x1E);
            self.rest = Some(super::word(program, rest)?);
        }
        let offset = super::word(program, program.at(FLAME_POSES) + 2 * u32::from(pose))?;
        self.pose = Pose::read(program, program.at(FLAME_POSES) + u32::from(offset))?;
        self.timer = self.pose.duration;
        Ok(())
    }

    /// Burns who touches it (`0x7D5AE`).
    fn burn(&self, fighters: &mut [Fighter; 2], around: &mut Around) -> Result<(), DataError> {
        let program = around.program;
        let Some(attack) =
            hit::attack_of(program, BoxTable::at(program.at(FLAME_BOXES)), &self.pose)?
        else {
            return Ok(());
        };
        let at = Anchor { x: self.at.0, y: self.at.1, faces_right: false };
        for fighter in fighters.iter_mut().filter(|one| !one.absent && one.shelter == 0) {
            let blow = hit::bump(program, (at, attack), fighter, Some(reaction::BURNED))?;
            if let Some(Blow { at, .. }) = blow {
                (fighter.shelter, fighter.hit_to_right) = (SHELTER, self.at.0 >= MIDDLE);
                around.sounds.push(attack.1.sound.into());
                let player = fighter.player.into();
                around.effects.push(Effect::spark(FIRE, player, at, false));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::{effects::Effects, fighter},
        sound::orders::Asked,
    };
    use alloc::vec;

    struct Game {
        program: Program,
        rng: Rng,
        effects: Effects,
        points: [u32; 2],
        fighters: [Fighter; 2],
        drums: Drums,
    }

    impl Game {
        /// With a player there, once the drums are in their places.
        fn new(x: i16, y: i16) -> Self {
            let mut data = vec![0; 0xA_0000];
            // The first change of a drum is already the last one.
            data[POSES.0 as usize + 2] = 1;
            let mut fighters = [x, 0x118].map(|x| Fighter::ready(fighter::TEST, x, true));
            fighters[0].set_pixel_y(y);
            fighters[1].absent = true;
            let (program, effects) = (Program::new(data), Effects::new(0, false));
            let (rng, drums) = (Rng::POWER_ON, Drums::new());
            let mut game = Self { program, rng, effects, points: [0; 2], fighters, drums };
            (0..3).for_each(|_| assert!(!game.step()));
            game
        }

        fn step(&mut self) -> bool {
            let Self { program, rng, effects, points, fighters, drums } = self;
            let sounds = &mut Asked::default();
            let push = (0, 0);
            let mut around = Around { program, rng, effects, sounds, points, push, over: false };
            let distances = &mut [0; 2];
            drums.step(fighters, &mut Projectiles::new(), distances, &mut around).unwrap()
        }

        fn break_one(&mut self, number: usize) {
            self.drums.list[number].resistance = -1;
        }
    }

    #[test]
    fn those_over_a_broken_one_fall() {
        let mut game = Game::new(0x10, GROUND);
        game.break_one(3);
        game.step();
        assert_eq!(game.drums.list[3].phase, Phase::Broken);
        assert_eq!(game.drums.left, ALL);
        (0..2).for_each(|_| assert!(!game.step()));
        assert_eq!((game.drums.list[3].phase, game.drums.left), (Phase::Gone, ALL - 1));
        // The one at the top only looks at those of the second row.
        assert_eq!(game.drums.list[0].phase, Phase::Standing { lit: true });
        game.break_one(1);
        (0..2).for_each(|_| assert!(!game.step()));
        assert_eq!(game.drums.list[0].phase, Phase::Falling);
        assert!((0..500).any(|_| {
            game.step();
            matches!(game.drums.list[0].phase, Phase::Standing { .. })
        }));
        let (x, y) = game.drums.list[0].position();
        assert!((EDGES.0..=EDGES.1).contains(&x) && y <= PLACES[0].0.1);
    }

    #[test]
    fn it_ends_without_any() {
        let mut game = Game::new(0x10, GROUND);
        (0..ALL).for_each(|number| game.break_one(number));
        let ends: Vec<_> = (0..10).filter(|_| game.step()).collect();
        assert_eq!(ends.len(), 1);
        assert!(game.drums.describe().iter().all(|text| text.is_empty()));
    }

    #[test]
    fn players_stand_on_them_and_do_not_enter() {
        let ((x, y), ..) = PLACES[4];
        let ((left, _), ..) = PLACES[3];
        let mut game = Game::new(left - 0x10, y + HEIGHT - 2);
        let one = &game.drums.list[3];
        let fighter = &mut game.fighters[0];
        one.push(fighter, false);
        assert_eq!((fighter.pixel_y(), fighter.held), (y + HEIGHT, true));
        // On the floor, they are pushed out.
        fighter.set_pixel_y(GROUND);
        fighter.set_pixel_x(left - 0x20);
        one.push(fighter, false);
        let room = fighter.half_width() + HALF_WIDTH;
        assert_eq!((fighter.pixel_x(), fighter.pushed), (left - room, Some(Wall::Left)));
        // Since *Champion Edition*, that is the other edge, and not if they were already there.
        one.push(fighter, true);
        assert_eq!((fighter.pixel_x(), fighter.pushed), (left - room, None));
        fighter.set_pixel_x(left - 0x20);
        one.push(fighter, true);
        assert_eq!((fighter.pixel_x(), fighter.pushed), (left - room, Some(Wall::Right)));
        // Far from it, nothing happens.
        fighter.set_pixel_x(x + 0x100);
        one.push(fighter, false);
        assert_eq!((fighter.pixel_x(), fighter.pushed), (x + 0x100, None));
    }
}

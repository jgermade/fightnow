//! What some characters come in with, or what is left of their moves. Each one goes in its own way, but all of them are
//! made of the same: parts that follow each other, something that counts, and a speed.

mod armour;
mod balrog;
mod blanka;
mod bosses;
mod cody;
mod dropped;
mod flames;
mod friend;
mod karin;
mod mika;
mod others;
mod partners;
mod poses;
mod rolento;
mod rose;
mod sodom;
mod starts;
mod traces;
mod vega;

pub(super) use blanka::splinters;
pub(in crate::alpha::fight) use {
    armour::{armour_of_cody, armour_of_guy, images, leaves},
    balrog::{bag, fists, raised, wave},
    blanka::{dusts, falls, raises, shadow_of_fruit, surrounds},
    bosses::{cape, falling_bison, floating_bison, glowing_bison, inside_the_ball, landing_bison},
    cody::{car, car_that_comes_back, glow_of_cody, pebbles},
    dropped::dropped,
    flames::{Cause, flames},
    friend::looks_at,
    karin::{servants, visits},
    mika::helpers,
    others::{
        cape_of_cammy, cape_of_sodom, fan, friends, glint, knife, mask, plane, ribbon, ring, seat,
        stars, waves_of_ball,
    },
    partners::{blow_of_both, falls_with, gets_health, gets_meter, lights_feet},
    poses::{around_company, company, fruit, gloves, thrown_by_sakura},
    rolento::{Falls, bomb, explodes, grenades, pole, strip, wire, wire_ends},
    rose::{From, held, leaves_her, orb, pose_of_rose, returned, sparks, thrown, waves},
    sodom::{Thing, chip, falls_off},
    starts::{calls_shadows, puff, spark_of_dhalsim, streaks, twisters},
    traces::{aura, count, flame_of_ken, weak_guard},
    vega::unmasks,
};

use super::{Around, Effect, Kind};
use crate::{
    DataError,
    alpha::{
        fight::{Player, Random},
        sound::Said,
        stage::Animation,
    },
    rom::Memory,
};
use alloc::vec::Vec;

/// The part of the graphics of what is not of anybody.
const COMMON: u16 = 0x2000;

/// The part of one that is still there for its last step.
const LINGERS: u8 = 0xFF;

/// Which one it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Armour(armour::Armour),
    Balrog(balrog::Balrog),
    Blanka(blanka::Blanka),
    Boss(bosses::Boss),
    Dropped(dropped::Dropped),
    Friend(friend::Looks),
    Flame(flames::Flame),
    Cody(cody::Cody),
    /// *Vega*, while he taunts.
    Unmasks,
    Karin(karin::Karin),
    Mika(mika::Mika),
    Other(others::Other),
    Partner(partners::Partner),
    /// Something of a pose.
    Posing(poses::Posing),
    Rolento(rolento::Rolento),
    Rose(rose::Rose),
    Sodom(sodom::Sodom),
    Start(starts::Start),
    Trace(traces::Trace),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Extra {
    what: What,
    part: u8,
    count: i16,
    /// Across and up, and how much faster each time.
    speed: [i32; 2],
    faster: [i32; 2],
    /// Where it lands.
    floor: i32,
    /// How many of them are made at once, which go from the last place to the first one, and how many places all of them
    /// need. It is only in the first one.
    group: [u8; 2],
    /// What is seen, if it is not one of its own animations.
    pub picture: Option<u32>,
    halves: [Half; 2],
    /// How many times it can still go up again after it lands.
    bounces: u8,
    /// It has ended, and only its place is still taken.
    ends: bool,
    /// It ends, and its place too.
    vanishes: bool,
}

/// Some are two things that are seen in turns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Half {
    at: [i32; 2],
    speed: [i32; 2],
    faster: [i32; 2],
    animation: Animation,
    is_gone: bool,
    /// It looks to the right, and this is the last step in which it is seen. Not all of them need them.
    looks_right: bool,
    is_last: bool,
}

/// What it has to know, and what it can change.
pub(super) struct World<'a> {
    pub program: &'a Memory,
    pub around: &'a Around<'a>,
    pub random: &'a mut Random,
    pub said: &'a mut Vec<Said>,
    pub more: &'a mut Vec<Effect>,
    /// Steps more for which the picture shakes.
    pub shakes: &'a mut u8,
    /// What each player is told.
    pub told: &'a mut [i16; 3],
    /// The one that it goes with, if any.
    pub parent: Option<&'a Effect>,
}

impl World<'_> {
    fn view(&self) -> i32 {
        i32::from(self.around.view.x) << 16
    }

    fn owner(&self, effect: &Effect) -> &Player {
        &self.around.players[usize::from(effect.side)]
    }

    /// Some are seen only in one of every two pictures.
    fn is_turn(&self, effect: &Effect) -> bool {
        effect.is_turn(self.around.view.pictures)
    }

    fn say(&mut self, effect: &Effect, sound: u16) {
        self.said.push(Said { sound, x: (effect.x >> 16) as i16, side: effect.side });
    }
}

/// Without anything after the point.
fn near(at: i16) -> i32 {
    i32::from(at) << 16
}

fn change(effect: &mut Effect, change: impl FnOnce(&mut Extra)) {
    if let Kind::Extra(extra) = &mut effect.kind {
        change(extra);
    }
}

fn extra(what: What, by: &Player) -> Effect {
    let extra = Extra {
        what,
        part: 0,
        count: 0,
        speed: [0; 2],
        faster: [0; 2],
        floor: 0,
        group: [1; 2],
        picture: None,
        halves: [Half::default(); 2],
        bounces: 2,
        ends: false,
        vanishes: false,
    };
    Effect::new(Kind::Extra(extra), by)
}

impl Extra {
    pub(super) fn is_dropped(&self, which: usize) -> bool {
        matches!(&self.what, What::Dropped(one) if one.is(which))
    }

    /// How many of them are made at once in order, and how many places they need.
    pub(super) fn group(&self) -> [usize; 2] {
        self.group.map(usize::from)
    }

    /// What goes with it, and is seen even when it is not: where it is, to where it looks and its animation.
    pub(in crate::alpha) fn beside(self) -> impl Iterator<Item = ([i32; 2], bool, Animation)> {
        let halves = matches!(self.what, What::Trace(traces::Trace::Count { .. }))
            .then_some(self.halves)
            .into_iter()
            .flatten();
        let seen = halves.filter(|half| half.animation.frame != 0 && !half.is_gone);
        seen.map(|half| (half.at, half.looks_right, half.animation))
    }

    /// The place of the one that it goes with.
    pub(super) fn parent(&self) -> Option<u8> {
        if let What::Karin(karin::Karin::Shadow(place, _)) = self.what { Some(place) } else { None }
    }

    /// Goes on for a step, or starts, and says whether it is still there.
    pub(super) fn step(
        mut self,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<bool, DataError> {
        if self.ends {
            // Some are still there for a step.
            let is_car = matches!(self.what, What::Cody(cody::Cody::Car { .. }));
            let is_wave = matches!(self.what, What::Other(others::Other::Wave { .. }));
            let is_of_rose = matches!(self.what, What::Rose(which) if which.lingers());
            if (is_car || is_wave || is_of_rose || matches!(self.what, What::Karin(_)))
                && self.part != LINGERS
            {
                self.part = LINGERS;
                effect.is_seen &= !is_wave && !is_of_rose;
                effect.kind = Kind::Extra(self);
                return Ok(true);
            }
            if is_car {
                world.told[usize::from(effect.side)] = 1;
            }
            effect.is_seen = false;
            return Ok(false);
        }
        effect.is_seen = true;
        match self.what {
            What::Armour(which) => which.step(&mut self, effect, world, is_new)?,
            What::Balrog(which) => which.step(&mut self, effect, world, is_new)?,
            What::Blanka(which) => which.step(&mut self, effect, world, is_new)?,
            What::Boss(which) => which.step(&mut self, effect, world, is_new)?,
            What::Flame(which) => which.step(&mut self, effect, world, is_new)?,
            What::Karin(which) => which.step(&mut self, effect, world, is_new)?,
            What::Mika(which) => which.step(&mut self, effect, world, is_new)?,
            What::Posing(which) => which.step(&mut self, effect, world, is_new)?,
            What::Other(which) => which.step(&mut self, effect, world, is_new)?,
            What::Partner(which) => which.step(&mut self, effect, world, is_new)?,
            What::Sodom(which) => which.step(&mut self, effect, world, is_new)?,
            What::Start(which) => which.step(&mut self, effect, world, is_new)?,
            What::Cody(which) => which.step(&mut self, effect, world, is_new)?,
            What::Unmasks => vega::step(&mut self, effect, world, is_new)?,
            What::Dropped(which) => which.step(&mut self, effect, world, is_new)?,
            What::Friend(which) => which.step(&mut self, effect, world, is_new)?,
            What::Trace(which) => which.step(&mut self, effect, world, is_new)?,
            What::Rolento(which) => which.step(&mut self, effect, world, is_new)?,
            What::Rose(which) => which.step(&mut self, effect, world, is_new)?,
        }
        if self.speed[0] != 0 {
            effect.rest = self.speed[0] & super::FRACTION;
        }
        effect.kind = Kind::Extra(self);
        Ok(!self.vanishes)
    }

    /// It has already been seen for the last time.
    fn end(&mut self, effect: &mut Effect) {
        self.ends = true;
        effect.is_seen = false;
    }

    fn next(&mut self) {
        self.part += 1;
    }

    /// One step less, and whether there were none left.
    fn has_counted(&mut self) -> bool {
        self.count -= 1;
        self.count < 0
    }

    fn go(&mut self, effect: &mut Effect) {
        go([&mut effect.x, &mut effect.y], &mut self.speed, self.faster);
    }

    /// It goes only up or down, and it says whether it has got to the floor.
    fn fall(&mut self, effect: &mut Effect) -> bool {
        effect.y += self.speed[1];
        self.speed[1] += self.faster[1];
        self.lands(effect)
    }

    /// It gets to the floor, and stays there.
    fn lands(&self, effect: &mut Effect) -> bool {
        let lands = effect.y >> 16 <= self.floor >> 16;
        if lands {
            effect.y = self.floor & !super::FRACTION | effect.y & super::FRACTION;
        }
        lands
    }
}

impl Half {
    fn go(&mut self) {
        let [x, y] = &mut self.at;
        go([x, y], &mut self.speed, self.faster);
    }

    /// It is the one that is seen now.
    fn show(self, effect: &mut Effect) {
        effect.is_seen = !self.is_gone;
        if effect.is_seen {
            [effect.x, effect.y] = self.at;
            effect.animation = self.animation;
        }
    }
}

fn go(at: [&mut i32; 2], speed: &mut [i32; 2], faster: [i32; 2]) {
    for ((at, speed), faster) in at.into_iter().zip(speed).zip(faster) {
        *at = at.wrapping_add(*speed);
        *speed = speed.wrapping_add(faster);
    }
}

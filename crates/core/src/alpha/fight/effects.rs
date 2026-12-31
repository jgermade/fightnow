//! What is only seen for a while: the lights of the blows, the dust (`0x3330E`). They do not change the fight, but they
//! make sounds and take random numbers.

mod burst;
mod extra;
mod flash;
mod friend;
mod prop;
mod trail;

pub(in crate::alpha) use burst::{Rays, burst, option_of, place as burst_place};
pub(super) use flash::{flash, flash_in_air};
pub(super) use trail::{run, shadows, slides, trail};
pub(super) use {
    extra::{
        Cause, Falls, From, Thing, armour_of_cody, armour_of_guy, around_company, aura, bag,
        blow_of_both, bomb, calls_shadows, cape, cape_of_cammy, cape_of_sodom, car,
        car_that_comes_back, chip, company, count, dropped, dusts, explodes, falling_bison, falls,
        falls_off, falls_with, fan, fists, flame_of_ken, flames, floating_bison, friends, fruit,
        gets_health, gets_meter, glint, gloves, glow_of_cody, glowing_bison, grenades, held,
        helpers, images, inside_the_ball, knife, landing_bison, leaves, leaves_her, lights_feet,
        looks_at, mask, orb, pebbles, plane, pole, pose_of_rose, puff, raised, raises, returned,
        ribbon, ring, seat, servants, shadow_of_fruit, spark_of_dhalsim, sparks, stars, streaks,
        strip, surrounds, thrown, thrown_by_sakura, twisters, unmasks, visits, wave, waves,
        waves_of_ball, weak_guard, wire, wire_ends,
    },
    friend::friend,
    prop::{carrier, rope},
};

use super::{FLOOR, Knife, Player, Players, Random, View, hits::Strike, shot::Trail};
use crate::{
    DataError,
    alpha::{
        character::{Style, byte, long, word},
        scene::{FIGHT_LAYER, OVER_ALL, Paint},
        sound::Said,
        stage::Animation,
    },
    rom::Memory,
};
use alloc::vec::Vec;

/// How many there can be at once.
const PLACES: usize = 32;
/// What is after the point in where they are.
const FRACTION: i32 = 0xFFFF;
/// The part of the graphics where most of them are.
const PART: u16 = 0x6000;
/// The list of animations that most of them use.
const ANIMATIONS: u32 = 0x2E_50A0;

/// Moves it to a column or a row. What there was after the point is left there, as in the original: it is still in the place for who
/// comes next.
fn place_at(at: &mut i32, to: i32) {
    *at = to & !FRACTION | *at & FRACTION;
}

/// How far from its place one can be, at random (`0x80B08`).
fn away(program: &Memory, random: &mut Random) -> Result<i32, DataError> {
    const DISTANCES: u32 = Memory::encrypted(0x8_0B08);
    let distance = word(program, DISTANCES + u32::from(random.roll() & 0x1E))? as i16;
    Ok(i32::from(distance) << 16)
}

/// Which one it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Light(Light),
    /// Goes up and to both sides. It is how many steps it has been seen, where it started, how fast it goes up, and how
    /// much faster each time.
    Dust {
        steps: u8,
        from: i32,
        rise: i32,
        more: i32,
    },
    /// Stays where it is.
    Still,
    Trail(trail::Image),
    Flash(flash::Flash),
    /// Something that they come in with.
    Prop(prop::Prop),
    /// Somebody who comes with one of the players.
    Friend(friend::Friend),
    Extra(extra::Extra),
    /// What covers the stage at the end.
    Burst(burst::Burst),
}

/// The light of a blow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Light {
    /// Which one, from 0 to 20 (half of `$3`).
    number: u8,
    /// How strong the blow sounds, unless it is silent (`$57`).
    strength: Option<u8>,
    /// Which one of the three sounds that there are for that (`$3B`).
    sound: u8,
    /// It is not exactly where the blow was (`$67`).
    is_loose: bool,
    /// Whom it has hit, by side.
    who: u8,
    /// Steps left for which all is white, because they were attacking too (`$3A`).
    whitens: u8,
    /// The column where it started.
    from: i16,
}

/// The numbers of some of the lights.
mod light {
    /// The guard has broken.
    pub const BREAKS: u8 = 0xC;
    /// The guard has stopped it.
    pub const GUARDS: [u8; 3] = [0xD, 0xE, 0xF];
    pub const WEAK: [u8; 3] = [3, 4, 5];
    /// It comes with another one, which goes with who has been hit.
    pub const MORE: u8 = 0xE;
    pub const ON_THEM: [u8; 3] = [0x11, 0x12, 0x13];
    pub const GONE: u8 = 7;
    pub const STILL: [u8; 3] = [8, 9, 0xA];
    pub const FROM_FLOOR: u8 = 0xB;
    pub const OVER_FLOOR: u8 = 0x14;
    /// It is always in the middle, between the top and the bottom.
    pub const PLAIN: u8 = 0x10;
}

/// One of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effect {
    kind: Kind,
    /// Which one of its animations it shows.
    show: u8,
    /// The tile that its picture has, if it is another one each time.
    pub(in crate::alpha) tile: Option<u16>,
    pub(in crate::alpha) animation: Animation,
    pub(in crate::alpha) x: i32,
    pub(in crate::alpha) y: i32,
    /// To the right, and upside down.
    pub(in crate::alpha) turns: [bool; 2],
    /// Which list it is seen in (`$9`): 0 is in front of everything, 2 only of the players, and 4 and 6 are behind them.
    pub(in crate::alpha) row: u8,
    /// Its palettes, if they are not those of its picture.
    pub(in crate::alpha) palette: Option<Paint>,
    /// The layer that it moves with. If it is none, it counts from the corner of the picture.
    pub(in crate::alpha) layer: Option<u8>,
    /// The part of the graphics where it is, if it is not of a character.
    pub(in crate::alpha) part: u16,
    /// For the hardware, before or after which layers it goes.
    pub(in crate::alpha) priority: u16,
    /// Of whom it is.
    pub(in crate::alpha) side: u8,
    /// The player whose graphics it uses, if they are not those of all the effects.
    pub(in crate::alpha) of: Option<u8>,
    /// Or the character who uses them, if it is somebody else.
    pub(in crate::alpha) whose: Option<u8>,
    /// Its place among all of them.
    place: u8,
    /// What is left in the fraction of its speed, which is also what the next one in its place finds.
    rest: i32,
    is_new: bool,
    /// It has already been seen for the last time.
    is_last: bool,
    pub(in crate::alpha) is_seen: bool,
}

impl Effect {
    /// The same with both: see [`place_at`].
    fn go_to(&mut self, [x, y]: [i32; 2]) {
        place_at(&mut self.x, x);
        place_at(&mut self.y, y);
    }

    /// Whether it is that thing that *Vega* has lost.
    fn is_dropped(&self, which: usize) -> bool {
        matches!(&self.kind, Kind::Extra(extra) if extra.is_dropped(which))
    }

    pub(in crate::alpha) fn is_seen(&self) -> bool {
        self.is_seen
    }

    /// What goes with it: where it is, to where it looks and its animation.
    pub(in crate::alpha) fn beside(&self) -> impl Iterator<Item = ([i32; 2], bool, Animation)> {
        let extra = if let Kind::Extra(extra) = self.kind { Some(extra) } else { None };
        extra.into_iter().flat_map(|extra| extra.beside())
    }

    /// The picture that is seen.
    pub(in crate::alpha) fn sprite(&self, program: &Memory) -> Result<u32, DataError> {
        match self.kind {
            Kind::Friend(friend) => Ok(friend.look.frame.sprite),
            Kind::Extra(extra::Extra { picture: Some(picture), .. }) => Ok(picture),
            _ => self.animation.content(program),
        }
    }

    fn new(kind: Kind, player: &Player) -> Self {
        Self {
            x: i32::from(player.column()) << 16,
            y: i32::from(player.row()) << 16,
            turns: [player.looks_right, false],
            side: player.side,
            ..Self::plain(kind)
        }
    }

    /// One that is not of any player.
    fn plain(kind: Kind) -> Self {
        Self {
            kind,
            show: 0,
            tile: None,
            animation: Animation::default(),
            x: 0,
            y: 0,
            turns: [false; 2],
            row: 0,
            palette: None,
            layer: Some(FIGHT_LAYER),
            part: PART,
            priority: OVER_ALL,
            side: 0,
            of: None,
            whose: None,
            place: 0,
            rest: 0,
            is_new: true,
            is_last: false,
            is_seen: false,
        }
    }
}

/// Those that there are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effects {
    all: [Option<Effect>; PLACES],
    /// The places that nobody uses. The last one is the next one.
    free: Vec<u8>,
    /// The game leaves the fractions of where the last one was in each place, and the next one starts with them.
    left: [[i32; 3]; PLACES],
    /// Whose light has been the last one in each place. Some that are not of anybody sound as if they were theirs.
    lit: [u8; PLACES],
    /// How far what brings each player is, for them.
    pub(super) told: [i16; 3],
    /// For how many steps more the picture shakes, because something has fallen.
    pub(super) shakes: u8,
    /// All is white because of a light (`$20`).
    pub(super) is_white: bool,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            all: [const { None }; PLACES],
            free: (0..PLACES as u8).collect(),
            left: [[0; 3]; PLACES],
            lit: [0; PLACES],
            told: [0; 3],
            shakes: 0,
            is_white: false,
        }
    }
}

/// What they have to know.
pub(super) struct Around<'a> {
    pub players: &'a Players,
    pub view: &'a View,
    /// How the players were in the last steps.
    pub trails: &'a [Trail; 3],
    pub shots: &'a super::Shots,
    /// Nothing moves because of the way that the round ends.
    pub is_still: bool,
    /// Nor now, because something special has started.
    pub is_frozen: bool,
    /// Something covers the stage because of how they have won.
    pub is_finishing: bool,
    /// Whether each player still has something in their hands that sounds when it is hit.
    pub has_metal: [bool; 3],
    /// What each one has lost.
    pub loose: [[Option<super::Loose>; 2]; 3],
    pub knife: Option<&'a Knife>,
}

impl Effects {
    /// All that are seen, in the order of their places.
    pub(in crate::alpha) fn iter(&self) -> impl Iterator<Item = &Effect> {
        self.all.iter().flatten().filter(|one| one.is_seen)
    }

    /// The same, with those that are not seen now.
    pub(in crate::alpha) fn all(&self) -> impl Iterator<Item = &Effect> {
        self.all.iter().flatten()
    }

    /// Where each one of those who come with the players is, with the frame that is seen and to where they look.
    pub fn friends(&self) -> impl Iterator<Item = ([i32; 2], u32, [bool; 2])> {
        self.iter().filter_map(|one| match one.kind {
            Kind::Friend(friend) => Some(([one.x, one.y], friend.look.frame.address, one.turns)),
            _ => None,
        })
    }

    /// The colors of what covers the stage, if there is something.
    pub(in crate::alpha) fn colors(&self, program: &Memory) -> Result<Option<u32>, DataError> {
        for effect in self.all.iter().flatten() {
            if let (Kind::Burst(burst), false) = (&effect.kind, effect.is_new)
                && let Some(list) = burst.colors(program)?
            {
                return Ok(Some(list));
            }
        }
        Ok(None)
    }

    /// Those that a player has made.
    pub(super) fn extend(&mut self, made: &mut Vec<Effect>) {
        let mut made = made.drain(..);
        while let Some(effect) = made.next() {
            let [in_order, count] = match effect.kind {
                Kind::Trail(image) => [image.count(); 2],
                Kind::Extra(extra) => extra.group(),
                _ => [1; 2],
            };
            // The stage is only covered by one at once (`$162`).
            let is_burst = |one: &Effect| matches!(one.kind, Kind::Burst(_));
            if is_burst(&effect) && self.all().any(is_burst) {
                continue;
            }
            // Some are always from the last place to the first one, and without places for all of them there are none.
            let mut images = core::iter::once(effect).chain(made.by_ref().take(count - 1));
            let Some(first) = self.free.len().checked_sub(count) else {
                images.for_each(drop);
                continue;
            };
            let first = first + count - in_order;
            self.free[first..].sort_unstable();
            images.by_ref().for_each(|image| self.add(image));
        }
    }
    /// Goes on from somewhere that is known: which place is taken next, and the fractions that are left
    /// in each one: of the column, the row and the speed.
    pub fn follow_on(&mut self, free: Vec<u8>, left: [[i32; 3]; PLACES]) {
        self.free = free;
        self.left = left.map(|place| place.map(|at| at & FRACTION));
    }

    /// Which places are taken, for whom looks at how it goes on.
    pub fn taken(&self) -> [bool; PLACES] {
        self.all.each_ref().map(Option::is_some)
    }

    /// The column and the row of each one of them, also of those that are not seen now.
    pub fn whereabouts(&self) -> impl Iterator<Item = [i16; 2]> {
        let all = self.all.iter().flatten().filter(|one| !matches!(one.kind, Kind::Burst(_)));
        all.map(|one| [one.x, one.y].map(|at| (at >> 16) as i16))
    }

    /// How many there are, without what covers the stage at the end, which the original has among the signs.
    pub fn count(&self) -> usize {
        self.all.iter().flatten().filter(|one| !matches!(one.kind, Kind::Burst(_))).count()
    }

    /// A new one, if there is a place for it.
    pub(in crate::alpha) fn add(&mut self, effect: Effect) {
        if let Some(place) = self.free.pop() {
            let [x, y, rest] = self.left[usize::from(place)];
            if let Kind::Light(Light { number, .. }) = effect.kind
                && number != light::PLAIN
            {
                self.lit[usize::from(place)] = effect.side;
            }
            let [x, y] = [effect.x & !FRACTION | x, effect.y & !FRACTION | y];
            self.all[usize::from(place)] = Some(Effect { place, x, y, rest, ..effect });
        }
    }

    /// As whose what *Vega* has lost sounds: see [`Self::lit`].
    pub(super) fn sounds_like(&self, owner: u8, which: usize) -> u8 {
        let is_it = |one: &&Effect| one.side == owner && one.is_dropped(which);
        self.all.iter().flatten().find(is_it).map_or(0, |one| self.lit[usize::from(one.place)])
    }

    pub(super) fn step(
        &mut self,
        program: &Memory,
        around: &Around<'_>,
        random: &mut Random,
        said: &mut Vec<Said>,
    ) -> Result<(), DataError> {
        for place in 0..PLACES {
            let parent = self.all[place].as_ref().and_then(|one| match one.kind {
                Kind::Extra(extra) => extra.parent(),
                _ => None,
            });
            let parent = parent.and_then(|place| self.all[usize::from(place)].clone());
            let Some(effect) = &mut self.all[place] else { continue };
            let mut more = Vec::new();
            let is_new = core::mem::take(&mut effect.is_new);
            let was_white = matches!(effect.kind, Kind::Light(Light { whitens: 1.., .. }));
            let goes_on = if let Kind::Extra(extra) = effect.kind {
                let mut world = extra::World {
                    program,
                    around,
                    random,
                    said,
                    more: &mut more,
                    shakes: &mut self.shakes,
                    told: &mut self.told,
                    parent: parent.as_ref(),
                };
                extra.step(effect, &mut world, is_new)?
            } else if let Kind::Prop(prop) = effect.kind {
                let world = prop::World { random, more: &mut more, told: &mut self.told };
                if is_new {
                    prop.start(effect, program, around, world)?;
                    true
                } else {
                    prop.step(effect, program, around, world)?
                }
            } else if let Kind::Burst(mut burst) = effect.kind {
                if !around.is_finishing {
                    false
                } else if is_new {
                    burst.start(effect, program, random)?;
                    true
                } else {
                    burst.step(effect, program, around.view.pictures, random, &mut more)?
                }
            } else if is_new {
                effect.start(program, around, random, said, &mut more)?;
                true
            } else {
                effect.step(program, around)?
            };
            // (`0x807C2` and `0x80AAE`)
            if let Kind::Light(Light { whitens, .. }) = effect.kind {
                if whitens != 0 {
                    self.is_white = true;
                } else if was_white {
                    self.is_white = false;
                }
            }
            if !goes_on {
                self.left[place] = [effect.x, effect.y, effect.rest].map(|at| at & FRACTION);
                self.all[place] = None;
                self.free.push(place as u8);
            }
            for effect in more {
                self.add(effect);
            }
        }
        Ok(())
    }
}

impl Effect {
    fn start(
        &mut self,
        program: &Memory,
        around: &Around<'_>,
        random: &mut Random,
        said: &mut Vec<Said>,
        more: &mut Vec<Self>,
    ) -> Result<(), DataError> {
        match &mut self.kind {
            Kind::Trail(image) => {
                (*image).step(self, around, true);
                return Ok(());
            }
            Kind::Flash(flash) => return (*flash).start(self, program),
            Kind::Friend(friend) => return friend.start(self, program, around, more),
            Kind::Still | Kind::Prop(_) | Kind::Extra(_) | Kind::Burst(_) => {}
            Kind::Dust { more, from, .. } => {
                *from = self.x & !FRACTION | self.rest;
                *more = i32::from(random.roll() & 0x30) << 8;
                self.y += 8 << 16;
            }
            Kind::Light(light) => {
                let light = *light;
                if let Some(strength) = light.strength {
                    let who = &around.players[usize::from(light.who)];
                    let has_metal = around.has_metal[usize::from(light.who)];
                    let sound = light.heard(program, strength, who, has_metal)?;
                    said.push(Said { sound, x: (self.x >> 16) as i16, side: self.side });
                }
                return self.start_light(program, light, around, random, said, more);
            }
        }
        self.animation = Animation::of(program, ANIMATIONS, self.show)?;
        Ok(())
    }

    /// Goes on for a step, and says whether it is still there.
    fn step(&mut self, program: &Memory, around: &Around<'_>) -> Result<bool, DataError> {
        /// From the corner of what is seen to the middle.
        const MIDDLE: [i32; 2] = [0xC0, 0x80];
        let has_ended = self.animation.is_over();
        match &mut self.kind {
            Kind::Prop(_) | Kind::Extra(_) | Kind::Burst(_) => return Ok(false),
            Kind::Trail(image) => return Ok((*image).step(self, around, false)),
            Kind::Flash(flash) => return (*flash).step(self, program, around),
            Kind::Friend(friend) => return friend.step(self, program, around),
            Kind::Still => {
                // It is seen once more after it has ended.
                self.animation.step(program)?;
                self.is_seen = !self.is_last;
                self.is_last |= has_ended;
                return Ok(self.is_seen);
            }
            Kind::Dust { steps, from, rise, more } => {
                if core::mem::replace(&mut self.is_last, has_ended) {
                    return Ok(false);
                }
                if has_ended {
                    self.is_seen = false;
                    return Ok(true);
                }
                *steps = steps.wrapping_add(1);
                self.y += *rise;
                *rise += *more;
                // Each time to one side.
                const FASTER: i32 = 0xC000;
                let far = (FASTER * i32::from(*steps)) & !FRACTION;
                let turn = steps.wrapping_add(PLACES as u8 - self.place);
                self.x = *from + if turn & 1 == 0 { far } else { -far - 1 };
                self.animation.step(program)?;
            }
            Kind::Light(light) if light.number == light::BREAKS => {
                self.animation.step(program)?;
                if self.animation.is_over() {
                    return Ok(false);
                }
                if self.animation.mark[0] != 0 {
                    place_at(&mut self.x, (i32::from(around.view.x) + MIDDLE[0]) << 16);
                }
                if core::mem::take(&mut self.animation.mark[1]) != 0 {
                    place_at(&mut self.x, i32::from(light.from) << 16);
                }
            }
            Kind::Light(light) => {
                let is_white = light.whitens != 0;
                light.whitens = light.whitens.saturating_sub(1);
                if !around.is_still {
                    if has_ended {
                        // It is not seen, but it waits until nothing is white because of it (`0x80A8A`).
                        self.is_seen = false;
                        return Ok(is_white);
                    }
                    if light.number == light::PLAIN {
                        place_at(&mut self.y, (i32::from(around.view.y) + MIDDLE[1]) << 16);
                    }
                    let light = *light;
                    if light::ON_THEM.contains(&light.number) {
                        self.go_with(program, &around.players[usize::from(light.who)])?;
                    }
                    self.animation.step(program)?;
                }
            }
        }
        self.see(around.view);
        Ok(true)
    }

    /// Goes where something of a player is in the frame that they show (`0x80B28`).
    fn go_with(&mut self, program: &Memory, player: &Player) -> Result<(), DataError> {
        const LISTS: u32 = 0xD_F692;
        const WHICH: u32 = 0x11;
        let which = byte(program, player.animation.frame.address + WHICH)? & 0xF;
        let list = long(program, LISTS + 4 * u32::from(player.character.index))?;
        let [x, y] = word(program, list + 2 * u32::from(which))?.to_be_bytes().map(|one| one as i8);
        self.turns = [player.looks_right, false];
        let x = i32::from(if player.looks_right { -i16::from(x) } else { x.into() });
        place_at(&mut self.x, (i32::from(player.column()) + x) << 16);
        place_at(&mut self.y, (i32::from(player.row()) + i32::from(y)) << 16);
        Ok(())
    }

    /// How a light starts (`0x80798`).
    fn start_light(
        &mut self,
        program: &Memory,
        light: Light,
        around: &Around<'_>,
        random: &mut Random,
        said: &mut Vec<Said>,
        more: &mut Vec<Self>,
    ) -> Result<(), DataError> {
        /// Which animation each one is (`0x80842`).
        const SHOWS: u32 = Memory::encrypted(0x8_0842);
        const BREAKS: u16 = 0x23B;
        let who = &around.players[usize::from(light.who)];
        let number = light.number;
        if number == light::BREAKS {
            said.push(Said { sound: BREAKS, x: (self.x >> 16) as i16, side: self.side });
        }
        if number == light::GONE {
            self.animation.flags = 0xFF;
            return Ok(());
        }
        if number == light::FROM_FLOOR {
            place_at(&mut self.y, FLOOR);
        }
        let is_exact = light::STILL.contains(&number)
            || [light::FROM_FLOOR, light::OVER_FLOOR].contains(&number);
        if light::ON_THEM.contains(&number) {
            // The list that says where, in the same place as the speeds.
            const LISTS: u32 = 0xD_F692;
            self.rest =
                long(program, LISTS + 4 * u32::from(who.character.index))? as i32 & FRACTION;
            self.go_with(program, who)?;
        } else if light.is_loose && !is_exact {
            self.x += away(program, random)?;
            self.y += away(program, random)?;
        }
        let is_exact = is_exact || [light::BREAKS, light::PLAIN].contains(&number);
        if !is_exact && self.side == 0 {
            self.palette = Some(Paint::Further(2));
        }
        const ALMOST: i8 = 0x10;
        if light::GUARDS.contains(&number)
            && who.guard.size.wrapping_sub(who.guard.used) as i8 <= ALMOST
        {
            self.palette = Some(Paint::Further(1));
        }
        if light::ON_THEM.contains(&number) || number == light::OVER_FLOOR {
            self.row = 4;
        }
        let another = if light::WEAK.contains(&number) {
            Some(number + light::MORE)
        } else {
            (number == light::FROM_FLOOR).then_some(light::OVER_FLOOR)
        };
        if let Some(number) = another {
            let light = Light { number, strength: None, whitens: 0, is_loose: false, ..light };
            more.push(Self {
                kind: Kind::Light(light),
                palette: None,
                row: 0,
                is_new: true,
                ..self.clone()
            });
        }
        if let Kind::Light(light) = &mut self.kind {
            light.from = (self.x >> 16) as i16;
        }
        let show = byte(program, SHOWS + u32::from(number))?;
        self.animation = Animation::of(program, ANIMATIONS, show)?;
        if number == light::OVER_FLOOR && !around.is_still {
            // It does its first step at once (`0x809AC`), so it ends with the one that it comes with, or before.
            self.animation.step(program)?;
        }
        Ok(())
    }

    /// Whether it is its turn to be seen, or that of those in the places next to it.
    fn is_turn(&self, pictures: u8) -> bool {
        pictures.wrapping_add(self.place) & 1 != 0
    }

    fn see(&mut self, view: &View) {
        const AROUND: i16 = 0x40;
        const WIDTH: u16 = 0x200;
        let column = (self.x >> 16) as i16;
        self.is_seen = view.place(column).wrapping_add(AROUND) as u16 <= WIDTH;
    }
}

impl Light {
    /// What it sounds like (`0x80C6C`).
    fn heard(
        self,
        program: &Memory,
        strength: u8,
        who: &Player,
        has_metal: bool,
    ) -> Result<u16, DataError> {
        const SOUNDS: u32 = 0x8_0CD2;
        const GUARD: u16 = 0x239;
        const METAL: u16 = 0x23A;
        if strength != 0 {
            let at = SOUNDS + 8 * u32::from(strength) + 2 * u32::from(self.sound);
            return word(program, at);
        }
        Ok(if has_metal || METALLIC.contains(&who.character.index) { METAL } else { GUARD })
    }
}

/// *Sodom*, with his swords, and *Rolento*, with his staff.
const METALLIC: [u8; 2] = [6, 14];
/// *Sodom* cuts with them.
const SODOM: u8 = 6;

/// How a blow is seen: some of the bytes of a [`Strike`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Seen {
    /// How strong it sounds (`0xF`).
    strength: u8,
    /// Its light (`0x14`).
    light: u8,
    /// Which sides are changed (`0xB`).
    turns: u8,
    /// It counts from the other one (`0xE`).
    is_from_other: bool,
}

impl Seen {
    /// Whether it makes a sound when it is a way to hold them.
    pub(super) fn is_heard(self) -> bool {
        self.strength < 0x80
    }

    pub(super) fn new(bytes: &[u8; Strike::BYTES as usize]) -> Self {
        Self {
            strength: bytes[0xF],
            light: bytes[0x14],
            turns: bytes[0xB],
            is_from_other: bytes[0xE] != 0,
        }
    }
}

/// How a blow has ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Outcome {
    pub(super) is_guarded: bool,
    pub(super) breaks: bool,
    /// The other one was attacking too.
    pub(super) is_counter: bool,
    /// It is a strong blow for that, or the last one.
    pub(super) is_strong: bool,
}

/// The light of a blow that has hit somebody there (`0x24520`).
pub(super) fn hit(
    strike: &Strike,
    by: &Player,
    to: &Player,
    [x, y]: [i16; 2],
    how: Outcome,
) -> Effect {
    const BROKEN: (u8, u8) = (0x18, 0x12);
    let Seen { strength, light, .. } = strike.seen;
    let (light, strength) = if how.breaks {
        BROKEN
    } else if !how.is_guarded {
        (light, strength)
    } else if !strike.hurts_guard {
        (0x1A, 0)
    } else {
        // It depends on how strong it is (`0x24594`).
        match light {
            0..6 => (0x1A, 0),
            6..0xC => (0x1C, 0),
            0xC => (0x1E, 0),
            0x1A..0x20 => (light, 0),
            _ => (0xE, 0xFF),
        }
    };
    let has_swords = by.character.index == SODOM && by.character.style == Style::X;
    let strength = if has_swords && (1..5).contains(&strength) { strength + 8 } else { strength };
    let light = Light {
        number: light / 2,
        strength: Some(strength).filter(|one| *one < 0x80),
        sound: if how.is_strong { 1 } else { 2 * u8::from(how.is_counter) },
        is_loose: true,
        who: to.side,
        whitens: 2 * u8::from(how.is_counter),
        from: 0,
    };
    Effect {
        x: i32::from(x) << 16,
        y: i32::from(y) << 16,
        turns: [false; 2],
        ..Effect::new(Kind::Light(light), by)
    }
}

/// The light of one of their attacks, without looking at whether it touches (`0x80B70`).
pub(super) fn light(
    program: &Memory,
    by: &Player,
    to: &Player,
    number: u8,
    random: &mut Random,
) -> Result<Effect, DataError> {
    let strike = by.character.strike_at(program, number)?;
    let from = if strike.seen.is_from_other { to } else { by };
    let from = Middle { at: [from.column(), from.row()], looks_right: from.looks_right };
    Ok(light_from(&strike, by, to, from, random))
}

/// Where an attack comes from.
#[derive(Debug, Clone, Copy)]
pub(super) struct Middle {
    pub(super) at: [i16; 2],
    pub(super) looks_right: bool,
}

/// The same, of any attack.
pub(super) fn light_from(
    strike: &Strike,
    by: &Player,
    to: &Player,
    from: Middle,
    random: &mut Random,
) -> Effect {
    let Strike { area, seen, .. } = strike;
    let mut somewhere = |middle: i16, size: u16| {
        let less = i16::from(random.roll()) & size as i16;
        middle + (size >> 1) as i16 - less
    };
    let y = somewhere(area.y, area.height);
    let x = somewhere(area.x, area.width);
    let x = if from.looks_right { -x } else { x };
    let light = Light {
        number: seen.light / 2,
        strength: Some(seen.strength).filter(|one| *one < 0x80),
        sound: to.is_beaten().into(),
        is_loose: false,
        who: to.side,
        whitens: 0,
        from: 0,
    };
    Effect {
        x: i32::from(from.at[0] + x) << 16,
        y: i32::from(from.at[1] + y) << 16,
        turns: [from.looks_right ^ (seen.turns & 1 != 0), seen.turns & 2 != 0],
        ..Effect::new(Kind::Light(light), by)
    }
}

/// Which dust it is: the animation.
pub(super) const DUST: u8 = 0x15;
pub(super) const LOW_DUST: u8 = 0x16;

/// Dust behind them, or so far ahead of that (`0x85A88`).
pub(super) fn dust(
    program: &Memory,
    by: &Player,
    show: u8,
    ahead: i16,
    random: &mut Random,
) -> Result<Effect, DataError> {
    const BEHIND: i32 = 0x10 << 16;
    let kind = Kind::Dust { steps: 0, from: 0, rise: 0, more: 0 };
    let mut effect = Effect { show, row: 2, ..Effect::new(kind, by) };
    effect.x += by.ahead(i32::from(ahead) << 16) - by.ahead(BEHIND) + away(program, random)?;
    effect.y += away(program, random)?;
    Ok(effect)
}

/// Something that stays where it is.
pub(super) fn still(by: &Player, show: u8, row: u8) -> Effect {
    Effect { show, row, ..Effect::new(Kind::Still, by) }
}

/// The light that is always in the middle, and for how many pictures all is white.
fn plain(by: &Player, whitens: u8) -> Effect {
    let light = Light {
        number: light::PLAIN,
        strength: None,
        sound: 0,
        is_loose: false,
        who: by.side,
        whitens,
        from: 0,
    };
    Effect::new(Kind::Light(light), by)
}

/// The third time that *Adon* hits the ground (`0x3DC1E`).
pub(super) fn last_shake(by: &Player) -> [Effect; 1] {
    const AWAY: i32 = 0x38 << 16;
    let light = plain(by, 2);
    let x = light.x + if by.side == 0 { AWAY } else { -AWAY };
    [Effect { x, turns: [!light.turns[0], light.turns[1]], ..light }]
}

/// They shine when something starts, which depends on who they are (`0x80E8E`).
pub(super) fn shine(program: &Memory, by: &Player) -> Result<[Effect; 2], DataError> {
    const PLACES: u32 = Memory::encrypted(0x8_0EC6);
    const SHOW: u8 = 0x12;
    let place = PLACES + 4 * u32::from(by.character.index);
    let [x, y] =
        [word(program, place)?, word(program, place + 2)?].map(|one| i32::from(one as i16));
    let ring = still(by, SHOW, 4);
    let light = plain(by, 0);
    let moved = |one: Effect| Effect { x: one.x + by.ahead(x << 16), y: one.y + (y << 16), ..one };
    Ok([ring, light].map(moved))
}

/// Somebody falls on the floor, with the other one below (`0x80E70`).
pub(super) fn slam(by: &Player, other: &Player) -> [Effect; 2] {
    [(0x1E, 2), (0x1F, 4)].map(|(show, row)| Effect {
        side: by.side,
        y: FLOOR,
        ..still(other, show, row)
    })
}

/// So far ahead and up (`0x8105A`).
pub(super) fn puff_at(by: &Player, show: u8, [ahead, up]: [i16; 2]) -> Effect {
    let effect = still(by, show, 2);
    Effect {
        x: effect.x + by.ahead(i32::from(ahead) << 16),
        y: effect.y + (i32::from(up) << 16),
        ..effect
    }
}

/// The same, but not exactly where they are (`0x80FD4`).
pub(super) fn loose(
    program: &Memory,
    by: &Player,
    show: u8,
    row: u8,
    ahead: i16,
    random: &mut Random,
) -> Result<Effect, DataError> {
    let mut effect = still(by, show, row);
    effect.x += by.ahead(i32::from(ahead) << 16);
    effect.x += away(program, random)?;
    effect.y += away(program, random)?;
    Ok(effect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alpha::fight::tests;
    use alloc::vec;

    #[test]
    fn what_is_after_the_point_stays_in_the_place_for_the_next_one() {
        let fight = tests::start(&tests::program());
        let by = &fight.players[0];
        let mut effects = Effects::default();
        let mut left = [[0; 3]; PLACES];
        left[5] = [0x1234, 0xC000, 0];
        effects.follow_on(vec![5], left);
        effects.add(still(by, 0, 2));
        let one = effects.all[5].as_mut().unwrap();
        // It goes to another column and another row, and has the same there.
        one.go_to([0x40_0000, 0x28_FFFF]);
        assert_eq!([one.x, one.y], [0x40_1234, 0x28_C000]);
    }

    #[test]
    fn the_stage_is_covered_only_once() {
        let mut effects = Effects::default();
        let one = || burst(0, true, 0);
        effects.extend(&mut vec![one(), one()]);
        effects.extend(&mut vec![one()]);
        assert_eq!(effects.taken().iter().filter(|is_taken| **is_taken).count(), 1);
        // And what covers it is not one of those that are counted.
        assert_eq!(effects.count(), 0);
    }
}

//! Compares the endings of the characters with those of MAME. Only some of the steps are written.

use super::{Dump, RECORD, REGISTERS, TILES, differs, style, tiles};
use fightnow_core::{
    DataError,
    alpha::{
        AlphaSet,
        character::Character,
        fight::{Random, View},
        scene::paint_fixed,
        screens::{Beaten, Ending, Person, Stand},
        stage::{Mode, Stage},
    },
    rom::Memory,
    video::{Object, SCREEN, SCREEN_ORIGIN},
};

impl Dump<'_> {
    fn long(&self, at: usize) -> u32 {
        u32::from(self.low(at)) << 16 | u32::from(self.low(at + 2))
    }

    /// Who won, and who lost.
    fn stand(&self, pointer: usize) -> Stand {
        let side = self.low(pointer) as usize - 0x8000;
        Stand {
            who: self.byte(side + 0x102),
            place: [0x10, 0x14].map(|at| self.low(side + at) as i16),
            looks_right: self.byte(side + 0xB) != 0,
            palette: self.byte(side + 0xD),
            line: self.low(side + 0x26) as i16,
            frame: self.long(side + 0x1C),
            rest: [0, 1, 2, 3].map(|at| self.byte(side + 0x32 + at)),
        }
    }

    fn people(&self) -> impl Iterator<Item = Option<Person>> {
        (0..0x20).map(|place| {
            let at = 0x3000 + 0x80 * place;
            (self.byte(at) != 0).then(|| Person {
                kind: [self.byte(at + 2), self.byte(at + 3)],
                state: [self.byte(at + 4), self.byte(at + 5)],
                x: self.long(at + 0x10) as i32,
                y: self.long(at + 0x14) as i32,
                frame: self.long(at + 0x1C),
                is_seen: self.byte(at + 1) != 0,
            })
        })
    }
}

/// The colors of the fight. What is written are those of the pictures that are seen instead, if they are.
fn colors(set: &AlphaSet, dump: Dump) -> Result<Vec<u16>, String> {
    let mut colors = dump.colors();
    let players = [0x400, 0x800].map(|at| {
        let [index, style_number] = [0x102, 0x132].map(|field| dump.byte(at + field));
        let character = Character { index, style: style(style_number), is_bare: false };
        (character, dump.low(at + 0x128) != 0)
    });
    paint_fixed(&set.program, &mut colors, players).map_err(|e| format!("{e}"))?;
    Ok(colors)
}

/// Steps between two of those that are written, at most.
const LONGEST: usize = 100;

/// One of the ways in which it can go: the machine does not always take the same for the changes of light.
#[derive(Clone)]
struct Try {
    ending: Ending,
    random: Random,
    /// How long each one has taken.
    delays: Vec<u8>,
    is_changing: bool,
    /// How many of the steps that are written were not the same.
    wrong: usize,
}

/// How long they take most of the times.
const USUAL: u8 = 1;

impl Try {
    /// Goes on until the next one that is written.
    fn reach(
        &mut self,
        program: &Memory,
        last: Option<Dump>,
        dump: Dump,
        others: &mut Vec<Self>,
    ) -> Result<(), DataError> {
        const DELAYS: [u8; 3] = [0, 2, 3];
        self.random = last.map_or(dump.random(), |last: Dump| last.random());
        let count = dump.low(0x1CC);
        // While a change of colors holds everything there are more steps with the same number.
        let is_held = last.is_some_and(|last| last.low(0x1CC) == count);
        let left = |ending: &Ending| count.wrapping_sub(ending.state().0);
        self.go_on(program, dump, if is_held { 1 } else { left(&self.ending) }, is_held)?;
        if self.ending.delay(self.delays.last().copied().unwrap_or(USUAL)) {
            if !self.is_changing {
                self.is_changing = true;
                self.delays.push(USUAL);
                self.ending.delay(USUAL);
                for delay in DELAYS {
                    let mut other = self.clone();
                    *other.delays.last_mut().unwrap() = delay;
                    other.ending.delay(delay);
                    others.push(other);
                }
            }
        } else {
            self.is_changing = false;
        }
        Ok(())
    }

    fn go_on(
        &mut self,
        program: &Memory,
        dump: Dump,
        mut left: u16,
        is_held: bool,
    ) -> Result<(), DataError> {
        for _ in 0..LONGEST {
            if left == 0 {
                break;
            }
            left -= 1;
            let before = self.ending.state().0;
            self.ending.step(program, dump.low(0x80).wrapping_sub(left), &mut self.random)?;
            // What holds it does not count.
            if self.ending.state().0 == before && !is_held {
                left += 1;
            }
        }
        Ok(())
    }

    /// What is not the same.
    fn differs(&self, dump: Dump) -> [Option<String>; 5] {
        let (_, cue, views, order) = self.ending.state();
        let unlike = |ours: String, theirs: String| {
            (ours != theirs).then(|| format!("{ours}, and {theirs} in MAME"))
        };
        let modulo = |views: [[u16; 2]; 3]| {
            let mut views = views;
            for (layer, view) in views.iter_mut().enumerate() {
                *view = view.map(|at| at % (0x200 << layer));
            }
            views
        };
        let ours = modulo(views.map(|view| view.map(|at| at as u16)));
        let theirs = modulo([0, 1, 2].map(|layer| [0x22, 0x24].map(|at| dump.low(at + 4 * layer))));
        /// What the game always adds to the first one.
        const ALWAYS: u16 = 0xE;
        let ours_order = [order[0] | ALWAYS, order[1]];
        let theirs_order = [dump.low(0x32), dump.low(0x3A)];
        // How they say that they leave is not always the same.
        let plain = |person: Option<Person>| {
            const LEAVES: u8 = 4;
            person.map(|person| match person.state[0] {
                LEAVES.. => Person { state: [LEAVES, 0], ..person },
                _ => person,
            })
        };
        let mut people = self.ending.people().map(plain).zip(dump.people().map(plain)).enumerate();
        let person = people.find(|(_, (ours, theirs))| ours != theirs);
        [
            unlike(format!("{cue:X}"), format!("{:X}", dump.low(0x1C8))),
            unlike(format!("{ours:X?}"), format!("{theirs:X?}")),
            unlike(format!("{ours_order:X?}"), format!("{theirs_order:X?}")),
            person.map(|(at, (ours, theirs))| {
                format!("place {at}\n      {ours:X?}\n      {theirs:X?}")
            }),
            unlike(format!("{:X}", self.random.0), format!("{:X}", dump.low(0xAE))),
        ]
    }
}

/// Says the first thing that is not the same of each kind.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    /// How many ways are looked at.
    const WAYS: usize = 32;
    const RANDOM: usize = 4;
    let program = &set.program;
    let all: Vec<_> = dump.chunks_exact(RECORD).map(Dump).collect();
    let first = *all.first().ok_or("there is nothing")?;
    let error = |e| format!("{e}");
    let mut random = first.random();
    let view = View { x: first.low(0x2A0) as i16, y: first.low(0x2A4) as i16, ..View::default() };
    let number = (first.low(0x100) / 2) as u8;
    let stage =
        Stage::new(program, number, Mode::Alone, false, &view, &mut random).map_err(error)?;
    let beaten = Beaten::of(program, [0x13A, 0x13C].map(|at| first.stand(at)), view);
    let who = first.byte(0x1C6) % 32;
    let ending = Ending::new(program, who, beaten.map_err(error)?, stage, colors(set, first)?)
        .map_err(error)?;
    // The stage of the last fight had been going on for a while.
    let has_left = |dump: Dump| dump.low(0x18) != 0x9000 || dump.low(0x100) / 2 != number.into();
    let known = all.iter().position(|dump| has_left(*dump)).unwrap_or(all.len()) + 1;
    let start = Try { ending, random, delays: Vec::new(), is_changing: false, wrong: 0 };

    let mut tries = vec![start.clone()];
    for (at, dump) in all.iter().enumerate() {
        let last = at.checked_sub(1).map(|at| all[at]);
        let mut others = Vec::new();
        for one in &mut tries {
            one.reach(program, last, *dump, &mut others).map_err(error)?;
        }
        tries.append(&mut others);
        if at >= known && tries.len() > 1 {
            for one in &mut tries {
                one.wrong += one.differs(*dump).iter().flatten().count();
            }
            tries.sort_by_key(|one| one.wrong);
            tries.truncate(WAYS);
        }
    }
    let delays = tries.swap_remove(0).delays;

    let mut one = start;
    let mut wrong: [Option<String>; 8] = Default::default();
    let mut steps = 0;
    for (at, dump) in all.iter().enumerate() {
        let count = dump.low(0x1CC);
        if one.ending.is_over() {
            if all.len() - at > 2 {
                wrong[0].get_or_insert(format!("it ends before step {count:#X}"));
            }
            break;
        }
        let had_entered = one.ending.has_entered();
        one.reach(program, at.checked_sub(1).map(|at| all[at]), *dump, &mut Vec::new())
            .map_err(error)?;
        if let Some(delay) = one.delays.len().checked_sub(1).map(|at| delays[at]) {
            *one.delays.last_mut().unwrap() = delay;
            one.ending.delay(delay);
        }
        if at + 1 < known {
            continue;
        }
        steps += 1;
        let mut note = |which: usize, what: Option<String>| {
            if let Some(what) = what.filter(|_| wrong[which].is_none()) {
                wrong[which] = Some(format!("step {count:#X}: {what}"));
            }
        };
        // It can have been written in the middle of a step.
        let is_halfway = dump.byte(0x181) != dump.byte(0x182);
        for (which, what) in one.differs(*dump).into_iter().enumerate() {
            if is_halfway {
                break;
            }
            // The things of the last stage had been going on, so they do not take the same numbers.
            if which != RANDOM || had_entered {
                note(which, what);
            }
        }
        let is_changing = dump.byte(0x182) != 0 || one.ending.is_changing();
        if dump.word(REGISTERS + 10) == dump.low(0x20) && !is_changing {
            let [ours, theirs] = [one.ending.colors(program).map_err(error)?, dump.colors()];
            let place = ours.iter().zip(&theirs).position(|(ours, theirs)| ours != theirs);
            note(
                5,
                place.map(|at| {
                    let [ours, theirs] = [ours[at], theirs[at]];
                    let [palette, color] = [at / 16, at % 16];
                    format!(
                        "color {color} of palette {palette}: {ours:04X}, and {theirs:04X} in MAME"
                    )
                }),
            );
        }
        let mut ours = seen(one.ending.list(program).map_err(error)?);
        let theirs = seen(dump.objects());
        ours.retain(|one| theirs.contains(one) || !can_be_missing(one, &theirs));
        if !is_halfway {
            note(6, differs(&ours, &theirs));
        }
        note(7, tiles_differ(&one.ending, set, *dump));
    }
    let names = ["cue", "layers", "order", "people", "random", "colors", "objects", "tiles"];
    let wrong: Vec<_> = names
        .iter()
        .zip(wrong)
        .filter_map(|(name, what)| what.map(|what| format!("  {name}: {what}")))
        .collect();
    if wrong.is_empty() {
        Ok(format!("{steps} steps of the ending of {who} are the same, delays {delays:?}"))
    } else {
        Err(format!("{steps} steps, delays {delays:?}\n{}", wrong.join("\n")))
    }
}

/// The objects that can be compared.
fn seen(mut all: Vec<Object>) -> Vec<Object> {
    /// The leaves that fall in a stage. The game leaves them out when their corner is out, though they still would be seen.
    const LEAVES: [core::ops::RangeInclusive<u16>; 2] = [0xEAF8..=0xEAFF, 0xEB1F..=0xEB26];
    const RIGHT: u16 = 0x188;
    let is_leaf = |one: &Object| {
        LEAVES.iter().any(|leaves| leaves.contains(&one.code)) && one.x & 0x3FF >= RIGHT
    };
    all.retain(|one| is_near(one) && !is_leaf(one));
    // It draws somebody who falls twice.
    let mut once = Vec::with_capacity(all.len());
    for object in all {
        if !once.contains(&object) {
            once.push(object);
        }
    }
    once
}

/// Whether the game can leave out something that would be seen.
fn can_be_missing(one: &Object, theirs: &[Object]) -> bool {
    // The things of a stage, when where they are is out of the picture.
    const TILE: u16 = 16;
    let (x, y) = (one.x & 0x3FF, one.y & 0x3FF);
    let [left, top] = [SCREEN_ORIGIN.0, SCREEN_ORIGIN.1].map(|at| at as u16);
    let is_at_the_edge = x < left
        || x + TILE * one.columns() > left + SCREEN.0 as u16
        || y < top
        || y + TILE * one.rows() > top + SCREEN.1 as u16;
    // The last text, when there is a lot to draw.
    const MANY: u16 = 0x210;
    const TEXTS: [u16; 2] = [0x1D, 0x1F];
    let tiles: u16 = theirs.iter().map(|one| one.columns() * one.rows()).sum();
    is_at_the_edge || tiles >= MANY && TEXTS.contains(&(one.attributes & 0x1F))
}

/// Whether some part of it is in the picture.
fn is_near(object: &Object) -> bool {
    const POSITION: u16 = 0x3FF;
    const TILE: usize = 16;
    let is_in = |at: u16, tiles: usize, first: usize, size: usize| {
        let at = usize::from(at & POSITION);
        // They come back at the other side.
        at < first + size && at + TILE * tiles > first || at + TILE * tiles > first + 0x400
    };
    is_in(object.x, object.columns().into(), SCREEN_ORIGIN.0, SCREEN.0)
        && is_in(object.y, object.rows().into(), SCREEN_ORIGIN.1, SCREEN.1)
}

/// What the hardware has is from before the step, so it is only compared when nothing has moved.
fn tiles_differ(ending: &Ending, set: &AlphaSet, dump: Dump) -> Option<String> {
    const BASES: [(usize, usize); 3] = [(0, 0x18), (2, 0x1A), (4, 0x1C)];
    if BASES.iter().any(|(register, at)| dump.word(REGISTERS + register) != dump.low(*at)) {
        return None;
    }
    let mut at = TILES;
    let layers = ending.seen(&set.program).ok()?;
    for (index, layer) in layers.iter().enumerate() {
        let side = layer.map.side();
        let from = at;
        at += 4 * tiles(side);
        let place = [(12, 64), (14, 16)]
            .map(|(register, more)| dump.word(REGISTERS + register + 4 * index).wrapping_add(more));
        let mine = [layer.x, layer.y].map(|at| at as u16);
        let size = 64 * side as u16;
        if place.map(|at| at % size) != mine.map(|at| at % size) {
            continue;
        }
        let [left, top] = place.map(|at| usize::from(at) / side);
        let mut at = from;
        for column in 0..=SCREEN.0 / side {
            for row in 0..=SCREEN.1 / side {
                let tile = layer.map.tile((left + column) % 64, (top + row) % 64);
                let theirs = [dump.word(at), dump.word(at + 2)];
                at += 4;
                if tile.map(|tile| [tile.code, tile.attributes]) != Some(theirs) {
                    return Some(format!(
                        "{column}, {row} of layer {index}: {tile:04X?}, and {theirs:04X?} in MAME"
                    ));
                }
            }
        }
    }
    None
}

//! Compares the screens around the fights of *Street Fighter Alpha 3* with those of MAME after every step.

mod attract;
mod ending;
mod ranking;
mod talk;

pub use attract::check as check_attract;
pub use ending::check as check_ending;
pub use ranking::check as check_ranking;
pub use talk::check as check_talk;

use std::fmt;

use fightnow_core::{
    alpha::{
        AlphaSet,
        character::{Character, Style},
        fight::Random,
        picture::Seen,
        screens::{
            Backdrop, Choose, Contender, Enters, GoingOn, Map, Over, Prologue, Quote, Route, Title,
            Versus, Won,
        },
    },
    sound::second::Order,
    video::{Object, SCREEN},
};

/// What `tools/mame/alpha_screens.lua` writes of each step: the picture, the memory, the list of objects, the colors, the registers of the
/// layers, and the tiles that are seen of each one.
const PICTURE: usize = 4;
const MEMORY: usize = 0x8000;
const LIST: usize = 0x2000;
const COLORS: usize = 0x1000;
const REGISTERS: usize = PICTURE + MEMORY + LIST + COLORS;
const TILES: usize = REGISTERS + 0x80;
const RECORD: usize = TILES + 4 * (tiles(8) + tiles(16) + tiles(32));

const fn tiles(side: usize) -> usize {
    (SCREEN.0 / side + 1) * (SCREEN.1 / side + 1)
}

/// A step.
#[derive(Clone, Copy)]
struct Dump<'a>(&'a [u8]);

impl Dump<'_> {
    fn picture(&self) -> u16 {
        self.word(2)
    }

    fn word(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.0[at], self.0[at + 1]])
    }

    fn byte(&self, at: usize) -> u8 {
        self.0[PICTURE + at]
    }

    fn low(&self, at: usize) -> u16 {
        self.word(PICTURE + at)
    }

    fn order(&self, place: u16) -> [u8; 12] {
        let at = PICTURE + ORDERS + usize::from(place);
        self.0[at..at + 12].try_into().unwrap()
    }

    /// The screen that is going on, and how far it is.
    fn state(&self) -> [u16; 2] {
        [self.low(8), self.low(0xC)]
    }

    fn objects(&self) -> Vec<Object> {
        const END: u16 = 0x8000;
        let from = PICTURE + MEMORY;
        let mut all: Vec<_> = (from..from + LIST)
            .step_by(8)
            .map(|at| [0, 2, 4, 6].map(|word| self.word(at + word)))
            .take_while(|[_, y, ..]| y & END == 0)
            // They start with four that are empty.
            .skip(4)
            .map(|[x, y, code, attributes]| Object { x, y, code, attributes })
            .collect();
        // What asks for more coins and players is over everything.
        let asks: u16 = [(0x71BE, 0x71BA), (0x71C0, 0x71BC)]
            .iter()
            .filter(|one| self.low(one.0) != 0)
            .map(|one| self.low(one.1))
            .sum();
        all.truncate(all.len().saturating_sub(asks.into()));
        all
    }

    fn colors(&self) -> Vec<u16> {
        let from = PICTURE + MEMORY + LIST;
        (from..from + COLORS).step_by(2).map(|at| self.word(at)).collect()
    }

    fn is_pressed(&self) -> bool {
        // Those of each player now and before, and who plays (`0xAF70`).
        const BUTTONS: u16 = 0x7700;
        let presses = |now, before| self.low(now) & !self.low(before) & BUTTONS != 0;
        let plays = |player: u8| self.byte(0xA8) >> player & 1 != 0;
        plays(0) && presses(0x58, 0x5A) || plays(1) && presses(0x5C, 0x5E)
    }

    fn random(&self) -> Random {
        Random(self.low(0xAE))
    }
}

fn style(number: u8) -> Style {
    match number {
        0 => Style::A,
        1 => Style::V,
        _ => Style::X,
    }
}

/// The first thing that is not the same, from the front.
fn differs(ours: &[Object], theirs: &[Object]) -> Option<String> {
    let from_front = |all: &[Object], at: usize| all.len().checked_sub(at + 1).map(|at| all[at]);
    let differs = |at: &usize| from_front(ours, *at) != from_front(theirs, *at);
    let at = (0..ours.len().max(theirs.len())).find(differs)?;
    let [ours_at, theirs_at] = [ours, theirs].map(|all| from_front(all, at));
    Some(format!(
        "object {at} from the front, of {} and {}: {ours_at:04X?}, and {theirs_at:04X?} in MAME",
        ours.len(),
        theirs.len()
    ))
}

/// Whether the layers were not these ones. What is written of them is what the hardware has, from before the step.
fn differ_behind(backdrop: &Backdrop, height: i16, is_other: bool, dump: Dump) -> Option<String> {
    differ_seen(&backdrop.seen(height, is_other), backdrop.order, dump)
}

fn differ_seen(layers: &[Seen], own_order: [u16; 2], dump: Dump) -> Option<String> {
    let mut at = TILES;
    // The game keeps the second one.
    let order = [dump.word(REGISTERS + 0x66), dump.low(0x3A)];
    if order != own_order {
        return Some(format!("the layers have the order {order:04X?} in MAME"));
    }
    for (index, layer) in layers.iter().enumerate() {
        let side = layer.map.side();
        let place = [(12, 64), (14, 16)]
            .map(|(register, more)| dump.word(REGISTERS + register + 4 * index).wrapping_add(more));
        let mine = [layer.x, layer.y].map(|at| at as u16);
        if place.map(|at| at % 0x400) != mine.map(|at| at % 0x400) {
            return Some(format!("layer {index} is at {mine:04X?}, and at {place:04X?} in MAME"));
        }
        let [left, top] = place.map(|at| usize::from(at) / side);
        for column in 0..=SCREEN.0 / side {
            for row in 0..=SCREEN.1 / side {
                let tile = layer.map.tile((left + column) % 64, (top + row) % 64);
                let theirs = [dump.word(at), dump.word(at + 2)];
                at += 4;
                if tile.map(|tile| [tile.code, tile.attributes]) != Some(theirs) {
                    return Some(format!(
                        "tile {column}, {row} of layer {index}: {tile:04X?}, and {theirs:04X?} in MAME"
                    ));
                }
            }
        }
    }
    None
}

fn differ(ours: &[u16], theirs: &[u16]) -> Option<String> {
    let at = ours.iter().zip(theirs).position(|(ours, theirs)| ours != theirs)?;
    Some(format!(
        "color {} of palette {}: {:04X}, and {:04X} in MAME",
        at % 16,
        at / 16,
        ours[at],
        theirs[at]
    ))
}

/// What the game asks the sound board for, in the memory: where the last one ends, and all of them.
const NEXT_ORDER: usize = 0x6E80;
const ORDERS: usize = 0x5E80;
/// Those that the game asks for between a screen and the next one.
const BY_THE_GAME: [&[u8]; 2] = [&[0x08, 0x88, 0xFF, 7], &[0, 0xCC, 0xFF, 7]];

/// What a screen and that of the original ask for.
#[derive(Default)]
struct Heard {
    before: Vec<[u8; 12]>,
    ours: Vec<(usize, [u8; 12])>,
    theirs: Vec<(usize, [u8; 12])>,
}

impl Heard {
    fn hear(&mut self, step: usize, ours: Vec<Order>, all: &[Dump]) {
        /// What a screen asks for when it is made comes before its first step.
        const BEFORE: u16 = 8;
        if self.ours.is_empty() && self.theirs.is_empty() && step <= 1 {
            let last = all[0].low(NEXT_ORDER);
            self.before = (1..=BEFORE)
                .map(|back| all[0].order(last.wrapping_sub(0x10 * back) & 0xFF0))
                .collect();
        }
        let ours = ours.iter().filter(|one| step > 1 || !self.before.contains(&one.bytes()));
        self.ours.extend(ours.map(|one| (step, one.bytes())));
        let last = all[step].low(NEXT_ORDER);
        let mut next = if step == 0 { last } else { all[step - 1].low(NEXT_ORDER) };
        while next != last {
            let one = all[step].order(next);
            if !BY_THE_GAME.contains(&&one[..4]) {
                self.theirs.push((step, one));
            }
            next = (next + 0x10) & 0xFF0;
        }
    }

    /// Those that only one of them asks for, or not in the same step, more or less.
    fn others(&self) -> String {
        const LATER: usize = 2;
        let mut told = String::new();
        let mut ours = self.ours.clone();
        for (step, theirs) in &self.theirs {
            let is_same =
                |(at, ours): &(usize, [u8; 12])| at.abs_diff(*step) <= LATER && ours == theirs;
            match ours.iter().position(is_same) {
                Some(at) => {
                    ours.remove(at);
                }
                None => told += &format!("\n  missing sound {theirs:02x?} at step {step}"),
            }
        }
        for (step, ours) in ours {
            told += &format!("\n  extra sound {ours:02x?} at step {step}");
        }
        told
    }
}

/// How many steps have been compared, and what they have asked for.
struct Compared(usize, Heard);

impl fmt::Display for Compared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} steps{}", self.0, self.1.others())
    }
}

/// Compares all of a dump.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump made with tools/mame/alpha_screens.lua".into());
    }
    // Without what is shown when nobody plays.
    const PLAYS: u16 = 2;
    const TITLE: u16 = 4;
    let of =
        |state: u16| dump.chunks_exact(RECORD).map(Dump).filter(move |one| one.low(0) == state);
    let mut told = Vec::new();
    // Only the first time: it comes again when nobody plays any more.
    let mut first: Vec<_> = of(TITLE).collect();
    let is_later = |two: &[Dump]| two[1].picture() > two[0].picture() + 0x100;
    first.truncate(first.windows(2).position(is_later).map_or(first.len(), |at| at + 1));
    if !first.is_empty() {
        told.push(format!("title of {}", title(set, &first)?));
    }
    let all: Vec<_> = of(PLAYS).collect();
    let mut opponents = [0; 10];
    for at in 1..all.len() {
        let is_choice = |dump: &Dump| {
            let is_put = dump.low(8) == COMES_IN && dump.byte(0x3F80) != 0;
            dump.low(4) == CHOOSES && (is_put || matches!(dump.low(8), 4 | 6))
        };
        if is_choice(&all[at]) && !is_choice(&all[at - 1]) || at == 1 && is_choice(&all[0]) {
            let from = if at == 1 { 0 } else { at };
            told.push(format!("choice of {}", choose(set, &all[from..])?));
        }
        const QUOTE: [u16; 2] = [8, 2];
        if all[at].state() == QUOTE && all[at - 1].state() != QUOTE {
            told.push(format!("quote of {}", quote(set, &all[at..])?));
        }
        // Its things are there.
        let is_asked = |dump: &Dump| dump.low(4) == ASKS && dump.low(8) == 4;
        if is_asked(&all[at]) && !is_asked(&all[at - 1]) {
            told.push(format!("going on for {}", going_on(set, &all[at - 1..])?));
        }
        let is_over = |dump: &Dump| dump.low(4) == OVER && dump.low(8) != 0;
        if is_over(&all[at]) && !is_over(&all[at - 1]) {
            told.push(format!("over for {}", over(set, &all[at - 1..])?));
        }
        const PROLOGUE: [u16; 2] = [2, 0];
        let is_prologue = |dump: &Dump| dump.state() == PROLOGUE && dump.low(0x14) == 2;
        if is_prologue(&all[at]) && !is_prologue(&all[at - 1]) {
            told.push(format!("prologue of {}", prologue(set, &all[at..])?));
        }
        let is_map = |dump: &Dump| dump.state() == MAP && dump.low(0x14) != 0;
        if is_map(&all[at]) && !is_map(&all[at - 1]) {
            let steps = map(set, &all[at..], &mut opponents)?;
            told.push(format!("map of {steps}"));
        }
        let is_versus = |dump: &Dump| dump.state() == [4, 0] && dump.low(0x14) == 2;
        if is_versus(&all[at]) && !is_versus(&all[at - 1]) {
            told.push(format!("versus of {}", versus(set, &all[at..])?));
        }
    }
    Ok(format!("OK ({})", told.join(", ")))
}

/// The title, from when it is waiting until it is over. The credits that are left are not compared.
fn title(set: &AlphaSet, all: &[Dump]) -> Result<Compared, String> {
    const CREDITS: u16 = 0x20E8;
    let program = &set.program;
    let fail = |step: usize, e: String| format!("picture {}: title, {e}", all[step].picture());
    let mut title = Title::new(program).map_err(|e| fail(0, format!("{e}")))?;
    // Since when it has been there is not known.
    const LASTS: usize = 14 * 4;
    let is_same = |title: &Title| {
        let mut colors = vec![0; COLORS / 2];
        let is_done = title.paint(program, &mut colors).is_ok();
        is_done && differ(&colors, &all[0].colors()).is_none()
    };
    let shown = |title: &Title| {
        let mut next = title.clone();
        next.step(false);
        next
    };
    for _ in 0..LASTS {
        if is_same(&shown(&title)) && !is_same(&title) {
            break;
        }
        title.step(false);
    }
    let mut heard = Heard::default();
    title.take_orders();
    for (step, dump) in all.iter().enumerate() {
        let step_at = |e| fail(step, format!("{e}"));
        let starts = dump.byte(0x60) & !dump.byte(0x61) & 3;
        title.step(starts != 0);
        heard.hear(step, title.take_orders(), all);
        let mut theirs = dump.objects();
        theirs.retain(|one| one.y != CREDITS);
        let mut colors = vec![0; COLORS / 2];
        title.paint(program, &mut colors).map_err(step_at)?;
        let e = differs(&title.list(program).map_err(step_at)?, &theirs)
            .or_else(|| differ(&colors, &dump.colors()))
            .or_else(|| differ_behind(title.backdrop(), 0x100, false, *dump));
        if let Some(e) = e {
            return Err(fail(step, e));
        }
    }
    if title.is_over() {
        Ok(Compared(all.len(), heard))
    } else {
        Err(fail(0, "it does not end".into()))
    }
}

fn quote(set: &AlphaSet, all: &[Dump]) -> Result<Compared, String> {
    let program = &set.program;
    let first = all[0];
    let mut side = first.low(0x13A) as usize - 0x8000;
    // Of two friends, who gave the last blow talks.
    let are_friends = first.low(0x138) == 6;
    if are_friends && side != 0xC00 {
        side = if first.byte(0x144) & 1 == 0 { 0x400 } else { 0x800 };
    }
    let character = Character {
        index: first.byte(side + 0x102),
        style: style(first.byte(side + 0x132)),
        is_bare: false,
    };
    let won = Won {
        character,
        has_kick_colors: first.word(PICTURE + side + 0x128) != 0,
        is_computer: first.byte(side + 0x125) != 0,
        streak: first.byte(side + 0x130),
        asks: first.byte(0xB8) != 0,
        has_beaten_player: first.byte(0x141) != 0,
        is_silent: first.byte(0x163) >> 7 != 0,
        next: are_friends.then(|| style(first.byte(0xD32))),
    };
    let fail = |step: usize, e: String| format!("picture {}: quote, {e}", all[step].picture());
    let error = |step| move |e| fail(step, format!("{e}"));
    // Its look can be any of them, with a number at random that comes before what is known: it starts with one that gives the same.
    let gives_it = |random: &Random| u16::from({ *random }.roll() & 3) == first.low(0x176);
    let mut random = (0..=u16::MAX).map(Random).find(gives_it).unwrap_or_default();
    let mut quote = Quote::new(program, won, &mut 0xFF, &mut random).map_err(error(0))?;
    let mut random = first.random();
    let mut steps = 0;
    let mut stage = 0;
    let mut heard = Heard::default();
    for (step, dump) in all.iter().enumerate().skip(1) {
        if dump.state()[0] != QUOTE_STATE {
            break;
        }
        let step_at = |e| fail(step, format!("{e}"));
        quote.step(program, dump.is_pressed(), &mut random).map_err(step_at)?;
        // What is said about the fight is at random, and the number that it comes from is not known.
        const REMARKS: core::ops::Range<u16> = 0x120..0x130;
        let mut says = quote.take_orders();
        says.retain(|one| !REMARKS.contains(&one.sounds[1]));
        heard.hear(step, says, all);
        steps += 1;
        let theirs = dump.objects();
        // Those of the stage are behind all, or between the two parts of ours.
        let tiles = |all: &[Object]| {
            all.iter().map(|one| usize::from(one.columns() * one.rows())).sum::<usize>()
        };
        if quote.wipe().is_none() {
            let ours = quote.lists(program, 0).map_err(step_at)?;
            stage = tiles(&theirs).saturating_sub(tiles(&ours.concat()));
        }
        let [behind, front] = quote.lists(program, stage).map_err(step_at)?;
        let split = theirs.len().saturating_sub(front.len());
        let (theirs_behind, theirs_front) = theirs.split_at(split);
        if let Some(e) = differs(&front, theirs_front) {
            return Err(fail(step, e));
        }
        if !behind.is_empty() && !theirs_behind.windows(behind.len()).any(|all| all == behind) {
            return Err(fail(step, "the portrait is not the same".into()));
        }
        if quote.is_white() {
            continue;
        }
        let theirs = dump.colors();
        let mut ours = all[step - 1].colors();
        quote.paint(program, &mut ours).map_err(step_at)?;
        if let Some(e) = differ(&ours, &theirs) {
            return Err(fail(step, e));
        }
    }
    Ok(Compared(steps, heard))
}

fn contender(first: Dump, side: usize) -> Contender {
    let index = first.byte(side + 0x102);
    let is_last = matches!(index, 10 | 21 | 30 | 31) && first.byte(side + 0x125) != 0;
    Contender {
        character: Character { index, style: style(first.byte(side + 0x132)), is_bare: false },
        has_kick_colors: first.byte(side + 0x128) & 1 != 0,
        hides_style: is_last || first.byte(side + 0x15E) != 0,
    }
}

fn choose(set: &AlphaSet, all: &[Dump]) -> Result<Compared, String> {
    let program = &set.program;
    let first = all[0];
    let fail = |step: usize, e: String| format!("picture {}: choice, {e}", all[step].picture());
    // Who chooses, and where they start (`$8D` and `$102`), and who was already playing (`$AC`).
    let is_there = |players: usize, side: usize| first.byte(players) >> side & 1 != 0;
    let choosers = [0, 1].map(|side| match (is_there(0x8D, side), is_there(0xAC, side)) {
        (true, _) => Some(Enters::Chooses(first.byte([0x502, 0x902][side]))),
        (_, true) => Some(Enters::Has(contender(first, [0x400, 0x800][side]))),
        _ => None,
    });
    let is_back = first.low(8) == COMES_IN;
    let clock = first.byte(0x81).wrapping_sub(1);
    let backdrop = Backdrop::new(program, false).map_err(|e| fail(0, format!("{e}")))?;
    let mut screen =
        Choose::new(choosers, first.low(0x176) as u8, clock, first.byte(0xEE) != 0, is_back);
    // Only a machine that has been on for some days does it (`$EE`).
    if first.byte(0x168) != 0 && first.byte(0xEE) >= 4 {
        screen.share_style();
    }
    let mut steps = 0;
    let mut heard = Heard::default();
    for (step, dump) in all.iter().enumerate() {
        let step_at = |e| fail(step, format!("{e}"));
        let pads = [0x51A, 0x91A].map(|at| [dump.low(at), dump.low(at + 2)]);
        let mut random = if step == 0 { dump.random() } else { all[step - 1].random() };
        if step == 1 && is_back {
            const WAITS: usize = 0x10;
            for _ in 0..WAITS {
                screen.step(program, pads, &mut random).map_err(step_at)?;
            }
        }
        screen.step(program, pads, &mut random).map_err(step_at)?;
        heard.hear(step, screen.take_orders(), all);
        if screen.is_over() != (dump.low(4) != CHOOSES) {
            return Err(fail(step, "it does not end at the same time".into()));
        }
        if screen.is_over() {
            break;
        }
        steps += 1;
        let ours = screen.list(program).map_err(step_at)?;
        if let Some(e) = differs(&ours, &dump.objects()) {
            return Err(fail(step, e));
        }
        if step == 0 {
            continue;
        }
        if let Some(e) = differ_behind(&backdrop, 0x100, false, *dump).filter(|_| step > 1) {
            return Err(fail(step, e));
        }
        let mut colors = all[step - 1].colors();
        screen.paint(program, &mut colors).map_err(step_at)?;
        if let Some(e) = differ(&colors, &dump.colors()) {
            return Err(fail(step, e));
        }
    }
    Ok(Compared(steps, heard))
}

/// Those of the fight that is behind are not compared.
fn going_on(set: &AlphaSet, all: &[Dump]) -> Result<Compared, String> {
    let (before, all) = all.split_at(1);
    let program = &set.program;
    let first = all[0];
    let winner = contender(first, first.low(0x13A) as usize - 0x8000);
    let fail = |step: usize, e: String| format!("picture {}: going on, {e}", all[step].picture());
    let mut screen = GoingOn::new(program, winner, first.low(0x176) as u8)
        .map_err(|e| fail(0, format!("{e}")))?;
    let mut colors = before[0].colors();
    screen.paint(program, &mut colors).map_err(|e| fail(0, format!("{e}")))?;
    if let Some(e) = differ(&colors, &all[0].colors()) {
        return Err(fail(0, e));
    }
    let mut steps = 0;
    let mut heard = Heard::default();
    for (step, dump) in all.iter().enumerate().skip(1) {
        let step_at = |e| fail(step, format!("{e}"));
        // What is pressed counts a step later. There is a step without a picture while it puts everything there, and at first it says how many are left.
        let before = all[step - 1].low(0xA);
        let times = if dump.low(8) == 4 { before - dump.low(0xA) } else { 1 };
        for _ in 0..times {
            screen.step(program, all[step - 1].is_pressed()).map_err(step_at)?;
        }
        heard.hear(step, screen.take_orders(), all);
        const GOES_ON: u16 = 8;
        if dump.low(8) == GOES_ON {
            break;
        }
        let is_over = dump.byte(0x8E) == 0;
        if screen.is_over() != is_over {
            return Err(fail(step, "it does not end at the same time".into()));
        }
        if is_over {
            break;
        }
        steps += 1;
        let [behind, front] = screen.lists(program).map_err(step_at)?;
        let theirs = dump.objects();
        let (theirs_behind, theirs_front) =
            theirs.split_at(theirs.len().saturating_sub(front.len()));
        if let Some(e) = differs(&front, theirs_front) {
            return Err(fail(step, e));
        }
        if !theirs_behind.windows(behind.len()).any(|all| all == behind) {
            return Err(fail(step, "what is behind is not the same".into()));
        }
    }
    Ok(Compared(steps, heard))
}

fn over(set: &AlphaSet, all: &[Dump]) -> Result<Compared, String> {
    let (before, all) = all.split_at(1);
    let program = &set.program;
    let fail = |step: usize, e: String| format!("picture {}: over, {e}", all[step].picture());
    let mut screen =
        Over::new(program, all[0].low(0x176) as u8).map_err(|e| fail(0, format!("{e}")))?;
    let mut colors = before[0].colors();
    screen.paint(program, &mut colors).map_err(|e| fail(0, format!("{e}")))?;
    if let Some(e) = differ(&colors, &all[0].colors()) {
        return Err(fail(0, e));
    }
    let mut steps = 0;
    let mut heard = Heard::default();
    for (step, dump) in all.iter().enumerate().skip(1) {
        // Those of anybody, from what each player keeps: the others are forgotten when it ends.
        let presses = |at| dump.low(at) & !dump.low(at + 2) & 0x7700 != 0;
        screen.step(presses(0x51A) || presses(0x91A));
        heard.hear(step, screen.take_orders(), all);
        if screen.is_over() != (dump.low(4) != OVER) {
            return Err(fail(step, "it does not end at the same time".into()));
        }
        if screen.is_over() {
            break;
        }
        steps += 1;
        let ours = screen.list(program).map_err(|e| fail(step, format!("{e}")))?;
        let theirs = dump.objects();
        if let Some(e) = differs(&ours, &theirs[theirs.len().saturating_sub(ours.len())..]) {
            return Err(fail(step, e));
        }
    }
    Ok(Compared(steps, heard))
}

fn prologue(set: &AlphaSet, all: &[Dump]) -> Result<Compared, String> {
    let program = &set.program;
    let first = all[0];
    let side = 1 - (first.byte(0xAC) & 1);
    let player = contender(first, [0x400, 0x800][usize::from(side)]);
    let fail = |step: usize, e: String| format!("picture {}: prologue, {e}", all[step].picture());
    // The number is the last one of this step, and says how the portrait comes.
    const PORTRAIT: u16 = 0x0E04;
    let way = (0x3000..0x4000).step_by(0x80).find(|thing| first.low(thing + 2) == PORTRAIT);
    let way = way.map_or(0, |thing| first.byte(thing + 0xA));
    let mut random = (0..=u16::MAX)
        .map(Random)
        .find(|random| {
            let mut next = *random;
            next.roll() & 3 == way && next.0 == first.random().0
        })
        .ok_or_else(|| fail(0, "no random number".into()))?;
    let look = first.low(0x176) as u8;
    let backdrop = Backdrop::new(program, false).map_err(|e| fail(0, format!("{e}")))?;
    let mut prologue = Prologue::new(program, player, side, look, &mut random)
        .map_err(|e| fail(0, format!("{e}")))?;
    let mut steps = 0;
    let mut heard = Heard::default();
    for (step, dump) in all.iter().enumerate().skip(1) {
        let step_at = |e| fail(step, format!("{e}"));
        let starts = dump.byte(0x60) & !dump.byte(0x61) & dump.byte(0xAC) & 3;
        prologue.step(program, dump.is_pressed(), starts != 0).map_err(step_at)?;
        heard.hear(step, prologue.take_orders(), all);
        if prologue.is_over() != (dump.state() != [2, 0]) {
            return Err(fail(step, "it does not end at the same time".into()));
        }
        if prologue.is_over() {
            break;
        }
        steps += 1;
        let ours = prologue.list(program).map_err(step_at)?;
        if let Some(e) = differs(&ours, &dump.objects()) {
            return Err(fail(step, e));
        }
        if let Some(e) = differ_behind(&backdrop, 0x100, false, *dump).filter(|_| step > 1) {
            return Err(fail(step, e));
        }
        let mut colors = all[step - 1].colors();
        prologue.paint(program, &mut colors).map_err(step_at)?;
        if let Some(e) = differ(&colors, &dump.colors()) {
            return Err(fail(step, e));
        }
    }
    Ok(Compared(steps, heard))
}

/// The opponents are out of the memory that there is, but those who have been beaten have had their own map.
fn map(set: &AlphaSet, all: &[Dump], opponents: &mut [u8; 10]) -> Result<Compared, String> {
    let program = &set.program;
    let first = all[0];
    let side = 1 - (first.byte(0xAC) & 1);
    let sides = [0x400, 0x800];
    let beaten = first.low(0x114);
    let are_friends = first.low(0x138) == 6;
    let foe = if are_friends { 0xC00 } else { sides[usize::from(1 - side)] };
    opponents[usize::from(beaten)] = first.byte(foe + 0x102);
    let friend = contender(first, sides[usize::from(1 - side)]);
    // Two together have fewer opponents.
    let opponents = &opponents[..=usize::from(first.low(0x14C))];
    let route = Route {
        player: contender(first, sides[usize::from(side)]),
        friend: are_friends.then_some((friend, side == 1)),
        side,
        look: first.low(0x176) as u8,
        opponents: opponents.to_vec(),
        beaten: beaten as u8,
        stages: [0x100, 0x172].map(|at| (first.low(at) / 2) as u8),
    };
    let fail = |step: usize, e: String| format!("picture {}: map, {e}", all[step].picture());
    let mut last = String::new();
    let backdrop = Backdrop::new(program, true).map_err(|e| fail(0, format!("{e}")))?;
    // Which one it is depends on the number of the picture, which goes on during this step.
    'ways: for way in 0..2 {
        let mut map = Map::new(program, route.clone(), way).map_err(|e| fail(0, format!("{e}")))?;
        let mut steps = 0;
        let mut seen = [(0, false); 2];
        let mut heard = Heard::default();
        for (step, dump) in all.iter().enumerate().skip(1) {
            let step_at = |e| fail(step, format!("{e}"));
            map.step(program, dump.is_pressed()).map_err(step_at)?;
            heard.hear(step, Vec::new(), all);
            if dump.state() != MAP {
                break;
            }
            steps += 1;
            let ours = map.list(program).map_err(step_at)?;
            let mut colors = all[step - 1].colors();
            map.paint(program, &mut colors).map_err(step_at)?;
            // The hardware still has it as it was two steps before.
            let [(height, is_other), last_seen] = seen;
            let behind = (step > 2).then(|| differ_behind(&backdrop, height, is_other, *dump));
            seen = [last_seen, (map.height(), map.is_other())];
            let height = (map.height() as u16 != dump.low(0x214)).then(|| {
                format!("the layer at {:X}, and {:X} in MAME", map.height(), dump.low(0x214))
            });
            let e = differs(&ours, &dump.objects()).or(height).or(behind.flatten());
            if let Some(e) = e.or_else(|| differ(&colors, &dump.colors())) {
                last = format!("{last} / {}", fail(step, e));
                continue 'ways;
            }
        }
        return Ok(Compared(steps, heard));
    }
    Err(last)
}

fn versus(set: &AlphaSet, all: &[Dump]) -> Result<Compared, String> {
    let program = &set.program;
    let first = all[0];
    /// It is set in what they have already talked about when they know that there are guards.
    const KNOWN: u8 = 0x20;
    let is_of_three = first.low(0x138) == 2 && first.byte(0x549) & KNOWN != 0;
    // Two friends are at the side of who plays.
    let friends = (first.low(0x138) == 6).then(|| 1 - usize::from(first.byte(0xAC) & 1));
    let sides = match friends {
        Some(0) => [0x400, 0xC00],
        Some(_) => [0xC00, 0x800],
        None => [0x400, if is_of_three { 0xC00 } else { 0x800 }],
    };
    let contenders = sides.map(|side| contender(first, side));
    let friend = friends.map(|side| (side, contender(first, [0x800, 0x400][side])));
    let fail = |step: usize, e: String| format!("picture {}: versus, {e}", all[step].picture());
    // The way depends on the number of the picture, which goes on during this step: here it is known by one of the portraits, which
    // keeps it.
    const KIND: u16 = 0xE00;
    let is_portrait = |at: &usize| {
        first.byte(*at) == 1 && first.low(at + 2) == KIND && first.low(at + 0x38) >= 0x8400
    };
    let portrait = (0x2000..0x5000).step_by(2).find(is_portrait);
    let way = portrait.map(|at| first.byte(at + 0xA) & 3).ok_or("there is no portrait")?;
    let champion = friends.unwrap_or(usize::from(first.byte(0x130) != 0));
    let look = first.low(0x176) as u8;
    let backdrop = Backdrop::new(program, false).map_err(|e| fail(0, format!("{e}")))?;
    let mut versus = Versus::new(program, contenders, friend, champion, way, look)
        .map_err(|e| fail(0, format!("{e}")))?;
    if first.byte(0x178) != 0 {
        versus.expect_talk();
    }
    let mut steps = 0;
    let mut heard = Heard::default();
    for (step, dump) in all.iter().enumerate().skip(1) {
        let step_at = |e| fail(step, format!("{e}"));
        versus.step(program, dump.is_pressed()).map_err(step_at)?;
        heard.hear(step, versus.take_order().into_iter().collect(), all);
        if dump.state() == [4, 4] {
            steps += uncovers(set, versus, &all[step..]).map_err(|e| fail(step, e))?;
            break;
        }
        if dump.state()[0] != 4 {
            break;
        }
        steps += 1;
        let ours = versus.list(program).map_err(step_at)?;
        if let Some(e) = differs(&ours, &dump.objects()) {
            return Err(fail(step, e));
        }
        if let Some(e) = differ_behind(&backdrop, 0x100, false, *dump).filter(|_| step > 1) {
            return Err(fail(step, e));
        }
        if versus.is_white() {
            continue;
        }
        let mut ours = all[step - 1].colors();
        versus.paint(program, &mut ours).map_err(step_at)?;
        if let Some(e) = differ(&ours, &dump.colors()) {
            return Err(fail(step, e));
        }
    }
    Ok(Compared(steps, heard))
}

/// How the next screen is seen, from a step that has already gone on. What there is behind is not compared.
fn uncovers(set: &AlphaSet, mut versus: Versus, all: &[Dump]) -> Result<usize, String> {
    let mut steps = 0;
    for dump in all {
        // Reading the stage takes so long that there is a step without a picture.
        for _ in 0..[0, 2, 1][steps.min(2)] {
            versus.step(&set.program, dump.is_pressed()).map_err(|e| format!("{e}"))?;
        }
        let Some(wipe) = versus.wipe().filter(|wipe| !wipe.is_over()) else { break };
        let theirs = dump.objects();
        let list = |others| wipe.list(&set.program, others).map_err(|e| format!("{e}"));
        let tiles = |all: &[Object]| {
            all.iter().map(|one| usize::from(one.columns() * one.rows())).sum::<usize>()
        };
        // Which strips there are depends on how much there is behind, which is not known.
        let mut is_same = false;
        for behind in 0..=theirs.len() {
            is_same |= list(tiles(&theirs[..behind]))? == theirs[behind..];
        }
        if !is_same {
            return Err(format!("{steps} steps after, in picture {}", dump.picture()));
        }
        steps += 1;
    }
    Ok(steps)
}

/// Where another state says that somebody chooses, that they are asked whether they go on, and that it is over.
const CHOOSES: u16 = 2;
const COMES_IN: u16 = 2;
const ASKS: u16 = 6;
const OVER: u16 = 8;
/// Where the state says that the map is.
const MAP: [u16; 2] = [2, 2];
/// Where the state says that somebody talks.
const QUOTE_STATE: u16 = 8;

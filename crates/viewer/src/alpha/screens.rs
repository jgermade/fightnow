//! Compares the screens around the fights of *Street Fighter Alpha 3* with those of MAME after every step.

use fightnow_core::{
    alpha::{
        AlphaSet,
        character::{Character, Style},
        fight::Random,
        screens::{Contender, Quote, Versus, Won},
    },
    video::Object,
};

/// What `tools/mame/alpha_screens.lua` writes of each step: the picture, the memory, the list of objects, and the colors.
const PICTURE: usize = 4;
const MEMORY: usize = 0x8000;
const LIST: usize = 0x2000;
const COLORS: usize = 0x1000;
const RECORD: usize = PICTURE + MEMORY + LIST + COLORS;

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

/// Compares all of a dump.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump made with tools/mame/alpha_screens.lua".into());
    }
    let all: Vec<_> = dump.chunks_exact(RECORD).map(Dump).collect();
    let mut told = Vec::new();
    for at in 1..all.len() {
        const QUOTE: [u16; 2] = [8, 2];
        if all[at].state() == QUOTE && all[at - 1].state() != QUOTE {
            told.push(format!("quote of {} steps", quote(set, &all[at..])?));
        }
        // Its things are there.
        let is_versus = |dump: &Dump| dump.state() == [4, 0] && dump.low(0x14) == 2;
        if is_versus(&all[at]) && !is_versus(&all[at - 1]) {
            told.push(format!("versus of {} steps", versus(set, &all[at..])?));
        }
    }
    Ok(format!("OK ({})", told.join(", ")))
}

fn quote(set: &AlphaSet, all: &[Dump]) -> Result<usize, String> {
    let program = &set.program;
    let first = all[0];
    let side = first.low(0x13A) as usize - 0x8000;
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
    };
    let fail = |step: usize, e: String| format!("picture {}: quote, {e}", all[step].picture());
    let error = |step| move |e| fail(step, format!("{e}"));
    let mut random = first.random();
    let mut quote = Quote::new(program, won, &mut 0xFF, &mut random).map_err(error(0))?;
    let mut random = first.random();
    let mut steps = 0;
    let mut stage = 0;
    for (step, dump) in all.iter().enumerate().skip(1) {
        if dump.state()[0] != QUOTE_STATE {
            break;
        }
        let step_at = |e| fail(step, format!("{e}"));
        quote.step(program, dump.is_pressed(), &mut random).map_err(step_at)?;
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
    Ok(steps)
}

fn versus(set: &AlphaSet, all: &[Dump]) -> Result<usize, String> {
    let program = &set.program;
    let first = all[0];
    let contenders = [0x400, 0x800].map(|side| {
        let index = first.byte(side + 0x102);
        let is_last = matches!(index, 10 | 21 | 30 | 31) && first.byte(side + 0x125) != 0;
        Contender {
            character: Character { index, style: style(first.byte(side + 0x132)), is_bare: false },
            has_kick_colors: first.byte(side + 0x128) & 1 != 0,
            hides_style: is_last || first.byte(side + 0x15E) != 0,
        }
    });
    let fail = |step: usize, e: String| format!("picture {}: versus, {e}", all[step].picture());
    // The way depends on the number of the picture, which goes on during this step: here it is known by where a portrait starts.
    const PORTRAIT: usize = 0x3C00;
    let way = match (first.low(PORTRAIT + 0x10), first.low(PORTRAIT + 0x14)) {
        (0xFFC0, _) => 0,
        (0x1C0, _) => 1,
        (_, 0x188) => 2,
        _ => 3,
    };
    let champion = usize::from(first.byte(0x130) != 0);
    let mut versus =
        Versus::new(program, contenders, champion, way).map_err(|e| fail(0, format!("{e}")))?;
    let mut steps = 0;
    for (step, dump) in all.iter().enumerate().skip(1) {
        let step_at = |e| fail(step, format!("{e}"));
        versus.step(program, dump.is_pressed()).map_err(step_at)?;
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
        if versus.is_white() {
            continue;
        }
        let mut ours = all[step - 1].colors();
        versus.paint(program, &mut ours).map_err(step_at)?;
        if let Some(e) = differ(&ours, &dump.colors()) {
            return Err(fail(step, e));
        }
    }
    Ok(steps)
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

/// Where the state says that somebody talks.
const QUOTE_STATE: u16 = 8;

//! Compares the big texts of *Street Fighter Alpha 3*, and what the announcer says, with those of MAME after every step.

use super::scene::Dump;
use fightnow_core::{
    alpha::{
        AlphaSet,
        fight::{Fight, Random},
        score::{Rest, Tally},
        signs::{Call, Count, Cue, End, News, Says, Signs},
    },
    rom::Memory,
};
use std::collections::BTreeMap;

/// Where the signs are, and how big each one is.
const SIGNS: core::ops::Range<usize> = 0x2C00..0x3000;
const SIZE: usize = 0x80;
/// Which of them the original has besides these: what it puts in the bars, and those of the other screens.
const FIRST: u8 = 0;
const SECOND: u8 = 1;
/// Those that count the blows, how good a combo was, and how somebody won.
const BLOWS: u8 = 2;
const PRAISE: u8 = 3;
const VICTORY: u8 = 4;
/// What they share.
const CUE: usize = 0x12C;

fn theirs(dump: &Dump) -> Vec<(u8, [i16; 2], u32)> {
    let mut all = Vec::new();
    for at in SIGNS.step_by(SIZE) {
        let [is_there, _, group, kind] = [0, 1, 2, 3].map(|byte| dump.byte(at + byte));
        if is_there == 0 || group > VICTORY {
            continue;
        }
        // Those that are over are still there for a step.
        if dump.byte(at + 4) >= 4 {
            continue;
        }
        let animation = [0x1C, 0x1E].map(|word| dump.low(at + word) as u16);
        let animation = u32::from(animation[0]) << 16 | u32::from(animation[1]);
        let side = dump.byte(at + 0x3C);
        let number = match group {
            FIRST => kind,
            SECOND => 0x80 | kind,
            BLOWS => 0xA0 | kind,
            _ => (group - PRAISE + 0xB) << 4 | side,
        };
        all.push((number, [dump.low(at + 0x10), dump.low(at + 0x14)], animation));
    }
    all
}

/// The sign of the blows of a player: what it says, its part, the steps left, and the column.
fn blows(dump: &Dump, side: u8) -> Option<(u8, u8, u8, i16)> {
    let is_one =
        |at: &usize| dump.byte(*at) != 0 && dump.byte(at + 2) == BLOWS && dump.byte(at + 3) == side;
    let at = SIGNS.step_by(SIZE).find(is_one)?;
    let [says, part, left] = [6, 7, 0x3A].map(|byte| dump.byte(at + byte));
    Some((says, part, left, dump.low(at + 0x10)))
}

/// What the fight has said of the players, and in which of the last steps, from the last one.
fn news(before: &Dump, after: &Dump) -> (News, [u8; 2]) {
    /// Steps in which a call comes.
    const COMES: u8 = 7;
    // Who is alone against two friends is the third one, at the side that they leave.
    let whose = match after.low(0x138) {
        2 => [0x400, 0xC00],
        6 if after.byte(0xAC) & 1 != 0 => [0x400, 0xC00],
        6 => [0xC00, 0x800],
        _ => [0x400, 0x800],
    };
    let mut news = News {
        counts: whose.map(|at| after.byte(at + 0x329)),
        is_safe: after.byte(0x107) != 0,
        is_covered: after.byte(0x124) != 0,
        ..News::default()
    };
    let mut ago = [0; 2];
    for (side, ago) in ago.iter_mut().enumerate() {
        let Some((says, part, left, _)) = blows(after, side as u8) else { continue };
        let last = blows(before, side as u8);
        let goes_on = last.is_some_and(|one| (one.0, one.1) == (says, part) && one.2 > left);
        let all = [Call::Reversal, Call::Escape, Call::First, Call::Answer, Call::Counter];
        if part == 2 && !goes_on {
            news.calls[side] = all.into_iter().find(|one| one.number() == says);
            *ago = COMES.wrapping_sub(left);
        }
    }
    let victory = |dump: &Dump| {
        let is_one = |at: &usize| dump.byte(*at) != 0 && dump.byte(at + 2) == VICTORY;
        let at = SIGNS.step_by(SIZE).find(is_one)?;
        Some((usize::from(dump.byte(at + 0x3C)), dump.byte(at + 3) & 0x7F))
    };
    if let (None, Some((side, kind))) = (victory(before), victory(after)) {
        news.victories[side] = Some(kind);
    }
    (news, ago)
}

/// Whether the players of a fight have the same said of them.
pub(super) fn compare_calls(before: &Dump, after: &Dump, fight: &Fight) -> Result<(), String> {
    let theirs = news(before, after).0;
    // They are not seen while something hides the stage, nor when they count something else in the same step.
    // After the last blow only some of the steps are in the dump, and one that is not there may have it.
    let is_slow = after.byte(0x11C) != 0;
    if theirs.is_covered || is_slow || blows(after, 0).is_none() {
        return Ok(());
    }
    let ours = &fight.signs.news;
    let at = |what: String| Err(format!("picture {}: {what}", after.picture()));
    if ours.counts != theirs.counts {
        return at(format!("combos of {:?}, and {:?} in MAME", ours.counts, theirs.counts));
    }
    if ours.calls != theirs.calls {
        return at(format!("calls {:?}, and {:?} in MAME", ours.calls, theirs.calls));
    }
    Ok(())
}

/// What counts for who has won, as the players and their points tell it.
fn count(program: &Memory, before: &Dump, after: &Dump) -> Option<Count> {
    const FULL: u16 = 0x90;
    let side = (after.low(0x13A) as u16 as usize).checked_sub(0x8000)?;
    let combo = after.byte(side + 0x115);
    if after.byte(0x15D) != 0 {
        // What it says is only in the sign.
        const TEXT: usize = 0x64;
        const ZERO: u16 = 0x340;
        const NUMBERS: u8 = 0x0E;
        let is_it = |at: &usize| [0, 2, 3].map(|byte| after.byte(at + byte)) == [1, 1, NUMBERS];
        let at = SIGNS.step_by(SIZE).find(is_it)? + TEXT;
        let digit = |place: usize| {
            let digit = (after.low(at + 2 * place) as u16).wrapping_sub(ZERO);
            if digit < 10 { digit } else { 0 }
        };
        let two = |place| (digit(place) << 4 | digit(place + 1)) as u8;
        let kind = if after.byte(0x10D) != 0 { 3 } else { after.byte(side + 0xB4) & 0xF };
        return Some(Count::Rest(Rest {
            time: two(0),
            victory: two(2),
            kind,
            combo: two(4),
            total: (6..10).fold(0, |all, place| all << 4 | digit(place)),
        }));
    }
    if after.byte(0x110) != 0 {
        return Some(Count::Matches { combo, streak: after.byte(side + 0x130) });
    }
    let score = |dump: &Dump, at: usize| {
        let digits = [at, at + 2].map(|half| dump.low(side + half));
        format!("{:04x}{:04x}", digits[0] as u16, digits[1] as u16).parse::<u32>().ok()
    };
    let total = score(after, 0x138)?;
    let points = (score(after, 0x110)? - score(before, 0x110)?) / 100;
    let health = match before.low(side + 0x50) as u16 {
        FULL => 300,
        health => health,
    };
    let is_clean = after.byte(0x120) != 0;
    let bonus = is_clean.then(|| Tally::bonus_of(program, after.byte(0x137)).ok()).flatten();
    let times = (points - u32::from(bonus.unwrap_or(0))) / u32::from(health.max(1));
    let is_last = after.byte(0x105) != 0;
    Some(Count::Points(Tally { health, times: times as u16, bonus, combo, total, is_last }))
}

/// What the game has just started to say, if it has.
fn starts(program: &Memory, before: &Dump, after: &Dump) -> Option<Says> {
    let has = |dump: &Dump, kind| theirs(dump).iter().any(|one| one.0 == kind);
    let is_new = |kind| has(after, kind) && !has(before, kind);
    let is_set = |at| after.byte(at) != 0;
    let is_perfect = is_set(0x161);
    let is_draw = is_set(0x15A);
    if is_new(0) {
        Some(Says::Round(after.low(0x102) as u8))
    } else if is_new(2) {
        Some(Says::Fight)
    } else if is_new(4) {
        count(program, before, after).map(|count| Says::Winner { is_last: is_set(0x105), count })
    } else if is_new(6) {
        Some(Says::End(if is_set(0x10D) {
            End::Time { is_draw, is_perfect }
        } else if is_draw {
            End::Both
        } else {
            End::Beaten { is_perfect }
        }))
    } else {
        None
    }
}

/// Follows the signs of a dump of [`scene`](super::scene).
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    /// Letters that are put together, in the RAM of the game.
    const RAM: u32 = 0xFF_0000;
    /// What the announcer says in a fight.
    const ANNOUNCER: core::ops::Range<u16> = 0x100..0x118;
    let error = |e: fightnow_core::DataError| e.to_string();
    let records = Dump::all(dump)?;
    let mut signs = Signs::default();
    let mut random = Random(0);
    let (mut told, mut objects, mut words) = (0, 0, 0);
    let mut kinds = BTreeMap::new();
    let mut is_started = false;
    for three in records.windows(3) {
        let [before, after, next] = three else { continue };
        // After the match, who won goes on against the computer, and the texts are others.
        if !next.is_same_match(&records[0]) {
            break;
        }
        let says = starts(&set.program, before, after);
        is_started |= says.is_some();
        if matches!(says, Some(Says::Round(_))) {
            signs = Signs::default();
        }
        if !is_started {
            continue;
        }
        if after.byte(CUE) == 5 && signs.cue == Cue::Told && signs.told().any(|one| one.0 == 4) {
            signs.hurry();
        }
        // The dump is made after the signs have moved, and only they have taken a number since the step started.
        if says.is_some() {
            let now = after.low(0xAE) as u16;
            let is_before = |number: &u16| {
                let mut one = Random(*number);
                one.roll();
                one.0 == now
            };
            random.0 = (0..=u16::MAX).find(is_before).unwrap_or_default();
        }
        // Between two rounds there is nothing, and it starts again with the next one.
        if blows(after, 0).is_none() && signs.blows().next().is_some() {
            (signs, is_started) = (Signs::default(), false);
            continue;
        }
        let mut asks = Vec::new();
        // There are no dumps of the steps in which the players do not move.
        let steps = |one: &Dump, other: &Dump| other.byte(0x81).wrapping_sub(one.byte(0x81)).max(1);
        let picture = after.byte(0x80);
        let steps_now = steps(before, after);
        // In the last ones of a match nothing moves.
        let is_still = after.byte(0xB4) == before.byte(0xB4);
        let (heard, ago) = news(before, after);
        // From when it says how it ended, a clock goes back from here.
        const FROM: u8 = 0x98;
        let first = match says {
            Some(Says::End(_)) => (steps_now + after.byte(0x13)).saturating_sub(FROM),
            _ => 0,
        };
        for step in 0..steps_now {
            if let Some(says) = says.filter(|_| step == first) {
                signs.say(&set.program, says).map_err(error)?;
            }
            let left = steps_now - 1 - step;
            if left == 0 && blows(after, 0).is_some() {
                signs.follow_blows(&set.program).map_err(error)?;
            }
            for (side, ago) in ago.iter().enumerate() {
                signs.news.calls[side] = heard.calls[side].filter(|_| *ago == left);
                signs.news.victories[side] = heard.victories[side].filter(|_| step == first);
            }
            signs.news.counts = heard.counts;
            [signs.news.is_safe, signs.news.is_covered] = [heard.is_safe, heard.is_covered];
            signs
                .step(&set.program, &mut random, picture, left != 0 || is_still, &mut asks)
                .map_err(error)?;
        }
        let at = |what: String| Err(format!("picture {}: {what}", after.picture()));
        let mut ours: Vec<_> = signs.told().collect();
        let mut theirs = theirs(after);
        ours.sort_unstable();
        theirs.sort_unstable();
        for (one, other) in ours.iter_mut().zip(&mut theirs) {
            if other.2 > RAM {
                one.2 = other.2;
            }
        }
        // The game shares their places with some that are not done, and so which one sees first that they go away can be another.
        if signs.cue >= Cue::Last {
            for all in [&mut ours, &mut theirs] {
                all.retain(|one| !matches!(one.0, 0x92 | 0x98));
            }
        }
        let mut parts: Vec<_> = signs.blows().collect();
        parts.sort_unstable();
        let theirs_parts = (0..2).filter_map(|side| {
            blows(after, side).map(|(says, part, _, x)| (usize::from(side), says, part, x))
        });
        let theirs_parts: Vec<_> = theirs_parts.collect();
        if parts != theirs_parts {
            return at(format!("the blows say {parts:x?}\n  and in MAME {theirs_parts:x?}"));
        }
        if ours != theirs {
            return at(format!("{ours:x?}\n  and in MAME {theirs:x?}, cue {:?}", signs.cue));
        }
        told += ours.len();
        for one in &ours {
            *kinds.entry(one.0).or_insert(0) += 1;
        }
        let said: Vec<_> = after.asks(before);
        let said = said.iter().map(|one| u16::from_be_bytes([one[2], one[3]]));
        let said: Vec<_> = said.filter(|one| ANNOUNCER.contains(one)).collect();
        let asks: Vec<_> = asks.iter().map(|one| one.sounds[1]).collect();
        // The counter with which the announcer chooses goes with the pictures, and not with the steps.
        if said.len() != asks.len() || said.iter().zip(&asks).any(|(a, b)| a.abs_diff(*b) > 7) {
            return at(format!("the announcer says {asks:x?}, and {said:x?} in MAME"));
        }
        words += said.len();
        // What this step has left is seen in the next dump.
        let list = next.objects();
        if list.is_empty() || steps(after, next) != 1 || signs.cue >= Cue::Last {
            continue;
        }
        for are_behind in [true, false] {
            let own = signs.list(&set.program, are_behind).map_err(error)?;
            for object in own.iter().filter(|one| one.x & 0x3FF < 0x1C0) {
                objects += 1;
                if !list.contains(object) {
                    return at(format!("{object:x?} is not in the list"));
                }
            }
        }
    }
    Ok(format!("OK: {told} signs, {objects} objects and {words} lines: {kinds:x?}"))
}

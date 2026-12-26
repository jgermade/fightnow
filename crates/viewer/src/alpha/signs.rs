//! Compares the big texts of *Street Fighter Alpha 3*, and what the announcer says, with those of MAME after every step.

use super::scene::Dump;
use fightnow_core::alpha::{
    AlphaSet,
    fight::Random,
    signs::{Cue, End, Says, Signs},
};
use std::collections::BTreeMap;

/// Where the signs are, and how big each one is.
const SIGNS: core::ops::Range<usize> = 0x2C00..0x3000;
const SIZE: usize = 0x80;
/// Which of them the original has besides these: what it puts in the bars, the points, and those of the other screens.
const FIRST: u8 = 0;
const SECOND: u8 = 1;
const POINTS: u8 = 0x1E;
/// What they share.
const CUE: usize = 0x12C;

fn theirs(dump: &Dump) -> Vec<(u8, [i16; 2], u32)> {
    let mut all = Vec::new();
    for at in SIGNS.step_by(SIZE) {
        let [is_there, _, group, kind] = [0, 1, 2, 3].map(|byte| dump.byte(at + byte));
        if is_there == 0 || group > SECOND || group == SECOND && kind == POINTS {
            continue;
        }
        // Those that are over are still there for a step.
        if dump.byte(at + 4) >= 4 {
            continue;
        }
        let animation = [0x1C, 0x1E].map(|word| dump.low(at + word) as u16);
        let animation = u32::from(animation[0]) << 16 | u32::from(animation[1]);
        let number = if group == FIRST { kind } else { 0x80 | kind };
        all.push((number, [dump.low(at + 0x10), dump.low(at + 0x14)], animation));
    }
    all
}

/// What the game has just started to say, if it has.
fn starts(before: &Dump, after: &Dump) -> Option<Says> {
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
        Some(Says::Winner { is_last: is_set(0x105) })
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
        if next.byte(0x110) == 0 {
            break;
        }
        let says = starts(before, after);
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
        let mut asks = Vec::new();
        // There are no dumps of the steps in which the players do not move.
        let steps = |one: &Dump, other: &Dump| other.byte(0xB4).wrapping_sub(one.byte(0xB4)).max(1);
        let picture = after.byte(0x80);
        let steps_now = steps(before, after);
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
            signs.step(&set.program, &mut random, picture, left != 0, &mut asks).map_err(error)?;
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

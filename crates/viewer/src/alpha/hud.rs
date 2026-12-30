//! Compares the bars of *Street Fighter Alpha 3* with those of MAME after every step.

use super::scene::Dump;
use fightnow_core::alpha::{
    AlphaSet,
    character::{Character, Style},
    hud::{Around, Hud, Shown},
};

/// Where its parts are, and how big each one is.
const PARTS: core::ops::Range<usize> = 0x5000..0x5E00;
const SIZE: usize = 0x200;
/// How big a player is.
const PLAYER: usize = 0x400;
/// How the original calls some of them.
const HEALTH: u8 = 6;
const GUARDS: u8 = 9;
const METERS: u8 = 5;
const ROUNDS: u8 = 2;

fn part(dump: &Dump, kind: u8) -> Option<usize> {
    PARTS.step_by(SIZE).find(|at| dump.byte(*at) != 0 && dump.byte(at + 2) == kind)
}

/// Whether all of them go on.
fn is_ready(dump: &Dump) -> bool {
    [METERS, ROUNDS, GUARDS, HEALTH]
        .iter()
        .all(|kind| part(dump, *kind).is_some_and(|at| dump.byte(at + 4) == 2))
}

/// The objects of a part (`0x218D8`).
fn objects(dump: &Dump, kind: u8) -> Vec<[u16; 4]> {
    let Some(at) = part(dump, kind) else { return Vec::new() };
    let list = dump.low(at + 0x1E) as u16 as usize - 0x8000;
    let count = dump.low(list + 4) as usize + 1;
    let place = |index| [0, 2, 4, 6].map(|word| dump.low(list + 6 + 8 * index + word) as u16);
    (0..count).map(place).collect()
}

/// What its parts saw of a player. The rest of the memory may have changed later in the same step.
pub(super) fn shown(before: &Dump, dump: &Dump, side: usize) -> Option<Shown> {
    // Two of them at once are in other places.
    let has_pair = side == 1 && dump.low(0x138) == 2;
    let at = |offset| PLAYER * if has_pair { 3 } else { side + 1 } + offset;
    let byte = |offset| dump.byte(at(offset));
    let is_partner = has_pair && byte(0xAB) & 0x80 == 0 && dump.byte(4 * PLAYER + 0xAB) & 0x80 != 0;
    let freezing = if is_partner { 4 * PLAYER } else { at(0) };
    let [health, guards, meters] = [HEALTH, GUARDS, METERS].map(|kind| part(dump, kind));
    let size = byte(0x24C);
    Some(Shown {
        character: Character {
            index: byte(0x102),
            style: match byte(0x132) {
                0 => Style::A,
                1 => Style::V,
                _ => Style::X,
            },
            is_bare: false,
        },
        health: dump.low(health? + [0x28, 0x2C][side]),
        partner: has_pair.then(|| dump.low(4 * PLAYER + 0x50)),
        meter: dump.low(meters? + 0x28 + 2 * side) as u8,
        is_free: byte(0xB9) != 0,
        has_whole_meter: byte(0x123) == 2,
        is_freezing: dump.byte(freezing + 0xAB) & 0x80 != 0,
        strength: dump.byte(freezing + 0x82),
        guard: [0, 1].map(|of| dump.byte(guards.unwrap_or_default() + 0x28 + 2 * side + of)),
        guard_before: byte(0x296),
        has_broken: size < before.byte(at(0x24C)),
        is_lying: dump.byte(guards? + 0x40 + 2 * side) != 0,
        marks: [0, 1].map(|round| byte(0x12A + round)),
        streak: byte(0x130),
        score: None,
        survived: (dump.byte(0x15D) != 0).then(|| dump.low(0x114) as u8),
    })
}

/// The points that the bars show, which are those of who plays against the computer.
fn score(dump: &Dump, side: usize) -> Option<u32> {
    let player = |side: usize| PLAYER * (side + 1);
    let is_computer = |side| dump.byte(player(side) + 0x125) != 0;
    if dump.byte(0x110) != 0 || is_computer(side) || !is_computer(1 - side) {
        return None;
    }
    let [high, low] = [0x110, 0x112].map(|half| dump.low(player(side) + half));
    format!("{high:04x}{low:04x}").parse().ok()
}

/// What the bars show of them.
fn points(dump: &Dump, side: usize) -> Option<u32> {
    const FIRST: usize = 28;
    const COUNT: usize = 7;
    const DIGITS: core::ops::Range<u16> = 0x28E8..0x28F2;
    let list = objects(dump, ROUNDS);
    let digits = list.iter().skip(FIRST + COUNT * side).take(COUNT).map(|one| one[0]);
    let digits =
        digits.filter(|tile| DIGITS.contains(tile)).map(|tile| u32::from(tile - DIGITS.start));
    digits.fold(None, |all, one| Some(all.unwrap_or(0) * 10 + one))
}

/// How many steps the meters have counted for their colors.
fn paces(dump: &Dump) -> u8 {
    const EVERY: u8 = 4;
    let at = part(dump, METERS).unwrap_or_default();
    let [left, number] = [0x3A, 0x3B].map(|of| dump.byte(at + of));
    (EVERY * number).wrapping_sub(left)
}

/// Follows the bars of a dump of whole matches, as for the [signs](super::signs).
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    let records = Dump::all(dump)?;
    let mut hud: Option<Hud> = None;
    let (mut steps, mut rounds) = (0, 0);
    for two in records.windows(2) {
        let [before, after] = two else { continue };
        if !after.is_same_match(&records[0]) {
            break;
        }
        if !is_ready(after) {
            hud = None;
            continue;
        }
        let is_new = hud.is_none();
        if is_new {
            // The first part of a round has to be there.
            if is_ready(before) {
                continue;
            }
            rounds += 1;
        }
        let hud = hud.get_or_insert_default();
        let players = [0, 1].map(|side| shown(before, after, side));
        let [Some(first), Some(second)] = players else { continue };
        // There are no dumps of the steps in which the players do not move, and there are two in some of the pictures.
        let passed = |at| after.byte(at).wrapping_sub(before.byte(at));
        // The first one makes them, and they may have moved too.
        let missing =
            if is_new { 1 + paces(after) } else { paces(after).wrapping_sub(paces(before)) & 0x1F };
        let twice = if is_new { 0 } else { missing.saturating_sub(passed(0xB4)) };
        let pictures = passed(0x80);
        let mut result = Ok(());
        let start = hud.clone();
        // It is not known which of the steps that are not in the dump is the one that is in the same picture as the next.
        let choices = 0..if twice == 0 { 1 } else { missing };
        // Neither is it known whether the points were added before the bars moved, as those of a blow, or after, as those of a sign.
        // If there were both, what they show has to be between them.
        let scores = [0, 1].map(|side| [score(before, side), score(after, side)]);
        let told = [0, 1].map(|side| {
            let told = points(after, side)?;
            (scores[side][0]? <= told && told <= scores[side][1]?).then_some(told)
        });
        let scores = [0, 1].map(|one| scores.map(|scores| scores[one])).into_iter().chain([told]);
        for (again, scores) in choices.flat_map(|again| scores.clone().map(move |one| (again, one)))
        {
            *hud = start.clone();
            let mut players = [first, second];
            for (side, player) in players.iter_mut().enumerate() {
                player.score = scores[side];
            }
            for step in 0..missing {
                let step = step - u8::from(twice != 0 && step > again);
                let around = Around {
                    steps: before.byte(0xB4).wrapping_add(step),
                    pictures: before.byte(0x80).wrapping_add(step.min(pictures)),
                    time: before.byte(0x109),
                    breaking: before.byte(0x170),
                };
                hud.step(&set.program, &players, around).map_err(|e| e.to_string())?;
            }
            // Some of them are elsewhere before they move.
            result = if is_new { Ok(()) } else { compare(hud, after) };
            if result.is_ok() {
                break;
            }
        }
        result.map_err(|what| format!("{what}; {first:x?} {second:x?}"))?;
        steps += 1;
    }
    Ok(format!("OK: {steps} steps in {rounds} rounds"))
}

/// What the bars of a fight saw has to be what those of the game did.
pub(super) fn compare_seen(before: &Dump, after: &Dump, hud: &Hud) -> Result<(), String> {
    for (side, ours) in hud.seen.iter().flatten().enumerate() {
        let Some(theirs) = shown(before, after, side) else { continue };
        // Nobody follows what comes from the rounds before, and a guard also gets smaller when it breaks.
        let has_new = [0, 1].map(|round| before.byte(0x400 * (side + 1) + 0x12A + round));
        let is_new = has_new != theirs.marks;
        // The script lends a whole meter when a special move starts, before the bars look at it.
        let meter = PLAYER * (side + 1) + 0x11E;
        let is_lent = after.byte(PLAYER * (side + 1) + 6) == 0xE
            && [before, after].map(|one| one.low(meter) == 0x90) == [false, true];
        let theirs = Shown {
            marks: if is_new { theirs.marks } else { ours.marks },
            streak: ours.streak,
            score: ours.score,
            survived: ours.survived,
            has_broken: ours.has_broken,
            guard_before: if theirs.guard_before == 0 {
                ours.guard_before
            } else {
                theirs.guard_before
            },
            character: ours.character,
            health: if ours.partner.is_some() { ours.health } else { theirs.health },
            partner: ours.partner,
            // The bar of a whole meter writes there that it is full.
            meter: if ours.is_freezing || is_lent { ours.meter } else { theirs.meter },
            ..theirs
        };
        if *ours != theirs {
            return Err(format!(
                "picture {}: the bars see {ours:x?}, and {theirs:x?} in MAME",
                after.picture()
            ));
        }
    }
    Ok(())
}

/// The objects and the colors have to be the same.
fn compare(hud: &Hud, after: &Dump) -> Result<(), String> {
    let picture = after.picture();
    for (kind, ours) in hud.parts() {
        let theirs = objects(after, kind);
        if ours != theirs {
            let differ = ours.iter().zip(&theirs).enumerate().filter(|(_, (a, b))| a != b);
            let differ: Vec<_> = differ.take(4).collect();
            let counts = [ours.len(), theirs.len()];
            return Err(format!("picture {picture}, part {kind}: {differ:x?} of {counts:?}"));
        }
    }
    let (from, ours) = hud.colors().unwrap_or_default();
    for (palette, ours) in (from..).zip(ours) {
        let theirs = after.palette(palette);
        let is_same = |(a, b): (&u16, &u16)| (a ^ b) & 0xFFF == 0;
        if !ours.iter().zip(&theirs).all(is_same) {
            return Err(format!(
                "picture {picture}: the palette {palette} is {ours:x?}, and {theirs:x?} in MAME"
            ));
        }
    }
    Ok(())
}

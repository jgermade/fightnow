//! Compares what each step of a fight of *Street Fighter Alpha 3* asks the sound board for, and how many things are seen for a while,
//! with the original. It takes much less than all of its memory, so there can be many of these dumps.

use super::{NAMES, steps};
use fightnow_core::alpha::{AlphaSet, fight::Fight};
use std::collections::BTreeMap;

/// What `tools/mame/alpha_steps.lua` writes with `FN_ASKS` after what there is for each step: how many sounds, up to
/// 8 of them, and the places of what is seen for a while.
const RECORD: usize = steps::RECORD + 2 + SOUNDS * SOUND + PLACES * PLACE;
const SOUNDS: usize = 8;
const SOUND: usize = 12;
const PLACES: usize = 32;
const PLACE: usize = 8;
const SIGN: u8 = 6;
/// What the announcer says in the fight.
const ANNOUNCER: core::ops::RangeInclusive<u16> = 0x104..=0x117;

#[derive(Clone, Copy)]
struct Asks<'a>(&'a [u8]);

impl<'a> Asks<'a> {
    fn sounds(self) -> impl Iterator<Item = &'a [u8]> {
        let count = usize::from(self.0[steps::RECORD + 1]);
        self.0[steps::RECORD + 2..].chunks_exact(SOUND).take(count)
    }

    /// Which thing there is in each place, if any. The signs of the end are among them there, and here they are not.
    fn places(self) -> impl Iterator<Item = Option<u16>> + 'a {
        self.0[steps::RECORD + 2 + SOUNDS * SOUND..].chunks_exact(PLACE).map(|one| {
            (one[..2] != [0, 0] && one[2] != SIGN).then(|| u16::from_be_bytes([one[2], one[3]]))
        })
    }

    /// Which things are seen, and their columns and rows.
    fn whereabouts(self) -> impl Iterator<Item = (u16, [i16; 2])> + 'a {
        self.0[steps::RECORD + 2 + SOUNDS * SOUND..].chunks_exact(PLACE).filter_map(|one| {
            let word = |at: usize| u16::from_be_bytes([one[at], one[at + 1]]);
            (one[1] != 0 && one[2] != SIGN)
                .then(|| (word(2), [word(4), word(6)].map(|at| at as i16)))
        })
    }

    /// Whether there is something in each place, also a sign.
    fn all_places(self) -> impl DoubleEndedIterator<Item = bool> + ExactSizeIterator + 'a {
        self.0[steps::RECORD + 2 + SOUNDS * SOUND..]
            .chunks_exact(PLACE)
            .map(|one| one[..2] != [0, 0])
    }

    /// Who is there, their special move and what they do.
    fn doing(self, side: usize) -> String {
        let at = 4 + 0x400 * (side + 1);
        let who = self.0[at + 0x102];
        let name = NAMES.get(usize::from(who)).copied().unwrap_or_default();
        format!("{name} {who} #{:x} {:02x?}", self.0[at + 0xAA], &self.0[at + 4..at + 8])
    }
}

/// The places for what is seen for a while, as they were free before the fight: the last one is taken first, and one that is left
/// goes back to the end. What there was before the dump has left them in any order, and what is in a later place than who makes
/// it starts in the same step. Each place is used for the first time after all of those that were over it, which tells the order.
fn first_places(records: &[Asks<'_>]) -> Vec<u8> {
    let mut order: Vec<u8> = Vec::new();
    for one in records {
        // When there is more than one in a step, they are usually images, which go from the last place to the first one.
        for (place, _) in one.all_places().enumerate().filter(|(_, is_taken)| *is_taken).rev() {
            if !order.contains(&(place as u8)) {
                order.push(place as u8);
            }
        }
    }
    let rest: Vec<u8> = (0..PLACES as u8).rev().filter(|place| !order.contains(place)).collect();
    order.extend(rest);
    order.reverse();
    order
}

/// What is in a dump before its first step: the places that are free, from the next one, and the fractions that are left in each one.
/// Older dumps do not have it.
const START: usize = PLACES + 6 * PLACES;

fn start(bytes: &[u8]) -> (Vec<u8>, [[i32; 3]; PLACES]) {
    let (free, left) = bytes.split_at(PLACES);
    let free = free.iter().copied().take_while(|place| *place != 0xFF).collect::<Vec<_>>();
    let half = |at: usize| i32::from(u16::from_be_bytes([left[at], left[at + 1]]));
    let left = core::array::from_fn(|place| [0, 2, 4].map(|at| half(6 * place + at)));
    (free.into_iter().rev().collect(), left)
}

/// Follows the fight of a dump, and tells what differs.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    let (known, dump) = dump.split_at(if dump.len() % RECORD == START { START } else { 0 });
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump made with FN_ASKS and tools/mame/alpha_steps.lua".into());
    }
    let records: Vec<_> = dump.chunks_exact(RECORD).map(Asks).collect();
    let parts: Vec<u8> = records.iter().flat_map(|one| &one.0[..steps::RECORD]).copied().collect();
    let mut same = 0;
    let mut others: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut more = None;
    let mut away: BTreeMap<u16, (usize, usize, [i16; 2])> = BTreeMap::new();
    // The dump is made when the signs have already done the next step, so what the announcer says is there before.
    let mut announced: Vec<([u8; SOUND], String)> = Vec::new();
    let mut order = Some(if known.is_empty() {
        (first_places(&records), [[0; 3]; PLACES])
    } else {
        start(known)
    });
    let mut look = |index: usize, fight: &mut Fight| {
        if let Some((free, left)) = order.take()
            && fight.effects.count() == 0
        {
            fight.effects.follow_on(free, left);
        }
        let [before, seen] = [records[index - 1], records[index]];
        let who = format!("{} | {}", seen.doing(0), seen.doing(1));
        let mut ours: Vec<_> = fight.sounds.iter().map(|one| one.bytes()).collect();
        for (theirs, who) in announced.drain(..) {
            match ours.iter().position(|one| *one == theirs) {
                Some(at) => {
                    ours.remove(at);
                    same += 1;
                }
                None => {
                    let what = format!("missing sound {:02x?}: {who}", &theirs[2..]);
                    others.entry(what).or_insert((0, index - 1)).0 += 1;
                }
            }
        }
        let mut add = |what: String| {
            others.entry(format!("{what}: {who}")).or_insert((0, index)).0 += 1;
        };
        for theirs in seen.sounds() {
            // They may move a bit more in the same step after it has sounded.
            const PAN: usize = 6;
            let is_same = |one: &[u8; SOUND]| {
                one[PAN].abs_diff(theirs[PAN]) <= 1
                    && one[..PAN] == theirs[..PAN]
                    && one[PAN + 1..] == theirs[PAN + 1..]
            };
            match ours.iter().position(is_same) {
                Some(at) => {
                    ours.remove(at);
                    same += 1;
                }
                None if ANNOUNCER.contains(&u16::from_be_bytes([theirs[2], theirs[3]])) => {
                    announced.extend(theirs.try_into().ok().map(|one| (one, who.clone())));
                }
                None => add(format!("missing sound {:02x?}", &theirs[2..])),
            }
        }
        for one in ours {
            add(format!("extra sound {:02x?}", &one[2..]));
        }
        // The fractions that the places had before the dump are not known, unless it says it, so they can be one point away.
        let mut ours: Vec<_> = fight.effects.whereabouts().collect();
        let mut theirs: Vec<_> = seen.whereabouts().collect();
        for most in 0..=1 {
            theirs.retain(|(_, at)| {
                let is_near = |one: &[i16; 2]| (0..2).all(|i| one[i].abs_diff(at[i]) <= most);
                let place = ours.iter().position(is_near);
                place.map(|place| ours.swap_remove(place)).is_none()
            });
        }
        for (kind, at) in theirs {
            away.entry(kind).or_insert((0, index, at)).0 += 1;
        }
        // They may be in other places, so only how many there are is compared.
        let taken = fight.effects.count() as i32;
        let now = seen.places().flatten().count() as i32 - taken;
        let was = more.replace(now).unwrap_or(now);
        if now > was && now > 0 {
            let new: Vec<_> = before
                .places()
                .zip(seen.places())
                .filter(|(before, seen)| before != seen)
                .filter_map(|(_, seen)| seen)
                .collect();
            add(format!("missing {} of {new:04x?}", now - was));
        } else if now < was && now < 0 {
            add(format!("extra {}", was - now));
        }
        Ok(())
    };
    let result = steps::follow(set, &parts, &mut look);
    let told: String = others
        .iter()
        .map(|(what, (times, step))| format!("\n  {times} {what}, from step {step}"))
        .collect();
    let far: String = away
        .iter()
        .map(|(kind, (times, step, at))| {
            format!("\n  {times} away {kind:04x} at {at:x?}, from step {step}")
        })
        .collect();
    let told = told + &far;
    let result = result.unwrap_or_else(|e| format!("stops: {}", e.replace('\n', ";")));
    Ok(format!("{result}, and {same} sounds, and {} others:{told}", others.len()))
}

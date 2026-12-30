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

    /// Who is there, their special move and what they do.
    fn doing(self, side: usize) -> String {
        let at = 4 + 0x400 * (side + 1);
        let who = self.0[at + 0x102];
        let name = NAMES.get(usize::from(who)).copied().unwrap_or_default();
        format!("{name} {who} #{:x} {:02x?}", self.0[at + 0xAA], &self.0[at + 4..at + 8])
    }
}

/// Follows the fight of a dump, and tells what differs.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump made with FN_ASKS and tools/mame/alpha_steps.lua".into());
    }
    let records: Vec<_> = dump.chunks_exact(RECORD).map(Asks).collect();
    let parts: Vec<u8> = records.iter().flat_map(|one| &one.0[..steps::RECORD]).copied().collect();
    let mut same = 0;
    let mut others: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut more = None;
    // The dump is made when the signs have already done the next step, so what the announcer says is there before.
    let mut announced: Vec<([u8; SOUND], String)> = Vec::new();
    let mut look = |index: usize, fight: &mut Fight| {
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
    let result = result.unwrap_or_else(|e| format!("stops: {}", e.replace('\n', ";")));
    Ok(format!("{result}, and {same} sounds, and {} others:{told}", others.len()))
}

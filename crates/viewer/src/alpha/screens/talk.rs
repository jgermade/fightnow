//! Compares what is said before and after some fights with MAME, and how the players come in then.

use super::{COLORS, Dump, RECORD, differ, differs, style};
use fightnow_core::{
    alpha::{
        AlphaSet,
        character::Character,
        fight::{Controls, Fight, Random},
        screens::{Contender, Moment, Talk},
    },
    video::Object,
};

const PLAYERS: [usize; 2] = [0x400, 0x800];
/// The same with *Juni* and *Juli* at once.
const THREE: [usize; 3] = [0x400, 0xC00, 0x1000];

fn places(is_of_three: bool) -> &'static [usize] {
    if is_of_three { &THREE } else { &PLAYERS }
}

/// They talk, which with those two does not wait for anybody.
fn talks(dump: Dump) -> bool {
    dump.low(0x10)
        == if dump.low(0x138) == 2 && dump.low(0xC) == BEFORE { TALKS - 2 } else { TALKS }
}
/// Parts of the fight: before the first round, and after the last one.
const BEFORE: u16 = 2;
const AFTER: u16 = 0xC;
/// The step in which they start to talk, within those of each part.
const TALKS: u16 = 4;

fn character(dump: Dump, at: usize) -> Character {
    Character { index: dump.byte(at + 0x102), style: style(dump.byte(at + 0x132)), is_bare: false }
}

fn moment(dump: Dump) -> Option<Moment> {
    Some(match (dump.byte(0x13F), dump.low(0xC)) {
        (2 | 4, BEFORE) => Moment::Guard,
        (8, BEFORE) => Moment::Fifth,
        (8, _) => Moment::AfterFifth,
        (0xA, BEFORE) => Moment::Ninth,
        (0xA, _) => Moment::AfterNinth,
        (0xC, BEFORE) => Moment::Last,
        _ => return None,
    })
}

/// Compares all of a dump.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump made with tools/mame/alpha_screens.lua".into());
    }
    const FIGHT: u16 = 6;
    let all: Vec<_> =
        dump.chunks_exact(RECORD).map(Dump).filter(|one| one.low(8) == FIGHT).collect();
    let mut told = vec![intros(set, &all)?];
    for at in 1..all.len() {
        let starts = |one: Dump| [BEFORE, AFTER].contains(&one.low(0xC)) && talks(one);
        let is_new = |one: Dump| starts(one) && one.low(0x14) != 0;
        if is_new(all[at]) && !is_new(all[at - 1]) {
            told.push(talk(set, &all[at..])?);
        }
    }
    Ok(format!("OK ({})", told.join(", ")))
}

fn talk(set: &AlphaSet, all: &[Dump]) -> Result<String, String> {
    let program = &set.program;
    let first = all[0];
    let fail = |step: usize, e: String| {
        format!("picture {}, step {step} of the talk: {e}", all[step].picture())
    };
    let all_places = places(first.low(0x138) == 2);
    let contenders = [all_places[0], all_places[1]].map(|at| Contender {
        character: character(first, at),
        has_kick_colors: first.low(at + 0x128) != 0,
        hides_style: false,
    });
    let computer = usize::from(first.byte(all_places[1] + 0x125) != 0);
    let Some(moment) = moment(first) else { return Err(fail(0, "of an unknown kind".into())) };
    let made =
        Talk::new(program, moment, contenders, computer).map_err(|e| fail(0, e.to_string()))?;
    let Some(mut talk) = made else { return Err(fail(0, "they do not talk here".into())) };
    for (step, dump) in all.iter().enumerate().skip(1) {
        let step_at = |e| fail(step, format!("{e}"));
        let is_over = !talks(*dump);
        talk.step(program, dump.is_pressed(), false).map_err(step_at)?;
        if is_over != talk.is_over() {
            return Err(fail(step, "it does not end at the same time".into()));
        }
        if is_over {
            return Ok(format!("{moment:?} of {step} steps"));
        }
        let [behind, front] = talk.lists(program, 0).map_err(step_at)?;
        let theirs = dump.objects();
        // Nothing of one of them is over the other one, and either can go first.
        let is_within = |all: &Vec<Object>| all.iter().all(|one| theirs.contains(one));
        if let Some(ours) = [&behind, &front].into_iter().find(|all| !is_within(all)) {
            // Where most of it is the same.
            let alike = |all: &&[Object]| ours.iter().zip(*all).filter(|(a, b)| a == b).count();
            let near = theirs.windows(ours.len()).max_by_key(alike).unwrap_or_default();
            let why = differs(ours, near).unwrap_or_default();
            return Err(fail(step, why));
        }
        const TOLD: std::ops::Range<usize> = 7 * 16..0xF * 16;
        let theirs = dump.colors();
        let mut colors = theirs.clone();
        colors.resize(COLORS / 2, 0);
        talk.paint(program, &mut colors).map_err(step_at)?;
        if talk.is_all_seen()
            && let Some(e) = differ(&colors[TOLD], &theirs[TOLD])
        {
            return Err(fail(step, e));
        }
    }
    Err(fail(all.len() - 1, "it does not end".into()))
}

fn long_at(dump: Dump, at: usize) -> u32 {
    u32::from(dump.low(at)) << 16 | u32::from(dump.low(at + 2))
}

/// Where who comes with them is, with what is seen of them and how it is turned.
type Friend = ([i32; 2], u32, [bool; 2]);

fn friends_of(fight: &Fight) -> Vec<Friend> {
    let whole = |place: [i32; 2]| place.map(|at| at >> 16);
    fight.effects.friends().map(|(place, frame, turns)| (whole(place), frame, turns)).collect()
}

fn friends_in(dump: Dump) -> Vec<Friend> {
    (0x1000..0x7000)
        .step_by(0x80)
        .filter(|at| dump.byte(*at) == 1 && dump.low(at + 2) >> 8 == 0x42)
        .filter(|at| dump.byte(at + 4) == 2)
        .map(|at| {
            let turns = dump.byte(at + 0xB);
            let place = [0x10, 0x14].map(|field| long_at(dump, at + field) as i32 >> 16);
            (place, long_at(dump, at + 0x1C), [turns & 1 != 0, turns & 2 != 0])
        })
        .collect()
}

/// Follows both players until the round starts.
fn intros(set: &AlphaSet, all: &[Dump]) -> Result<String, String> {
    const COMES_IN: u16 = 0x20E;
    let program = &set.program;
    let error = |e: fightnow_core::DataError| e.to_string();
    let is_of_three = all.iter().any(|one| one.low(0x138) == 2);
    let places = places(is_of_three);
    let has_come = |one: &Dump| places.iter().all(|at| one.low(at + 4) == COMES_IN);
    let Some(start) = all.iter().position(has_come).and_then(|at| at.checked_sub(1)) else {
        return Err("they do not come in".into());
    };
    let first = all[start + 1];
    let mut fight = Fight::new(program, [places[0], places[1]].map(|at| character(first, at)))
        .map_err(error)?;
    if let Some(at) = places.get(2) {
        fight.join(program, 0, character(first, *at)).map_err(error)?;
    }
    for (player, at) in fight.players.all_mut().zip(places) {
        if first.byte(at + 0x125) != 0 {
            player.play_alone(Some(fightnow_core::alpha::fight::Computer::new(0)));
        }
        player.has_kick_colors = first.low(at + 0x128) != 0;
    }
    fight.open(program, 0).map_err(error)?;
    let will_talk = all.iter().any(|one| one.low(0xC) == BEFORE && talks(*one));
    if will_talk {
        fight.wait_to_talk(program).map_err(error)?;
    }
    let mut met = None;
    for step in 1..all.len() - start {
        let [before, after] = [step - 1, step].map(|step| all[start + step]);
        let is_alone = fight.effects.friends().next().is_none();
        if after.low(0xC) != BEFORE && !fight.is_coming_in() && is_alone {
            return Ok(format!("{step} steps until the round, and {met:?} until they talk"));
        }
        fight.random = Random(before.low(0xAE));
        if step == 1 {
            // Other things take numbers at random before they do: any that gives the same is right.
            let mut before = fight.clone();
            let is_same = |number: &u16| {
                before.clone_from(&fight);
                before.random = Random(*number);
                before.step(program, [Controls::default(); 2]).is_ok()
                    && places.iter().zip(before.players.all()).all(|(at, player)| {
                        let ours =
                            [player.x as u32, player.y as u32, player.animation.frame.address];
                        ours == [0x10, 0x14, 0x1C].map(|field| long_at(after, at + field))
                    })
                    && friends_of(&before) == friends_in(after)
            };
            if let Some(number) = (0..=0xFFF).find(is_same) {
                fight.random = Random(number);
            }
        }
        fight.view.pictures = before.byte(0x80);
        fight.view.steps = before.byte(0x81);
        if after.low(0xC) != BEFORE {
            fight.end_talk();
        }
        let can_talk = fight.can_talk();
        fight.step(program, [Controls::default(); 2]).map_err(error)?;
        let fail = |e: String| Err(format!("picture {}, step {step}: {e}", after.picture()));
        for (side, (player, at)) in fight.players.all().zip(places).enumerate() {
            let ours = [player.x as u32, player.y as u32, player.animation.frame.address];
            let theirs = [0x10, 0x14, 0x1C].map(|field| long_at(after, at + field));
            if ours != theirs {
                let state = [4, 5, 6, 7].map(|field| after.byte(at + field));
                return fail(format!(
                    "player {side} is at {ours:X?}, and at {theirs:X?} in MAME, in {state:X?}"
                ));
            }
        }
        let ours = friends_of(&fight);
        let theirs = friends_in(after);
        if ours != theirs {
            return fail(format!(
                "who comes with them is at {ours:X?}, and at {theirs:X?} in MAME"
            ));
        }
        let talks = after.low(0x10) >= TALKS || after.low(0xC) != BEFORE;
        // These come in after the talk.
        if will_talk && !is_of_three && met.is_none() && talks != can_talk {
            return fail(format!("they can talk: {}, and {talks} in MAME", can_talk));
        }
        if talks {
            met = met.or(Some(step));
        }
    }
    Err("the round does not start".into())
}

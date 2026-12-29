//! Compares the logos of *Street Fighter Alpha 3*, and what comes before its title, with those of MAME.

use super::{COLORS, Dump, NEXT_ORDER, RECORD, differ, differ_seen, differs};
use fightnow_core::alpha::{
    AlphaSet,
    screens::{Logo, Opening, Tale, Whose},
};

/// Compares all of a dump.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump made with tools/mame/alpha_screens.lua".into());
    }
    let all: Vec<_> = dump.chunks_exact(RECORD).map(Dump).collect();
    let whose = match all[0].low(0) {
        8 => Whose::Sound,
        12 => Whose::Makers,
        16 => return check_opening(set, &all),
        _ => return Err("nothing like that comes before the title".into()),
    };
    // While it comes there is a light in each picture.
    const FIRST: u16 = 1;
    let from = all.iter().position(|one| one.colors()[0] >> 12 == FIRST);
    let all = &all[from.ok_or("it is not seen")?..];
    let told = |e| format!("{e}");
    let mut logo = Logo::new(&set.program, whose).map_err(told)?;
    let mut colors = vec![0; COLORS / 2];
    for (at, dump) in all.iter().enumerate() {
        let fail = |e: String| format!("picture {}: step {at}, {e}", dump.picture());
        logo.step();
        logo.paint(&set.program, &mut colors).map_err(|e| fail(told(e)))?;
        let layers = logo.backdrop().seen(0x100, false);
        let what = differ(&colors, &dump.colors());
        // The registers change later.
        let seen = || differ_seen(&layers, logo.backdrop().order, *dump).filter(|_| at > 1);
        if let Some(what) = what.or_else(seen) {
            return Err(fail(what));
        }
    }
    Ok(format!("OK: {} pictures", all.len()))
}

/// Compares every step of what comes before the title. The original does not take any in some pictures.
fn check_opening(set: &AlphaSet, all: &[Dump]) -> Result<String, String> {
    const STEP: usize = 6;
    // Before the first step there are others that only get it ready.
    let first = all.iter().position(|one| one.low(STEP) == 1);
    let all = &all[first.filter(|at| *at > 0).ok_or("it does not start")? - 1..];
    /// Without the scenes it is far shorter.
    const SHORT: usize = 1000;
    if all.len() > SHORT {
        return check_tale(set, all, Tale::Whole);
    }
    check_tale(set, all, Tale::Paths).or_else(|paths| {
        check_tale(set, all, Tale::Columns).map_err(|columns| format!("{paths}; {columns}"))
    })
}

fn check_tale(set: &AlphaSet, all: &[Dump], tale: Tale) -> Result<String, String> {
    const BEAT: usize = 0xB;
    const BLACK: u16 = 0xF000;
    let program = &set.program;
    let told = |e| format!("{e}");
    let mut opening = Opening::new(tale, all[0].random());
    let mut steps = 0;
    let mut needs = 1;
    for pair in all.windows(2) {
        let [before, dump] = [pair[0], pair[1]];
        let steps_before = opening.progress().0;
        let mut pictures = 0;
        while opening.progress().0 == steps_before {
            opening.set_luck(before.random(), dump.byte(0x81).wrapping_sub(1));
            opening.step(program).map_err(told)?;
            pictures += 1;
        }
        steps += 1;
        let (step, beat) = opening.progress();
        let fail = |e: String| format!("picture {}: step {step}, beat {beat}, {e}", dump.picture());
        // What a step needs is in its own record there, and before the next step here.
        let theirs = core::mem::replace(&mut needs, dump.picture().wrapping_sub(before.picture()));
        if theirs != pictures && steps > 2 {
            return Err(fail(format!("after {pictures} pictures, and {theirs} in MAME")));
        }
        if u16::from(dump.byte(BEAT)) != u16::from(beat) {
            return Err(fail(format!("and beat {} in MAME", dump.byte(BEAT))));
        }
        let [ours, theirs] = [opening.random(), dump.random()].map(|one| one.0);
        if ours != theirs {
            return Err(fail(format!("the random number is {ours:04X}, and {theirs:04X} in MAME")));
        }
        // They also ask for how loud all of it is.
        const LOUD: [u8; 4] = [0, 0, 0, 0xA0];
        let ours: Vec<_> = opening.take_orders().iter().map(|one| one.bytes()).collect();
        let mut theirs = Vec::new();
        let mut at = before.low(NEXT_ORDER);
        while at != dump.low(NEXT_ORDER) {
            theirs.push(dump.order(at));
            at = (at + 0x10) & 0xFF0;
        }
        theirs.retain(|one| one[..4] != LOUD);
        if ours != theirs {
            return Err(fail(format!("it asks for the sounds {ours:X?}, and {theirs:X?} in MAME")));
        }
        let layers = opening.layers();
        let seen = opening.seen(program, &layers).map_err(told)?;
        // There are colors from before that nothing uses.
        let mut colors = dump.colors();
        for (theirs, _) in colors.iter_mut().zip(opening.colors()).filter(|one| *one.1 == BLACK) {
            *theirs = BLACK;
        }
        let what = differ(opening.colors(), &colors)
            // While it is all black, the original has the registers of the layers half written.
            .or_else(|| differ_seen(&seen, opening.order(), dump).filter(|_| colors[1] != 0));
        let list = opening.list(program).map_err(told)?;
        if let Some(what) = what.or_else(|| differs(&list, &dump.objects())) {
            return Err(fail(what));
        }
    }
    Ok(format!("OK: {steps} steps"))
}

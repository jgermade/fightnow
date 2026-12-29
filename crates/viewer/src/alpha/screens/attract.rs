//! Compares the logos of *Street Fighter Alpha 3* with those of MAME in every picture.

use super::{COLORS, Dump, RECORD, differ, differ_seen};
use fightnow_core::alpha::{
    AlphaSet,
    screens::{Logo, Whose},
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
        _ => return Err("it is not one of the logos".into()),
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

//! Compares the ranking of *Street Fighter Alpha 3* with that of MAME after every step.

use super::{COLORS, Compared, Dump, Heard, RECORD, differ, differ_seen, differs};
use fightnow_core::alpha::{
    AlphaSet,
    records::{Records, Which},
    screens::Ranking,
};

/// Compares all of a dump.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    const SHOWS: u16 = 2;
    const ROWS: usize = 0x5000;
    const ROW: usize = 0x200;
    const PLACE: usize = 0xA;
    const NEW: usize = 0x59;
    const NAME: usize = 0x3000 + 29 * 0x80 + 0x1C;
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump made with tools/mame/alpha_screens.lua".into());
    }
    let program = &set.program;
    let all: Vec<_> = dump.chunks_exact(RECORD).map(Dump).collect();
    let is_start = |one: &Dump| one.low(8) == SHOWS && one.byte(ROWS + 6 * ROW) != 0;
    let from = all.iter().position(is_start).ok_or("the ranking is not seen")?;
    let steps = all[from..].iter().take_while(|one| one.low(8) == SHOWS).count();
    let all = &all[from..][..steps];
    let told = |e| format!("{e}");
    let mut records = Records::new(program).map_err(told)?;
    // The first row is the last one of the table, and the name of the table is one of the first things.
    let seen = usize::from(all[0].byte(ROWS + 6 * ROW + PLACE)) + 1;
    let name = u32::from(all[0].low(NAME)) << 16 | u32::from(all[0].low(NAME + 2));
    let which = (0..6).find(|one| Ranking::name(program, Which::of(*one)) == Ok(name));
    let which = which.ok_or("the table is not known")?;
    let is_row = |dump: &Dump, at: usize| {
        dump.byte(at) != 0 && dump.byte(at + 4) == 2 && dump.byte(at + 5) == 0
    };
    for dump in all {
        for at in (0..7).map(|row| ROWS + row * ROW).filter(|at| is_row(dump, *at)) {
            let place = dump.byte(at + PLACE);
            if dump.byte(at + NEW) != 0 {
                records.set_new(Which::of(which), place.into(), place + 1);
            }
        }
    }
    let which = Which::of(which);
    let look = all[0].low(0x176) as u8;
    let mut screen = Ranking::new(program, &records, which, seen, look).map_err(told)?;
    let mut heard = Heard::default();
    let mut colors = vec![0; COLORS / 2];
    for (step, dump) in all.iter().enumerate() {
        let fail = |e: String| format!("picture {}: step {step}, {e}", dump.picture());
        screen.step(program).map_err(|e| fail(told(e)))?;
        heard.hear(step, screen.take_orders(), all);
        let ours = screen.list(program, 0).map_err(|e| fail(told(e)))?;
        if let Some(what) = differs(&ours, &dump.objects()) {
            return Err(fail(what));
        }
        colors.fill(0xF000);
        screen.paint(program, &mut colors).map_err(|e| fail(told(e)))?;
        if let Some(what) = differ(&colors, &dump.colors()) {
            return Err(fail(what));
        }
        let (layers, order) = screen.seen();
        if step > 2
            && let Some(what) = differ_seen(&layers, order, *dump)
        {
            return Err(fail(what));
        }
    }
    Ok(format!("OK: {}", Compared(all.len(), heard)))
}

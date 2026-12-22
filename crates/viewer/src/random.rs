//! Checks the random number generator against a list of its uses in MAME, made with
//! `FN_RNG=1` and `tools/mame/dump.sh`.

use fightnow_core::rng::Rng;

/// Address of the instruction that sets the first state.
const SEED: &str = "0063c6";

/// Returns how many uses match, or the first line that does not.
pub fn check(list: &str) -> Result<usize, String> {
    let mut expected: Option<Rng> = None;
    let mut uses = 0;
    for (index, line) in list.lines().enumerate().skip(1) {
        let fail = |what: &str| format!("line {}: {what}: {line}", index + 1);
        let fields: Vec<_> = line.split(',').collect();
        let [_, kind, address, state] = fields[..] else { return Err(fail("bad line")) };
        let state = u16::from_str_radix(state, 16).map_err(|_| fail("bad state"))?;
        match (kind, &mut expected) {
            // The memory test and the clearing that come before the first state.
            ("write", None) if address != SEED => {}
            ("write", None) if state == Rng::POWER_ON.state() => expected = Some(Rng::POWER_ON),
            ("call", Some(rng)) if rng.state() == state => {
                rng.next();
                uses += 1;
            }
            ("call", Some(rng)) => return Err(fail(&format!("expected {:04x}", rng.state()))),
            _ => return Err(fail("unexpected use")),
        }
    }
    if uses == 0 { Err("no uses of the generator".into()) } else { Ok(uses) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "frame,kind,address,state\n5,write,0006da,ffff\n9,write,0063c6,01c3\n";

    #[test]
    fn follows_the_sequence() {
        let good = format!("{START}20,call,028446,01c3\n21,call,028446,05c8\n");
        assert_eq!(check(&good), Ok(2));
    }

    #[test]
    fn rejects_anything_else() {
        for (wrong, message) in [
            ("20,call,028446,01c3\n21,call,028446,05c9\n", "expected 05c8"),
            ("20,write,001234,0000\n", "unexpected use"),
            ("20,call\n", "bad line"),
            ("", "no uses"),
        ] {
            let error = check(&format!("{START}{wrong}")).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
    }
}

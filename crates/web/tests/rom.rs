//! Runs the web build natively with the user's ROM set. Ignored when the set is not there.

use fightnow_core::{fight::input, rom::RomSet};
use fightnow_web::demo::{Demo, SCREEN};

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn ryu_moves_to_the_right() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut demo = Demo::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"))).unwrap();
    let mut leftmost = |inputs, frames| {
        (0..frames).for_each(|_| demo.step(inputs).unwrap());
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        demo.draw(&mut picture).unwrap();
        let background = picture[..4].to_vec();
        // Under the health bars.
        let used = picture[SCREEN.0 * 24 * 4..]
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, pixel)| *pixel != background);
        used.map(|(i, _)| i % SCREEN.0).min().expect("Ryu is on the screen")
    };
    let start = leftmost(0, 1);
    let end = leftmost(input::RIGHT.into(), 20);
    assert!((30..70).contains(&(end - start)), "from {start} to {end}");
}

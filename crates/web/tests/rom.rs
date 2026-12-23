//! Runs the web build natively with the user's ROM set. Ignored when the set is not there.

use fightnow_core::{fight::input, rom::RomSet};
use fightnow_web::demo::{Demo, SCREEN};

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn ryu_moves_to_the_right() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut demo = Demo::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"))).unwrap();
    let mut walk = |frames| {
        (0..frames).for_each(|_| demo.step(input::RIGHT.into()).unwrap());
        demo.fight().fighters[0].pixel_x()
    };
    // The players cannot move until the round starts.
    let start = walk(1);
    assert_eq!(walk(150), start);
    walk(10);
    let end = walk(20);
    assert!((30..70).contains(&(end - start)), "from {start} to {end}");
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_stage_fills_the_screen() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut demo = Demo::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"))).unwrap();
    let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
    // From one end of the stage to the other.
    for side in [input::LEFT, input::RIGHT] {
        let both = u32::from(side) << 16 | u32::from(side);
        (0..300).for_each(|_| demo.step(both).unwrap());
        demo.draw(&mut picture).unwrap();
        let sky = &picture[SCREEN.0 * 40 * 4..SCREEN.0 * 41 * 4];
        assert!(sky.chunks_exact(4).all(|pixel| pixel[..3] != [0; 3]));
    }
    let camera = demo.fight().camera;
    assert_eq!(camera.x, camera.x_range.1);
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn a_round_follows_a_knockout() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut demo = Demo::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"))).unwrap();
    // Ryu walks and kicks, and Ken does nothing.
    let mut wins = Vec::new();
    for frame in 0..9000 {
        let kick = frame % 80 == 40;
        demo.step(if kick { input::HIGH_KICK } else { input::RIGHT }.into()).unwrap();
        if wins.last() != Some(&demo.fight().wins) {
            wins.push(demo.fight().wins);
        }
    }
    assert!(wins.starts_with(&[[0, 0], [1, 0], [2, 0], [0, 0]]), "{wins:?}");
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_music_plays_in_each_round() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut demo = Demo::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"))).unwrap();
    // Nobody moves: the time ends, and another round starts.
    let loudness: Vec<_> = (0..4200)
        .map(|_| {
            demo.step(0).unwrap();
            demo.take_samples().iter().map(|sample| sample.unsigned_abs()).max().unwrap()
        })
        .collect();
    let loudest = |frames: std::ops::Range<usize>| *loudness[frames].iter().max().unwrap();
    // It fades after the end.
    let parts = [loudest(100..3100), loudest(3660..3680), loudest(3800..4200)];
    assert!(parts[0] > 10_000 && parts[1] < 4_000 && parts[2] > 10_000, "{parts:?}");
}

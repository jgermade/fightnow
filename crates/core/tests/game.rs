//! Plays with the user's ROM set. Ignored when the set is not there.

use fightnow_core::{
    fight::{BLANKA, GUILE, input},
    game::{Game, HARDEST, Match, SCREEN, STAGES, View},
    rom::RomSet,
};

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn ryu_moves_to_the_right() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut game =
        Game::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}")), Match::default())
            .unwrap();
    let mut walk = |frames| {
        (0..frames).for_each(|_| game.step(input::RIGHT.into()).unwrap());
        game.fight().fighters[0].pixel_x()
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
    let mut game =
        Game::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}")), Match::default())
            .unwrap();
    let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
    // From one end of the stage to the other.
    for side in [input::LEFT, input::RIGHT] {
        let both = u32::from(side) << 16 | u32::from(side);
        (0..300).for_each(|_| game.step(both).unwrap());
        game.draw(View::Original, &mut picture).unwrap();
        let sky = &picture[SCREEN.0 * 40 * 4..SCREEN.0 * 41 * 4];
        assert!(sky.chunks_exact(4).all(|pixel| pixel[..3] != [0; 3]));
    }
    let camera = game.fight().camera;
    assert_eq!(camera.x, camera.x_range.1);
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn a_wide_view_adds_the_sides() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut game =
        Game::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}")), Match::default())
            .unwrap();
    let wide = View::Wide.size();
    // In the stage of Guile there is floor everywhere, so the view never has to stop.
    let [ryu, honda, blanka, guile, ken, chun_li, zangief, dhalsim, bison, sagat, balrog, vega] =
        STAGES.map(|stage| {
            game.set_match(Match { stage, ..Match::default() }).unwrap();
            let (mut picture, mut wide_picture) =
                (vec![0; SCREEN.0 * SCREEN.1 * 4], vec![0; wide.0 * wide.1 * 4]);
            let mut lefts = Vec::new();
            for side in [input::LEFT, input::RIGHT] {
                let both = u32::from(side) << 16 | u32::from(side);
                for frame in 0..500 {
                    game.step(both).unwrap();
                    if frame % 5 != 0 {
                        continue;
                    }
                    game.draw(View::Original, &mut picture).unwrap();
                    game.draw(View::Wide, &mut wide_picture).unwrap();
                    // Below the texts of the board, the original picture is inside, somewhere.
                    let row = |picture: &[u8], width, y| {
                        picture[y * width * 4..(y + 1) * width * 4].to_vec()
                    };
                    let rows: Vec<_> = (60..SCREEN.1)
                        .map(|y| (row(&picture, SCREEN.0, y), row(&wide_picture, wide.0, y)))
                        .collect();
                    let is_at = |x: &usize| {
                        rows.iter().all(|(row, wide)| wide[x * 4..][..SCREEN.0 * 4] == row[..])
                    };
                    if frame > 100 || side == input::RIGHT {
                        let found = (0..=wide.0 - SCREEN.0).find(is_at);
                        lefts.push(found.unwrap_or_else(|| panic!("frame {frame}")));
                    }
                }
            }
            lefts
        });
    assert!(guile.iter().all(|left| *left == 64));
    // In the middle there is as much at each side, and at the ends the stage is over.
    let (least, most) = (*blanka.iter().min().unwrap(), *blanka.iter().max().unwrap());
    assert!(blanka.contains(&64) && least < 30 && most > 90, "from {least} to {most}");
    // The ship on the left ends, and on the right the floor does, at the bottom.
    let (least, most) = (*ken.iter().min().unwrap(), *ken.iter().max().unwrap());
    assert!(least < 30 && most > 64, "from {least} to {most}");
    // The wall on the right goes on.
    let (least, most) = (*chun_li.iter().min().unwrap(), *chun_li.iter().max().unwrap());
    assert!(least < 30 && most == 64, "from {least} to {most}");
    // The meadow goes on, and on the right the temple ends.
    let (least, most) = (*sagat.iter().min().unwrap(), *sagat.iter().max().unwrap());
    assert!(least == 64 && most > 90, "from {least} to {most}");
    for lefts in [ryu, honda, zangief, dhalsim, bison, balrog, vega] {
        let (least, most) = (*lefts.iter().min().unwrap(), *lefts.iter().max().unwrap());
        assert!(lefts.contains(&64) && least < 64 && most > 90, "from {least} to {most}");
    }
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn a_round_follows_a_knockout() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut game =
        Game::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}")), Match::default())
            .unwrap();
    // Ryu walks and kicks, and Ken does nothing.
    let mut wins = Vec::new();
    for frame in 0..9000 {
        let kick = frame % 80 == 40;
        game.step(if kick { input::HIGH_KICK } else { input::RIGHT }.into()).unwrap();
        if wins.last() != Some(&game.fight().wins) {
            wins.push(game.fight().wins);
        }
    }
    assert!(wins.starts_with(&[[0, 0], [1, 0], [2, 0], [0, 0]]), "{wins:?}");
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_music_plays_in_each_round() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut game =
        Game::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}")), Match::default())
            .unwrap();
    // Nobody moves: the time ends, and another round starts.
    let loudness: Vec<_> = (0..4200)
        .map(|_| {
            game.step(0).unwrap();
            game.take_samples().iter().map(|sample| sample.unsigned_abs()).max().unwrap()
        })
        .collect();
    let loudest = |frames: std::ops::Range<usize>| *loudness[frames].iter().max().unwrap();
    // It fades after the end.
    let parts = [loudest(100..3100), loudest(3660..3680), loudest(3800..4200)];
    assert!(parts[0] > 10_000 && parts[1] < 4_000 && parts[2] > 10_000, "{parts:?}");
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn another_match_starts_the_game_again() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
    let mut game = Game::new(rom, Match::default()).unwrap();
    let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
    for _ in 0..200 {
        game.step(0).unwrap();
    }
    let playing = Match { players: [BLANKA, GUILE], stage: STAGES[1], ..Match::default() };
    game.set_match(playing).unwrap();
    let characters = |game: &Game| [0, 1].map(|i| game.fight().fighters[i].character);
    assert_eq!(characters(&game), playing.players);
    assert_eq!(game.fight().wins, [0, 0]);
    // A whole round without touching anything, and the next one, are still the same.
    for frame in 0..8000 {
        game.step(0).unwrap();
        if frame % 100 == 0 {
            game.draw(View::Original, &mut picture).unwrap();
        }
    }
    assert_eq!((characters(&game), game.fight().stage), (playing.players, playing.stage));
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_computer_beats_who_does_nothing() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
    // Against M. Bison, in his stage.
    let playing = Match::choose([0, 8], 8, Some(HARDEST)).unwrap();
    let mut game = Game::new(rom, playing).unwrap();
    let (mut wins, mut points) = (Vec::new(), Vec::new());
    for _ in 0..12_000 {
        game.step(0).unwrap();
        if wins.last() != Some(&game.fight().wins) {
            wins.push(game.fight().wins);
            points.push(game.fight().rank().unwrap().points());
        }
    }
    assert!(wins.starts_with(&[[0, 0], [0, 1], [0, 2], [0, 0]]), "{wins:?}");
    // It started with the points of that level, which are not those of the usual one.
    game.set_match(Match { computer: Some(3), ..playing }).unwrap();
    let usual = game.fight().rank().unwrap().points();
    assert!(usual < points[0], "{usual} {points:?}");
    game.set_match(Match::default()).unwrap();
    assert_eq!(game.fight().rank(), None);
}

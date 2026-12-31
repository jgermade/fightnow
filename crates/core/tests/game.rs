//! Plays with the user's ROM set. Ignored when the set is not there.

use fightnow_core::{
    fight::{BLANKA, GUILE, input},
    game::{Game, HARDEST, Match, SCREEN, SECOND_PLAYER, STAGES, View},
    rom::{RomSet, Variant},
    smooth::{Look, Smoother},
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
    let playing = Match::choose(Variant::WorldWarrior, [0, 8], 8, Some(HARDEST)).unwrap();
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

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_arcade_goes_from_the_title_to_the_end_of_the_game() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
    let mut game = Game::new(rom, Match::arcade(HARDEST)).unwrap();
    let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
    let mut run = |game: &mut Game, input: u16, until: &dyn Fn(&Game) -> bool| {
        for frame in 0..12_000 {
            // A button counts when it is pressed, not while it is held.
            game.step(if frame % 2 == 0 { 0 } else { input.into() }).unwrap();
            if frame % 50 == 0 {
                game.draw(View::Original, &mut picture).unwrap();
            }
            if until(game) {
                return;
            }
        }
        panic!("it does not end");
    };
    let characters = |game: &Game| [0, 1].map(|i| game.fight().fighters[i].character.index);
    let waits = |game: &Game| game.waits_for_start();
    let does_not_wait = |game: &Game| !game.waits_for_start();
    // E. Honda, who is next to Ryu.
    (0..90).for_each(|_| game.step(0).unwrap());
    assert!(game.waits_for_start() && game.ladder().is_none());
    run(&mut game, input::START, &does_not_wait);
    (0..90).for_each(|_| game.step(0).unwrap());
    game.step(input::RIGHT.into()).unwrap();
    run(&mut game, input::LOW_PUNCH, &Game::is_fighting);
    let [own, opponent] = characters(&game);
    assert_eq!((own, Some(opponent)), (1, game.ladder().map(|ladder| ladder.opponent())));
    // They lose, and go on with Ryu against the same one.
    run(&mut game, 0, &waits);
    run(&mut game, input::START, &does_not_wait);
    (0..150).for_each(|_| game.step(0).unwrap());
    game.step(input::LEFT.into()).unwrap();
    run(&mut game, input::LOW_PUNCH, &Game::is_fighting);
    let expected = if opponent == 0 { [0, 1] } else { [0, opponent] };
    assert_eq!((characters(&game), game.fight().fighters[0].score), (expected, 1));
    // They lose again, and there is nobody to go on: back to the title.
    run(&mut game, 0, &waits);
    run(&mut game, 0, &does_not_wait);
    run(&mut game, 0, &waits);
    assert!(!game.is_fighting());
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn two_players_choose_in_the_arcade() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
    let mut game = Game::new(rom, Match::arcade(3)).unwrap();
    let second = |input: u16| u32::from(input) << SECOND_PLAYER;
    game.step(0).unwrap();
    game.step(second(input::START)).unwrap();
    (0..100).for_each(|_| game.step(0).unwrap());
    // From Ken to Chun-Li.
    game.step(second(input::RIGHT)).unwrap();
    game.step(second(input::LOW_PUNCH) | u32::from(input::LOW_PUNCH)).unwrap();
    for _ in 0..1000 {
        game.step(0).unwrap();
    }
    assert!(game.is_fighting() && game.fight().rank().is_none() && game.ladder().is_none());
    assert_eq!([0, 1].map(|i| game.fight().fighters[i].character.index), [0, 5]);
}

#[test]
#[cfg_attr(not(has_super), ignore = "needs the user's ROM set in roms/ssf2.zip")]
fn all_the_sixteen_play_in_their_stages() {
    let data = std::fs::read(env!("FIGHTNOW_SUPER_ROM_PATH")).unwrap();
    let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
    let variant = rom.program.variant();
    let mut game = Game::new(rom, Match::default()).unwrap();
    let mut pictures = [View::Original, View::Wide].map(|view| {
        let (width, height) = view.size();
        (view, vec![0; width * height * 4])
    });
    for (one, stage) in variant.characters().zip(variant.stages()) {
        let playing = Match { players: [one; 2], stage, ..Match::default() };
        game.set_match(playing).unwrap();
        // Also before the first step, when nobody has a pose.
        for (view, picture) in &mut pictures {
            game.draw(*view, picture).unwrap();
        }
        (0..150).for_each(|_| game.step(0).unwrap());
        for (view, picture) in &mut pictures {
            game.draw(*view, picture).unwrap();
            assert!(picture.chunks_exact(4).any(|pixel| pixel[..3] != [0; 3]));
        }
        // Each stage has its music, not the same for each ear.
        let samples = game.take_samples();
        assert!(samples.len() > 100_000);
        let (ears, _) = samples.as_chunks::<2>();
        let loud = |ear: usize| ears.iter().filter(|both| both[ear].unsigned_abs() > 500).count();
        assert!(loud(0) > 5_000 && loud(1) > 5_000, "{one:?} {} {}", loud(0), loud(1));
        assert!(ears.iter().any(|both| both[0] != both[1]));
    }
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_fighters_move_between_their_drawings() {
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    let mut game =
        Game::new(RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}")), Match::default())
            .unwrap();
    let mut smoother = Smoother::default();
    let mut last = Vec::new();
    // While both wait, how many pictures have something else than the one before, in the part of the first fighter.
    let mut changes = [0; 2];
    for frame in 0..500 {
        game.step(0).unwrap();
        for (between, changes) in [false, true].into_iter().zip(&mut changes) {
            let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
            let look = Look { between, ..Look::default() };
            game.draw_smooth(View::Original, look, &mut smoother, &mut picture).unwrap();
            if !between {
                let mut arcade = vec![0; picture.len()];
                game.draw(View::Original, &mut arcade).unwrap();
                assert!(arcade == picture);
            }
            // The belt, where nothing of the stage moves.
            let belt: Vec<u8> = (150..180)
                .flat_map(|y| picture[(y * SCREEN.0 + 60) * 4..][..80 * 4].to_vec())
                .collect();
            if frame >= 400 {
                *changes += u32::from(last.get(usize::from(between)) != Some(&belt));
            }
            last.resize(2, Vec::new());
            last[usize::from(between)] = belt;
        }
    }
    let [known, seen] = smoother.known();
    assert!(known > 8 && seen >= known, "{known} of {seen}");
    assert!(changes[1] > 2 * changes[0], "{changes:?}");
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn blows_have_their_drawings_in_between() {
    const DOWN: u32 = 0x4;
    const UP: u32 = 0x8;
    const BACK: u32 = 0x2;
    // The buttons, what is held, and how many pictures of the blow have something else than in the arcade,
    // for Ryu and Ken, for E. Honda, and for Blanka.
    let blows = [
        ("light kick", 0x100, 0, [10, 28, 26]),
        ("middle punch", 0x20, 0, [5, 27, 25]),
        ("hard punch", 0x40, 0, [10, 30, 27]),
        ("middle kick, crouching", 0x200, DOWN, [8, 18, 9]),
        ("hard kick", 0x400, 0, [14, 27, 24]),
        ("hard kick, crouching", 0x400, DOWN, [16, 10, 11]),
        ("middle punch, crouching", 0x20, DOWN, [7, 16, 16]),
        ("hard punch, crouching", 0x40, DOWN, [18, 26, 20]),
        ("light punch, near", 0x10, NEAR, [29, 20, 20]),
        ("middle punch, near", 0x20, NEAR, [20, 20, 20]),
        ("hard punch, near", 0x40, NEAR, [12, 24, 26]),
        ("light kick, near", 0x100, NEAR, [22, 22, 23]),
        ("middle kick, near", 0x200, NEAR, [18, 22, 22]),
        ("hard kick, near", 0x400, NEAR, [15, 23, 19]),
        ("light punch, jumping", 0x10, UP, [10, 43, 33]),
        ("middle punch, jumping", 0x20, UP, [17, 43, 38]),
        ("light kick, jumping", 0x100, UP, [11, 32, 33]),
        ("middle kick, jumping", 0x200, UP, [23, 40, 38]),
        ("hard kick, jumping", 0x400, UP, [24, 44, 40]),
        ("light kick, jumping back", 0x100, UP | BACK, [4, 32, 34]),
        ("middle kick, jumping back", 0x200, UP | BACK, [13, 32, 39]),
        ("hard kick, jumping back", 0x400, UP | BACK, [13, 40, 41]),
    ];
    let data = std::fs::read(env!("FIGHTNOW_ROM_PATH")).unwrap();
    // Several at a time, because each one is a fight.
    std::thread::scope(|scope| {
        for (fighter, part) in [0, 4, 1, 2]
            .into_iter()
            .flat_map(|one: u32| blows.chunks(6).map(move |part| (one, part)))
        {
            let data = &data;
            scope.spawn(move || {
                for (name, blow, held, least) in part {
                    let changes = changes_in_a_blow(data, fighter, *blow, *held);
                    let least = least[if fighter == 4 { 0 } else { fighter as usize }];
                    assert!(changes >= least, "{name} of {fighter}: {changes}");
                }
            });
        }
    });
}

/// The other player comes.
const NEAR: u32 = 0x2_0000;

/// How many pictures of a blow have something else in the part of the first fighter when there are drawings in between.
fn changes_in_a_blow(data: &[u8], fighter: u32, blow: u32, held: u32) -> u32 {
    let rom = RomSet::from_zip(data).unwrap_or_else(|e| panic!("{e}"));
    let other = if fighter == 2 { 1 } else { 2 };
    let players = Match::choose(Variant::default(), [fighter, other], 3, None).unwrap();
    let mut game = Game::new(rom, players).unwrap();
    let mut smoother = Smoother::default();
    let mut changes = 0;
    let is_jump = held & 0x8 != 0;
    // When the blow begins again, and how long it is looked at.
    let (second, long): (u32, u32) = match held {
        _ if is_jump => (390, 75),
        NEAR => (400, 50),
        _ => (370, 45),
    };
    for frame in 0..second + long {
        // The first time the drawings are not ready.
        let starts = [300, second];
        let since = starts.map(|start| frame.checked_sub(start));
        let time = since[1].or(since[0]);
        let input = match time {
            Some(0..4) if is_jump => held,
            Some(27..31) if is_jump => blow,
            Some(0..4) if !is_jump => blow | held,
            _ if is_jump || frame < 270 && held != NEAR || frame < 200 => 0,
            _ => held,
        };
        game.step(input).unwrap();
        if frame < 300 {
            continue;
        }
        let mut draw = |between| {
            let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
            let look = Look { between, ..Look::default() };
            game.draw_smooth(View::Original, look, &mut smoother, &mut picture).unwrap();
            picture
        };
        let between = draw(true);
        if since[1].is_some() {
            // Only the fighter: the other one moves too.
            let arcade = draw(false);
            let points = arcade
                .chunks(SCREEN.0 * 4)
                .zip(between.chunks(SCREEN.0 * 4))
                .map(|(a, b)| {
                    a.chunks(4).zip(b.chunks(4)).take(150).filter(|(a, b)| a != b).count()
                })
                .sum::<usize>();
            // Something that is somewhere else are many points.
            changes += u32::from(points > 500);
        }
    }
    changes
}

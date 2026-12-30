//! Checks of what is read from the user's set of *Street Fighter Alpha 3*.

use fightnow_core::{
    alpha::{
        AlphaSet, Version,
        character::*,
        fight::Random,
        game::{CHARACTERS as CHARACTERS_TO_CHOOSE, Game, Match},
        ladder::{Ladder, OPPONENTS},
        sprite::Sprite,
        stage::{Around, Mode, STAGES, Stage},
    },
    rom::{RomError, RomSet},
    zip::Zip,
};
use std::collections::BTreeSet;

fn files() -> Vec<(String, Vec<u8>)> {
    let data = std::fs::read(env!("FIGHTNOW_ALPHA_ROM_PATH")).unwrap();
    let zip = Zip::new(&data).unwrap();
    zip.entries().iter().map(|one| (one.name.clone(), zip.read(one).unwrap())).collect()
}

/// The set, with its key next to it if it is not in it.
fn set() -> AlphaSet {
    let mut files = files();
    if !files.iter().any(|(name, _)| name.ends_with(".key")) {
        files.push(("sfa3.key".into(), std::fs::read(env!("FIGHTNOW_ALPHA_KEY_PATH")).unwrap()));
    }
    AlphaSet::from_files(&files).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
#[cfg_attr(
    not(all(has_alpha, has_alpha_key)),
    ignore = "needs the user's ROM set in roms/sfa3.zip and its key in roms/sfa3.key"
)]
fn every_animation_of_every_character_can_be_read() {
    let mut files = files();
    if !files.iter().any(|(name, _)| name.ends_with(".key")) {
        let Err(RomError::Missing(_, missing)) = AlphaSet::from_files(&files) else {
            panic!("it should need the key");
        };
        assert!(matches!(RomSet::from_files(&files), Err(RomError::Another(_))));
        assert_eq!(missing.iter().map(|chip| chip.name).collect::<Vec<_>>(), ["sfa3.key"]);
        files.push(("sfa3.key".into(), std::fs::read(env!("FIGHTNOW_ALPHA_KEY_PATH")).unwrap()));
    }
    assert!(matches!(RomSet::from_files(&files), Err(RomError::Another(_))));
    let set = AlphaSet::from_files(&files).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((set.version, set.graphics.len()), (Version::World, 0x200_0000));

    let program = &set.program;
    let mut frames = BTreeSet::new();
    for (index, style) in (0..CHARACTERS).flat_map(|one| Style::ALL.map(|style| (one, style))) {
        let character = Character { index, style, is_bare: false };
        let mut own = BTreeSet::new();
        for list in List::ALL {
            for start in character.animations(program, list).unwrap().into_iter().flatten() {
                let mut next = Some(start);
                while let Some(address) = next.filter(|one| own.insert(*one)) {
                    let frame = Frame::read(program, address).unwrap();
                    let sprite = Sprite::read(program, frame.sprite);
                    sprite.unwrap_or_else(|e| panic!("{character:?} {list:?} {address:x}: {e}"));
                    character.boxes(program, &frame).unwrap();
                    character.action(program, &frame).unwrap();
                    next = frame.next(program).unwrap();
                }
            }
        }
        character.colors(program, false).unwrap();
        assert!(own.len() > 500, "{character:?} {}", own.len());
        frames.extend(own);
    }
    assert!(frames.len() > 20_000, "{}", frames.len());
}

#[test]
#[cfg_attr(
    not(all(has_alpha, has_alpha_key)),
    ignore = "needs the user's ROM set in roms/sfa3.zip and its key in roms/sfa3.key"
)]
fn every_stage_goes_on_from_one_end_to_the_other() {
    let AlphaSet { program, .. } = &set();
    for (number, mode) in
        (0..STAGES).flat_map(|one| [Mode::Alone, Mode::Other, Mode::Versus].map(|mode| (one, mode)))
    {
        let mut random = Random(0x1234);
        let mut around = Around::default();
        let error = |e| panic!("stage {number}, {mode:?}: {e}");
        let start = Stage::new(program, number, mode, true, &around.view, &mut random);
        let mut stage = start.unwrap_or_else(error);
        assert!(stage.things.iter().flatten().count() > 0 || number > 0, "{number}");
        for step in 0..2000_i16 {
            // From 0x100 to 0x280, and back.
            let place = step % 0x300;
            around.view.x = 0x100 + place.min(0x300 - place);
            around.view.y = step / 64 % 16;
            around.view.steps = step as u8;
            around.players = [around.view.x + 0x80, around.view.x + 0x100];
            stage.move_layers(program, &around, &mut random).unwrap_or_else(|e| panic!("{e}"));
            stage
                .move_things(program, &around, &mut random)
                .unwrap_or_else(|e| panic!("{number} {e}"));
            for thing in stage.things.iter().flatten() {
                if let Some(sprite) = thing.sprite(program).unwrap() {
                    Sprite::read(program, sprite)
                        .unwrap_or_else(|e| panic!("{number}: {thing:?}: {e}"));
                }
            }
        }
        for layer in 0..3 {
            let map = stage.map(layer);
            assert!(map.width() >= 512 && map.height() >= 512, "{number}");
        }
    }
}

#[test]
#[cfg_attr(
    not(all(has_alpha, has_alpha_key)),
    ignore = "needs the user's ROM set in roms/sfa3.zip and its key in roms/sfa3.key"
)]
fn a_round_that_nobody_wins_ends_with_the_time() {
    let mut game = Game::new(set(), Match::default(), 7).unwrap();
    let mut ends = 0;
    let mut was_over = false;
    for _ in 0..12_000 {
        game.step(0).unwrap();
        let round = &game.fight().round;
        ends += u32::from(round.is_time_over && !was_over);
        was_over = round.is_time_over;
        assert_eq!(round.wins, [0, 0]);
    }
    assert_eq!(ends, 2);
}

#[test]
#[cfg_attr(
    not(all(has_alpha, has_alpha_key)),
    ignore = "needs the user's ROM set in roms/sfa3.zip and its key in roms/sfa3.key"
)]
fn the_computer_has_ten_opponents_for_everybody() {
    let AlphaSet { program, .. } = &set();
    for character in CHARACTERS_TO_CHOOSE {
        for luck in 0..64 {
            let start = Ladder::new(program, character, &mut Random(luck * 0x101)).unwrap();
            let all: Vec<_> = std::iter::successors(Some(start), |one| one.next()).collect();
            let guards = all.iter().filter(|one| one.is_guarded()).count();
            assert_eq!(all.len(), OPPONENTS + guards);
            for one in &all {
                assert!(CHARACTERS_TO_CHOOSE.contains(&one.opponent().0), "{character}: {all:?}");
                assert!(one.stage() < STAGES);
            }
            // *M. Bison* is the last one, if it is not him or one of those with him.
            let last = if [10, 21, 30, 31].contains(&character) { 0 } else { 10 };
            assert_eq!(all.last().unwrap().opponent().0, last, "{character}");
        }
    }
}

#[test]
#[cfg_attr(
    not(all(has_alpha, has_alpha_key)),
    ignore = "needs the user's ROM set in roms/sfa3.zip and its key in roms/sfa3.key"
)]
fn the_computer_beats_who_does_nothing() {
    for (index, level) in [(4, 0), (9, 3), (26, 7)] {
        let players = [(0, Style::A), (index, Style::V)];
        let playing = Match { players, computer: Some(level), ..Match::default() };
        let mut game = Game::new(set(), playing, 7).unwrap();
        for _ in 0..12_000 {
            game.step(0).unwrap();
            if game.fight().round.is_last() {
                break;
            }
        }
        assert_eq!(game.fight().round.wins, [0, 2], "{index} with {level}");
    }
}

#[test]
#[cfg_attr(
    not(all(has_alpha, has_alpha_key)),
    ignore = "needs the user's ROM set in roms/sfa3.zip and its key in roms/sfa3.key"
)]
fn who_loses_meets_the_same_opponent_again() {
    let playing = Match { computer: Some(7), everyone: true, ..Match::default() };
    let mut game = Game::new(set(), playing, 7).unwrap();
    let first = game.ladder().unwrap();
    let who = |game: &Game| game.fight().players[1].character.index;
    assert_eq!(who(&game), first.opponent().0);
    let mut was_last = false;
    let mut matches = 0;
    for _ in 0..12_000 {
        game.step(0).unwrap();
        let is_last = game.fight().round.is_last();
        matches += u32::from(was_last && !is_last);
        was_last = is_last;
    }
    assert!(matches > 0);
    assert_eq!((game.ladder(), who(&game)), (Some(first), first.opponent().0));
}

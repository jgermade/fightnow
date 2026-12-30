//! Plays the game with inputs at random, to see that it goes on, how it looks and what is heard.

use crate::sound::wav;
use fightnow_core::{
    DataError,
    alpha::{
        AlphaSet,
        character::Style,
        fight::Random,
        game::{Game, Match},
        rank::USUAL,
    },
    fight::input,
    game::View,
    smooth::{Look, Smoother},
};
use std::ops::Range;

/// Pictures for which the same inputs are held.
const HELD: u32 = 6;

/// Plays so many pictures of a match. The hundreds of a player are how they fight, and with 3 more the second one is the
/// computer, or with 6 more all of its opponents. Returns the last one of them, as a PPM file, and the sound, as a WAV file.
pub fn play(
    set: AlphaSet,
    players: [u16; 2],
    stage: u8,
    count: u32,
) -> Result<[Vec<u8>; 2], String> {
    let error = |e: fightnow_core::DataError| e.to_string();
    let style = |number: u16| Style::ALL[usize::from(number / 100) % Style::ALL.len()];
    let computer = (players[1] >= 300).then_some(USUAL);
    let everyone = players[1] >= 600;
    let playing = Match {
        players: players.map(|one| ((one % 100) as u8, style(one))),
        stage,
        computer,
        everyone,
        arcade: false,
    };
    if !playing.is_possible() {
        return Err("no such match".into());
    }
    let mut game = Game::new(set, playing, count as u16).map_err(error)?;
    let mut random = Random(count as u16);
    let (mut inputs, mut samples) = (0, Vec::new());
    for picture in 0..count {
        if picture % HELD == 0 {
            inputs = (at_random(&mut random) << 16) | at_random(&mut random);
        }
        game.step(inputs).map_err(|e| format!("picture {picture}: {e}"))?;
        samples.extend(game.take_samples());
    }
    Ok([
        small(&game, (View::Original, Look::default()), 1)?.file(),
        wav(&samples, game.sound_format()),
    ])
}

/// Plays the game of the arcade with inputs at random, for so many players, or for one who does not go on after losing if
/// there are none. With one more than those that can play, nobody starts. Returns small pictures of what is seen, one each so many, from left to right and from top to bottom.
pub fn arcade(
    set: AlphaSet,
    players: u32,
    [count, every]: [u32; 2],
    luck: u16,
    look: Look,
) -> Result<Vec<u8>, String> {
    /// How often the start is pressed, and from when by the second player.
    const STARTS: u32 = 150;
    const SECOND: u32 = 1500;
    const COLUMNS: usize = 8;
    const NOBODY: u32 = 3;
    // What is transparent cannot be seen in small ones.
    let smaller = if look == Look::default() { 2 } else { 1 };
    let error = |e: fightnow_core::DataError| e.to_string();
    let mut game = Game::new(set, Match::arcade(0), luck).map_err(error)?;
    let mut random = Random(luck);
    let mut inputs = [0; 2];
    let mut pictures = Vec::new();
    // For the secret ways of playing.
    let held = std::env::var("FN_HELD").ok();
    let held = held.and_then(|held| u32::from_str_radix(&held, 16).ok()).unwrap_or(0);
    for picture in 0..count {
        if picture % HELD == 0 {
            inputs = [(); 2].map(|()| at_random(&mut random));
        }
        let mut now = inputs[0] | (inputs[1] << 16);
        if players == NOBODY {
            now = 0;
        } else if picture == STARTS || players > 0 && picture % STARTS == 0 {
            let start = u32::from(input::START) | held;
            // Only what is held with the start counts.
            now = 0;
            let has_second = players > 1 && picture > SECOND;
            now |= if has_second { start | (start << 16) } else { start };
        }
        game.step(now).map_err(|e| format!("picture {picture}: {e}"))?;
        game.take_samples();
        if picture % every == 0 {
            pictures.push(small(&game, (View::Wide, look), smaller)?);
        }
    }
    Ok(sheet(&pictures, COLUMNS).file())
}

/// The wide view of how the story of a character ends, or of the end of a secret mode: one of every some pictures.
pub fn ending(set: AlphaSet, who: u8, every: u32, look: Look) -> Result<Vec<u8>, String> {
    /// These are not characters.
    const SURVIVED: u8 = 100;
    const TOGETHER: u8 = 101;
    const LONGEST: u32 = 20_000;
    const COLUMNS: usize = 8;
    const SMALLER: usize = 2;
    let error = |e: fightnow_core::DataError| e.to_string();
    let mut game = Game::new(set, Match::arcade(0), 1).map_err(error)?;
    match who {
        SURVIVED | TOGETHER => game.see_congratulations(who == TOGETHER),
        _ => game.see_ending(who),
    }
    .map_err(error)?;
    let mut pictures = Vec::new();
    for picture in 0..LONGEST {
        game.step(0).map_err(|e| format!("picture {picture}: {e}"))?;
        game.take_samples();
        if game.waits_for_start() {
            break;
        }
        if picture % every == 0 {
            pictures.push(small(&game, (View::Wide, look), SMALLER)?);
        }
    }
    Ok(sheet(&pictures, COLUMNS).file())
}

/// The wide view of what comes before the fight with an opponent: so many pictures, one of every some.
pub fn dialogue(
    set: AlphaSet,
    who: u8,
    beaten: usize,
    [count, every]: [u16; 2],
    look: Look,
) -> Result<Vec<u8>, String> {
    const COLUMNS: usize = 6;
    let error = |e: fightnow_core::DataError| e.to_string();
    let mut game = Game::new(set, Match::arcade(0), 1).map_err(error)?;
    if !game.see_opponent(who, beaten).map_err(error)? {
        return Err("there is no such opponent".into());
    }
    let mut pictures = Vec::new();
    for picture in 0..count {
        game.step(0).map_err(|e| format!("picture {picture}: {e}"))?;
        game.take_samples();
        if picture % every == 0 {
            pictures.push(small(&game, (View::Wide, look), 1)?);
        }
    }
    Ok(sheet(&pictures, COLUMNS).file())
}

/// The wide view of some stages, one in each row: at its left end, in the middle, and at its right end.
pub fn stages(set: &AlphaSet, stages: Range<u8>, look: Look) -> Result<Vec<u8>, String> {
    const PICTURES: u32 = 660;
    let mut pictures = Vec::new();
    for stage in stages {
        for held in [input::LEFT, 0, input::RIGHT] {
            let error = |e: fightnow_core::DataError| format!("stage {stage}: {e}");
            let playing = Match { stage, ..Match::default() };
            let mut game = Game::new(set.clone(), playing, stage.into()).map_err(error)?;
            for _ in 0..PICTURES {
                game.step(u32::from(held) | (u32::from(held) << 16)).map_err(error)?;
                game.take_samples();
            }
            pictures.push(small(&game, (View::Wide, look), 1)?);
        }
    }
    Ok(sheet(&pictures, 3).file())
}

/// All of them in only one picture, from left to right and from top to bottom.
pub(crate) fn sheet(pictures: &[Picture], columns: usize) -> Picture {
    let (width, height) = (pictures[0].width, pictures[0].dots.len() / pictures[0].width);
    let rows = pictures.len().div_ceil(columns);
    let mut sheet = Picture { width: width * columns, dots: Vec::new() };
    for y in 0..rows * height {
        for column in 0..columns {
            match pictures.get(y / height * columns + column) {
                Some(one) => sheet.dots.extend(&one.dots[y % height * width..][..width]),
                None => sheet.dots.extend(vec![[0; 3]; width]),
            }
        }
    }
    sheet
}

/// What a player holds.
pub(crate) fn at_random(random: &mut Random) -> u32 {
    let [stick, buttons, uses] = [(); 3].map(|()| u32::from(random.roll()));
    let stick = [0, 1, 2, 4, 5, 6, 8, 9][stick as usize % 8];
    let buttons = if uses % 3 == 0 { (buttons & 0x77) << 4 } else { 0 };
    stick | buttons
}

pub(crate) struct Picture {
    width: usize,
    dots: Vec<[u8; 3]>,
}

impl Picture {
    /// As a PPM file.
    pub fn file(&self) -> Vec<u8> {
        let mut file =
            format!("P6 {} {} 255\n", self.width, self.dots.len() / self.width).into_bytes();
        file.extend(self.dots.as_flattened());
        file
    }
}

/// What is seen now, with one dot of each so many.
fn small(game: &Game, looks: (View, Look), smaller: usize) -> Result<Picture, String> {
    picture(looks, smaller, |smoother, picture| {
        game.draw_smooth(looks.0, looks.1, smoother, picture)
    })
}

/// What a game draws, with only some of the pixels.
pub(crate) fn picture(
    (view, look): (View, Look),
    smaller: usize,
    draw: impl FnOnce(&mut Smoother, &mut [u8]) -> Result<(), DataError>,
) -> Result<Picture, String> {
    let (width, height) = view.size();
    let [width, height] = [width, height].map(|size| size * look.smoothing.scale());
    let mut picture = vec![0; width * height * 4];
    draw(&mut Smoother::default(), &mut picture).map_err(|e| e.to_string())?;
    let lines = picture.chunks_exact(4 * width).step_by(smaller);
    let dots = lines.flat_map(|line| line.chunks_exact(4).step_by(smaller));
    Ok(Picture { width: width / smaller, dots: dots.map(|dot| [dot[0], dot[1], dot[2]]).collect() })
}

//! Plays the game with inputs at random, to see that it goes on, how it looks and what is heard.

use crate::sound::wav;
use fightnow_core::{
    alpha::{
        AlphaSet,
        character::Style,
        fight::Random,
        game::{Game, Match},
    },
    game::View,
    smooth::{Smoother, Smoothing},
};

/// Pictures for which the same inputs are held.
const HELD: u32 = 6;

/// Plays so many pictures of a match, and returns the last one of them, as a PPM file, and the sound, as a WAV file.
pub fn play(
    set: AlphaSet,
    players: [u8; 2],
    stage: u8,
    count: u32,
) -> Result<[Vec<u8>; 2], String> {
    let error = |e: fightnow_core::DataError| e.to_string();
    let style = |number: u8| Style::ALL[usize::from(number / 100) % Style::ALL.len()];
    let playing = Match { players: players.map(|one| (one % 100, style(one))), stage };
    if !playing.is_possible() {
        return Err("no such match".into());
    }
    let mut game = Game::new(set, playing, count as u16).map_err(error)?;
    let mut random = Random(count as u16);
    let (mut inputs, mut samples) = (0, Vec::new());
    for picture in 0..count {
        if picture % HELD == 0 {
            inputs = [(); 2].iter().fold(0, |all, ()| {
                let [stick, buttons, uses] = [(); 3].map(|()| u32::from(random.roll()));
                let stick = [0, 1, 2, 4, 5, 6, 8, 9][stick as usize % 8];
                all << 16 | stick | if uses % 3 == 0 { (buttons & 0x77) << 4 } else { 0 }
            });
        }
        game.step(inputs).map_err(|e| format!("picture {picture}: {e}"))?;
        samples.extend(game.take_samples());
    }
    let (width, height) = View::Original.size();
    let mut picture = vec![0; width * height * 4];
    game.draw_smooth(View::Original, Smoothing::Off, &mut Smoother::default(), &mut picture)
        .map_err(error)?;
    let mut file = format!("P6 {width} {height} 255\n").into_bytes();
    file.extend(picture.chunks_exact(4).flat_map(|dot| &dot[..3]));
    Ok([file, wav(&samples, game.sound_format())])
}

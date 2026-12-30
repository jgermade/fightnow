//! Plays the game of the arcade with inputs at random, or without anybody, to see that it goes on and how it looks.

use crate::alpha::play::{at_random, picture, sheet};
use fightnow_core::{
    DataError,
    alpha::fight::Random,
    fight::input,
    game::{Game, Match, SECOND_PLAYER, View},
    rom::RomSet,
    smooth::Look,
};

/// Pictures for which the same inputs are held.
const HELD: u32 = 6;
/// How often the start is pressed, and from when by the second player.
const STARTS: u32 = 150;
const SECOND: u32 = 1500;
const COLUMNS: usize = 8;
/// Instead of how many other players there are.
const NOBODY: u32 = 3;

/// Some of the pictures, as a PPM file. Without other players, only the first one plays, and only one game.
pub fn arcade(
    set: RomSet,
    others: u32,
    [count, every]: [u32; 2],
    luck: u16,
) -> Result<Vec<u8>, String> {
    let error = |e: DataError| e.to_string();
    let mut game = Game::with_luck(set, Match::arcade(0), luck).map_err(error)?;
    let mut random = Random(luck);
    let mut held = 0;
    let mut pictures = Vec::new();
    for frame in 0..count {
        if frame % HELD == 0 {
            held = at_random(&mut random) | (at_random(&mut random) << SECOND_PLAYER);
        }
        let mut now = if others == NOBODY { 0 } else { held };
        if others != NOBODY && (frame == STARTS || others > 0 && frame % STARTS == 0) {
            let start = u32::from(input::START);
            now |= start;
            if others > 1 && frame > SECOND {
                now |= start << SECOND_PLAYER;
            }
        }
        game.step(now).map_err(|e| format!("frame {frame}: {e}"))?;
        game.take_samples();
        if frame % every == 0 {
            let looks = (View::Wide, Look::default());
            let draw =
                |smoother: &mut _, to: &mut [u8]| game.draw_smooth(looks.0, looks.1, smoother, to);
            pictures.push(picture(looks, 2, draw)?);
        }
    }
    Ok(sheet(&pictures, COLUMNS).file())
}

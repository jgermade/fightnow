//! Functions called from JavaScript. The page fills or reads the buffers they point to.
//! Pointers stop being valid when a function that changes the same buffer is called.
#![allow(unsafe_code)]

use fightnow_core::{
    game::{Game, HARDEST, Match, View},
    rom::RomSet,
    sound::SAMPLE_RATE,
};
use std::cell::RefCell;

#[derive(Default)]
struct State {
    upload: Vec<u8>,
    game: Option<Game>,
    playing: Match,
    view: View,
    picture: Vec<u8>,
    sound: Vec<i16>,
    error: String,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// Keeps the error, if any, for the page to show. Returns 1 if all went well.
fn finish(state: &mut State, result: Result<(), String>) -> u32 {
    state.error = result.err().unwrap_or_default();
    state.error.is_empty().into()
}

/// Makes room for a file and returns where to write it.
#[unsafe(no_mangle)]
pub extern "C" fn upload_buffer(size: usize) -> *mut u8 {
    STATE.with_borrow_mut(|state| {
        state.upload = vec![0; size];
        state.upload.as_mut_ptr()
    })
}

/// Reads the uploaded zip and starts the game. The random numbers depend on the `luck`, of which only the low
/// 16 bits count.
#[unsafe(no_mangle)]
pub extern "C" fn load_rom(luck: u32) -> u32 {
    STATE.with_borrow_mut(|state| {
        let data = std::mem::take(&mut state.upload);
        let playing = state.playing;
        let game = RomSet::from_zip(&data)
            .map_err(|e| e.to_string())
            .and_then(|rom| Game::with_luck(rom, playing, luck as u16).map_err(|e| e.to_string()));
        let result = game.map(|game| state.game = Some(game));
        finish(state, result)
    })
}

/// Advances one frame and draws it.
#[unsafe(no_mangle)]
pub extern "C" fn frame(inputs: u32) -> u32 {
    STATE.with_borrow_mut(|state| {
        let (width, height) = state.view.size();
        state.picture.resize(width * height * 4, 0);
        let result = match &mut state.game {
            Some(game) => {
                let result =
                    game.step(inputs).and_then(|()| game.draw(state.view, &mut state.picture));
                state.sound = game.take_samples();
                result
            }
            None => return finish(state, Err("no ROM loaded".into())),
        };
        finish(state, result.map_err(|e| e.to_string()))
    })
}

/// Chooses who fights and where, as [`Match::choose`]. The computer moves the second one with this
/// level, or nobody does if there is no such level. It can also be [`EVERYONE`](fightnow_core::game::EVERYONE).
/// With [`ARCADE`](fightnow_core::game::ARCADE) as the first one only the level counts.
/// If it is something else, the game starts again.
#[unsafe(no_mangle)]
pub extern "C" fn set_match(one: u32, two: u32, stage: u32, level: u32) -> u32 {
    STATE.with_borrow_mut(|state| {
        let computer = level.try_into().ok().filter(|level| *level <= HARDEST);
        let Some(playing) = Match::choose([one, two], stage, computer) else {
            return finish(state, Err("no such fight".into()));
        };
        state.playing = playing;
        let result = match &mut state.game {
            Some(game) if game.playing() != playing => game.set_match(playing),
            _ => Ok(()),
        };
        finish(state, result.map_err(|e| e.to_string()))
    })
}

/// Starts the game again: in the arcade, from its title.
#[unsafe(no_mangle)]
pub extern "C" fn restart() -> u32 {
    STATE.with_borrow_mut(|state| {
        let playing = state.playing;
        let result = state.game.as_mut().map_or(Ok(()), |game| game.set_match(playing));
        finish(state, result.map_err(|e| e.to_string()))
    })
}

/// Which opponent of the list is playing, from one to 11, or zero if there is no list.
#[unsafe(no_mangle)]
pub extern "C" fn opponent() -> usize {
    STATE.with_borrow(|state| {
        let ladder = state.game.as_ref().and_then(Game::ladder);
        ladder.map_or(0, |ladder| ladder.beaten() + 1)
    })
}

/// Whether the game waits for somebody to press the button to play.
#[unsafe(no_mangle)]
pub extern "C" fn waits_for_start() -> u32 {
    STATE.with_borrow(|state| state.game.as_ref().is_some_and(Game::waits_for_start).into())
}

/// Chooses the wide view, or the original one with a zero, and returns how many columns it has.
#[unsafe(no_mangle)]
pub extern "C" fn set_wide(wide: u32) -> usize {
    STATE.with_borrow_mut(|state| {
        state.view = if wide == 0 { View::Original } else { View::Wide };
        let (width, height) = state.view.size();
        state.picture.resize(width * height * 4, 0);
        if let Some(game) = &state.game
            && let Err(error) = game.draw(state.view, &mut state.picture)
        {
            state.error = error.to_string();
        }
        width
    })
}

/// Where the last picture is, in RGBA: 224 rows, with the columns of [`set_wide`].
#[unsafe(no_mangle)]
pub extern "C" fn picture() -> *const u8 {
    STATE.with_borrow(|state| state.picture.as_ptr())
}

/// Where the sound of the last frame is: one channel of signed 16-bit samples.
#[unsafe(no_mangle)]
pub extern "C" fn sound() -> *const i16 {
    STATE.with_borrow(|state| state.sound.as_ptr())
}

/// How many samples the last frame has. It changes a bit from one to another.
#[unsafe(no_mangle)]
pub extern "C" fn sound_length() -> usize {
    STATE.with_borrow(|state| state.sound.len())
}

/// Samples per second.
#[unsafe(no_mangle)]
pub extern "C" fn sound_rate() -> u32 {
    SAMPLE_RATE
}

/// Where the text of the last error is, in UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn error_text() -> *const u8 {
    STATE.with_borrow(|state| state.error.as_ptr())
}

/// Length of the text of the last error.
#[unsafe(no_mangle)]
pub extern "C" fn error_length() -> usize {
    STATE.with_borrow(|state| state.error.len())
}

/// See [`Game::self_check`]. Returns 0 on error.
#[unsafe(no_mangle)]
pub extern "C" fn self_check() -> u32 {
    STATE.with_borrow_mut(|state| {
        state.game.as_mut().and_then(|game| game.self_check().ok()).unwrap_or(0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bosses_need_the_computer() {
        // In his stage, whatever is asked for.
        assert_eq!(set_match(0, 8, 2, 3), 1);
        assert_eq!(STATE.with_borrow(|s| (s.playing.computer, s.playing.stage)), (Some(3), 8));
        assert_eq!(set_match(0, 8, 8, u32::MAX), 0);
        assert_eq!(set_match(0, 4, 8, u32::MAX), 1);
        assert_eq!(STATE.with_borrow(|s| s.playing.computer), None);
        assert_eq!((set_match(13, 0, 0, 5), waits_for_start()), (1, 0));
        assert_eq!(STATE.with_borrow(|s| (s.playing.arcade, s.playing.computer)), (true, Some(5)));
    }

    #[test]
    fn errors_reach_the_page() {
        assert_eq!(frame(0), 0);
        assert_eq!(STATE.with_borrow(|s| s.error.clone()), "no ROM loaded");
        upload_buffer(10);
        assert_eq!((load_rom(0), opponent()), (0, 0));
        assert_eq!(STATE.with_borrow(|s| s.error.clone()), "not a zip file");
        assert_eq!((self_check(), error_length()), (0, "not a zip file".len()));
    }
}

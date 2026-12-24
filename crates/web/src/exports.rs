//! Functions called from JavaScript. The page fills or reads the buffers they point to.
//! Pointers stop being valid when a function that changes the same buffer is called.
#![allow(unsafe_code)]

use fightnow_core::{
    game::{Game, HARDEST, Match, View},
    mods::Mod,
    rom::RomSet,
    sound::SAMPLE_RATE,
};
use std::cell::RefCell;

#[derive(Default)]
struct State {
    upload: Vec<u8>,
    /// The mods that are on, in their order.
    mods: Vec<Mod>,
    about: String,
    game: Option<Game>,
    playing: Match,
    /// What was asked for, which can wait for a game that has it.
    choice: Option<Choice>,
    view: View,
    picture: Vec<u8>,
    sound: Vec<i16>,
    error: String,
}

/// The arguments of [`set_match`].
#[derive(Debug, Clone, Copy)]
struct Choice {
    players: [u32; 2],
    stage: u32,
    computer: Option<u8>,
}

impl Choice {
    fn playing(self, champion: bool) -> Option<Match> {
        Match::choose(champion, self.players, self.stage, self.computer)
    }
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

/// Whether the uploaded zip is a mod. The file stays there.
#[unsafe(no_mangle)]
pub extern "C" fn is_mod() -> u32 {
    STATE.with_borrow(|state| Mod::is_one(&state.upload).into())
}

/// Reads the uploaded zip as a mod, and turns it on after the others. It counts from the next
/// [`load_rom`] on.
#[unsafe(no_mangle)]
pub extern "C" fn add_mod() -> u32 {
    STATE.with_borrow_mut(|state| {
        let data = std::mem::take(&mut state.upload);
        let result = Mod::from_zip(&data).map_err(|e| e.to_string()).map(|new| {
            state.about = [new.name.as_str(), &new.author, &new.about].join("\n");
            state.mods.push(new);
        });
        finish(state, result)
    })
}

/// Turns all the mods off, from the next [`load_rom`] on.
#[unsafe(no_mangle)]
pub extern "C" fn clear_mods() {
    STATE.with_borrow_mut(|state| state.mods.clear());
}

/// Where the text of the last mod is, in UTF-8: its name, its author and what it does, in three
/// lines.
#[unsafe(no_mangle)]
pub extern "C" fn mod_text() -> *const u8 {
    STATE.with_borrow(|state| state.about.as_ptr())
}

/// Length of [`mod_text`].
#[unsafe(no_mangle)]
pub extern "C" fn mod_length() -> usize {
    STATE.with_borrow(|state| state.about.len())
}

/// Reads the uploaded zip, changes it with the mods and starts the game. The random numbers depend on the `luck`, of which only the low
/// 16 bits count.
#[unsafe(no_mangle)]
pub extern "C" fn load_rom(luck: u32) -> u32 {
    STATE.with_borrow_mut(|state| {
        let data = std::mem::take(&mut state.upload);
        let rom = RomSet::from_zip(&data).and_then(RomSet::playable);
        let game = rom.map_err(|e| e.to_string()).and_then(|mut rom| {
            state.mods.iter().for_each(|one| one.apply(&mut rom));
            let champion = rom.program.is_champion();
            let playing = state.choice.and_then(|choice| choice.playing(champion));
            let playing = playing.unwrap_or_default();
            state.playing = playing;
            Game::with_luck(rom, playing, luck as u16).map_err(|e| e.to_string())
        });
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

/// Whether the game is *Champion Edition*, where everybody can be chosen.
#[unsafe(no_mangle)]
pub extern "C" fn is_champion() -> u32 {
    STATE.with_borrow(|state| state.game.as_ref().is_some_and(Game::is_champion).into())
}

/// Chooses who fights and where, as [`Match::choose`]. The computer moves the second one with this
/// level, or nobody does if there is no such level. It can also be [`EVERYONE`](fightnow_core::game::EVERYONE).
/// With [`ARCADE`](fightnow_core::game::ARCADE) as the first one only the level counts.
/// If it is something else, the game starts again. Without a game, it waits for one that has it.
#[unsafe(no_mangle)]
pub extern "C" fn set_match(one: u32, two: u32, stage: u32, level: u32) -> u32 {
    STATE.with_borrow_mut(|state| {
        let computer = level.try_into().ok().filter(|level| *level <= HARDEST);
        let choice = Choice { players: [one, two], stage, computer };
        let editions = match &state.game {
            Some(game) => vec![game.is_champion()],
            None => vec![false, true],
        };
        let Some(playing) = editions.into_iter().find_map(|champion| choice.playing(champion))
        else {
            return finish(state, Err("no such fight".into()));
        };
        state.choice = Some(choice);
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

/// How many opponents the list has.
#[unsafe(no_mangle)]
pub extern "C" fn opponents() -> usize {
    STATE.with_borrow(|state| {
        let ladder = state.game.as_ref().and_then(Game::ladder);
        ladder.map_or(0, |ladder| ladder.length())
    })
}

/// Which opponent of the list is playing, from one to the last one, or zero if there is no list.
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
    fn the_bosses_need_the_computer_or_champion_edition() {
        // In his stage, whatever is asked for.
        assert_eq!(set_match(0, 8, 2, 3), 1);
        assert_eq!(STATE.with_borrow(|s| (s.playing.computer, s.playing.stage)), (Some(3), 8));
        // Only *Champion Edition* has them for a player, and there may still be no game.
        assert_eq!(set_match(0, 8, 8, u32::MAX), 1);
        assert_eq!(set_match(0, 12, 8, u32::MAX), 0);
        assert_eq!(set_match(0, 4, 8, u32::MAX), 1);
        assert_eq!(STATE.with_borrow(|s| s.playing.computer), None);
        assert_eq!((set_match(13, 0, 0, 5), waits_for_start()), (1, 0));
        assert_eq!(STATE.with_borrow(|s| (s.playing.arcade, s.playing.computer)), (true, Some(5)));
    }

    #[test]
    fn a_mod_is_not_a_rom_set() {
        upload_buffer(10);
        assert_eq!((is_mod(), add_mod()), (0, 0));
        assert_eq!(STATE.with_borrow(|s| s.error.clone()), "not a zip file");
        assert_eq!((STATE.with_borrow(|s| s.mods.len()), mod_length()), (0, 0));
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

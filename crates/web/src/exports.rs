//! Functions called from JavaScript. The page fills or reads the buffers they point to.
//! Pointers stop being valid when a function that changes the same buffer is called.
#![allow(unsafe_code)]

use fightnow_core::{
    alpha::{self, character::Style},
    any::{AnyGame, AnyMatch, AnySet},
    game::{ARCADE, EVERYONE, HARDEST, Match, View},
    mods::Mod,
    rom::{Kind, Variant, is_key},
    smooth::{Look, Smoother, Smoothing},
    training::{Guarding, Options, Order, Room, Stance},
};
use std::cell::RefCell;

#[derive(Default)]
struct State {
    upload: Vec<u8>,
    /// The mods that are on, in their order.
    mods: Vec<Mod>,
    /// The known mistakes of the original are corrected.
    fixes: bool,
    about: String,
    /// Those that came apart from the ROM sets.
    keys: Vec<Vec<u8>>,
    game: Option<AnyGame>,
    /// In the games that came from *Street Fighter II*, and in *Street Fighter Alpha 3*.
    playing: Match,
    alpha: alpha::game::Match,
    /// What was asked for, which can wait for a game that has it.
    choice: Option<Choice>,
    view: View,
    /// The players can go as far as the wide view shows.
    wide_walls: bool,
    /// If this is a training.
    training: Option<Options>,
    look: Look,
    smoother: Smoother,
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
    fn playing(self, variant: Variant) -> Option<Match> {
        Match::choose(variant, self.players, self.stage, self.computer)
    }
}

impl State {
    fn draw(&mut self) -> Result<(), String> {
        let (width, height) = self.view.size();
        self.picture.resize(width * height * 4 * self.look.smoothing.scale().pow(2), 0);
        let Some(game) = &self.game else { return Ok(()) };
        game.draw_smooth(self.view, self.look, &mut self.smoother, &mut self.picture)
            .map_err(|e| e.to_string())
    }
}

impl State {
    /// What was chosen for a game.
    fn chosen(&mut self, kind: Kind) -> AnyMatch {
        let Kind::Street(variant) = kind else { return AnyMatch::Alpha(self.alpha) };
        self.playing = self.choice.and_then(|choice| choice.playing(variant)).unwrap_or_default();
        AnyMatch::Street(self.playing)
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

/// Keeps the uploaded file if it is the key of a ROM set, for the next [`load_rom`]. If it is not, the file stays there.
#[unsafe(no_mangle)]
pub extern "C" fn add_key() -> u32 {
    STATE.with_borrow_mut(|state| {
        if !is_key(&state.upload) {
            return 0;
        }
        let key = std::mem::take(&mut state.upload);
        state.keys.retain(|one| *one != key);
        state.keys.push(key);
        1
    })
}

/// Reads the uploaded zip as a mod, and turns it on after the others. It counts from the next
/// [`load_rom`] on.
#[unsafe(no_mangle)]
pub extern "C" fn add_mod() -> u32 {
    STATE.with_borrow_mut(|state| {
        let data = std::mem::take(&mut state.upload);
        let result = Mod::from_zip(&data).map_err(|e| e.to_string()).map(|new| {
            state.about = [new.name.as_str(), &new.author, &new.about, new.game()].join("\n");
            state.mods.push(new);
        });
        finish(state, result)
    })
}

/// Turns on the mod that comes with the game, which corrects the known mistakes of the original. It counts from the next
/// [`load_rom`] on.
#[unsafe(no_mangle)]
pub extern "C" fn fix_bugs() {
    STATE.with_borrow_mut(|state| state.fixes = true);
}

/// Turns all the mods off, from the next [`load_rom`] on.
#[unsafe(no_mangle)]
pub extern "C" fn clear_mods() {
    STATE.with_borrow_mut(|state| {
        state.mods.clear();
        state.fixes = false;
    });
}

/// Where the text of the last mod is, in UTF-8: its name, its author, what it does and the name of its
/// game, in four lines.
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
        let set = AnySet::from_zip(&data, &state.keys);
        let game = set.map_err(|e| e.to_string()).and_then(|mut set| {
            if state.fixes {
                set.fix_bugs();
            }
            state.mods.iter().for_each(|one| one.apply(&mut set));
            let playing = state.chosen(set.kind());
            AnyGame::new(set, playing, luck as u16).map_err(|e| e.to_string())
        });
        let result = game.map(|mut game| {
            game.widen_walls(state.wide_walls);
            game.set_training(state.training);
            state.game = Some(game);
        });
        finish(state, result)
    })
}

/// Advances one frame and draws it.
#[unsafe(no_mangle)]
pub extern "C" fn frame(inputs: u32) -> u32 {
    STATE.with_borrow_mut(|state| {
        let Some(game) = &mut state.game else {
            return finish(state, Err("no ROM loaded".into()));
        };
        let result = game.step(inputs).map_err(|e| e.to_string());
        state.sound = game.take_samples();
        let result = result.and_then(|()| state.draw());
        finish(state, result)
    })
}

/// Which game it is: *The World Warrior* (0), *Champion Edition* (1), *Super Street Fighter II* (2) or *Street Fighter
/// Alpha 3* (3).
#[unsafe(no_mangle)]
pub extern "C" fn variant() -> u32 {
    STATE.with_borrow(|state| match state.game.as_ref().map(AnyGame::kind) {
        Some(Kind::Alpha(_)) => Variant::ALL.len() as u32,
        Some(Kind::Street(variant)) => variant as u32,
        None => 0,
    })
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
        let variants = match &state.game {
            Some(AnyGame::Street(game)) => vec![game.variant()],
            _ => Variant::ALL.to_vec(),
        };
        let Some(playing) = variants.into_iter().find_map(|variant| choice.playing(variant)) else {
            return finish(state, Err("no such fight".into()));
        };
        state.choice = Some(choice);
        state.playing = playing;
        let result = match &mut state.game {
            Some(AnyGame::Street(game)) if game.playing() != playing => game.set_match(playing),
            _ => Ok(()),
        };
        finish(state, result.map_err(|e| e.to_string()))
    })
}

/// The same in *Street Fighter Alpha 3*: the numbers of both characters, the places of their styles in
/// [`Style::ALL`](fightnow_core::alpha::character::Style::ALL), that of the stage, and the level of the computer, as in
/// [`set_match`]. The second one can also be [`EVERYONE`](fightnow_core::game::EVERYONE), and the first one
/// [`ARCADE`](fightnow_core::game::ARCADE).
#[unsafe(no_mangle)]
pub extern "C" fn set_alpha_match(
    one: u32,
    first: usize,
    two: u32,
    second: usize,
    stage: u32,
    level: u32,
) -> u32 {
    STATE.with_borrow_mut(|state| {
        let small = |number: u32| u8::try_from(number).unwrap_or(u8::MAX);
        let fighter = |one, style| Some((small(one), *Style::ALL.get(style)?));
        let computer = level.try_into().ok().filter(|level| *level <= HARDEST);
        let everyone = two == EVERYONE;
        let two = if everyone { 0 } else { two };
        let playing = fighter(one, first).zip(fighter(two, second)).map(|(first, second)| {
            let stage = if everyone { 0 } else { small(stage) };
            let players = [first, second];
            alpha::game::Match { players, stage, computer, everyone, arcade: false }
        });
        let playing =
            if one == ARCADE { computer.map(alpha::game::Match::arcade) } else { playing };
        let Some(playing) = playing.filter(alpha::game::Match::is_possible) else {
            return finish(state, Err("no such fight".into()));
        };
        state.alpha = playing;
        let result = match &mut state.game {
            Some(AnyGame::Alpha(game)) if game.playing() != playing => game.set_match(playing),
            _ => Ok(()),
        };
        finish(state, result.map_err(|e| e.to_string()))
    })
}

/// Starts a training, or ends it with a 0 in `on`. The others are the places of what the partner does in
/// [`Stance::ALL`] and in [`Guarding::ALL`], that of the room in [`Room::ALL`] after a 0 for the stage, and what is shown
/// over the picture: 1 for the boxes and 2 for the numbers. It can change at any time, and stays for the next games.
#[unsafe(no_mangle)]
pub extern "C" fn set_training(on: u32, stance: usize, guarding: usize, room: usize, shown: u32) {
    STATE.with_borrow_mut(|state| {
        state.training = (on != 0).then(|| Options {
            stance: Stance::ALL.get(stance).copied().unwrap_or_default(),
            guarding: Guarding::ALL.get(guarding).copied().unwrap_or_default(),
            room: room.checked_sub(1).and_then(|room| Room::ALL.get(room)).copied(),
            shows_boxes: shown & 1 != 0,
            shows_data: shown & 2 != 0,
        });
        if let Some(game) = &mut state.game {
            game.set_training(state.training);
        }
    });
}

/// Asks for something in the training, by its place in [`Order::ALL`].
#[unsafe(no_mangle)]
pub extern "C" fn train(order: usize) {
    STATE.with_borrow_mut(|state| {
        if let (Some(game), Some(order)) = (&mut state.game, Order::ALL.get(order)) {
            game.train(*order);
        }
    });
}

/// Starts the game again: in the arcade, from its title.
#[unsafe(no_mangle)]
pub extern "C" fn restart() -> u32 {
    STATE.with_borrow_mut(|state| {
        let kind = state.game.as_ref().map(AnyGame::kind);
        let playing = state.chosen(kind.unwrap_or_default());
        let result = state.game.as_mut().map_or(Ok(()), |game| game.set_match(playing));
        finish(state, result.map_err(|e| e.to_string()))
    })
}

/// How many opponents the list has.
#[unsafe(no_mangle)]
pub extern "C" fn opponents() -> usize {
    STATE.with_borrow(|state| {
        let opponents = state.game.as_ref().and_then(AnyGame::opponents);
        opponents.map_or(0, |(_, length)| length)
    })
}

/// Which opponent of the list is playing, from one to the last one, or zero if there is no list.
#[unsafe(no_mangle)]
pub extern "C" fn opponent() -> usize {
    STATE.with_borrow(|state| {
        let opponents = state.game.as_ref().and_then(AnyGame::opponents);
        opponents.map_or(0, |(beaten, _)| beaten + 1)
    })
}

/// Whether this player, who does not play, can come with the button to play.
#[unsafe(no_mangle)]
pub extern "C" fn is_invited(player: usize) -> u32 {
    STATE.with_borrow(|state| {
        state.game.as_ref().is_some_and(|game| player < 2 && game.is_invited(player)).into()
    })
}

/// Whether the game waits for somebody to press the button to play.
#[unsafe(no_mangle)]
pub extern "C" fn waits_for_start() -> u32 {
    STATE.with_borrow(|state| state.game.as_ref().is_some_and(AnyGame::waits_for_start).into())
}

/// Chooses the original view with a 0, the wide one with a 1, or with a 2 also that the players can go as far as it shows, and how its edges are smoothed, by the
/// place in [`Smoothing::ALL`], whether there are transparent things, and whether the fighters move between their drawings. Returns how many columns the picture has.
#[unsafe(no_mangle)]
pub extern "C" fn set_view(wide: u32, smoothing: usize, blends: u32, between: u32) -> usize {
    STATE.with_borrow_mut(|state| {
        state.view = if wide == 0 { View::Original } else { View::Wide };
        state.wide_walls = wide == 2;
        if let Some(game) = &mut state.game {
            game.widen_walls(state.wide_walls);
        }
        let smoothing = Smoothing::ALL.get(smoothing).copied().unwrap_or_default();
        state.look = Look { smoothing, blends: blends != 0, between: between != 0 };
        if let Err(error) = state.draw() {
            state.error = error;
        }
        state.view.size().0 * smoothing.scale()
    })
}

/// Where the last picture is, in RGBA, with the columns of [`set_view`]. It has 224 rows, or more in
/// the same proportion.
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

/// Samples per second, or zero without a game.
#[unsafe(no_mangle)]
pub extern "C" fn sound_rate() -> u32 {
    STATE.with_borrow(|state| state.game.as_ref().map_or(0, |game| game.sound_format().rate))
}

/// How many speakers the samples are for. Each one has one of them by turns.
#[unsafe(no_mangle)]
pub extern "C" fn sound_channels() -> u32 {
    STATE.with_borrow(|state| state.game.as_ref().map_or(0, |game| game.sound_format().channels))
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
        assert_eq!(set_match(0, EVERYONE, 8, u32::MAX), 0);
        // Cammy and T. Hawk in the stage of Dee Jay, which only one of the games has.
        assert_eq!(set_match(12, 13, 19, u32::MAX), 1);
        assert_eq!(set_match(0, 4, 8, u32::MAX), 1);
        assert_eq!(STATE.with_borrow(|s| s.playing.computer), None);
        assert_eq!((set_match(ARCADE, 0, 0, 5), waits_for_start()), (1, 0));
        assert_eq!(STATE.with_borrow(|s| (s.playing.arcade, s.playing.computer)), (true, Some(5)));
    }

    #[test]
    fn smooth_pictures_can_be_larger() {
        let size = || STATE.with_borrow(|s| s.picture.len());
        assert_eq!((set_view(0, 0, 0, 0), size()), (384, 384 * 224 * 4));
        assert_eq!((set_view(0, 1, 1, 1), size()), (384, 384 * 224 * 4));
        assert_eq!((set_view(1, 3, 0, 0), size()), (1536, 1536 * 672 * 4));
        assert_eq!((set_view(1, 9, 0, 0), STATE.with_borrow(|s| s.wide_walls)), (512, false));
        assert_eq!((set_view(2, 0, 0, 0), STATE.with_borrow(|s| s.wide_walls)), (512, true));
        assert_eq!((set_view(0, 0, 0, 0), STATE.with_borrow(|s| s.wide_walls)), (384, false));
    }

    #[test]
    fn a_mod_is_not_a_rom_set() {
        upload_buffer(10);
        assert_eq!((is_mod(), add_mod()), (0, 0));
        assert_eq!(STATE.with_borrow(|s| s.error.clone()), "not a zip file");
        assert_eq!((STATE.with_borrow(|s| s.mods.len()), mod_length()), (0, 0));
    }

    #[test]
    fn the_mod_of_the_game_goes_off_with_the_others() {
        fix_bugs();
        assert!(STATE.with_borrow(|s| s.fixes));
        clear_mods();
        assert!(!STATE.with_borrow(|s| s.fixes));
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

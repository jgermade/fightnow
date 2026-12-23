//! The menu, over the game. It is only text: here it is decided what it says and does, and not
//! how it is drawn.

use crate::{
    controls::{ACTIONS, Device, FIRST_ATTACK, PadButton},
    settings::Settings,
};
use fightnow_core::{
    fight::Rank,
    game::{BOSSES, CHARACTERS, EVERYONE, HARDEST, STAGES},
};
use sdl3::keyboard::Scancode;

/// Letters that fit in the screen, across and down.
pub const SIZE: (usize, usize) = (48, 28);

/// How the menu is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}

/// What the menu cannot do by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Request {
    Play,
    Restart,
    ChooseRom,
    Quit,
}

/// A piece of text: where it goes, and whether it is the chosen one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Text {
    pub at: (usize, usize),
    pub text: String,
    pub chosen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Play,
    Restart,
    /// The game of the arcade, or a single fight.
    Game,
    Players,
    /// The character of a player.
    Character(usize),
    /// How well the computer plays.
    Level,
    Stage,
    Controls,
    Volume,
    Fullscreen,
    Wide,
    Rom,
    Quit,
}

/// Each one with its row of the screen.
const ITEMS: [(Item, usize); 14] = [
    (Item::Play, 3),
    (Item::Restart, 4),
    (Item::Game, 5),
    (Item::Players, 6),
    (Item::Character(0), 7),
    (Item::Character(1), 8),
    (Item::Level, 9),
    (Item::Stage, 10),
    (Item::Controls, 12),
    (Item::Volume, 13),
    (Item::Fullscreen, 14),
    (Item::Wide, 15),
    (Item::Rom, 17),
    (Item::Quit, 19),
];
/// Names of the characters, by their numbers. The stages have the numbers of their owners.
const NAMES: [&str; 12] = [
    "Ryu", "E. Honda", "Blanka", "Guile", "Ken", "Chun-Li", "Zangief", "Dhalsim", "M. Bison",
    "Sagat", "Balrog", "Vega",
];
const VOLUME_STEP: u32 = 10;

/// Rows of the page of the controls after the [`ACTIONS`].
const RESET: usize = ACTIONS.len();
const BACK: usize = RESET + 1;

/// The menu.
#[derive(Debug, Clone, Default)]
pub struct Menu {
    /// The page of the controls, with its row and its column, if it is open.
    controls: Option<(usize, usize)>,
    /// Row of the main page.
    row: usize,
    /// The next thing that is pressed is for this action.
    waiting: Option<(Device, usize)>,
    /// Something that went wrong.
    pub message: String,
}

fn name(number: u32) -> &'static str {
    NAMES.get(number as usize).copied().unwrap_or("?")
}

/// The next number of a list, or the previous one.
fn next(numbers: &[u32], now: u32, back: bool) -> u32 {
    let place = numbers.iter().position(|number| *number == now).unwrap_or(0);
    let step = if back { numbers.len() - 1 } else { 1 };
    numbers[(place + step) % numbers.len()]
}

impl Menu {
    /// Opens it at the start.
    pub fn open(&mut self) {
        *self = Self { message: core::mem::take(&mut self.message), ..Self::default() };
    }

    /// A key, before it is used to go around the menu. Returns whether it was for an action.
    pub fn key(&mut self, key: Scancode, settings: &mut Settings) -> bool {
        let Some((device, action)) = self.waiting else { return false };
        match (key, device) {
            (Scancode::Escape, _) => self.waiting = None,
            (Scancode::F11, _) => {}
            (_, Device::Keys(set)) => {
                settings.controls.set_key(set, action, key);
                self.waiting = None;
            }
            _ => {}
        }
        true
    }

    /// The same with a button of a gamepad.
    pub fn button(&mut self, button: PadButton, settings: &mut Settings) -> bool {
        let Some((device, action)) = self.waiting else { return false };
        if let Device::Pad(pad) = device
            && button.is_free()
        {
            settings.controls.set_button(pad, action, button);
            self.waiting = None;
        }
        true
    }

    /// Goes around the menu, with some gamepads connected.
    pub fn press(&mut self, press: Press, settings: &mut Settings, pads: usize) -> Option<Request> {
        if self.waiting.is_some() {
            return None;
        }
        if let Some((row, column)) = &mut self.controls {
            match press {
                Press::Up => *row = (*row + BACK) % (BACK + 1),
                Press::Down => *row = (*row + 1) % (BACK + 1),
                Press::Left | Press::Right => *column = 1 - *column,
                Press::Back => self.controls = None,
                Press::Accept if *row == RESET => settings.controls.reset(),
                Press::Accept if *row == BACK => self.controls = None,
                Press::Accept => {
                    let (_, device) = settings.controls.devices(pads)[*column];
                    if matches!(device, Device::Keys(_)) || *row >= FIRST_ATTACK {
                        self.waiting = Some((device, *row));
                    }
                }
            }
            return None;
        }
        let (item, _) = ITEMS[self.row];
        match (press, item) {
            (Press::Up, _) => self.row = (self.row + ITEMS.len() - 1) % ITEMS.len(),
            (Press::Down, _) => self.row = (self.row + 1) % ITEMS.len(),
            (Press::Back, _) | (Press::Accept, Item::Play) => return Some(Request::Play),
            (_, Item::Game) => settings.arcade ^= true,
            (_, Item::Players) => settings.change_players(),
            // They are chosen in the game.
            (_, Item::Character(_) | Item::Stage) if settings.arcade => {}
            (_, Item::Character(player)) => {
                let plays = player == 1 && !settings.controls.two;
                let bosses = if plays { BOSSES.as_slice() } else { &[] };
                let everyone = plays.then_some(EVERYONE);
                let one = CHARACTERS.iter().chain(bosses).map(|one| one.index.into());
                let mut numbers: Vec<_> = everyone.into_iter().chain(one).collect();
                // The computer leaves player 1 as they are.
                numbers.retain(|number| !plays || *number != settings.characters[0]);
                let chosen = next(&numbers, settings.characters[player], press == Press::Left);
                settings.set_character(player, chosen);
            }
            (_, Item::Level) => {
                let levels: Vec<_> = (0..=HARDEST.into()).collect();
                let level = next(&levels, settings.level.into(), press == Press::Left);
                settings.level = level as u8;
            }
            (_, Item::Stage) if settings.has_own_stage() => {}
            (_, Item::Stage) => {
                settings.stage = next(&STAGES, settings.stage, press == Press::Left);
            }
            (_, Item::Fullscreen) => settings.fullscreen ^= true,
            (_, Item::Wide) => settings.wide ^= true,
            (Press::Left, Item::Volume) => {
                settings.volume = settings.volume.saturating_sub(VOLUME_STEP);
            }
            (Press::Right, Item::Volume) => {
                settings.volume = (settings.volume + VOLUME_STEP).min(100);
            }
            (Press::Accept, Item::Restart) => return Some(Request::Restart),
            (Press::Accept, Item::Controls) => self.controls = Some((0, 0)),
            (Press::Accept, Item::Rom) => return Some(Request::ChooseRom),
            (Press::Accept, Item::Quit) => return Some(Request::Quit),
            _ => {}
        }
        None
    }

    /// What it says.
    pub fn texts(&self, settings: &Settings, pads: usize, has_rom: bool) -> Vec<Text> {
        let mut texts = Vec::new();
        let mut put = |x, y, text: String, chosen| texts.push(Text { at: (x, y), text, chosen });
        if let Some((row, column)) = self.controls {
            put(2, 2, "CONTROLS".into(), false);
            for (i, (player, device)) in settings.controls.devices(pads).into_iter().enumerate() {
                let x = 17 + 16 * i;
                let who = if settings.arcade {
                    format!("Player {}", player + 1)
                } else {
                    name(settings.characters[player]).into()
                };
                put(x, 4, who, false);
                let kind = if matches!(device, Device::Pad(_)) { "gamepad" } else { "keyboard" };
                put(x, 5, kind.into(), false);
                for action in 0..ACTIONS.len() {
                    let name = if self.waiting == Some((device, action)) {
                        "Press..".into()
                    } else {
                        settings.controls.name(device, action)
                    };
                    let name = name.chars().take(15).collect();
                    put(x, 7 + action, name, (row, column) == (action, i));
                }
            }
            for (i, (name, _)) in ACTIONS.iter().enumerate() {
                put(2, 7 + i, (*name).into(), false);
            }
            put(2, 18, "Default controls".into(), row == RESET);
            put(2, 20, "Done".into(), row == BACK);
            let help = match self.waiting {
                Some((Device::Keys(_), _)) => "Press the new key. Escape: leave it",
                Some(_) => "Press the new button. Escape: leave it",
                None => "Arrows and Enter: change. Escape: go back",
            };
            put(2, 25, help.into(), false);
            return texts;
        }
        put(2, 2, "FIGHTNOW".into(), false);
        for (i, (item, y)) in ITEMS.into_iter().enumerate() {
            let text = match item {
                Item::Play if has_rom => "Play".into(),
                Item::Play => "Play (choose the ROM set first)".into(),
                Item::Restart => "Start again".into(),
                Item::Game if settings.arcade => "Game: the arcade, from the title".into(),
                Item::Game => "Game: choose who fights here".into(),
                Item::Character(player) if settings.arcade => {
                    let who =
                        if player == 1 && !settings.controls.two { "Computer" } else { "Player" };
                    let number =
                        if who == "Player" { format!(" {}", player + 1) } else { String::new() };
                    format!("{who}{number}: chosen in the game")
                }
                Item::Stage if settings.arcade => "Stage: that of each opponent".into(),
                Item::Players if settings.controls.two => "Players: two".into(),
                Item::Players => "Players: one, against the computer".into(),
                Item::Character(1) if settings.characters[1] == EVERYONE => {
                    "Computer: everyone, as in the arcade".into()
                }
                Item::Character(1) if !settings.controls.two => {
                    format!("Computer: {}", name(settings.characters[1]))
                }
                Item::Character(player) => {
                    format!("Player {}: {}", player + 1, name(settings.characters[player]))
                }
                Item::Level if settings.controls.two && !settings.arcade => {
                    "Level: only for the computer".into()
                }
                Item::Level if settings.level == Rank::USUAL => {
                    format!("Level: {} (as in the arcade)", settings.level)
                }
                Item::Level => format!("Level: {} of {HARDEST}", settings.level),
                Item::Stage if settings.characters[1] == EVERYONE => {
                    "Stage: that of each opponent".into()
                }
                Item::Stage if settings.has_own_stage() => {
                    format!("Stage: {}'s, as in the arcade", name(settings.characters[1]))
                }
                Item::Stage => format!("Stage: {}'s", name(settings.stage)),
                Item::Controls => "Controls".into(),
                Item::Volume => format!("Volume: {}", settings.volume),
                Item::Fullscreen if settings.fullscreen => "Full screen: yes".into(),
                Item::Fullscreen => "Full screen: no".into(),
                Item::Wide if settings.wide => "Wide view: yes (16:9)".into(),
                Item::Wide => "Wide view: no (as in the arcade)".into(),
                Item::Rom => "Choose the ROM set".into(),
                Item::Quit => "Quit".into(),
            };
            put(2, y, text, i == self.row);
        }
        for (y, line) in (21..25).zip(wrap(&self.message, SIZE.0 - 4)) {
            put(2, y, line, false);
        }
        put(2, 25, "Arrows and Enter: change. Escape: play".into(), false);
        texts
    }
}

/// Cuts a text in lines, by its spaces when it can.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for word in text.split_whitespace() {
        // Only the first half of ASCII can be drawn.
        let letters: Vec<_> =
            word.chars().map(|letter| if letter.is_ascii() { letter } else { '?' }).collect();
        for part in letters.chunks(width) {
            let part: String = part.iter().collect();
            match lines.last_mut() {
                Some(line) if String::len(line) + 1 + part.len() <= width => {
                    line.push(' ');
                    line.push_str(&part);
                }
                _ => lines.push(part),
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(menu: &Menu, settings: &Settings) -> Vec<String> {
        let texts = menu.texts(settings, 0, true).into_iter();
        texts.filter(|text| text.chosen).map(|text| text.text).collect()
    }

    fn quick() -> Settings {
        Settings { arcade: false, ..Settings::default() }
    }

    #[test]
    fn in_the_arcade_the_characters_are_chosen_in_the_game() {
        let (mut menu, mut settings) = (Menu { row: 4, ..Menu::default() }, Settings::default());
        menu.press(Press::Right, &mut settings, 0);
        assert_eq!(chosen(&menu, &settings), ["Player 1: chosen in the game"]);
        assert_eq!(settings, Settings::default());
        menu.row = 2;
        menu.press(Press::Accept, &mut settings, 0);
        assert_eq!(chosen(&menu, &settings), ["Game: choose who fights here"]);
        assert!(!settings.playing().arcade);
    }

    #[test]
    fn goes_around_the_main_page() {
        let (mut menu, mut settings) = (Menu::default(), Settings::default());
        assert_eq!(chosen(&menu, &settings), ["Play"]);
        let mut press = |menu: &mut Menu, press| menu.press(press, &mut settings, 0);
        assert_eq!(press(&mut menu, Press::Accept), Some(Request::Play));
        press(&mut menu, Press::Down);
        assert_eq!(press(&mut menu, Press::Accept), Some(Request::Restart));
        (0..2).for_each(|_| assert_eq!(press(&mut menu, Press::Up), None));
        assert_eq!(press(&mut menu, Press::Accept), Some(Request::Quit));
        (0..3).for_each(|_| assert_eq!(press(&mut menu, Press::Down), None));
        press(&mut menu, Press::Right);
        press(&mut menu, Press::Down);
        press(&mut menu, Press::Right);
        press(&mut menu, Press::Down);
        (0..4).for_each(|_| assert_eq!(press(&mut menu, Press::Right), None));
        press(&mut menu, Press::Down);
        (0..2).for_each(|_| assert_eq!(press(&mut menu, Press::Left), None));
        (0..2).for_each(|_| assert_eq!(press(&mut menu, Press::Down), None));
        press(&mut menu, Press::Right);
        (0..2).for_each(|_| assert_eq!(press(&mut menu, Press::Down), None));
        (0..3).for_each(|_| assert_eq!(press(&mut menu, Press::Left), None));
        assert_eq!((settings.controls.two, settings.volume), (true, 70));
        // Player 1 takes Ken from player 2, who then goes from Guile to E. Honda.
        assert_eq!((settings.characters, settings.stage), ([4, 1], STAGES[1]));
        assert_eq!(chosen(&menu, &settings), ["Volume: 70"]);
    }

    #[test]
    fn the_computer_has_a_level_and_the_bosses() {
        let (mut menu, mut settings) = (Menu { row: 5, ..Menu::default() }, quick());
        assert_eq!(chosen(&menu, &settings), ["Computer: everyone, as in the arcade"]);
        menu.row = 7;
        menu.press(Press::Right, &mut settings, 0);
        assert_eq!(chosen(&menu, &settings), ["Stage: that of each opponent"]);
        menu.row = 5;
        // Nobody fights against themselves.
        (0..8).for_each(|_| assert_eq!(menu.press(Press::Right, &mut settings, 0), None));
        assert_eq!(chosen(&menu, &settings), ["Computer: M. Bison"]);
        // A boss does not leave his stage.
        menu.row = 7;
        menu.press(Press::Right, &mut settings, 0);
        assert_eq!(chosen(&menu, &settings), ["Stage: M. Bison's, as in the arcade"]);
        assert_eq!((settings.stage, settings.playing().stage), (0, 8));
        menu.row = 5;
        menu.press(Press::Down, &mut settings, 0);
        assert_eq!(chosen(&menu, &settings), ["Level: 3 (as in the arcade)"]);
        (0..4).for_each(|_| assert_eq!(menu.press(Press::Left, &mut settings, 0), None));
        assert_eq!(chosen(&menu, &settings), ["Level: 7 of 7"]);
        menu.row = 3;
        menu.press(Press::Accept, &mut settings, 0);
        menu.row = 5;
        assert_eq!(chosen(&menu, &settings), ["Player 2: Ken"]);
    }

    #[test]
    fn changes_a_key_and_a_button() {
        let (mut menu, mut settings) = (Menu::default(), Settings::default());
        menu.controls = Some((4, 0));
        assert_eq!(chosen(&menu, &settings), ["A"]);
        assert!(!menu.key(Scancode::T, &mut settings));
        menu.press(Press::Accept, &mut settings, 0);
        assert_eq!(chosen(&menu, &settings), ["Press.."]);
        // A button is not a key.
        assert!(menu.button(PadButton::LeftTrigger, &mut settings));
        assert!(menu.key(Scancode::T, &mut settings));
        assert_eq!(chosen(&menu, &settings), ["T"]);
        menu.press(Press::Right, &mut settings, 0);
        menu.press(Press::Accept, &mut settings, 0);
        assert!(menu.key(Scancode::T, &mut settings));
        assert!(menu.button(PadButton::LeftTrigger, &mut settings));
        assert_eq!(chosen(&menu, &settings), ["LT"]);
        // The directions of a gamepad cannot be changed.
        menu.controls = Some((0, 1));
        menu.press(Press::Accept, &mut settings, 0);
        assert_eq!(menu.waiting, None);
        menu.controls = Some((RESET, 1));
        menu.press(Press::Accept, &mut settings, 0);
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn everything_fits() {
        let mut settings = Settings::default();
        let mut menu = Menu { message: "word ".repeat(200) + &"é".repeat(90), ..Menu::default() };
        for two in [false, true] {
            settings.controls.two = two;
            for controls in [None, Some((3, 0))] {
                menu.controls = controls;
                for text in menu.texts(&settings, 0, false) {
                    assert!(
                        text.at.0 + text.text.len() <= SIZE.0 && text.at.1 < SIZE.1,
                        "{text:?}"
                    );
                }
            }
        }
        assert_eq!(wrap("one two  three", 7), ["one two", "three"]);
        assert_eq!(wrap("/very/long", 5), ["/very", "/long"]);
    }
}

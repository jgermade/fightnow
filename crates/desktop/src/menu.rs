//! The menu, over the game. It is only text: here it is decided what it says and does, and not
//! how it is drawn.

use crate::{
    controls::{ACTIONS, Device, FIRST_ATTACK, PadButton},
    mods::Listed,
    settings::Settings,
};
use fightnow_core::{
    alpha::{self, character::Style as Fighting},
    fight::Character,
    game::{EVERYONE, HARDEST},
    smooth::Smoothing,
    training::{Guarding, Room, Stance},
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
    /// Leaves only the chosen option, to see the picture.
    Picture,
}

/// What the menu cannot do by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Request {
    Play,
    Restart,
    ChooseRom,
    /// To choose the file of another mod.
    AddMod,
    Quit,
}

/// What a text is, for its color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// With letters of twice the size.
    Title,
    Normal,
    /// The name of the chosen option, over a bar.
    Chosen,
    /// What is chosen, a value that is not the usual one, or something to look at.
    Bright,
    /// What helps to read the rest.
    Faint,
}

/// Which side of its place a text keeps, as its letters are narrower than what is taken for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Side {
    Left,
    Middle,
    Right,
    /// The middle of the screen, without the half letter that its place can be off.
    Screen,
}

/// A piece of text, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Text {
    pub at: (usize, usize),
    pub text: String,
    pub style: Style,
    pub side: Side,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Main,
    Game,
    Picture,
    Controls,
    Mods,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Play,
    Restart,
    Open(Page),
    Rom,
    Quit,
    /// The game of the arcade, a single fight or a training.
    Game,
    Players,
    /// What the partner of the training does, and when it guards.
    Partner,
    Guarding,
    /// What is seen instead of the stage.
    Room,
    Boxes,
    Data,
    /// The character of a player.
    Character(usize),
    /// How a character fights, in *Street Fighter Alpha 3*.
    Fighting(usize),
    /// How well the computer plays.
    Level,
    Stage,
    Volume,
    Fullscreen,
    Wide,
    Walls,
    Smooth,
    Blend,
    Between,
    /// One of the mods, by its place.
    Mod(usize),
    AddMod,
}

/// Names of the characters, by their numbers. The stages have the numbers of their owners.
const NAMES: [&str; 16] = [
    "Ryu", "E. Honda", "Blanka", "Guile", "Ken", "Chun-Li", "Zangief", "Dhalsim", "M. Bison",
    "Sagat", "Balrog", "Vega", "Cammy", "T. Hawk", "Fei Long", "Dee Jay",
];
/// Those of *Street Fighter Alpha 3*, which are also those of the stages.
const ALPHA_NAMES: [&str; 32] = [
    "Ryu", "Ken", "Akuma", "Charlie", "Chun-Li", "Adon", "Sodom", "Guy", "Birdie", "Rose",
    "M. Bison", "Sagat", "Dan", "Sakura", "Rolento", "Dhalsim", "Zangief", "Gen", "?", "?", "?",
    "Balrog", "Cammy", "?", "E. Honda", "Blanka", "R. Mika", "Cody", "Vega", "Karin", "Juni",
    "Juli",
];
const VOLUME_STEP: u32 = 10;

/// Rows of the page of the controls after the [`ACTIONS`].
const RESET: usize = ACTIONS.len();
const BACK: usize = RESET + 1;

/// The middle of the values of the options.
const VALUES: usize = 33;
/// Letters of the name of an option, and how many options are seen at once.
const LONGEST_NAME: usize = 20;
const SEEN: usize = 7;

/// The menu.
#[derive(Debug, Clone, Default)]
pub struct Menu {
    page: Page,
    /// What is chosen in the page: its row, and its column in the one of the controls.
    row: usize,
    column: usize,
    /// Only the chosen option is seen, over the picture.
    pub bar: bool,
    /// The next thing that is pressed is for this action.
    waiting: Option<(Device, usize)>,
    /// Something that went wrong.
    pub message: String,
    /// There is a game to play.
    pub has_game: bool,
    /// The game starts again with what was chosen.
    pub changed: bool,
    /// The opponent of now, of how many.
    pub opponent: Option<(usize, usize)>,
    /// It is being used with a gamepad.
    pub pad: bool,
    /// Those that there are.
    pub mods: Vec<Listed>,
}

fn name(number: u32) -> &'static str {
    NAMES.get(number as usize).copied().unwrap_or("?")
}

/// The next one of a list, or the previous one.
fn one_more<T: Copy + PartialEq>(all: &[T], now: T, back: bool) -> T {
    let place = all.iter().position(|one| *one == now).unwrap_or(0);
    let step = if back { all.len() - 1 } else { 1 };
    all[(place + step) % all.len()]
}

/// The same with the numbers of the original.
fn next(numbers: &[u32], now: u32, back: bool) -> u32 {
    one_more(numbers, now, back)
}

/// The characters of *Street Fighter Alpha 3*, and their stages.
fn alpha_numbers() -> Vec<u32> {
    alpha::game::CHARACTERS.map(u32::from).to_vec()
}

fn alpha_name(number: u8) -> &'static str {
    ALPHA_NAMES.get(usize::from(number)).copied().unwrap_or("?")
}

impl Menu {
    /// Opens it at the start.
    pub fn open(&mut self) {
        self.go(Page::Main);
    }

    /// Opens the page of the mods in one of them.
    pub fn show_mod(&mut self, file: &str) {
        self.go(Page::Mods);
        self.row = self.mods.iter().position(|one| one.file == file).unwrap_or(0);
    }

    fn go(&mut self, page: Page) {
        (self.page, self.row, self.column, self.bar) = (page, 0, 0, false);
    }

    fn back(&mut self) {
        let from = self.page;
        self.go(Page::Main);
        let items = self.items(&Settings::default());
        self.row = items.iter().position(|item| *item == Item::Open(from)).unwrap_or(0);
    }

    /// What can be chosen in the page. That of the controls is another thing.
    fn items(&self, settings: &Settings) -> Vec<Item> {
        match self.page {
            Page::Main => {
                let pages = [Page::Game, Page::Picture, Page::Controls, Page::Mods].map(Item::Open);
                let play: &[_] =
                    if self.has_game { &[Item::Play, Item::Restart] } else { &[Item::Rom] };
                let rom = self.has_game.then_some(Item::Rom);
                play.iter().copied().chain(pages).chain(rom).chain([Item::Quit]).collect()
            }
            // In the arcade the characters are chosen in the game.
            Page::Game if settings.arcade => vec![Item::Game, Item::Players, Item::Level],
            Page::Game if settings.is_alpha => {
                let first = [Item::Character(0), Item::Fighting(0)];
                let style = (!settings.has_alpha_everyone()).then_some(Item::Fighting(1));
                let level = settings.has_computer().then_some(Item::Level);
                let second = [Item::Character(1)].into_iter().chain(style).chain(level);
                Self::around(settings, first.into_iter().chain(second).chain([Item::Stage]))
            }
            Page::Game => {
                let level = settings.has_computer().then_some(Item::Level);
                let first = [Item::Character(0), Item::Character(1)];
                Self::around(settings, first.into_iter().chain(level).chain([Item::Stage]))
            }
            Page::Picture => {
                let walls = settings.wide.then_some(Item::Walls);
                let rest =
                    [Item::Smooth, Item::Blend, Item::Between, Item::Fullscreen, Item::Volume];
                [Item::Wide].into_iter().chain(walls).chain(rest).collect()
            }
            Page::Mods => (0..self.mods.len()).map(Item::Mod).chain([Item::AddMod]).collect(),
            Page::Controls => Vec::new(),
        }
    }

    /// What goes before and after who fights and where.
    fn around(settings: &Settings, fight: impl Iterator<Item = Item>) -> Vec<Item> {
        if !settings.is_training() {
            return [Item::Game, Item::Players].into_iter().chain(fight).collect();
        }
        let guarding = (settings.training.stance != Stance::Free).then_some(Item::Guarding);
        let first = [Item::Game, Item::Partner].into_iter().chain(guarding);
        first.chain(fight).chain([Item::Room, Item::Boxes, Item::Data]).collect()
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
        if self.page == Page::Controls {
            let (row, column) = (&mut self.row, &mut self.column);
            match press {
                Press::Up => *row = (*row + BACK) % (BACK + 1),
                Press::Down => *row = (*row + 1) % (BACK + 1),
                Press::Left | Press::Right => *column = 1 - *column,
                Press::Back => self.back(),
                Press::Picture => {}
                Press::Accept if *row == RESET => settings.controls.reset(),
                Press::Accept if *row == BACK => self.back(),
                Press::Accept => {
                    let (_, device) = settings.controls.devices(pads)[*column];
                    if matches!(device, Device::Keys(_)) || *row >= FIRST_ATTACK {
                        self.waiting = Some((device, *row));
                    }
                }
            }
            return None;
        }
        let items = self.items(settings);
        let count = items.len();
        match (press, items[self.row.min(count - 1)]) {
            (Press::Up, _) => self.row = (self.row + count - 1) % count,
            (Press::Down, _) => self.row = (self.row + 1) % count,
            (Press::Picture, _) => self.bar = self.page == Page::Picture && !self.bar,
            (Press::Back, _) if self.bar => self.bar = false,
            (Press::Back, _) if self.page != Page::Main => self.back(),
            (Press::Back, _) | (Press::Accept, Item::Play) => return Some(Request::Play),
            (Press::Accept, Item::Restart) => return Some(Request::Restart),
            (Press::Accept, Item::Open(page)) => self.go(page),
            (Press::Accept, Item::Rom) => return Some(Request::ChooseRom),
            (Press::Accept, Item::AddMod) => return Some(Request::AddMod),
            (_, Item::Mod(place)) => self.change_mod(place, settings),
            (Press::Accept, Item::Quit) => return Some(Request::Quit),
            (_, Item::Game) => {
                let modes = [(true, false), (false, false), (false, true)];
                let now = (settings.arcade, settings.is_training());
                let (arcade, trains) = one_more(&modes, now, press == Press::Left);
                settings.play_mode(arcade, trains);
            }
            (_, Item::Partner) => {
                let free = [(Stance::Free, false), (Stance::Free, true)];
                let still = [Stance::Stand, Stance::Crouch, Stance::Jump].map(|one| (one, false));
                let now = (settings.training.stance, settings.controls.two);
                let all = [&still[..], &free].concat();
                let (stance, two) = one_more(&all, now, press == Press::Left);
                settings.choose_partner(stance, two);
            }
            (_, Item::Guarding) => {
                let guarding = &mut settings.training.guarding;
                *guarding = one_more(&Guarding::ALL, *guarding, press == Press::Left);
            }
            (_, Item::Room) => {
                let rooms: Vec<_> = [None].into_iter().chain(Room::ALL.map(Some)).collect();
                let room = &mut settings.training.room;
                *room = one_more(&rooms, *room, press == Press::Left);
            }
            (_, Item::Boxes) => settings.training.shows_boxes ^= true,
            (_, Item::Data) => settings.training.shows_data ^= true,
            (_, Item::Players) => settings.change_players(),
            (_, Item::Character(player)) if settings.is_alpha => {
                let can_be_all = player == 1 && settings.can_have_everyone();
                let everyone = can_be_all.then_some(EVERYONE);
                let numbers: Vec<_> = everyone.into_iter().chain(alpha_numbers()).collect();
                let now = &mut settings.alpha.players[player].0;
                let is_all = can_be_all && settings.alpha.everyone;
                let number = if is_all { EVERYONE } else { (*now).into() };
                let chosen = next(&numbers, number, press == Press::Left);
                if can_be_all {
                    settings.alpha.everyone = chosen == EVERYONE;
                }
                if chosen != EVERYONE {
                    *now = chosen as u8;
                }
            }
            (_, Item::Fighting(player)) => {
                let style = &mut settings.alpha.players[player].1;
                let change = if press == Press::Left { Fighting::ALL.len() - 1 } else { 1 };
                *style = Fighting::ALL[(*style as usize + change) % Fighting::ALL.len()];
            }
            (_, Item::Stage) if settings.is_alpha && settings.has_alpha_everyone() => {}
            (_, Item::Stage) if settings.is_alpha => {
                let stage = &mut settings.alpha.stage;
                *stage = next(&alpha_numbers(), (*stage).into(), press == Press::Left) as u8;
            }
            (_, Item::Character(player)) => {
                let plays = player == 1 && settings.has_computer();
                let number = |one: Character| u32::from(one.index);
                let mut numbers: Vec<_> = (plays && settings.can_have_everyone())
                    .then_some(EVERYONE)
                    .into_iter()
                    .collect();
                if plays {
                    numbers.extend(settings.variant.opponents().map(number));
                } else {
                    numbers.extend(settings.variant.characters().map(number));
                }
                // The computer leaves player 1 as they are.
                numbers.retain(|number| {
                    settings.variant.has_mirrors() || !plays || *number != settings.characters[0]
                });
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
                let stages: Vec<_> = settings.variant.stages().collect();
                settings.stage = next(&stages, settings.stage, press == Press::Left);
            }
            (_, Item::Fullscreen) => settings.fullscreen ^= true,
            (_, Item::Wide) => settings.wide ^= true,
            (_, Item::Walls) => settings.wide_walls ^= true,
            (_, Item::Blend) => settings.blends ^= true,
            (_, Item::Between) => settings.between ^= true,
            (_, Item::Smooth) => {
                let change = if press == Press::Left { Smoothing::ALL.len() - 1 } else { 1 };
                let place = settings.smoothing as usize + change;
                settings.smoothing = Smoothing::ALL[place % Smoothing::ALL.len()];
            }
            (Press::Left, Item::Volume) => {
                settings.volume = settings.volume.saturating_sub(VOLUME_STEP);
            }
            (Press::Right, Item::Volume) => {
                settings.volume = (settings.volume + VOLUME_STEP).min(100);
            }
            _ => {}
        }
        None
    }

    /// Turns a mod on or off.
    fn change_mod(&self, place: usize, settings: &mut Settings) {
        let Some(Listed { file, works, .. }) = self.mods.get(place) else { return };
        if settings.mods.contains(file) {
            settings.mods.retain(|one| one != file);
        } else if *works {
            settings.mods.push(file.clone());
            settings.mods.sort();
        }
    }

    /// The name of an option, and what it has now.
    fn option(&self, item: Item, settings: &Settings) -> (String, String) {
        let (name, value) = option(item, settings);
        let Item::Mod(place) = item else { return (name.into(), value) };
        let Some(Listed { file, name, works, .. }) = self.mods.get(place) else {
            return (name.into(), value);
        };
        let value = match settings.mods.contains(file) {
            true => "on",
            false if *works => "off",
            false => "broken",
        };
        (name.chars().take(LONGEST_NAME).collect(), value.into())
    }

    /// What it says.
    pub fn texts(&self, settings: &Settings, pads: usize) -> Vec<Text> {
        let mut texts = Vec::new();
        let mut put = |side, x, y, text: &str, style| {
            texts.push(Text { at: (x, y), text: text.into(), style, side });
        };
        let middle = |text: &str| SIZE.0.saturating_sub(text.chars().count()) / 2;
        let items = self.items(settings);
        if !self.bar {
            let title = match self.page {
                Page::Main if self.has_game => "Pause",
                Page::Main => "fightnow",
                page => page_name(page),
            };
            put(Side::Screen, SIZE.0 / 2 - title.len(), 2, title, Style::Title);
        }
        match self.page {
            Page::Controls => self.controls(settings, pads, &mut put),
            Page::Main => {
                if let Some((now, all)) = self.opponent {
                    let text = format!("Opponent {now} of {all}");
                    put(Side::Screen, middle(&text), 5, &text, Style::Faint);
                }
                for (i, item) in items.iter().enumerate() {
                    let text = match item {
                        Item::Play if self.changed => "Play with the changes",
                        Item::Play => "Go on playing",
                        Item::Restart => "Start again",
                        Item::Open(page) => page_name(*page),
                        Item::Rom if self.has_game => "Choose another ROM set",
                        Item::Rom => "Choose the ROM set",
                        _ => "Quit",
                    };
                    let style = if i == self.row { Style::Bright } else { Style::Normal };
                    put(Side::Screen, middle(text), SIZE.1 / 2 - items.len() + 2 * i, text, style);
                }
            }
            _ => {
                // The chosen one is among those that are seen.
                let first = (self.row + 1).max(SEEN).min(items.len().max(SEEN)) - SEEN;
                let more = [(first > 0, 5, "↑"), (first + SEEN < items.len(), 20, "↓")];
                for (_, y, sign) in more.into_iter().filter(|(is_there, ..)| *is_there) {
                    put(Side::Left, 8, y, sign, Style::Faint);
                }
                for (i, item) in items.iter().enumerate().skip(first).take(SEEN) {
                    let chosen = i == self.row;
                    if self.bar && !chosen {
                        continue;
                    }
                    let y = if self.bar { 22 } else { 7 + 2 * (i - first) };
                    let (name, value) = self.option(*item, settings);
                    let style = if chosen { Style::Chosen } else { Style::Normal };
                    put(Side::Left, 8, y, &name, style);
                    if value.is_empty() {
                        continue;
                    }
                    let usual = self.option(*item, &Settings::default()).1 == value;
                    let x = VALUES - value.len() / 2;
                    let style = if usual { Style::Normal } else { Style::Bright };
                    put(Side::Middle, x, y, &value, style);
                    if chosen {
                        put(Side::Right, x - 2, y, "‹", Style::Bright);
                        put(Side::Left, x + value.len() / 2 * 2 + 1, y, "›", Style::Bright);
                    }
                }
            }
        }
        if !self.bar && self.page != Page::Controls {
            // The notes of the mods can be longer.
            let end = if self.page == Page::Mods { 23 } else { 24 };
            for (y, line) in (21..end).zip(wrap(&self.message, SIZE.0 - 4)) {
                put(Side::Screen, middle(&line), y, &line, Style::Bright);
            }
        }
        if let Some(item) = items.get(self.row) {
            let text = match item {
                Item::Mod(place) => self.mods.get(*place).map_or("", |one| &one.note),
                _ => note(*item, settings),
            };
            let mut lines = wrap(text, SIZE.0 - 1);
            lines.truncate(2);
            let first = 25 - lines.len();
            for (y, line) in (first..).zip(lines) {
                put(Side::Screen, middle(&line), y, &line, Style::Faint);
            }
        }
        if self.waiting.is_none() {
            self.keys(&mut put);
        }
        texts
    }

    /// The buttons that do something now.
    fn keys(&self, put: &mut impl FnMut(Side, usize, usize, &str, Style)) {
        let [accept, back, picture] =
            if self.pad { ["A", "B", "X"] } else { ["Enter", "Esc", "C"] };
        let keys = match self.page {
            Page::Main if self.has_game => vec![(accept, "choose"), (back, "play")],
            Page::Main => vec![(accept, "choose")],
            _ if self.bar => vec![(accept, "change"), (back, "back")],
            Page::Picture => vec![(accept, "change"), (back, "back"), (picture, "see the picture")],
            _ => vec![(accept, "change"), (back, "back")],
        };
        let length = |(key, what): &(&str, &str)| key.len() + 1 + what.len();
        let all = keys.iter().map(length).sum::<usize>() + 3 * (keys.len() - 1);
        let mut x = (SIZE.0 - all) / 2;
        for one in keys {
            put(Side::Right, x, 26, one.0, Style::Bright);
            put(Side::Left, x + one.0.len() + 1, 26, one.1, Style::Normal);
            x += length(&one) + 3;
        }
    }

    fn controls(
        &self,
        settings: &Settings,
        pads: usize,
        put: &mut impl FnMut(Side, usize, usize, &str, Style),
    ) {
        let style = |chosen| if chosen { Style::Bright } else { Style::Normal };
        for (i, (player, device)) in settings.controls.devices(pads).into_iter().enumerate() {
            let x = 18 + 15 * i;
            let who = if settings.arcade {
                format!("Player {}", player + 1)
            } else if settings.is_alpha {
                alpha_name(settings.alpha.players[player].0).into()
            } else {
                name(settings.characters[player]).into()
            };
            put(Side::Left, x, 5, &who, Style::Faint);
            let kind = if matches!(device, Device::Pad(_)) { "gamepad" } else { "keyboard" };
            put(Side::Left, x, 6, kind, Style::Faint);
            for action in 0..ACTIONS.len() {
                let name = if self.waiting == Some((device, action)) {
                    "Press..".into()
                } else {
                    settings.controls.name(device, action)
                };
                let name: String = name.chars().take(14).collect();
                put(
                    Side::Left,
                    x,
                    8 + action,
                    &name,
                    style((self.row, self.column) == (action, i)),
                );
            }
        }
        for (i, (name, _)) in ACTIONS.iter().enumerate() {
            put(Side::Left, 3, 8 + i, name, style(i == self.row));
        }
        put(Side::Left, 3, 19, "Default controls", style(self.row == RESET));
        put(Side::Left, 3, 21, "Done", style(self.row == BACK));
        let help = match self.waiting {
            Some((Device::Keys(_), _)) => "Press the new key. Esc: leave it",
            Some(_) => "Press the new button. Esc: leave it",
            None => return,
        };
        put(Side::Screen, (SIZE.0 - help.len()) / 2, 24, help, Style::Bright);
    }
}

fn page_name(page: Page) -> &'static str {
    match page {
        Page::Main => "Pause",
        Page::Game => "Game",
        Page::Picture => "Picture and sound",
        Page::Controls => "Controls",
        Page::Mods => "Mods",
    }
}

/// The name of an option, and what it has now.
fn option(item: Item, settings: &Settings) -> (&'static str, String) {
    let two = settings.controls.two;
    let is = |on| if on { "on" } else { "off" };
    let second = if settings.is_training() {
        "Partner is"
    } else if two {
        "Player 2"
    } else {
        "Computer"
    };
    match item {
        Item::Game if settings.is_training() => ("Game", "training".into()),
        Item::Game => ("Game", if settings.arcade { "arcade" } else { "single fight" }.into()),
        Item::Partner => {
            let value = match settings.training.stance {
                Stance::Stand => "stands",
                Stance::Crouch => "crouches",
                Stance::Jump => "jumps",
                Stance::Free if two => "player 2",
                Stance::Free => "computer",
            };
            ("Partner", value.into())
        }
        Item::Guarding => {
            let value = match settings.training.guarding {
                Guarding::Never => "never",
                Guarding::AfterHit => "after a blow",
                Guarding::Always => "always",
            };
            ("  Guards", value.into())
        }
        Item::Room => {
            let value = match settings.training.room {
                None => "the stage",
                Some(Room::Dojo) => "dojo",
                Some(Room::Gym) => "gym",
                Some(Room::Square) => "city square",
            };
            ("Room", value.into())
        }
        Item::Boxes => ("Boxes", is(settings.training.shows_boxes).into()),
        Item::Data => ("Frame data", is(settings.training.shows_data).into()),
        Item::Players => ("Players", if two { "two" } else { "one" }.into()),
        Item::Character(player) if settings.is_alpha => {
            let who = ["Player 1", second][player];
            let is_all = player == 1 && settings.has_alpha_everyone();
            let name = alpha_name(settings.alpha.players[player].0);
            (who, if is_all { "everyone" } else { name }.into())
        }
        Item::Fighting(player) => {
            let style = match settings.alpha.players[player].1 {
                Fighting::A => "A",
                Fighting::X => "X",
                Fighting::V => "V",
            };
            ("  Style", style.into())
        }
        Item::Stage if settings.is_alpha && settings.has_alpha_everyone() => {
            ("Stage", "of each one".into())
        }
        Item::Stage if settings.is_alpha => {
            ("Stage", format!("{}'s", alpha_name(settings.alpha.stage)))
        }
        Item::Character(player) => {
            let who = ["Player 1", second][player];
            let number = settings.characters[player];
            (who, if number == EVERYONE { "everyone" } else { name(number) }.into())
        }
        Item::Level => ("Level", settings.level.to_string()),
        Item::Stage if settings.characters[1] == EVERYONE => ("Stage", "of each one".into()),
        Item::Stage if settings.has_own_stage() => {
            ("Stage", format!("{}'s", name(settings.characters[1])))
        }
        Item::Stage => {
            // Those of the bonus stages are before the last four.
            let owner = settings.stage - if settings.stage >= 16 { 4 } else { 0 };
            ("Stage", format!("{}'s", name(owner)))
        }
        Item::Volume => ("Volume", settings.volume.to_string()),
        Item::Fullscreen => ("Full screen", is(settings.fullscreen).into()),
        Item::Wide => ("Widescreen", is(settings.wide).into()),
        Item::Walls => ("Wide walls", is(settings.wide_walls).into()),
        Item::Blend => ("Transparency", is(settings.blends).into()),
        Item::Between => ("Interpolation", is(settings.between).into()),
        Item::Smooth => {
            let value = match settings.smoothing {
                Smoothing::Off => "off",
                Smoothing::Soft => "soft",
                Smoothing::Double => "2x",
                Smoothing::Triple => "3x",
                Smoothing::Quadruple => "4x",
            };
            ("Soft edges", value.into())
        }
        Item::AddMod => ("Add a mod", String::new()),
        _ => ("", String::new()),
    }
}

/// What something is for.
fn note(item: Item, settings: &Settings) -> &'static str {
    match item {
        Item::Restart if settings.arcade => "From the title. The game of now is lost",
        Item::Restart => "From the first round",
        Item::Rom => "The zip file of the arcade game",
        Item::Game if settings.arcade => "From the title to the last opponent",
        Item::Game if settings.is_training() => "1 records, 2 plays, and 3 starts again",
        Item::Partner if settings.has_computer() => "It fights as in the arcade",
        Item::Partner if settings.controls.two => "Somebody else moves the partner",
        Item::Guarding => match settings.training.guarding {
            Guarding::Never => "",
            Guarding::AfterHit => "Shows if what comes after a blow is a combo",
            Guarding::Always => "Crouched or standing, as each blow needs",
        },
        Item::Room if settings.training.room.is_some() => {
            "Instead of the stage, whose music is heard"
        }
        Item::Boxes => "Blue can be hit, and red hits",
        Item::Data => "What the last blow does, in frames",
        Item::Game => "You choose here who fights, and where",
        Item::Players if settings.controls.two => "One against the other",
        Item::Players => "Against the computer",
        Item::Character(1) if settings.is_alpha => {
            if settings.has_alpha_everyone() {
                "One after another, as in the arcade"
            } else {
                ""
            }
        }
        Item::Stage if settings.is_alpha => {
            if settings.has_alpha_everyone() {
                "Each opponent has their own"
            } else {
                ""
            }
        }
        Item::Character(1) if settings.characters[1] == EVERYONE => {
            "One after another, as in the arcade"
        }
        Item::Level => "How well the computer plays, from 0 to 7",
        Item::Stage if settings.characters[1] == EVERYONE => "Each opponent has their own",
        Item::Stage if settings.has_own_stage() => "The bosses never leave theirs",
        Item::AddMod => "A zip file with changes to the game",
        Item::Wide => "16:9, with more of the stage at the sides",
        Item::Walls => "Fighters can go as far as it shows, not as in the arcade",
        Item::Blend => "Lights and shadows are see-through",
        Item::Between => "Fighters move at 60 fps, not in Alpha 3",
        Item::Smooth => "Each fighter is smoothed apart from the stage",
        _ => "",
    }
}

/// Cuts a text in lines, by its spaces when it can.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::<String>::new();
    for word in text.split_whitespace() {
        let letters: Vec<_> = word.chars().collect();
        for part in letters.chunks(width) {
            let part: String = part.iter().collect();
            match lines.last_mut() {
                Some(line) if line.chars().count() + 1 + part.chars().count() <= width => {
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

    fn chosen(menu: &Menu, settings: &Settings) -> String {
        let texts = menu.texts(settings, 0);
        let is_hint = |text: &Text| text.at.1 >= 23 && !menu.bar || text.style == Style::Title;
        let first = |style| texts.iter().find(|text| !is_hint(text) && text.style == style);
        let row = first(Style::Chosen).or_else(|| first(Style::Bright));
        let row = row.unwrap().at.1;
        let words = texts.iter().filter(|text| text.at.1 == row).map(|text| text.text.as_str());
        words.collect::<Vec<_>>().join(" ")
    }

    fn open(page: Page) -> Menu {
        Menu { page, has_game: true, ..Menu::default() }
    }

    fn quick() -> Settings {
        Settings { arcade: false, ..Settings::default() }
    }

    fn times(menu: &mut Menu, settings: &mut Settings, count: usize, press: Press) {
        (0..count).for_each(|_| assert_eq!(menu.press(press, settings, 0), None));
    }

    #[test]
    fn in_the_arcade_the_characters_are_chosen_in_the_game() {
        let (mut menu, mut settings) = (open(Page::Game), Settings::default());
        assert_eq!(menu.items(&settings), [Item::Game, Item::Players, Item::Level]);
        assert_eq!(chosen(&menu, &settings), "Game arcade ‹ ›");
        menu.press(Press::Accept, &mut settings, 0);
        assert_eq!(chosen(&menu, &settings), "Game single fight ‹ ›");
        assert!(!settings.street().arcade);
        assert_eq!(menu.items(&settings).len(), 6);
    }

    #[test]
    fn a_training_has_its_own_options() {
        let (mut menu, mut settings) = (open(Page::Game), Settings::default());
        times(&mut menu, &mut settings, 1, Press::Left);
        assert_eq!(chosen(&menu, &settings), "Game training ‹ ›");
        assert_eq!(menu.items(&settings).len(), 9);
        times(&mut menu, &mut settings, 1, Press::Down);
        assert_eq!(chosen(&menu, &settings), "Partner stands ‹ ›");
        times(&mut menu, &mut settings, 1, Press::Left);
        assert_eq!(chosen(&menu, &settings), "Partner player 2 ‹ ›");
        assert!(settings.controls.two && !menu.items(&settings).contains(&Item::Guarding));
        times(&mut menu, &mut settings, 1, Press::Left);
        assert!(!settings.controls.two && menu.items(&settings).contains(&Item::Level));
        times(&mut menu, &mut settings, 3, Press::Left);
        assert_eq!(settings.training.stance, Stance::Stand);
        times(&mut menu, &mut settings, 1, Press::Down);
        times(&mut menu, &mut settings, 1, Press::Left);
        assert_eq!(settings.training.guarding, Guarding::Always);
        times(&mut menu, &mut settings, 4, Press::Down);
        times(&mut menu, &mut settings, 1, Press::Right);
        assert_eq!(chosen(&menu, &settings), "Room gym ‹ ›");
        times(&mut menu, &mut settings, 1, Press::Down);
        times(&mut menu, &mut settings, 1, Press::Right);
        assert!(!settings.training.shows_boxes && settings.training.shows_data);
    }

    #[test]
    fn goes_around_the_pages() {
        let (mut menu, mut settings) = (open(Page::Main), Settings::default());
        assert_eq!(chosen(&menu, &settings), "Go on playing");
        assert_eq!(menu.press(Press::Accept, &mut settings, 0), Some(Request::Play));
        assert_eq!(menu.press(Press::Back, &mut settings, 0), Some(Request::Play));
        times(&mut menu, &mut settings, 1, Press::Down);
        assert_eq!(menu.press(Press::Accept, &mut settings, 0), Some(Request::Restart));
        times(&mut menu, &mut settings, 2, Press::Up);
        assert_eq!(menu.press(Press::Accept, &mut settings, 0), Some(Request::Quit));
        times(&mut menu, &mut settings, 1, Press::Up);
        assert_eq!(menu.press(Press::Accept, &mut settings, 0), Some(Request::ChooseRom));
        times(&mut menu, &mut settings, 3, Press::Up);
        // Goes back to where it was.
        times(&mut menu, &mut settings, 1, Press::Accept);
        assert_eq!((menu.page, menu.row), (Page::Picture, 0));
        times(&mut menu, &mut settings, 1, Press::Back);
        assert_eq!(chosen(&menu, &settings), "Picture and sound");
        // Without a game, the first thing is to choose it.
        let menu = Menu::default();
        assert_eq!(chosen(&menu, &settings), "Choose the ROM set");
        assert!(!menu.items(&settings).contains(&Item::Play));
    }

    #[test]
    fn changes_the_picture_while_it_is_seen() {
        let (mut menu, mut settings) = (open(Page::Picture), Settings::default());
        times(&mut menu, &mut settings, 1, Press::Picture);
        times(&mut menu, &mut settings, 1, Press::Right);
        assert!(menu.bar && settings.wide);
        assert_eq!(chosen(&menu, &settings), "Widescreen on ‹ ›");
        times(&mut menu, &mut settings, 1, Press::Down);
        times(&mut menu, &mut settings, 1, Press::Right);
        assert!(settings.wide_walls);
        assert_eq!(chosen(&menu, &settings), "Wide walls on ‹ ›");
        times(&mut menu, &mut settings, 1, Press::Down);
        times(&mut menu, &mut settings, 2, Press::Right);
        assert_eq!(chosen(&menu, &settings), "Soft edges 2x ‹ ›");
        times(&mut menu, &mut settings, 3, Press::Left);
        assert_eq!(chosen(&menu, &settings), "Soft edges 4x ‹ ›");
        times(&mut menu, &mut settings, 3, Press::Up);
        times(&mut menu, &mut settings, 3, Press::Left);
        assert_eq!(chosen(&menu, &settings), "Volume 70 ‹ ›");
        times(&mut menu, &mut settings, 1, Press::Back);
        assert_eq!((menu.bar, menu.page), (false, Page::Picture));
        // The other pages change nothing that is seen.
        let mut menu = open(Page::Game);
        times(&mut menu, &mut settings, 1, Press::Picture);
        assert!(!menu.bar);
    }

    #[test]
    fn two_players_cannot_be_the_same_one() {
        let (mut menu, mut settings) = (open(Page::Game), quick());
        menu.row = 1;
        times(&mut menu, &mut settings, 1, Press::Right);
        menu.row = 2;
        times(&mut menu, &mut settings, 4, Press::Right);
        menu.row = 3;
        times(&mut menu, &mut settings, 2, Press::Left);
        menu.row = 4;
        times(&mut menu, &mut settings, 1, Press::Right);
        assert!(settings.controls.two);
        // Player 1 takes Ken from player 2, who then goes from Guile to E. Honda.
        assert_eq!((settings.characters, settings.stage), ([4, 1], 1));
    }

    #[test]
    fn the_computer_has_a_level_and_the_bosses() {
        let (mut menu, mut settings) = (open(Page::Game), quick());
        menu.row = 3;
        assert_eq!(chosen(&menu, &settings), "Computer everyone ‹ ›");
        menu.row = 5;
        times(&mut menu, &mut settings, 1, Press::Right);
        assert_eq!(chosen(&menu, &settings), "Stage of each one ‹ ›");
        menu.row = 3;
        // Nobody fights against themselves.
        times(&mut menu, &mut settings, 8, Press::Right);
        assert_eq!(chosen(&menu, &settings), "Computer M. Bison ‹ ›");
        // A boss does not leave his stage.
        menu.row = 5;
        times(&mut menu, &mut settings, 1, Press::Right);
        assert_eq!(chosen(&menu, &settings), "Stage M. Bison's ‹ ›");
        assert_eq!((settings.stage, settings.street().stage), (0, 8));
        menu.row = 4;
        assert_eq!(chosen(&menu, &settings), "Level 3 ‹ ›");
        times(&mut menu, &mut settings, 4, Press::Left);
        assert_eq!(chosen(&menu, &settings), "Level 7 ‹ ›");
        menu.row = 1;
        times(&mut menu, &mut settings, 1, Press::Accept);
        menu.row = 3;
        assert_eq!(chosen(&menu, &settings), "Player 2 Ken ‹ ›");
    }

    #[test]
    fn what_is_not_usual_is_bright() {
        let (menu, mut settings) = (open(Page::Picture), Settings::default());
        let volume = |settings: &Settings| {
            menu.texts(settings, 0).into_iter().find(|text| text.at.1 == 17 && text.at.0 > 8)
        };
        assert_eq!(volume(&settings).unwrap().style, Style::Normal);
        settings.volume = 50;
        assert_eq!(volume(&settings).unwrap().style, Style::Bright);
    }

    #[test]
    fn changes_a_key_and_a_button() {
        let (mut menu, mut settings) = (open(Page::Controls), Settings::default());
        let now = |menu: &Menu, settings: &Settings| {
            let texts = menu.texts(settings, 0).into_iter();
            texts.filter(|text| text.style == Style::Bright).map(|text| text.text).next().unwrap()
        };
        menu.row = 4;
        assert_eq!(now(&menu, &settings), "A");
        assert!(!menu.key(Scancode::T, &mut settings));
        menu.press(Press::Accept, &mut settings, 0);
        assert_eq!(now(&menu, &settings), "Press..");
        // A button is not a key.
        assert!(menu.button(PadButton::LeftTrigger, &mut settings));
        assert!(menu.key(Scancode::T, &mut settings));
        assert_eq!(now(&menu, &settings), "T");
        menu.press(Press::Right, &mut settings, 0);
        menu.press(Press::Accept, &mut settings, 0);
        assert!(menu.key(Scancode::T, &mut settings));
        assert!(menu.button(PadButton::LeftTrigger, &mut settings));
        assert_eq!(now(&menu, &settings), "LT");
        // The directions of a gamepad cannot be changed.
        (menu.row, menu.column) = (0, 1);
        menu.press(Press::Accept, &mut settings, 0);
        assert_eq!(menu.waiting, None);
        menu.row = RESET;
        menu.press(Press::Accept, &mut settings, 0);
        assert_eq!(settings, Settings::default());
        menu.row = BACK;
        menu.press(Press::Accept, &mut settings, 0);
        assert_eq!(chosen(&menu, &settings), "Controls");
    }

    fn mods(count: usize) -> Vec<Listed> {
        let one = |i| Listed {
            file: format!("{i:02}.zip"),
            name: format!("Mod {i} {}", "é".repeat(30)),
            note: "word ".repeat(40),
            works: i != 1,
        };
        (0..count).map(one).collect()
    }

    #[test]
    fn mods_are_turned_on_and_off() {
        let (mut menu, mut settings) = (open(Page::Mods), Settings::default());
        assert_eq!(chosen(&menu, &settings), "Add a mod");
        assert_eq!(menu.press(Press::Accept, &mut settings, 0), Some(Request::AddMod));
        assert_eq!(menu.press(Press::Right, &mut settings, 0), None);
        menu.mods = mods(9);
        assert_eq!(chosen(&menu, &settings), format!("Mod 0 {} off ‹ ›", "é".repeat(14)));
        menu.row = 8;
        times(&mut menu, &mut settings, 1, Press::Accept);
        assert!(chosen(&menu, &settings).contains(" on "));
        menu.row = 0;
        times(&mut menu, &mut settings, 1, Press::Right);
        assert_eq!(settings.mods, ["00.zip", "08.zip"]);
        times(&mut menu, &mut settings, 1, Press::Left);
        // One that is broken cannot be turned on.
        times(&mut menu, &mut settings, 1, Press::Down);
        times(&mut menu, &mut settings, 1, Press::Accept);
        assert!(chosen(&menu, &settings).contains(" broken "));
        assert_eq!(settings.mods, ["08.zip"]);
    }

    #[test]
    fn everything_fits() {
        let message = "word ".repeat(200) + &"é".repeat(90);
        for i in 0..128 {
            let on = |bit: u32| i >> bit & 1 == 1;
            let mut settings = Settings { arcade: on(0), ..Settings::default() };
            settings.controls.two = on(1);
            settings.play_mode(on(0), on(6));
            if on(1) || on(2) {
                settings.characters = [0, 1];
            }
            for page in [Page::Main, Page::Game, Page::Picture, Page::Controls, Page::Mods] {
                let mut menu = Menu { message: message.clone(), page, ..Menu::default() };
                (menu.pad, menu.has_game, menu.changed) = (on(3), on(4), on(4));
                menu.bar = on(5) && page == Page::Picture;
                menu.opponent = Some((11, 11));
                menu.mods = mods(if on(2) { 12 } else { 2 });
                for row in 0..menu.items(&settings).len().max(1) {
                    menu.row = row;
                    let mut used = std::collections::HashSet::new();
                    for text in menu.texts(&settings, 0) {
                        let size = if text.style == Style::Title { 2 } else { 1 };
                        for x in 0..size * text.text.chars().count() {
                            let place = (text.at.0 + x, text.at.1);
                            assert!(place.0 < SIZE.0 && place.1 < SIZE.1, "{text:?}");
                            assert!(used.insert(place), "{text:?} is over something");
                        }
                    }
                }
            }
        }
        assert_eq!(wrap("one two  three", 7), ["one two", "three"]);
        assert_eq!(wrap("/very/long", 5), ["/very", "/long"]);
        assert_eq!(wrap("año más", 7), ["año más"]);
    }
}

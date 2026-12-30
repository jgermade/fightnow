//! What is kept from one time to the next, in a text file.

use crate::controls::Controls;
use fightnow_core::{
    alpha::{self, character::Style},
    any::AnyMatch,
    fight::{Character, Rank},
    game::{CHARACTERS, EVERYONE, HARDEST, Match},
    rom::{Kind, Variant},
    smooth::Smoothing,
    training::{Guarding, Options, Room, Stance},
};
use std::path::PathBuf;

/// The settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Keys and buttons.
    pub controls: Controls,
    /// From 0 to 100.
    pub volume: u32,
    /// Uses the whole screen.
    pub fullscreen: bool,
    /// Shows more of the stage to the sides, as 16:9.
    pub wide: bool,
    /// With that, the players can go as far as it shows, which is not how the arcade plays.
    pub wide_walls: bool,
    /// How the edges are drawn.
    pub smoothing: Smoothing,
    /// What the arcade draws with one point of every two is transparent, and so are the shadows.
    pub blends: bool,
    /// The fighters move between their drawings.
    pub between: bool,
    /// The game of the arcade, from its title. If not, a fight between [these](Self::characters).
    pub arcade: bool,
    /// Which one the last game was, of those that came from *Street Fighter II*.
    pub variant: Variant,
    /// It was *Street Fighter Alpha 3*, and not one of them.
    pub is_alpha: bool,
    /// The fight of that game. Whether the computer plays, and how well, is as in the others: without it, `everyone` does
    /// not count.
    pub alpha: alpha::game::Match,
    /// The numbers of the characters of both players. Only the computer is [`EVERYONE`], one after another. In
    /// *The World Warrior* they are never the same, and only the computer has the bosses.
    pub characters: [u32; 2],
    /// A training instead of a single fight. It only counts out of the arcade.
    pub trains: bool,
    /// How that is.
    pub training: Options,
    /// The number of the stage.
    pub stage: u32,
    /// How well the computer plays, if there is only one player.
    pub level: u8,
    /// The files of the mods that are on.
    pub mods: Vec<String>,
    /// The last ROM set that worked.
    pub rom: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        let playing = Match::default();
        Self {
            controls: Controls::default(),
            volume: 100,
            fullscreen: false,
            wide: false,
            wide_walls: false,
            smoothing: Smoothing::Off,
            blends: false,
            between: false,
            arcade: true,
            variant: Variant::default(),
            is_alpha: false,
            trains: false,
            training: Options {
                room: Some(Room::Dojo),
                shows_boxes: true,
                shows_data: true,
                ..Options::default()
            },
            alpha: alpha::game::Match { everyone: true, ..Default::default() },
            characters: [playing.players[0].index.into(), EVERYONE],
            stage: playing.stage,
            level: Rank::USUAL,
            mods: Vec::new(),
            rom: None,
        }
    }
}

impl Settings {
    /// Reads the text of the file. What is wrong or missing has its first value.
    pub fn read(text: &str) -> Self {
        let mut settings = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            match name {
                "volume" => {
                    settings.volume = value.parse().map_or(100, |volume: u32| volume.min(100));
                }
                "wide" => settings.wide = value == "1",
                "wide walls" => settings.wide_walls = value == "1",
                "smooth" => {
                    let all = Smoothing::ALL;
                    let one = value.parse().ok().and_then(|place: usize| all.get(place));
                    settings.smoothing = one.copied().unwrap_or_default();
                }
                "transparent" => settings.blends = value == "1",
                "interpolation" => settings.between = value == "1",
                "arcade" => settings.arcade = value != "0",
                "variant" => {
                    let one = value.parse().ok().and_then(|place: usize| Variant::ALL.get(place));
                    settings.variant = one.copied().unwrap_or_default();
                }
                "trains" => settings.trains = value == "1",
                "training" => {
                    settings.training = read_training(value).unwrap_or(settings.training);
                }
                "alpha" => settings.is_alpha = value == "1",
                "alpha fight" => settings.alpha = read_alpha(value).unwrap_or(settings.alpha),
                "player 1" => settings.choose_character(0, value),
                "player 2" => settings.choose_character(1, value),
                "place" => {
                    let stage = value
                        .parse()
                        .ok()
                        .filter(|one| settings.variant.stages().any(|stage| stage == *one));
                    settings.stage = stage.unwrap_or(settings.stage);
                }
                "level" => {
                    let level = value.parse().ok().filter(|level| *level <= HARDEST);
                    settings.level = level.unwrap_or(settings.level);
                }
                "fullscreen" => settings.fullscreen = value == "1",
                "mod" => settings.mods.push(value.into()),
                "rom" => settings.rom = Some(value.into()),
                _ => settings.controls.load(name, value),
            }
        }
        settings.settle();
        settings
    }

    fn choose_character(&mut self, player: usize, value: &str) {
        if let Some(number) = value.parse().ok().filter(|number| self.can_be(player, *number)) {
            self.set_character(player, number);
        }
    }

    /// Whether a player can be that one. The second one can also be the computer.
    fn can_be(&self, player: usize, number: u32) -> bool {
        let is = |one: Character| u32::from(one.index) == number;
        match player {
            0 => self.variant.characters().any(is),
            _ => number == EVERYONE && !self.is_training() || self.variant.opponents().any(is),
        }
    }

    /// The same with any of the games.
    pub fn play_kind(&mut self, kind: Kind) {
        self.is_alpha = matches!(kind, Kind::Alpha(_));
        if let Kind::Street(variant) = kind {
            self.play_variant(variant);
        }
    }

    /// Leaves only what can be chosen in the game that is going to be played.
    pub fn play_variant(&mut self, variant: Variant) {
        self.variant = variant;
        if !self.can_be(1, self.characters[1]) {
            self.characters[1] = EVERYONE;
        }
        if !variant.stages().any(|stage| stage == self.stage) {
            self.stage = Match::default().stage;
        }
        self.leave_bosses();
        if !variant.has_mirrors() && self.characters[0] == self.characters[1] {
            self.characters[1] = self.free_for(1);
        }
    }

    /// Gives a character to a player. If the other one had it and they cannot be the same one, they take the one
    /// that is left.
    pub fn set_character(&mut self, player: usize, number: u32) {
        let last = core::mem::replace(&mut self.characters[player], number);
        if !self.variant.has_mirrors() && self.characters[1 - player] == number {
            self.characters[1 - player] = last;
        }
        self.leave_bosses();
    }

    /// Changes between one player, against the computer, and two.
    pub fn change_players(&mut self) {
        self.controls.two ^= true;
        self.leave_bosses();
    }

    /// Goes to the arcade, to a single fight or to a training.
    pub fn play_mode(&mut self, arcade: bool, trains: bool) {
        (self.arcade, self.trains) = (arcade, trains);
        self.settle();
    }

    /// It is a training.
    pub fn is_training(&self) -> bool {
        self.trains && !self.arcade
    }

    /// Changes what the partner of the training does. Only when it is free it matters whether there are `two` players.
    pub fn choose_partner(&mut self, stance: Stance, two: bool) {
        self.training.stance = stance;
        self.controls.two = two;
        self.settle();
    }

    /// Leaves what goes together.
    fn settle(&mut self) {
        // Only the partner that is free has somebody who moves it.
        if self.is_training() && self.training.stance != Stance::Free {
            self.controls.two = false;
        }
        self.leave_bosses();
    }

    /// The computer moves the second one.
    pub fn has_computer(&self) -> bool {
        !self.controls.two && (!self.is_training() || self.training.stance == Stance::Free)
    }

    /// There can be an opponent after another.
    pub fn can_have_everyone(&self) -> bool {
        !self.controls.two && !self.is_training()
    }

    /// What the game needs to know of the training.
    pub fn options(&self) -> Option<Options> {
        self.is_training().then_some(self.training)
    }

    /// The stage is the one of the opponent: they are everyone, or a boss who is only in his stage.
    pub fn has_own_stage(&self) -> bool {
        self.characters[1] == EVERYONE || self.variant.is_boss(self.characters[1])
    }

    /// The players who cannot have a boss take somebody else.
    fn leave_bosses(&mut self) {
        let numbers = self.variant.characters().map(|one| u32::from(one.index));
        let players = if self.has_computer() { 1 } else { 2 };
        for player in 0..players {
            if !numbers.clone().any(|one| one == self.characters[player]) {
                self.characters[player] = self.free_for(player);
            }
        }
        if self.is_training() && self.characters[1] == EVERYONE {
            self.characters[1] = self.free_for(1);
        }
    }

    /// Somebody that the other player has not.
    fn free_for(&self, player: usize) -> u32 {
        let usual = Match::default().players.into_iter().chain(CHARACTERS);
        let mut numbers = usual.map(|one| u32::from(one.index));
        numbers.find(|one| *one != self.characters[1 - player]).unwrap_or_default()
    }

    /// The chosen fight.
    pub fn playing(&self) -> AnyMatch {
        if self.is_alpha { AnyMatch::Alpha(self.alpha()) } else { AnyMatch::Street(self.street()) }
    }

    /// That of *Street Fighter Alpha 3*.
    pub fn alpha(&self) -> alpha::game::Match {
        if self.arcade {
            return alpha::game::Match::arcade(self.level);
        }
        let computer = self.has_computer().then_some(self.level);
        alpha::game::Match { computer, everyone: self.has_alpha_everyone(), ..self.alpha }
    }

    /// The computer has all the opponents of that game, one after another.
    pub fn has_alpha_everyone(&self) -> bool {
        self.alpha.everyone && self.can_have_everyone()
    }

    /// That of the games that came from *Street Fighter II*.
    pub fn street(&self) -> Match {
        if self.arcade {
            return Match::arcade(self.level);
        }
        let computer = self.has_computer().then_some(self.level);
        Match::choose(self.variant, self.characters, self.stage, computer).unwrap_or_default()
    }

    /// The text for the file.
    pub fn write(&self) -> String {
        let mut lines = self.controls.save();
        lines.push(("volume".into(), self.volume.to_string()));
        lines.push(("fullscreen".into(), u32::from(self.fullscreen).to_string()));
        lines.push(("wide".into(), u32::from(self.wide).to_string()));
        lines.push(("wide walls".into(), u32::from(self.wide_walls).to_string()));
        lines.push(("smooth".into(), (self.smoothing as usize).to_string()));
        lines.push(("transparent".into(), u32::from(self.blends).to_string()));
        lines.push(("interpolation".into(), u32::from(self.between).to_string()));
        lines.push(("arcade".into(), u32::from(self.arcade).to_string()));
        lines.push(("variant".into(), (self.variant as usize).to_string()));
        lines.push(("trains".into(), u32::from(self.trains).to_string()));
        lines.push(("training".into(), write_training(self.training)));
        lines.push(("alpha".into(), u32::from(self.is_alpha).to_string()));
        lines.push(("alpha fight".into(), write_alpha(self.alpha)));
        lines.push(("player 1".into(), self.characters[0].to_string()));
        lines.push(("player 2".into(), self.characters[1].to_string()));
        lines.push(("level".into(), self.level.to_string()));
        lines.push(("place".into(), self.stage.to_string()));
        lines.extend(self.mods.iter().map(|file| ("mod".into(), file.clone())));
        if let Some(rom) = self.rom.as_ref().and_then(|path| path.to_str()) {
            lines.push(("rom".into(), rom.into()));
        }
        lines.iter().map(|(name, value)| format!("{name}={value}\n")).collect()
    }
}

/// The places of what the partner does, those of when it guards and of the room after a 0 for none, and a 1 for each thing
/// that is shown.
fn write_training(training: Options) -> String {
    let Options { stance, guarding, room, shows_boxes, shows_data } = training;
    let room = room.map_or(0, |room| room as u8 + 1);
    let [boxes, data] = [shows_boxes, shows_data].map(u8::from);
    format!("{} {} {room} {boxes} {data}", stance as u8, guarding as u8)
}

fn read_training(text: &str) -> Option<Options> {
    let numbers: Vec<usize> = text.split(' ').map_while(|one| one.parse().ok()).collect();
    let &[stance, guarding, room, boxes, data] = numbers.as_slice() else { return None };
    let room = match room.checked_sub(1) {
        Some(place) => Some(*Room::ALL.get(place)?),
        None => None,
    };
    let (stance, guarding) = (*Stance::ALL.get(stance)?, *Guarding::ALL.get(guarding)?);
    Some(Options { stance, guarding, room, shows_boxes: boxes == 1, shows_data: data == 1 })
}

/// The numbers of both characters, those of their styles, that of the stage, and a 1 for all the opponents.
fn write_alpha(playing: alpha::game::Match) -> String {
    let [(one, first), (two, second)] = playing.players;
    let everyone = u8::from(playing.everyone);
    format!("{one} {two} {} {} {} {everyone}", first as u8, second as u8, playing.stage)
}

fn read_alpha(text: &str) -> Option<alpha::game::Match> {
    let numbers: Vec<u8> = text.split(' ').map_while(|one| one.parse().ok()).collect();
    // The first files did not have the last one.
    let (&[one, two, first, second, stage], rest) = numbers.split_first_chunk()?;
    let style = |place: u8| Style::ALL.get(usize::from(place)).copied();
    let players = [(one, style(first)?), (two, style(second)?)];
    let playing = alpha::game::Match { players, stage, ..Default::default() };
    let everyone = rest != [0];
    playing.is_possible().then_some(alpha::game::Match { everyone, ..playing })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::PadButton;
    use sdl3::keyboard::Scancode;

    #[test]
    fn everything_is_kept() {
        let mut settings = Settings::default();
        assert_eq!(Settings::read(&settings.write()), settings);
        settings.controls.two = true;
        settings.controls.set_key(2, 5, Scancode::Comma);
        settings.controls.set_button(1, 5, PadButton::LeftTrigger);
        (settings.volume, settings.fullscreen) = (30, true);
        (settings.wide, settings.wide_walls) = (true, true);
        settings.smoothing = Smoothing::Triple;
        settings.blends = true;
        settings.between = true;
        settings.arcade = false;
        settings.level = 7;
        (settings.characters, settings.stage) = ([4, 2], 1);
        settings.trains = true;
        settings.training = Options {
            stance: Stance::Free,
            guarding: Guarding::Always,
            room: Some(Room::Gym),
            ..Options::default()
        };
        settings.is_alpha = true;
        settings.alpha.players = [(26, Style::V), (0, Style::X)];
        settings.alpha.stage = 25;
        settings.alpha.everyone = false;
        settings.mods = vec!["a=b.zip".into(), "c d.zip".into()];
        settings.rom = Some("/some place/a=b.zip".into());
        assert_eq!(Settings::read(&settings.write()), settings);
    }

    #[test]
    fn a_broken_file_is_not_a_problem() {
        assert_eq!(Settings::read("\0\n===\nvolume=loud\nfullscreen="), Settings::default());
        assert_eq!(Settings::read("volume=300").volume, 100);
        assert_eq!(Settings::read("alpha fight=0 1 2").alpha, Settings::default().alpha);
        assert_eq!(Settings::read("alpha fight=0 20 0 0 0").alpha, Settings::default().alpha);
        assert_eq!(Settings::read("training=0 0 9 1 1").training, Settings::default().training);
        assert_eq!(Settings::read("smooth=5").smoothing, Smoothing::Off);
        assert!(Settings::read("level=5").street().arcade);
        assert_eq!(Settings::read("player 1=4\nplayer 2=4").characters, [0, 4]);
        assert_eq!(Settings::read("player 1=9\nplayer 2=\nplace=0\nlevel=8"), Settings::default());
    }

    #[test]
    fn only_the_computer_has_the_bosses() {
        let mut settings = Settings::read("arcade=0\nplayer 1=4\nplayer 2=9");
        assert_eq!((settings.characters, settings.street().computer), ([4, 9], Some(3)));
        assert_eq!(settings.street().players[1].index, 9);
        // Player 1 cannot take the boss that is left.
        settings.set_character(1, 4);
        assert_eq!(settings.characters, [0, 4]);
        settings.set_character(1, 11);
        settings.change_players();
        assert_eq!((settings.characters, settings.street().computer), ([0, 4], None));
        assert_eq!(Settings::read("players=2\nplayer 2=8").characters, [0, 4]);
    }

    #[test]
    fn a_partner_is_one_character_and_can_be_still() {
        let mut settings = Settings::default();
        settings.change_players();
        settings.play_mode(false, true);
        assert_eq!((settings.characters, settings.controls.two), ([0, 4], false));
        assert_eq!(settings.street().computer, None);
        assert_eq!(settings.alpha().computer, None);
        assert!(!settings.alpha().everyone && settings.options().is_some());
        // The computer can be a boss there too.
        settings.choose_partner(Stance::Free, false);
        settings.set_character(1, 9);
        assert_eq!((settings.street().computer, settings.street().players[1].index), (Some(3), 9));
        assert_eq!(Settings::read(&settings.write()), settings);
        settings.choose_partner(Stance::Crouch, false);
        assert_eq!(settings.characters, [0, 4]);
        settings.choose_partner(Stance::Free, true);
        assert_eq!((settings.has_computer(), settings.street().computer), (false, None));
        settings.play_mode(true, false);
        assert_eq!(settings.options(), None);
    }

    #[test]
    fn in_champion_edition_anybody_can_be_chosen() {
        let mut settings = Settings::read("variant=1\nplayers=2\narcade=0\nplayer 1=9\nplayer 2=9");
        settings.controls.two = true;
        assert_eq!((settings.characters, settings.has_own_stage()), ([9, 9], false));
        assert_eq!(Settings::read(&settings.write()), settings);
        assert_eq!(settings.street().players.map(|one| one.index), [9, 9]);
        settings.set_character(0, 8);
        settings.set_character(1, 8);
        assert_eq!(settings.characters, [8, 8]);
        // Not in the other game.
        settings.play_variant(Variant::WorldWarrior);
        assert_eq!(settings.characters, [0, 4]);
        settings.characters = [2, 2];
        settings.play_variant(Variant::WorldWarrior);
        assert_eq!(settings.characters, [2, 0]);
    }

    #[test]
    fn super_has_more_to_choose_and_the_others_forget_it() {
        let text = "variant=2\narcade=0\nplayer 1=12\nplayer 2=15\nplace=19";
        let mut settings = Settings::read(text);
        assert_eq!((settings.characters, settings.stage), ([12, 15], 19));
        assert_eq!(Settings::read(&settings.write()), settings);
        assert_eq!(settings.street().players.map(|one| one.index), [12, 15]);
        settings.play_variant(Variant::ChampionEdition);
        assert_eq!((settings.characters, settings.stage), ([0, EVERYONE], 0));
    }

    #[test]
    fn everyone_is_the_usual_opponent() {
        let mut settings = Settings { arcade: false, ..Settings::default() };
        assert!(settings.street().everyone && settings.has_own_stage());
        // Not for player 1, and not without the computer.
        assert_eq!(Settings::read("player 1=64").characters, [0, EVERYONE]);
        settings.set_character(0, 4);
        assert_eq!(Settings::read(&settings.write()).characters, [4, EVERYONE]);
        settings.change_players();
        assert_eq!(settings.characters, [4, 0]);
        assert!(!settings.street().everyone);
    }
}

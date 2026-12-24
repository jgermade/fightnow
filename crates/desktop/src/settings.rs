//! What is kept from one time to the next, in a text file.

use crate::controls::Controls;
use fightnow_core::{
    fight::Rank,
    game::{BOSSES, CHARACTERS, EVERYONE, HARDEST, Match, STAGES},
    smooth::Smoothing,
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
    /// How the edges are drawn.
    pub smoothing: Smoothing,
    /// The game of the arcade, from its title. If not, a fight between [these](Self::characters).
    pub arcade: bool,
    /// The last game was *Champion Edition*.
    pub champion: bool,
    /// The numbers of the characters of both players. Only the computer is [`EVERYONE`], one after another. In
    /// *The World Warrior* they are never the same, and only the computer has the bosses.
    pub characters: [u32; 2],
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
            smoothing: Smoothing::Off,
            arcade: true,
            champion: false,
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
                "smooth" => {
                    let all = Smoothing::ALL;
                    let one = value.parse().ok().and_then(|place: usize| all.get(place));
                    settings.smoothing = one.copied().unwrap_or_default();
                }
                "arcade" => settings.arcade = value != "0",
                "champion" => settings.champion = value == "1",
                "player 1" => settings.choose_character(0, value),
                "player 2" => settings.choose_character(1, value),
                "place" => {
                    let stage = value.parse().ok().filter(|stage| STAGES.contains(stage));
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
        settings.leave_bosses();
        settings
    }

    fn choose_character(&mut self, player: usize, value: &str) {
        let bosses = if player == 1 || self.champion { BOSSES.as_slice() } else { &[] };
        let mut all = CHARACTERS.iter().chain(bosses);
        let known = |number: &u32| {
            player == 1 && *number == EVERYONE || all.any(|one| u32::from(one.index) == *number)
        };
        if let Some(number) = value.parse().ok().filter(known) {
            self.set_character(player, number);
        }
    }

    /// Leaves only what can be chosen in the game that is going to be played.
    pub fn play_edition(&mut self, champion: bool) {
        self.champion = champion;
        self.leave_bosses();
        if !champion && self.characters[0] == self.characters[1] {
            self.characters[1] = self.free_for(1);
        }
    }

    /// Gives a character to a player. If the other one had it and they cannot be the same one, they take the one
    /// that is left.
    pub fn set_character(&mut self, player: usize, number: u32) {
        let last = core::mem::replace(&mut self.characters[player], number);
        if !self.champion && self.characters[1 - player] == number {
            self.characters[1 - player] = last;
        }
        self.leave_bosses();
    }

    /// Changes between one player, against the computer, and two.
    pub fn change_players(&mut self) {
        self.controls.two ^= true;
        self.leave_bosses();
    }

    /// The stage is the one of the opponent: they are everyone, or a boss who is only in his stage.
    pub fn has_own_stage(&self) -> bool {
        self.characters[1] == EVERYONE
            || !self.champion && BOSSES.iter().any(|one| u32::from(one.index) == self.characters[1])
    }

    /// The players who cannot have a boss take somebody else.
    fn leave_bosses(&mut self) {
        let bosses = if self.champion { BOSSES.as_slice() } else { &[] };
        let numbers = CHARACTERS.iter().chain(bosses).map(|one| u32::from(one.index));
        let players = if self.controls.two { 2 } else { 1 };
        for player in 0..players {
            if !numbers.clone().any(|one| one == self.characters[player]) {
                self.characters[player] = self.free_for(player);
            }
        }
    }

    /// Somebody that the other player has not.
    fn free_for(&self, player: usize) -> u32 {
        let usual = Match::default().players.into_iter().chain(CHARACTERS);
        let mut numbers = usual.map(|one| u32::from(one.index));
        numbers.find(|one| *one != self.characters[1 - player]).unwrap_or_default()
    }

    /// The chosen fight.
    pub fn playing(&self) -> Match {
        if self.arcade {
            return Match::arcade(self.level);
        }
        let computer = (!self.controls.two).then_some(self.level);
        Match::choose(self.champion, self.characters, self.stage, computer).unwrap_or_default()
    }

    /// The text for the file.
    pub fn write(&self) -> String {
        let mut lines = self.controls.save();
        lines.push(("volume".into(), self.volume.to_string()));
        lines.push(("fullscreen".into(), u32::from(self.fullscreen).to_string()));
        lines.push(("wide".into(), u32::from(self.wide).to_string()));
        lines.push(("smooth".into(), (self.smoothing as usize).to_string()));
        lines.push(("arcade".into(), u32::from(self.arcade).to_string()));
        lines.push(("champion".into(), u32::from(self.champion).to_string()));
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
        settings.wide = true;
        settings.smoothing = Smoothing::Triple;
        settings.arcade = false;
        settings.level = 7;
        (settings.characters, settings.stage) = ([4, 2], STAGES[1]);
        settings.mods = vec!["a=b.zip".into(), "c d.zip".into()];
        settings.rom = Some("/some place/a=b.zip".into());
        assert_eq!(Settings::read(&settings.write()), settings);
    }

    #[test]
    fn a_broken_file_is_not_a_problem() {
        assert_eq!(Settings::read("\0\n===\nvolume=loud\nfullscreen="), Settings::default());
        assert_eq!(Settings::read("volume=300").volume, 100);
        assert_eq!(Settings::read("smooth=5").smoothing, Smoothing::Off);
        assert!(Settings::read("level=5").playing().arcade);
        assert_eq!(Settings::read("player 1=4\nplayer 2=4").characters, [0, 4]);
        assert_eq!(Settings::read("player 1=9\nplayer 2=\nplace=0\nlevel=8"), Settings::default());
    }

    #[test]
    fn only_the_computer_has_the_bosses() {
        let mut settings = Settings::read("arcade=0\nplayer 1=4\nplayer 2=9");
        assert_eq!((settings.characters, settings.playing().computer), ([4, 9], Some(3)));
        assert_eq!(settings.playing().players[1].index, 9);
        // Player 1 cannot take the boss that is left.
        settings.set_character(1, 4);
        assert_eq!(settings.characters, [0, 4]);
        settings.set_character(1, 11);
        settings.change_players();
        assert_eq!((settings.characters, settings.playing().computer), ([0, 4], None));
        assert_eq!(Settings::read("players=2\nplayer 2=8").characters, [0, 4]);
    }

    #[test]
    fn in_champion_edition_anybody_can_be_chosen() {
        let mut settings =
            Settings::read("champion=1\nplayers=2\narcade=0\nplayer 1=9\nplayer 2=9");
        settings.controls.two = true;
        assert_eq!((settings.characters, settings.has_own_stage()), ([9, 9], false));
        assert_eq!(Settings::read(&settings.write()), settings);
        assert_eq!(settings.playing().players.map(|one| one.index), [9, 9]);
        settings.set_character(0, 8);
        settings.set_character(1, 8);
        assert_eq!(settings.characters, [8, 8]);
        // Not in the other game.
        settings.play_edition(false);
        assert_eq!(settings.characters, [0, 4]);
        settings.characters = [2, 2];
        settings.play_edition(false);
        assert_eq!(settings.characters, [2, 0]);
    }

    #[test]
    fn everyone_is_the_usual_opponent() {
        let mut settings = Settings { arcade: false, ..Settings::default() };
        assert!(settings.playing().everyone && settings.has_own_stage());
        // Not for player 1, and not without the computer.
        assert_eq!(Settings::read("player 1=12").characters, [0, EVERYONE]);
        settings.set_character(0, 4);
        assert_eq!(Settings::read(&settings.write()).characters, [4, EVERYONE]);
        settings.change_players();
        assert_eq!(settings.characters, [4, 0]);
        assert!(!settings.playing().everyone);
    }
}

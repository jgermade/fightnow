//! What is kept from one time to the next, in a text file.

use crate::controls::Controls;
use fightnow_core::game::{Match, PLAYERS, STAGES};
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
    /// Who fights, as a place in the list of the game.
    pub fight: usize,
    /// The same for where.
    pub stage: usize,
    /// The last ROM set that worked.
    pub rom: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            controls: Controls::default(),
            volume: 100,
            fullscreen: false,
            wide: false,
            fight: 0,
            stage: 0,
            rom: None,
        }
    }
}

/// Reads a place in a list.
fn place(value: &str, length: usize) -> usize {
    value.parse().ok().filter(|place| *place < length).unwrap_or(0)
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
                "fight" => settings.fight = place(value, PLAYERS.len()),
                "stage" => settings.stage = place(value, STAGES.len()),
                "fullscreen" => settings.fullscreen = value == "1",
                "rom" => settings.rom = Some(value.into()),
                _ => settings.controls.load(name, value),
            }
        }
        settings
    }

    /// The chosen fight.
    pub fn playing(&self) -> Match {
        Match::choose(self.fight, self.stage).unwrap_or_default()
    }

    /// The text for the file.
    pub fn write(&self) -> String {
        let mut lines = self.controls.save();
        lines.push(("volume".into(), self.volume.to_string()));
        lines.push(("fullscreen".into(), u32::from(self.fullscreen).to_string()));
        lines.push(("wide".into(), u32::from(self.wide).to_string()));
        lines.push(("fight".into(), self.fight.to_string()));
        lines.push(("stage".into(), self.stage.to_string()));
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
        (settings.fight, settings.stage) = (3, 1);
        settings.rom = Some("/some place/a=b.zip".into());
        assert_eq!(Settings::read(&settings.write()), settings);
    }

    #[test]
    fn a_broken_file_is_not_a_problem() {
        assert_eq!(Settings::read("\0\n===\nvolume=loud\nfullscreen="), Settings::default());
        assert_eq!(Settings::read("volume=300").volume, 100);
        assert_eq!(Settings::read("fight=9\nstage=2"), Settings::default());
    }
}

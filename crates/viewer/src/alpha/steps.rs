//! Compares the fights of *Street Fighter Alpha 3* with a dump of every step.

use fightnow_core::{
    alpha::{
        AlphaSet,
        character::{Character, Frame, Style},
        fight::{Edge, Fight, Player, Random, Stick, View},
    },
    rom::Memory,
};

/// What `tools/mame/alpha_steps.lua` writes for each step: the picture, and the memory from `0xFF8000`.
const RECORD: usize = 4 + 0x1400;
const RANDOM: usize = 0xAE;
const VIEW: usize = 0x290;
const PLAYERS: [usize; 2] = [0x400, 0x800];
/// Of a player: what its controls say.
const CONTROLS: usize = 0x11B;
/// What it does when it is a special move, which we do not have yet. Some of them need no buttons.
const SPECIAL: u8 = 0xE;

/// The memory of the game before a step.
#[derive(Clone, Copy)]
struct Seen<'a>(&'a [u8]);

impl Seen<'_> {
    fn picture(self) -> usize {
        self.long_at(0)
    }

    fn long_at(self, at: usize) -> usize {
        self.0[at..at + 4].iter().fold(0, |sum, byte| sum << 8 | usize::from(*byte))
    }

    fn byte(self, at: usize) -> u8 {
        self.0[4 + at]
    }

    fn word(self, at: usize) -> u16 {
        u16::from_be_bytes([self.byte(at), self.byte(at + 1)])
    }

    fn long(self, at: usize) -> i32 {
        i32::from(self.word(at)) << 16 | i32::from(self.word(at + 2))
    }

    fn stick(self, player: usize) -> Stick {
        let bits = self.byte(player + CONTROLS);
        let is_set = |bit: u8| bits >> bit & 1 != 0;
        Stick { right: is_set(0), left: is_set(1), down: is_set(2), up: is_set(3) }
    }

    fn character(self, player: usize) -> Character {
        let style = match self.byte(player + 0x132) {
            0 => Style::A,
            1 => Style::V,
            _ => Style::X,
        };
        Character { index: self.byte(player + 0x102), style }
    }

    /// What is compared of a player, with its name.
    fn player(self, at: usize) -> Vec<(&'static str, i32)> {
        let edge = i32::from(self.byte(at + 0xAC));
        vec![
            ("x", self.long(at + 0x10)),
            ("y", self.long(at + 0x14)),
            ("action", self.word(at + 6).into()),
            ("frame", self.long(at + 0x1C)),
            ("steps", self.byte(at + 0x32).into()),
            ("looks right", self.byte(at + 0xB).into()),
            ("wants right", self.byte(at + 0x2C9).into()),
            ("in the air", self.byte(at + 0x31).into()),
            ("edge", edge),
        ]
    }
}

fn values(player: &Player) -> [i32; 9] {
    let edge = match player.edge {
        None => 0,
        Some(Edge::Left) => 1,
        Some(Edge::Right) => 2,
    };
    [
        player.x,
        player.y,
        u16::from_be_bytes(player.action.numbers()).into(),
        player.animation.frame.address as i32,
        player.animation.steps.into(),
        player.looks_right.into(),
        player.wants_right.into(),
        player.is_in_air.into(),
        edge,
    ]
}

fn differences(fight: &Fight, seen: Seen) -> Vec<String> {
    let mut found = Vec::new();
    for (index, (player, at)) in fight.players.iter().zip(PLAYERS).enumerate() {
        for ((name, theirs), ours) in seen.player(at).into_iter().zip(values(player)) {
            if ours != theirs {
                found
                    .push(format!("player {} {name}: {ours:x}, and {theirs:x} in MAME", index + 1));
            }
        }
    }
    let theirs = [seen.word(VIEW) as i16, seen.word(VIEW + 4) as i16];
    let ours = [fight.view.x, fight.view.y];
    if ours != theirs {
        found.push(format!("view: {ours:?}, and {theirs:?} in MAME"));
    }
    found
}

/// Plays the fight of a dump, from its first step until its end.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump of steps made with tools/mame/alpha_steps.lua".into());
    }
    let program: &Memory = &set.program;
    let mut records = dump.chunks_exact(RECORD).map(Seen);
    let error = |e: fightnow_core::DataError| e.to_string();
    let Some(mut before) = records.next() else { return Err("it is empty".into()) };
    let mut fight = Fight::new(program, PLAYERS.map(|at| before.character(at))).map_err(error)?;
    // They were already waiting.
    for (player, at) in fight.players.iter_mut().zip(PLAYERS) {
        if before.word(at + 4) != 0x200 || before.byte(at + 6) != 0 {
            return Err(format!("they are not still in picture {}", before.picture()));
        }
        let frame = Frame::read(program, before.long(at + 0x1C) as u32).map_err(error)?;
        player.x = before.long(at + 0x10);
        player.resume(before.byte(at + 7) != 0, frame, before.byte(at + 0x32));
    }
    fight.view = View { x: before.word(VIEW) as i16, y: before.word(VIEW + 4) as i16 };
    let mut steps = 0;
    for after in records {
        fight.random = Random(before.word(RANDOM));
        fight.step(program, PLAYERS.map(|at| before.stick(at))).map_err(error)?;
        steps += 1;
        if PLAYERS.iter().any(|at| after.byte(at + 6) == SPECIAL) {
            return Ok(format!("OK: {steps} steps, until a special move"));
        }
        let found = differences(&fight, after);
        if !found.is_empty() {
            let [a, b] = PLAYERS.map(|at| before.byte(at + CONTROLS));
            return Err(format!(
                "step {steps}, in picture {} (sticks {a:x} and {b:x}):\n  {}",
                before.picture(),
                found.join("\n  ")
            ));
        }
        before = after;
    }
    Ok(format!("OK: {steps} steps"))
}

//! Compares the fights of *Street Fighter Alpha 3* with a dump of every step.

use fightnow_core::{
    alpha::{
        AlphaSet,
        character::{Character, Frame, Style},
        fight::{Buttons, Controls, Edge, Fight, Player, Random, Stick, View},
    },
    rom::Memory,
};

/// What `tools/mame/alpha_steps.lua` writes for each step: the picture, and the memory from `0xFF8000`.
const RECORD: usize = 4 + 0x1400;
const RANDOM: usize = 0xAE;
/// How many of them can be taken before a hit in a step.
const MOST_RANDOM: usize = 24;
const PICTURES: usize = 0xB4;
const VIEW: usize = 0x290;
const PLAYERS: [usize; 2] = [0x400, 0x800];
/// Of a player: what its controls say.
const CONTROLS: usize = 0x11B;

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

    fn controls(self, player: usize) -> Controls {
        let bits = self.byte(player + CONTROLS);
        let is_set = |bit: u8| bits >> bit & 1 != 0;
        let stick = Stick { right: is_set(0), left: is_set(1), down: is_set(2), up: is_set(3) };
        Controls { stick, buttons: Buttons(self.byte(player + CONTROLS - 1)) }
    }

    fn character(self, player: usize) -> Character {
        let style = match self.byte(player + 0x132) {
            0 => Style::A,
            1 => Style::V,
            _ => Style::X,
        };
        Character { index: self.byte(player + 0x102), style }
    }

    /// What a player is doing, if we do not have it yet.
    fn missing(self, player: usize) -> Option<&'static str> {
        let [_, state, action, part] = [4, 5, 6, 7].map(|at| self.byte(player + at));
        match (state, action, part) {
            (0, 0xE | 0x10, _) => Some("a special move"),
            _ if (self.word(player + 0x50) as i16) < 0 => Some("somebody loses"),
            _ => None,
        }
    }

    /// Whether a player seems to have started a special move in the same step in which something hits them. Only what
    /// is seen of them says so.
    fn is_stopped_move(self, player: usize, index: usize, found: &[String]) -> bool {
        const JUST_HIT: i32 = 0x02_0000;
        let start = format!("player {} ", index + 1);
        let is_seen = |one: &String| {
            one.strip_prefix(&start)
                .is_some_and(|what| what.starts_with("frame") || what.starts_with("steps"))
        };
        self.long(player + 4) & 0xFF_FFFF == JUST_HIT
            && !found.is_empty()
            && found.iter().all(is_seen)
    }

    /// What is compared of a player, with its name.
    fn player(self, at: usize) -> Vec<(&'static str, i32)> {
        let edge = i32::from(self.byte(at + 0xAC));
        vec![
            ("x", self.long(at + 0x10)),
            ("y", self.long(at + 0x14)),
            ("action", self.long(at + 4) & 0xFF_FFFF),
            ("frame", self.long(at + 0x1C)),
            ("steps", self.byte(at + 0x32).into()),
            ("looks right", self.byte(at + 0xB).into()),
            ("wants right", self.byte(at + 0x2C9).into()),
            ("in the air", self.byte(at + 0x31).into()),
            ("edge", edge),
            ("attacking", self.byte(at + 0xA9).into()),
            ("distance", (self.word(at + 0x21C) as i16).into()),
            ("health", (self.word(at + 0x50) as i16).into()),
            ("stop", self.byte(at + 0x5F).into()),
            ("guard", self.byte(at + 0x24D).into()),
            ("size of the guard", self.byte(at + 0x24C).into()),
            ("speed of the guard", self.byte(at + 0x26D).into()),
            ("stun", self.byte(at + 0x2CC).into()),
            ("limit of the stun", self.byte(at + 0x2CD).into()),
            ("combo", self.byte(at + 0x5E).into()),
            ("low", self.byte(at + 0x2C8).into()),
            ("reaction", self.byte(at + 0x55).into()),
            ("meter", self.word(at + 0x11E).into()),
        ]
    }
}

fn values(player: &Player) -> [i32; 22] {
    let edge = match player.edge {
        None => 0,
        Some(Edge::Left) => 1,
        Some(Edge::Right) => 2,
    };
    [
        player.x,
        player.y,
        i32::from(player.action.state()) << 16
            | i32::from(u16::from_be_bytes(player.action.numbers())),
        player.animation.frame.address as i32,
        player.animation.steps.into(),
        i32::from(player.looks_right) | i32::from(player.is_upside_down) << 1,
        player.wants_right.into(),
        if player.harm.is_thrown { 0xFF } else { player.is_in_air.into() },
        edge,
        player.is_attacking.into(),
        player.distance.into(),
        player.health.into(),
        player.stop.into(),
        player.guard.used.into(),
        player.guard.size.into(),
        player.guard.speed.into(),
        player.stun.amount.into(),
        player.stun.limit.into(),
        player.combo.into(),
        player.is_low.into(),
        player.harm.reaction.into(),
        player.meter.into(),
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
        if before.long(at + 0x10) == 0 {
            return Ok("OK: 0 steps, as somebody is not in their place yet".into());
        }
        let frame = Frame::read(program, before.long(at + 0x1C) as u32).map_err(error)?;
        player.x = before.long(at + 0x10);
        player.distance = before.word(at + 0x21C) as i16;
        player.keep_buttons(Buttons(before.byte(at + 0x370)));
        player.health = before.word(at + 0x50) as i16;
        player.harm.reaction = before.byte(at + 0x55);
        player.meter = before.byte(at + 0x11F);
        player.guard.used = before.byte(at + 0x24D);
        player.stun.amount = before.byte(at + 0x2CC);
        player.resume(before.byte(at + 7) != 0, frame, before.byte(at + 0x32));
    }
    fight.view = View { x: before.word(VIEW) as i16, y: before.word(VIEW + 4) as i16, pictures: 0 };
    let mut steps = 0;
    let mut lucky = 0;
    for after in records {
        fight.random = Random(before.word(RANDOM));
        fight.view.pictures = before.byte(PICTURES);
        let start = fight.clone();
        fight.step(program, PLAYERS.map(|at| before.controls(at))).map_err(error)?;
        steps += 1;
        // Gen has two styles, each one with a number of its own.
        let changes = PLAYERS.iter().any(|at| before.byte(at + 0x102) != after.byte(at + 0x102));
        let missing = PLAYERS.iter().find_map(|at| after.missing(*at));
        if let Some(what) = missing.or(changes.then_some("a change of style")) {
            return Ok(format!("OK: {steps} steps, until {what}{}", others(lucky)));
        }
        // The game also takes random numbers when it looks for a special move, which we do not do yet.
        if !differences(&fight, after).is_empty() {
            let mut other = start;
            for _ in 0..MOST_RANDOM {
                other.random.roll();
                let mut other = other.clone();
                other.step(program, PLAYERS.map(|at| before.controls(at))).map_err(error)?;
                if differences(&other, after).is_empty() {
                    fight = other;
                    lucky += 1;
                    break;
                }
            }
        }
        let found = differences(&fight, after);
        if PLAYERS.iter().enumerate().any(|(index, at)| after.is_stopped_move(*at, index, &found)) {
            return Ok(format!(
                "OK: {steps} steps, until a special move that a hit stops{}",
                others(lucky)
            ));
        }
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
    Ok(format!("OK: {steps} steps{}", others(lucky)))
}

/// In how many steps the random numbers had to be others.
fn others(steps: usize) -> String {
    if steps == 0 { String::new() } else { format!(" ({steps} with other random numbers)") }
}

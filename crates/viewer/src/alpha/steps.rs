//! Compares the fights of *Street Fighter Alpha 3* with a dump of every step.

use fightnow_core::{
    DataError,
    alpha::{
        AlphaSet,
        character::{Character, Frame, Style, Way},
        fight::{
            Action, Buttons, Computer, Controls, Edge, Fight, Hand, Knife, Phase, Player, Progress,
            Random, Round, Special, Stick, View, Waits, Winner, Worn,
        },
        rank::Rank,
        secret::Secret,
    },
    rom::Memory,
};

/// What `tools/mame/alpha_steps.lua` writes for each step: the picture, the memory from `0xFF8000`, and the projectiles.
pub const RECORD: usize = FREE + 2 * 2 * (PLACES + 1);
const FREE: usize = SHOTS + 2 * PLACES * SHOT;
const SHOTS: usize = 4 + 0x1400;
/// Bytes of a projectile, and how many each player has.
const SHOT: usize = 30;
const PLACES: usize = 12;
const RANDOM: usize = 0xAE;
/// How many of them can be taken before a hit in a step.
/// Why the comparison ends.
const LOST: &str = "the round is over";
const PICTURES: usize = 0xB4;
/// How many steps there have been.
const ALL_PICTURES: usize = 0x80;
const STEPS: usize = 0x81;
const VIEW: usize = 0x290;
const PLAYERS: [usize; 2] = [0x400, 0x800];
/// How far the round is: 4 before it starts, 6 while they fight, and 0xE when it is over.
const PHASE: usize = 0xD;
/// Of a player: what its controls say.
const CONTROLS: usize = 0x11B;

/// What there would be of a step in a dump, from all the memory of the game from `0xFF8000`.
pub fn part_of(picture: &[u8], memory: &[u8]) -> Vec<u8> {
    /// Where the projectiles are, the size of each one, and what is taken of them.
    const ALL_SHOTS: usize = 0x1400;
    const SIZE: usize = 0x100;
    const WORDS: [usize; SHOT / 2] =
        [0, 2, 4, 6, 0xA, 0x10, 0x12, 0x14, 0x16, 0x1C, 0x1E, 0x32, 0x50, 0x72, 0xCC];
    /// Where the lists of free places start, and how many each one has.
    const LISTS: usize = 0x6E84;
    const COUNTS: usize = LISTS + 0x32;
    let word = |at: usize| [memory[at], memory[at + 1]];
    let mut record = [picture, &memory[..SHOTS - 4]].concat();
    for shot in 0..2 * PLACES {
        record.extend(WORDS.iter().flat_map(|at| word(ALL_SHOTS + SIZE * shot + at)));
    }
    for player in 0..2 {
        record.extend([0, memory[COUNTS + player]]);
        let list = usize::from(u16::from_be_bytes(word(LISTS + 2 * player))) & 0x7FFF;
        record.extend((0..PLACES).flat_map(|one| word(list + 2 * one)));
    }
    record
}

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

    /// How far a motion is.
    fn motion(self, at: usize, slot: u8) -> [u8; 8] {
        let from = match slot {
            14 => 0x388,
            15 => 0x320,
            _ => 0x180 + 8 * usize::from(slot),
        };
        std::array::from_fn(|byte| self.byte(at + from + byte))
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

    /// The computer, if it plays with one of them.
    fn computer(self, player: usize) -> Option<Computer> {
        (self.byte(player + 0x125) != 0).then(|| Computer::read(|at| self.byte(player + at)))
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
        Character { index: self.byte(player + 0x102), style, is_bare: self.lacks(player, 0x6A) }
    }

    /// Whether a player stands, or is about to, and nothing is left of what they did before.
    fn is_still(self, player: usize) -> bool {
        self.word(player + 4) == 0x200
            && self.byte(player + 6) == 0
            && self.byte(player + 7) <= 2
            && self.long(player + 0x10) != 0
            && [0x5F, 0x256, 0x24E, 0x2CE, 0xB9, 0x238, 0x23C]
                .iter()
                .all(|at| self.byte(player + at) == 0)
            && self.word(player + 0x50) as i16 >= 0
    }

    /// What a player is doing, if we do not have it yet.
    fn missing(self, player: usize) -> Option<&'static str> {
        let [_, state, action, part] = [4, 5, 6, 7].map(|at| self.byte(player + at));
        match (state, action, part) {
            (0, 0xE | 0x10, _) if !self.special(player).is_some_and(|(is_done, _)| is_done) => {
                Some("a special move")
            }
            // The next round is being prepared.
            _ if self.byte(PHASE) == 0xE || self.byte(PHASE) < 6 => Some(LOST),
            _ => None,
        }
    }

    /// Whether *Vega* has lost his claw or his mask.
    fn lacks(self, player: usize, piece: usize) -> bool {
        const VEGA: u8 = 28;
        self.byte(player + 0x102) == VEGA && self.byte(player + piece) == 0
    }

    /// What *Cody* has in his hand.
    /// It has a digit in each half of a byte.
    fn score(&self, at: usize) -> u32 {
        let digits = [0x110, 0x112].map(|half| u32::from(self.word(at + half)));
        format!("{:04x}{:04x}", digits[0], digits[1]).parse().unwrap_or(u32::MAX)
    }

    fn hand(self, player: usize) -> Hand {
        const CODY: u8 = 27;
        match self.byte(player + 0x1E4) {
            _ if self.byte(player + 0x102) != CODY => Hand::Empty,
            0 => Hand::Empty,
            1 => Hand::Throws,
            _ => Hand::Holds,
        }
    }

    /// Where the players are. In some fights a third one goes with the second (`$138`).
    fn places(self) -> Vec<usize> {
        const THIRD: [usize; 2] = [0xC00, 0x1000];
        let [first, second] = PLAYERS;
        match self.word(0x138) {
            2 => [&[first], &THIRD[..]].concat(),
            4 => [&[second], &THIRD[..]].concat(),
            // Those who play are the first one and the third one, or the third one and the second one.
            6 if self.byte(0xAC) & 1 != 0 => vec![first, THIRD[0], second],
            6 => vec![THIRD[0], second, first],
            _ => PLAYERS.to_vec(),
        }
    }

    /// Which one the first of three looks at.
    fn target(self) -> usize {
        let places = self.places();
        let alone = usize::from(self.word(0x138) == 6 && self.byte(0xAC) & 1 != 0);
        let at = usize::from(self.word(places[alone] + 0x38)).wrapping_sub(0x8000);
        places.iter().position(|one| *one == at).unwrap_or(1 - alone)
    }

    fn all_controls(self) -> [Controls; 2] {
        let places = self.places();
        [0, 1].map(|index| self.controls(places[index]))
    }

    /// Those of the third one, if a person plays with them.
    fn friend(self) -> Controls {
        self.places().get(2).map_or(Controls::default(), |at| self.controls(*at))
    }

    /// The special move that a player is doing, and whether we have it.
    fn special(self, player: usize) -> Option<(bool, Special)> {
        let [_, state, action, _] = [4, 5, 6, 7].map(|at| self.byte(player + at));
        let special = Special { id: self.byte(player + 0xAA), is_super: action == 0x10 };
        (state == 0 && matches!(action, 0xE | 0x10))
            .then(|| (special.is_done(self.byte(player + 0x102)), special))
    }

    /// What is compared of the projectiles.
    fn shots(self) -> Vec<[i32; 12]> {
        let mut all = Vec::new();
        for place in 0..2 * PLACES {
            let at = SHOTS + SHOT * place;
            let word = |one: usize| {
                i32::from(self.0[at + 2 * one]) << 8 | i32::from(self.0[at + 2 * one + 1])
            };
            if word(0) >> 8 == 0 {
                continue;
            }
            all.push([
                place as i32,
                (word(0) >> 8 == 1).into(),
                word(1),
                // Nothing else matters when it is gone.
                if word(2) >> 8 == 6 { 6 << 16 } else { word(2) << 8 | word(3) >> 8 },
                word(4) & 0xFF,
                word(5) << 16 | word(6),
                word(7),
                word(9) << 16 | word(10),
                word(11) >> 8,
                i32::from(word(12) as i16),
                word(13) >> 8,
                word(14) >> 8,
            ]);
        }
        all
    }

    /// Where the next projectiles of each player go, the last one first, and the fractions that each place has.
    fn free_shots(self) -> ([Vec<u8>; 2], [[[i32; 2]; PLACES]; 2]) {
        let word = |at: usize| u16::from_be_bytes([self.0[at], self.0[at + 1]]);
        let places = [0, 1].map(|player| {
            let at = FREE + 2 * (PLACES + 1) * player;
            let count = usize::from(word(at)).min(PLACES);
            let first = 0x9400 + 0x100 * (PLACES * player) as u16;
            (1..=count)
                .rev()
                .map(|one| (word(at + 2 * one).wrapping_sub(first) >> 8) as u8)
                .collect()
        });
        let rests = [0, 1].map(|player| {
            core::array::from_fn(|place| {
                let at = SHOTS + SHOT * (PLACES * player + place);
                [5, 7].map(|one| {
                    (u32::from(word(at + 2 * one)) << 16 | u32::from(word(at + 2 * one + 2)))
                        .cast_signed()
                })
            })
        });
        (places, rests)
    }

    /// Whether nobody has thrown anything.
    fn are_places_free(self) -> bool {
        (0..2 * PLACES).all(|place| self.0[SHOTS + SHOT * place] == 0)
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
            // It is 2 for *Dan* when he only provokes.
            ("low", self.byte(at + 0x2C8).min(1).into()),
            ("reaction", self.byte(at + 0x55).into()),
            ("meter", self.word(at + 0x11E).into()),
            ("colors", self.byte(at + 0x2A0).into()),
            ("colors for some steps", flash([0x2AE, 0x2AD].map(|one| self.byte(at + one)))),
            ("trembling", self.byte(at + 0x27B).into()),
            ("fallen", self.byte(at + 0x2CA).into()),
            ("projectiles", self.byte(at + 0x238).into()),
        ]
    }
}

/// The colors for some steps, if there are any left.
fn flash([kind, left]: [u8; 2]) -> i32 {
    if left == 0 { 0 } else { i32::from(kind) << 8 | i32::from(left) }
}

fn values(player: &Player) -> [i32; 27] {
    let edge = match player.edge {
        None => 0,
        Some(Edge::Left) => 1,
        Some(Edge::Right) => 2,
    };
    [
        player.x,
        player.y,
        i32::from(player.action.state()) << 16
            | i32::from(u16::from_be_bytes(player.action.numbers(player.character.index))),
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
        player.glow.kind.into(),
        flash(player.glow.flash),
        player.glow.trembles.into(),
        player.has_fallen().into(),
        player.shots.into(),
    ]
}

/// The special moves that start in the game, and are not the same here.
fn starts(fight: &Fight, seen: Seen) -> Vec<String> {
    let mut found = Vec::new();
    for (index, (player, at)) in fight.players.all().zip(seen.places()).enumerate() {
        let theirs = seen.special(at).map(|(_, special)| special);
        let ours = match player.action {
            Action::Special { special, .. } => Some(special),
            _ => None,
        };
        if ours != theirs {
            found.push(format!("player {} starts {ours:?}, and {theirs:?} in MAME", index + 1));
        }
    }
    found
}

/// What is compared of the round.
fn round(round: &Round, seen: Seen) -> [(&'static str, u8, u8); 6] {
    let winner = match round.winner {
        None => 0,
        Some(Winner::Player(side)) => side + 1,
        Some(Winner::Nobody) => 3,
    };
    // Those of *Juni* and *Juli* have the numbers 2 and 3.
    let poses = match (seen.word(0x138), seen.byte(0x10B)) {
        (2, both) => both & 1 | u8::from(both & 0xC == 0xC) << 1,
        (6, all) => {
            let sides = [u8::from(all & 3 == 3), all >> 2 & 1];
            let [first, second] = if seen.byte(0xAC) & 1 != 0 { [0, 1] } else { [1, 0] };
            sides[first] | sides[second] << 1
        }
        (_, poses) => poses,
    };
    let done = u8::from(round.are_done[0]) | u8::from(round.are_done[1]) << 1;
    [
        ("clock", round.time, seen.byte(0x109)),
        ("ticks", round.ticks, seen.byte(0x10A)),
        ("winner", winner, seen.byte(0x10C)),
        ("end", round.is_safe().into(), u8::from(seen.byte(0x107) == 0xFF)),
        ("poses", done, poses),
        ("slow steps", round.slow[0], seen.byte(0x11C)),
    ]
}

fn differences(fight: &Fight, seen: Seen) -> Vec<String> {
    let mut found = Vec::new();
    for (index, (player, at)) in fight.players.all().zip(seen.places()).enumerate() {
        for ((name, theirs), ours) in seen.player(at).into_iter().zip(values(player)) {
            if ours != theirs {
                found
                    .push(format!("player {} {name}: {ours:x}, and {theirs:x} in MAME", index + 1));
            }
        }
        if let (Some(ours), Some(theirs)) = (player.computer(), seen.computer(at)) {
            for ((name, ours), (_, theirs)) in ours.told().into_iter().zip(theirs.told()) {
                if ours != theirs {
                    found.push(format!(
                        "computer {}'s {name}: {ours:x}, and {theirs:x} in MAME",
                        index + 1
                    ));
                }
            }
            // It does not look for motions.
            continue;
        }
        for (slot, Progress(ours)) in player.motions() {
            let theirs = seen.motion(at, slot);
            if ours != theirs {
                found.push(format!(
                    "player {} motion {slot}: {ours:x?}, and {theirs:x?} in MAME",
                    index + 1
                ));
            }
        }
    }
    for (index, (player, at)) in fight.players.all().zip(seen.places()).enumerate() {
        let worn = [!player.character.is_bare, player.has_mask];
        let theirs_worn = [0x6A, 0x6B].map(|piece| !seen.lacks(at, piece));
        if worn != theirs_worn {
            found.push(format!(
                "player {} claw and mask: {worn:?}, and {theirs_worn:?} in MAME",
                index + 1
            ));
        }
        let theirs = seen.hand(at);
        if fight.knife.is_some() && player.hand != theirs {
            found.push(format!(
                "player {} hand: {:?}, and {theirs:?} in MAME",
                index + 1,
                player.hand
            ));
        }
    }
    for (index, at) in seen.places().into_iter().enumerate() {
        let (ours, theirs) = (fight.shots.is_known(index), seen.word(at + 0xA4) != 0);
        if ours != theirs {
            let mine = fight.shots.iter().filter(|shot| usize::from(shot.owner) == index);
            let all: Vec<_> = mine.map(|shot| (shot.kind, shot.numbers())).collect();
            found.push(format!(
                "player {} last projectile: {ours}, and {theirs} in MAME, of {all:?}",
                index + 1
            ));
        }
    }
    for (name, ours, theirs) in round(&fight.next_round(), seen) {
        if ours != theirs {
            found.push(format!("round's {name}: {ours:x}, and {theirs:x} in MAME"));
        }
    }
    let ours: Vec<_> = fight
        .shots
        .iter()
        .map(|shot| {
            let [side, place] = shot.place;
            let [state, how, part] = shot.numbers();
            [
                i32::from(side) * PLACES as i32 + i32::from(place),
                shot.is_ready.into(),
                u16::from_be_bytes(shot.kind).into(),
                i32::from_be_bytes([0, state, how, part]),
                shot.looks_right.into(),
                shot.x,
                shot.y >> 16,
                shot.animation.frame.address as i32,
                shot.animation.steps.into(),
                shot.hits.into(),
                shot.number.into(),
                shot.damage.into(),
            ]
        })
        .collect();
    let mut theirs = seen.shots();
    for shot in &mut theirs {
        // The number of this one is whatever its owner did last, and nothing looks at it. Its column starts with the
        // fraction of something else that was there before, which the dumps do not have.
        const BOMB: i32 = 0x1F00;
        /// The shadow of a player with style V active has nothing else than its place and its frame. One that waits to
        /// start does not have them yet.
        const SHADOW: i32 = 0x2200;
        const DOUBLES: [i32; 2] = [0x1700, 0x1701];
        const STATE: usize = 3;
        const FRAME: usize = 7;
        const DAMAGE: usize = 11;
        const ROW: usize = 6;
        if let Some(same) = ours.iter().find(|one| one[0] == shot[0]) {
            let is_shadow = shot[KIND] == SHADOW || DOUBLES.contains(&shot[KIND]);
            if is_shadow {
                shot[FRAME + 1..].copy_from_slice(&same[FRAME + 1..]);
            } else if shot[STATE] == 0 && same[STATE] == 0 {
                shot[FRAME..=FRAME + 1].copy_from_slice(&same[FRAME..=FRAME + 1]);
                shot[DAMAGE] = same[DAMAGE];
                // Some of them do not have a place either.
                if shot[COLUMN] >> 16 == 0 && shot[ROW] == 0 {
                    [shot[COLUMN], shot[ROW]] = [same[COLUMN], same[ROW]];
                }
            }
        }
        const KIND: usize = 2;
        const COLUMN: usize = 5;
        const NUMBER: usize = 10;
        if shot[KIND] == BOMB
            && let Some(same) = ours.iter().find(|one| one[0] == shot[0])
        {
            shot[NUMBER] = same[NUMBER];
            if (shot[COLUMN] - same[COLUMN]).abs() >> 16 <= 1 {
                shot[COLUMN] = same[COLUMN];
            }
        }
    }
    if ours != theirs {
        found.push(format!("projectiles: {ours:x?}, and {theirs:x?} in MAME"));
    }
    if fight.players.third.is_some() && fight.players.target != seen.target() {
        let [ours, theirs] = [fight.players.target, seen.target()];
        found.push(format!("target: {ours}, and {theirs} in MAME"));
    }
    let theirs = [seen.word(VIEW) as i16, seen.word(VIEW + 4) as i16];
    let ours = [fight.view.x, fight.view.y];
    if ours != theirs {
        found.push(format!("view: {ours:?}, and {theirs:?} in MAME"));
    }
    found
}

/// What the comparison cannot read, so it goes on as it was.
type Things = (Option<Knife>, [Option<Worn>; 3]);

/// A fight as it is when both players stand still.
/// The stage, counted by two, and that of *Vega*.
const STAGE: usize = 0x100;
const CAGE: u16 = 2 * 28;

/// A new one with those that there are.
fn new(program: &Memory, seen: Seen) -> Result<Fight, DataError> {
    let characters: Vec<_> = seen.places().into_iter().map(|at| seen.character(at)).collect();
    let mut fight = Fight::new(program, [characters[0], characters[1]])?;
    if let Some(third) = characters.get(2) {
        match seen.word(0x138) {
            6 => fight.join_friend(program, usize::from(seen.byte(0xAC) & 1), *third)?,
            _ => fight.join(program, 0, *third)?,
        }
    }
    const SECRETS: [(usize, Secret); 3] =
        [(0xEB, Secret::Classic), (0xEC, Secret::Mazi), (0xF0, Secret::Saikyo)];
    for (side, at) in seen.places().into_iter().take(2).enumerate() {
        if let Some((_, secret)) = SECRETS.iter().find(|(flag, _)| seen.byte(at + flag) != 0) {
            fight.play_in(side, *secret);
        }
    }
    Ok(fight)
}

fn resume(program: &Memory, seen: Seen, before: Option<Things>) -> Result<Fight, DataError> {
    let mut fight = new(program, seen)?;
    for (player, at) in fight.players.all_mut().zip(seen.places()) {
        let frame = Frame::read(program, seen.long(at + 0x1C) as u32)?;
        player.play_alone(seen.computer(at));
        player.has_last_bison = seen.byte(at + 0x15D) != 0;
        player.has_cage = seen.word(STAGE) == CAGE;
        player.way = match seen.byte(at + 0x3C) {
            0 => Way::None,
            1 => Way::Forward,
            0xFF => Way::Back,
            _ => Way::Unknown,
        };
        player.x = seen.long(at + 0x10);
        player.looks_right = seen.byte(at + 0xB) & 1 != 0;
        player.wants_right = seen.byte(at + 0x2C9) != 0;
        player.distance = seen.word(at + 0x21C) as i16;
        player.resume_inputs([0, 2, 4, 6].map(|back| seen.word(at + 0x370 + back)));
        player.health = seen.word(at + 0x50) as i16;
        player.harm.reaction = seen.byte(at + 0x55);
        player.meter = seen.byte(at + 0x11F);
        player.score = seen.score(at);
        player.glow.kind = seen.byte(at + 0x2A0);
        player.glow.flash = [0x2AE, 0x2AD].map(|one| seen.byte(at + one));
        player.glow.trembles = seen.byte(at + 0x27B);
        player.guard.size = seen.byte(at + 0x24C);
        player.guard.used = seen.byte(at + 0x24D);
        player.guard.speed = seen.byte(at + 0x26D);
        player.stun.amount = seen.byte(at + 0x2CC);
        player.stun.limit = seen.byte(at + 0x2CD);
        for slot in 0..16 {
            player.resume_motion(slot, Progress(seen.motion(at, slot)));
        }
        player.resume(seen.byte(at + 7) != 0, frame, seen.byte(at + 0x32));
        player.resume_waits(Waits {
            guard: seen.byte(at + 0x24B),
            edge: seen.byte(at + 0xAC),
            is_by_shot: seen.byte(at + 0x239) != 0,
            longest_guard: seen.byte(at + 0x278),
            stun: seen.byte(at + 0x2CB),
            safe: seen.byte(at + 0x25D),
            safe_from_holds: seen.byte(at + 0x23F),
            jabs: seen.byte(at + 0x2AC),
            charge: seen.byte(at + 0x1E0),
            counts: {
                const GUY: u8 = 7;
                const KARIN: u8 = 29;
                let first = match seen.byte(at + 0x102) {
                    GUY => 0x1D0,
                    KARIN => 0x1FB,
                    _ => 0x1FD,
                };
                [first, 0x1FE, 0x1FF].map(|one| seen.byte(at + one))
            },
            taunts: seen.byte(at + 0xBC),
            stops_for: [0x23E, 0x293].map(|one| seen.byte(at + one)),
        });
    }
    let hands: Vec<_> = seen.places().into_iter().map(|at| seen.hand(at)).collect();
    for (player, &hand) in fight.players.all_mut().zip(&hands) {
        player.hand = hand;
    }
    let (knife, worn) = before.unwrap_or_default();
    if let Some(now) = &mut fight.knife {
        now.resume(knife, &hands);
    }
    if before.is_some() {
        fight.worn = worn;
    }
    if fight.players.third.is_some() {
        fight.players.target = seen.target();
        let alone = seen.places()[fight.players.alone()];
        fight.players.keeps_target = seen.byte(alone + 0x25E);
    }
    // The game has already done this part of the next step.
    let waits = seen.byte(0x124) | seen.byte(0x125) != 0;
    [fight.round.time, fight.round.ticks] = [0x109, 0x10A].map(|at| seen.byte(at));
    fight.round.ticks += u8::from(!waits);
    fight.round.number = seen.byte(0x103);
    let places = seen.places();
    fight.round.wins = [0, 1].map(|side| seen.byte(places[side] + 0x126));
    fight.has_first = seen.byte(0x135) != 0;
    // They give points.
    fight.signs.follow_blows(program)?;
    let (places, rests) = seen.free_shots();
    fight.shots.resume(places, rests);
    fight.view =
        View { x: seen.word(VIEW) as i16, y: seen.word(VIEW + 4) as i16, ..View::default() };
    Ok(fight)
}

/// Follows how the players come in before the first round, from the first step of a dump until the round starts. If two of them go
/// together nobody comes in, and it goes on until the end of the dump.
pub fn follow_intros(
    set: &AlphaSet,
    dump: &[u8],
    look: &mut dyn FnMut(usize, &mut Fight) -> Result<(), String>,
) -> Result<String, String> {
    let program: &Memory = &set.program;
    let error = |e: DataError| e.to_string();
    let records: Vec<_> = dump.chunks_exact(RECORD).map(Seen).collect();
    let are_friends = records.first().is_some_and(|seen| seen.word(0x138) == 6);
    let (starts, state) = if are_friends { (2, 0x200) } else { (1, 0x20E) };
    let places = records.first().map(|seen| seen.places()).unwrap_or_default();
    let has_started = |seen: &Seen| places.iter().all(|at| seen.word(at + 4) == state);
    let Some(first) = records.get(starts).filter(|seen| has_started(seen)).copied() else {
        return Err("they do not come in".into());
    };
    let mut fight = new(program, first).map_err(error)?;
    for (player, at) in fight.players.all_mut().zip(first.places()) {
        player.play_alone(first.computer(at));
        player.has_last_bison = first.byte(at + 0x15D) != 0;
        player.has_kick_colors = first.byte(at + 0x128) != 0;
    }
    fight.open(program, 0).map_err(error)?;
    let mut steps = 0;
    let mut shakes = Shakes::default();
    for (index, pair) in records.windows(2).enumerate().skip(starts - 1) {
        let [before, after] = pair else { break };
        fight.random = Random(before.word(RANDOM));
        fight.friend = if index == starts - 1 { Controls::default() } else { before.friend() };
        fight.view.pictures = before.byte(PICTURES);
        fight.view.all_pictures = before.byte(ALL_PICTURES);
        fight.view.steps = before.byte(STEPS);
        for (player, at) in fight.players.all_mut().zip(before.places()) {
            player.set_level(before.byte(at + 0x127));
            // It fills in the first round.
            player.meter = after.byte(at + 0x11F);
        }
        fight.sounds.clear();
        // The first step only prepares them, and does not look at their sticks.
        let controls =
            if index == starts - 1 { [Controls::default(); 2] } else { before.all_controls() };
        fight.step(program, controls).map_err(error)?;
        steps += 1;
        let found = differences(&fight, *after);
        if !found.is_empty() {
            return Err(format!(
                "step {}, in picture {}:\n  {}",
                index + 1,
                after.picture(),
                found.join("\n  ")
            ));
        }
        shakes.see(&fight, *before, *after);
        look(index + 1, &mut fight)?;
    }
    Ok(format!("OK: {steps} steps{}", shakes.told()))
}

/// Plays the fight of a dump, from its first step until its end. After what we do not have yet, it goes on from where
/// both players stand still again.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    follow(set, dump, &mut |_, _| Ok(()))
}

/// The same, and shows the fight after each step that is right, with the number of the record that it is in.
pub fn follow(
    set: &AlphaSet,
    dump: &[u8],
    look: &mut dyn FnMut(usize, &mut Fight) -> Result<(), String>,
) -> Result<String, String> {
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump of steps made with tools/mame/alpha_steps.lua".into());
    }
    let program: &Memory = &set.program;
    let mut records = dump.chunks_exact(RECORD).map(Seen);
    let error = |e: fightnow_core::DataError| e.to_string();
    let Some(mut before) = records.next() else { return Err("it is empty".into()) };
    let mut fight = Some(resume(program, before, None).map_err(error)?);
    let mut first = fight.as_ref().map(|fight| (None, fight.worn)).unwrap_or_default();
    for (worn, at) in first.1.iter_mut().zip(before.places()) {
        for _ in 0..before.byte(at + 0x5E) {
            worn.iter_mut().for_each(Worn::count_hit);
        }
    }
    if !before.places().iter().all(|at| before.is_still(*at)) {
        // The computer does not wait there.
        if !before.places().iter().any(|at| before.computer(*at).is_some()) {
            return Ok("OK: 0 steps, as they are not in their places yet".into());
        }
        fight = None;
    }
    // The dumps with the computer start before the fight.
    if before.places().iter().any(|at| before.missing(*at) == Some(LOST)) {
        fight = None;
    }
    let has_computer = before.byte(before.places()[1] + 0x125) != 0;
    let mut ranks = if has_computer { all_ranks(before) } else { Vec::new() };
    let mut misfits = Vec::new();
    let mut scores = Vec::new();
    let mut steps = 0;
    // They can have been hit already.
    let mut things: Option<Things> = Some(first);
    let mut missed = [0; 2];
    let mut shakes = Shakes::default();
    let mut taken = 0;
    for (record, after) in records.enumerate() {
        let what = |after: Seen| after.places().iter().find_map(|at| after.missing(*at));
        let Some(now) = &mut fight else {
            if what(after) == Some(LOST) && steps > 0 {
                return Ok(format!(
                    "OK: {steps} steps, until {LOST}{}{}{}",
                    specials(missed),
                    others(taken),
                    shakes.told()
                ));
            }
            if let Some((_, worn)) = &mut things {
                for (worn, at) in worn.iter_mut().zip(after.places()) {
                    if let ([2, 0, 0], Some(worn)) =
                        ([5, 6, 7].map(|one| after.byte(at + one)), worn)
                    {
                        worn.count_hit();
                    }
                }
            }
            // When two go together, they do not come in, and the computer moves as soon as the round starts.
            let is_starting =
                after.word(0x138) == 6 && after.byte(PHASE) == 6 && before.byte(PHASE) == 4;
            if after.places().iter().all(|at| after.is_still(*at))
                && after.are_places_free()
                && (is_starting || what(after).is_none())
            {
                fight = Some(resume(program, after, things).map_err(error)?);
                if has_computer {
                    ranks = all_ranks(after);
                }
            }
            before = after;
            continue;
        };
        things = Some((now.knife, now.worn));
        now.random = Random(before.word(RANDOM));
        now.friend = before.friend();
        now.view.pictures = before.byte(PICTURES);
        now.view.all_pictures = before.byte(ALL_PICTURES);
        now.view.steps = before.byte(STEPS);
        for (player, at) in now.players.all_mut().zip(before.places()) {
            player.leave(before.word(at + 0x3A));
            // How well the computer plays changes with how the other one does.
            player.set_level(before.byte(at + 0x127));
        }
        let was_fight = now.round.phase == Phase::Fight;
        now.sounds.clear();
        let start = now.clone();
        // The script lends some while they do a special move.
        let lend = |fight: &mut Fight| {
            for (player, at) in fight.players.all_mut().zip(after.places()) {
                if after.special(at).is_some() && after.byte(at + 0x11F) == 0x90 {
                    player.meter = 0x90;
                }
            }
            fight.players.share_meter();
        };
        // The dumps do not have the steps in which the players do not move.
        let go_on = |fight: &mut Fight| -> Result<(), DataError> {
            fight.step(program, before.all_controls())?;
            while fight.next_round().is_still {
                let left = fight.shakes.map(|one| one.saturating_sub(1));
                // Sometimes there are two steps in a picture.
                if fight.view.pictures != after.byte(PICTURES).wrapping_sub(1) {
                    fight.view.pictures = fight.view.pictures.wrapping_add(1);
                }
                fight.step(program, Default::default())?;
                fight.shakes = fight.shakes.or(left);
            }
            Ok(())
        };
        go_on(now).map_err(error)?;
        let credit = std::mem::take(&mut now.players[0].credit);
        let is_decided = was_fight && now.round.phase != Phase::Fight;
        let health = now.players[0].health;
        for rank in &mut ranks {
            if is_decided {
                // It goes before all the other things of the step.
                let mut random = Random(before.word(RANDOM));
                rank.end_round(program, &now.round, 0, health, &mut random).map_err(error)?;
            }
            rank.step(credit);
        }
        ranks.retain(|rank| rank.level() == after.byte(LEVEL));
        if ranks.is_empty() && has_computer {
            {
                misfits.push(record + 1);
            }
            ranks = all_ranks(after);
        }
        lend(now);
        steps += 1;
        if has_computer {
            // The dump is made when the signs have already done the next step.
            let theirs = before.score(before.places()[0]);
            let tally = now.tally.filter(|_| start.tally.is_none()).map_or(0, |one| one.points());
            let ours = start.players[0].score + now.signs.news.points[0] + tally;
            if ours != theirs {
                scores.push((record, ours, theirs));
                now.players[0].score = (now.players[0].score + theirs).saturating_sub(ours);
            }
        }
        if what(after).is_none() && !differences(now, after).is_empty() {
            // Things of the stage, which are not done, may have taken some numbers before a blow.
            let left = numbers(now.random.0, after.word(RANDOM)).unwrap_or(0);
            for others_take in 1..=left {
                let mut again = start.clone();
                again.others_take = others_take;
                go_on(&mut again).map_err(error)?;
                lend(&mut again);
                if differences(&again, after).is_empty() {
                    *now = again;
                    taken += 1;
                    break;
                }
            }
        }
        let picture = after.picture();
        if let Some(what) = what(after) {
            let wrong = starts(now, after);
            if !wrong.is_empty() {
                return Err(format!(
                    "step {}, in picture {picture}: {}",
                    record + 1,
                    wrong.join("; ")
                ));
            }
            if what == LOST {
                return Ok(format!(
                    "OK: {steps} steps, until {what}{}{}{}{}",
                    specials(missed),
                    others(taken),
                    ranked(&misfits) + &scored(&scores),
                    shakes.told()
                ));
            }
            missed[0] += 1;
            fight = None;
        } else {
            let found = differences(now, after);
            if PLAYERS.iter().enumerate().any(|(one, at)| after.is_stopped_move(*at, one, &found)) {
                missed[1] += 1;
                fight = None;
            } else if !found.is_empty() {
                let [a, b] = PLAYERS.map(|at| before.byte(at + CONTROLS));
                return Err(format!(
                    "step {}, in picture {picture} (sticks {a:x} and {b:x}, {} random numbers, and {} in MAME):\n  {}",
                    record + 1,
                    told(before.word(RANDOM), now.random.0),
                    told(before.word(RANDOM), after.word(RANDOM)),
                    found.join("\n  ")
                ));
            }
        }
        if let Some(now) = &mut fight {
            shakes.see(now, before, after);
            look(record + 1, now)?;
        }
        before = after;
    }
    Ok(format!("OK: {steps} steps{}{}{}", specials(missed), others(taken), shakes.told()))
}

/// How the blows shake the picture (`$123`).
#[derive(Default)]
struct Shakes {
    /// Steps that are left, once it is known.
    left: Option<u8>,
    /// How many times they were the same.
    same: usize,
    /// What the players did when they were not.
    wrong: Vec<String>,
}

impl Shakes {
    const LEFT: usize = 0x123;

    fn see(&mut self, fight: &Fight, before: Seen, after: Seen) {
        let theirs = after.byte(Self::LEFT);
        // Ours is seen before the stage counts the step.
        let ours = fight.shakes.or(self.left).unwrap_or(before.byte(Self::LEFT)).saturating_sub(1);
        let ours = ours + fight.shakes_more;
        // The dumps do not have some of the steps, in which it goes on too.
        const MOST: u8 = 3;
        let is_same = theirs <= ours && (fight.shakes.is_none() || ours - theirs < MOST);
        if !is_same {
            let state = |seen: Seen| {
                PLAYERS.map(|at| format!("{}:{:08x}", seen.byte(at + 0x102), seen.long(at + 4)))
            };
            let [from, to] = [state(before), state(after)];
            self.wrong.push(format!("{ours:x}/{theirs:x} {} {}", from.join(","), to.join(",")));
        } else if fight.shakes.is_some() || fight.shakes_more != 0 {
            self.same += 1;
        }
        self.left = Some(theirs);
    }

    fn told(&self) -> String {
        match (self.same, self.wrong.len()) {
            (0, 0) => String::new(),
            (same, 0) => format!(" ({same} shakes)"),
            (same, _) => format!(" ({same} shakes, and others in {})", self.wrong.join("; ")),
        }
    }
}

/// In how many steps something else took random numbers before a blow.
fn others(taken: usize) -> String {
    if taken == 0 { String::new() } else { format!(" ({taken} after the numbers of others)") }
}

/// The steps in which the computer starts to play better or worse and it is not known why.
fn ranked(misfits: &[usize]) -> String {
    if misfits.is_empty() { String::new() } else { format!(" (another level in {misfits:?})") }
}

/// The steps in which the points are others, with ours and theirs.
fn scored(scores: &[(usize, u32, u32)]) -> String {
    if scores.is_empty() { String::new() } else { format!(" (other points in {scores:?})") }
}

/// How many random numbers there are from one to another, if they are near.
fn numbers(from: u16, to: u16) -> Option<u8> {
    const MOST: u8 = 32;
    let mut random = Random(from);
    (0..MOST).find(|_| {
        let is_it = random.0 == to;
        random.roll();
        is_it
    })
}

/// The same, to read it.
fn told(from: u16, to: u16) -> String {
    numbers(from, to).map_or_else(|| "many".into(), |count| count.to_string())
}

/// How many special moves have been skipped.
fn specials([started, stopped]: [usize; 2]) -> String {
    match started + stopped {
        0 => String::new(),
        _ => format!(" ({started} special moves, and {stopped} that a hit stopped)"),
    }
}

/// How well the computer plays now (`$12E`), and the setting of the machine.
const LEVEL: usize = 0x12F;
const SETTING: usize = 0xBE;

/// What the original could think of the person, as the dumps only have the level that it gives.
fn all_ranks(seen: Seen) -> Vec<Rank> {
    let points = 8 * i16::from(seen.byte(LEVEL));
    let waits = 1..=Rank::LONGEST;
    waits
        .flat_map(|wait| {
            (points..points + 8).map(move |one| Rank::resume(seen.byte(SETTING), one, wait))
        })
        .collect()
}

//! How two characters with something to settle come in when they are going to talk before the fight (`0x2A0C6`).
//!
//! Only some pairs have it, and the rest come in as always. In both cases they wait for the end of the talk.

use super::{
    Action, Player, effects,
    intro::READY,
    script::{
        Do::{self, *},
        If::*,
        Part, Scene, Script,
    },
};
use crate::{
    DataError,
    alpha::character::{List, byte, word},
    rom::Memory,
};

const KEN: u8 = 1;
const BISON: u8 = 10;
const SAKURA: u8 = 13;
const ZANGIEF: u8 = 16;
/// The first part of these ways. Those of each character have lower numbers.
const FIRST_PART: u8 = 0x80;
/// What the player and the computer do for each entry of the lists (`0x2B8B4` and `0x2B968`).
const WAYS: [[u8; 14]; 2] = [
    [2, 2, 2, 2, 2, 2, 2, 0x10, 0x10, 0x12, 2, 2, 0x12, 0xE],
    [2, 4, 6, 8, 0xA, 0xC, 0xE, 0xE, 2, 0xE, 0x14, 0x16, 0x16, 2],
];

/// The way in which one of them comes, if they are one of the pairs (`0x2B854`).
fn way(
    program: &Memory,
    person: u8,
    computer: u8,
    is_computer: bool,
) -> Result<Option<u8>, DataError> {
    const PAIRS: u32 = 0xD_FA52;
    const LAST: u8 = 0x80;
    let mut at = PAIRS + u32::from(word(program, PAIRS + 2 * u32::from(person))?);
    loop {
        let who = byte(program, at)?;
        if who >= LAST {
            return Ok(None);
        }
        if who == computer {
            let entry = usize::from(byte(program, at + 1)? / 2);
            return Ok(WAYS[usize::from(is_computer)].get(entry).copied());
        }
        at += 2;
    }
}

impl Player {
    /// They are going to talk, once they have come in.
    pub(super) fn wait_to_talk(&mut self, program: &Memory, other: u8) -> Result<(), DataError> {
        self.will_talk = true;
        let own = self.character.index;
        let is_computer = self.is_alone();
        let (person, computer) = if is_computer { (other, own) } else { (own, other) };
        self.meets = way(program, person, computer, is_computer)?;
        Ok(())
    }

    /// They have already come in, although they may still wait for something.
    pub(super) fn has_come(&self) -> bool {
        self.has_met
    }

    /// Who comes in as always is where they talk from the step after that.
    pub(super) fn see_whether_has_come(&mut self) {
        self.has_met |= !self.is_coming();
    }

    /// Some of them are there at once.
    pub(super) fn meet_at_once(&mut self) {
        const GUY: u8 = 7;
        const BIRDIE: u8 = 8;
        self.has_met |= matches!(self.character.index, GUY | BIRDIE);
    }

    /// The parts of the way in which they come, if it is one of these.
    pub(super) fn meet(&mut self, scene: &mut Scene<'_>, part: u8) -> Result<bool, DataError> {
        let Some(way) = self.meets else { return Ok(false) };
        let part = part.checked_sub(FIRST_PART).unwrap_or_else(|| {
            self.action = Action::Intro { part: FIRST_PART };
            0
        });
        let script = MEETINGS[usize::from(way / 2) - 1];
        if let Some(list) = script.get(usize::from(part / 2)) {
            self.follow(scene, list)?;
        }
        Ok(true)
    }
}

fn has_talked(player: &mut Player, _: &mut Scene<'_>) -> bool {
    !player.will_talk
}
fn has_met(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_met = true;
    Ok(false)
}
/// They are now where the talk can start.
const COME: Do = Call(has_met);

/// Somebody comes with them, and has some of their colors.
fn come_with<const WHO: u8>(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.glow.kind = match WHO {
        KEN => 0x54,
        BISON => 0x56,
        ZANGIEF => 0x58,
        _ => 0x5A,
    };
    player.made.push(effects::friend(player, WHO));
    Ok(false)
}

fn come_after_talk(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const JULI: u8 = 31;
    player.is_unseen = true;
    if player.character.index == JULI { Ok(false) } else { come_with::<BISON>(player, scene) }
}
fn come_as_usual(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.meets = None;
    player.action = Action::Intro { part: 0 };
    Ok(false)
}

/// One of their own animations.
fn show_own<const INDEX: u8>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    player.show_from(scene.program, List::Own, INDEX)?;
    Ok(false)
}
/// Over the place where they fight.
fn come_from_above(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const HEIGHT: i32 = 0xE0;
    player.y = (super::FLOOR + (HEIGHT << 16)) | (player.y & 0xFFFF);
    Ok(false)
}
fn is_on_floor(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const ROWS: i32 = 4;
    player.y -= ROWS << 16;
    player.y >> 16 <= super::FLOOR >> 16
}
fn stand_as_usual(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let animation = match player.character.index {
        12 => 0x36,
        29 => 0x23,
        _ => 0,
    };
    player.show(scene.program, animation)?;
    Ok(false)
}

const WAITS: Part = &[When(HasWaited, &[Next, COME, Step]), Step];
/// They are ready to fight after the talk, at once or after some steps.
const TALKS: Part = &[When(Is(has_talked), &[READY]), Step];
const TALKS_FIRST: Part = &[When(Is(has_talked), &[Next, Wait(0x3C), Step]), Step];
const FIGHTS: Part = &[When(HasWaited, &[READY]), Step];
const STANDS: Part = &[Next, Wait(0x3C), ShowUsual(0)];

const MEETINGS: [Script; 11] = [
    &[STANDS, WAITS, TALKS],
    &[
        &[Next, Wait(0x1E), Show(0x1B)],
        &[When(HasWaited, &[Next, Show(0x19)]), Step],
        &[When(Over, &[Next, COME, ShowUsual(0)]), Step],
        TALKS,
    ],
    &[
        &[Next, Call(come_with::<KEN>), Call(come_from_above), ShowUsual(0x22)],
        &[When(Is(is_on_floor), &[Next, Call(show_own::<0>)]), Step],
        &[When(Over, &[Next, COME, ShowUsual(0)]), Step],
        TALKS,
    ],
    &[&[Next, Wait(0x1E), Show(0x1A)], WAITS, TALKS],
    &[
        &[Next, Wait(0x2D), Call(come_with::<BISON>), Show(0x1B)],
        &[When(HasWaited, &[Next, Show(0x19)]), Step],
        &[When(Over, &[Next, COME, Show(0x1A)]), Step],
        &[When(Is(has_talked), &[Next, Wait(0x3C), ShowUsual(0)]), Step],
        FIGHTS,
    ],
    &[
        &[Next, Wait(0x20), Call(come_with::<BISON>), Show(0x1B)],
        WAITS,
        &[When(Is(has_talked), &[Next, Show(0x19)]), Step],
        &[When(Over, &[READY]), Step],
    ],
    &[&[Next, Wait(0x3C), Call(come_with::<BISON>), ShowUsual(0)], WAITS, TALKS_FIRST, FIGHTS],
    &[&[Next, Wait(0x3C), Call(come_with::<ZANGIEF>), ShowUsual(0)], WAITS, TALKS_FIRST, FIGHTS],
    &[&[Next, Wait(0x3C), Call(come_with::<SAKURA>), ShowUsual(0)], WAITS, TALKS_FIRST, FIGHTS],
    &[&[Next, Wait(0x3C), Call(stand_as_usual)], WAITS, TALKS],
    // *Juni* and *Juli* are not seen until the talk ends, and then they come in as always.
    &[
        &[Next, Wait(0x3C), Call(come_after_talk), ShowUsual(0)],
        WAITS,
        TALKS_FIRST,
        &[When(HasWaited, &[Call(come_as_usual)]), Step],
    ],
];

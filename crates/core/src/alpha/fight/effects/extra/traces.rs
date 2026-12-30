//! What is seen on somebody because of what happens to them: that their guard is almost broken, that *Akuma* calls his
//! shadows, and how much is left of the touch of *Gen*.

use super::super::place_at;
use super::{Effect, Extra, Half, What, World, extra};
use crate::{
    DataError,
    alpha::{
        character::word,
        fight::Player,
        scene::{PALETTES, Paint},
        sound::Said,
        stage::Animation,
    },
    rom::Memory,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trace {
    /// Around who stops a blow when they can hardly stop any other one, while it stops them (`0xA5068`).
    Guard,
    /// Around *Akuma*, and which one of its pictures it is (`0xA4FB8`).
    Aura(u8),
    /// What the strongest punch of *Ken* that goes up leaves, while he goes down or not (`0x97E06`).
    Flame(bool),
    /// How many times the touch of *Gen* is still going to hurt, over who has it, and for how many steps more it is seen
    /// (`0x9152E`).
    Count { times: Option<u8>, steps: u8 },
}

pub(in crate::alpha::fight) fn weak_guard(by: &Player) -> Effect {
    extra(What::Trace(Trace::Guard), by)
}

pub(in crate::alpha::fight) fn aura(by: &Player) -> Effect {
    extra(What::Trace(Trace::Aura(0)), by)
}

/// It stays in the row where he is now, and goes with his column (`0x97E88`).
pub(in crate::alpha::fight) fn flame_of_ken(by: &Player) -> Effect {
    const UP: i32 = 0x74 << 16;
    let flame = extra(What::Trace(Trace::Flame(by.motion.y < 0)), by);
    Effect { row: 2, y: super::near(by.row()) + UP, ..flame }
}

/// Those who have it are always the other ones.
pub(in crate::alpha::fight) fn count(by: &Player) -> Effect {
    extra(What::Trace(Trace::Count { times: None, steps: 0 }), by)
}

fn at(player: &Player) -> [i32; 2] {
    [player.column(), player.row()].map(super::near)
}

impl Trace {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let by = world.owner(effect);
        match self {
            Self::Guard => {
                const COLORS: u8 = 3;
                effect.row = 6;
                effect.of = Some(effect.side);
                effect.palette = Some(Paint::of(effect.side).and(COLORS));
                if by.stop == 0 {
                    extra.end(effect);
                    return Ok(());
                }
                extra.picture = Some(by.animation.frame.sprite);
                effect.go_to(at(by));
                effect.turns = [by.looks_right, false];
            }
            Self::Aura(show) => {
                const LIST: u32 = 0x16_1A10;
                const STEPS: i16 = 0x22;
                const BEHIND: i32 = 0x18 << 16;
                if is_new {
                    effect.of = Some(effect.side);
                    effect.palette = Some(Paint::Further(PALETTES * effect.side));
                    extra.count = STEPS;
                }
                if extra.part != 0 {
                    // It waits for one step more when it is over.
                    extra.end(effect);
                    return Ok(());
                }
                let mark = by.animation.frame.mark;
                if extra.has_counted() || mark & 0x80 != 0 {
                    extra.next();
                    return Ok(());
                }
                effect.go_to(at(by));
                if by.looks_right {
                    effect.x -= BEHIND;
                }
                effect.turns = [false; 2];
                if mark == show && mark != 0 {
                    effect.animation.step(program)?;
                    return Ok(());
                }
                effect.is_seen = false;
                extra.what = What::Trace(Self::Aura(mark));
                if mark != 0 {
                    effect.animation = Animation::of(program, LIST, mark - 1)?;
                }
            }
            Self::Flame(goes_down) => {
                const LIST: u32 = 0x15_7980;
                const SHOWS: [u8; 2] = [7, 8];
                const AHEAD: [i32; 2] = [0x18 << 16, -0x14 << 16];
                let which = usize::from(goes_down);
                if is_new {
                    effect.of = Some(effect.side);
                    effect.palette = Some(Paint::Further(PALETTES * effect.side));
                    effect.turns = [by.looks_right, false];
                    effect.is_seen = false;
                    effect.animation = Animation::of(program, LIST, SHOWS[which])?;
                } else {
                    extra.ends = effect.animation.is_over();
                    effect.animation.step(program)?;
                    effect.is_seen =
                        world.around.view.pictures.wrapping_add(effect.side ^ SHOWS[which]) & 1
                            != 0;
                }
                let ahead = if effect.turns[0] { AHEAD[which] } else { -AHEAD[which] };
                place_at(&mut effect.x, super::near(by.column()) + ahead);
            }
            Self::Count { times, steps } => count_down(extra, effect, world, (times, steps))?,
        }
        Ok(())
    }
}

fn count_down(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    (before, steps): (Option<u8>, u8),
) -> Result<(), DataError> {
    /// The game writes the picture of a tile each time. This is how it starts, with any tile.
    const PICTURE: u32 = Memory::encrypted(0x9_17A0);
    const DIGITS: u32 = Memory::encrypted(0x9_1776);
    /// How high it is for each character.
    const ROWS: u32 = Memory::encrypted(0x9_16E8);
    const SEEN: u8 = 0x11;
    /// When it is going to be enough to win.
    const BEATS: Paint = Paint::Only(0x17);
    const SOUND: u16 = 0x244;
    /// What goes with it (`0xB23EA`): in which of its steps each one starts, and how far it is.
    const CLOSES: [u8; 2] = [0xC, 6];
    const HANDS: u32 = 0x23_2030;
    const FIRST: u8 = 9;
    const AWAY: [[i32; 2]; 2] = [[0; 2], [-0xC << 16, 6 << 16]];
    let program = world.program;
    let other = world.around.players.against(effect.side);
    effect.row = 4;
    effect.turns = [false; 2];
    extra.picture = Some(PICTURE);
    effect.go_to(at(other));
    let row = ROWS + 2 * u32::from(other.character.index);
    effect.y += i32::from(word(program, row)? as i16) << 16;
    let left = other
        .curse_left()
        .filter(|_| !world.around.players.iter().any(|player| player.is_beaten()));
    let Some((times, damage)) = left else {
        extra.halves = Default::default();
        extra.end(effect);
        return Ok(());
    };
    let steps = if before == Some(times) {
        steps.saturating_sub(1)
    } else {
        effect.tile = Some(word(program, DIGITS + 2 * u32::from(times))?);
        let beats = i16::from(times) * i16::from(damage) > other.health;
        effect.palette = beats.then_some(BEATS);
        // It is one of those of who has it.
        let side = other.side;
        world.said.push(Said { sound: SOUND, x: (effect.x >> 16) as i16, side });
        SEEN
    };
    effect.is_seen = before.is_some() && steps != 0;
    // Something closes around the number, and around the last one of all.
    for half in extra.halves.iter_mut().filter(|half| half.animation.frame != 0) {
        half.is_gone |= half.is_last;
        half.is_last = half.animation.is_over();
        half.animation.step(program)?;
    }
    let makes = [steps == CLOSES[0], steps == CLOSES[1] && times == 0];
    for (which, half) in extra.halves.iter_mut().enumerate() {
        if makes[which] && before == Some(times) {
            let animation = Animation::of(program, HANDS, FIRST + which as u8)?;
            *half = Half { animation, looks_right: other.looks_right, ..Half::default() };
        }
        half.at = [effect.x + AWAY[which][0], effect.y + AWAY[which][1]];
    }
    extra.what = What::Trace(Trace::Count { times: Some(times), steps });
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::alpha::fight::{player::Curse, tests};

    #[test]
    fn something_closes_around_the_number_a_while_after_it_changes() {
        let program = tests::program();
        let mut fight = tests::start(&program);
        fight.players[1].curse = Some(Curse::new(None, [0, 0]));
        let count = super::count(&fight.players[0]);
        fight.players[0].made.push(count);
        fight.collect_effects();
        let beside = |fight: &crate::alpha::fight::Fight| {
            fight.effects.all().map(|one| one.beside().count()).sum::<usize>()
        };
        let mut starts = None;
        for step in 1..=0x20 {
            fight.step(&program, Default::default()).unwrap();
            if beside(&fight) != 0 {
                starts = starts.or(Some(step));
            }
        }
        // The first step is when it is made. There is only one of them until the last number.
        assert_eq!((starts, beside(&fight)), (Some(6), 1));
        fight.players[1].curse = None;
        fight.step(&program, Default::default()).unwrap();
        assert_eq!(beside(&fight), 0);
    }
}

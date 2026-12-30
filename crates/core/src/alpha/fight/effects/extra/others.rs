//! What some of the others come in with: the plane of *Charlie*, the ring of *Mika*, what *Zangief* waits with... And the
//! knife that *Cody* can take from the floor.

use super::{Effect, Extra, What, World, change, extra, near};
use crate::{
    DataError,
    alpha::{
        character::{byte, word},
        fight::{Action, FLOOR, Player},
        scene::{PALETTES, Paint},
        stage::Animation,
    },
    rom::Memory,
};

const CODY: u32 = 0x27_6258;
const MIKA: u32 = 0x26_889C;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Other {
    /// Something of theirs shines, so far behind and up (`0x9332C`).
    Glint([i16; 2]),
    /// The knife on the floor, or when it falls (`0x932CC`).
    Knife,
    /// It shines now and then.
    KnifeGlint,
    /// What *E. Honda* does with his fan (`0xA488A`).
    Honda,
    /// The mask that *Vega* puts on (`0x802DE`).
    Mask,
    /// What *Cammy* throws away (`0xA3C76`).
    Cammy,
    /// What *Sodom* throws away (`0xA4252`).
    Sodom,
    /// What *Dhalsim* sits on (`0x93A56`).
    Dhalsim,
    /// The ring that *Mika* comes with, or goes with (`0x90F50`).
    Ring,
    /// What goes with *Mika* and does not move as she does (`0x90DF4`).
    Ribbon(u8),
    /// One of those who are around *Zangief* and *Mika*, and for how long each time (`0x97EE6`).
    Friend(u8, i16),
    /// The plane of *Charlie* (`0x981A2`).
    Plane,
    /// One of the stars around who is dizzy: where, whether it is for ever, and of which kind (`0x8351C`).
    Star(u8, bool),
    /// What *Chun-Li* makes with her biggest ball, near her or in front (`0x91D36`).
    Wave { is_ahead: bool },
}
use Other::*;

fn other(what: Other, by: &Player) -> Effect {
    extra(What::Other(what), by)
}

pub(in crate::alpha::fight) fn glint<const BEHIND: i16, const UP: i16>(by: &Player) -> [Effect; 1] {
    [other(Glint([BEHIND, UP]), by)]
}

pub(in crate::alpha::fight) fn knife(by: &Player) -> [Effect; 1] {
    [other(Knife, by)]
}

pub(in crate::alpha::fight) fn ribbon(by: &Player) -> [Effect; 1] {
    [other(Ribbon(0xFF), by)]
}

pub(in crate::alpha::fight) fn fan(by: &Player) -> [Effect; 1] {
    [other(Honda, by)]
}

pub(in crate::alpha::fight) fn mask(by: &Player) -> [Effect; 1] {
    [other(Mask, by)]
}

pub(in crate::alpha::fight) fn cape_of_cammy(by: &Player) -> [Effect; 1] {
    [other(Cammy, by)]
}

pub(in crate::alpha::fight) fn cape_of_sodom(by: &Player) -> [Effect; 1] {
    [other(Sodom, by)]
}

pub(in crate::alpha::fight) fn seat(by: &Player) -> [Effect; 1] {
    [other(Dhalsim, by)]
}

pub(in crate::alpha::fight) fn ring(by: &Player) -> [Effect; 1] {
    [other(Ring, by)]
}

pub(in crate::alpha::fight) fn plane(by: &Player) -> [Effect; 1] {
    [other(Plane, by)]
}

/// Those who are there too (`0x5680E`).
pub(in crate::alpha::fight) fn friends(by: &Player) -> [Effect; 6] {
    let mut all = [0, 1, 2, 3, 4, 5].map(|one| other(Friend(one, 0), by));
    change(&mut all[0], |one| one.group = [1, 6]);
    all
}

/// Both of them (`0x3D574`).
pub(in crate::alpha::fight) fn waves_of_ball(by: &Player) -> [Effect; 2] {
    [false, true].map(|is_ahead| other(Wave { is_ahead }, by))
}

/// The stars of who is dizzy (`0x83628`), or of who has been left like that (`0x836F4`).
pub(in crate::alpha::fight) fn stars(by: &Player, are_for_ever: bool, show: u8) -> [Effect; 3] {
    [0x10, 0x24, 0x34].map(|place| Effect { show, ..other(Star(place, are_for_ever), by) })
}

impl Other {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        if is_new { self.start(extra, effect, world) } else { self.go(extra, effect, world) }
    }

    fn start(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
    ) -> Result<(), DataError> {
        let program = world.program;
        let by = world.owner(effect);
        let common = |show: u8| Animation::of(program, super::super::ANIMATIONS, show);
        effect.is_seen = false;
        effect.row = 2;
        effect.turns = [by.looks_right, false];
        effect.of = Some(effect.side);
        effect.palette = Some(Paint::of(effect.side));
        [effect.x, effect.y] = [by.column(), by.row()].map(near);
        extra.floor = FLOOR;
        match self {
            Glint(_) => {
                const PALETTE: u8 = 0x19;
                effect.of = None;
                effect.palette = Some(Paint::Only(PALETTE));
                effect.animation = Animation::of(program, CODY, 0xAA)?;
                self.follow(effect, by);
            }
            Knife => {
                effect.turns = [false; 2];
                effect.animation = Animation::of(program, CODY, 0x9F)?;
            }
            KnifeGlint => {
                if let Some(knife) = world.around.knife {
                    [effect.x, effect.y] = [knife.x, knife.y];
                }
                effect.animation = Animation::of(program, CODY, 0xAA)?;
            }
            Honda => {
                effect.animation = Animation::of(program, 0x25_09C4, 0)?;
                effect.see(world.around.view);
            }
            Mask => {
                effect.row = 0;
                const UP: i32 = 0x90 << 16;
                effect.x -= by.ahead(8 << 16);
                effect.y += UP;
                extra.speed = [0, -1 << 16];
                // It is not told where the floor is.
                extra.floor = 0x80 << 16;
                effect.animation = Animation::of(program, 0x28_2F36, 0)?;
                effect.see(world.around.view);
            }
            Cammy => {
                effect.y = FLOOR;
                effect.animation = Animation::of(program, 0x24_5AD6, 1)?;
            }
            Sodom => {
                effect.row = 6;
                effect.x -= by.ahead(0x30 << 16);
                effect.y += 0x70 << 16;
                extra.floor = FLOOR + (0x10 << 16);
                extra.count = 0x18;
                extra.speed = [-by.ahead(2 << 16), 2 << 16];
                extra.faster = [0, -0x4000];
                effect.animation = Animation::of(program, 0x19_6FB6, 0x15)?;
            }
            Dhalsim => {
                effect.row = 6;
                effect.animation = Animation::of(program, 0x21_2EF0, 0)?;
            }
            Ring => {
                effect.y = FLOOR - (0x10 << 16);
                extra.count = 0x10;
                let is_second = effect.side != 0;
                effect.turns = [!is_second, false];
                let (from, speed) = if is_second { (0x1E0, -10) } else { (-0x60, 10) };
                effect.x = world.view() + (from << 16);
                extra.speed = [speed << 16, 0];
                effect.animation = Animation::of(program, MIKA, 0x13)?;
                effect.see(world.around.view);
            }
            Ribbon(_) => effect.row = 4,
            Friend(..) => return self.start_friend(extra, effect, world),
            Plane => {
                effect.row = 6;
                effect.turns = [false; 2];
                effect.of = None;
                effect.priority = 0x6000;
                effect.palette = Some(Paint::Further(PALETTES * effect.side + 3));
                [effect.x, effect.y] = [0; 2];
                effect.animation = Animation::of(program, 0x2F_4284, 0x50)?;
                effect.see(world.around.view);
            }
            Wave { is_ahead } => {
                const BALLS: u32 = 0x17_BEFA;
                const AHEAD: i32 = 0x80 << 16;
                effect.animation = if is_ahead {
                    effect.row = 0;
                    effect.of = None;
                    effect.palette = None;
                    effect.x += by.ahead(AHEAD);
                    common(0xF)?
                } else {
                    Animation::of(program, BALLS, 0)?
                };
                extra.speed = [by.ahead(1 << 16), 0];
            }
            Star(..) => {
                effect.palette = None;
                effect.of = None;
                self.turn_star(effect, world)?;
                effect.animation = common(self.star(effect))?;
            }
        }
        Ok(())
    }

    fn go(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
    ) -> Result<(), DataError> {
        let program = world.program;
        let by = world.owner(effect);
        let view = world.around.view;
        match self {
            Glint(_) | KnifeGlint => {
                if effect.animation.is_over() {
                    extra.end(effect);
                    return Ok(());
                }
                self.follow(effect, by);
                effect.animation.step(program)?;
                effect.see(view);
            }
            Knife => {
                self.show_knife(effect, world);
                match world.around.knife {
                    Some(knife) if knife.lies() => {
                        effect.animation = Animation::of(program, CODY, 0x9F)?;
                        if view.pictures == 0 {
                            world.more.push(other(KnifeGlint, by));
                        }
                    }
                    Some(knife) if knife.is_loose() => {
                        effect.turns = [knife.looks_right, false];
                        effect.animation.step(program)?;
                    }
                    _ => {}
                }
            }
            Wave { .. } => {
                const FAR: i16 = 0x20;
                if !world.around.is_still {
                    effect.x += extra.speed[0];
                    extra.count += if effect.turns[0] { 1 } else { -1 };
                    extra.ends = !(-FAR..FAR).contains(&extra.count);
                }
                effect.animation.step(program)?;
                effect.see(view);
                if !effect.is_seen {
                    extra.ends = true;
                    extra.part = super::LINGERS;
                }
            }
            Honda => {
                extra.ends = effect.animation.is_over();
                effect.animation.step(program)?;
                effect.see(view);
            }
            Mask => {
                if extra.part == 0 {
                    effect.y += extra.speed[1];
                    if effect.y >> 16 <= extra.floor >> 16 {
                        extra.next();
                        effect.animation = Animation::of(program, 0x28_2F36, 1)?;
                    } else {
                        effect.animation.step(program)?;
                    }
                } else if !matches!(by.action, Action::Intro { .. }) {
                    extra.vanishes = true;
                } else {
                    effect.animation.step(program)?;
                }
                effect.see(view);
            }
            Cammy => {
                if extra.part == 0 {
                    if by.animation.frame.mark == 0 {
                        effect.is_seen = false;
                        return Ok(());
                    }
                    extra.next();
                    extra.count = 0x13;
                    extra.speed = [by.ahead(-2 << 16), 6 << 16];
                    extra.faster = [0, -0x4000];
                    if !effect.turns[0] {
                        effect.is_seen = false;
                        return Ok(());
                    }
                }
                if extra.has_counted() {
                    if extra.part == 2 {
                        extra.end(effect);
                        return Ok(());
                    }
                    extra.next();
                    extra.count = 0x28;
                    extra.go(effect);
                    effect.animation.step(program)?;
                    return Ok(());
                }
                extra.go(effect);
                effect.animation.step(program)?;
                effect.is_seen =
                    extra.part == 1 || view.pictures.wrapping_add(effect.side) & 1 == 0;
            }
            Sodom => {
                extra.go(effect);
                extra.ends = effect.y >> 16 <= extra.floor >> 16;
                if extra.has_counted() {
                    extra.count = 0;
                    effect.is_seen = view.pictures & 1 != 0;
                }
                if effect.is_seen {
                    effect.see(view);
                }
            }
            Dhalsim => return sit(extra, effect, world),
            Ring => {
                extra.count -= 1;
                effect.x += if extra.part == 1 { 0 } else { extra.speed[0] };
                if extra.count == 0 {
                    extra.next();
                    match extra.part {
                        1 => extra.count = 0x3C,
                        2 => {
                            extra.count = 4;
                            extra.speed[0] *= -2;
                        }
                        _ => extra.ends = true,
                    }
                }
                effect.row = if by.has_left_ring() { 4 } else { 2 };
                effect.see(view);
            }
            Ribbon(shows) => {
                /// What it looks like in a frame.
                const WHICH: u32 = 0x13;
                [effect.x, effect.y] = [by.column(), by.row()].map(near);
                effect.turns = [by.looks_right, false];
                let which = byte(program, by.animation.frame.address + WHICH)?;
                if which == shows {
                    effect.animation.step(program)?;
                } else {
                    extra.what = What::Other(Ribbon(which));
                    effect.animation = Animation::of(program, MIKA, which)?;
                }
            }
            Friend(..) => return self.step_friend(extra, effect, world),
            Plane => return fly(extra, effect, world),
            Star(..) => return self.step_star(extra, effect, world),
        }
        Ok(())
    }

    /// What shines goes with who has it.
    fn follow(self, effect: &mut Effect, by: &Player) {
        if let Glint([behind, up]) = self {
            let behind = if effect.turns[0] { -behind } else { behind };
            [effect.x, effect.y] = [by.column() + behind, by.row() + up].map(near);
        }
    }

    fn show_knife(self, effect: &mut Effect, world: &World<'_>) {
        effect.is_seen = false;
        if let Some(knife) = world.around.knife
            && knife.is_loose()
        {
            [effect.x, effect.y] = [knife.x, knife.y];
            effect.see(world.around.view);
        }
    }

    fn start_friend(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
    ) -> Result<(), DataError> {
        /// Where each one is, how it is seen and how long it takes to start.
        const LIST: u32 = Memory::encrypted(0x9_800A);
        const BYTES: u32 = 0x10;
        let Friend(which, _) = self else { return Ok(()) };
        let program = world.program;
        let at = LIST + BYTES * u32::from(which);
        let [x, y, turns, show, _, waits] =
            [0, 2, 4, 6, 8, 10].map(|field| word(program, at + field));
        let [turns, row] = turns?.to_be_bytes();
        let [wait, again] = waits?.to_be_bytes();
        effect.turns = [turns != 0, false];
        (effect.x, effect.y) = (near(x? as i16), near(y? as i16));
        effect.row = row;
        (effect.of, effect.palette) = (None, None);
        extra.count = wait.into();
        extra.what = What::Other(Friend(which, again.into()));
        effect.show = show?.to_be_bytes()[1];
        effect.animation = Animation::of(program, super::super::ANIMATIONS, effect.show)?;
        Ok(())
    }

    fn step_friend(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
    ) -> Result<(), DataError> {
        let Friend(which, again) = self else { return Ok(()) };
        let comes_in =
            world.around.players.iter().any(|one| matches!(one.action, Action::Intro { .. }));
        // The last ones are only seen from time to time.
        if which >= 3 {
            if extra.count >= 0 {
                extra.count -= 1;
            }
            if extra.count >= 0 {
                effect.is_seen = false;
                return Ok(());
            }
            if effect.animation.is_over() {
                if comes_in {
                    extra.count = again;
                    effect.animation =
                        Animation::of(world.program, super::super::ANIMATIONS, effect.show)?;
                    effect.is_seen = false;
                } else {
                    extra.end(effect);
                }
                return Ok(());
            }
        } else if !comes_in {
            extra.end(effect);
            return Ok(());
        }
        effect.animation.step(world.program)?;
        effect.see(world.around.view);
        Ok(())
    }

    /// Which one it is depends on whether it goes in front or behind.
    fn star(self, effect: &Effect) -> u8 {
        const SHOWS: u8 = 0x18;
        SHOWS + 2 * effect.show + u8::from(effect.row == 4)
    }

    /// It goes around their head.
    fn turn_star(self, effect: &mut Effect, world: &World<'_>) -> Result<(), DataError> {
        const HEADS: u32 = 0x8_3742;
        const CIRCLE: u32 = 0x8_37C2;
        const BEHIND: u8 = 0x20;
        let Star(place, _) = self else { return Ok(()) };
        let program = world.program;
        let by = world.owner(effect);
        let head = HEADS + 4 * u32::from(by.character.index);
        let away = CIRCLE + 4 * u32::from(place);
        let read = |at: u32| word(program, at).map(|one| one as i16);
        let ahead = read(head)?;
        let ahead = if by.looks_right { -ahead } else { ahead };
        effect.x = near(by.column() + ahead + read(away)?);
        effect.y = near(by.row() + read(head + 2)? + read(away + 2)?);
        let is_behind = place >= BEHIND;
        effect.row = if is_behind { 4 } else { 2 };
        effect.turns = [!is_behind, false];
        Ok(())
    }

    fn step_star(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
    ) -> Result<(), DataError> {
        let Star(place, is_for_ever) = self else { return Ok(()) };
        if world.around.is_still {
            return Ok(());
        }
        if !is_for_ever && !world.owner(effect).is_seeing_stars() {
            extra.end(effect);
            return Ok(());
        }
        let next = Star((place + 1) & 0x3F, is_for_ever);
        extra.what = What::Other(next);
        next.turn_star(effect, world)?;
        effect.animation =
            Animation::of(world.program, super::super::ANIMATIONS, next.star(effect))?;
        Ok(())
    }
}

/// What *Dhalsim* sits on falls when he gets up.
fn sit(extra: &mut Extra, effect: &mut Effect, world: &World<'_>) -> Result<(), DataError> {
    match extra.part {
        0 => {
            if world.owner(effect).animation.frame.mark == 0 {
                effect.is_seen = false;
                return Ok(());
            }
            extra.next();
        }
        1 => {
            effect.animation.step(world.program)?;
            if effect.animation.is_over() {
                extra.next();
                extra.count = 0x1A;
                extra.speed = [world.owner(effect).ahead(-0x8000), 0];
                extra.faster = [0, -0x1000];
            }
        }
        _ => {
            const BLINKS: i16 = 0x12;
            extra.go(effect);
            extra.count -= 1;
            if extra.count == 0 {
                extra.end(effect);
                return Ok(());
            }
            effect.is_seen = extra.count >= BLINKS || extra.count & 1 == 0;
        }
    }
    if effect.is_seen {
        effect.see(world.around.view);
    }
    Ok(())
}

/// There, but with what it had after the point.
fn place(effect: &mut Effect, at: [i16; 2]) {
    let [x, y] = at.map(near);
    effect.x = x | effect.x & super::super::FRACTION;
    effect.y = y | effect.y & super::super::FRACTION;
}

/// It goes away, and comes back nearer.
fn fly(extra: &mut Extra, effect: &mut Effect, world: &World<'_>) -> Result<(), DataError> {
    let is_second = effect.side != 0;
    let sign = if is_second { -1 } else { 1 };
    match extra.part {
        0 => {
            extra.next();
            place(effect, [if is_second { 0x2E0 } else { 0x220 }, 0x100]);
        }
        1 => {
            extra.next();
            extra.speed = [sign * 0x8000, -0x4_C000];
            extra.faster = [sign * -0x2000, 0x3000];
            // It is the second one that counts first.
            extra.count = 0xA1;
        }
        2 => {
            extra.go(effect);
            extra.count -= 1;
            // From there it is in front of the fight.
            if extra.count < 0x7F {
                effect.priority = 0xE000;
            }
            if extra.count < 0 {
                extra.next();
                extra.count = 0x70;
                effect.turns[0] ^= !is_second;
                place(effect, [if is_second { 0x340 } else { 0x170 }, 0x90]);
                extra.speed = [0; 2];
                extra.faster = [sign * 0x4000, 0xC00];
                effect.priority = 0x6000;
                effect.palette = Some(Paint::Further(PALETTES * effect.side + 2));
                effect.animation = Animation::of(world.program, 0x2F_4284, 0x67)?;
            }
        }
        _ => {
            extra.go(effect);
            extra.ends = extra.has_counted();
        }
    }
    effect.see(world.around.view);
    Ok(())
}

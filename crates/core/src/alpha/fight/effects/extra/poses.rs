//! What some of the others show when they win: the fan of *Zangief*, what *Sakura* throws, what *Blanka* juggles with,
//! the gloves of *Balrog*...

use super::{Effect, Extra, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        character::{long, word},
        fight::{FLOOR, Player},
        scene::Paint,
        stage::Animation,
    },
};

const DHALSIM: u8 = 15;
const BLANKA: u8 = 25;
/// The animations of *Blanka*, where those of the friends of *Zangief* are too.
const OF_BLANKA: u32 = 0x25_A5C0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Posing {
    /// What *Zangief* has over him while he poses (`0xA490C`).
    Seat,
    /// One of the two who are next to him, and whether they do it in the other way.
    Beside { is_second: bool, is_other: bool },
    /// What comes from where he is, later.
    Around,
    /// What *Sakura* throws away (`0xACF00`).
    Thrown,
    /// One of the things that fall from *Blanka*: which one of his poses, and how many there were (`0x967FA`).
    Fruit { which: u8, turn: u8 },
    /// One of the gloves of *Balrog* (`0x94CA8`).
    Glove { is_second: bool },
}
use Posing::*;

/// The speed to go so far in 64 steps. The original does not look at the sign, so what goes to the left is not seen
/// until it arrives.
fn across(far: i32, fixes: bool) -> i32 {
    if fixes { far >> 6 } else { (far as u32 >> 6) as i32 }
}

fn posing(what: Posing, by: &Player, [ahead, up]: [i32; 2]) -> Effect {
    let mut effect = extra(What::Posing(what), by);
    effect.x += by.ahead(ahead << 16);
    effect.y += up << 16;
    effect
}

/// Who comes with *Zangief* in the last of his poses, which has two ways (`0x56656` and `0x5670E`).
pub(in crate::alpha::fight) fn company(by: &Player, is_other: bool) -> [Effect; 3] {
    const FAR: [i32; 2] = [0x80, 0xE0];
    [
        posing(Seat, by, [0x78, 0x5E]),
        posing(Beside { is_second: false, is_other }, by, FAR),
        posing(Beside { is_second: true, is_other }, by, FAR),
    ]
}

/// And what there is later (`0x566E0`).
pub(in crate::alpha::fight) fn around_company(by: &Player) -> Effect {
    posing(Around, by, [0x10, 0x60])
}

/// `0x4EF34`.
pub(in crate::alpha::fight) fn thrown_by_sakura(by: &Player) -> Effect {
    posing(Thrown, by, [0x3B, 0x63])
}

/// `0x5F9A2`.
pub(in crate::alpha::fight) fn fruit(by: &Player, which: u8, turn: u8) -> Effect {
    posing(Fruit { which, turn }, by, [0, 0x48])
}

/// Both of them (`0x59B50`).
pub(in crate::alpha::fight) fn gloves(by: &Player) -> [Effect; 2] {
    [(false, 0x46), (true, -0x46)]
        .map(|(is_second, ahead)| posing(Glove { is_second }, by, [ahead, 0x57]))
}

impl Posing {
    fn start(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
    ) -> Result<(), DataError> {
        const SAKURA: u32 = 0x1F_6D9A;
        const BALROG: u32 = 0x23_CD80;
        let program = world.program;
        let by = world.owner(effect);
        effect.is_seen = false;
        effect.row = 2;
        effect.of = Some(effect.side);
        let paint = Paint::of(effect.side);
        effect.palette = Some(paint);
        extra.floor = FLOOR;
        effect.animation = match self {
            Seat => {
                effect.row = 0;
                effect.whose = Some(DHALSIM);
                Animation::of(program, 0x21_2EF0, 1)?
            }
            Beside { is_second, .. } => {
                effect.row = 4;
                effect.whose = Some(BLANKA);
                effect.palette = Some(if is_second { paint } else { paint.and(3) });
                Animation::of(program, OF_BLANKA, if is_second { 0x8B } else { 0x89 })?
            }
            Around => {
                effect.of = None;
                effect.palette = Some(Paint::Further(0));
                Animation::of(program, super::super::ANIMATIONS, 0x15)?
            }
            Thrown => {
                effect.row = 0;
                // It takes all of her place, even what is after the point.
                effect.x = by.x + by.ahead(0x3B << 16);
                effect.y = by.y + (0x63 << 16);
                extra.speed = [by.x.wrapping_sub(effect.x) >> 6, 2 << 16];
                extra.faster = [0, -0x1000];
                Animation::of(program, SAKURA, 0x11)?
            }
            Fruit { which, turn } => {
                /// How far from where the other one is, how high they stop, and how fast they go up.
                const AWAY: u32 = 0x9_6EE0;
                const HEIGHTS: u32 = 0x9_6F40;
                const UP: u32 = 0x9_6F70;
                let turn = u32::from(turn);
                let to = world.around.players.against(effect.side).x;
                let to = to.wrapping_add(long(program, AWAY + 4 * turn)? as i32);
                let across = across(to.wrapping_sub(effect.x), program.fixes());
                extra.floor = FLOOR + near(word(program, HEIGHTS + 2 * turn)? as i16);
                extra.speed = [across, long(program, UP + 4 * turn)? as i32];
                extra.faster = [0, -0x5800];
                Animation::of(program, OF_BLANKA, 0x42 + which)?
            }
            Glove { is_second } => {
                let across = if is_second { -1 << 16 } else { 1 << 16 };
                extra.speed = [by.ahead(across), 1 << 16];
                extra.faster = [0, -0x4000];
                Animation::of(program, BALROG, is_second.into())?
            }
        };
        Ok(())
    }

    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        if is_new {
            self.start(extra, effect, world)?;
            match self {
                // It already moves in this step.
                Thrown => {}
                Fruit { .. } | Glove { .. } => {
                    effect.see(world.around.view);
                    return Ok(());
                }
                _ => return Ok(()),
            }
        }
        let program = world.program;
        let is_marked = world.owner(effect).animation.frame.mark != 0;
        let is_over = effect.animation.is_over();
        let show = |index: u8| Animation::of(program, OF_BLANKA, index);
        match (self, extra.part) {
            // They wait for him.
            (Seat | Beside { .. }, 0) => {
                extra.part = is_marked.into();
                effect.is_seen = false;
                return Ok(());
            }
            (Seat | Beside { is_second: true, is_other: true }, _) if !is_marked => {
                extra.end(effect);
                return Ok(());
            }
            (Beside { is_second, is_other: false }, 1) if !is_marked => {
                extra.next();
                effect.animation = show(if is_second { 0x8C } else { 0x8A })?;
            }
            (Beside { is_other: false, .. }, 2) | (Around, _) if is_over => {
                extra.end(effect);
                return Ok(());
            }
            (Beside { is_second: false, is_other: true }, 1) if !is_marked => {
                extra.next();
                extra.count = 1;
                effect.palette = Some(Paint::of(effect.side));
                effect.animation = show(0x8D)?;
            }
            // It is seen twice.
            (Beside { is_second: false, is_other: true }, 2 | 3)
                if is_over && extra.has_counted() =>
            {
                extra.next();
                if extra.part == 3 {
                    extra.count = 1;
                    effect.animation = show(0x8E)?;
                }
            }
            (Beside { .. }, 4) => return Ok(()),
            (Thrown, 0) => {
                const STOPS: i32 = 0x55 << 16;
                extra.go(effect);
                if effect.y >> 16 <= (FLOOR + STOPS) >> 16 {
                    extra.next();
                    extra.count = 4;
                }
            }
            (Thrown, 1) => {
                extra.count -= 1;
                if extra.count == 0 {
                    extra.next();
                    [extra.speed[1], extra.faster[1]] = [1 << 16, -0x2000];
                }
                effect.see(world.around.view);
                return Ok(());
            }
            (Thrown, 2) => {
                const SAKURA: u32 = 0x1F_6D9A;
                extra.go(effect);
                if extra.lands(effect) {
                    extra.next();
                    effect.animation = Animation::of(program, SAKURA, 0x12)?;
                    effect.see(world.around.view);
                    return Ok(());
                }
            }
            (Fruit { which, .. }, 0) => {
                extra.go(effect);
                if effect.y >> 16 <= extra.floor >> 16 {
                    extra.next();
                    effect.y = extra.floor;
                    let show =
                        if which == 0 { 0x3E + (world.random.roll() & 3) } else { 0x42 + which };
                    effect.animation = Animation::of(program, OF_BLANKA, show)?;
                    return Ok(());
                }
            }
            (Fruit { .. }, _) => return Ok(()),
            (Glove { .. }, 0) => {
                extra.go(effect);
                if extra.lands(effect) {
                    extra.next();
                }
                if effect.animation.mark[1] != 0 {
                    return Ok(());
                }
            }
            _ => {}
        }
        effect.animation.step(program)?;
        if matches!(self, Thrown) {
            effect.see(world.around.view);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::across;

    #[test]
    fn what_goes_to_the_left_does_not_go_around() {
        const FAR: i32 = 0x40 << 16;
        assert_eq!([false, true].map(|fixes| across(FAR, fixes)), [1 << 16; 2]);
        assert_eq!([false, true].map(|fixes| across(-FAR, fixes)), [0x3FF << 16, -1 << 16]);
        // Both arrive at the same place.
        assert_eq!(across(-FAR, false).wrapping_mul(64), -FAR);
    }
}

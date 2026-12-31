//! What some characters come in with: the rope that *Blanka* hangs from (`0x9650E`), and what brings *Karin*
//! (`0x93B22`). Each one has three pieces that move together, and here each piece follows the whole motion by itself.

use super::place_at;
use super::{Around, Effect, FRACTION, Kind};
use crate::{
    DataError,
    alpha::{
        character::{long, word},
        fight::{FLOOR, Player, Random},
        scene::Paint,
        stage::Animation,
    },
    rom::Memory,
};
use alloc::vec::Vec;

const BLANKA: u32 = 0x25_A5C0;
const KARIN: u32 = 0x29_0590;

/// A piece of one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Prop {
    what: What,
    /// The first one brings the others, which do the same a step later.
    piece: u8,
    part: u8,
    /// The animation of the first piece, which says when it changes.
    leads: Animation,
    count: u8,
    /// Across and up, and how much faster each time.
    speed: [i32; 2],
    faster: [i32; 2],
    /// Its place is still taken for so many steps.
    ends: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Rope,
    Carrier,
    /// What falls from what brings *Karin*, from one of its places.
    Petal(u8),
}

const fn prop(what: What, piece: u8) -> Prop {
    const NOTHING: Animation = Animation { frame: 0, left: 0, flags: 0, mark: [0; 2] };
    Prop { what, piece, part: 0, leads: NOTHING, count: 0, speed: [0; 2], faster: [0; 2], ends: 0 }
}

/// What *Blanka* hangs from.
pub(in crate::alpha::fight) fn rope(by: &Player) -> [Effect; 1] {
    [Effect::new(Kind::Prop(prop(What::Rope, 0)), by)]
}

/// What brings *Karin*.
pub(in crate::alpha::fight) fn carrier(by: &Player) -> [Effect; 1] {
    [Effect::new(Kind::Prop(prop(What::Carrier, 0)), by)]
}

/// One of the petals that fall from there.
pub(super) fn petal(place: u8) -> Kind {
    Kind::Prop(prop(What::Petal(place), 0))
}

/// What the rest of the world has to know.
pub(super) struct World<'a> {
    pub random: &'a mut Random,
    pub more: &'a mut Vec<Effect>,
    /// How far they are, for the players (`$1F0`, `$A`).
    pub told: &'a mut [i16; 3],
}

impl Prop {
    pub(super) fn start(
        mut self,
        effect: &mut Effect,
        program: &Memory,
        around: &Around<'_>,
        world: World<'_>,
    ) -> Result<(), DataError> {
        let view = i32::from(around.view.x);
        let owner = &around.players[usize::from(effect.side)];
        effect.turns = [owner.looks_right, false];
        effect.is_seen = true;
        match self.what {
            What::Rope => {
                const HEIGHT: i32 = 0x20;
                effect.of = Some(effect.side);
                effect.palette = Some(Paint::of(effect.side));
                let (from, speed) =
                    if owner.looks_right { (0x10, -0x8000) } else { (0x170, 0x8000) };
                place_at(&mut effect.x, (view + from) << 16);
                place_at(&mut effect.y, HEIGHT << 16);
                (self.count, self.speed) = (0xA, [speed, 0]);
                self.leads = Animation::of(program, BLANKA, 0xD)?;
                effect.animation = match self.piece {
                    0 => self.leads,
                    1 => Animation::of(program, BLANKA, 0xE)?,
                    _ => Animation::of(program, BLANKA, 0xF)?,
                };
                effect.row = if self.piece == 1 { 6 } else { 4 };
                effect.is_seen = self.piece != 2;
            }
            What::Carrier => {
                effect.of = Some(effect.side);
                effect.palette = Some(Paint::of(effect.side));
                let from = if effect.side == 0 { 0x30 } else { 0x150 };
                place_at(&mut effect.x, (view + from) << 16);
                place_at(&mut effect.y, FLOOR + if self.piece == 1 { 0 } else { 8 << 16 });
                (self.speed, self.faster) = ([0, -0x4000], [0, 0x400]);
                // Steps until it goes the other way.
                self.count = 0x20;
                self.leads = Animation::of(program, KARIN, 0x11)?;
                effect.animation = Animation::of(program, KARIN, 0x11 + self.piece)?;
                effect.row = if self.piece == 2 { 6 } else { 4 };
            }
            What::Petal(place) => {
                const WAYS: u32 = 0x9_3EF4;
                const PLACES: u32 = 0x9_3F74;
                let way = WAYS + u32::from(place & 0x70);
                let [x, more_x, y, more_y] = [0, 4, 8, 12].map(|at| long(program, way + at));
                self.speed = [x? as i32, y? as i32];
                self.faster = [more_x? as i32, more_y? as i32];
                let at = PLACES + 2 * u32::from(place);
                let across = i32::from(word(program, at)? as i16) - 0x18;
                let up = i32::from(word(program, at + 2)? as i16);
                if effect.turns[0] {
                    effect.x += across << 16;
                } else {
                    effect.x -= across << 16;
                    (self.speed[0], self.faster[0]) = (-self.speed[0], -self.faster[0]);
                }
                effect.y = (FLOOR + (up << 16)) | effect.y & FRACTION;
                let is_low = up < 0;
                effect.row = if is_low { 2 } else { 4 };
                effect.animation =
                    Animation::of(program, super::ANIMATIONS, if is_low { 0x16 } else { 0x15 })?;
                effect.is_seen = false;
            }
        }
        if !matches!(self.what, What::Petal(_)) {
            if self.piece == 0 {
                // The others go with it, always a step later.
                for piece in [1, 2] {
                    world.more.push(Effect::new(Kind::Prop(prop(self.what, piece)), owner));
                }
            } else {
                effect.is_seen = false;
            }
        }
        effect.kind = Kind::Prop(self);
        Ok(())
    }

    /// Goes on for a step, and says whether it is still there.
    pub(super) fn step(
        mut self,
        effect: &mut Effect,
        program: &Memory,
        around: &Around<'_>,
        world: World<'_>,
    ) -> Result<bool, DataError> {
        if self.ends != 0 {
            self.ends -= 1;
            // The others still see that the first one has gone.
            effect.is_seen &= self.ends != 0;
            effect.kind = Kind::Prop(self);
            return Ok(self.ends != 0);
        }
        let goes_on = match self.what {
            What::Rope => self.swing(effect, program, around, world)?,
            What::Carrier => self.carry(effect, program, around, world)?,
            What::Petal(_) => {
                self.go(effect);
                effect.is_seen =
                    effect.animation.flags & 0x80 == 0 && effect.is_turn(around.view.pictures);
                let is_over = effect.animation.is_over();
                if effect.is_seen {
                    effect.animation.step(program)?;
                }
                !is_over
            }
        };
        if !goes_on {
            let follows = self.piece != 0 && !matches!(self.what, What::Petal(_));
            effect.is_seen &= follows;
            self.ends = if follows { 2 } else { 1 };
        }
        effect.kind = Kind::Prop(self);
        Ok(true)
    }

    fn go(&mut self, effect: &mut Effect) {
        effect.x = effect.x.wrapping_add(self.speed[0]);
        effect.y = effect.y.wrapping_add(self.speed[1]);
        self.speed[0] = self.speed[0].wrapping_add(self.faster[0]);
        self.speed[1] = self.speed[1].wrapping_add(self.faster[1]);
    }

    fn swing(
        &mut self,
        effect: &mut Effect,
        program: &Memory,
        around: &Around<'_>,
        world: World<'_>,
    ) -> Result<bool, DataError> {
        const HEIGHT: i32 = 0x20;
        let column = (effect.x >> 16) as i16;
        let mut moves = true;
        match self.part {
            0 => {
                moves = false;
                self.count = self.count.wrapping_sub(1);
                self.part += u8::from(self.count > 0x7F);
            }
            1 if (self.leads.mark[1] as i8) < 0 => {
                moves = false;
                self.part = 2;
                self.count = 0x40;
                if self.piece == 0 {
                    world.told[usize::from(effect.side)] = 1;
                    let owner = &around.players[usize::from(effect.side)];
                    world.more.extend(super::extra::splinters(
                        program,
                        owner,
                        effect.x,
                        world.random,
                    )?);
                }
                place_at(&mut effect.y, HEIGHT << 16);
                self.speed[0] *= 3;
            }
            1 => {
                effect.x += self.speed[0];
                let up = i32::from(self.leads.mark[1]);
                effect.y = (HEIGHT + up) << 16 | effect.y & FRACTION;
            }
            2 => {
                self.count = self.count.wrapping_sub(1);
                if self.count > 0x7F {
                    return Ok(false);
                }
                effect.x += self.speed[0];
                let seen = around.view.place(column).wrapping_add(0x60) as u16;
                self.part += u8::from(seen > 0x240);
            }
            _ => {
                effect.is_seen = false;
                self.count = self.count.wrapping_sub(1);
                return Ok(self.count <= 0x7F);
            }
        }
        if moves {
            self.leads.step(program)?;
        }
        match self.piece {
            0 => effect.animation = self.leads,
            1 => {
                place_at(&mut effect.y, HEIGHT << 16);
                effect.animation.step(program)?;
            }
            _ => {
                effect.is_seen = (self.leads.mark[1] as i8) < 0;
                if effect.is_seen {
                    effect.animation.step(program)?;
                }
            }
        }
        Ok(true)
    }

    fn carry(
        &mut self,
        effect: &mut Effect,
        program: &Memory,
        around: &Around<'_>,
        world: World<'_>,
    ) -> Result<bool, DataError> {
        const LEAVES: [i32; 2] = [-0x2_0000, -0x800];
        self.go(effect);
        if self.piece == 1 {
            place_at(&mut effect.y, FLOOR);
        }
        let leads = self.piece == 0;
        let drops = |world: &mut World<'_>, effect: &Effect, place: u8| {
            let petal = Kind::Prop(prop(What::Petal(place), 0));
            world.more.push(Effect {
                kind: petal,
                is_new: true,
                of: None,
                palette: None,
                is_seen: false,
                ..effect.clone()
            });
        };
        let mut world = world;
        if self.part < 2 {
            self.count -= 1;
            if self.count == 0 {
                self.count = 0x20;
                self.faster[1] = -self.faster[1];
            }
            if leads {
                let place = world.random.roll() & 0x7E;
                // Every five steps. It has no other use for this.
                effect.show += 1;
                if effect.show == 5 {
                    effect.show = 0;
                    drops(&mut world, effect, place);
                }
            }
        }
        let told = &mut world.told[usize::from(effect.side)];
        match self.part {
            0 => {
                self.leads.step(program)?;
                if self.leads.mark[1] != 0 {
                    self.part = 1;
                    if leads {
                        *told = 1;
                    }
                }
            }
            1 => {
                if self.leads.is_over() {
                    self.part = 2;
                    if leads {
                        *told = -1;
                        for place in (0..8).rev() {
                            drops(&mut world, effect, place << 4);
                        }
                    }
                    let [speed, faster] = LEAVES;
                    let sign = if effect.turns[0] { 1 } else { -1 };
                    self.speed = [speed * sign, 0];
                    self.faster = [faster * sign, 0x2000];
                }
                self.leads.step(program)?;
            }
            _ => {
                let column = (effect.x >> 16) as i16;
                let seen = around.view.place(column).wrapping_add(0x40) as u16;
                if seen > 0x200 {
                    return Ok(false);
                }
                self.leads.step(program)?;
            }
        }
        if leads {
            effect.animation = self.leads;
        } else {
            effect.animation.step(program)?;
        }
        Ok(true)
    }
}

//! What flies in the stages of M. Bison and Balrog: the glass of a lamp that breaks, and the money and the
//! coins that people throw when somebody wins. And what the bosses throw: M. Bison his cape before the
//! fight, Balrog his gloves after it, and Vega his claw when it breaks.

use super::{Effect, Effects, Kind, Layer, Phase, STAGE_END, Surroundings, draw, word};
use crate::{
    DataError,
    animation::Pose,
    fight::Fighter,
    rng::Rng,
    rom::{Program, Table},
    sound::orders::{self, Asked},
};

/// Where each lamp breaks (`0x1A95E`), and which piece is each one, by a random number (`0x1A9DA`).
const LAMP_PLACES: Table = Table(0x1_A95E);
const GLASS: u8 = 15;
const GLASS_KINDS: Table = Table(0x1_A9DA);
const GLASS_PLACE: (i16, i16) = (0x14, -0x40);
const GLASS_POSES: Table = Table(0x1_0B16);
/// A bit for each random number: whether the piece goes in front of the players.
const GLASS_IN_FRONT: u16 = 0x9249;
/// Speeds and where they start, one of 8 of each, and one of 16 for the height.
const GLASS_SPEEDS: [Table; 2] = [Table(0x1_0A44), Table(0x1_0A54)];
const GLASS_COLUMNS: Table = Table(0x1_0A64);
const GLASS_HEIGHTS: Table = Table(0x1_0A74);
const GLASS_FLOORS: Table = Table(0x1_0A94);
const GLASS_BOUNCES: Table = Table(0x1_0B02);
const GLASS_GRAVITY: i16 = 0x40;
/// Steps that it is there, and those that it blinks after them.
const GLASS_STEPS: u8 = 0x32;
const GLASS_BLINKS: u8 = 0x1E;

/// The money of the dancers (`0x10BE8`): how it goes, how long it waits, its poses, and its speeds.
const BILL_KINDS: Table = Table(0x1_0C2E);
const BILL_WAITS: Table = Table(0x1_0C3E);
const BILL_POSES: Table = Table(0x1_0C66);
const BILL_RISES: Table = Table(0x1_0CBA);
const BILL_SPEEDS: [Table; 2] = [Table(0x1_0CCA), Table(0x1_0CD0)];
const BILL_PULL: i16 = -6;
const BILL_FAST: (i16, i16) = (0x300, 0x400);

/// What somebody of the public throws (`0x10D0A`): how long each one waits, is behind the players, and
/// lasts, its two animations, and its speeds.
const COIN_WAITS: Table = Table(0x1_0D42);
const COIN_BEHIND: Table = Table(0x1_0D8C);
const COIN_STEPS: Table = Table(0x1_0E18);
const COIN_POSES: [Table; 2] = [Table(0x1_1030), Table(0x1_1064)];
const COIN_KINDS: u16 = 0x5555;
const COIN_SPEEDS: [Table; 4] =
    [Table(0x1_0E20), Table(0x1_0E30), Table(0x1_0E40), Table(0x1_0E50)];

/// The cape (`0x207EE`): its pose, where it starts, its speed, and its steps, those that it does not blink
/// first.
const CAPE: Table = Table(0x2_08BC);
const CAPE_PLACE: (i16, i16) = (-8, 0x60);
const CAPE_SPEED: (i16, i16) = (0x200, 0x100);
const CAPE_PULL: (i16, i16) = (2, 0x0C);
const CAPE_STEPS: (u8, u8) = (0x4B, 0x0C);
/// It goes away sooner in *Super Street Fighter II* (`0x476D0`).
const SUPER_CAPE_STEPS: u8 = 0x3E;

/// The gloves (`0x202C2`): their poses, where they start from him, looking to the left and to the right, and
/// their speed.
const GLOVES: Table = Table(0x2_0388);
const GLOVE_COLUMNS: [(i16, i16); 2] = [(-0x28, -0x18), (0x1B, 0x2B)];
const GLOVE_HEIGHT: i16 = 0x75;
const GLOVE_SPEED: (i16, i16) = (0x100, 0x100);
const GLOVE_GRAVITY: i16 = 0x18;

/// The claw (`0x1CE5A`): its poses, how high it starts, and how it falls and bounces.
const CLAW: Table = Table(0x3_9F16);
const CLAW_HEIGHT: i16 = 0x50;
const CLAW_SPEED: (i16, i16) = (0x380, 0x400);
const CLAW_GRAVITY: i16 = 0x40;
const CLAW_STEPS: u16 = 0x100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct Debris {
    thing: Thing,
    /// Steps of the current part.
    steps: u8,
    velocity: (i16, i16),
    pull: (i16, i16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Thing {
    /// Where a lamp was. It is not seen, and stays there until the round ends.
    Lamp(u8),
    /// A piece of it, with its shape and where it bounces. Then it blinks.
    Glass {
        shape: u8,
        floor: i16,
        blinks: bool,
    },
    Bill {
        way: u8,
    },
    /// Steps before it goes in front of the players.
    Coin {
        behind: u8,
    },
    /// Steps before it blinks.
    Cape {
        whole: u8,
    },
    /// Whether it is the one of the right, and it is on the floor.
    Glove {
        right: bool,
        lies: bool,
    },
    /// Steps left.
    Claw(u16),
}

fn byte(program: &Program, table: u32, number: u8) -> Result<u8, DataError> {
    let address = table + u32::from(number);
    program.u8(address).ok_or(DataError { address })
}

impl Debris {
    fn start(thing: Thing) -> Kind {
        Kind::Debris(Self { thing, steps: 0, velocity: (0, 0), pull: (0, 0) })
    }

    /// The layer that it moves with.
    pub fn anchor(self) -> usize {
        match self.thing {
            Thing::Lamp(_) | Thing::Glass { .. } => 0,
            Thing::Bill { .. } | Thing::Coin { .. } => 2,
            _ => 1,
        }
    }

    /// Which of the palettes of the player that it comes from it has.
    pub fn is_of_player(self) -> Option<u16> {
        match self.thing {
            Thing::Glove { .. } | Thing::Claw(_) => Some(0),
            Thing::Cape { .. } => Some(1),
            _ => None,
        }
    }
}

impl Effect {
    /// A lamp that breaks.
    pub(in crate::fight) fn lamp(number: u8) -> Self {
        Self::hidden(Debris::start(Thing::Lamp(number)), 0)
    }

    pub(in crate::fight) fn bill(at: (i16, i16)) -> Self {
        Self::new(Debris::start(Thing::Bill { way: 0 }), 0, at, false)
    }

    pub(in crate::fight) fn coin(at: (i16, i16)) -> Self {
        Self::new(Debris::start(Thing::Coin { behind: 0 }), 0, at, false)
    }

    pub(in crate::fight) fn cape(fighter: &Fighter) -> Self {
        let at = (fighter.pixel_x() + CAPE_PLACE.0, fighter.pixel_y() + CAPE_PLACE.1);
        let thing = Debris::start(Thing::Cape { whole: CAPE_STEPS.1 });
        Self {
            layer: Layer::Stage,
            ..Self::new(thing, fighter.player.into(), at, fighter.faces_right)
        }
    }

    pub(in crate::fight) fn glove(right: bool, fighter: &Fighter) -> Self {
        let (x, turned) = GLOVE_COLUMNS[usize::from(right)];
        let x = fighter.pixel_x() + if fighter.faces_right { turned } else { x };
        let thing = Debris::start(Thing::Glove { right, lies: false });
        Self::new(thing, fighter.player.into(), (x, GLOVE_HEIGHT), false)
    }

    pub(in crate::fight) fn claw(fighter: &Fighter) -> Self {
        let at = (fighter.pixel_x(), fighter.pixel_y() + CLAW_HEIGHT);
        let thing = Debris::start(Thing::Claw(CLAW_STEPS));
        Self::new(thing, fighter.player.into(), at, fighter.faces_right)
    }

    fn glass(shape: u8, at: (i16, i16)) -> Self {
        let thing = Thing::Glass { shape, floor: 0, blinks: false };
        Self::new(Debris::start(thing), 0, at, false)
    }

    fn fly(&mut self, debris: &mut Debris) {
        debris.velocity.0 -= debris.pull.0;
        debris.velocity.1 -= debris.pull.1;
        self.x += i32::from(debris.velocity.0) << 8;
        self.y += i32::from(debris.velocity.1) << 8;
    }

    /// Advances one step. Its kind has to be this one. Returns false when it is no longer there.
    pub(super) fn step_debris(
        &mut self,
        mut debris: Debris,
        place: u8,
        &Surroundings { program, camera, clock, .. }: &Surroundings,
        (rng, sounds): (&mut Rng, &mut Asked),
    ) -> Result<bool, DataError> {
        let new = self.phase == Phase::New;
        match &mut debris.thing {
            // The rest of it is in `break_lamp`.
            Thing::Cape { .. } if new => {
                debris.velocity = CAPE_SPEED;
                debris.pull = CAPE_PULL;
                if self.faces_right {
                    (debris.velocity.0, debris.pull.0) = (-CAPE_SPEED.0, -CAPE_PULL.0);
                }
                debris.steps = if program.is_super() { SUPER_CAPE_STEPS } else { CAPE_STEPS.0 };
                self.start(program, program.at(CAPE))?;
            }
            Thing::Cape { whole } => {
                *whole = whole.saturating_sub(1);
                self.visible = *whole > 0 || !clock.is_multiple_of(2);
                if debris.steps == 0 {
                    // It is there one step more, without being seen.
                    self.phase = Phase::Ending;
                    self.visible = false;
                } else {
                    debris.steps -= 1;
                    self.fly(&mut debris);
                    self.visible &= debris.steps > 0 || !program.is_super();
                }
            }
            Thing::Glove { right, .. } if new => {
                let speed = if *right { GLOVE_SPEED.0 } else { -GLOVE_SPEED.0 };
                debris.velocity = (speed, GLOVE_SPEED.1);
                debris.pull = (0, GLOVE_GRAVITY);
                sounds.push(orders::SWING + 2);
                self.show(program, program.at(GLOVES), (*right).into())?;
                self.phase = Phase::Moving;
            }
            &mut Thing::Glove { lies: true, .. } => {
                self.animate(program)?;
                self.visible = true;
            }
            Thing::Glove { .. } => {
                self.fly(&mut debris);
                if self.pixel_y() <= Fighter::GROUND {
                    if let Thing::Glove { lies, .. } = &mut debris.thing {
                        *lies = true;
                    }
                    self.place_at((self.pixel_x(), Fighter::GROUND));
                }
                if self.pose.flags & 0xFF != 0 {
                    self.animate(program)?;
                }
                self.visible = true;
            }
            Thing::Claw(_) if new => {
                let speed = if self.faces_right { -CLAW_SPEED.0 } else { CLAW_SPEED.0 };
                debris.velocity = (speed, CLAW_SPEED.1);
                debris.pull = (0, CLAW_GRAVITY);
                if program.is_only_champion() {
                    // For a check against copies.
                    rng.next();
                }
                self.start(program, program.at(CLAW))?;
            }
            Thing::Claw(steps) => {
                *steps -= 1;
                if *steps == 0 {
                    return Ok(false);
                }
                self.fly(&mut debris);
                if self.pixel_y() < Fighter::GROUND {
                    debris.velocity.1 = -debris.velocity.1 >> 1;
                    self.place_at((self.pixel_x(), Fighter::GROUND + 1));
                }
                self.animate(program)?;
                self.visible = true;
            }
            Thing::Lamp(_) => {
                debris.steps = (debris.steps + 1).min(3);
                self.phase = Phase::Moving;
            }
            Thing::Glass { shape, .. } if new => {
                if GLASS_IN_FRONT >> (rng.next() % 16) & 1 == 0 {
                    self.layer = Layer::Stage;
                }
                self.show(program, program.at(GLASS_POSES), *shape)?;
                self.phase = Phase::Moving;
            }
            Thing::Glass { floor, .. } if debris.steps == 0 => {
                debris.velocity = (
                    draw(program, rng, program.at(GLASS_SPEEDS[0]))?,
                    draw(program, rng, program.at(GLASS_SPEEDS[1]))?,
                );
                debris.pull = (0, GLASS_GRAVITY);
                let x = draw(program, rng, program.at(GLASS_COLUMNS))?;
                let y =
                    word(program, program.at(GLASS_HEIGHTS) + u32::from(rng.next() & 0x1E))? as i16;
                self.move_pixels((x, y));
                *floor = Fighter::GROUND + draw(program, rng, program.at(GLASS_FLOORS))?;
                debris.steps = GLASS_STEPS;
                self.visible = true;
            }
            &mut Thing::Glass { floor, ref mut blinks, .. } => {
                debris.steps -= 1;
                if debris.steps == 0 && *blinks {
                    self.phase = Phase::Ending;
                } else if debris.steps == 0 {
                    *blinks = true;
                    debris.steps = GLASS_BLINKS;
                }
                self.visible = !*blinks || debris.steps.is_multiple_of(2);
                self.fly(&mut debris);
                if debris.velocity.1 < 0 && self.pixel_y() <= floor {
                    debris.velocity.1 = draw(program, rng, program.at(GLASS_BOUNCES))?;
                    self.place_at((self.pixel_x(), floor));
                }
            }
            Thing::Bill { way } if new && debris.steps == 0 => {
                if program.is_super() {
                    self.layer = Layer::Back;
                }
                *way = byte(program, program.at(BILL_KINDS), rng.next() % 16)?;
                debris.steps = byte(program, program.at(BILL_WAITS), rng.next() % 16)?;
            }
            Thing::Bill { way } if new => {
                debris.steps -= 1;
                if debris.steps == 0 {
                    self.show(program, program.at(BILL_POSES), *way)?;
                    self.phase = Phase::Moving;
                }
            }
            Thing::Bill { way } => {
                if debris.steps == 0 {
                    debris.steps = 1;
                    let of = |table| word(program, table + 2 * u32::from(*way));
                    debris.velocity = (
                        of(program.at(BILL_SPEEDS[0]))? as i16,
                        draw(program, rng, program.at(BILL_RISES))?,
                    );
                    debris.pull = (of(program.at(BILL_SPEEDS[1]))? as i16, BILL_PULL);
                } else {
                    // It is slowed down after it has moved.
                    let pull = debris.pull;
                    if debris.velocity.1 - pull.1 >= BILL_FAST.0 {
                        (debris.velocity.1, debris.pull.1) = (BILL_FAST.1, 0);
                    }
                    self.fly(&mut debris);
                    debris.pull = pull;
                }
                let far = !(-0x60..=0x1E0).contains(&camera.place(self.pixel_x()))
                    || !(-0x60..=0x160).contains(&(self.pixel_y() - camera.y));
                // The original looks every 8 steps, not all of them in the same one.
                let turn = clock.wrapping_add(STAGE_END + 1 - place);
                if turn.is_multiple_of(8) && far {
                    self.phase = Phase::Ending;
                }
                self.animate(program)?;
                self.visible = true;
            }
            Thing::Coin { .. } if new && debris.steps == 0 => {
                // The original waits for the next step, but does not look at this.
                byte(program, program.at(COIN_WAITS), rng.next() % 16)?;
                debris.steps = 1;
            }
            Thing::Coin { behind } if new => {
                self.layer = Layer::Back;
                let kind = COIN_KINDS.checked_shr((rng.next() % 32).into()).unwrap_or(0) & 1;
                self.pose = Pose::read(program, program.at(COIN_POSES[usize::from(kind)]))?;
                self.timer = self.pose.duration;
                *behind = byte(program, program.at(COIN_BEHIND), rng.next() % 8)?;
                debris.steps = 0;
                self.phase = Phase::Moving;
            }
            Thing::Coin { .. } => {
                if debris.steps == 0 {
                    debris.steps = byte(program, program.at(COIN_STEPS), rng.next() % 8)?;
                    let mut speeds = [0; 4];
                    for (speed, table) in speeds.iter_mut().zip(COIN_SPEEDS) {
                        *speed = draw(program, rng, program.at(table))?;
                    }
                    debris.velocity = (speeds[0], speeds[1]);
                    debris.pull = (speeds[2], speeds[3]);
                } else {
                    self.fly(&mut debris);
                }
                if let Thing::Coin { behind } = &mut debris.thing
                    && *behind > 0
                {
                    *behind -= 1;
                    if *behind == 0 {
                        self.layer = Layer::Front;
                    }
                }
                debris.steps -= 1;
                if debris.steps == 0 {
                    self.phase = Phase::Ending;
                }
                self.animate(program)?;
                self.visible = true;
            }
        }
        self.kind = Kind::Debris(debris);
        if debris.anchor() == 1 {
            self.hide_if_far(camera);
        }
        Ok(true)
    }

    fn start(&mut self, program: &Program, pose: u32) -> Result<(), DataError> {
        self.pose = Pose::read(program, pose)?;
        self.timer = self.pose.duration;
        self.phase = Phase::Moving;
        Ok(())
    }

    /// The number of the lamp if this is one that breaks in this step.
    pub(super) fn breaks_lamp(&self) -> Option<u8> {
        match self.kind {
            Kind::Debris(Debris { thing: Thing::Lamp(number), steps: 2, .. }) => Some(number),
            _ => None,
        }
    }
}

impl Effects {
    /// The pieces of a lamp (`0x1A97E`).
    pub(super) fn break_lamp(
        &mut self,
        program: &Program,
        number: u8,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        let at = program.at(LAMP_PLACES) + 4 * u32::from(number);
        let (x, y) = (word(program, at)? as i16, word(program, at + 2)? as i16);
        for _ in 0..GLASS {
            let Some(place) = self.take_place() else { break };
            let shape = byte(program, program.at(GLASS_KINDS), rng.next() % 16)?;
            self.put(place, Effect::glass(shape, (x + GLASS_PLACE.0, y + GLASS_PLACE.1)));
        }
        Ok(())
    }

    /// The cape of M. Bison flies.
    pub(in crate::fight) fn has_cape(&self) -> bool {
        self.placed.iter().any(|(_, effect)| {
            // It is gone in its last step.
            effect.phase != Phase::Ending
                && matches!(effect.kind, Kind::Debris(Debris { thing: Thing::Cape { .. }, .. }))
        })
    }

    /// Which lamps of the stage are broken, and which ones do those who wait for them see so: what is after
    /// them in the list comes one step later.
    pub fn broken_lamps(&self) -> [[bool; 2]; 2] {
        let mut lamps = [[false; 2]; 2];
        for (place, effect) in &self.placed {
            if let Kind::Debris(Debris { thing: Thing::Lamp(number), steps: steps @ 2.., .. }) =
                effect.kind
            {
                let number = usize::from(number);
                lamps[0][number] = true;
                lamps[1][number] = *place < STAGE_END || steps > 2;
            }
        }
        lamps
    }
}

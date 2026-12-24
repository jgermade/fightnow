//! What moves in the stages of *Super Street Fighter II* with the random numbers of the fight. See
//! [`scenery`](super::scenery).

use super::{
    casino::Casino,
    effects::{Effect, Effects},
    scenery::Shown,
    street::Street,
};
use crate::{
    DataError,
    animation::Pose,
    rng::Rng,
    rom::{Program, Table},
    stage::{
        Animation, CROWD, PLAZA, PLAZA_FEEDS, SCENES, STREET_CHEERING, STREET_PEOPLE,
        STREET_SELLER, entry,
    },
};

/// A sprite of the stage that the fight moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Actor {
    /// What is seen.
    pub pose: Pose,
    /// Where it is, once it has left its place.
    pub position: Option<(i16, i16)>,
    /// Looking to the right.
    pub faces_right: bool,
}

/// See the [module](self).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Scene {
    Fireflies(Fireflies),
    Jungle(Lurker),
    Casino(Lights, Casino),
    Castle(Castle),
    Plaza(Plaza),
    Beach(Flyer),
    Street(Street, Seller),
}

/// The number of the pose that a random number chooses from a list of bytes.
fn choose(rng: &mut Rng, list: &[u8; 16]) -> u8 {
    list[usize::from(rng.next() % 16)]
}

/// One of 8 words, as the original chooses them.
pub(super) fn wait(rng: &mut Rng, list: &[u16; 8]) -> u16 {
    list[usize::from(rng.next() % 16 / 2)]
}

impl Scene {
    /// The column of each owl that hoots now.
    pub fn take_hoots(&mut self) -> [Option<i16>; 2] {
        let Self::Castle(castle) = self else { return [None; 2] };
        castle
            .owls
            .each_mut()
            .map(|owl| core::mem::take(&mut owl.hoots).then_some((owl.at.0 >> 16) as i16))
    }

    pub fn step(
        &mut self,
        program: &Program,
        cheering: bool,
        (rng, effects): (&mut Rng, &mut Effects),
    ) -> Result<(), DataError> {
        match self {
            Self::Fireflies(all) => {
                all.step(rng, effects);
                Ok(())
            }
            Self::Jungle(one) => one.step(program, rng),
            Self::Casino(lights, casino) => {
                lights.step(program, rng)?;
                casino.step(program, cheering, (rng, effects))
            }
            Self::Castle(castle) => castle.step(program, cheering, rng),
            Self::Plaza(plaza) => plaza.step(program, rng, effects),
            Self::Beach(one) => one.step(program, cheering, rng),
            Self::Street(street, one) => {
                street.step(program, rng, effects)?;
                one.step(program, cheering, rng)
            }
        }
    }

    pub fn shown(&self) -> Shown<'_> {
        use core::slice::from_ref;
        let shown = Shown::default();
        match self {
            Self::Fireflies(_) => shown,
            Self::Jungle(one) => Shown { driven: from_ref(&one.animation), ..shown },
            Self::Casino(lights, casino) => Shown {
                actors: from_ref(&lights.actor),
                walkers: &casino.walkers,
                sprite_colors: lights.painted.map(|colors| (Lights::PALETTE, colors)),
                ..shown
            },
            Self::Castle(castle) => Shown {
                driven: &castle.clouds,
                actors: &castle.actors,
                colors_turn: Some(castle.colors_turn),
                ..shown
            },
            Self::Plaza(plaza) => Shown { driven: from_ref(&plaza.animation), ..shown },
            Self::Beach(one) => Shown { actors: from_ref(&one.actor), ..shown },
            Self::Street(street, one) => {
                Shown { driven: from_ref(&one.animation), shifts: &street.shifts, ..shown }
            }
        }
    }
}

/// Who decides when there is another firefly in the stage of Ryu (`0x270E4`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Fireflies {
    /// Steps until the next try. Zero before the first step.
    steps: u8,
}

impl Fireflies {
    /// The most at the same time, the steps between two tries, and the random numbers that get it.
    const MOST: usize = 7;
    const WAIT: u8 = 30;
    const TRIES: u16 = 0x4221;

    fn step(&mut self, rng: &mut Rng, effects: &mut Effects) {
        if self.steps == 1
            && effects.fireflies() < Self::MOST
            && Self::TRIES >> (rng.next() % 16) & 1 != 0
        {
            effects.push(Effect::firefly());
        }
        self.steps = if self.steps <= 1 { Self::WAIT } else { self.steps - 1 };
    }
}

/// Somebody who appears from time to time in the stage of Blanka (`0x251BE`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Lurker {
    phase: LurkerPhase,
    steps: u16,
    animation: Animation,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum LurkerPhase {
    #[default]
    New,
    Idle,
    Waiting,
    Seen,
}

impl Lurker {
    const POSES: Table = Table::only_super(0x2_5260);
    const WAITS: [u16; 16] =
        [60, 240, 240, 360, 240, 360, 60, 60, 240, 240, 240, 240, 360, 60, 360, 60];
    const CHOICES: [u8; 16] = [0, 1, 1, 2, 1, 1, 2, 1, 1, 0, 1, 0, 1, 1, 0, 0];

    fn step(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        self.animation.changed = false;
        match self.phase {
            LurkerPhase::New => self.phase = LurkerPhase::Idle,
            LurkerPhase::Idle => {
                self.steps = Self::WAITS[usize::from(rng.next() % 32 / 2)];
                self.phase = LurkerPhase::Waiting;
            }
            LurkerPhase::Waiting => {
                self.steps -= 1;
                if self.steps == 0 {
                    let number = choose(rng, &Self::CHOICES);
                    self.animation = Animation::entry(program, program.at(Self::POSES), number)?;
                    self.phase = LurkerPhase::Seen;
                }
            }
            LurkerPhase::Seen => {
                self.animation.step(program)?;
                if self.animation.is_last(program)? {
                    self.phase = LurkerPhase::Idle;
                }
            }
        }
        Ok(())
    }
}

/// The signs of the stage of Balrog, whose lights go around some lists (`0x4F332`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Lights {
    /// The list, and what comes next in it. Nothing before it starts.
    list: Option<u32>,
    next: u8,
    timer: u16,
    /// The colors that it has.
    colors: u8,
    painted: Option<u8>,
    /// How it chooses other ones on its own: the steps left, and which ones.
    own: Option<(u16, u8)>,
    actor: Actor,
}

impl Lights {
    const LISTS: Table = Table::only_super(0x4_F3B2);
    const POSES: Table = Table::only_super(0x4_F54E);
    /// The palette that takes them.
    const PALETTE: u8 = 0x1A;
    const COLORS: [u8; 16] = [1, 2, 3, 1, 3, 1, 1, 2, 1, 2, 3, 2, 3, 2, 2, 3];

    fn step(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        if self.list.is_none() {
            return self.start(program, rng);
        }
        self.timer -= 1;
        if self.timer == 0 {
            self.show(self.actor.pose.next(program)?, program)?;
        }
        if self.take_colors(rng) {
            self.next += 1;
            if self.go_on(program, rng)? {
                return self.start(program, rng);
            }
        }
        Ok(())
    }

    fn show(&mut self, pose: u32, program: &Program) -> Result<(), DataError> {
        self.actor.pose = Pose::read(program, pose)?;
        self.timer = self.actor.pose.duration;
        Ok(())
    }

    fn start(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        let number = rng.next() / 2 % 4;
        self.list = Some(entry(program, program.at(Self::LISTS), number)?);
        (self.next, self.colors) = (0, 0);
        self.go_on(program, rng).map(|_| ())
    }

    /// Shows what comes next. Whether there is nothing else in the list.
    fn go_on(&mut self, program: &Program, rng: &mut Rng) -> Result<bool, DataError> {
        let address = self.list.unwrap_or_default() + u32::from(self.next);
        let number = program.u8(address).ok_or(DataError { address })?;
        if number >= 0x80 {
            return Ok(true);
        }
        self.show(entry(program, program.at(Self::POSES), number)?, program)?;
        rng.next();
        Ok(self.take_colors(rng))
    }

    /// Takes the colors of the pose. Whether it is the last one.
    fn take_colors(&mut self, rng: &mut Rng) -> bool {
        let flags = self.actor.pose.flags;
        if flags & 0x8000 != 0 {
            return true;
        }
        let colors = match flags as u8 {
            0 => self.colors,
            colors @ 1..0x80 => colors,
            _ => {
                let (mut steps, mut colors) = self.own.unwrap_or((self.timer, 0));
                if steps == 0 {
                    colors = choose(rng, &Self::COLORS);
                }
                let ends = steps == 0;
                steps = steps.wrapping_sub(1);
                self.own = (!ends).then_some((steps, colors));
                colors
            }
        };
        if colors != self.colors {
            self.colors = colors;
            self.painted = Some(colors);
        }
        false
    }
}

/// The clouds, the northern lights and the two owls of the stage of Cammy (`0x4D836` and `0x4C1F8`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Castle {
    clouds: [Animation; 3],
    /// Their pose may last more.
    late: [bool; 3],
    started: bool,
    colors_turn: u8,
    colors_steps: u16,
    owls: [Flyer; 2],
    actors: [Actor; 2],
}

impl Castle {
    /// The poses where the clouds can start.
    const CLOUDS: u32 = 0x14;
    const COLORS_FIRST: u16 = 6;
    const COLORS_WAIT: u16 = 8;

    pub fn new() -> Self {
        Self {
            clouds: [Animation::default(); 3],
            late: [false; 3],
            started: false,
            colors_turn: 0,
            colors_steps: Self::COLORS_FIRST,
            // The one of the right is the first one.
            owls: [Flyer::new(&FLYERS[0]), Flyer::new(&FLYERS[1])],
            actors: [Actor::default(); 2],
        }
    }

    fn step(&mut self, program: &Program, cheering: bool, rng: &mut Rng) -> Result<(), DataError> {
        // The last ones of the list go first.
        for (owl, actor) in self.owls.iter_mut().zip(&mut self.actors).rev() {
            owl.step(program, cheering, rng)?;
            *actor = owl.actor;
        }
        for (cloud, late) in self.clouds.iter_mut().zip(&mut self.late).rev() {
            if self.started {
                if core::mem::take(late) {
                    cloud.timer += u16::from(rng.next() % 4);
                }
                cloud.step(program)?;
            } else {
                let pose = program.at(CROWD) + Self::CLOUDS + u32::from(rng.next() & 0x38);
                *cloud = Animation::start(program, pose)?;
            }
            if cloud.changed {
                *late = cloud.flags(program)? as u8 != 0;
            }
        }
        if self.started {
            self.colors_steps -= 1;
            if self.colors_steps == 0 {
                // All the steps that it can choose are the same.
                rng.next();
                self.colors_steps = Self::COLORS_WAIT;
                self.colors_turn = (self.colors_turn + 1) % 16;
            }
        }
        self.started = true;
        Ok(())
    }
}

/// A bird that is still until somebody wins, when it flies away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Flyer {
    kind: &'static FlyerKind,
    phase: FlyerPhase,
    steps: i16,
    timer: u16,
    noted: u8,
    hoots: bool,
    speed: (i16, i16),
    slowing: (i16, i16),
    at: (i32, i32),
    actor: Actor,
}

/// What is not the same in each one.
#[derive(Debug, PartialEq, Eq)]
struct FlyerKind {
    /// Its first pose, in [`SCENES`].
    first: u8,
    /// The other ones: two while it is still, and that of the flight.
    others: Table,
    at: (i16, i16),
    /// Where it looks when it flies away.
    to_right: bool,
    is_owl: bool,
}

const FLYERS: [FlyerKind; 3] = [
    FlyerKind {
        first: 0xE,
        others: Table::only_super(0x4_C454),
        at: (920, 95),
        to_right: false,
        is_owl: true,
    },
    FlyerKind {
        first: 0xD,
        others: Table::only_super(0x4_C2FC),
        at: (361, 46),
        to_right: true,
        is_owl: true,
    },
    FlyerKind {
        first: 0x10,
        others: Table::only_super(0x4_D724),
        at: (416, 161),
        to_right: true,
        is_owl: false,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlyerPhase {
    New,
    Still,
    Moving,
    Leaving,
    Flying,
}

/// For which random numbers an owl hoots, one bit for each one.
const HOOTS: u32 = 0xFF4B_3BDF;

impl Flyer {
    const WAITS: [u16; 8] = [60, 120, 240, 30, 100, 140, 80, 180];

    fn new(kind: &'static FlyerKind) -> Self {
        Self {
            kind,
            phase: FlyerPhase::New,
            steps: 0,
            timer: 0,
            noted: 0,
            hoots: false,
            speed: (0, 0),
            slowing: (0, 0),
            at: (i32::from(kind.at.0) << 16, i32::from(kind.at.1) << 16),
            actor: Actor::default(),
        }
    }

    /// That of the stage of Dee Jay.
    pub fn of_the_beach() -> Self {
        Self::new(&FLYERS[2])
    }

    fn show(&mut self, program: &Program, pose: u32) -> Result<(), DataError> {
        self.actor.pose = Pose::read(program, pose)?;
        (self.timer, self.noted) = (self.actor.pose.duration, self.actor.pose.flags as u8);
        Ok(())
    }

    fn rest(&mut self, program: &Program) -> Result<(), DataError> {
        self.show(program, entry(program, program.at(SCENES), self.kind.first)?)
    }

    fn animate(&mut self, program: &Program) -> Result<(), DataError> {
        self.timer -= 1;
        if self.timer == 0 {
            self.show(program, self.actor.pose.next(program)?)?;
        }
        Ok(())
    }

    fn step(&mut self, program: &Program, cheering: bool, rng: &mut Rng) -> Result<(), DataError> {
        let others = program.at(self.kind.others);
        match self.phase {
            FlyerPhase::New => {
                self.rest(program)?;
                self.phase = FlyerPhase::Still;
            }
            FlyerPhase::Still if self.kind.is_owl => {
                if cheering {
                    self.hoots = true;
                    self.phase = FlyerPhase::Leaving;
                    self.actor.faces_right = self.kind.to_right;
                    return self.show(program, entry(program, others, 2)?);
                }
                if rng.next() == 0 {
                    self.actor.faces_right ^= true;
                }
                self.steps -= 1;
                if self.steps < 0 {
                    self.phase = FlyerPhase::Moving;
                    let other = rng.next() % 2;
                    // It may hoot (`0x4C4A6`).
                    self.hoots = other != 0 && HOOTS >> (rng.next() % 32) & 1 != 0;
                    self.show(program, entry(program, others, other)?)?;
                }
            }
            FlyerPhase::Still => {
                self.steps -= 1;
                if self.steps < 0 {
                    self.phase = FlyerPhase::Moving;
                    self.steps = wait(rng, &Self::WAITS) as i16;
                }
                if cheering {
                    self.phase = FlyerPhase::Leaving;
                    self.actor.faces_right = self.kind.to_right;
                    self.show(program, others)?;
                }
            }
            FlyerPhase::Moving => {
                self.animate(program)?;
                if core::mem::take(&mut self.noted) != 0 {
                    let stays = rng.next().is_multiple_of(2);
                    if stays != self.kind.is_owl {
                        if self.kind.is_owl {
                            self.steps = wait(rng, &Self::WAITS) as i16;
                        }
                        self.phase = FlyerPhase::Still;
                        self.rest(program)?;
                    }
                }
            }
            FlyerPhase::Leaving => {
                self.animate(program)?;
                if self.noted != 0 {
                    self.phase = FlyerPhase::Flying;
                    (self.speed, self.slowing) = ((0, 0), (-0x20, 0));
                }
            }
            FlyerPhase::Flying => {
                if self.noted != 2 {
                    (self.speed.1, self.slowing.1) = (0x100, 0xD);
                }
                move_slower((&mut self.at.0, &mut self.at.1), &mut self.speed, self.slowing, {
                    self.actor.faces_right
                });
                self.actor.position = Some(((self.at.0 >> 16) as i16, (self.at.1 >> 16) as i16));
                if self.speed.0 >= 0x200 {
                    self.slowing.0 = 0;
                }
                if self.speed.1 <= 0 {
                    (self.speed.1, self.slowing.1) = (0, 0);
                }
                self.animate(program)?;
            }
        }
        Ok(())
    }
}

/// Moves something whose speed goes down, forwards.
pub(super) fn move_slower(
    (x, y): (&mut i32, &mut i32),
    speed: &mut (i16, i16),
    slowing: (i16, i16),
    to_right: bool,
) {
    speed.0 = speed.0.wrapping_sub(slowing.0);
    speed.1 = speed.1.wrapping_sub(slowing.1);
    let forwards = i32::from(speed.0) << 8;
    *x += if to_right { forwards } else { -forwards };
    *y += i32::from(speed.1) << 8;
}

/// Somebody in the stage of T. Hawk who feeds six birds (`0x4E688`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Plaza {
    /// All the birds have left, and so will who feeds them.
    leaves: bool,
    started: bool,
    steps: i16,
    noted: bool,
    animation: Animation,
}

impl Plaza {
    /// Where the original has who feeds them.
    const PLACE: u8 = 48;
    const WAITS: [u16; 8] = [10, 20, 1, 8, 12, 60, 40, 30];
    const BIRDS: [(i16, i16); 6] =
        [(490, 91), (477, 93), (493, 97), (476, 100), (487, 104), (504, 105)];

    fn step(
        &mut self,
        program: &Program,
        rng: &mut Rng,
        effects: &mut Effects,
    ) -> Result<(), DataError> {
        let first = !core::mem::replace(&mut self.started, true);
        if first {
            for at in Self::BIRDS {
                effects.push(Effect::bird(at));
            }
            self.animation = Animation::entry(program, program.at(PLAZA), PLAZA_FEEDS)?;
        } else if self.animation.pose == Animation::GONE {
            return Ok(());
        } else if self.leaves {
            self.animation.pose = Animation::GONE;
            effects.leave_place(Self::PLACE);
            return Ok(());
        } else {
            self.animation.changed = false;
            self.steps -= 1;
            if self.steps > 0 {
                self.leaves = effects.birds() == 0;
                return Ok(());
            }
            self.animation.step(program)?;
        }
        if self.animation.changed {
            self.noted = self.animation.flags(program)? as u8 != 0;
        }
        if !first && core::mem::take(&mut self.noted) {
            self.steps = wait(rng, &Self::WAITS) as i16;
        }
        Ok(())
    }
}

/// Somebody in the stage of Chun-Li who may make some noise in some of their poses (`0x27940`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Seller {
    phase: SellerPhase,
    noted: bool,
    animation: Animation,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum SellerPhase {
    #[default]
    New,
    Quiet,
    Cheering,
}

impl Seller {
    /// The random numbers that get it, of 32.
    const NOISES: u32 = 0x80_1440;

    fn step(&mut self, program: &Program, cheering: bool, rng: &mut Rng) -> Result<(), DataError> {
        let starts = |phase, table| {
            let animation = Animation::entry(program, program.at(table), STREET_SELLER)?;
            Ok::<_, DataError>(Self { phase, noted: false, animation })
        };
        match self.phase {
            SellerPhase::New => *self = starts(SellerPhase::Quiet, STREET_PEOPLE)?,
            SellerPhase::Quiet if cheering => {
                *self = starts(SellerPhase::Cheering, STREET_CHEERING)?;
            }
            phase => {
                let tries = self.noted && phase == SellerPhase::Quiet && !cheering;
                if tries && Self::NOISES >> (rng.next() % 32) & 1 != 0 {
                    self.noted = false;
                }
                self.animation.step(program)?;
            }
        }
        if self.animation.changed {
            self.noted = self.animation.flags(program)? != 0 && !self.animation.is_last(program)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// A program where these tables have only one pose, which is the last one and goes on with itself.
    fn program(tables: &[Table], duration: u16, flags: u16) -> Program {
        let mut data = vec![0; 0x10_0000];
        for table in tables {
            let table = Program::super_game(vec![]).at(*table) as usize & 0xFF_FFFF;
            for number in 0..0x20 {
                data[table + 2 * number..][..2].copy_from_slice(&[1, 0]);
            }
            let mut put = |at: usize, value: u16| {
                data[table + 0x100 + at..][..2].copy_from_slice(&value.to_be_bytes());
            };
            put(0, duration);
            put(2, flags);
            let next = (table + 0x100) as u32;
            for at in [8, 24] {
                put(at, (next >> 16) as u16);
                put(at + 2, next as u16);
            }
        }
        Program::super_game(data)
    }

    #[test]
    fn there_are_only_so_many_fireflies_and_one_try_from_time_to_time() {
        let (mut all, mut effects) = (Fireflies::default(), Effects::new(0, true));
        let mut rng = Rng::POWER_ON;
        let (mut tries, mut before) = (0, rng);
        for _ in 0..30 * 100 {
            all.step(&mut rng, &mut effects);
            tries += u32::from(rng != before);
            before = rng;
        }
        assert_eq!(effects.fireflies(), Fireflies::MOST);
        assert!((Fireflies::MOST as u32..100).contains(&tries));
    }

    #[test]
    fn who_appears_in_the_stage_of_blanka_waits_for_it() {
        let program = program(&[Lurker::POSES], 3, 0x8000);
        let (mut one, mut rng) = (Lurker::default(), Rng::POWER_ON);
        for _ in 0..2 {
            one.step(&program, &mut rng).unwrap();
        }
        let steps = one.steps;
        assert!(Lurker::WAITS.contains(&steps));
        for _ in 1..steps {
            one.step(&program, &mut rng).unwrap();
        }
        assert_eq!(one.animation, Animation::default());
        one.step(&program, &mut rng).unwrap();
        assert_eq!((one.phase, one.animation.timer), (LurkerPhase::Seen, 3));
    }

    #[test]
    fn a_bird_flies_away_when_somebody_wins() {
        let mut program = program(&[SCENES], 2, 1);
        // The other one is not a table, but its first pose.
        let others = program.at(FLYERS[2].others) as usize & 0xFF_FFFF;
        program.all_mut()[others..][..4].copy_from_slice(&[1, 0, 0, 1]);
        let (mut one, mut rng) = (Flyer::of_the_beach(), Rng::POWER_ON);
        for _ in 0..2 {
            one.step(&program, true, &mut rng).unwrap();
        }
        assert_eq!((one.phase, one.actor.position), (FlyerPhase::Leaving, None));
        let mut last = one.kind.at;
        for _ in 0..20 {
            one.step(&program, true, &mut rng).unwrap();
            if let Some(at) = one.actor.position {
                assert!(at.0 >= last.0 && at.1 >= last.1);
                last = at;
            }
        }
        assert!(last.0 > one.kind.at.0 && last.1 > one.kind.at.1);
    }

    #[test]
    fn what_slows_down_goes_forwards() {
        let (mut x, mut y, mut speed) = (0, 0, (0x100, 0x80));
        move_slower((&mut x, &mut y), &mut speed, (-0x20, 0x10), true);
        assert_eq!((x, y, speed), (0x1_2000, 0x7000, (0x120, 0x70)));
        move_slower((&mut x, &mut y), &mut speed, (0, 0), false);
        assert_eq!((x, y), (0, 0xE000));
    }
}

//! The fireballs, sonic booms and fires that are in the air (`0x24252`, `0x22BFE` and `0x22CE0`).

use super::{
    Camera, Effect, Fighter, State,
    effects::{Effects, FIRE, FIREBALL, FIREBALL_RED, FIREBALL_SUPER, Hit},
    fighter::{Grip, Style},
    hit,
    hit::Anchor,
};
use crate::{
    DataError,
    animation::Pose,
    boxes::{AttackEffect, BoxKind, BoxTable, CollisionBox},
    rng::Rng,
    rom::{Program, Table},
    sound::orders::{self, Asked, Speaker},
};

/// Addresses of the velocities of each strength: 4 bytes to the right and 4 to the left.
const VELOCITIES: Table = Table(0x2_4362);
const TIGER_VELOCITIES: Table = Table(0x2_436E);

/// What is not the same in all.
struct Shape {
    /// Animation of each strength.
    animations: Table,
    boxes: Table,
    /// Where it appears, from the player.
    start: (i16, i16),
}

const FIREBALL_SHAPE: Shape =
    Shape { animations: Table(0x2_4402), boxes: Table(0x2_49C0), start: (0x50, 0x38) };
const SONIC_BOOM_SHAPE: Shape =
    Shape { animations: Table(0x2_45B8), boxes: Table(0x2_4A58), start: (0x40, 0x32) };

const FIRE_SHAPE: Shape =
    Shape { animations: Table(0x2_2DEA), boxes: Table(0x2_410A), start: (0x38, 0x28) };
const TIGER_SHAPE: Shape =
    Shape { animations: Table(0x2_4864), boxes: Table(0x2_4AE0), start: (0x68, 0x4E) };
/// That of Ryu in *Super Street Fighter II*, and what goes with it: a list of its own velocities.
const CHANGING_SHAPE: Shape =
    Shape { animations: Table(0x2_4402), boxes: Table(0x2_49C0), start: (0x5D, 0x36) };
const CHANGING_VELOCITIES: Table = Table::only_super(0x6_2012);
/// How far it gets before it looks smaller, by strength, and the animations that it takes then. The
/// weakest one goes away.
const CHANGES: [&[(u16, u8)]; 3] = [&[(0x181, 3)], &[(0xC0, 3)], &[(0x80, 4), (0x100, 3)]];
/// First of the animations of Ryu, and what the red ones add.
const OWN_ANIMATIONS: u8 = 3;
const RED_ANIMATIONS: u8 = 4;
/// Poses are read this far from each other.
const POSE_SIZE: u32 = 24;
/// That of Chun-Li: how far each one gets, and when it gets there it shows its last animation.
const KIKOKEN_SHAPE: Shape = Shape {
    animations: Table::only_super(0x6_5B34),
    boxes: Table::only_super(0x6_6352),
    start: (0x28, 0x38),
};
const MAX_OUT_SHAPE: Shape = Shape {
    animations: Table::only_super(0x6_650C),
    boxes: Table::only_super(0x6_69A0),
    start: (0x51, 0x38),
};
const MAX_OUT_VELOCITIES: Table = Table::only_super(0x6_648C);
const KIKOKEN_VELOCITIES: Table = Table::only_super(0x6_5A4C);
const KIKOKEN_REACH: Table = Table::encrypted(0x6_5A58);
/// How much lower the low one is.
const LOW_TIGER: i16 = -0x28;
/// It appears somewhere else, but it is not seen until it goes to the mouth.
const FLAME_SHAPE: Shape =
    Shape { animations: Table(0x2_3346), boxes: Table(0x2_416E), start: (-0x48, 0x1E) };
/// Where the flame is, by the mark of the pose of its owner.
const MOUTH: [(i16, i16); 4] = [(0, 0), (-0x26, 0x3B), (-0x3C, 0x2A), (-0x49, 0x1D)];
/// Animation of a flame that has hit.
const SPENT: u8 = 3;

/// What a projectile is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shot {
    Fireball,
    SonicBoom,
    Fire,
    /// That of Sagat.
    Tiger {
        low: bool,
    },
    /// That of Ryu in *Super Street Fighter II*, which changes as it goes.
    Changing {
        red: bool,
    },
    /// That of Chun-Li.
    Kikoken,
    /// That of Dee Jay.
    MaxOut,
    /// It does not fly: it goes with the mouth of Dhalsim.
    Flame,
}

/// Parts of the life of a projectile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Just thrown.
    New,
    Flying,
    /// It hit or left the screen. The player still cannot throw another one.
    Ending,
    /// The player can throw another one.
    Gone,
}

/// Why a projectile ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Hit,
    /// It met the projectile of the opponent.
    Clash,
}

/// A fireball, a sonic boom or a fire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Projectile {
    /// The player who threw it, 0 or 1.
    pub owner: u8,
    shot: Shot,
    /// 0 to 2.
    pub strength: u8,
    /// Horizontal position in the stage, with 16 fractional bits.
    pub x: i32,
    /// Height, like that of the players.
    pub y: i32,
    /// Going to the right.
    pub faces_right: bool,
    /// Sometimes it is red, but it does the same.
    pub red: bool,
    /// What is shown.
    pub pose: Pose,
    /// Steps left of the pose.
    pub timer: u16,
    phase: Phase,
    stop: Option<Stop>,
    on_screen: bool,
    visible: bool,
    /// Pixels it has gone, and how many times it has changed for that.
    gone: u16,
    changes: u8,
    /// It vanishes without hitting.
    fades: bool,
}

/// The projectiles of a fight, at most one for each player.
///
/// The place that each one takes matters: it says in which steps it can hit a player and in
/// which ones it can meet another projectile. The last place that was free is used first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Projectiles {
    places: [Option<Projectile>; 2],
    /// Free places, from the one marked by `used` on.
    order: [usize; 2],
    used: usize,
}

impl Projectile {
    /// It can be seen, and can hit.
    pub fn is_flying(&self) -> bool {
        self.phase == Phase::Flying
    }

    /// It is still seen, but it cannot hit anybody.
    pub fn is_fading(&self) -> bool {
        self.fades && self.phase == Phase::Ending
    }

    /// It flies, or it has just ended.
    pub fn has_flown(&self) -> bool {
        matches!(self.phase, Phase::Flying | Phase::Ending)
    }

    /// Its palette, if it is not that of its sprite. In *Champion Edition*, `first` is that of whoever has the other
    /// colors.
    pub(crate) fn palette(&self, program: &Program, first: Option<u16>) -> Option<u16> {
        const RED: u16 = 15;
        let is_tiger = matches!(self.shot, Shot::Tiger { .. });
        if !program.is_super() {
            return match first.filter(|_| is_tiger) {
                Some(first) => Some(first + 2),
                None => self.red.then_some(RED),
            };
        }
        // There, most of them have a palette of their player (`0x61E7E`).
        match self.shot {
            Shot::Fire | Shot::Flame => None,
            Shot::Changing { red: true } => Some(RED),
            Shot::Tiger { .. } if self.pose.flags & 0xFF != 0 => Some(14),
            _ if self.fades => None,
            _ => Some([3, 0x12][usize::from(self.owner)]),
        }
    }

    /// It has moved in the last step. The others are not drawn.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Horizontal position without the fraction.
    pub fn pixel_x(&self) -> i16 {
        (self.x >> 16) as i16
    }

    /// Height without the fraction.
    pub fn pixel_y(&self) -> i16 {
        (self.y >> 16) as i16
    }

    pub(super) fn anchor(&self) -> Anchor {
        Anchor { x: self.pixel_x(), y: self.pixel_y(), faces_right: self.faces_right }
    }

    fn shape(&self) -> &'static Shape {
        match self.shot {
            Shot::Fireball => &FIREBALL_SHAPE,
            Shot::Changing { .. } => &CHANGING_SHAPE,
            Shot::Kikoken => &KIKOKEN_SHAPE,
            Shot::MaxOut => &MAX_OUT_SHAPE,
            Shot::SonicBoom => &SONIC_BOOM_SHAPE,
            Shot::Fire => &FIRE_SHAPE,
            Shot::Flame => &FLAME_SHAPE,
            Shot::Tiger { .. } => &TIGER_SHAPE,
        }
    }

    /// Its attack.
    pub(super) fn attack(
        &self,
        program: &Program,
    ) -> Result<Option<(CollisionBox, AttackEffect)>, DataError> {
        hit::attack_of(program, BoxTable::at(program.at(self.shape().boxes)), &self.pose)
    }

    /// It has hit something that is not a player.
    pub(super) fn end(&mut self) {
        self.stop = Some(Stop::Hit);
    }

    /// What is seen where it hits somebody (`0x92D0C` in *Super Street Fighter II*).
    pub(super) fn hit_spark(&self) -> u8 {
        match self.shot {
            Shot::Changing { red: false } => FIREBALL_SUPER,
            _ => self.spark(),
        }
    }

    /// What is seen where it ends.
    pub(super) fn spark(&self) -> u8 {
        if self.shot == (Shot::Changing { red: true }) {
            return FIREBALL_RED;
        }
        if matches!(self.shot, Shot::Fire | Shot::Flame | Shot::Tiger { .. }) {
            FIRE
        } else {
            FIREBALL
        }
    }

    fn show(&mut self, program: &Program, variant: u8) -> Result<(), DataError> {
        let animations = program.at(self.shape().animations);
        let address = animations + 2 * u32::from(variant);
        let first = program.u16(address).ok_or(DataError { address })?;
        self.pose = Pose::read(program, animations + u32::from(first))?;
        self.timer = self.pose.duration;
        Ok(())
    }

    /// The noise of each one in *Super Street Fighter II*.
    fn sound(&self, owner: &Fighter) -> Option<u16> {
        Some(match self.shot {
            Shot::Fireball | Shot::Changing { .. } if owner.is_ken() => 0x183,
            Shot::Fireball | Shot::Changing { .. } => 0x181,
            Shot::Kikoken => 0x185,
            Shot::SonicBoom => 0x187,
            Shot::Fire => 0x189,
            Shot::Tiger { .. } => 0x18B,
            Shot::MaxOut => 0x18F,
            Shot::Flame => return None,
        })
    }

    fn appear(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        self.phase = Phase::Flying;
        self.on_screen = true;
        let (x, y) = self.shape().start;
        self.x += i32::from(if self.faces_right { x } else { -x }) << 16;
        self.y += i32::from(y) << 16;
        if self.shot == (Shot::Tiger { low: true }) {
            self.y += i32::from(LOW_TIGER) << 16;
        }
        // The low one has its own animations in *Champion Edition*.
        let is_new_low = program.is_champion() && self.shot == Shot::Tiger { low: true };
        let first = match self.shot {
            _ if is_new_low => 3,
            Shot::Changing { red } => OWN_ANIMATIONS + if red { RED_ANIMATIONS } else { 0 },
            _ => 0,
        };
        self.show(program, self.strength + first)?;
        self.red = match self.shot {
            Shot::Changing { red } => red,
            Shot::Fireball => !program.is_super() && rng.next() == 0,
            _ => false,
        };
        Ok(())
    }

    fn fly(&mut self, program: &Program, camera: &Camera) -> Result<(), DataError> {
        self.advance(program)?;
        if matches!(self.shot, Shot::Changing { .. }) {
            self.change(program)?;
        } else if self.shot == Shot::Kikoken && self.runs_out(program)? {
            // It is not seen in the step when it starts to fade.
            self.visible = false;
            return Ok(());
        }
        self.animate(program)?;
        self.look(camera);
        Ok(())
    }

    fn advance(&mut self, program: &Program) -> Result<(), DataError> {
        let tiger = matches!(self.shot, Shot::Tiger { .. });
        let list = program.at(match self.shot {
            _ if tiger => TIGER_VELOCITIES,
            Shot::Changing { .. } => CHANGING_VELOCITIES,
            Shot::Kikoken => KIKOKEN_VELOCITIES,
            Shot::MaxOut => MAX_OUT_VELOCITIES,
            _ => VELOCITIES,
        });
        let address = list + 4 * u32::from(self.strength);
        let list = program.u32(address).ok_or(DataError { address })?;
        let address = list + if self.faces_right { 0 } else { 4 };
        let speed = |address| program.i16(address).ok_or(DataError { address });
        let start = self.pixel_x();
        self.x += i32::from(speed(address)?) << 8;
        self.y += i32::from(speed(address + 2)?) << 8;
        self.gone += start.abs_diff(self.pixel_x());
        Ok(())
    }

    /// The one of Chun-Li ends after some distance (`0x65A5E`).
    fn runs_out(&mut self, program: &Program) -> Result<bool, DataError> {
        let address = program.at(KIKOKEN_REACH) + 2 * u32::from(self.strength);
        let reach = program.u16(address).ok_or(DataError { address })?;
        if self.gone > reach {
            self.fades = true;
            self.phase = Phase::Ending;
            self.show(program, 3)?;
        }
        Ok(self.fades)
    }

    /// Changes with the distance (`0x62058`).
    fn change(&mut self, program: &Program) -> Result<(), DataError> {
        let changes = CHANGES[usize::from(self.strength.min(2))];
        let Some(&(far, animation)) = changes.get(usize::from(self.changes)) else {
            return Ok(());
        };
        if self.gone < far {
            return Ok(());
        }
        self.changes += 1;
        if self.strength == 0 {
            self.fades = true;
            self.phase = Phase::Ending;
            return self.show(program, 6);
        }
        // The same place of another animation: the pose goes on for the steps it had left.
        let animation = animation + if self.red { RED_ANIMATIONS } else { 0 };
        let animations = program.at(self.shape().animations);
        let entry = animations + 2 * u32::from(animation);
        let offset = program.u16(entry).ok_or(DataError { address: entry })?;
        let number = u32::from(self.pose.flags & 0xFF);
        let duration = self.pose.duration;
        self.pose = Pose::read(program, animations + u32::from(offset) + POSE_SIZE * number)?;
        self.pose.duration = duration;
        Ok(())
    }

    fn animate(&mut self, program: &Program) -> Result<(), DataError> {
        self.timer -= 1;
        if self.timer == 0 {
            self.pose = Pose::read(program, self.pose.next(program)?)?;
            self.timer = self.pose.duration;
        }
        Ok(())
    }

    fn look(&mut self, camera: &Camera) {
        self.on_screen = (-0x40..=0x1C0).contains(&(self.pixel_x() - camera.x))
            && (-0x40..=0x140).contains(&(self.pixel_y() - camera.y));
        self.visible = self.on_screen;
    }

    /// Advances a flame (`0x22D5A`).
    fn burn(
        &mut self,
        program: &Program,
        owner: &Fighter,
        camera: &Camera,
    ) -> Result<(), DataError> {
        let (x, y) = MOUTH[usize::from(owner.pose_mark() & 3)];
        let place = |from: i32, to: i16| i32::from(to) << 16 | from & 0xFFFF;
        self.x = place(self.x, owner.pixel_x() + if self.faces_right { -x } else { x });
        self.y = place(self.y, owner.pixel_y() + y);
        if owner.health < 0
            || owner.grip != Grip::None
            || matches!(owner.state, State::Defeated(_) | State::Hurt(_))
        {
            let clashes = self.stop == Some(Stop::Clash);
            self.phase = if clashes { Phase::Gone } else { Phase::Ending };
            return Ok(());
        }
        if self.stop.take().is_some() {
            self.show(program, SPENT)?;
        }
        if self.pose.flags & 0x8000 != 0 {
            self.phase = Phase::Ending;
            return Ok(());
        }
        self.animate(program)?;
        self.look(camera);
        Ok(())
    }

    /// Whether it touches another one (`0x7D56A`). They use the boxes that keep players apart.
    fn meets(&self, program: &Program, other: &Self) -> Result<bool, DataError> {
        let own = |one: &Self| {
            let index = one.pose.boxes[BoxKind::Push as usize];
            BoxTable::at(program.at(one.shape().boxes)).get(program, BoxKind::Push, index)
        };
        let (Some(one), Some(two)) = (own(self)?, own(other)?) else { return Ok(false) };
        Ok(hit::overlap((self.anchor(), one), (other.anchor(), two)).is_some())
    }

    fn hits(
        &self,
        program: &Program,
        victim: &mut Fighter,
        rng: &mut Rng,
    ) -> Result<Option<Hit>, DataError> {
        hit::test_projectile(
            program,
            BoxTable::at(program.at(self.shape().boxes)),
            self,
            victim,
            rng,
        )
    }
}

impl Projectiles {
    pub fn new() -> Self {
        Self { places: [None, None], order: [0, 1], used: 0 }
    }

    /// All that have not ended.
    pub fn iter(&self) -> impl Iterator<Item = &Projectile> {
        self.places.iter().flatten()
    }

    /// The one that keeps a player from throwing another.
    pub fn of(&self, player: u8) -> Option<&Projectile> {
        self.iter().find(|one| one.owner == player && one.phase != Phase::Gone && !one.fades)
    }

    pub fn of_mut(&mut self, player: u8) -> Option<&mut Projectile> {
        self.places.iter_mut().flatten().find(|one| one.owner == player && one.is_flying())
    }

    pub fn throw(&mut self, owner: &Fighter, strength: u8) {
        let guile = owner.character.style == Style::Guile;
        self.shoot(owner, if guile { Shot::SonicBoom } else { Shot::Fireball }, strength);
    }

    pub fn shoot(&mut self, owner: &Fighter, shot: Shot, strength: u8) {
        let Some(&place) = self.order.get(self.used) else { return };
        self.used += 1;
        self.places[place] = Some(Projectile {
            owner: owner.player,
            shot,
            strength,
            x: owner.x,
            y: owner.y,
            faces_right: owner.faces_right,
            red: false,
            pose: Pose::default(),
            timer: 0,
            phase: Phase::New,
            stop: None,
            on_screen: true,
            visible: false,
            gone: 0,
            changes: 0,
            fades: false,
        });
    }

    /// Advances one step. `odd` steps are for meeting other projectiles in the first place, and
    /// for hitting players in the second one.
    pub fn step(
        &mut self,
        program: &Program,
        fighters: &mut [Fighter; 2],
        camera: &Camera,
        odd: bool,
        throwing: bool,
        (rng, effects, sounds): (&mut Rng, &mut Effects, &mut Asked),
    ) -> Result<(), DataError> {
        for place in [1, 0] {
            // Out of its place, to compare it with the other one.
            let Some(mut one) = self.places[place].take() else { continue };
            one.visible = false;
            match one.phase {
                Phase::New => {
                    one.appear(program, rng)?;
                    let owner = &fighters[usize::from(one.owner)];
                    if program.is_super()
                        && let Some(sound) = one.sound(owner)
                    {
                        let speaker = owner.speaker(camera.x);
                        let speaker = Speaker { faces_right: true, ..speaker };
                        sounds.push_from(speaker, orders::OWN | orders::ASIDE | sound);
                    }
                }
                Phase::Flying => {
                    let opponent = 1 - one.owner;
                    if odd == (place == 0) {
                        let other = self.places[1 - place].as_mut();
                        let other = other.filter(|o| o.owner == opponent && o.phase != Phase::Gone);
                        if let Some(other) = other
                            && one.meets(program, other)?
                        {
                            (one.stop, other.stop) = (Some(Stop::Clash), Some(Stop::Clash));
                        }
                    } else if !throwing
                        && !fighters[usize::from(opponent)].absent
                        && let Some(hit) =
                            one.hits(program, &mut fighters[usize::from(opponent)], rng)?
                    {
                        one.stop = Some(Stop::Hit);
                        let x = one.pixel_x() - camera.x;
                        let speaker = fighters[usize::from(one.owner)].speaker(camera.x);
                        sounds.push_from(Speaker { x, ..speaker }, hit.sound);
                        effects.push_hit(hit);
                    }
                    if one.shot == Shot::Flame {
                        one.burn(program, &fighters[usize::from(one.owner)], camera)?;
                    } else if one.stop == Some(Stop::Clash) {
                        one.phase = Phase::Gone;
                        let (owner, at) = (one.owner.into(), (one.pixel_x(), one.pixel_y()));
                        effects.push(Effect::spark(one.spark(), owner, at, one.faces_right));
                    } else if one.stop.is_some() || !one.on_screen {
                        one.phase = Phase::Ending;
                    } else {
                        one.fly(program, camera)?;
                    }
                }
                // The one that fades goes on until its pose says so.
                Phase::Ending if one.fades && one.on_screen => {
                    if one.shot != Shot::Kikoken {
                        one.advance(program)?;
                    }
                    one.animate(program)?;
                    if one.pose.flags & 0x8000 != 0 {
                        one.phase = Phase::Gone;
                    } else {
                        one.look(camera);
                    }
                }
                Phase::Ending => one.phase = Phase::Gone,
                Phase::Gone => {
                    self.used -= 1;
                    self.order[self.used] = place;
                    continue;
                }
            }
            self.places[place] = Some(one);
        }
        Ok(())
    }
}

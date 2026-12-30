//! The four bosses in *Super Street Fighter II*. What is not here is as in *Champion Edition*,
//! in [`chosen`](crate::fight::chosen).

use super::{
    blows::throw_area,
    moves::{Leap, WindowedMove, away, vertical},
};
use crate::{
    DataError,
    fight::{
        AirThrowPhase, Attack, Fighter, Special, State, ThrowPhase, Wall, World,
        bosses::Stomp,
        chosen::{TurnPhase, charged},
        chun_li::ChargedMove,
        cpu::attacks::{
            bosses::{KNEE, SHOUT, UPPERCUT},
            tyrants::{CRUSHER_SHOUT, CRUSHERS, FIXED_CRUSHER_STEPS, TO_RIGHT},
        },
        fighter::Style,
        guile::SCORES_MORE,
        hurt::Toss,
        input,
        motion::Shape,
        projectile::Shot,
        special::SpecialPhase,
    },
    rom::Table,
    sound::orders,
};

/// Of Sagat: in the uppercut, and in the knee.
const UPPERCUT_SHOUT: u16 = 0x91;
const KNEE_SHOUT: u16 = 0x77;
const KNEE_SOUND: u16 = 0x18B;
/// Of Vega: when he leaves the wall, and when he falls with who he holds.
const DIVE_SHOUT: u16 = 0x75;
const SLAM_SHOUT: u16 = 0x8C;
/// What Balrog shouts when he runs, how he counts the levels of his turn, and what he says in the last one.
const RUSH_SHOUT: u16 = 0x8A;
const COUNT: u16 = 0x1E9;
const FINAL_COUNT: u16 = 0xBE;
const LAST_LEVEL: u8 = 7;
const CHARGE: u8 = 60;
/// The computer has just shown a slide of Vega, and shows it again.
const SHOWS_AGAIN: u8 = 0xFF;
const BISON_CHARGES: [ChargedMove; 3] = [
    charged(0, CHARGE, Table::encrypted(0x7_9C6C), false, Special::PsychoCrusher),
    charged(1, 78, Table::encrypted(0x7_9DC8), true, Special::ScissorKick),
    charged(2, CHARGE, Table::encrypted(0x7_9F32), true, Special::HeadStomp),
];
const BALROG_CHARGES: [ChargedMove; 3] = [
    charged(0, 70, Table::encrypted(0x7_BB82), false, Special::DashPunch),
    charged(1, 62, Table::encrypted(0x7_BCD2), true, Special::DashUppercut),
    charged(2, 65, Table::encrypted(0x7_BA2A), false, Special::BuffaloHeadbutt),
];
const DEVIL: WindowedMove = windowed(3, CHARGE, 0x7_9B12, false, Special::DevilReverse);
const ROLL: WindowedMove = windowed(0, 70, 0x7_C768, false, Special::RollingClaw);
const DIVE: WindowedMove = windowed(1, CHARGE, 0x7_C980, true, Special::WallDive);
const SKY_CLAW: WindowedMove = windowed(2, CHARGE, 0x7_CAE2, false, Special::SkyClaw);

const fn windowed(slot: usize, steps: u8, waits: u32, kick: bool, kind: Special) -> WindowedMove {
    WindowedMove {
        slot,
        steps,
        buttons: if kick { input::KICKS } else { input::PUNCHES },
        waits: Table::encrypted(waits),
        kind,
        waits_for_it: true,
        restarts: false,
    }
}

/// The movements of Sagat, in the order in which they are checked.
const TIGERS: [Shape; 4] = [
    tiger(Special::TigerUppercut, &[2, 4, 6], input::PUNCHES, 0x7_AFDA),
    tiger(Special::HighTiger, &[4, 6, 2], input::PUNCHES, 0x7_B138),
    tiger(Special::TigerKnee, &[4, 2, 0xA], input::KICKS, 0x7_AE88),
    tiger(Special::LowTiger, &[4, 6, 2], input::KICKS, 0x7_B296),
];

const fn tiger(special: Special, directions: &'static [u16], buttons: u16, waits: u32) -> Shape {
    Shape { special, directions, buttons, waits: Table::encrypted(waits), fixed_end: true }
}

/// Steps that three buttons have to be held for the turn punch, and those that make it stronger.
const TURN_CHARGE: u8 = 30;
const TURN_LEVELS: [u16; 7] = [121, 241, 481, 961, 1441, 1921, 2401];
const TURN: u16 = 0x4C;
const TURN_WAITS: Table = Table::encrypted(0x7_C5E8);
const TURN_BRAKE: i16 = 0x60;

const THROW_DAMAGE: u8 = 0x0B;
const SAGAT_THROW: u16 = 0x42;
const VEGA_THROW: u16 = 0x44;
const THROW_ACTION: u16 = 0x54;

const RUSHES: [u16; 2] = [0x4E, 0x50];
const RUSH: (i16, i16) = (0x800, 0xA0);
const RUSH_REACH: [u16; 3] = [0x40, 0x80, 0xC0];
const RUSH_NEAR: u16 = 0x50;
const BUFFALO: u16 = 0x54;
const BUFFALO_LEAPS: [Leap; 3] =
    [[0x680, 0x58, 0xC00, 0x120], [0x800, 0, 0xC00, 0x158], [0xA80, 0, 0xC00, 0x120]];
const BUFFALO_FALL: Leap = [0, 0, 0, 0x70];
const COMPUTER_BUFFALO_FALL: Leap = [0, 0, 0, 0x48];

const TIGER: u16 = 0x4A;
const TIGER_STEPS: u8 = 38;
const UPPERCUTS: [Leap; 3] =
    [[0x400, 0x80, 0x600, 0x60], [0x600, 0x80, 0x800, 0x60], [0x800, 0x80, 0x900, 0x60]];
const KNEES: [Leap; 3] =
    [[0x900, 0, 0xB00, 0x1A0], [0x880, 0, 0xC00, 0x1A0], [0x800, 0, 0xD00, 0x1A0]];
/// How far each mark of the poses of the knee takes him.
const KNEE_STEPS: [[i16; 4]; 3] = [[0, 10, 7, 15], [0, 18, 7, 20], [0, 26, 7, 25]];
const KNEE_FALL: Leap = [0x100, 0, 0, 0x60];

/// Speed and steps. The original reads the steps from the wrong place. See [`FIXED_CRUSHER_STEPS`].
const CRUSHER_SPEEDS: [(i16, u8); 3] = [(0x500, 32), (0x700, 36), (0x900, 62)];
const CRUSHER_FALL: i16 = 0xC0;
const SCISSORS: u16 = 0x58;
const SCISSOR_LEAPS: [Leap; 3] =
    [[0x600, -0x10, 0x200, 0x30], [0x800, -0x10, 0x200, 0x30], [0xA00, -0x10, 0x200, 0x30]];
const STOMP: u16 = 0x56;
/// How high the head of each one is, standing, crouching and in the air.
const HEADS: [Table; 3] =
    [Table::only_super(0x7_A976), Table::only_super(0x7_A98E), Table::only_super(0x7_A9A6)];
const HIGHEST_HEAD: u16 = 0x90;
const LOWEST_LEAP: u16 = 0x40;
const LEAP_AWAY: Leap = [-0x380, 0, 0x500, 0x48];
const DRIFT: i16 = 5;
const DEVIL_ACTION: u16 = 0x5A;
/// The speed ahead by the distance, and what it loses.
const DEVIL_AHEAD: Table = Table::encrypted(0x7_A566);
const DEVIL_BRAKES: Table = Table::encrypted(0x7_A586);
const DEVIL_UP: [(i16, i16); 3] = [(0x600, 0x30), (0x800, 0x40), (0xA00, 0x50)];
/// He falls to this side of where the opponent was, in these steps.
const DEVIL_REACH: i16 = 0x20;
const DEVIL_STEPS: i16 = 20;
const DEVIL_LOW: i16 = 0x18;

const ROLL_ACTION: u16 = 0x56;
const ROLL_LEAP: Leap = [0x500, 0, 0x800, 0x100];
const DIVE_ACTION: u16 = 0x58;
const EDGE_ACTION: u16 = 0x50;
const SCREEN: i16 = 0x180;
const EDGE_HEIGHT: i16 = 0x80;
const COMPUTER_EDGE_HEIGHT: i16 = 0x90;
/// How near the computer uses the claw.
const CLAW_REACH: (u16, u16) = (0x40, 0x80);
const EDGE_TIME: i32 = 20;
const EDGE_LOWEST: i16 = 0x40;
const DIVE_TIME: i32 = 40;
const DIVE_DRIFT: i16 = 4;
const DIVE_AREA: u8 = 2;
const SLAM_DAMAGE: u8 = 0x0C;
const SKY_ACTION: u16 = 0x5A;
const SKY_LEAPS: [Leap; 3] =
    [[0x1000, 0x58, -0x200, -0x10], [0x1000, 0x58, -0x400, -0x1C], [0x1000, 0x58, -0x600, -0x32]];
/// He does not go lower than this while he dives.
const SKY_FLOORS: [i16; 3] = [0x60, 0x40, 0x30];
const SKY_REBOUND: Leap = [-0x100, 0, 0x600, 0x48];
const SKY_SLOW: Leap = [0x300, 0, 0, 0x48];
const SKY_STOP: Leap = [0, 0, 0, 0x48];
const FLIPS: u16 = 0x42;
const SHORT_FLIP: Leap = [-0x1C0, 0, 0x8C0, 0xA0];
const SLIDE: u16 = 0x4A;
const SLIDE_SPEED: (i16, i16) = (0xE00, 0x100);

/// Parts of the dives of Vega.
const TO_EDGE: u8 = 0;
const DIVES: u8 = 1;
const HOLDS: u8 = 2;

impl Fighter {
    /// Follows the stick and the buttons (`0x79A78`, `0x7AD3A`, `0x7B9A4` and `0x7C6D2`).
    pub(in crate::fight) fn follow_revised_boss(
        &mut self,
        world: &mut World,
    ) -> Result<(), DataError> {
        let in_fight = world.perfect.is_none();
        match self.character.style {
            Style::Bison => {
                self.follow_champion_charge(world, away(world), &BISON_CHARGES[0])?;
                self.follow_champion_charge(world, away(world), &BISON_CHARGES[1])?;
                if in_fight {
                    self.follow_window(world, vertical(world), &DEVIL)?;
                    self.follow_champion_charge(world, vertical(world), &BISON_CHARGES[2])?;
                }
            }
            Style::Sagat => self.follow_motions(world, &TIGERS, None)?,
            Style::Balrog => {
                self.follow_champion_charge(world, away(world), &BALROG_CHARGES[0])?;
                self.follow_champion_charge(world, away(world), &BALROG_CHARGES[1])?;
                self.follow_champion_charge(world, vertical(world), &BALROG_CHARGES[2])?;
                self.follow_turns(world, input::PUNCHES)?;
                self.follow_turns(world, input::KICKS)?;
            }
            _ => {
                self.follow_window(world, away(world), &ROLL)?;
                if world.buttons.pressed & input::PUNCHES == input::PUNCHES {
                    self.start_or_wait(world, Special::BackFlip, 0)?;
                }
                if world.buttons.pressed & input::KICKS == input::KICKS {
                    self.start_or_wait(world, Special::ShortFlip, 0)?;
                }
                self.follow_window(world, vertical(world), &SKY_CLAW)?;
                if in_fight {
                    self.follow_window(world, vertical(world), &DIVE)?;
                }
            }
        }
        Ok(())
    }

    /// Three buttons held for a while, and released (`0x7BDD0`, `0x7BED2`).
    fn follow_turns(&mut self, world: &World, buttons: u16) -> Result<(), DataError> {
        let holds = world.buttons.held & buttons == buttons;
        let place = usize::from(buttons == input::KICKS);
        let level = hold(&mut self.chosen.turns[place], &mut self.chosen.held[place], holds);
        if let Some(level) = level {
            self.chosen.level = level;
            self.start_or_wait(world, Special::TurnPunch, 0)?;
        }
        Ok(())
    }

    /// Which of the [charges](Fighter::charges) a move forgets when it starts.
    pub(in crate::fight) fn revised_charge(kind: Special) -> Option<usize> {
        let windowed = [&DEVIL, &ROLL, &DIVE, &SKY_CLAW];
        let charges = BISON_CHARGES.iter().chain(&BALROG_CHARGES).map(|one| (one.kind, one.slot));
        charges
            .chain(windowed.into_iter().map(|one| (one.kind, one.slot)))
            .find(|one| one.0 == kind)
            .map(|one| one.1)
    }

    /// Holds and slides. The other attacks are like those of the rest.
    pub(super) fn advance_revised_boss_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let style = self.character.style;
        let program = world.program;
        if !started {
            (self.boss.phase, self.boss.step, self.boss.special) = (0, 0, false);
        }
        match (kind, style) {
            (Attack::AirThrow(_), _) => return self.throw_from_air(world, opponent, kind, started),
            (Attack::Throw(_), Style::Sagat) => {
                return self.advance_sagat_throw(world, opponent, started);
            }
            (Attack::Throw(_), Style::Vega) if !started => {
                self.state = State::Attack { kind, started: true };
                return self.show_entry(program, VEGA_THROW, self.variant).map(drop);
            }
            (Attack::Throw(_), Style::Vega) => return self.new_slam_vega(world, opponent),
            (Attack::Crouching, Style::Vega) => {
                self.state = State::Attack { kind, started: true };
                return self.slide_as_vega(world, opponent, started);
            }
            _ => {}
        }
        self.advance_boss_attack(world, opponent, kind, started)
    }

    /// `0x7B532`
    fn advance_sagat_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        self.state = State::Attack { kind: Attack::Throw(ThrowPhase::Hold), started: true };
        if !started {
            return self.show_entry(world.program, SAGAT_THROW, self.variant).map(drop);
        }
        if self.boss.phase == 0 {
            if self.reaches_mark(world) {
                self.boss.phase = 1;
                self.release(world, opponent, !self.faces_right, THROW_DAMAGE, Toss::Normal)?;
            }
        } else if self.animation_ended() {
            self.faces_right = !self.faces_right;
            self.opponent_at_right = self.faces_right;
            return self.end_revised(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// `0x7CFF0`
    fn slide_as_vega(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        if !started && self.cpu.plays {
            // It shows it twice (`0x88FEA`).
            self.boss.phase = SHOWS_AGAIN;
            self.say(world, orders::SLIDE);
            return self.show_entry(world.program, SLIDE, self.variant).map(drop);
        }
        let again = self.boss.phase == SHOWS_AGAIN;
        if again {
            self.boss.phase = 0;
        }
        if !started || again {
            let (speed, brake) = SLIDE_SPEED;
            self.velocity = (self.towards(speed), 0);
            self.deceleration = (self.towards(brake), 0);
            self.say(world, orders::SLIDE);
            return self.show_entry(world.program, SLIDE, self.variant).map(drop);
        }
        match self.boss.phase {
            0 if self.pose_mark() != 0 => {
                self.boss.phase = 1;
                return Ok(());
            }
            1 => {
                self.move_in_air();
                let ended =
                    if self.faces_right { self.velocity.0 < 0 } else { self.velocity.0 >= 0 };
                self.boss.phase += u8::from(ended);
                return Ok(());
            }
            2 if self.animation_ended() => return self.end_revised(world, opponent),
            _ => {}
        }
        self.advance_pose(world.program)
    }

    /// Vega throws in the air (`0x7D0B0`).
    fn throw_from_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        self.state = State::Attack { kind, started: true };
        match self.boss.phase {
            0 => {
                if started && self.pose_mark() == 0 {
                    self.boss.phase = 1;
                }
            }
            1 => {
                if self.pose_mark() == 0 {
                    self.move_in_air();
                    if !self.touches_ground() {
                        return self.advance_pose(program);
                    }
                    self.airborne = false;
                    self.show_entry(program, THROW_ACTION, 1)?;
                    self.say(world, orders::LAND);
                }
                self.boss.phase = 2;
                return self.release(world, opponent, self.faces_right, THROW_DAMAGE, Toss::Far);
            }
            _ => {
                self.move_in_air();
                if self.touches_ground() {
                    return self.finish_on_feet(world, opponent);
                }
            }
        }
        self.advance_pose(program)
    }

    /// Whether Vega holds somebody in the air. Shows it at once.
    pub(super) fn starts_air_throw(&mut self, world: &World) -> Result<(), DataError> {
        if world.sideways() {
            self.faces_right = world.buttons.held & input::RIGHT != 0;
        }
        (self.boss.phase, self.boss.step) = (0, 0);
        self.state = State::Attack { kind: Attack::AirThrow(AirThrowPhase::Hold), started: true };
        self.show_entry(world.program, THROW_ACTION, 0).map(drop)
    }

    /// Advances a special move (`0x7A4E4`, `0x7B5B8`, `0x7C342` and `0x7D12E`).
    pub(in crate::fight) fn advance_revised_boss_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
        starts: bool,
    ) -> Result<(), DataError> {
        if self.hitstop > 0 && kind != Special::HeadStomp {
            self.hitstop -= 1;
            // Vega remembers that he has touched somebody, and Bison goes on right then.
            self.boss.special = self.character.style == Style::Vega;
            // Only after a scissor kick if the computer plays with him.
            let goes_on = if self.cpu.plays {
                kind == Special::ScissorKick
            } else {
                kind != Special::DevilReverse
            };
            let waits = self.character.style != Style::Bison || !goes_on;
            if waits || self.hitstop > 0 {
                return Ok(());
            }
        }
        self.state = State::Special { kind, phase: SpecialPhase::Prepare };
        match kind {
            Special::DashPunch | Special::DashUppercut => {
                let uppercut = kind == Special::DashUppercut;
                self.advance_revised_rush(world, opponent, uppercut, starts)
            }
            Special::BuffaloHeadbutt => self.jump_with_head(world, opponent, starts),
            Special::TurnPunch => self.advance_revised_turn(world, opponent, starts),
            Special::HighTiger | Special::LowTiger => self.throw_tiger(world, opponent, starts),
            Special::TigerUppercut => self.advance_revised_uppercut(world, opponent, starts),
            Special::TigerKnee => self.advance_revised_knee(world, opponent, starts),
            Special::PsychoCrusher => self.advance_revised_crusher(world, opponent, starts),
            Special::ScissorKick => self.advance_revised_scissors(world, opponent, starts),
            Special::HeadStomp => self.advance_revised_stomp(world, opponent, starts),
            Special::DevilReverse => self.advance_devil(world, opponent, starts),
            Special::RollingClaw => self.advance_revised_roll_claw(world, opponent, starts),
            Special::SkyClaw | Special::WallDive => {
                self.advance_edge_dive(world, opponent, kind, starts)
            }
            Special::ShortFlip => self.advance_short_flip(world, opponent, starts),
            _ if starts => {
                self.attacking = self.cpu.plays;
                self.start_flip(world, opponent)
            }
            _ => self.flip_attack(world, opponent),
        }
    }

    /// Goes to the next part of the move, and its next pose.
    fn next_boss_part(&mut self, world: &World) -> Result<(), DataError> {
        self.boss.phase += 1;
        self.timer = 1;
        self.advance_pose(world.program)
    }

    /// The pose does not go on once it has a mark.
    fn advance_unmarked(&mut self, world: &World) -> Result<(), DataError> {
        if self.pose_mark() == 0 { self.advance_pose(world.program) } else { Ok(()) }
    }

    fn end_or_go_on(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if self.animation_ended() {
            return self.end_revised(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// Speed that is still the one of the leap.
    fn is_going_ahead(&self) -> bool {
        self.towards(self.velocity.0) >= 0
    }

    /// The next cloud comes at once. That of the computer goes on with the wait it had.
    fn restart_dust(&mut self) {
        if !self.cpu.plays {
            self.boss.dust = 0;
        }
    }

    /// `0x7C460`
    fn advance_revised_rush(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        uppercut: bool,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.velocity = (self.towards(RUSH.0), 0);
            self.deceleration = (0, 0);
            self.boss.start = self.pixel_x();
            self.restart_dust();
            self.say(world, orders::SWING + 2);
            self.say(world, orders::OWN | orders::ASIDE | RUSH_SHOUT);
            self.show_entry(world.program, RUSHES[usize::from(uppercut)], self.strength)?;
            self.move_in_air();
            return Ok(());
        }
        if self.boss.phase == 0 {
            let gone = self.towards(self.pixel_x() - self.boss.start) as u16;
            let goes_on = self.wall.is_none()
                && gone < RUSH_REACH[usize::from(self.strength)]
                && world.distance as u16 > RUSH_NEAR;
            if goes_on {
                // That of the computer does not move the arms.
                if !self.cpu.plays {
                    self.advance_unmarked(world)?;
                }
                self.raise_dust(world);
                self.move_in_air();
                return Ok(());
            }
            self.boss.phase = 1;
            self.deceleration.0 = self.towards(RUSH.1);
            if self.cpu.plays {
                self.raise_dust(world);
            }
            self.move_in_air();
        } else {
            let goes_on = if self.faces_right { self.velocity.0 >= 0 } else { self.velocity.0 < 0 };
            if goes_on {
                if self.cpu.plays {
                    self.raise_dust(world);
                }
                self.move_in_air();
            } else if self.animation_ended() {
                return self.end_revised(world, opponent);
            }
        }
        self.advance_pose(world.program)
    }

    /// `0x7C362`
    fn jump_with_head(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.take_leap(BUFFALO_LEAPS[usize::from(self.strength)]);
            return self.show_entry(world.program, BUFFALO, self.strength).map(drop);
        }
        match self.boss.phase {
            0 => {
                self.advance_pose(world.program)?;
                if self.pose_mark() != 0 {
                    self.boss.phase = 1;
                    self.airborne = true;
                }
                Ok(())
            }
            1 => {
                if self.pose_mark() < 0x80 {
                    self.advance_pose(world.program)?;
                }
                self.move_in_air();
                if self.velocity.1 < 0 {
                    let plays = self.cpu.plays;
                    self.take_leap(if plays { COMPUTER_BUFFALO_FALL } else { BUFFALO_FALL });
                    self.next_boss_part(world)?;
                }
                Ok(())
            }
            2 => self.fall_to_end(world),
            _ => self.end_or_go_on(world, opponent),
        }
    }

    /// Falls until the ground.
    fn fall_to_end(&mut self, world: &mut World) -> Result<(), DataError> {
        self.advance_unmarked(world)?;
        self.move_in_air();
        if self.touches_ground() {
            self.airborne = false;
            self.say(world, orders::LAND);
            self.next_boss_part(world)?;
        }
        Ok(())
    }

    /// `0x7C588`
    fn advance_revised_turn(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let level = self.chosen.level;
        if starts {
            self.restart_dust();
            let address = program.at(TURN_WAITS) + u32::from(world.rng.next() % 32);
            self.boss.timer = program.u8(address).ok_or(DataError { address })?;
            self.show_entry(program, TURN, level)?;
            // He says the number (`0x7C5C0`).
            let count = if level == LAST_LEVEL { FINAL_COUNT } else { COUNT + u16::from(level) };
            self.say(world, orders::OWN | count);
        } else if self.boss.phase == 1 {
            if self.animation_ended() {
                return self.end_revised(world, opponent);
            }
            if self.cpu.plays {
                self.move_in_air();
                self.raise_dust(world);
            } else {
                self.raise_dust(world);
                self.move_in_air();
            }
        } else if self.pose_mark() != 0 {
            if self.boss.timer > 0 {
                self.boss.timer -= 1;
                return Ok(());
            }
            self.boss.phase = 1;
            self.velocity = (self.towards(0x800 + 0x100 * i16::from(level)), 0);
            self.deceleration = (self.towards(TURN_BRAKE), 0);
            self.say(world, orders::SWING + 2);
        }
        self.advance_pose(program)
    }

    /// `0x7B760`
    fn throw_tiger(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            return self.show_entry(world.program, TIGER, self.kick.into()).map(drop);
        } else if self.boss.phase == 0 {
            if self.animation_ended() {
                (self.boss.phase, self.boss.timer) = (1, TIGER_STEPS);
                if world.projectiles.of(self.player).is_none() {
                    world.projectiles.shoot(self, Shot::Tiger { low: self.kick }, self.strength);
                    self.say(world, SHOUT);
                }
            }
        } else {
            self.boss.timer -= 1;
            if self.boss.timer == 0 {
                return self.end_revised(world, opponent);
            }
        }
        self.advance_pose(world.program)
    }

    /// `0x7B82E`
    fn advance_revised_uppercut(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.say(world, orders::OWN | UPPERCUT_SHOUT);
            self.take_leap(UPPERCUTS[usize::from(self.strength)]);
            return self.show_entry(world.program, UPPERCUT, self.strength).map(drop);
        }
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 1;
                    self.airborne = true;
                }
            }
            1 if self.is_going_ahead() => self.move_in_air(),
            1 => {
                self.boss.phase = 2;
                (self.velocity.0, self.deceleration.0) = (0, 0);
            }
            2 => return self.come_down(world),
            3 => {
                if self.animation_ended() {
                    self.boss.phase = 4;
                    return Ok(());
                }
            }
            _ => return self.end_revised(world, opponent),
        }
        self.advance_pose(world.program)
    }

    /// The end of the two jumps of Sagat.
    fn come_down(&mut self, world: &mut World) -> Result<(), DataError> {
        self.move_in_air();
        if self.velocity.1 < 0 && self.touches_ground() {
            self.boss.phase += 1;
            self.airborne = false;
            self.say(world, orders::LAND);
            return self.advance_pose(world.program);
        }
        self.advance_unmarked(world)
    }

    /// `0x7B5D8`
    fn advance_revised_knee(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        let strength = usize::from(self.strength);
        if starts {
            self.boss.step = 0;
            self.take_leap(KNEES[strength]);
            self.say(world, KNEE_SHOUT);
            self.say(world, orders::OWN | orders::ASIDE | KNEE_SOUND);
            self.show_entry(world.program, KNEE, self.strength)?;
        }
        match self.boss.phase {
            0 => {
                self.advance_pose(world.program)?;
                let mark = self.pose_mark();
                if mark == 0 {
                    self.boss.phase = 1;
                    self.airborne = true;
                } else if mark != self.boss.step {
                    self.boss.step = mark;
                    let step = KNEE_STEPS[strength].get(usize::from(mark) - 1);
                    self.move_pixels(self.towards(step.copied().unwrap_or(0)));
                }
                Ok(())
            }
            1 => {
                self.move_in_air();
                if self.velocity.1 < 0 {
                    self.boss.phase = 2;
                    self.take_leap(KNEE_FALL);
                    return self.show_entry(world.program, KNEE, 3).map(drop);
                }
                self.advance_pose(world.program)
            }
            2 => self.come_down(world),
            3 if self.animation_ended() => {
                self.boss.phase = 4;
                Ok(())
            }
            3 => self.advance_pose(world.program),
            _ => self.end_revised(world, opponent),
        }
    }

    /// `0x7A6AC`
    fn advance_revised_crusher(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let action = CRUSHERS[usize::from(self.strength)];
        let (speed, mut steps) = CRUSHER_SPEEDS[usize::from(self.strength)];
        if program.fixes() {
            steps = FIXED_CRUSHER_STEPS[usize::from(self.strength)];
        }
        if starts {
            self.show_entry(program, action, 0)?;
            if !self.cpu.plays {
                return Ok(());
            }
        }
        match self.boss.phase {
            0 => {
                if self.boss.step == 0 {
                    self.boss.step = 1;
                    self.say(world, CRUSHER_SHOUT);
                }
                if !self.animation_ended() {
                    return self.advance_pose(program);
                }
                self.boss.phase = 1;
                self.velocity = (self.towards(speed), 0x400);
                self.deceleration = (0, CRUSHER_FALL);
                self.airborne = true;
                self.boss.timer = steps;
                return self.show_entry(program, action, 1).map(drop);
            }
            1 if self.velocity.1 < 0 => {
                self.boss.phase = 2;
                (self.velocity.1, self.deceleration.1) = (0, 0);
                self.show_entry(program, action, 2)?;
                if !self.cpu.plays {
                    return Ok(());
                }
            }
            1 => {}
            2 => {
                self.boss.timer -= 1;
                if self.boss.timer == 0 || self.edge() == Some(self.wall_ahead()) {
                    self.boss.phase = 3;
                    self.deceleration.1 = CRUSHER_FALL;
                    self.show_entry(program, action, 1)?;
                } else {
                    self.advance_pose(program)?;
                }
            }
            3 => {
                if self.touches_ground() {
                    self.boss.phase = 4;
                    // For the computer he is still in the air.
                    self.airborne = self.cpu.plays;
                    return self.advance_pose(program);
                }
            }
            _ => return self.end_or_go_on(world, opponent),
        }
        self.move_in_air();
        Ok(())
    }

    fn wall_ahead(&self) -> Wall {
        if self.faces_right { Wall::Right } else { Wall::Left }
    }

    /// `0x7A80A`
    fn advance_revised_scissors(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.show_entry(world.program, SCISSORS, self.strength)?;
            if self.cpu.plays {
                return Ok(());
            }
        }
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 1;
                    // That of the computer does not look at the button (`0x87C52`).
                    let strength = if self.cpu.plays { 1 } else { usize::from(self.strength) };
                    self.take_leap(SCISSOR_LEAPS[strength]);
                    self.airborne = true;
                    if !self.cpu.plays {
                        self.advance_pose(world.program)?;
                    }
                    self.say(world, orders::SWING + 2);
                }
                self.advance_pose(world.program)
            }
            1 => {
                if self.velocity.1 < 0 && self.touches_ground() {
                    self.airborne = false;
                    return self.next_boss_part(world);
                }
                self.advance_unmarked(world)?;
                self.move_in_air();
                Ok(())
            }
            _ if self.animation_ended() => self.stay_down(world, opponent),
            _ => self.advance_pose(world.program),
        }
    }

    /// `0x7A8E0`
    fn advance_revised_stomp(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        if starts {
            self.show_entry(program, STOMP, self.strength)?;
            let heads = if opponent.airborne {
                HEADS[2]
            } else if opponent.pose.crouched {
                HEADS[1]
            } else {
                HEADS[0]
            };
            let address = program.at(heads) + 2 * u32::from(opponent.character.index);
            let head = program.i16(address).ok_or(DataError { address })?;
            let up = (opponent.pixel_y() + head - self.pixel_y()) as u16;
            self.velocity =
                ((opponent.pixel_x() - self.pixel_x()) << 3, (up.min(HIGHEST_HEAD) << 3) as i16);
            (self.boss.pull, self.boss.falls) = (0x400, false);
            self.boss.stomp = Stomp::Missed;
            return Ok(());
        }
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 1;
                    self.airborne = true;
                }
            }
            1 => {
                self.fly_to_stomp();
                if self.touches_ground() {
                    return self.finish_on_feet(world, opponent);
                } else if self.edge() == Some(self.wall_ahead()) {
                    self.velocity.0 = 0;
                }
                if self.pose_mark() != 0 {
                    self.boss.phase = 2;
                    return Ok(());
                }
            }
            2 => {
                self.fly_to_stomp();
                if self.touches_ground() {
                    return self.finish_on_feet(world, opponent);
                }
                self.stop_at_wall();
                if self.boss.stomp == Stomp::Missed {
                    return Ok(());
                }
                self.boss.phase = 3;
                self.boss.stomped_right = opponent.faces_right;
                (self.timer, self.hitstop) = (1, 0);
            }
            3 if self.animation_ended() => {
                return if self.cpu.plays {
                    self.leave_head_as_computer(world, opponent)
                } else {
                    self.leave_head(world, opponent)
                };
            }
            3 => {}
            4 => {
                self.drift(world, DRIFT);
                self.move_in_air();
                self.stop_at_wall();
                if self.velocity.1 < 0 && self.touches_ground() {
                    return self.finish_on_feet(world, opponent);
                }
            }
            _ if self.hitstop > 0 => {
                self.hitstop -= 1;
                return Ok(());
            }
            _ if self.cpu.plays && self.boss.step == 0 => {
                self.boss.step = u8::from(self.pose_mark() != 0);
            }
            _ if self.boss.step == 0 => self.boss.step = u8::from(self.pose_mark() == 0),
            _ => {
                let punches = world.buttons.held & input::PUNCHES;
                let can_punch = self.boss.step == 1;
                if can_punch {
                    self.drift(world, DRIFT);
                }
                self.advance_pose(program)?;
                if can_punch && punches != 0 {
                    self.boss.step = 2;
                    self.show_entry(program, STOMP, 6 + input::strength(punches))?;
                }
                self.move_in_air();
                self.stop_at_wall();
                if self.touches_ground() {
                    return self.finish_on_feet(world, opponent);
                }
                return Ok(());
            }
        }
        self.advance_pose(program)
    }

    fn drift(&mut self, world: &World, pixels: i16) {
        if world.buttons.held & input::LEFT != 0 {
            self.move_pixels(-pixels);
        } else if world.buttons.held & input::RIGHT != 0 {
            self.move_pixels(pixels);
        }
    }

    /// Decides what to do after touching somebody (`0x7AA42`).
    fn leave_head(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        self.boss.step = 0;
        let left = world.buttons.held & input::LEFT != 0;
        let high = self.pixel_y() as u16;
        if self.boss.stomp == Stomp::Other || high < LOWEST_LEAP || opponent.stunned {
            self.boss.phase = 4;
            self.faces_right = if world.sideways() {
                left
            } else {
                u32::from(TO_RIGHT) >> (world.rng.next() % 32) & 1 != 0
            };
            self.take_leap(LEAP_AWAY);
            self.deceleration.0 = 5;
            return self.show_entry(world.program, STOMP, 12).map(drop);
        }
        self.boss.phase = 5;
        // The edge of the screen that he is near.
        let place = world.camera.place(self.pixel_x());
        self.faces_right = if world.sideways() {
            left
        } else if place < 0x60 {
            false
        } else if place > 0x120 {
            true
        } else {
            TO_RIGHT >> (world.rng.next() % 16) & 1 != 0
        };
        let (speed, brake) =
            if self.boss.stomped_right == self.faces_right { (0x900, 0x50) } else { (0x680, 0x4E) };
        self.take_leap([-speed, -brake, 0x800, 0x80]);
        self.show_entry(world.program, STOMP, 3 + self.strength).map(drop)
    }

    /// The same for the computer, which goes away from the edge of the screen (`0x87A1C`).
    fn leave_head_as_computer(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
    ) -> Result<(), DataError> {
        self.boss.step = 0;
        let place = world.camera.place(self.pixel_x());
        let to_right = match place {
            ..0x60 => Some(true),
            0x121.. => Some(false),
            _ => None,
        };
        let high = self.pixel_y() as u16;
        if self.boss.stomp == Stomp::Other || high < LOWEST_LEAP || opponent.stunned {
            self.boss.phase = 4;
            self.faces_right = to_right.unwrap_or(self.faces_right);
            // He goes ahead this time.
            self.take_leap([-LEAP_AWAY[0], LEAP_AWAY[1], LEAP_AWAY[2], LEAP_AWAY[3]]);
            self.deceleration.0 = 5;
            return self.show_entry(world.program, STOMP, 12).map(drop);
        }
        self.boss.phase = 5;
        self.faces_right = to_right
            .map(|right| !right)
            .unwrap_or_else(|| TO_RIGHT >> (world.rng.next() % 16) & 1 != 0);
        let (speed, brake) =
            if self.boss.stomped_right == self.faces_right { (0x900, 0x50) } else { (0x680, 0x4E) };
        self.take_leap([-speed, -brake, 0x800, 0x80]);
        self.show_entry(world.program, STOMP, 9 + self.strength).map(drop)
    }

    /// Goes over the opponent and falls on them (`0x7A4F8`).
    fn advance_devil(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        if starts {
            self.boss.start = opponent.pixel_x();
            let place = u32::from(world.distance as u16 >> 4 & 0x1E);
            let read = |table| {
                let address = program.at(table) + place;
                program.i16(address).ok_or(DataError { address })
            };
            let (up, gravity) = DEVIL_UP[usize::from(self.strength)];
            self.take_leap([read(DEVIL_AHEAD)?, read(DEVIL_BRAKES)?, up, gravity]);
            return self.show_entry(program, DEVIL_ACTION, self.strength).map(drop);
        }
        match self.boss.phase {
            0 => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.boss.phase = 1;
                    self.airborne = true;
                }
                Ok(())
            }
            1 => {
                self.move_in_air();
                if self.pushed == Some(self.wall_ahead()) && !self.cpu.plays {
                    return self.drop_down(world);
                } else if !self.is_going_ahead() {
                    self.boss.phase = 2;
                    let way = self.boss.start - self.pixel_x() + self.towards(DEVIL_REACH);
                    (self.velocity.0, self.deceleration.0) = ((way / DEVIL_STEPS) << 8, 0);
                    return self.show_entry(program, DEVIL_ACTION, 3 + self.strength).map(drop);
                }
                self.advance_pose(program)
            }
            2 => {
                self.move_in_air();
                if self.velocity.1 < 0 && self.pixel_y() - DEVIL_LOW <= Self::GROUND {
                    self.boss.phase = 3;
                    self.faces_right = self.opponent_at_right;
                    return self.show_entry(program, DEVIL_ACTION, 6 + self.strength).map(drop);
                }
                self.advance_pose(program)
            }
            3 => {
                self.advance_unmarked(world)?;
                self.move_in_air();
                if self.touches_ground() {
                    self.boss.phase = 4;
                    self.airborne = false;
                }
                Ok(())
            }
            _ => {
                self.advance_pose(program)?;
                if self.animation_ended() {
                    self.say(world, orders::LAND);
                    return self.end_revised(world, opponent);
                }
                Ok(())
            }
        }
    }

    /// Rolls once more for each strength (`0x7D156`).
    fn advance_revised_roll_claw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.boss.step = self.strength;
            self.show_entry(world.program, ROLL_ACTION, self.strength)?;
        }
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 1;
                    self.take_leap(ROLL_LEAP);
                    self.airborne = true;
                }
            }
            1 => {
                let ends = self.pose_mark() != 0 || {
                    self.move_in_air();
                    self.touches_ground()
                };
                if ends {
                    self.boss.phase = if self.boss.step == 0 { 2 } else { 0 };
                    self.boss.step = self.boss.step.saturating_sub(1);
                    self.set_pixel_y(Self::GROUND);
                    self.airborne = false;
                }
            }
            _ if self.has_stopped() => return self.end_revised(world, opponent),
            _ => {}
        }
        self.advance_pose(world.program)
    }

    /// `0x7D924`
    fn advance_short_flip(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.attacking = self.cpu.plays;
            self.take_leap(SHORT_FLIP);
            self.show_entry(world.program, FLIPS, 1)?;
        }
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 1;
                    self.say(world, orders::LAND);
                }
                self.advance_pose(world.program)
            }
            1 => {
                self.advance_unmarked(world)?;
                self.move_in_air();
                if self.touches_ground() {
                    self.say(world, orders::LAND);
                    return self.next_boss_part(world);
                }
                Ok(())
            }
            _ => self.end_or_go_on(world, opponent),
        }
    }

    /// Jumps to an edge of the screen, and from there to the opponent (`0x7D1FC` and `0x7D64E`).
    fn advance_edge_dive(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
        starts: bool,
    ) -> Result<(), DataError> {
        let ahead = kind == Special::SkyClaw;
        if starts {
            self.attacking = ahead;
            self.show_entry(world.program, DIVE_ACTION, if ahead { 7 } else { 0 })?;
        }
        match self.boss.phase {
            TO_EDGE => self.jump_to_edge(world, opponent, ahead),
            DIVES if ahead => self.dive_ahead(world, opponent),
            DIVES => self.dive_on_opponent(world, opponent),
            _ => self.fall_on_back(world, opponent),
        }
    }

    fn jump_to_edge(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        ahead: bool,
    ) -> Result<(), DataError> {
        match self.boss.step {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.step = 1;
                    self.airborne = true;
                    let right = if world.sideways() && !self.cpu.plays {
                        world.buttons.held & input::LEFT == 0
                    } else {
                        world.camera.place(self.pixel_x()) as u16 >= SCREEN as u16 / 2
                    };
                    let edge = world.camera.edges().column(if right { SCREEN } else { 0 });
                    let height = if self.cpu.plays { COMPUTER_EDGE_HEIGHT } else { EDGE_HEIGHT };
                    let speed = |way: i16| ((i32::from(way) << 8) / EDGE_TIME) as i16;
                    self.velocity = (
                        speed(edge - self.pixel_x()),
                        speed(world.camera.y + height - self.pixel_y()) + 0x80,
                    );
                    self.deceleration = (0, 0x30);
                    self.faces_right = self.velocity.0 >= 0;
                }
            }
            1 => {
                self.move_in_air();
                if self.velocity.1 < 0 && self.touches_ground() {
                    return self.end_revised(world, opponent);
                } else if self.pixel_y() >= EDGE_LOWEST && self.wall.is_some() {
                    (self.boss.step, self.boss.timer) = (2, 4);
                    return self.show_entry(world.program, EDGE_ACTION, ahead.into()).map(drop);
                }
            }
            _ => {
                self.boss.timer -= 1;
                if self.boss.timer == 0 {
                    (self.boss.phase, self.boss.step) = (DIVES, 0);
                    self.attacking = true;
                }
                return Ok(());
            }
        }
        self.advance_pose(world.program)
    }

    /// `0x7D32C`
    fn dive_on_opponent(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.boss.step {
            0 => {
                self.boss.step = 1;
                let speed = |way: i16| ((i32::from(way) << 8) / DIVE_TIME) as i16;
                self.velocity = (
                    speed(opponent.pixel_x() - self.pixel_x()),
                    speed(opponent.pixel_y() - self.pixel_y()).wrapping_add(0x8C0),
                );
                self.deceleration = (0, 0x70);
                self.faces_right = self.velocity.0 >= 0;
                self.say(world, DIVE_SHOUT);
                return self.show_entry(program, DIVE_ACTION, 1).map(drop);
            }
            1 if self.cpu.plays => {
                if self.attacks_from_dive(world, opponent)? {
                    return Ok(());
                }
                self.move_in_air();
                if self.touches_ground() {
                    return self.rebound_from_dive(world, opponent);
                }
            }
            step @ (1 | 2) => {
                let pressed = world.buttons.pressed & input::PUNCHES;
                if step == 1 && pressed != 0 {
                    self.strength = input::strength(pressed);
                    let area = throw_area(program, self.character.index, DIVE_AREA)?;
                    if world.buttons.held & input::DIRECTIONS != 0
                        && self.grab(opponent, program, area, true)?
                    {
                        (self.boss.phase, self.boss.step) = (HOLDS, 0);
                        return Ok(());
                    }
                    self.boss.step = 2;
                    // He looks to the other side.
                    self.faces_right = self.velocity.0 < 0;
                    let variant = 2 + self.strength;
                    return self.show_entry(program, DIVE_ACTION, variant).map(drop);
                }
                if !self.cpu.plays {
                    self.drift(world, DIVE_DRIFT);
                }
                self.move_in_air();
                if self.touches_ground() {
                    return self.rebound_from_dive(world, opponent);
                }
            }
            3 => {
                if self.pose_mark() == 0 {
                    self.boss.step = 4;
                }
            }
            _ => {
                self.move_in_air();
                if self.velocity.1 < 0 && self.touches_ground() {
                    return self.finish_on_feet(world, opponent);
                }
                if self.cpu.plays {
                    let ahead = match self.cpu.asked_dive().1 {
                        0 => 0,
                        1 => DIVE_DRIFT,
                        _ => -DIVE_DRIFT,
                    };
                    self.move_pixels(self.towards(ahead));
                }
            }
        }
        self.advance_pose(program)
    }

    /// Down again on the floor, goes away.
    fn rebound_from_dive(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
    ) -> Result<(), DataError> {
        self.boss.step = 3;
        self.say(world, orders::LAND);
        self.faces_right = opponent.pixel_x() >= self.pixel_x();
        self.take_leap([-0x300, 0, 0x800, 0x200]);
        self.show_entry(world.program, DIVE_ACTION, 0).map(drop)
    }

    /// The computer grabs the opponent or uses the claw when it is near, as it had decided (`0x893F4` and
    /// `0x89530`).
    fn attacks_from_dive(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        let program = world.program;
        if self.cpu.asked_dive().0 {
            self.move_in_air();
            if self.touches_ground() {
                self.finish_on_feet(world, opponent)?;
                return Ok(true);
            }
            let area = throw_area(program, self.character.index, DIVE_AREA)?;
            if self.pose_mark() == 0 && self.grab(opponent, program, area, true)? {
                (self.boss.phase, self.boss.step) = (HOLDS, 0);
                self.fall_on_back(world, opponent)?;
            } else {
                self.advance_pose(program)?;
            }
            return Ok(true);
        }
        let (x, y) = (self.pixel_x() - opponent.pixel_x(), self.pixel_y() - opponent.pixel_y());
        if x.unsigned_abs() >= CLAW_REACH.0 || y.unsigned_abs() >= CLAW_REACH.1 {
            return Ok(false);
        }
        self.boss.step = 2;
        self.faces_right = self.velocity.0 < 0;
        self.show_entry(program, DIVE_ACTION, 2 + self.strength)?;
        Ok(true)
    }

    /// Falls on his back with who he holds (`0x7D50E`).
    fn fall_on_back(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        let program = world.program;
        if self.boss.step == 0 {
            self.boss.step = 3;
            self.aim_dive_throw(world);
            if self.pixel_y() < EDGE_LOWEST {
                self.set_pixel_y(Self::GROUND);
                (self.boss.step, self.boss.timer) = (1, 8);
                (self.velocity, self.deceleration) = ((-0x10, 0x600), (0, 0x80));
            }
            self.say(world, orders::OWN | SLAM_SHOUT);
            return self.show_entry(program, DIVE_ACTION, 6).map(drop);
        } else if self.boss.step == 1 {
            self.boss.timer -= 1;
            if self.boss.timer > 0 {
                return Ok(());
            }
            self.boss.step = 2;
        }
        match self.boss.step {
            2 => {
                self.move_in_air();
                if self.velocity.1 < 0 {
                    self.boss.step = 3;
                }
            }
            3 => {
                self.velocity = (0, 0);
                // The computer goes on falling as it did.
                self.deceleration = (0, if self.cpu.plays { self.deceleration.1 } else { 0x80 });
                if self.pose_mark() != 0 {
                    self.boss.step = 4;
                    return Ok(());
                }
            }
            4 => {
                if !self.touches_ground() {
                    self.move_in_air();
                    return Ok(());
                }
                self.boss.step = 5;
                self.set_pixel_y(Self::GROUND);
                return self.drop_from_claw(world, opponent, SLAM_DAMAGE | SCORES_MORE);
            }
            _ if self.has_stopped() => {
                self.opponent_at_right = self.faces_right;
                return self.end_revised(world, opponent);
            }
            _ => {}
        }
        self.advance_pose(program)
    }

    /// `0x7D65E`
    fn dive_ahead(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        let program = world.program;
        let strength = usize::from(self.strength);
        match self.boss.step {
            0 => {
                self.boss.step = 1;
                self.boss.special = false;
                self.boss.falls = false;
                self.faces_right = !self.faces_right;
                self.set_pixel_y(self.pixel_y() + 0x20);
                self.take_leap(SKY_LEAPS[strength]);
                self.show_entry(program, SKY_ACTION, 0).map(drop)
            }
            1 => {
                if self.pixel_y() <= SKY_FLOORS[strength] {
                    (self.velocity.1, self.deceleration.1) = (0, 0);
                }
                // The claw, once.
                if self.boss.falls {
                    self.advance_pose(program)?;
                } else if world.buttons.pressed & input::PUNCHES != 0 {
                    self.boss.falls = true;
                    self.show_entry(program, SKY_ACTION, 1 + self.strength)?;
                    self.say(world, orders::SWING + u16::from(self.strength));
                }
                self.move_in_air();
                let (leap, variant) = if self.boss.special {
                    (SKY_REBOUND, 4)
                } else if world.contact.touching || self.edge() == Some(self.wall_ahead()) {
                    (SKY_STOP, 6)
                } else if self.towards(self.velocity.0) < 0x500 {
                    (SKY_SLOW, 4)
                } else {
                    return Ok(());
                };
                self.boss.step = 2;
                self.take_leap(leap);
                self.show_entry(program, SKY_ACTION, variant).map(drop)
            }
            2 => {
                self.move_in_air();
                if self.touches_ground() {
                    self.boss.step = 3;
                    self.airborne = false;
                    self.show_entry(program, SKY_ACTION, 5)?;
                    self.say(world, orders::LAND);
                }
                self.advance_pose(program)
            }
            _ => self.end_or_go_on(world, opponent),
        }
    }
}

/// Follows three buttons that charge the turn punch. Returns how strong it is when they are
/// released.
fn hold((phase, wait): &mut (TurnPhase, u8), steps: &mut u16, holds: bool) -> Option<u8> {
    let next = match phase {
        TurnPhase::Idle if holds => {
            (*phase, *wait, *steps) = (TurnPhase::Holding, TURN_CHARGE, 0);
            return None;
        }
        TurnPhase::Holding if holds && *wait == 1 => (TurnPhase::Charged, 0),
        TurnPhase::Holding if holds => (TurnPhase::Holding, *wait - 1),
        TurnPhase::Charged if holds => (TurnPhase::Charged, 0),
        TurnPhase::Charged => {
            (*phase, *wait) = (TurnPhase::Idle, 0);
            return Some(TURN_LEVELS.iter().filter(|&&least| *steps >= least).count() as u8);
        }
        _ => (TurnPhase::Idle, 0),
    };
    *steps = steps.saturating_add(1);
    (*phase, *wait) = next;
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    #[test]
    fn the_turn_punch_is_stronger_the_longer_that_the_buttons_are_held() {
        let release = |held: usize| {
            let (mut turn, mut steps) = ((TurnPhase::Idle, 0), 0);
            for _ in 0..held {
                assert_eq!(hold(&mut turn, &mut steps, true), None);
            }
            hold(&mut turn, &mut steps, false)
        };
        assert_eq!([release(1), release(30)], [None; 2]);
        assert_eq!([release(31), release(121), release(122)], [Some(0), Some(0), Some(1)]);
        assert_eq!([release(2401), release(2402), release(40_000)], [Some(6), Some(7), Some(7)]);
    }

    #[test]
    fn each_boss_has_his_own_place_for_each_charge() {
        let places = |kinds: &[Special]| -> Vec<_> {
            kinds.iter().map(|&kind| Fighter::revised_charge(kind)).collect()
        };
        use Special::*;
        let bison = places(&[PsychoCrusher, ScissorKick, HeadStomp, DevilReverse]);
        assert_eq!(bison, [Some(0), Some(1), Some(2), Some(3)]);
        let balrog = places(&[DashPunch, DashUppercut, BuffaloHeadbutt]);
        assert_eq!(balrog, [Some(0), Some(1), Some(2)]);
        let vega = places(&[RollingClaw, WallDive, SkyClaw]);
        assert_eq!(vega, [Some(0), Some(1), Some(2)]);
        assert_eq!(places(&[TurnPunch, BackFlip, TigerKnee]), [None; 3]);
    }
}

//! Special moves: the fireball, the hurricane kick and the dragon punch (`0x32CC0`).

use super::{
    Fighter, KEN, World,
    fighter::{Action, State::Special as Doing, Style},
};
use crate::rom::Table;
use crate::{DataError, sound::orders};

/// Steps that the player stays still after throwing the fireball.
const RECOVERY: u8 = 0x28;
/// What a hurricane kick and a dragon punch lose of their vertical speed, for each step.
const GRAVITY: i32 = 0x6000;
/// The same for the horizontal speed of a dragon punch.
const DRAG: i32 = 0x8000;

/// Steps without throwing after a hurricane kick.
const THROW_WAITS: Table = Table(0x3_2FAA);

/// The special moves: those of Ryu and Ken, and then those of the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Special {
    /// Hadouken.
    Fireball,
    /// That of Ryu with fire, in *Super Street Fighter II*.
    RedFireball,
    /// Tatsumaki.
    HurricaneKick,
    /// Shoryuken.
    DragonPunch,
    /// Guile's projectile.
    SonicBoom,
    /// Guile's jump, also called somersault kick.
    FlashKick,
    /// Chun-Li's jump, upside down. Also called spinning bird kick.
    SpinningKick,
    /// Chun-Li's many kicks.
    LightningKick,
    /// Zangief's throw from the air.
    Piledriver,
    /// Zangief's turns with his arms open. In *The World Warrior* it is one more punch.
    Lariat,
    /// The same with the kicks, only in *Super Street Fighter II*, as the next one.
    QuickLariat,
    /// Zangief's other hold with a turn of the stick.
    Suplex,
    /// Blanka's roll and Honda's headbutt. In *The World Warrior* they are attacks, as the next.
    Rush,
    /// Blanka's electricity and Honda's slaps.
    Rapid,
    /// Dhalsim's projectile.
    YogaFire,
    /// Dhalsim's fire that stays at his mouth.
    YogaFlame,
    /// Dhalsim goes away and comes back somewhere else, only in *Super Street Fighter II*.
    Teleport,
    /// Sagat's projectile.
    HighTiger,
    /// The same one near the floor.
    LowTiger,
    /// Sagat's jump with the fist.
    TigerUppercut,
    /// Sagat's jump with the knee.
    TigerKnee,
    /// M. Bison's flight with fire.
    PsychoCrusher,
    /// M. Bison's jump with both legs ahead.
    ScissorKick,
    /// M. Bison's jump on the head, and what comes after it.
    HeadStomp,
    /// Balrog's punch while he runs.
    DashPunch,
    /// The same one, up.
    DashUppercut,
    /// Balrog's punch after turning his back.
    TurnPunch,
    /// Balrog's jump with the head. This one and the next four are only in *Super Street Fighter
    /// II*.
    BuffaloHeadbutt,
    /// M. Bison's jump over the opponent.
    DevilReverse,
    /// Vega's dive ahead from the edge of the screen.
    SkyClaw,
    /// Vega's shorter jump back.
    ShortFlip,
    /// Vega's roll with the claw.
    RollingClaw,
    /// Vega's dive from the wall.
    WallDive,
    /// Vega's jump back.
    BackFlip,
    /// Honda's jump that falls on the opponent. This one and the next are only in *Super Street
    /// Fighter II*.
    SumoSmash,
    /// Blanka's roll upwards.
    VerticalRoll,
    /// Blanka's roll after jumping back.
    BackRoll,
    /// Chun-Li's projectile.
    Kikoken,
    /// Cammy's jump with a kick. This one and the rest are of the new characters of *Super Street
    /// Fighter II*.
    CannonSpike,
    /// Cammy's flight near the floor.
    CannonDrill,
    /// Cammy's punch after going through a projectile.
    SpinKnuckle,
    /// T. Hawk's jump with a punch.
    CondorSpire,
    /// T. Hawk's dive from the air.
    CondorDive,
    /// T. Hawk's throw after a turn of the stick.
    StormHammer,
    /// Fei Long's punches, up to three in a row.
    RekkaKen,
    /// Fei Long's jump with fire.
    FlameKick,
    /// Dee Jay's two kicks in the air.
    DreadKicks,
    /// Dee Jay's many punches.
    MachineGun,
    /// Dee Jay's projectile.
    MaxOut,
}

impl Special {
    /// Whether it is one of those that *Super Street Fighter II* added to who already had others.
    fn is_added(self) -> bool {
        matches!(self, Self::SumoSmash | Self::VerticalRoll | Self::BackRoll | Self::Kikoken)
    }

    /// Whether it throws something that has to disappear before throwing another one.
    pub(super) fn shoots(self) -> bool {
        matches!(
            self,
            Self::Fireball
                | Self::RedFireball
                | Self::SonicBoom
                | Self::YogaFire
                | Self::YogaFlame
                | Self::HighTiger
                | Self::LowTiger
                | Self::Kikoken
                | Self::MaxOut
        )
    }
}

/// Parts of a special move. None of them has all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialPhase {
    /// Decided, but not shown yet.
    Start,
    /// Before throwing the sonic boom.
    Aim,
    /// Before throwing the fireball or leaving the ground.
    Prepare,
    /// Going up. A dragon punch stops moving forward before it stops going up.
    Rise,
    /// Moving forward in the air, without falling.
    Spin,
    /// Until touching the ground.
    Fall,
    /// Already on the ground.
    Land,
    /// The last steps until the player can move.
    End,
}

impl Fighter {
    pub(super) fn start_special(&mut self, kind: Special) {
        self.state = Doing { kind, phase: SpecialPhase::Start };
        self.attacking = true;
        self.cancel_timer = 5;
        self.count_attack();
        self.count_special();
    }

    pub(super) fn advance_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let rolls = world.program.is_super() && self.is_blanka() && kind == Special::Rush;
        if rolls || kind.is_added() || kind == Special::SpinningKick && self.spins_above_ground() {
            return self.advance_added_special(world, opponent, kind);
        }
        if matches!(kind, Special::Rush | Special::Rapid) {
            return self.advance_reworked_special(world, opponent, kind);
        }
        if world.program.is_super() && self.character.style == Style::Ryu {
            return self.advance_revised_special(world, opponent, kind, phase);
        }
        if self.character.style.is_challenger() {
            return self.advance_challenger_special(world, opponent, kind);
        }
        if self.character.style.is_boss() {
            return self.advance_boss_special(world, opponent, kind, phase);
        }
        // Dhalsim does not stop in *The World Warrior*, unless the computer plays with him.
        let stops = self.cpu.plays
            || world.program.is_champion()
            || !matches!(kind, Special::YogaFire | Special::YogaFlame);
        if self.hitstop > 0 && stops {
            self.hitstop -= 1;
            return Ok(());
        }
        if world.program.is_super() && self.character.style == Style::Zangief {
            return self.advance_grapple(world, opponent, kind);
        }
        match kind {
            Special::Fireball => self.advance_fireball(world, opponent, phase),
            Special::HurricaneKick => self.advance_hurricane(world, opponent, phase),
            Special::DragonPunch => self.advance_dragon(world, opponent, phase),
            Special::SonicBoom => self.advance_sonic_boom(world, opponent, phase),
            Special::FlashKick => self.advance_flash_kick(world, opponent, phase),
            Special::SpinningKick => self.advance_spinning_kick(world, opponent),
            Special::LightningKick => self.advance_lightning_kick(world, opponent),
            Special::Piledriver => self.advance_piledriver(world, opponent),
            Special::Lariat => self.advance_new_lariat(world, opponent),
            Special::YogaFire | Special::YogaFlame => {
                self.advance_fire(world, opponent, kind, phase)
            }
            Special::Teleport => {
                self.state = Doing { kind, phase: SpecialPhase::Prepare };
                self.advance_teleport(world, opponent, phase == SpecialPhase::Start)
            }
            // The others are before.
            _ => Ok(()),
        }
    }

    fn advance_fireball(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let state = |phase| Doing { kind: Special::Fireball, phase };
        match phase {
            SpecialPhase::Start => {
                self.state = state(SpecialPhase::Prepare);
                return self.show(world.program, Action::Fireball, self.strength);
            }
            SpecialPhase::Prepare => {
                if self.animation_ended() {
                    self.state = state(SpecialPhase::End);
                    self.special_timer = RECOVERY;
                    world.projectiles.throw(self, self.strength);
                    world.sounds.push(orders::FIREBALL);
                }
            }
            _ => {
                self.special_timer -= 1;
                if self.special_timer == 0 {
                    return self.finish_attack(world, opponent);
                }
            }
        }
        self.advance_pose(world.program)
    }

    fn advance_dragon(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let state = |phase| Doing { kind: Special::DragonPunch, phase };
        match phase {
            SpecialPhase::Start => {
                self.state = state(SpecialPhase::Prepare);
                world.sounds.push(orders::DRAGON_PUNCH);
                let strength = i32::from(self.strength);
                // In *Champion Edition* that of Ken goes farther.
                let longer = world.program.is_champion() && self.character == KEN;
                let speed = match self.strength {
                    1 if longer => 8,
                    2 if longer => 11,
                    _ => 4 + 2 * strength,
                };
                self.special_velocity = (speed << 16, (5 + 2 * strength) << 16);
                return self.show(world.program, Action::DragonPunch, self.strength);
            }
            SpecialPhase::Prepare => {
                if self.pose_mark() == 0 {
                    self.state = state(SpecialPhase::Rise);
                    self.airborne = true;
                }
            }
            SpecialPhase::Rise if self.special_velocity.0 < 0 => {
                self.state = state(SpecialPhase::Fall);
            }
            SpecialPhase::Rise => {
                self.move_up();
                let speed = self.special_velocity.0;
                self.x += if self.faces_right { speed } else { -speed };
                self.special_velocity.0 -= DRAG;
            }
            SpecialPhase::Fall => {
                self.move_up();
                if self.special_velocity.1 < 0 && self.touches_ground() {
                    self.state = state(SpecialPhase::Land);
                    self.airborne = false;
                    world.sounds.push(orders::LAND);
                } else if self.pose_mark() != 0 {
                    // The pose for the ground waits until the player gets there.
                    return Ok(());
                }
            }
            SpecialPhase::Land => {
                if self.animation_ended() {
                    self.state = state(SpecialPhase::End);
                    return Ok(());
                }
            }
            _ => return self.finish_attack(world, opponent),
        }
        self.advance_pose(world.program)
    }

    fn advance_hurricane(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        // Variants of the animation: rising, falling, and spinning with each strength.
        const RISE: u8 = 0;
        const FALL: u8 = 1;
        const SPIN: u8 = 2;
        let program = world.program;
        let state = |phase| Doing { kind: Special::HurricaneKick, phase };
        match phase {
            SpecialPhase::Start => {
                self.state = state(SpecialPhase::Rise);
                world.sounds.push(orders::HURRICANE_KICK);
                self.special_timer = self.strength + 2;
                let faster = if program.is_champion() { 0xA000 } else { 0x8000 };
                let speed = 0x2_8000 + faster * i32::from(self.strength);
                self.special_velocity = (if self.faces_right { speed } else { -speed }, 0x4_0000);
                self.airborne = true;
                return self.show(program, Action::HurricaneKick, RISE);
            }
            SpecialPhase::Rise => {
                self.x += self.special_velocity.0;
                self.move_up();
                if self.special_velocity.1 < 0 {
                    self.state = state(SpecialPhase::Spin);
                    self.show(program, Action::HurricaneKick, SPIN + self.strength)?;
                }
            }
            SpecialPhase::Spin => {
                if self.animation_ended() {
                    world.sounds.push(orders::SPIN);
                    if self.special_timer == 0 {
                        self.state = state(SpecialPhase::Fall);
                        self.show(program, Action::HurricaneKick, FALL)?;
                    } else {
                        self.special_timer -= 1;
                    }
                }
                self.x += self.special_velocity.0;
            }
            SpecialPhase::Land => return self.finish_attack(world, opponent),
            _ => {
                self.x += self.special_velocity.0;
                self.move_up();
                if self.touches_ground() {
                    let address = program.at(THROW_WAITS) + u32::from(world.rng.next() % 16);
                    self.throw_wait = program.u8(address).ok_or(DataError { address })?;
                    if self.cpu.plays {
                        self.state = state(SpecialPhase::Land);
                        self.airborne = false;
                        return Ok(());
                    }
                    return self.land_on_feet(world, opponent);
                }
            }
        }
        self.advance_pose(program)
    }

    fn move_up(&mut self) {
        self.y += self.special_velocity.1;
        self.special_velocity.1 -= GRAVITY;
    }
}

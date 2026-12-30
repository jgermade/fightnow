//! One player: what they are doing and how they move.

use super::{
    Camera, World,
    bosses::Boss,
    chosen::Chosen,
    chun_li::ChunLi,
    cpu::Cpu,
    dhalsim::Dhalsim,
    feats::{Feat, Streak},
    guile::Charge,
    hit::Anchor,
    hurt::Toss,
    input, mirror,
    motion::{self, Motion, Readiness, SHAPES, Shape},
    numbered::Numbered,
    rank::Tally,
    revised::Revised,
    special::{Special, SpecialPhase},
    word,
    zangief::Zangief,
};
use crate::{
    DataError,
    animation::{Animation, Pose},
    edges::Edges,
    rng::Rng,
    rom::{Program, Table},
    sound::orders::{self, Speaker},
};

/// Walking speeds: 16 bytes per character.
pub(super) const WALK_TABLE: Table = Table(0x2_D1E6);
/// Jumps: 4 per character, 8 bytes each.
const JUMP_TABLE: Table = Table(0x2_D066);
/// How a player falls from the height where a hit left them.
const FALL_GRAVITY: i16 = 0x48;
/// The mark of the poses of the crusher of Bison in *Champion Edition*, and up to where he can be guarded when he
/// has gone past.
const CRUSHER_MARK: u8 = 0x71;
/// The same for M. Bison's stomp and Blanka's roll in *Super Street Fighter II*.
const STOMP_MARK: u16 = 0x22;
const ROLL_MARK: u8 = 0x41;
const PASSED_NEAR: i16 = 0x40;
const CRUSHER_NEAR: i16 = 0x68;
/// Times between random numbers when standing still.
const STILL_TABLE: Table = Table(0x2_87A0);

/// What sets a character apart, as places in the program ROM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Character {
    /// Position in the tables ordered by character.
    pub index: u8,
    /// Room that they take to each side (`0x3412`).
    pub(super) half_width: i16,
    /// Address of the table of animations.
    actions: Table,
    /// Who else moves in the same way.
    pub(super) style: Style,
}

impl Character {
    /// Where one of their poses is, by its action, the entry of it and its place there.
    pub(crate) fn pose_at(
        &self,
        program: &Program,
        (action, entry, place): (u16, u16, u16),
    ) -> Result<u32, DataError> {
        const POSE_BYTES: u32 = 24;
        let missing = DataError { address: program.at(self.actions) + u32::from(action) };
        let list = program.list(self.actions, action.into()).ok_or(missing)?;
        let first = u32::from(word(program, list + 2 * u32::from(entry))?);
        Ok(list + first + POSE_BYTES * u32::from(place))
    }
}

/// How a character attacks. Everything else is data in the ROM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    /// Ryu and Ken.
    Ryu,
    Guile,
    Blanka,
    Honda,
    ChunLi,
    Zangief,
    Dhalsim,
    // The four bosses.
    Balrog,
    Bison,
    Sagat,
    Vega,
    // Those of *Super Street Fighter II*.
    Cammy,
    Hawk,
    FeiLong,
    DeeJay,
}

/// Ryu.
pub const RYU: Character =
    Character { index: 0, half_width: 40, actions: Table(0x7_6BF6), style: Style::Ryu };
/// Ken.
pub const KEN: Character =
    Character { index: 4, half_width: 40, actions: Table(0x5_D136), style: Style::Ryu };
/// Guile.
pub const GUILE: Character =
    Character { index: 3, half_width: 40, actions: Table(0x6_27C2), style: Style::Guile };
/// Blanka.
pub const BLANKA: Character =
    Character { index: 2, half_width: 53, actions: Table(0x6_9346), style: Style::Blanka };
/// E. Honda.
pub const HONDA: Character =
    Character { index: 1, half_width: 56, actions: Table(0x7_0362), style: Style::Honda };
/// Chun-Li.
pub const CHUN_LI: Character =
    Character { index: 5, half_width: 36, actions: Table(0x5_60EC), style: Style::ChunLi };
/// Zangief.
pub const ZANGIEF: Character =
    Character { index: 6, half_width: 46, actions: Table(0x4_EF34), style: Style::Zangief };
/// Dhalsim.
pub const DHALSIM: Character =
    Character { index: 7, half_width: 40, actions: Table(0x4_9352), style: Style::Dhalsim };
/// M. Bison. Only the computer plays with him and the next three.
pub const BISON: Character =
    Character { index: 8, half_width: 40, actions: Table(0x4_40D0), style: Style::Bison };
/// Sagat.
pub const SAGAT: Character =
    Character { index: 9, half_width: 44, actions: Table(0x4_1012), style: Style::Sagat };
/// Balrog.
pub const BALROG: Character =
    Character { index: 10, half_width: 40, actions: Table(0x3_CF8A), style: Style::Balrog };
/// Vega.
pub const VEGA: Character =
    Character { index: 11, half_width: 40, actions: Table(0x3_82D6), style: Style::Vega };
/// Cammy. She and the next three are only in *Super Street Fighter II*.
pub const CAMMY: Character = Character {
    index: 12,
    half_width: 36,
    actions: Table::encrypted(0x16_5936),
    style: Style::Cammy,
};
/// T. Hawk.
pub const HAWK: Character = Character {
    index: 13,
    half_width: 46,
    actions: Table::encrypted(0x16_D806),
    style: Style::Hawk,
};
/// Fei Long.
pub const FEI_LONG: Character = Character {
    index: 14,
    half_width: 40,
    actions: Table::encrypted(0x17_436A),
    style: Style::FeiLong,
};
/// Dee Jay.
pub const DEE_JAY: Character = Character {
    index: 15,
    half_width: 42,
    actions: Table::encrypted(0x17_B63A),
    style: Style::DeeJay,
};
/// Made-up character of the tests.
#[cfg(test)]
pub(super) const TEST: Character =
    Character { index: 0, half_width: 40, actions: Table(0x100), style: Style::Ryu };
#[cfg(test)]
pub(super) const TEST_GUILE: Character = Character { style: Style::Guile, ..TEST };

/// Actions of the table of animations.
#[derive(Clone, Copy)]
pub(super) enum Action {
    /// Variants: walk forward, walk back and, twice, stand.
    Stand = 0,
    /// Standing after winning.
    Won = 1,
    Crouch = 2,
    Rise = 3,
    /// Variants: forward, back and, twice, straight up.
    Jump = 4,
    Land = 5,
    Turn = 6,
    TurnCrouching = 7,
    /// Falling after a hit on the ground.
    Drop = 8,
    Guard = 9,
    GuardEnd = 10,
    GuardLow = 11,
    GuardLowEnd = 12,
    /// Hit while guarding.
    GuardHit = 15,
    GuardLowHit = 16,
    KnockedDown = 18,
    Tumble = 19,
    GetUp = 20,
    Dizzy = 21,
    KnockedInAir = 22,
    /// With electricity.
    Shocked = 23,
    Thrown = 24,
    /// Hit by a flash kick.
    Launched = 25,
    /// Hit towards the opponent.
    Drawn = 26,
    /// Thrown against the floor.
    Slammed = 27,
    /// The time ended.
    Regret = 30,
    Held = 31,
    /// Variants of the attacks standing: 2 per strength, close and far.
    Punch = 32,
    Kick = 33,
    /// Variants: one per strength.
    CrouchPunch = 34,
    CrouchKick = 35,
    /// Variants: 2 per strength, for straight and diagonal jumps.
    JumpPunch = 36,
    JumpKick = 37,
    /// Variants of the special moves: one per strength. From here on, the ones of Ryu and Ken.
    Fireball = 38,
    DragonPunch = 39,
    /// Variants: rising, falling and, one per strength, spinning.
    HurricaneKick = 40,
    /// Two variants.
    Victory = 41,
    /// Variants: with punch and with kick.
    Throw = 42,
}

/// Actions of Guile that are not at the same place as those of Ryu.
#[derive(Clone, Copy)]
pub(super) enum GuileAction {
    /// One variant per strength.
    SonicBoom = 38,
    FlashKick = 39,
    /// Two variants.
    Victory = 40,
    /// Variants: with punch and with kick.
    AirThrow = 41,
    /// On the floor, still holding the opponent, after each of them.
    Crash = 42,
    Slam = 43,
}

/// What a player is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Waiting for the fight to start. The first step starts to stand.
    Ready,
    /// Standing or walking.
    Stand,
    /// Crouching, or standing up again if `rising`.
    Crouch {
        /// Down is no longer held.
        rising: bool,
    },
    /// Jumping.
    Jump(JumpPhase),
    /// Turning around.
    Turn {
        /// Without standing up.
        crouching: bool,
    },
    /// Guarding, because the opponent attacks.
    Guard {
        /// Without standing up.
        crouching: bool,
        /// No longer needed: going back to normal.
        ending: bool,
    },
    /// Flipping away instead of guarding.
    Flips,
    /// Attacking from the ground.
    Attack {
        /// Which attack.
        kind: Attack,
        /// The animation has started. That is one step later than the button.
        started: bool,
    },
    /// Doing a special move.
    Special {
        /// Which one.
        kind: Special,
        /// Part of the move.
        phase: SpecialPhase,
    },
    /// Hit, until they can move again.
    Hurt(HurtPhase),
    /// Released from a throw, until they can move again.
    Thrown(HurtPhase),
    /// Without health.
    Defeated(DefeatPhase),
    /// Celebrating, after winning.
    Victory(VictoryPhase),
    /// Regretting that the time ended, without having won. The last part is another pose.
    Regret(VictoryPhase),
}

/// Parts of a defeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefeatPhase {
    /// The hit was in the last step.
    Start,
    /// Electrocuted, before the fall.
    Shock,
    /// Flying until lying on the floor.
    Fall,
    /// On the floor after a throw, which already was a fall.
    Rest,
    /// On the floor.
    Down,
}

/// Parts of a victory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VictoryPhase {
    /// The first step.
    Start,
    /// Standing for some steps.
    Stand,
    /// Until the slow motion ends.
    SlowMotion,
    /// Standing for some more steps.
    Wait,
    /// One step before the pose.
    Prepare,
    /// The final pose.
    Pose,
}

/// Attacks from the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attack {
    /// Standing.
    Standing,
    /// Crouching.
    Crouching,
    /// Holding the opponent.
    Throw(ThrowPhase),
    /// Holding the opponent, after jumping.
    AirThrow(AirThrowPhase),
    /// Going down on the opponent with a foot, after jumping.
    Stomp,
}

/// Parts of a throw in the air.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirThrowPhase {
    /// In the air with the opponent.
    Hold,
    /// In the air, without the opponent.
    Fall,
    /// On the floor with the opponent.
    Crash,
    /// On the floor, without the opponent.
    End,
}

/// Parts of a throw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrowPhase {
    /// Before letting the opponent go. Ken's throw with a kick goes on with the next two.
    Hold,
    /// In the air with the opponent.
    Leap,
    /// In the air, without the opponent.
    Fall,
    /// Until the animation ends.
    End,
}

/// Parts of a jump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpPhase {
    /// Still on the ground.
    Start,
    /// In the air.
    Air,
    /// In the air, attacking.
    Attack,
    /// Against the edge of the screen, for some steps more.
    Wall(u8),
    /// Back on the ground, with the steps left until the player can walk.
    Landing(u8),
}

impl JumpPhase {
    pub(super) fn is_in_air(self) -> bool {
        matches!(self, Self::Air | Self::Attack | Self::Wall(_))
    }
}

/// Parts of the time in which a player cannot move after a hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HurtPhase {
    /// The hit was in the last step.
    Start,
    /// Frozen before flying away.
    Freeze,
    /// Pushed back or falling.
    Recoil,
    /// On the floor.
    Down,
    /// Getting up.
    GetUp,
    /// Dizzy.
    Dizzy,
}

/// Whether a player takes part in a throw that has not ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Grip {
    None,
    Holding,
    Held,
}

/// What a hit does to a player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Impact {
    /// Number of the reaction. See [`reaction`](super::hit::reaction).
    pub reaction: u8,
    pub strength: u8,
    /// The attack chose its own reaction.
    pub special: bool,
    /// See [`AttackEffect::stun`](crate::boxes::AttackEffect::stun).
    pub stun: u8,
}

/// An edge of the screen that stops a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wall {
    /// Left edge.
    Left,
    /// Right edge.
    Right,
}

/// A player in a fight. Positions have 16 fractional bits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fighter {
    /// Who they are.
    pub character: Character,
    /// 0 for the first player and 1 for the second one.
    pub(super) player: u8,
    /// Entry of the tables of damage and defense.
    pub level: u8,
    /// Horizontal position in the stage.
    pub x: i32,
    /// Height. The ground is at [`GROUND`](Self::GROUND).
    pub y: i32,
    /// Horizontal and vertical velocity, with 8 fractional bits.
    pub velocity: (i16, i16),
    /// Taken from the velocity on every step in the air.
    pub deceleration: (i16, i16),
    /// Facing right.
    pub faces_right: bool,
    /// The opponent is at the right, so the player should face there.
    pub opponent_at_right: bool,
    /// What they are doing.
    pub state: State,
    /// In the air.
    pub airborne: bool,
    /// The edge of the screen they are against.
    pub wall: Option<Wall>,
    /// What is shown.
    pub pose: Pose,
    /// Steps left of the pose.
    pub timer: u16,
    /// Health left, or -1 without any.
    pub health: i16,
    /// The health for which the player has already reacted.
    pub(crate) settled_health: i16,
    /// The last hit was blocked.
    pub(super) blocked: bool,
    /// The hit to which the player reacts, and the last one, which replaces it.
    pub(super) impact: Impact,
    pub(super) next_impact: Impact,
    /// The last hit pushes to the right.
    pub(super) hit_to_right: bool,
    /// The last hit was from a projectile, so the recoil is never for the opponent.
    pub(super) hit_from_far: bool,
    /// It was something that is not a player nor theirs.
    pub(super) bumped: bool,
    /// Slow motion starts after the pause of the last hit.
    pub(super) slows_down: bool,
    /// That hit left no health. Somebody who has already won gets it back later.
    pub(super) lost_with_hit: bool,
    /// Without that pause, because it was a throw.
    pub(super) grip_ended: bool,
    /// The room that they take in some of the bonus stages, by character.
    pub(super) narrow: Option<i16>,
    /// Nobody is there, in a bonus stage.
    pub(crate) absent: bool,
    /// The car or a drum holds them, and it did when they came down on it.
    pub(super) held: bool,
    pub(super) held_before: bool,
    /// It pushes them away.
    pub(super) pushed: Option<Wall>,
    /// There is a drum over them, which does not let them jump.
    pub(super) covered: bool,
    /// It is not seen over the car.
    pub(crate) shadow_hidden: bool,
    /// Steps in which nothing of a bonus stage can hurt them.
    pub(super) shelter: u8,
    /// Where the shadow is in a bonus stage, whose things push the player after it is placed.
    pub(crate) shadow_x: i16,
    /// Their part of the scene after a round is over.
    pub(super) scene_ended: bool,
    /// Number of the attack that is hitting the player, or 0. Each one hits once.
    pub(super) hit_by: u8,
    /// Steps left of the pause that a hit causes to both players.
    pub(super) hitstop: u8,
    /// Attacks go through. Only some reactions use it.
    pub(super) untouchable: bool,
    /// Steps left without being electrocuted again.
    pub(super) shock_wait: u8,
    /// An attack is going on, so the opponent can guard.
    pub(super) attacking: bool,
    /// Last attack button: a kick, and its strength from 0 to 2.
    pub(super) kick: bool,
    pub(super) strength: u8,
    /// Steps left in which a special move can replace the attack.
    pub(super) cancel_timer: u8,
    /// A special move that starts if the player can move in this step, with its button. Only in
    /// *Champion Edition*.
    pub(super) waiting_special: Option<(Special, u16)>,
    /// They have just got up, or recovered from a hit.
    pub(super) recovers: bool,
    /// Steps left on the ground after an attack that jumps. It is 0 in the air.
    pub(super) hop: u8,
    /// The attack is the close version.
    pub(super) close: bool,
    pub(super) grip: Grip,
    /// They were dizzy when the opponent held them.
    pub(super) held_dizzy: bool,
    /// Somebody has just held them, so they stop speaking.
    pub(super) hushed: bool,
    /// The attack of Guile, as a variant of the action.
    pub(super) variant: u8,
    /// Steps since the attack of Guile started. It goes on if something else cuts it.
    pub(super) attack_steps: u8,
    /// Of the special move of Guile that is going on.
    pub(super) special_strength: u8,
    /// The sonic boom and the flash kick.
    pub(super) charges: [Charge; 4],
    pub(super) numbered: Numbered,
    pub(super) revised: Revised,
    pub(super) chun_li: ChunLi,
    pub(super) zangief: Zangief,
    pub(super) dhalsim: Dhalsim,
    pub(super) boss: Boss,
    pub(super) chosen: Chosen,
    /// Whoever plays has asked for the other colors, which only *Champion Edition* has.
    pub outfit: u8,
    /// Changes after every hit. It chooses one of two poses for some of them.
    pub(super) odd_hit: bool,
    /// Velocity in special moves and in Ken's rolling throw, with 16 fractional bits.
    pub(super) special_velocity: (i32, i32),
    /// Turns left of a hurricane kick, or steps without moving after a fireball.
    pub(super) special_timer: u8,
    /// How they fly after a throw.
    pub(super) toss: Toss,
    /// Damage of a throw, taken on touching the ground.
    pub(super) throw_damage: i16,
    /// How far from its place it is drawn while it shakes after a hit.
    pub(super) shaking: i16,
    /// Next change of `shaking`.
    pub(super) shake: u32,
    /// Held by the opponent, but drawn over them.
    pub(super) held_in_front: bool,
    /// Points of the opponent when it comes.
    pub(super) throw_points: u32,
    /// Points that the opponent has just got.
    pub(super) given_points: u32,
    /// Points of all the rounds of the fight.
    pub score: u32,
    /// How near the player is to being dizzy, and steps left until it is forgotten.
    pub(super) stun: i16,
    pub(super) stun_timer: i16,
    /// Strength of the last low sweep, and steps left without stun. Only in *Champion Edition*.
    pub(super) low_strength: u8,
    /// The hits that they are getting, and what they are to be congratulated for. Only in *Super Street Fighter II*.
    pub(super) streak: Streak,
    pub(super) feat: Option<Feat>,
    pub(super) stun_rest: u8,
    /// How many times they have been dizzy in the round.
    pub(super) dizzy_times: u8,
    /// They will be dizzy after getting up.
    pub(super) stunned: bool,
    /// They are dizzy, or falling to be so.
    pub(super) dizzy: bool,
    pub(super) dizzy_timer: i16,
    /// The animation has started.
    pub(super) shown_dizzy: bool,
    /// Effort to stop being dizzy.
    pub(super) shaken: u8,
    /// Steps left without throwing, after a hurricane kick.
    pub(super) throw_wait: u8,
    /// Steps left without being thrown, after getting up.
    pub(super) unthrowable: u8,
    /// Address of the next displacement of a recoil.
    pub(super) recoil: u32,
    /// Flying to the left after a hit.
    pub(super) thrown_left: bool,
    pub(super) wall_pause: u8,
    pub(super) wall_hit: bool,
    pub(super) tumble_phase: u8,
    /// Steps on the floor or before a bounce.
    pub(super) down_timer: u8,
    /// Stick, as [`read_direction`](Self::read_direction) leaves it.
    pub(super) direction: u8,
    /// The direction that the animation shows.
    pub(super) shown_direction: u8,
    pub(super) motions: [Motion; 4],
    still_timer: u8,
    /// Whether they have stood still for long enough for the computer to notice it.
    pub(super) stands_still: bool,
    /// Heights at the start of this step and of the one before.
    pub(super) first_y: i32,
    pub(super) last_y: i32,
    pub(super) cpu: Cpu,
    /// What they have done that the [rank](super::Rank) counts.
    pub(super) tally: Tally,
    /// Input of the last step. Buttons are pressed or released since then.
    pub last_input: u16,
}

impl Fighter {
    /// Points that everybody starts with, for joining.
    pub const FIRST_SCORE: u32 = 1;
    /// Height of the ground.
    pub const GROUND: i16 = 40;
    /// Health at the start of a round.
    pub const HEALTH: i16 = 144;

    /// A player at the start of a fight. The first step gives them a pose.
    pub fn ready(character: Character, x: i16, faces_right: bool) -> Self {
        Self {
            character,
            player: 0,
            level: 0,
            x: i32::from(x) << 16,
            y: i32::from(Self::GROUND) << 16,
            velocity: (0, 0),
            deceleration: (0, 0),
            faces_right,
            opponent_at_right: faces_right,
            state: State::Ready,
            airborne: false,
            wall: None,
            pose: Pose::default(),
            timer: 0,
            health: Self::HEALTH,
            settled_health: Self::HEALTH,
            blocked: false,
            impact: Impact::default(),
            next_impact: Impact::default(),
            hit_to_right: false,
            hit_from_far: false,
            bumped: false,
            slows_down: false,
            lost_with_hit: false,
            grip_ended: false,
            narrow: None,
            absent: false,
            held: false,
            held_before: false,
            pushed: None,
            covered: false,
            shadow_hidden: false,
            shelter: 0,
            shadow_x: 0,
            scene_ended: false,
            hit_by: 0,
            hitstop: 0,
            untouchable: false,
            shock_wait: 0,
            attacking: false,
            kick: false,
            strength: 0,
            cancel_timer: 0,
            waiting_special: None,
            recovers: false,
            hop: 0,
            close: false,
            grip: Grip::None,
            held_dizzy: false,
            hushed: false,
            variant: 0,
            attack_steps: 0,
            special_strength: 0,
            charges: [Charge::default(); 4],
            numbered: Numbered::new(character.style),
            revised: Revised::default(),
            chun_li: ChunLi::default(),
            zangief: Zangief::default(),
            dhalsim: Dhalsim::default(),
            boss: Boss::default(),
            chosen: Chosen::default(),
            outfit: 0,
            odd_hit: false,
            special_velocity: (0, 0),
            special_timer: 0,
            toss: Toss::Normal,
            throw_damage: 0,
            shaking: 0,
            shake: 0,
            held_in_front: false,
            throw_points: 0,
            given_points: 0,
            score: Self::FIRST_SCORE,
            stun: 0,
            stun_timer: 0,
            low_strength: 0,
            streak: Streak::default(),
            feat: None,
            stun_rest: 0,
            dizzy_times: 0,
            stunned: false,
            dizzy: false,
            dizzy_timer: 0,
            shown_dizzy: false,
            shaken: 0,
            throw_wait: 0,
            unthrowable: 0,
            recoil: 0,
            thrown_left: false,
            wall_pause: 0,
            wall_hit: false,
            tumble_phase: 0,
            down_timer: 0,
            direction: 2,
            shown_direction: 2,
            motions: [Motion::default(); 4],
            still_timer: 0,
            stands_still: false,
            first_y: 0,
            last_y: 0,
            cpu: Cpu::default(),
            tally: Tally::default(),
            last_input: 0,
        }
    }

    /// Continues from a pose taken from a dump of the original.
    pub fn resume(
        &mut self,
        program: &Program,
        pose: u32,
        timer: u16,
        still_timer: u8,
    ) -> Result<(), DataError> {
        self.pose = Pose::read(program, pose)?;
        (self.timer, self.still_timer) = (timer, still_timer);
        Ok(())
    }

    /// Whether the claw of Vega is drawn as something in the air.
    pub(crate) fn has_claw_in_air(&self) -> bool {
        self.boss.was_airborne
    }

    /// From the wall and until he dives, Vega is drawn with it, which is in the first layer
    /// (`0x37AA0`).
    pub(crate) fn is_on_wall(&self) -> bool {
        self.boss.on_wall
    }

    /// Where it is drawn. It is not always where the hits look for it.
    pub fn drawn_x(&self) -> i16 {
        self.pixel_x() + if self.faces_right { -self.shaking } else { self.shaking }
    }

    /// How far it is moved by a hit that makes it shake.
    pub(crate) fn shaking(&self) -> i16 {
        self.shaking
    }

    /// Who makes the sounds of this one.
    pub(super) fn speaker(&self, camera: &Camera) -> Speaker {
        Speaker {
            character: self.character.index,
            is_second: self.player == 1,
            faces_right: self.faces_right,
            x: camera.place(self.pixel_x()),
        }
    }

    /// Asks for a sound.
    pub(super) fn say(&self, world: &mut World, order: u16) {
        let speaker = self.speaker(&world.camera);
        world.sounds.push_from(speaker, order);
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

    /// Moves to the right.
    pub(crate) fn move_pixels(&mut self, pixels: i16) {
        self.x += i32::from(pixels) << 16;
    }

    /// A speed or a distance forward.
    pub(crate) fn towards(&self, value: i16) -> i16 {
        -self.mirrored(value)
    }

    /// The data of the characters is written for facing left.
    pub(super) fn mirrored(&self, value: i16) -> i16 {
        if self.faces_right { -value } else { value }
    }

    /// What does not let them go on: an edge of the screen, or something of a bonus stage.
    pub(super) fn edge(&self) -> Option<Wall> {
        self.pushed.or(self.wall)
    }

    /// Draws a random number from time to time while the player does not walk (`0x28750`).
    pub(super) fn count_standing_still(
        &mut self,
        program: &Program,
        held: u16,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        let down = held & input::DOWN != 0;
        let up = held & input::UP != 0;
        let sideways = held & (input::LEFT | input::RIGHT) != 0;
        if self.pixel_y() != Self::GROUND || (!down && (up || (sideways && self.edge().is_none())))
        {
            (self.still_timer, self.stands_still) = (0, false);
            return Ok(());
        }
        self.stands_still |= self.still_timer == 1;
        self.still_timer = self.still_timer.saturating_sub(1);
        if self.still_timer == 0 {
            let address = program.at(STILL_TABLE) + u32::from(rng.next() % 16);
            self.still_timer = program.u8(address).ok_or(DataError { address })?;
        }
        Ok(())
    }

    /// Advances one step (`0x2AB98`).
    pub(super) fn step(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if world.waiting && self.pose == Pose::default() && world.program.is_only_champion() {
            // It checks something of the machine from time to time (`0x3964` there).
            world.rng.next();
        }
        if self.cpu.plays {
            return self.step_cpu(world, opponent);
        }
        if let State::Defeated(phase) = self.state {
            return self.advance_defeat(world, opponent, phase);
        }
        if world.waiting && self.pose == Pose::default() {
            return self.show_standing(world);
        }
        self.waiting_special = None;
        let program = world.program;
        if self.character.style == Style::Guile {
            self.follow_charges(world)?;
        } else if self.character.style == Style::ChunLi {
            self.follow_chun_li(world)?;
        } else if self.character.style == Style::Zangief {
            self.follow_zangief(world, opponent)?;
        } else if self.character.style == Style::Dhalsim {
            self.follow_dhalsim(world, opponent)?;
        } else if self.character.style.is_numbered() {
            if program.is_champion() {
                self.follow_reworked(world)?;
            } else {
                self.follow_numbered(world)?;
            }
        } else if self.character.style.is_boss() {
            self.follow_boss(world)?;
        } else if self.character.style.is_challenger() {
            self.follow_challenger(world, opponent)?;
        } else if program.is_super() {
            self.follow_revised(world)?;
        } else if !self.scene_ended {
            self.follow_motions(world, &SHAPES, None)?;
        }
        self.shock_wait = self.shock_wait.saturating_sub(1);
        if world.waiting {
            return self.advance_pose(program);
        }
        self.unthrowable = self.unthrowable.saturating_sub(1);
        if self.grip == Grip::Held {
            self.forget_stun();
            return self.follow_holder(world, opponent);
        }
        match self.state {
            State::Ready => {
                self.state = State::Stand;
                self.show_standing(world)?;
                self.stand(world, opponent)?;
            }
            State::Stand => self.stand(world, opponent)?,
            State::Crouch { rising } => self.stay_crouched(world, opponent, rising)?,
            State::Jump(phase) => self.advance_jump(world, opponent, phase)?,
            State::Turn { crouching } => self.advance_turn(world, opponent, crouching)?,
            // Only the computer does it.
            State::Flips => {}
            State::Guard { crouching, ending } => {
                self.advance_guard(world, opponent, crouching, ending)?;
            }
            State::Attack { kind, started } => {
                self.advance_attack(world, opponent, kind, started)?;
            }
            State::Hurt(phase) => self.advance_hurt(world, opponent, phase)?,
            State::Thrown(phase) => self.advance_thrown(world, opponent, phase)?,
            State::Special { kind, phase } => {
                self.advance_special(world, opponent, kind, phase)?;
            }
            State::Victory(phase) | State::Regret(phase) => {
                self.advance_victory(world, opponent, phase)?
            }
            State::Defeated(_) => {}
        }
        self.cpu.unhittable = self.cpu.unhittable.saturating_sub(1);
        self.forget_stun();
        self.settle(world, opponent)
    }

    /// Follows movements of the stick, and starts the special move of one that ends.
    pub(super) fn follow_motions(
        &mut self,
        world: &mut World,
        shapes: &[Shape],
        skipped: Option<Special>,
    ) -> Result<(), DataError> {
        let on_ground = self.readiness(world);
        let in_air = (world.program.is_super() && self.airborne).then(|| self.spins_in_air(world));
        let ready = |special| match in_air {
            Some(ready) if special == Special::HurricaneKick => ready,
            _ => on_ground,
        };
        let fireball = world.projectiles.of(self.player).is_none();
        let motions = (self.motions.as_mut_slice(), shapes);
        let followed = motion::follow(
            world.program,
            motions,
            world.buttons,
            ready,
            (fireball, skipped),
            world.rng,
        )?;
        self.waiting_special = followed.later;
        if world.waiting {
            return Ok(());
        }
        if let Some(button) = followed.button.filter(|_| !world.program.is_super()) {
            self.read_button(button);
        }
        match followed.special {
            Some(special) if self.character.style.is_boss() => {
                let new = followed.button.filter(|_| world.program.is_super());
                self.start_boss_special(special, new.map_or(self.strength, input::strength));
            }
            Some(special) if world.program.is_super() => {
                let strength = followed.button.map_or(0, input::strength);
                if self.character.style.is_challenger() {
                    self.start_challenger_special(special, strength);
                    return Ok(());
                }
                self.start_revised_special(special, strength);
            }
            Some(special) => self.start_special(special),
            None => {}
        }
        Ok(())
    }

    /// Whether a special move can start. In *Champion Edition* (`0x32D6` there) it can also wait until
    /// the player gets up or recovers from a hit.
    pub(super) fn readiness(&self, world: &World) -> Readiness {
        if !world.program.is_champion() {
            let free = self.is_free(world) && self.cancel_timer > 0;
            return if free { Readiness::Free } else { Readiness::Busy };
        }
        let calm = !self.cpu.plays
            && world.outcome.is_none()
            && !world.waiting
            && !self.airborne
            && !world.throwing;
        match self.state {
            State::Hurt(_) | State::Thrown(_) if calm => Readiness::Hurt,
            State::Attack { .. } if self.cancel_timer == 0 => Readiness::Busy,
            _ if self.is_free(world) => Readiness::Free,
            _ => Readiness::Busy,
        }
    }

    /// Starts the special move that was waiting for the player to be able to move (`0x37FB6` of
    /// *Champion Edition*).
    pub(super) fn start_waited(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !world.program.is_champion() {
            return Ok(false);
        }
        self.cancel_timer = 0;
        if world.perfect.is_none() {
            // In the bonus stages the stick decides (`0x2FF0` there).
            if world.program.is_super() {
                world.contact.update_sides(self, opponent);
            } else {
                world.contact.face(world.program, self, opponent);
            }
        }
        if !core::mem::take(&mut self.recovers) {
            return Ok(false);
        }
        let Some((special, button)) = self.waiting_special else { return Ok(false) };
        if !self.can_start_waited(world, special)
            || special.shoots() && world.projectiles.of(self.player).is_some()
        {
            return Ok(false);
        }
        if special == Special::StormHammer {
            if !self.start_hammer(world, opponent, input::strength(button))? {
                return Ok(false);
            }
        } else if self.character.style.is_challenger() {
            self.forget_motion(special);
            self.start_challenger_special(special, input::strength(button));
        } else if self.character.style == Style::Zangief {
            let strength = input::strength(button);
            if !self.start_zangief_special(world, opponent, special, strength)? {
                return Ok(false);
            }
        } else if self.character.style == Style::Dhalsim {
            self.read_button(button);
            self.start_dhalsim_special(special);
            self.attacking |= world.program.is_super();
        } else if self.character.style == Style::ChunLi {
            self.start_kicks(world.program, special, input::strength(button))?;
        } else if self.character.style == Style::Guile {
            self.start_charged(world, special, input::strength(button));
        } else if self.character.style.is_numbered() {
            self.start_reworked_special(special, input::strength(button));
        } else if self.character.style.is_boss() {
            self.start_boss_special(special, input::strength(button));
            // The original forgets to say it, and the computer does not see it.
            self.attacking = world.program.is_super()
                || world.program.fixes()
                || self.character.style != Style::Sagat;
        } else {
            if world.program.is_super() {
                self.forget_motion(special);
                self.start_revised_special(special, input::strength(button));
            } else {
                self.read_button(button);
                self.start_special(special);
            }
        }
        self.faces_right = self.opponent_at_right;
        self.feat = Some(Feat::Reversal);
        self.advance_special(world, opponent, special, SpecialPhase::Start)?;
        Ok(true)
    }

    /// A special move could start (`0x2E4A`).
    pub(super) fn is_free(&self, world: &World) -> bool {
        !self.cpu.plays
            && world.outcome.is_none()
            && !world.waiting
            && !self.airborne
            && !world.throwing
            && !matches!(self.state, State::Special { .. } | State::Hurt(_) | State::Thrown(_))
            && self.health == self.settled_health
            && !self.blocked
    }

    /// Stops at the edges of the screen (`0x2D98`), and with them who they hold or who holds
    /// them. Only whole pixels change.
    pub(super) fn keep_on_screen(&mut self, opponent: &mut Fighter, edges: Edges) {
        self.wall = None;
        if self.revised.loose {
            return;
        }
        let room = self.half_width();
        let (first, last) = (edges.left + room, edges.right - room);
        let x = self.pixel_x();
        let mut stop = |wall, edge: i16| {
            self.wall = Some(wall);
            let distance = edge - x;
            self.move_pixels(distance);
            if self.grip != Grip::None {
                opponent.move_pixels(distance);
            }
        };
        if x <= first {
            stop(Wall::Left, first);
        } else if x >= last {
            stop(Wall::Right, last);
        }
    }

    pub(super) fn start_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.cpu.plays {
            return if self.ends_as_computer(world.program) {
                self.end_as_computer(world, opponent)
            } else {
                self.resume_standing(world, opponent)
            };
        }
        self.state = State::Stand;
        self.attacking = false;
        self.airborne = false;
        if self.start_waited(world, opponent)? {
            return Ok(());
        }
        self.read_direction(world.buttons.held);
        self.direction |= 2;
        self.shown_direction = self.direction;
        self.show_standing(world)?;
        self.stand(world, opponent)
    }

    pub(super) fn show_standing(&mut self, world: &World) -> Result<(), DataError> {
        self.show(world.program, Action::Stand, self.relative_direction())
    }

    fn stand(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        self.read_direction(world.buttons.held);
        if self.celebrate(world)? {
            return Ok(());
        } else if self.opponent_at_right != self.faces_right {
            return self.turn(world, opponent);
        } else if world.down() {
            return self.crouch(world, opponent);
        } else if self.act_standing(world, opponent)? {
            return Ok(());
        }
        if self.loses_floor() {
            return self.drop_down(world);
        }
        if self.direction != self.shown_direction {
            self.shown_direction = self.direction;
            self.show_standing(world)?;
        }
        self.advance_pose(world.program)?;
        let speed = match self.relative_direction() {
            variant @ 0..=1 => {
                let entry = 16 * u32::from(self.character.index) + 4 * u32::from(variant);
                word(world.program, world.program.at(WALK_TABLE) + entry)? as i16
            }
            _ => 0,
        };
        self.x += i32::from(self.mirrored(speed)) << 8;
        Ok(())
    }

    /// What can start from any pose standing: attack, jump or guard.
    pub(super) fn act_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if self.attack_standing(world, opponent)? {
            return Ok(true);
        } else if world.up() && !self.covered {
            self.jump(world)?;
            return Ok(true);
        }
        let guards = self.should_guard(world, opponent);
        if guards {
            self.state = State::Guard { crouching: false, ending: false };
            self.show(world.program, Action::Guard, 0)?;
        }
        Ok(guards)
    }

    /// What can start from any pose crouching: attack or guard.
    pub(super) fn act_crouching(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if self.attack_crouching(world, opponent)? {
            return Ok(true);
        }
        let guards = self.should_guard(world, opponent);
        if guards {
            self.guard_low(world)?;
        }
        Ok(guards)
    }

    fn guard_low(&mut self, world: &World) -> Result<(), DataError> {
        self.state = State::Guard { crouching: true, ending: false };
        self.show(world.program, Action::GuardLow, 0)
    }

    pub(super) fn crouch(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.act_crouching(world, opponent)? {
            return Ok(());
        }
        self.state = State::Crouch { rising: false };
        self.show(world.program, Action::Crouch, 0)
    }

    /// Goes on crouching, already down, in the same step (`0x2AD4E`).
    pub(super) fn stay_down(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.cpu.plays {
            return if self.ends_as_computer(world.program) {
                self.end_as_computer(world, opponent)
            } else {
                self.resume_crouching(world, opponent)
            };
        }
        self.attacking = false;
        self.state = State::Crouch { rising: false };
        if self.start_waited(world, opponent)? {
            return Ok(());
        }
        self.show(world.program, Action::Crouch, 2)?;
        self.stay_crouched(world, opponent, false)
    }

    pub(super) fn stay_crouched(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        rising: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        self.advance_pose(program)?;
        if self.loses_floor() {
            return self.drop_down(world);
        } else if self.celebrate(world)? {
            return Ok(());
        } else if self.opponent_at_right != self.faces_right {
            return self.turn(world, opponent);
        }
        if world.down() {
            if !self.act_crouching(world, opponent)? && rising {
                self.state = State::Crouch { rising: false };
                self.continue_as(program, Action::Crouch)?;
            }
        } else if self.act_standing(world, opponent)? {
        } else if rising {
            if self.animation_ended() {
                self.start_standing(world, opponent)?;
            }
        } else if self.pose_mark() != 2 {
            // With that mark it is too late: first the pose has to end.
            self.state = State::Crouch { rising: true };
            self.continue_as(program, Action::Rise)?;
        }
        Ok(())
    }

    /// Starts to stand up in the same step (`0x2AD90`).
    pub(super) fn rise(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.recovers = false;
        self.state = State::Crouch { rising: true };
        self.start_waited(world, opponent)?;
        self.show(world.program, Action::Rise, 0)?;
        self.stay_crouched(world, opponent, true)
    }

    /// Starts to turn around (`0x2CF60`).
    pub(super) fn turn(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.faces_right = self.opponent_at_right;
        if world.down() {
            if !self.act_crouching(world, opponent)? {
                self.state = State::Turn { crouching: true };
                self.show(world.program, Action::TurnCrouching, 0)?;
            }
        } else if self.act_standing(world, opponent)? {
        } else if world.sideways() {
            self.start_standing(world, opponent)?;
        } else {
            self.state = State::Turn { crouching: false };
            self.show(world.program, Action::Turn, 0)?;
        }
        Ok(())
    }

    fn advance_turn(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        crouching: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        self.advance_pose(program)?;
        if self.celebrate(world)? {
            return Ok(());
        }
        if world.down() {
            if self.act_crouching(world, opponent)? {
            } else if self.animation_ended() {
                self.stay_down(world, opponent)?;
            } else if !crouching {
                self.state = State::Turn { crouching: true };
                self.continue_as(program, Action::TurnCrouching)?;
            }
        } else if !crouching && world.sideways() {
            self.start_standing(world, opponent)?;
        } else if self.act_standing(world, opponent)? {
            // The original guards crouching here, although down is not held.
            if crouching && matches!(self.state, State::Guard { .. }) {
                self.guard_low(world)?;
            }
        } else if self.animation_ended() {
            self.start_standing(world, opponent)?;
        } else if crouching {
            self.state = State::Turn { crouching: false };
            self.continue_as(program, Action::Turn)?;
        }
        Ok(())
    }

    /// Guards when away from the opponent is held and there is an attack near (`0x2CCEE`).
    fn should_guard(&self, world: &World, opponent: &Fighter) -> bool {
        let near = world.distance <= 0xE0;
        if world.program.is_super() {
            // The ones that go over somebody. The numbers are at the end of the poses.
            let reach = match (opponent.character.style, opponent.pose.flags >> 8) {
                (Style::Bison, STOMP_MARK) => Some(PASSED_NEAR),
                (Style::Bison, _) if opponent.pose_mark() == CRUSHER_MARK => Some(CRUSHER_NEAR),
                (Style::Blanka, _) if opponent.pose_mark() == ROLL_MARK => Some(PASSED_NEAR),
                _ => None,
            };
            if let Some(reach) = reach.filter(|_| opponent.attacking && near) {
                let past = opponent.pixel_x() - self.pixel_x();
                let held = world.buttons.held;
                if let Some(guards) = guards_past(past, opponent.faces_right, held, reach) {
                    return guards;
                }
            }
        } else if world.program.is_champion()
            && opponent.character.style == Style::Bison
            && opponent.pose_mark() == CRUSHER_MARK
        {
            let past = opponent.pixel_x() - self.pixel_x();
            if let Some(guards) =
                guards_past(past, opponent.faces_right, world.buttons.held, CRUSHER_NEAR)
            {
                return guards;
            }
        }
        let projectile = world.projectiles.of(opponent.player);
        let near = projectile.is_some_and(|p| {
            let away = p.pixel_x() - self.pixel_x();
            // In *Champion Edition* the ones that go away have to be nearer (`0x39F60` there).
            let leaves = world.program.is_champion() && p.faces_right == (away >= 0);
            away.abs() <= if leaves { 0x70 } else { 0xE0 }
        });
        (near || opponent.attacking && world.distance <= 0xE0)
            && mirror(world.buttons.held, self.faces_right) & input::RIGHT != 0
    }

    fn advance_guard(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        crouching: bool,
        ending: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let looks = !ending && (!crouching || program.is_champion());
        if looks && self.celebrate(world)? {
            return Ok(());
        } else if looks && self.opponent_at_right != self.faces_right {
            return self.turn(world, opponent);
        }
        self.advance_pose(program)?;
        if ending && self.animation_ended() {
            return if crouching {
                self.stay_down(world, opponent)
            } else {
                self.start_standing(world, opponent)
            };
        }
        let guards = self.should_guard(world, opponent);
        if (guards, world.down()) != (!ending, crouching) || (!crouching && !ending) {
            self.state = State::Guard { crouching: world.down(), ending: !guards };
            let action = match (world.down(), guards) {
                (false, true) => (crouching || ending).then_some(Action::Guard),
                (false, false) => Some(Action::GuardEnd),
                (true, true) => Some(Action::GuardLow),
                (true, false) => Some(Action::GuardLowEnd),
            };
            if let Some(action) = action {
                self.continue_as(program, action)?;
            }
        }
        let attacks = if world.down() {
            self.attack_crouching(world, opponent)?
        } else {
            self.attack_standing(world, opponent)?
        };
        if !attacks && world.up() && !self.covered { self.jump(world) } else { Ok(()) }
    }

    /// Prepares a jump (`0x2D008`).
    pub(super) fn jump(&mut self, world: &World) -> Result<(), DataError> {
        self.read_direction(world.buttons.held);
        self.jump_to(world)
    }

    /// The same, once the direction is known.
    pub(super) fn jump_to(&mut self, world: &World) -> Result<(), DataError> {
        self.state = State::Jump(JumpPhase::Start);
        let variant = self.relative_direction();
        let entry = 32 * u32::from(self.character.index) + 8 * u32::from(variant);
        let value = |at| {
            word(world.program, world.program.at(JUMP_TABLE) + entry + at).map(|word| word as i16)
        };
        self.velocity = (self.mirrored(value(0)?), value(4)?);
        self.deceleration = (self.mirrored(value(2)?), value(6)?);
        self.show(world.program, Action::Jump, variant)
    }

    /// Whether there is no floor under them: something of a bonus stage held them, and does not do it
    /// any more (`0x2CD74`).
    pub(super) fn loses_floor(&mut self) -> bool {
        self.held_before &= self.held;
        if self.held_before {
            return false;
        }
        let falls = self.pixel_y() > Self::GROUND;
        if !falls {
            self.set_pixel_y(Self::GROUND);
        }
        falls
    }

    /// Falls from where they are (`0x2CF2E`).
    pub(super) fn drop_down(&mut self, world: &World) -> Result<(), DataError> {
        self.state = State::Jump(JumpPhase::Air);
        self.airborne = true;
        self.velocity = (0, 0);
        self.deceleration = (0, FALL_GRAVITY);
        self.show(world.program, Action::Drop, 0)
    }

    fn advance_jump(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: JumpPhase,
    ) -> Result<(), DataError> {
        match phase {
            JumpPhase::Start => {
                self.advance_pose(world.program)?;
                if self.pose_mark() == 0 {
                    self.state = State::Jump(JumpPhase::Air);
                    self.airborne = true;
                    self.held_before = false;
                }
                Ok(())
            }
            JumpPhase::Air => {
                if self.attack_in_air(world, opponent)? {
                    if matches!(self.state, State::Attack { .. }) {
                        // A throw, which starts now.
                        if self.hitstop > 0 {
                            self.hitstop -= 1;
                            return Ok(());
                        }
                        if self.character.style.is_boss() {
                            return Ok(());
                        }
                        self.move_in_air();
                        return self.advance_pose(world.program);
                    }
                    self.state = State::Jump(JumpPhase::Attack);
                    self.attacking = true;
                    if world.program.is_super() {
                        self.cancel_timer = 5;
                    }
                    self.fly_unless_frozen(world, opponent)
                } else {
                    self.fly(world, opponent)
                }
            }
            JumpPhase::Wall(left) => self.leave_wall(world, left),
            JumpPhase::Attack => self.fly_unless_frozen(world, opponent),
            JumpPhase::Landing(left) => self.land(world, opponent, left),
        }
    }

    /// Touches the ground after a move in the air (`0x2AE06`).
    pub(super) fn land_on_feet(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.cpu.plays {
            return self.resume_landing(world, opponent);
        }
        self.attacking = false;
        self.airborne = false;
        self.say(world, orders::LAND);
        self.state = State::Jump(JumpPhase::Landing(7));
        if self.start_waited(world, opponent)? {
            return Ok(());
        }
        self.show(world.program, Action::Land, 0)?;
        self.land(world, opponent, 7)
    }

    /// Back on the ground (`0x2B10E`).
    pub(super) fn land(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        left: u8,
    ) -> Result<(), DataError> {
        if self.celebrate(world)? {
            Ok(())
        } else if self.opponent_at_right != self.faces_right {
            self.turn(world, opponent)
        } else if world.down() {
            self.crouch(world, opponent)
        } else if self.act_standing(world, opponent)? {
            Ok(())
        } else if left == 1 {
            self.start_standing(world, opponent)
        } else {
            self.state = State::Jump(JumpPhase::Landing(left - 1));
            Ok(())
        }
    }

    fn fly_unless_frozen(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.hitstop > 0 {
            self.hitstop -= 1;
            return Ok(());
        }
        if world.program.is_super() {
            self.cancel_timer = self.cancel_timer.saturating_sub(1);
        }
        self.fly(world, opponent)
    }

    fn fly(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        self.move_in_air();
        if self.velocity.1 < 0 && self.touches_ground() {
            self.state = State::Jump(JumpPhase::Landing(7));
            self.airborne = false;
            self.attacking = false;
            self.say(world, orders::LAND);
            self.show(world.program, Action::Land, 0)?;
            if world.program.is_super() && self.celebrate(world)? {
                return Ok(());
            }
            // *Champion Edition* does not wait to look at the opponent (`0x3828C` there).
            return if world.program.is_champion() && self.opponent_at_right != self.faces_right {
                self.turn(world, opponent)
            } else {
                Ok(())
            };
        }
        self.advance_pose(world.program)?;
        let jumps_on_wall = match self.character.style {
            Style::ChunLi => true,
            Style::Vega => world.program.is_champion(),
            _ => false,
        };
        if jumps_on_wall { self.jump_on_wall(world) } else { Ok(()) }
    }

    pub(super) fn move_in_air(&mut self) {
        self.velocity.0 = self.velocity.0.wrapping_sub(self.deceleration.0);
        self.velocity.1 = self.velocity.1.wrapping_sub(self.deceleration.1);
        self.keep_moving();
    }

    /// Moves at the same speed (`0x27F4`).
    pub(super) fn keep_moving(&mut self) {
        self.x += i32::from(self.velocity.0) << 8;
        self.y += i32::from(self.velocity.1) << 8;
    }

    /// Stops a fall at the ground. Only the whole part of the height is corrected.
    pub(super) fn touches_ground(&mut self) -> bool {
        if self.held {
            self.held_before = true;
            return true;
        }
        let touches = self.pixel_y() < Self::GROUND;
        if touches {
            self.set_pixel_y(Self::GROUND);
        }
        touches
    }

    pub(super) fn set_pixel_x(&mut self, x: i16) {
        self.x = i32::from(x) << 16 | (self.x & 0xFFFF);
    }

    pub(super) fn set_pixel_y(&mut self, y: i16) {
        self.y = i32::from(y) << 16 | (self.y & 0xFFFF);
    }

    /// Bit 0 is right. Bit 1 means that the stick is centered, and then bit 0 stays as it was.
    fn read_direction(&mut self, held: u16) {
        self.direction = if held & input::RIGHT != 0 {
            1
        } else if held & input::LEFT != 0 {
            0
        } else {
            self.direction | 2
        };
    }

    /// The direction as variant of an animation: 0 forward, 1 back, 2 and 3 none.
    pub(super) fn relative_direction(&self) -> u8 {
        self.direction ^ u8::from(self.faces_right)
    }

    pub(super) fn show(
        &mut self,
        program: &Program,
        action: Action,
        variant: u8,
    ) -> Result<(), DataError> {
        self.show_entry(program, 2 * action as u16, variant).map(drop)
    }

    pub(super) fn show_guile(
        &mut self,
        program: &Program,
        action: GuileAction,
        variant: u8,
    ) -> Result<(), DataError> {
        self.show_entry(program, 2 * action as u16, variant).map(drop)
    }

    /// The variants of the action at an offset of the table.
    fn actions(&self, program: &Program, offset: u16) -> Result<u32, DataError> {
        let (table, offset) = (self.character.actions, offset.into());
        program.list(table, offset).ok_or(DataError { address: program.at(table) + offset })
    }

    /// The poses of a variant of an action, by its place in the table.
    pub(crate) fn poses(
        &self,
        program: &Program,
        action: u16,
        variant: u8,
    ) -> Result<alloc::vec::Vec<Pose>, DataError> {
        let list = self.actions(program, 2 * action)?;
        let first = word(program, list + 2 * u32::from(variant))?;
        Ok(Animation::read(program, list + u32::from(first))?.poses)
    }

    /// Shows the action at an offset of the table. Returns the offset of the pose from the list of
    /// the action.
    pub(crate) fn show_entry(
        &mut self,
        program: &Program,
        offset: u16,
        variant: u8,
    ) -> Result<u16, DataError> {
        let list = self.actions(program, offset)?;
        let first = word(program, list + 2 * u32::from(variant))?;
        self.pose = Pose::read(program, list + u32::from(first))?;
        self.timer = self.pose.duration;
        Ok(first)
    }

    /// Shows a variant of an action from a pose that is not the first one.
    pub(super) fn show_entry_from(
        &mut self,
        program: &Program,
        action: u16,
        variant: u8,
        offset: u32,
    ) -> Result<(), DataError> {
        let list = self.actions(program, action)?;
        let first = word(program, list + 2 * u32::from(variant))?;
        self.show_at(program, list + u32::from(first) + offset)
    }

    /// Shows a pose by its address.
    pub(crate) fn show_at(&mut self, program: &Program, address: u32) -> Result<(), DataError> {
        self.pose = Pose::read(program, address)?;
        self.timer = self.pose.duration;
        Ok(())
    }

    /// Changes to the matching pose of another animation, without starting its time again.
    pub(super) fn continue_as(
        &mut self,
        program: &Program,
        action: Action,
    ) -> Result<(), DataError> {
        let timer = self.timer;
        self.show(program, action, self.pose_mark())?;
        self.timer = timer;
        Ok(())
    }

    pub(crate) fn advance_pose(&mut self, program: &Program) -> Result<(), DataError> {
        self.timer = self.timer.wrapping_sub(1);
        if self.timer == 0 {
            self.pose = Pose::read(program, self.pose.next(program)?)?;
            self.timer = self.pose.duration;
        }
        Ok(())
    }

    /// The low byte of the flags, whose meaning depends on the animation.
    pub(super) fn pose_mark(&self) -> u8 {
        self.pose.flags as u8
    }

    pub(crate) fn animation_ended(&self) -> bool {
        self.pose.flags & 0x8000 != 0
    }
}

/// Once the crusher of Bison has gone past (`0x39EFC` in *Champion Edition*), the player guards holding where he goes,
/// and only while he is near. `past` is how far he is to the right.
fn guards_past(past: i16, to_right: bool, held: u16, reach: i16) -> Option<bool> {
    let (past, ahead, least) =
        if to_right { (past, input::RIGHT, 0) } else { (-past, input::LEFT, 1) };
    (past >= least).then_some(past < reach && held & ahead != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crusher_that_has_gone_past_is_guarded_the_other_way() {
        // Coming, it is as with the rest.
        assert_eq!(guards_past(-20, true, input::LEFT, CRUSHER_NEAR), None);
        assert_eq!(guards_past(0, false, input::RIGHT, CRUSHER_NEAR), None);
        for (past, to_right, ahead, back) in
            [(20, true, input::RIGHT, input::LEFT), (-20, false, input::LEFT, input::RIGHT)]
        {
            assert_eq!(guards_past(past, to_right, ahead, CRUSHER_NEAR), Some(true));
            assert_eq!(guards_past(past, to_right, back, CRUSHER_NEAR), Some(false));
            assert_eq!(guards_past(6 * past, to_right, ahead, CRUSHER_NEAR), Some(false));
        }
    }
}

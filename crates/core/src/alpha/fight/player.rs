//! A player: what they are doing, and how they move.

use super::glow::{Glow, Whose, glows};
use super::{
    Edge, FLOOR, Random, Stick, View,
    blows::{Blow, Buttons, Side, Steps},
    computer::{self, Computer, Whole},
    effects::{self, Effect},
    end::End,
    hits::{Guard, HEALTH, Stun},
    hold::{From, Hold, Link},
    hurt::{self, Harm, Hurt, Roll},
    knife::{CODY, Hand},
    motion::Progress,
    own::{self, InAir, Own},
    round::Ending,
    script::{Place, Scene},
    shot::{Feared, Shots},
    special::{SLOTS, Special},
};
use crate::{
    DataError,
    alpha::{
        character::{Area, Boxes, Character, Frame, List, Motion, Style, Way, byte},
        secret::Secret,
        signs::Call,
        sound::{Said, common},
    },
    rom::Memory,
};
use alloc::{boxed::Box, vec::Vec};

/// What a player is doing (`$6` and `$7`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Action {
    /// Standing still. It starts in the next step.
    #[default]
    Start,
    /// Standing still.
    Stand,
    /// Crouched and still.
    Crouch,
    /// Going down. It starts in the next step.
    StartGoDown,
    /// Going down.
    GoDown,
    /// Going up. It starts in the next step.
    StartGoUp,
    /// Going up.
    GoUp,
    /// Walking.
    Walk,
    /// Jumping.
    Jump(Jump),
    /// Turning around, crouched or not.
    Turn {
        /// Whether they are crouched.
        is_low: bool,
    },
    /// Punching or kicking on the floor.
    Attack {
        /// With what.
        blow: Blow,
        /// Zero if it starts in the next step.
        part: u8,
        /// If it is not as those of the others.
        own: Option<&'static Own>,
    },
    /// *Cody* with style V avoids a blow instead of guarding.
    Dodge {
        /// Whether they are crouched.
        is_low: bool,
        /// It has started. If not, it does in the next step.
        is_going: bool,
    },
    /// Waiting for the blow of the other one, crouched or not.
    Guard {
        /// Whether they are crouched.
        is_low: bool,
        /// There is nothing to wait for any more.
        is_over: bool,
    },
    /// Hit by the other one, or after guarding.
    Hurt(Hurt),
    /// Holding the other one, or trying to.
    Throw {
        /// With two kicks, and not with punches.
        is_kick: bool,
        /// How they were.
        from: From,
        /// How much they have done.
        part: u8,
    },
    /// A move that needs a motion or some buttons at once.
    Special {
        /// Which one.
        special: Special,
        /// How much they have done.
        part: u8,
    },
    /// Held by the other one.
    Held {
        /// It has started. If not, it does in the next step.
        is_ready: bool,
    },
    /// Glad because they have won the round, or ashamed.
    End(End),
    /// Coming in before the first round.
    Intro {
        /// How much they have done.
        part: u8,
    },
}

/// The parts of a jump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jump {
    /// Still on the floor.
    Ready,
    /// In the air.
    Air,
    /// On the floor again.
    Land,
    /// In the air, after a punch or a kick.
    Attack,
    /// In the air, waiting for the blow of the other one.
    Guard,
    /// Against the edge of the view, to jump from it.
    Wall,
    /// Falling no more, after a blow (`0x286B4`).
    Recover,
}

impl Action {
    /// A blow that starts in the next step.
    pub(super) fn start_attack(blow: Blow) -> Self {
        Self::Attack { blow, part: 0, own: None }
    }

    /// The number that the original has for that of the action (`$5`).
    pub fn state(self) -> u8 {
        match self {
            Self::Hurt(Hurt::Roll(_)) => 0x10,
            Self::Hurt(Hurt::Dead) => 0xC,
            Self::Hurt(_) => 2,
            Self::Throw { .. } => 4,
            Self::Held { .. } => 6,
            Self::Intro { .. } => 0xE,
            Self::End(End { has_won, .. }) => {
                if has_won {
                    8
                } else {
                    0xA
                }
            }
            _ => 0,
        }
    }

    /// The numbers that the original has for it, which depend on the character at the end of a round.
    pub fn numbers(self, character: u8) -> [u8; 2] {
        match self {
            Self::End(end) => end.numbers(character),
            Self::Intro { part } => super::intro::numbers(character, part),
            Self::Start => [0, 0],
            Self::Stand => [0, 2],
            Self::Crouch => [0, 4],
            Self::StartGoDown => [2, 0],
            Self::GoDown => [2, 2],
            Self::StartGoUp => [2, 4],
            Self::GoUp => [2, 6],
            Self::Walk => [4, 2],
            Self::Jump(Jump::Ready) => [6, 0],
            Self::Jump(Jump::Air) => [6, 2],
            Self::Jump(Jump::Land) => [6, 4],
            Self::Jump(Jump::Attack) => [6, 6],
            Self::Jump(Jump::Guard) => [6, 8],
            Self::Jump(Jump::Wall) => [6, 0xA],
            Self::Jump(Jump::Recover) => [6, 0x10],
            Self::Hurt(Hurt::Start) => [0, 0],
            Self::Hurt(Hurt::Stop) => [0, 2],
            Self::Hurt(Hurt::StopGuarding) => [0, 4],
            Self::Hurt(Hurt::End(_, part)) => [2, part],
            Self::Hurt(Hurt::Recover) => [4, 0],
            Self::Hurt(Hurt::Dead) => [0, 0],
            Self::Hurt(Hurt::Roll(part)) => [part as u8, 0],
            Self::Turn { is_low: false } => [8, 0],
            Self::Turn { is_low: true } => [8, 2],
            Self::Attack { part, .. } => [0xA, part],
            Self::Guard { is_low, is_over } => {
                [0xC, if is_low { 4 } else { 0 } + if is_over { 2 } else { 0 }]
            }
            Self::Throw { part, .. } => [0, part],
            Self::Special { special, part } => [if special.is_super { 0x10 } else { 0xE }, part],
            Self::Held { is_ready } => [0, if is_ready { 2 } else { 0 }],
            Self::Dodge { is_going, .. } => [0xC, if is_going { 0xC } else { 0xA }],
        }
    }
}

/// For how long nobody can hold them after they jump, come to the floor or are hit.
pub(super) const SAFE_FROM_HOLDS: u8 = 5;

/// The animations of the first list that are used here.
pub(super) mod animations {
    pub const STAND: u8 = 0;
    pub const CROUCH: u8 = 1;
    pub const FORWARD: u8 = 2;
    pub const BACK: u8 = 3;
    /// Each of these comes with others after it, and the mark of the last frame says which one to use.
    pub const GO_UP: u8 = 4;
    pub const GO_DOWN: u8 = 7;
    pub const TURN: u8 = 0xA;
    pub const TURN_LOW: u8 = 0xD;
    pub const READY: u8 = 0x10;
    pub const LAND: u8 = 0x11;
    pub const JUMP: u8 = 0x12;
    pub const JUMP_FORWARD: u8 = 0x13;
    pub const JUMP_BACK: u8 = 0x14;
    /// Against the edge of the view. *M. Bison* has something else there: how he starts to stand.
    pub const WALL: u8 = 0x30;
    pub const GUARD: u8 = 0x15;
    pub const GUARD_FROM_LOW: u8 = 0x16;
    pub const STOP_GUARD: u8 = 0x17;
    pub const GUARD_LOW: u8 = 0x18;
    pub const GUARD_LOW_FROM_HIGH: u8 = 0x19;
    pub const STOP_GUARD_LOW: u8 = 0x1A;
    pub const GUARD_IN_AIR: u8 = 0x1C;
}

/// What everybody has of it at first.
const METER: u8 = 0x90;
/// The stick down, in what is held.
const DOWN: u16 = 4;
const HONDA: u8 = 24;
const GUY: u8 = 7;
const BIRDIE: u8 = 8;
const MIKA: u8 = 26;
/// He has a number for each of his two ways to fight.
const GEN: [u8; 2] = [17, 19];
const ROSE: u8 = 9;
/// *M. Bison*, who floats.
const BISON: u8 = 10;
/// Who can jump from the edges: *Chun-Li*, *Guy* and *Vega* (`0x2B6AC`).
const CLIMBERS: [u8; 3] = [4, 7, 28];

/// How far he goes on with a blow that follows another one.
const GUY_STEP: i16 = 0x18;
/// The punches that have followed each other, one bit for each strength (`$1D0`).
const GUY_CHAIN: usize = 0;
const WHOLE_CHAIN: u8 = 7;
const STRONG_PUNCH: Blow = Blow { is_low: false, is_kick: false, strength: 2 };

/// Where a player is in an animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animation {
    /// What is seen.
    pub frame: Frame,
    /// Steps left of it.
    pub steps: u8,
    /// `$33`: the flags of the frame, or all of them when the animation has ended.
    flags: u8,
    /// What is left to step with this frame, for those who do it once.
    stride: i8,
    /// What the frame has to do when it starts to be seen has not been done.
    is_new: bool,
}

impl Animation {
    pub(super) fn new(frame: Frame) -> Self {
        let Frame { steps, flags, stride, .. } = frame;
        Self { frame, steps, flags, stride, is_new: true }
    }

    /// The animation goes to another place after this frame, or ends.
    pub(super) fn has_flags(&self) -> bool {
        self.flags != 0
    }

    /// Whether it ends, or starts again, with this frame.
    pub fn is_over(&self) -> bool {
        self.flags & 0x80 != 0
    }

    /// The same, for a projectile (`0x33210`), or for who is moved by somebody else (`0x2A8CA`).
    pub(super) fn step_as_shot(&mut self, program: &Memory) -> Result<(), DataError> {
        self.steps = self.steps.wrapping_sub(1);
        if self.steps == 0 {
            match self.frame.next(program)? {
                Some(address) => *self = Self::new(Frame::read(program, address)?),
                None => self.flags = 0xFF,
            }
        }
        Ok(())
    }

    /// Goes on for a step (`0x2A7EA`).
    pub(super) fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        self.steps = self.steps.wrapping_sub(1);
        if self.steps == 0 {
            match self.frame.next(program)? {
                Some(address) => *self = Self::new(Frame::read(program, address)?),
                None => self.flags = 0xFF,
            }
        } else if self.steps == 1 && self.frame.flags & 0x40 != 0 {
            self.flags = 0xFF;
        }
        Ok(())
    }
}

/// What somebody needs to remember while they do a special move.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Doing {
    /// Another move cannot stop it (`$CE`).
    pub(super) is_bound: bool,
    /// It started with style V active (`$3E`).
    pub(super) is_free: bool,
    /// Who presses back guards, wherever they are (`$216`).
    pub(super) is_threat: bool,
    /// Who guards it has to be crouched, and only the computer knows (`$ED`).
    pub(super) is_low_blow: bool,
    /// It has followed another blow (`$257`).
    pub(super) follows: bool,
    /// It has followed another one, so that the computer does not see it (`$247`).
    pub(super) is_chained: bool,
    /// Nobody else moves (`$AB`).
    pub(super) is_freezing: bool,
    /// What their blow takes, if it is not zero (`$CC`).
    pub(super) damage: u8,
    /// How much more a blow takes from them (`$294`).
    pub(super) weakness: u8,
    /// How many times they still have to do something (`$1FE`).
    pub(super) times: u8,
    /// To where they go, when it is not to where they look (`$3C`).
    pub(super) to_right: bool,
    /// It is not the first one of two ways to do it, such as with kicks (`$81`).
    pub(super) is_other_way: bool,
    /// It started without a punch.
    pub(super) is_kick: bool,
    /// Cannot hit now, and for how many steps in some of the moves (`$A8`).
    pub(super) misses: u8,
    /// It hits frames that nothing else can hit (`$DD`).
    pub(super) hits_all: bool,
    /// He bounces, and sends the other one back from an edge although they are in the air (`$2D9`).
    pub(super) is_bouncing: bool,
    /// Numbers that only one of the moves knows (from `$1F0`).
    pub(super) more: [i16; 6],
    /// How far the wire of *Rolento* has gone (`$1E4`), and how he moves who he has in it (from `$1D4`).
    pub(super) reaches: i32,
    pub(super) pulls: Motion,
    /// The ropes that *R. Mika* has called.
    pub(super) rope: Option<super::moves::Rope>,
}

/// How long style V is still active, so that their shadow does what they do, some steps after them (from `$B9`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Shadows {
    /// What is left of the meter for it, and the steps until it is less.
    pub(super) left: u8,
    every: u8,
    /// How many steps there are in all.
    pub(super) steps: u16,
}

impl Shadows {
    const EVERY: u8 = 3;
    /// With all of the meter it lasts less than it says.
    const MOST: u8 = 0x90;
    const LONGEST: (u8, u16) = (0x9A, 0x1CE);

    pub(super) fn new(meter: u8) -> Self {
        let (left, steps) = if meter == Self::MOST {
            Self::LONGEST
        } else {
            (meter, u16::from(meter) * u16::from(Self::EVERY))
        };
        Self { left, every: Self::EVERY, steps }
    }

    /// Goes on for a step. Says what is left, if there is something.
    fn step(self) -> Option<Self> {
        let Self { left, every, steps } = self;
        let steps = steps.wrapping_sub(1);
        if every > 1 {
            return Some(Self { left, every: every - 1, steps });
        }
        (left > 1).then_some(Self { left: left - 1, every: Self::EVERY, steps })
    }
}

impl Doing {
    /// What another move does not forget. It lasts until they stand or crouch again.
    pub(super) fn kept(self) -> Self {
        let Self { misses, hits_all, is_bouncing, is_threat, .. } = self;
        Self { misses, hits_all, is_bouncing, is_threat, ..Self::default() }
    }
}

/// What the touch of *Gen* does: it takes health from them little by little.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Curse {
    /// How many times it is still going to take it (`$284`), and how many steps are left for the next one (`$285`).
    times: u8,
    wait: u8,
    /// How many steps there are between them (`$28F`).
    every: u8,
    damage: u8,
    /// How the other one wins with it (`$286`).
    victory: u8,
}

impl Curse {
    const EVERY: u8 = 0x3C;

    /// It is faster if they already had it (`0x582CA`).
    pub(super) fn new(before: Option<Self>, [damage, victory]: [u8; 2]) -> Self {
        const SOONER: u8 = 0xA;
        const TIMES: u8 = 9;
        match before {
            Some(curse) => Self {
                every: curse.every.saturating_sub(SOONER).max(TIMES),
                damage,
                victory,
                ..curse
            },
            None => Self { times: TIMES, wait: Self::EVERY, every: Self::EVERY, damage, victory },
        }
    }

    /// Goes on for a step. Says whether it takes health now, and what is left of it. When nothing is, they are dizzy.
    fn step(mut self) -> (bool, Option<Self>) {
        /// The last time it ends before.
        const LAST: u8 = 0x18;
        self.wait -= 1;
        if self.wait != 0 {
            let is_over = self.times == 0 && self.every.saturating_sub(self.wait) >= LAST;
            return (false, (!is_over).then_some(self));
        }
        let left = self.times.checked_sub(1);
        (true, left.map(|times| Self { times, wait: self.every, ..self }))
    }
}

/// Steps left for some things that are not seen.
#[derive(Debug, Clone, Copy)]
#[expect(missing_docs, reason = "they are the fields of a player, where they are explained")]
pub struct Waits {
    pub guard: u8,
    pub longest_guard: u8,
    pub stun: u8,
    pub safe: u8,
    pub safe_from_holds: u8,
    pub jabs: u8,
    pub charge: u8,
    pub counts: [u8; 3],
    pub taunts: u8,
    pub stops_for: [u8; 2],
    /// The edge of the view where they are: 0, or 1 or 2 for the left and the right.
    pub edge: u8,
    /// The last hit was of a projectile.
    pub is_by_shot: bool,
}

/// A player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    /// Who they are, and with which style.
    pub character: Character,
    /// Place in the stage, with 16 bits of fraction.
    pub x: i32,
    /// Upwards, in the same way.
    pub y: i32,
    /// How they move in the air, or walk.
    pub motion: Motion,
    /// Where they look (`$B`).
    pub looks_right: bool,
    /// Where the other one is, so where they want to look (`$2C9`).
    pub wants_right: bool,
    /// What they are doing.
    pub action: Action,
    /// What is seen of it.
    pub animation: Animation,
    /// To where they walk or jump (`$3C`).
    pub way: Way,
    /// They are in the air (`$31`).
    pub is_in_air: bool,
    /// They were in the air when the step began (`$2D8`).
    pub was_in_air: bool,
    /// The edge of the view that stopped them in this step (`$AC`).
    pub edge: Option<Edge>,
    /// See [`Character::half_width`].
    pub half_width: i16,
    /// Style V is active.
    pub(super) shadows: Option<Shadows>,
    /// How many steps after them the shadow goes (`$2A6`).
    pub(super) shadow_wait: u8,
    /// How many steps there are between the images that go before it (`$2A8`).
    pub(super) images_wait: u8,
    /// Style V of the other one is active.
    pub(super) faces_shadows: bool,
    /// They have started a blow that can still hit (`$A9`).
    pub is_attacking: bool,
    /// How far the other one is, from their middle to where the other one starts (`$21C`).
    pub distance: i16,
    /// Negative when they have lost.
    pub health: i16,
    /// What they can spend in special moves (`$11E`).
    pub meter: u8,
    /// Steps left for which they do not move, as both of them do after a blow (`$5F`).
    pub stop: u8,
    /// Who has gone through the other one pushes them, and not the other way round (`$29D`).
    pub(super) stays: bool,
    /// How many blows they have taken in a row (`$5E`).
    pub combo: u8,
    /// The most that they have done in a round (`$115`).
    pub longest_combo: u8,
    /// How long one that has just ended was.
    pub(super) ended_combo: u8,
    /// Their points (`$110`), which only are for who plays against the computer.
    pub score: u32,
    /// Those that they had when the round started (`$13C`).
    pub score_before: u32,
    /// They were chosen with a kick, so they have other colors (`$128`).
    pub has_kick_colors: bool,
    /// How far from their place they are seen, because of a blow that still stops them (`$D4`).
    pub trembles: i16,
    /// Their colors.
    pub glow: Glow,
    /// They are seen with the colors after theirs, as when *M. Bison* comes down.
    pub flickers: bool,
    /// Nothing is seen of them (`$1`).
    pub is_unseen: bool,
    /// For how long they have just made the picture shake (`$123` of the game).
    pub(super) shakes: u8,
    /// They have just made the next picture all white.
    pub(super) whitens: bool,
    /// They hide the stage behind a color, for as long as they want (`$124`).
    pub covers: Option<u16>,
    /// How many of the steps with other colors are left, for a blow that is seen like that.
    pub(super) flashes: u8,
    /// Their guard has just broken (`$26E`), which hides the stage for a while.
    pub(super) breaks_guard: bool,
    /// What it could take before it was less (`$296`), and whether it is because of an answer that the bars have not seen
    /// (`$2C7`).
    pub(super) guard_before: u8,
    pub(super) has_paid: bool,
    /// They are crouched (`$2C8`).
    pub is_low: bool,
    /// How dizzy they are.
    pub stun: Stun,
    /// How much they can guard.
    pub guard: Guard,
    /// The last blow that they took.
    pub harm: Harm,
    /// The fight is in the stage of *Vega*, which has a cage that he climbs.
    pub has_cage: bool,
    /// The blow that they are doing has touched the other one (`$5B`).
    pub(super) has_hit: bool,
    /// It was guarded.
    pub(super) was_guarded: bool,
    /// What the signs have to say of this one and of the other one (`$114`), and that this one was the first to be hit, if
    /// nobody had been.
    pub calls: [Option<Call>; 2],
    /// What this step says of how well they play (`0x20674`), until somebody takes it.
    pub credit: u8,
    pub(super) can_be_first: bool,
    /// Steps left to follow it with another one (`$28E`).
    pub(super) links: u8,
    /// Weak punches of *Cody* that have followed each other (`$2AC`).
    pub(super) jabs: u8,
    /// What *Cody* has in his hand, whether he could take the knife (`$1E5`), and where it was when it stopped, if he has
    /// thrown it.
    pub hand: Hand,
    pub(super) is_near_knife: bool,
    pub(super) knife_at: [i32; 2],
    /// *Vega* has his mask (`$6B`), and has been hit in this step.
    pub has_mask: bool,
    pub(super) is_struck: bool,
    /// How many projectiles *Rose* has taken for her next one (`$1E0`).
    pub(super) charge: u8,
    /// How many doubles of *Rose* do what she did before (`$23C`).
    pub(super) doubles: u8,
    /// The column where he will appear, for *Dhalsim*, with its fraction.
    pub(super) goes_to: i32,
    /// They were touching the other one after the last step (`$298`).
    pub(super) touches: bool,
    /// He has done it since he was on the floor (`$1F6`).
    pub(super) has_teleported: bool,
    /// What some of them count, each one in their own way (`$1FD`).
    pub(super) counts: [u8; 3],
    /// What was not pressed before the last step (`$378`).
    pub(super) pressed: u16,
    /// The stick as it is: right, left, down and up.
    pub(super) raw: u16,
    /// The controls, where back is away from the other one (`$37C`).
    pub(super) held: u16,
    /// How far the motion of the roll of *Sodom* is (`$320`).
    pub(super) roll_motion: Progress,
    /// What they ask for is looked at, but they cannot do it yet.
    pub(super) is_waiting: bool,
    /// How far the motions of the special moves are (`$180`).
    pub(super) motions: [Progress; SLOTS],
    /// For how many steps the blow that has just started can be stopped by a special move, and by one that needs the
    /// meter (`$23E` and `$293`).
    pub(super) stops_for: [u8; 2],
    /// How many projectiles of theirs there are (`$238`).
    pub shots: u8,
    /// How many times they can still provoke the other one in this round (`$BC`).
    pub(super) taunts: u8,
    /// How many random numbers the things that have just started around them take, once both players have done
    /// their step.
    pub(super) made: Vec<Effect>,
    /// They have cried because they have been beaten.
    pub(super) has_cried: bool,
    /// What they have made sound.
    pub(in crate::alpha) said: Vec<Said>,
    /// How many times *Gen* has to change to his other character, when he can (`$283`).
    pub(super) stances: u8,
    /// The strength of the last blow that they started (`$82`).
    pub(super) last_strength: u8,
    /// It was a kick (`$81`).
    pub(super) last_is_kick: bool,
    /// What they are doing with the other one.
    pub(super) hold: Hold,
    /// About a special move.
    pub(super) doing: Doing,
    /// *Gen* has touched them.
    pub(super) curse: Option<Curse>,
    /// Steps for which they are still seen to burn because of it.
    pub(super) burns: u8,
    /// The first player or the second one, or the third in the fights that have one.
    pub(super) side: u8,
    /// Whether it is one of those (`$138`).
    pub(super) is_of_three: bool,
    /// Nobody counts their points, as two persons play together.
    pub(super) is_unscored: bool,
    /// The one that the original gives them, which is not the same with a friend (`$101`).
    pub(super) number: u8,
    /// How the second player is, if there are three and it is not them.
    pub(super) second: Option<computer::Threat>,
    /// Whether the computer has a meter that has to be full with them.
    pub(super) whole: Whole,
    /// It is the computer who plays (`$125`), also while it thinks.
    pub(super) is_alone: bool,
    /// The *M. Bison* of the computer is the last one of the game (`$15D`).
    pub has_last_bison: bool,
    /// Whose side they are on, which is their own unless they are the third one (`$59`).
    pub(super) team: u8,
    /// In those, the one that fights at their side (`$276`). They are only here while this one moves.
    pub(super) partner: Option<Box<Player>>,
    /// When there are three, whose blows the computer thinks that these are.
    pub(super) reaches_as: Option<Character>,
    /// How the round is.
    pub(super) ending: Ending,
    /// What is seen for a while after their last blow (`$12B`).
    pub(super) finish: Option<u8>,
    /// How they have won (`$B4`), as the bars say it, and whether they have just started to do what they do then.
    pub(in crate::alpha) victory: u8,
    pub(super) has_posed: bool,
    /// They are going to talk before the first round, the way in which they come in if they have something to settle, and
    /// whether they are already where they talk (`$159`, `$32B` and `$124`).
    pub(super) will_talk: bool,
    pub(super) meets: Option<u8>,
    pub(super) has_met: bool,
    /// They have done what they do at the end of the round.
    pub(super) is_done: bool,
    /// They have already been left without health in this round (`$2A4`).
    pub(super) was_beaten: bool,
    /// Somebody else of their side can still fight, so that the round goes on without them (`0x9ED0`).
    pub(super) has_company: bool,
    /// Those of their side are all already on the floor for good, or there is nobody else (`0x2AF7A`).
    pub(super) is_company_dead: bool,
    /// Style V has just ended because there is nothing left of the meter.
    pub(super) has_run_out: bool,
    /// *Balrog* leaves whoever he has hit with the same frame for longer.
    pub(super) staggers: bool,
    /// They have just won the round, for all those of their side.
    pub(super) has_decided: bool,
    /// They have already gone to the floor with the other one in the air (*Sodom*, `$3A`).
    pub(super) has_come_near: bool,
    /// The other one does not push them (`$DE`).
    pub(super) goes_through: bool,
    /// Seen upside down, while somebody holds them.
    pub is_upside_down: bool,
    /// How many blows they have avoided (`$27E`).
    pub(super) dodges: u8,
    /// The attack that hit them, for as long as it goes on (`$25A`).
    pub(super) last_hit: u8,
    /// The controls in the last steps, the newest first: the low byte is the stick, from where they looked.
    pub(super) inputs: [u16; 4],
    /// The edge that stopped them in the last step.
    pub(super) edge_before: Option<Edge>,
    /// In this step they are free to do what they want, or have come to the floor.
    pub(super) has_reset: bool,
    /// The last blow of either of them stopped another one (`0xFF2342`).
    pub(super) last_was_counter: bool,
    pub(super) has_landed: bool,
    /// How far the other one goes back, when an edge stops this one after a blow.
    pub(super) sent_back: i16,
    /// The other one has to go away, as this one has pushed while guarding.
    pub(super) pushes: bool,
    /// Steps left of going away for that (`$2C2`).
    pub(super) pushed: u8,
    /// How they play, if they have chosen it.
    pub(super) secret: Option<Secret>,
    /// As if a computer that plays this well did, for how much is taken with each blow (`$127`). The one of the computer is in itself.
    pub(super) level: u8,
    /// Who plays, if it is not a person.
    pub(super) computer: Option<Computer>,
}

impl Default for Player {
    /// Nobody in particular, at the start of the stage.
    fn default() -> Self {
        let frame = Frame {
            address: 0,
            steps: 1,
            stride: 0,
            mark: 0,
            flags: 0,
            sprite: 0,
            boxes: 0,
            attack: 0,
            action: 0,
            rise: 0,
            guard: 0,
        };
        Self {
            character: Character { index: 0, style: Style::A, is_bare: false },
            x: 0,
            y: FLOOR,
            motion: Motion::default(),
            looks_right: true,
            wants_right: true,
            action: Action::Start,
            animation: Animation::new(frame),
            way: Way::Unknown,
            stays: false,
            is_in_air: false,
            was_in_air: false,
            edge: None,
            half_width: 0,
            is_attacking: false,
            distance: 0,
            health: HEALTH,
            meter: METER,
            stop: 0,
            combo: 0,
            longest_combo: 0,
            ended_combo: 0,
            number: 0,
            second: None,
            whole: Whole::Last,
            is_alone: false,
            has_last_bison: true,
            is_of_three: false,
            is_unscored: false,
            level: PERSON_LEVEL,
            team: 0,
            partner: None,
            reaches_as: None,
            score: 0,
            score_before: 0,
            has_kick_colors: false,
            trembles: 0,
            glow: Glow::default(),
            flickers: false,
            is_unseen: false,
            shakes: 0,
            whitens: false,
            victory: 0,
            has_posed: false,
            will_talk: false,
            meets: None,
            has_met: false,
            covers: None,
            flashes: 0,
            breaks_guard: false,
            guard_before: 0,
            has_paid: false,
            is_low: false,
            stun: Stun { amount: 0, limit: 0x40, is_dizzy: false, wait: 0 },
            guard: Guard::new(0x40),
            harm: Harm::default(),
            has_hit: false,
            was_guarded: false,
            calls: [None; 2],
            credit: 0,
            has_cage: false,
            can_be_first: false,
            links: 0,
            jabs: 0,
            hand: Hand::Empty,
            has_mask: true,
            is_struck: false,
            is_near_knife: false,
            knife_at: [0; 2],
            charge: 0,
            doubles: 0,
            goes_to: 0,
            touches: false,
            has_teleported: false,
            counts: [0; 3],
            pressed: 0,
            last_strength: 0,
            last_is_kick: false,
            hold: Hold::default(),
            doing: Doing::default(),
            curse: None,
            burns: 0,
            shadows: None,
            shadow_wait: 0,
            images_wait: 0,
            faces_shadows: false,
            side: 0,
            ending: Ending::default(),
            is_done: false,
            was_beaten: false,
            has_company: false,
            is_company_dead: true,
            has_run_out: false,
            staggers: false,
            has_decided: false,
            finish: None,
            has_come_near: false,
            goes_through: false,
            is_upside_down: false,
            raw: 0,
            held: 0,
            roll_motion: Progress::default(),
            is_waiting: false,
            motions: [Progress::default(); SLOTS],
            stops_for: [0; 2],
            shots: 0,
            taunts: 0,
            stances: 0,
            said: Vec::new(),
            made: Vec::new(),
            has_cried: false,
            dodges: 0,
            last_hit: 0,
            inputs: [0; 4],
            edge_before: None,
            has_reset: false,
            last_was_counter: false,
            has_landed: false,
            sent_back: 0,
            pushes: false,
            pushed: 0,
            secret: None,
            computer: None,
        }
    }
}

/// The level of a person (`0x2035C`).
pub(super) const PERSON_LEVEL: u8 = 0x10;

impl Player {
    pub(super) fn new(
        program: &Memory,
        character: Character,
        x: i32,
        looks_right: bool,
    ) -> Result<Self, DataError> {
        let frame = character.first_frame(program, List::Common, animations::STAND)?;
        Ok(Self {
            character,
            x,
            looks_right,
            wants_right: looks_right,
            animation: Animation::new(frame),
            half_width: character.half_width(program)?,
            stun: Stun {
                amount: 0,
                limit: character.stun_limit(program)?,
                is_dizzy: false,
                wait: 0,
            },
            guard: Guard::new(character.guard_size(program)?),
            taunts: u8::from(character.style != Style::X),
            side: u8::from(!looks_right),
            number: u8::from(!looks_right),
            team: u8::from(!looks_right),
            ..Self::default()
        })
    }

    /// Whether they have chosen this way of playing.
    pub(super) fn is(&self, secret: Secret) -> bool {
        self.secret == Some(secret)
    }

    /// Before each round (`0x27BC2` and `0x2BE04`).
    pub(super) fn play_in(&mut self, secret: Secret) {
        self.secret = Some(secret);
        if secret == Secret::Classic {
            self.stun.limit /= 2;
            self.guard.size /= 2;
        }
    }

    /// Makes them stand still, or about to, with a frame that is already seen. It is for comparisons.
    pub fn resume(&mut self, is_standing: bool, frame: Frame, steps: u8) {
        self.action = if is_standing { Action::Stand } else { Action::Start };
        self.animation = Animation { steps, is_new: false, ..Animation::new(frame) };
    }

    /// The column where they are, without the fraction.
    pub fn side(&self) -> u8 {
        self.side
    }

    /// Some dust, so far ahead.
    pub(super) fn raise_dust(
        &mut self,
        program: &Memory,
        show: u8,
        ahead: i16,
        random: &mut Random,
    ) -> Result<(), DataError> {
        self.made.push(effects::dust(program, self, show, ahead, random)?);
        Ok(())
    }

    /// What *Sakura* raises while she slides: twice in one of every four steps (`0x4D444`).
    pub(super) fn raise_as_slides(&mut self, scene: &mut Scene<'_>) -> Result<(), DataError> {
        if self.animation.frame.mark == 0
            && scene.asked.view.steps.wrapping_add(self.number) & 3 == 0
        {
            for _ in 0..2 {
                self.raise_dust(scene.program, effects::DUST, 0, scene.random)?;
            }
        }
        Ok(())
    }

    /// They make something sound.
    pub(super) fn say(&mut self, sound: u16) {
        self.said.push(Said { sound, x: self.column(), side: self.side });
    }

    /// The sound of falling, landing or lying, which is not the same for the heavy ones.
    pub(super) fn say_on_floor(&mut self, sound: u16) {
        let is_beaten = self.is_beaten() && sound != common::LAND;
        let beaten = if is_beaten { common::BEATEN } else { 0 };
        self.say(sound + u16::from(self.character.is_heavy()) + beaten);
    }

    /// Something special starts.
    pub(super) fn shine(&mut self, program: &Memory) -> Result<(), DataError> {
        self.say(common::SHINE);
        self.made.extend(effects::shine(program, self)?);
        Ok(())
    }

    /// The other one does a super combo with them, and there are images of that.
    pub(in crate::alpha) fn is_followed(&self) -> bool {
        self.hold.leaves_trail
    }

    /// The images that some super combos leave behind them.
    pub(super) fn leave_trail(&mut self) {
        const AKUMA: u8 = 2;
        const GUY: u8 = 7;
        const ROSE: u8 = 9;
        const DAN: u8 = 0xC;
        const PARTNERS: [u8; 2] = [30, 31];
        let Action::Special { special, .. } = self.action else { return };
        let who = self.character.index;
        let has_none = special.id == super::looks::shadows(who)
            || [(ROSE, 0xC), (DAN, 8)].contains(&(who, special.id))
            || PARTNERS.contains(&who) && special.id == 0x26;
        if special.is_super && !has_none && self.doubles == 0 {
            let is_close = [(AKUMA, 0x16), (GUY, 0x14)].contains(&(who, special.id));
            self.made.extend(effects::trail(self, false, is_close));
            self.glow.kind = glows::LEAVES_TRAIL;
        }
    }

    /// The lights of a super combo.
    pub(super) fn flash(&mut self, program: &Memory) -> Result<(), DataError> {
        if let Action::Special { special, .. } = self.action {
            self.made.extend(effects::flash(program, self, special.id)?);
        }
        Ok(())
    }

    /// Which line of the floor they move with, if any (`$26`).
    pub fn line(&self) -> i16 {
        super::moves::vega::line(self)
    }

    /// All stops because of a super combo.
    pub(super) fn say_freeze(&mut self) {
        self.say(match self.character.style {
            Style::X => common::FREEZE - 1,
            Style::A => common::FREEZE,
            Style::V => common::FREEZE + 1,
        });
    }

    /// One of the voices that all of them have.
    pub(super) fn say_own(&mut self, program: &Memory, number: u16) -> Result<(), DataError> {
        self.say(self.character.own_voice(program, number)?);
        Ok(())
    }

    /// One of the sounds of their voice list.
    pub(super) fn say_voice(&mut self, program: &Memory, number: u8) -> Result<(), DataError> {
        if let Some(sound) = self.character.voice(program, number)? {
            self.say(sound);
        }
        Ok(())
    }

    /// What the frame has, when it has just started to be seen.
    pub(in crate::alpha) fn say_frame(&mut self, program: &Memory) -> Result<(), DataError> {
        if core::mem::take(&mut self.animation.is_new) {
            let [_, _, voice, _] = self.character.action(program, &self.animation.frame)?;
            if voice != 0 {
                self.say_voice(program, voice)?;
            }
        }
        Ok(())
    }

    /// Whether they are seen in front of the other one, if one of them holds the other one.
    pub(in crate::alpha) fn held_in_front(&self) -> Option<bool> {
        (self.hold.link == Link::IsHeld).then_some(self.hold.is_front)
    }

    /// Whether they hold somebody, or somebody holds them.
    pub(in crate::alpha) fn is_in_hold(&self) -> bool {
        self.hold.link != Link::None
    }

    /// The column where they are.
    pub fn column(&self) -> i16 {
        (self.x >> 16) as i16
    }

    /// How far up they are, without the fraction.
    pub fn row(&self) -> i16 {
        (self.y >> 16) as i16
    }

    /// The boxes of what they are doing.
    pub fn boxes(&self, program: &Memory) -> Result<Boxes, DataError> {
        self.character.boxes(program, &self.animation.frame)
    }

    /// Whether others push them as somebody in the air, which is also so in the step in which they land.
    pub(super) fn counts_as_in_air(&self) -> bool {
        self.is_in_air || self.was_in_air
    }

    /// Where the middle of a box is in the stage.
    pub fn center(&self, area: &Area) -> [i16; 2] {
        // The boxes are those of who looks to the left.
        let x = if self.looks_right { area.x.wrapping_neg() } else { area.x };
        [self.column().wrapping_add(x), self.row().wrapping_add(area.y)]
    }

    /// Takes the controls for the next step, as they are in the screen.
    pub(super) fn read(&mut self, controls: Controls) {
        // Nobody else can help the computer.
        let controls = if self.is_alone { Controls::default() } else { controls };
        let stick = controls.stick;
        self.inputs.rotate_right(1);
        self.raw = u16::from(stick.right)
            | u16::from(stick.left) << 1
            | u16::from(stick.down) << 2
            | u16::from(stick.up) << 3;
        self.held = u16::from(controls.buttons.0) << 8 | self.raw;
        self.inputs[0] = self.held;
    }

    /// Puts the controls of the last steps, the newest first. It is for comparisons, as the next ones.
    pub fn resume_inputs(&mut self, inputs: [u16; 4]) {
        self.inputs = inputs;
    }

    /// Puts what is left of some things.
    pub fn resume_waits(&mut self, waits: Waits) {
        self.guard.wait = waits.guard;
        self.guard.longest_wait = waits.longest_guard;
        self.stun.wait = waits.stun;
        self.harm.safe = waits.safe;
        self.harm.safe_from_holds = waits.safe_from_holds;
        self.jabs = waits.jabs;
        self.charge = waits.charge;
        self.counts = waits.counts;
        self.taunts = waits.taunts;
        self.stops_for = waits.stops_for;
        self.edge = match waits.edge {
            0 => None,
            1 => Some(Edge::Left),
            _ => Some(Edge::Right),
        };
        self.harm.is_by_shot = waits.is_by_shot;
    }

    /// What the last thing that they did has left in the place of the original where a blow of somebody with style V looks at
    /// whether there is dust (`$3A`). Each move leaves something else there, which is not done here. It is for comparisons.
    pub fn leave(&mut self, timer: u16) {
        if matches!(self.action, Action::Hurt(Hurt::Stop | Hurt::StopGuarding)) {
            self.harm.timer = timer;
        }
    }

    /// Goes on for a step (`0x27B3E`).
    pub(super) fn step(
        &mut self,
        program: &Memory,
        stick: Stick,
        other: &mut Self,
        view: &View,
        random: &mut Random,
        shots: &mut Shots,
    ) -> Result<(), DataError> {
        let times = self.curse.map(|curse| curse.times);
        self.act(program, stick, other, view, random, shots)?;
        let whose = Whose {
            character: self.character,
            has_kick_colors: self.has_kick_colors,
            is_second: self.side != 0,
            steps: view.pictures,
        };
        self.glow.paint(program, whose)?;
        /// Steps for which it is seen.
        const LONG: u8 = 0x11;
        // They burn each time that the touch of *Gen* hurts them, and it is seen in the next step (`0x915B0`).
        match (times, self.curse) {
            (Some(before), Some(curse)) if before != curse.times => {
                self.glow.kind = glows::BURNS;
                self.burns = LONG;
            }
            (Some(_), None) => self.glow.kind = glows::NONE,
            _ if self.burns != 0 => {
                self.burns -= 1;
                if self.burns == 0 {
                    self.glow.kind = glows::NONE;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn act(
        &mut self,
        program: &Memory,
        stick: Stick,
        other: &mut Self,
        view: &View,
        random: &mut Random,
        shots: &mut Shots,
    ) -> Result<(), DataError> {
        let feared = shots.feared(self.team);
        // The game does it again if there is another step with the same controls.
        let swap = |word: u16| word & !3 | word >> 1 & 1 | (word & 1) << 1;
        if self.looks_right || self.is_upside_down {
            self.inputs[0] = swap(self.inputs[0]);
        }
        if self.wants_right {
            self.held = swap(self.held);
        }
        let [now, before, ..] = self.inputs;
        self.pressed = now & !before;
        let is = |bit: u16| now & bit != 0;
        let [back, forward, down, is_up] = [is(1), is(2), is(4), is(8)];
        let up = is_up && !self.ending.is_near();
        let buttons = Buttons((self.pressed >> 8) as u8);
        let is_away = if self.wants_right { stick.left } else { stick.right };
        let ask = |other| {
            let threat = Threat { is_away, feared, other };
            Asked { stick, forward, back, down, up, is_up, buttons, view: *view, threat }
        };
        self.edge_before = self.edge;
        self.was_in_air = self.is_in_air;
        [self.has_reset, self.has_landed] = [false; 2];
        self.faces_shadows = other.shadows.is_some();
        if self.is_alone {
            self.defend(program, other, shots, random)?;
        } else if !self.waits_to_come() {
            self.look_for_specials(program, other, random)?;
            if self.asks_to_roll(program, random)? {
                self.action = Action::Hurt(Hurt::Roll(Roll::Falling));
            }
        }
        self.suffer_curse(other);
        self.pass_time(program, other.is_beaten(), random)?;
        if self.stop == 0 && self.action.state() == 0 && self.can_think() {
            self.think(program, other, shots, random)?;
        }
        // It crouches when what it does is so.
        let down = down
            || self.is_alone
                && matches!(
                    self.action,
                    Action::StartGoDown
                        | Action::GoDown
                        | Action::Crouch
                        | Action::Turn { is_low: true }
                );
        let ask = |other| Asked { down, ..ask(other) };
        match self.action {
            Action::Throw { .. } => {
                // The other one is going to change.
                let before = other.clone();
                self.go_on_holding_other(program, ask(&before), other, random, shots, *view)?;
                if self.hold.link == Link::None {
                    self.stay_inside(view);
                }
                return Ok(());
            }
            Action::Held { is_ready } => {
                self.be_held(program, ask(other), random, is_ready)?;
                self.keep_both_inside(other, view);
                return Ok(());
            }
            _ => {}
        }
        if self.stop != 0 && !matches!(self.action, Action::Hurt(_)) {
            self.stop -= 1;
            self.move_while_still(program)?;
            super::moves::go_on_after_hit(self, program)?;
            self.stay_inside(view);
            return Ok(());
        }
        if self.ends_chain() {
            if self.input().held_by_look & DOWN != 0 {
                self.action = Action::Special { special: super::moves::CHAIN_HOLD, part: 0 };
            } else {
                self.kick_after_chain(program)?;
                self.stay_inside(view);
                return Ok(());
            }
        }
        if let Action::Special { special, part } = self.action {
            let before = other.clone();
            let asked = ask(&before);
            self.do_special(
                Scene { program, asked, other, random, shots, place: Place::Held, view: *view },
                special,
                part,
            )?;
            self.stay_inside(view);
            return Ok(());
        }
        if self.can_end_round() {
            let is_low = match self.action {
                Action::Start => false,
                Action::Crouch => true,
                _ => self.is_low,
            };
            if self.end_round(program, other)? {
                self.is_low = is_low;
                self.stay_inside(view);
                return Ok(());
            }
        }
        if let Action::End(end) = self.action {
            return self.go_on_ending(program, end, other, random, view);
        }
        let asked = ask(other);
        if self.act_alone(program, asked, random)? {
            self.stay_inside(view);
            return Ok(());
        }
        if let Action::Special { special, part } = self.action {
            let before = other.clone();
            let asked = Asked { threat: Threat { other: &before, ..asked.threat }, ..asked };
            let view = *view;
            let scene = Scene { program, asked, other, random, shots, place: Place::Held, view };
            self.do_special(scene, special, part)?;
            self.stay_inside(&view);
            return Ok(());
        }
        if let Action::Intro { part } = self.action {
            let before = other.clone();
            let asked = Asked { threat: Threat { other: &before, ..asked.threat }, ..asked };
            let view = *view;
            let scene = Scene { program, asked, other, random, shots, place: Place::Held, view };
            return self.come_in(scene, part);
        }
        match self.action {
            Action::Start => {
                // *M. Bison* comes down from floating.
                let is_bison = self.character.index == BISON;
                self.show(program, if is_bison { animations::WALL } else { animations::STAND })?;
                self.action = Action::Stand;
                if self.is_waiting {
                    self.animation.step(program)?;
                } else {
                    self.stand(program, asked)?;
                }
            }
            // The round has not started (`$10E`).
            Action::Stand if self.is_waiting => self.animation.step(program)?,
            Action::Stand => self.stand(program, asked)?,
            Action::Crouch => self.crouch(program, asked)?,
            Action::StartGoDown => {
                self.action = Action::GoDown;
                self.go_down(program, asked)?;
            }
            Action::GoDown => self.go_down(program, asked)?,
            Action::StartGoUp => {
                self.action = Action::GoUp;
                self.go_up(program, asked)?;
            }
            Action::GoUp => self.go_up(program, asked)?,
            Action::Walk => self.walk(program, asked)?,
            Action::Jump(jump) => self.jump(program, asked, jump, stick)?,
            Action::Turn { is_low } => self.turn(program, asked, is_low)?,
            Action::Attack { blow, part, own } => {
                self.attack(program, asked, blow, part, own)?;
                if own.is_some_and(|own| own.raises_dust(part)) && asked.view.pictures & 3 == 0 {
                    self.raise_dust(program, effects::DUST, 0, random)?;
                }
            }
            Action::Guard { is_low, is_over: false } => self.guard(program, asked, is_low)?,
            Action::Dodge { is_going, .. } => self.dodge(program, asked, random, is_going)?,
            Action::Guard { is_low, is_over: true } => self.stop_guard(program, asked, is_low)?,
            Action::Hurt(hurt) => self.suffer(program, asked, random, hurt)?,
            Action::Special { .. }
            | Action::Throw { .. }
            | Action::Held { .. }
            | Action::Intro { .. }
            | Action::End(_) => {}
        }
        self.stay_inside(view);
        Ok(())
    }

    /// The computer decides what to do next. Not while *Sodom* and *Dhalsim* do the move that they fall with (`0x28002`).
    pub(super) fn can_think(&self) -> bool {
        const SODOM: u8 = 6;
        const DHALSIM: u8 = 15;
        const FALLS: Special = Special { id: 0xC, is_super: false };
        !self.ending.is_near()
            && !self.is_waiting
            && !(matches!(self.character.index, SODOM | DHALSIM)
                && matches!(self.action, Action::Special { special: FALLS, .. }))
    }

    /// Whether what they do at the end of the round can stop what they are doing now.
    fn can_end_round(&self) -> bool {
        matches!(
            self.action,
            Action::Start
                | Action::Stand
                | Action::Crouch
                | Action::StartGoDown
                | Action::GoDown
                | Action::StartGoUp
                | Action::GoUp
                | Action::Walk
                | Action::Turn { .. }
                | Action::Guard { .. }
                | Action::Jump(Jump::Land)
        )
    }

    /// Stays longer with what they do after a blow, if it has just started (`0x2FD28`).
    pub(super) fn stagger(&mut self) {
        const FRESH: u8 = 0xA;
        const LONGER: u8 = 0x1E;
        if self.action == Action::Hurt(Hurt::End(hurt::End::Slide, 2))
            && !self.is_beaten()
            && !self.is_in_air
            && self.animation.steps >= FRESH
        {
            self.has_hit = false;
            self.animation.steps = LONGER;
        }
    }

    /// How many times the touch of *Gen* is still going to hurt them, if any, and how much each time.
    pub(super) fn curse_left(&self) -> Option<(u8, u8)> {
        self.curse.map(|curse| (curse.times, curse.damage))
    }

    /// Loses health since *Gen* touched them (`0x27E54`).
    fn suffer_curse(&mut self, other: &mut Self) {
        const FALLS: u8 = 0xD;
        const FREED: u8 = 0xF;
        const GETS_DIZZY: u16 = 0x203;
        let Some(curse) = self.curse else { return };
        if self.is_beaten() || other.is_beaten() || self.ending.is_near() {
            return;
        }
        let (hurts, left) = curse.step();
        self.curse = left;
        if hurts {
            self.health -= i16::from(curse.damage);
            if self.is_beaten() && !self.has_company {
                other.has_decided = true;
                other.victory = curse.victory;
            }
        }
        if !self.is_beaten() {
            if left.is_none() {
                self.action = Action::Hurt(Hurt::Start);
                self.harm.fall(FALLS);
                self.harm.to_right = other.looks_right;
                self.harm.push = 0;
                self.stun = Stun { amount: 0, wait: 0, is_dizzy: true, ..self.stun };
                let side = other.side;
                self.said.push(Said { sound: GETS_DIZZY, x: self.column(), side });
            }
            return;
        }
        let holds = self.hold.link != Link::None;
        self.action = Action::Hurt(Hurt::Start);
        self.harm.fall(FALLS);
        if holds {
            [self.hold, other.hold] = [Hold::default(); 2];
            other.action = Action::Hurt(Hurt::Start);
            other.harm.fall(FREED);
            other.harm.to_right = !other.looks_right;
        }
    }

    /// Does another thing while *Gen* changes, if it can be (`0x2B7F6`). Says whether it does.
    pub(super) fn leave_change(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
    ) -> Result<bool, DataError> {
        if let Some(blow) = asked.blow() {
            self.start_attack(program, asked, blow)?;
        } else if self.has_to_guard(program, asked)? {
            self.start_guard(program, asked)?;
        } else if self.has_to_turn() {
            self.start_turn(program, false)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// What goes on whatever they do (`0x27CDA`).
    fn pass_time(
        &mut self,
        program: &Memory,
        has_won: bool,
        random: &mut Random,
    ) -> Result<(), DataError> {
        self.trembles = self.glow.pass_time();
        self.harm.safe = self.harm.safe.saturating_sub(1);
        if let Some(shadows) = self.shadows.filter(|_| !has_won) {
            self.shadows = shadows.step();
            self.has_run_out = self.shadows.is_none();
            self.meter = self.meter.min(self.shadows.map_or(0, |shadows| shadows.left));
        }
        self.harm.safe_from_holds = self.harm.safe_from_holds.saturating_sub(1);
        self.harm.just_up = self.harm.just_up.saturating_sub(1);
        if self.stop == 0 && self.guard.broken != 0 {
            let mashed = self.mashes(program, random)?;
            if mashed != 0 {
                self.glow.flash(glows::MASHES, 2);
                self.glow.trembles = 2;
            }
            self.guard.broken = (self.guard.broken - 1).saturating_sub(mashed);
        }
        if self.stun.wait != 0 {
            self.stun.wait -= 1;
            if self.stun.wait == 0 {
                self.stun.amount = 0;
            }
        }
        if !self.is_beaten() {
            self.guard.recover(program)?;
        }
        if self.pushed != 0 {
            // The table of the original (`0x27FC2`) has this.
            self.x -= self.ahead(i32::from(self.pushed / 2) << 16);
            self.pushed -= 1;
        }
        Ok(())
    }

    pub(super) fn show(&mut self, program: &Memory, index: u8) -> Result<(), DataError> {
        self.show_from(program, List::Common, index)
    }

    pub(super) fn show_from(
        &mut self,
        program: &Memory,
        list: List,
        index: u8,
    ) -> Result<(), DataError> {
        /// Those of the last *M. Bison* come after the usual ones.
        const LAST_BISON: u8 = 0x1E;
        let is_other = list == List::Fourth && index < LAST_BISON && self.is_last_bison();
        let index = if is_other { index + LAST_BISON } else { index };
        let frame = self.character.first_frame(program, list, index)?;
        // A frame that comes and goes in the same step is not seen, but it is heard.
        self.say_frame(program)?;
        if list == List::Fourth {
            self.stops_for = if self.is(Secret::Classic) {
                [0; 2]
            } else {
                self.character.stops_for(program, index)?
            };
        }
        self.animation = Animation::new(frame);
        // It is heard from where they are now, and not from where they end the step.
        self.say_frame(program)
    }

    /// Shows the one of a few animations that the frame says.
    fn show_marked(&mut self, program: &Memory, first: u8) -> Result<(), DataError> {
        self.show(program, first.wrapping_add(self.animation.frame.mark))
    }

    pub(super) fn start(
        &mut self,
        program: &Memory,
        action: Action,
        index: u8,
    ) -> Result<(), DataError> {
        self.is_low &= action != Action::StartGoDown;
        self.action = action;
        self.show(program, index)
    }

    pub(super) fn start_standing(&mut self, program: &Memory) -> Result<(), DataError> {
        self.change_stance();
        self.reset();
        self.is_low = false;
        self.looks_right = self.wants_right;
        self.is_in_air = false;
        self.is_attacking &= self.shadows.is_some();
        self.y = FLOOR;
        self.start(program, Action::Start, animations::STAND)
    }

    pub(super) fn start_crouch(&mut self, program: &Memory) -> Result<(), DataError> {
        self.change_stance();
        self.reset();
        self.is_low = true;
        self.looks_right = self.wants_right;
        self.is_in_air = false;
        self.is_attacking &= self.shadows.is_some();
        self.y = FLOOR;
        self.start(program, Action::Crouch, animations::CROUCH)
    }

    fn has_to_turn(&self) -> bool {
        self.looks_right != self.wants_right
    }

    pub(super) fn start_turn(&mut self, program: &Memory, is_low: bool) -> Result<(), DataError> {
        self.looks_right = self.wants_right;
        let index = if is_low { animations::TURN_LOW } else { animations::TURN };
        self.start(program, Action::Turn { is_low }, index)
    }

    fn start_walk(&mut self, program: &Memory, asked: Asked<'_>) -> Result<(), DataError> {
        self.start_walking_to(asked.forward);
        let speed = self.character.walk(program, asked.way())?;
        self.motion.x = if self.looks_right { -speed } else { speed };
        let index = if asked.forward { animations::FORWARD } else { animations::BACK };
        self.start(program, Action::Walk, index)
    }

    /// The original has other numbers for the ways to walk, which are still there after it (`0x2A924`).
    pub(super) fn start_walking_to(&mut self, is_forward: bool) {
        self.way = if is_forward { Way::None } else { Way::Forward };
    }

    pub(super) fn walks_forward(&self) -> bool {
        self.way == Way::None
    }

    pub(super) fn start_jump(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
    ) -> Result<(), DataError> {
        self.way = asked.way();
        self.take_off(program)?;
        self.is_low = false;
        self.harm.safe_from_holds = SAFE_FROM_HOLDS;
        self.start(program, Action::Jump(Jump::Ready), animations::READY)
    }

    /// The speeds of a jump to the side that was asked for (`0x2AA76`).
    pub(super) fn take_off(&mut self, program: &Memory) -> Result<(), DataError> {
        self.motion = self.character.jump(program, self.way)?;
        if self.looks_right {
            self.motion.x = -self.motion.x;
            self.motion.more_x = -self.motion.more_x;
        }
        Ok(())
    }

    fn stand(&mut self, program: &Memory, asked: Asked<'_>) -> Result<(), DataError> {
        if self.ending.is_decided {
            return self.animation.step(program);
        }
        if self.has_to_turn() {
            self.start_turn(program, false)
        } else if let Some(blow) = asked.blow() {
            self.start_attack(program, asked, blow)
        } else if asked.down {
            self.start(program, Action::StartGoDown, animations::GO_DOWN)
        } else if asked.up {
            self.start_jump(program, asked)
        } else if self.has_to_guard(program, asked)? {
            self.start_guard(program, asked)
        } else if asked.is_to_a_side() {
            self.start_walk(program, asked)
        } else {
            self.animation.step(program)
        }
    }

    fn crouch(&mut self, program: &Memory, asked: Asked<'_>) -> Result<(), DataError> {
        self.is_low = true;
        if self.has_to_turn() {
            self.start_turn(program, true)
        } else if let Some(blow) = asked.blow() {
            self.start_attack(program, asked, blow)
        } else if !asked.down {
            self.is_low = false;
            self.start(program, Action::StartGoUp, animations::GO_UP)
        } else if self.has_to_guard(program, asked)? {
            self.start_guard(program, asked)
        } else {
            const SODOM: u8 = 6;
            if self.character.index == SODOM && self.animation.frame.mark != 0 {
                self.animation.frame.mark = 0;
                self.made.push(effects::falls_off(self, effects::Thing::Drops));
            }
            self.animation.step(program)
        }
    }

    fn go_down(&mut self, program: &Memory, asked: Asked<'_>) -> Result<(), DataError> {
        if let Some(done) = self.react(program, asked) {
            return done;
        }
        if !asked.down {
            if asked.is_to_a_side() {
                return self.start_walk(program, asked);
            }
            self.action = Action::StartGoUp;
            return self.show_marked(program, animations::GO_UP);
        }
        if self.has_to_turn() {
            self.start_turn(program, false)
        } else if self.animation.is_over() {
            self.start_crouch(program)
        } else {
            self.animation.step(program)
        }
    }

    fn go_up(&mut self, program: &Memory, asked: Asked<'_>) -> Result<(), DataError> {
        if let Some(done) = self.react(program, asked) {
            return done;
        }
        if asked.down {
            self.action = Action::StartGoDown;
            self.show_marked(program, animations::GO_DOWN)
        } else if self.has_to_turn() {
            self.start_turn(program, false)
        } else if self.animation.is_over() {
            self.start_standing(program)
        } else {
            self.animation.step(program)
        }
    }

    fn walk(&mut self, program: &Memory, asked: Asked<'_>) -> Result<(), DataError> {
        if let Some(done) = self.react(program, asked) {
            return done;
        }
        if asked.down {
            return self.start(program, Action::StartGoDown, animations::GO_DOWN);
        }
        if !asked.forward && !asked.back {
            self.start_standing(program)?;
            return if self.character.index == BISON {
                self.show(program, animations::WALL)
            } else {
                Ok(())
            };
        }
        if self.has_to_turn() {
            // They can still be low since they guarded.
            return self.start_turn(program, self.is_low);
        }
        // The other side was asked for.
        if if self.walks_forward() { asked.back } else { asked.forward } {
            self.start_walk(program, asked)?;
        }
        self.x = self.x.wrapping_add(self.motion.x);
        self.animation.step(program)
    }

    fn turn(&mut self, program: &Memory, asked: Asked<'_>, is_low: bool) -> Result<(), DataError> {
        if let Some(blow) = asked.blow() {
            return self.start_attack(program, asked, blow);
        }
        if asked.up {
            return self.start_jump(program, asked);
        }
        if !is_low && asked.is_to_a_side() {
            return self.start_walk(program, asked);
        }
        // Crouched, this comes before the stick, and if not, after it.
        if (is_low || !asked.down) && self.has_to_guard(program, asked)? {
            return self.start_guard(program, asked);
        }
        if is_low != asked.down {
            self.action = Action::Turn { is_low: asked.down };
            let first = if asked.down { animations::TURN_LOW } else { animations::TURN };
            return self.show_marked(program, first);
        }
        if self.animation.is_over() {
            return if is_low { self.start_crouch(program) } else { self.start_standing(program) };
        }
        self.looks_right = self.wants_right;
        self.animation.step(program)
    }

    fn jump(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        jump: Jump,
        stick: Stick,
    ) -> Result<(), DataError> {
        let index = match self.way {
            Way::None | Way::Unknown => animations::JUMP,
            Way::Forward => animations::JUMP_FORWARD,
            Way::Back => animations::JUMP_BACK,
        };
        match jump {
            Jump::Recover if !self.go_through_air() => self.keep_recovering(program),
            Jump::Recover => {
                self.harm.is_from_wall = false;
                self.land_waiting(program, asked)
            }
            Jump::Ready if self.animation.is_over() => {
                self.is_in_air = true;
                self.harm.safe_from_holds = 0;
                self.start(program, Action::Jump(Jump::Air), index)
            }
            Jump::Air => {
                if self.fall() {
                    return self.land_ready(program, asked);
                }
                if let Some(blow) = asked.blow() {
                    return self.start_attack_in_air(program, asked, blow);
                }
                if self.can_climb(stick) {
                    self.looks_right = self.edge_before != Some(Edge::Left);
                    self.say_on_floor(common::LAND);
                    return self.start(program, Action::Jump(Jump::Wall), animations::WALL);
                }
                if self.has_to_guard(program, asked)? {
                    let action = Action::Jump(Jump::Guard);
                    return self.start(program, action, animations::GUARD_IN_AIR);
                }
                self.animation.step(program)
            }
            Jump::Attack | Jump::Guard => {
                if self.fall() {
                    return self.land_waiting(program, asked);
                }
                if jump == Jump::Attack && self.animation.is_over() && self.shadows.is_some() {
                    self.action = Action::Jump(Jump::Air);
                    self.is_attacking = false;
                }
                if jump == Jump::Guard {
                    if let Some(blow) = asked.blow() {
                        return self.start_attack_in_air(program, asked, blow);
                    }
                    if !self.has_to_guard(program, asked)? {
                        self.action = Action::Jump(Jump::Air);
                    }
                }
                self.animation.step(program)
            }
            Jump::Land => {
                if let Some(blow) = asked.blow() {
                    self.start_attack(program, asked, blow)
                } else if self.has_to_turn() {
                    self.start_turn(program, false)
                } else if self.has_to_guard(program, asked)? {
                    self.start_guard(program, asked)
                } else if !self.animation.is_over() {
                    self.animation.step(program)
                } else if asked.down {
                    self.start(program, Action::StartGoDown, animations::GO_DOWN)
                } else {
                    self.start_standing(program)
                }
            }
            Jump::Wall if self.animation.is_over() => {
                // The computer still sees the jump as it was before.
                let before = core::mem::replace(&mut self.way, Way::Forward);
                self.looks_right = !self.looks_right;
                self.take_off(program)?;
                self.way = before;
                self.start(program, Action::Jump(Jump::Air), animations::JUMP_FORWARD)
            }
            _ => self.animation.step(program),
        }
    }

    pub(super) fn land(&mut self) {
        self.has_teleported = false;
        self.y = FLOOR;
        self.is_in_air = false;
        self.goes_through = false;
        self.harm.is_thrown = false;
        self.is_attacking = false;
        [self.doing.hits_all, self.doing.is_bouncing] = [false; 2];
    }

    /// Comes to the floor, and can do something else at once.
    pub(super) fn land_ready(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
    ) -> Result<(), DataError> {
        self.land();
        self.say_on_floor(common::LAND);
        if let Some(blow) = asked.blow() {
            self.start_attack(program, asked, blow)
        } else if self.has_to_guard(program, asked)? {
            self.start_guard(program, asked)
        } else if self.has_to_turn() {
            self.start_turn(program, false)
        } else {
            self.start_landing(program)
        }
    }

    /// The same after trying to hold somebody and some blows of their own, without turning (`0x2BD64`).
    pub(super) fn land_facing(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
    ) -> Result<(), DataError> {
        self.change_stance();
        // What comes with style V active does not see that they are not attacking any more.
        let was_attacking = self.is_attacking;
        self.land();
        self.glow.kind = glows::NONE;
        self.say_on_floor(common::LAND);
        self.is_attacking = was_attacking && self.shadows.is_some();
        self.doing.is_threat &= self.faces_shadows;
        self.has_landed = true;
        self.looks_right = self.wants_right;
        if let Some(blow) = asked.blow() {
            self.start_attack(program, asked, blow)
        } else if self.has_to_guard(program, asked)? {
            self.start_guard(program, asked)
        } else {
            self.start_landing(program)
        }
    }

    /// Comes to the floor, and waits there for a blow if it is about to come.
    fn land_waiting(&mut self, program: &Memory, asked: Asked<'_>) -> Result<(), DataError> {
        self.land();
        self.say_on_floor(common::LAND);
        if self.has_to_guard(program, asked)? {
            self.start_guard(program, asked)
        } else {
            self.start_landing(program)
        }
    }

    pub(super) fn start_landing(&mut self, program: &Memory) -> Result<(), DataError> {
        self.is_low = false;
        self.start(program, Action::Jump(Jump::Land), animations::LAND)
    }

    /// What nearly every action does first: a blow, a jump, or waiting for the blow of the other one.
    fn react(&mut self, program: &Memory, asked: Asked<'_>) -> Option<Result<(), DataError>> {
        if let Some(blow) = asked.blow() {
            return Some(self.start_attack(program, asked, blow));
        }
        if asked.up {
            return Some(self.start_jump(program, asked));
        }
        match self.has_to_guard(program, asked) {
            Ok(false) => None,
            Ok(true) => Some(self.start_guard(program, asked)),
            Err(e) => Some(Err(e)),
        }
    }

    /// Stops a special move with a blow, with style V active.
    pub(super) fn start_blow_now(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
    ) -> Result<(), DataError> {
        self.doing = Doing { is_free: true, ..self.doing.kept() };
        match asked.blow() {
            Some(blow) => self.start_attack(program, asked, blow),
            None => Ok(()),
        }
    }

    /// Starts a blow in this same step (`0x2B1C8`).
    pub(super) fn start_attack(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
    ) -> Result<(), DataError> {
        if let Some(hold) = self.asks_to_hold(asked) {
            self.start_hold(hold);
            return Ok(());
        }
        let blow = self.choose_hands(blow).unwrap_or(blow);
        self.looks_right = self.wants_right;
        self.is_attacking = true;
        self.has_hit = false;
        self.is_low = false;
        self.doing.weakness = 0;
        self.doing.is_free = self.shadows.is_some();
        self.last_strength = 2 * blow.strength;
        self.last_is_kick = blow.is_kick;
        super::moves::count_blow(self);
        let side = self.stick_side(asked);
        let (mut own, mut index) = if self.takes_knife(blow) {
            own::TAKES_KNIFE
        } else if self.hand == Hand::Holds && !blow.is_kick {
            const WITH_KNIFE: [u8; 2] = [0x23, 0x26];
            self.is_low = blow.is_low;
            (None, WITH_KNIFE[usize::from(blow.is_low)] + blow.strength)
        } else {
            own::choose(program, self.character, blow, side, self.distance)?
        };
        if self.character.index == GUY {
            (own, index) = self.choose_for_guy(blow, side, own, index);
        }
        self.action = Action::Attack { blow, part: own.map_or(2, Own::part), own };
        if let Some(own) = own {
            self.start_own(own);
        }
        self.links = self.links.saturating_sub(1);
        self.gain(if self.takes_knife(blow) { 2 } else { blow.strength });
        if self.character.index == MIKA && blow.is_low && blow.is_kick {
            // The game does it twice for these.
            self.gain(blow.strength);
        }
        if self.character.index == ROSE && own.is_some() {
            if self.doubles == 0 {
                self.gain(1);
            } else {
                self.doing.is_threat = true;
            }
        }
        if self.character.index == GEN[1] && blow.strength == 2 && blow.is_low && !blow.is_kick {
            // It hurts twice as much who was attacking.
            self.doing.weakness = 1;
        }
        if self.character.index == CODY
            && blow.number() == 0
            && !blow.is_low
            && self.hand != Hand::Holds
        {
            // One of each five of these that follow each other is another one.
            const EVERY: u8 = 5;
            const OTHER: u8 = 0x20;
            self.jabs += 1;
            if self.jabs >= EVERY {
                self.jabs = 0;
                index += OTHER;
            }
        }
        // Two of the blows of *Honda* hit the feet, and the computer has to know it.
        const SWEEP: u8 = 0x1F;
        const LONG_PUNCH: u8 = 5;
        self.doing.is_low_blow = self.character.index == HONDA
            && (index == SWEEP
                || index == LONG_PUNCH && !blow.is_low && self.character.style == Style::X);
        self.go_on(blow.first_step(self.character, index));
        self.show_from(program, List::Fourth, index)?;
        self.follow_frame(blow);
        Ok(())
    }

    /// *Guy* goes on with a strong punch and a strong kick after a weak punch, a medium one and a strong one (`0x416A2`,
    /// `0x418BE` and `0x419E2`). Gives how it goes on and its animation.
    fn choose_for_guy(
        &mut self,
        blow: Blow,
        side: Side,
        own: Option<&'static Own>,
        index: u8,
    ) -> (Option<&'static Own>, u8) {
        const MEDIUM: u8 = 3;
        const THIRD: u8 = 0x22;
        const LAST: u8 = 0x23;
        const LOW_KICK: u8 = 0x11;
        let follows = self.doing.follows;
        let is_alone = self.is_alone();
        let is_asked = is_alone && side.is_forward;
        let chain = &mut self.counts[GUY_CHAIN];
        match (blow.is_low, blow.is_kick, blow.strength) {
            (false, false, 0) => *chain = 1,
            (false, false, 1) if follows => return (None, MEDIUM),
            (false, false, 1) => {}
            (false, false, _) if is_asked || !is_alone && *chain == WHOLE_CHAIN => {
                return (own, THIRD);
            }
            (false, false, _) => {}
            (_, _, strength) => {
                *chain = 0;
                if !blow.is_low && strength == 2 && is_asked {
                    self.go_on(0x20);
                    return (own, LAST);
                }
                if blow.is_low && blow.is_kick && strength == 2 && follows {
                    return (None, LOW_KICK);
                }
            }
        }
        (own, index)
    }

    /// Whether he can end the chain with a kick, or with a hold in style X (`0x4178E`).
    /// With the stick down, only style X has something there.
    pub(super) fn ends_chain(&self) -> bool {
        const KICK: u16 = 0x40;
        matches!(self.action, Action::Attack { blow: STRONG_PUNCH, part: 2, .. })
            && self.character.index == GUY
            && !self.is_alone()
            && !self.animation.is_over()
            && self.counts[GUY_CHAIN] == WHOLE_CHAIN
            && self.pressed >> 8 & KICK != 0
            && self.has_hit
            && (self.character.style == Style::X || self.input().held_by_look & DOWN == 0)
    }

    /// The kick that ends it (`0x417D2`).
    pub(super) fn kick_after_chain(&mut self, program: &Memory) -> Result<(), DataError> {
        const LAST: u8 = 0x23;
        let blow = Blow { is_kick: true, ..STRONG_PUNCH };
        let side = Side { is_forward: false, is_back: false, is_ignored: false };
        let (own, _) = own::choose(program, self.character, blow, side, self.distance)?;
        self.action = Action::Attack { blow, part: 4, own };
        self.doing.weakness = 0;
        self.doing.is_free = self.shadows.is_some();
        self.has_hit = false;
        self.go_on(0x20);
        self.show_from(program, List::Fourth, LAST)
    }

    /// *Cody* takes the knife that is near of him with two punches, while he is crouched.
    fn takes_knife(&self, blow: Blow) -> bool {
        self.is_near_knife
            && blow.is_low
            && !blow.is_kick
            && (self.is_alone || matches!(self.input().moved() >> 8 & 7, 3 | 5 | 6 | 7))
    }

    /// Moves to where they look.
    pub(super) fn go_on(&mut self, columns: i16) {
        let columns = i32::from(columns) << 16;
        self.x += if self.looks_right { columns } else { -columns };
    }

    /// Steps as far as the frame of a blow says, if it has just started.
    pub(super) fn follow_frame(&mut self, blow: Blow) {
        if blow.steps(self.character) == Steps::Once {
            let stride = core::mem::take(&mut self.animation.stride);
            self.go_on(stride.into());
        }
    }

    fn start_attack_in_air(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
    ) -> Result<(), DataError> {
        let side = Side { is_forward: asked.forward, is_back: asked.back, is_ignored: false };
        self.start_attack_in_air_from(program, asked, blow, side)
    }

    pub(super) fn start_attack_in_air_from(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
        side: Side,
    ) -> Result<(), DataError> {
        if let Some(hold) = self.asks_to_hold(asked) {
            self.start_hold(hold);
            return Ok(());
        }
        let Some(blow) = self.choose_hands(blow) else { return Ok(()) };
        self.doing.weakness = 0;
        self.doing.is_low_blow = false;
        self.doing.is_free = self.shadows.is_some();
        self.last_strength = 2 * blow.strength;
        self.last_is_kick = blow.is_kick;
        super::moves::count_blow(self);
        self.is_attacking = true;
        self.has_hit = false;
        self.action = Action::Jump(Jump::Attack);
        if self.doubles == 0 {
            self.gain(blow.strength);
        } else {
            self.doing.is_threat = true;
        }
        let InAir { list, index, own, gain, is_slower } =
            own::choose_in_air(program, self, blow, side, asked.up)?;
        if let Some(points) = gain {
            self.gain(points);
        }
        if let Some(own) = own {
            self.start_own_in_air(own, blow);
        }
        if is_slower {
            self.motion.x >>= 1;
        }
        self.show_from(program, list, index)
    }

    /// Goes on with a blow.
    fn attack(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
        part: u8,
        own: Option<&'static Own>,
    ) -> Result<(), DataError> {
        if part == 0 && own.is_none() {
            return self.start_attack(program, asked, blow);
        }
        self.links = self.links.saturating_sub(1);
        self.stops_for = self.stops_for.map(|steps| steps.saturating_sub(1));
        self.is_low = own.map_or(blow.is_low, |own| own.is_low(blow, part));
        match own {
            None => self.go_on_as_usual(program, asked, blow),
            Some(own) => self.go_on_with(program, asked, blow, part, own),
        }
    }

    /// As most of the blows do (`0x2F5AC`).
    pub(super) fn go_on_as_usual(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
    ) -> Result<(), DataError> {
        /// How far, for those who step while the frame says so.
        const STRIDE: i16 = 3;
        if self.animation.frame.stride != 0 && blow.steps(self.character) == Steps::Always {
            self.go_on(STRIDE);
        }
        if self.animation.is_over() {
            if self.character.index == GUY {
                self.counts[GUY_CHAIN] = 0;
            }
            return if blow.is_low {
                self.start_crouch(program)
            } else {
                self.start_standing(program)
            };
        }
        if self.repeats_alone() {
            self.action = Action::start_attack(blow);
            if self.character.index == GUY && !blow.is_low && !blow.is_kick && blow.strength != 0 {
                self.go_on(GUY_STEP);
            }
        } else if !self.repeat(asked, blow) {
            self.link(program, asked, blow)?;
        }
        self.animation.step(program)?;
        self.follow_frame(blow);
        Ok(())
    }

    /// Changes a weak blow into another one, if the frame lets them.
    pub(super) fn repeat(&mut self, asked: Asked<'_>, blow: Blow) -> bool {
        const REPEATS: u8 = 0x80;
        if self.animation.frame.mark & REPEATS == 0 {
            return false;
        }
        self.doing.is_chained = false;
        let Some(blow) = asked.buttons.repeat(blow, self.character.style, asked.down) else {
            return false;
        };
        self.looks_right = self.wants_right;
        self.action = Action::start_attack(blow);
        [self.doing.follows, self.doing.is_chained] = [true; 2];
        true
    }

    /// Follows a blow that has just hit with another one.
    fn link(&mut self, program: &Memory, asked: Asked<'_>, blow: Blow) -> Result<(), DataError> {
        let is_gen = GEN.contains(&self.character.index) && self.character.style == Style::X;
        // When *Birdie* can follow the strongest ones, it is not with style V active.
        let is_other_way =
            self.character.index == BIRDIE && blow.strength == 4 && self.doing.is_free;
        if is_gen || !self.has_hit || is_other_way || self.links == 0 && !self.doing.is_free {
            return Ok(());
        }
        let Some(to) = asked.blow() else { return Ok(()) };
        let side = Side { is_forward: asked.forward, is_back: asked.back, is_ignored: false };
        if self.doing.is_free || own::can_link(program, self.character, blow, to, side)? {
            self.action = Action::start_attack(to);
            self.doing.follows = true;
            if self.character.index == GUY && !blow.is_low && !blow.is_kick {
                self.counts[GUY_CHAIN] |= 1 << to.strength;
            }
            if self.character.index == GUY && self.shadows.is_none() {
                self.go_on(GUY_STEP);
            }
        }
        Ok(())
    }

    /// Whether they wait for the blow of the other one: the stick is away from them, and it could arrive (`0x2AB24`).
    pub(super) fn has_to_guard(
        &self,
        program: &Memory,
        asked: Asked<'_>,
    ) -> Result<bool, DataError> {
        let Threat { is_away, feared, other } = asked.threat;
        Ok(is_away && self.is_in_danger(program, feared, other)?)
    }

    /// Whether the blow of the other one could arrive, and they can guard.
    pub(super) fn is_in_danger(
        &self,
        program: &Memory,
        feared: Feared,
        other: &Self,
    ) -> Result<bool, DataError> {
        /// How far from the box of a blow, and from who is about to have one.
        const NEAR_BLOW: u16 = 0x58;
        const NEAR: u16 = 0x100;
        /// Of what the frame does: it cannot hit any more.
        const IS_DONE: u8 = 0x80;
        // With style V active they never guard, and the other one does it as soon as they can.
        if self.is_in_air && self.character.style == Style::X || self.shadows.is_some() {
            return Ok(false);
        }
        if other.shadows.is_some() {
            return Ok(true);
        }
        if feared.are_near(self.column()) || other.doing.is_threat {
            return Ok(true);
        }
        if !other.is_attacking {
            return Ok(false);
        }
        let mut frame = other.animation.frame;
        if other.character.action(program, &frame)?[3] & IS_DONE != 0 {
            return Ok(false);
        }
        loop {
            if let Some(area) = other.character.feared(program, &frame)? {
                let [x, _] = other.center(&area);
                let distance = x.wrapping_sub(self.column()).unsigned_abs();
                if distance <= area.width.wrapping_add(NEAR_BLOW) {
                    return Ok(true);
                }
            }
            let Some(next) = frame.next(program)?.filter(|_| frame.flags == 0) else {
                let distance = other.column().wrapping_sub(self.column()) as u16;
                return Ok(distance.wrapping_add(NEAR) <= 2 * NEAR);
            };
            frame = Frame::read(program, next)?;
        }
    }

    /// Starts to wait for a blow (`0x2AC60`).
    pub(super) fn start_guard(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
    ) -> Result<(), DataError> {
        self.looks_right = self.wants_right;
        self.is_low = asked.down;
        let is_low = asked.down;
        let index = if is_low { animations::GUARD_LOW } else { animations::GUARD };
        self.start(program, Action::Guard { is_low, is_over: false }, index)
    }

    /// Goes on waiting, with the stick away or not (`0x287FA` and `0x288E2`).
    fn guard(&mut self, program: &Memory, asked: Asked<'_>, is_low: bool) -> Result<(), DataError> {
        if let Some(blow) = asked.blow() {
            return self.start_attack(program, asked, blow);
        }
        if asked.up {
            return self.start_jump(program, asked);
        }
        self.looks_right = self.wants_right;
        if !self.has_to_guard(program, asked)? {
            let index = if is_low { animations::STOP_GUARD_LOW } else { animations::STOP_GUARD };
            self.start(program, Action::Guard { is_low, is_over: true }, index)
        } else if asked.down != is_low {
            self.change_guard(program, asked.down)
        } else {
            self.animation.step(program)
        }
    }

    pub(super) fn change_guard(&mut self, program: &Memory, is_low: bool) -> Result<(), DataError> {
        self.looks_right = self.wants_right;
        self.is_low = is_low;
        let index =
            if is_low { animations::GUARD_LOW_FROM_HIGH } else { animations::GUARD_FROM_LOW };
        self.start(program, Action::Guard { is_low, is_over: false }, index)
    }

    /// Avoids a blow without guarding (`0x289F0` and `0x28A3A`).
    fn dodge(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
        is_going: bool,
    ) -> Result<(), DataError> {
        const WAITS: u32 = Memory::encrypted(0x2_8A2A);
        if !is_going {
            self.harm.timer = byte(program, WAITS + u32::from(self.harm.push))?.into();
            // Whoever is moved by the computer can be crouched in the frames of who stands.
            return self.show_dodge(program, self.is_low);
        }
        let is_over = self.animation.is_over();
        if !is_over && self.harm.timer != 0 {
            self.harm.timer -= 1;
            // It waits in the frame that does not have a mark.
            return if self.animation.frame.mark == 0 {
                Ok(())
            } else {
                self.animation.step(program)
            };
        }
        if is_over {
            self.dodges = 0;
        }
        if self.is_alone() {
            return if is_over {
                self.recover_alone(program, asked, random)
            } else {
                self.animation.step(program)
            };
        }
        if let Some(blow) = asked.blow() {
            return self.start_attack(program, asked, blow);
        }
        if is_over {
            return if self.has_to_guard(program, asked)? {
                self.start_guard(program, asked)
            } else if asked.down {
                self.start_crouch(program)
            } else {
                self.start_standing(program)
            };
        }
        if asked.up {
            return self.start_jump(program, asked);
        }
        if asked.down != self.is_low {
            return self.show_dodge(program, asked.down);
        }
        self.animation.step(program)
    }

    fn show_dodge(&mut self, program: &Memory, is_low: bool) -> Result<(), DataError> {
        const DODGES: u32 = 0x2_D0BC;
        self.is_low = is_low;
        self.action = Action::Dodge { is_low, is_going: true };
        let list = DODGES + if is_low { 8 } else { 0 };
        let index = byte(program, list + u32::from(self.dodges))?;
        self.dodges = (self.dodges + 1) % 8;
        self.show_from(program, List::Third, index)
    }

    /// Stops waiting (`0x288A2` and `0x28984`).
    fn stop_guard(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        is_low: bool,
    ) -> Result<(), DataError> {
        if let Some(blow) = asked.blow() {
            return self.start_attack(program, asked, blow);
        }
        if asked.up {
            return self.start_jump(program, asked);
        }
        if self.has_to_guard(program, asked)? {
            // Whatever the stick says of crouching.
            return self.change_guard(program, is_low);
        }
        if asked.is_to_a_side() {
            return self.start_walk(program, asked);
        }
        if self.animation.is_over() {
            return if is_low { self.start_crouch(program) } else { self.start_standing(program) };
        }
        self.looks_right = self.wants_right;
        self.animation.step(program)
    }

    /// Moves in the air, and says whether they come to the floor (`0x2AA08`).
    pub(super) fn fall(&mut self) -> bool {
        self.go_through_air() && self.motion.y < 0
    }

    /// The same, although they are still going up.
    pub(super) fn go_through_air(&mut self) -> bool {
        let motion = &mut self.motion;
        self.x = self.x.wrapping_add(motion.x);
        motion.x = motion.x.wrapping_add(motion.more_x);
        self.y = self.y.wrapping_add(motion.y);
        motion.y = motion.y.wrapping_add(motion.more_y);
        let feet = self.row() + i16::from(self.animation.frame.rise);
        feet < (FLOOR >> 16) as i16
    }

    /// Some of them can jump from an edge of the view (`0x2B6AC`).
    fn can_climb(&self, stick: Stick) -> bool {
        const HIGH: i16 = 0x20;
        if !CLIMBERS.contains(&self.character.index)
            || self.row() <= (FLOOR >> 16) as i16 + HIGH
            || self.way == Way::None
            || stick.down
        {
            return false;
        }
        // They come to it, and the stick already goes away from it.
        match self.edge_before {
            Some(Edge::Left) => self.motion.x < 0 && stick.right,
            Some(Edge::Right) => self.motion.x >> 16 > 0 && stick.left,
            None => false,
        }
    }

    /// Nobody goes out of the view (`0x2ADA2`).
    fn stay_inside(&mut self, view: &View) {
        self.edge = None;
        if self.harm.leaves_view {
            return;
        }
        let edges = view.edges();
        let left = self.column().wrapping_sub(self.half_width).wrapping_sub(edges.left);
        let right = self.column().wrapping_add(self.half_width).wrapping_sub(edges.right);
        let (edge, out) = match (left, right) {
            (..=0, _) => (Edge::Left, left),
            (_, 0..) => (Edge::Right, right),
            _ => return,
        };
        self.x -= i32::from(out) << 16;
        self.edge = Some(edge);
        if self.harm.is_thrown && self.harm.wall == 0 {
            self.harm.wall = 1;
        }
        if self.sends_other_back() {
            // Without what they already moved.
            let moved = if self.is_in_air { (self.motion.x >> 16) as i16 } else { 0 };
            self.sent_back = moved - out;
        }
    }
}

/// What a player does with their controls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Controls {
    /// The stick.
    pub stick: Stick,
    /// The buttons that are held.
    pub buttons: Buttons,
}

/// Whether somebody could be hit, for those who want to wait for it.
#[derive(Clone, Copy)]
pub(super) struct Threat<'a> {
    /// The stick is away from the other one.
    pub is_away: bool,
    /// The projectiles that could arrive.
    pub feared: Feared,
    pub other: &'a Player,
}

/// What the stick says, from where the character looks, and the buttons that have just been pressed.
#[derive(Clone, Copy)]
pub(super) struct Asked<'a> {
    pub stick: Stick,
    pub forward: bool,
    pub back: bool,
    pub down: bool,
    pub up: bool,
    /// The same, also when nobody can jump any more.
    pub is_up: bool,
    pub buttons: Buttons,
    pub view: View,
    pub threat: Threat<'a>,
}

impl Asked<'_> {
    pub fn blow(self) -> Option<Blow> {
        self.buttons.blow(self.down)
    }

    /// Only to a side, and to nowhere else.
    pub fn is_to_a_side(self) -> bool {
        self.forward != self.back && !self.down && !self.is_up
    }

    fn way(self) -> Way {
        if self.forward {
            Way::Forward
        } else if self.back {
            Way::Back
        } else {
            Way::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curse_hurts_nine_times_and_then_ends() {
        let mut left = Some(Curse::new(None, [1, 0]));
        let [mut steps, mut hurts] = [0, 0];
        while let Some(curse) = left {
            let hurt;
            (hurt, left) = curse.step();
            steps += 1;
            hurts += u32::from(hurt);
        }
        assert_eq!(hurts, 9);
        // The last wait is shorter.
        assert_eq!(steps, 9 * u32::from(Curse::EVERY) + 0x18);
    }

    #[test]
    fn a_curse_on_another_one_is_faster() {
        let first = Curse::new(None, [1, 0]);
        let again = Curse::new(Some(first), [2, 0]);
        assert!(again.every < first.every && again.damage == 2);
        assert_eq!((again.times, again.wait), (first.times, first.wait));
    }
}

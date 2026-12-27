//! The special moves that each character looks for, in order, and what each one needs (`0xDD292`).

use super::{motion::*, special::When};
use crate::alpha::character::Style::{self, *};

/// Which buttons say how strong a move is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Strength {
    /// It is always the same.
    Same,
    Punch,
    Kick,
}

/// How many projectiles of their own can be there before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shots {
    /// It does not matter.
    Any,
    /// None.
    None,
    /// None, or one with the shadows of style V.
    Few,
}

/// Where they have to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Floor,
    Air,
    /// In both places, with this other number in the air.
    Both(u8),
}

/// What else happens when the motion is complete and it cannot start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Else {
    /// Nothing.
    GoOn,
    /// Some of the next ones are not looked for in this step, if it is not for this style.
    Skip(usize),
    /// The same, but only in the air.
    SkipInAir(usize),
    /// With style V the motion has to start again.
    Forget,
}

/// A special move, and what it needs.
#[derive(Debug, Clone, Copy)]
pub(super) struct Look {
    /// Where its progress is kept. Some of them share it.
    pub slot: u8,
    pub motion: Motion,
    /// Its number (`$AA`).
    pub id: u8,
    pub part: u8,
    pub is_super: bool,
    styles: [bool; 3],
    /// The other styles do not even look for it.
    is_skipped: bool,
    /// It needs all of the meter.
    pub is_whole: bool,
    pub shots: Shots,
    pub place: Place,
    pub strength: Strength,
    /// It cannot stop a usual blow.
    pub is_alone: bool,
    /// The directions are by where they look.
    pub is_by_look: bool,
    /// In this style it is another one, which does not mind the projectiles.
    pub other: Option<(Style, u8)>,
    /// *Gen* is two characters, and each one has some of them.
    pub who: Option<u8>,
    pub when: When,
    pub or_else: Else,
}

const fn look(slot: u8, motion: Motion, id: u8) -> Look {
    Look {
        slot,
        motion,
        id,
        part: 0,
        is_super: false,
        styles: [true; 3],
        is_skipped: false,
        is_whole: false,
        shots: Shots::Any,
        place: Place::Floor,
        strength: Strength::Same,
        is_alone: false,
        is_by_look: false,
        other: None,
        who: None,
        when: When::Always,
        or_else: Else::GoOn,
    }
}

/// One of those that need the meter.
const fn over(slot: u8, motion: Motion, id: u8) -> Look {
    Look { is_super: true, ..look(slot, motion, id) }
}

impl Look {
    pub(super) fn has(&self, style: Style) -> bool {
        self.styles[style as usize]
    }

    /// Whether they look for it.
    pub(super) fn is_looked_for(&self, style: Style) -> bool {
        self.has(style) || !self.is_skipped
    }

    const fn skipped(mut self) -> Self {
        self.is_skipped = true;
        self
    }

    const fn only(mut self, style: Style) -> Self {
        self.styles = [false; 3];
        self.styles[style as usize] = true;
        self
    }

    const fn not(mut self, style: Style) -> Self {
        self.styles[style as usize] = false;
        self
    }

    const fn whole(mut self) -> Self {
        self.is_whole = true;
        self
    }

    const fn no_shots(mut self) -> Self {
        self.shots = Shots::None;
        self
    }

    const fn few_shots(mut self) -> Self {
        self.shots = Shots::Few;
        self
    }

    const fn in_air(mut self) -> Self {
        self.place = Place::Air;
        self
    }

    const fn or_in_air(mut self, id: u8) -> Self {
        self.place = Place::Both(id);
        self
    }

    const fn punch(mut self) -> Self {
        self.strength = Strength::Punch;
        self
    }

    const fn kick(mut self) -> Self {
        self.strength = Strength::Kick;
        self
    }

    const fn alone(mut self) -> Self {
        self.is_alone = true;
        self
    }

    const fn by_look(mut self) -> Self {
        self.is_by_look = true;
        self
    }

    const fn or(mut self, style: Style, id: u8) -> Self {
        self.other = Some((style, id));
        self
    }

    const fn of(mut self, who: u8) -> Self {
        self.who = Some(who);
        self
    }

    const fn starting_at(mut self, part: u8) -> Self {
        self.part = part;
        self
    }

    const fn or_else(mut self, or_else: Else) -> Self {
        self.or_else = or_else;
        self
    }

    const fn when(mut self, when: When) -> Self {
        self.when = when;
        self
    }
}

const RYU: &[Look] = &[
    over(4, K21421, 0xA).only(A).kick(),
    over(3, P236236, 0x8).not(V).no_shots().punch(),
    over(7, K23623, 0x16).only(A).whole(),
    look(1, P623, 0x0).punch(),
    look(6, P41236, 0x14).few_shots().punch(),
    look(0, P236, 0x2).few_shots().punch(),
    look(2, K214, 0x4).or_in_air(0x6).kick(),
    look(5, START_236, 0x12).not(X),
];

const KEN: &[Look] = &[
    over(4, P23623, 0xA).not(V).punch(),
    over(3, K23623, 0x8).only(A).kick(),
    over(7, K21421, 0x16).only(A).whole(),
    look(1, P623, 0x0).punch(),
    look(0, P236, 0x2).few_shots().punch(),
    look(5, P214, 0xC).not(X).alone().punch(),
    look(2, K214, 0x4).or_in_air(0x6).kick(),
    look(6, START_236, 0x14).not(X),
];

const AKUMA: &[Look] = &[
    over(9, PUNCHES_AND_KICK, 0x16).not(V).whole().when(When::Demon),
    over(7, P236236, 0x12).only(A).no_shots().in_air().punch(),
    over(3, P632143214, 0xA).only(A).no_shots().punch(),
    over(4, P23623, 0xE).only(A).punch(),
    look(5, ALL_623, 0x10),
    look(6, ALL_421, 0x10),
    look(1, P623, 0x0).punch(),
    look(11, P2369, 0x1C).not(X).punch(),
    look(8, P63214, 0x14).few_shots().punch(),
    look(0, P236, 0x2).few_shots().or_in_air(0x8).when(When::AirHigh(0x31)).punch(),
    look(2, K214, 0x4).or_in_air(0x6).kick(),
    look(10, P214, 0x1A).not(X).alone().punch(),
];

const CHARLIE: &[Look] = &[
    over(4, P4646, 0x8).only(A).no_shots().punch(),
    over(3, K1319, 0x6).not(V).kick(),
    over(2, K4646, 0x4).only(A).kick(),
    look(6, FORWARD_TWICE, 0x12).not(X).alone().kick(),
    look(1, P46, 0x2).few_shots().punch(),
    look(0, K28, 0x0).kick(),
];

const CHUN_LI: &[Look] = &[
    over(8, P236236, 0x10).only(A).punch(),
    over(7, K1319, 0xE).only(A).kick(),
    over(6, K4646, 0xC).kick().not(V),
    look(2, P46, 0x6).punch().only(X),
    look(5, K46, 0x4).only(X).or_in_air(0x4).kick(),
    look(3, K28, 0xA).kick().when(When::GettingUpIfX),
    look(1, P1236, 0x8).not(X).few_shots().punch(),
    look(4, K63214, 0x2).not(X).kick(),
    look(0, K_FAST, 0x0).kick(),
];

const ADON: &[Look] = &[
    over(4, P23623, 0xA).not(V).punch(),
    over(3, K23623, 0x8).only(A).kick(),
    look(1, K623, 0x2).kick(),
    look(0, K421, 0x0).not(X).kick(),
    look(2, K63214, 0x4).kick(),
];

const SODOM: &[Look] = &[
    over(2, P_CIRCLES, 0x6).only(A).punch().or_else(Else::Skip(1)),
    over(3, P236236, 0x2).not(V).punch().or_else(Else::Forget),
    look(0, P_CIRCLE, 0x0).punch(),
    look(4, K_CIRCLE, 0xA).kick(),
    look(1, P236, 0x4).punch(),
    look(6, K623, 0x14).kick(),
    look(7, K412, 0x18).kick().when(When::GettingUp),
    look(5, K412, 0xC).when(When::Falling),
    look(8, K421, 0x1A),
];

const GUY: &[Look] = &[
    over(6, P632143214, 0x14).not(V).whole(),
    look(0, K214, 0x6).kick(),
    over(1, P23623, 0xA).only(A).punch(),
    over(2, K23623, 0x4).only(A).kick(),
    look(3, P236, 0x0).punch(),
    look(4, K236, 0x2).kick(),
    look(5, P214, 0x12).punch(),
];

const BIRDIE: &[Look] = &[
    over(11, P4646, 0x8).not(V).punch(),
    over(10, ANY_23623, 0x6).only(A).punch(),
    look(9, ANY_CIRCLE, 0x4).punch().when(When::OrKick(0x12)),
    look(0, P46, 0x0).punch(),
    look(4, KEEP_PUNCHES, 0x2),
    look(1, KEEP_WEAK_AND_MEDIUM_PUNCH, 0x2),
    look(2, KEEP_WEAK_AND_STRONG_PUNCH, 0x2),
    look(3, KEEP_MEDIUM_AND_STRONG_PUNCH, 0x2),
    look(8, KEEP_KICKS, 0x2),
    look(5, KEEP_WEAK_AND_MEDIUM_KICK, 0x2),
    look(6, KEEP_WEAK_AND_STRONG_KICK, 0x2),
    look(7, KEEP_MEDIUM_AND_STRONG_KICK, 0x2),
];

const ROSE: &[Look] = &[
    over(5, K23623, 0xC).only(A).kick(),
    over(3, P23623, 0x8).not(V).punch(),
    over(4, P214214, 0xA).only(A).no_shots().punch(),
    look(1, P41236, 0x0).few_shots().punch(),
    look(0, P214, 0x2).punch(),
    look(2, P623, 0x4).punch(),
    look(6, K236, 0x14).kick(),
];

const BISON: &[Look] = &[
    over(6, K4646, 0xA).not(V).kick(),
    over(5, P4646, 0x8).only(A).punch(),
    look(3, ALL_623, 0x6).not(X),
    look(4, ALL_421, 0x6).not(X),
    look(8, P28, 0xC).punch(),
    look(2, K46, 0x0).kick(),
    look(1, K28, 0x2).kick(),
    look(0, P46, 0x4).few_shots().or(X, 0x16).punch(),
];

const SAGAT: &[Look] = &[
    over(5, K23623, 0xA).not(V).kick(),
    over(6, P236236, 0xC).only(A).no_shots().punch(),
    over(3, K21421, 0x8).only(A).kick(),
    look(4, P623, 0x0).or(X, 0x18).punch(),
    look(2, K623, 0x6).kick().not(X).skipped(),
    look(2, K2369, 0x6).kick().only(X).skipped(),
    look(0, P236, 0x2).few_shots().punch(),
    look(1, K236, 0x4).few_shots().kick(),
    over(7, START_236, 0x16).only(A),
];

const DAN: &[Look] = &[
    over(3, P236236, 0x8).only(A).no_shots().punch(),
    over(4, K23623, 0xC).only(A).kick(),
    over(5, K21421, 0x16).not(V).kick(),
    look(1, P623, 0x0).punch(),
    look(0, P236, 0x2).few_shots().punch(),
    look(2, K214, 0x6).or_in_air(0x1A).when(When::AirNotX).kick(),
    over(9, START_214214, 0x1C).only(A).whole().starting_at(4),
    over(8, START_236236, 0x18).only(A),
    look(6, START_236, 0x14),
    look(7, START_214, 0x14).starting_at(6),
];

const SAKURA: &[Look] = &[
    over(3, P236236, 0xC).only(A).punch().no_shots(),
    over(4, K23623, 0xE).not(V).kick(),
    over(5, K21421, 0x10).only(A).kick(),
    look(1, P623, 0x8).punch(),
    look(6, K623, 0x14).not(X).kick(),
    look(0, P236, 0x0).few_shots().punch(),
    look(2, K214, 0xA).or_in_air(0x16).when(When::AirHigh(0x28)).kick(),
];

const ROLENTO: &[Look] = &[
    over(5, P236236, 0xC).not(V).punch(),
    over(4, P214214, 0xA).only(A).punch(),
    over(3, K23623, 0x8).only(A).kick(),
    look(0, K623, 0x0).few_shots().kick(),
    look(1, K214, 0x2).kick(),
    look(6, P236, 0xE).punch(),
    look(7, P214, 0x18).punch(),
    look(0, ALL_PUNCHES, 0x1A),
    look(0, ALL_KICKS, 0x4).in_air().when(When::FallsLow(0x20)),
    look(0, LOW_MEDIUM_KICK, 0x1C).not(X).in_air().when(When::AirHigh(0x11)).skipped(),
    look(2, DOWN_UP, 0x6).not(X).alone().skipped(),
];

const DHALSIM: &[Look] = &[
    over(8, P412361236, 0x18).no_shots().punch().only(X),
    over(7, K23623, 0x10).only(A).kick(),
    over(6, P236236, 0xE).only(A).no_shots().punch(),
    over(9, P214214, 0x1A).only(A).no_shots().punch(),
    look(0, ALL_623, 0x0).or_in_air(0x0).when(When::OnceInAir),
    look(1, ALL_421, 0x0).or_in_air(0x0).when(When::OnceInAir),
    look(10, P41236, 0x4).only(X).no_shots().punch().skipped(),
    look(11, K41236, 0x6).only(X).no_shots().kick().skipped(),
    look(3, P63214, 0x4).no_shots().punch().not(X).skipped(),
    look(4, K63214, 0x6).no_shots().kick().not(X).skipped(),
    look(2, P236, 0x2).few_shots().punch(),
    look(5, K412, 0xC).not(X).when(When::Falling),
];

const ZANGIEF: &[Look] = &[
    over(3, P_CIRCLES, 0x16).not(V).punch(),
    over(4, K23623, 0x14).only(A).kick(),
    look(2, P_CIRCLE, 0xE).punch(),
    look(1, K_CIRCLE, 0x10).kick(),
    look(0, P623, 0xC).punch().not(X).skipped(),
    look(0, P632, 0xC).punch().only(X).skipped(),
    look(0, ALL_PUNCHES, 0x8),
    look(0, ALL_KICKS, 0xA),
];

const GEN: &[Look] = &[
    over(7, K21421, 0xE).only(A).in_air().of(19).when(When::AirHigh(0x18)).kick(),
    over(6, K23623, 0xC).kick().not(V).of(19),
    over(5, P23623, 0xA).punch().not(V).of(17),
    over(4, P21421, 0x8).only(A).punch().of(17),
    look(3, K28, 0x6).kick().of(19),
    look(2, P46, 0x4).not(X).skipped().punch().of(19),
    look(2, P46, 0x4).only(X).skipped().punch(),
    look(1, K623, 0x2).kick().of(17),
    look(0, P_FAST, 0x0).punch().of(17),
    look(0, ALL_KICKS, 0x10).not(X).skipped().when(When::OtherStance(17)),
    look(0, ALL_PUNCHES, 0x10).not(X).skipped().when(When::OtherStance(19)),
];

const BALROG: &[Look] = &[
    over(7, ANY_4646, 0x12).punch().only(X).when(When::OrKick(0x16)),
    over(8, K4646, 0x14).only(A).whole(),
    over(9, P4646, 0x12).only(A).punch(),
    look(4, P28, 0x8).not(X).punch().when(When::GettingUp),
    look(0, P46, 0x0).punch(),
    look(1, K46, 0x2).kick(),
    look(2, P43, 0x4).not(X).punch(),
    look(3, K43, 0x6).not(X).kick(),
    look(5, KEEP_PUNCHES, 0xA),
    look(6, KEEP_KICKS, 0xA),
];

const CAMMY: &[Look] = &[
    over(7, K1319, 0x14).only(A).whole(),
    over(6, K21421, 0x10).only(A).kick(),
    over(4, K23623, 0xC).not(V).kick(),
    look(8, P214, 0x18).punch().only(V),
    look(0, K623, 0x4).kick(),
    look(1, K236, 0x6).kick(),
    look(3, P1239, 0xA).punch(),
    look(2, P63214, 0x8).not(V).punch(),
    look(5, K214, 0x12).only(V).in_air().when(When::JumpsForward).kick(),
];

const HONDA: &[Look] = &[
    over(3, P4646, 0x2).not(V).punch(),
    over(7, P_CIRCLES, 0x12).only(A).whole(),
    look(4, P_CIRCLE, 0x10).punch(),
    over(5, K4646, 0x4).only(A).kick(),
    look(0, P46, 0x8).punch(),
    look(1, K28, 0xA).kick(),
    look(2, P_FAST, 0xC).punch(),
];

const BLANKA: &[Look] = &[
    over(5, P4646, 0xA).not(V).punch(),
    over(4, K1319, 0x10).only(A).kick(),
    look(1, P_FAST, 0x6).punch(),
    look(0, P46, 0x8).punch(),
    look(2, K46, 0xC).kick(),
    look(3, K28, 0xE).kick(),
    look(6, ALL_KICKS, 0x0).when(When::OrBack(2)),
];

const MIKA: &[Look] = &[
    over(7, P_CIRCLES, 0x1E).only(A).punch(),
    look(5, P_CIRCLE, 0x1A).punch(),
    look(2, K_CIRCLE, 0x20).kick(),
    over(6, P23623, 0x1C).only(A).punch(),
    over(0, K23623, 0x8).not(V).kick(),
    look(1, P214, 0x2).punch(),
    look(4, K214, 0x18).kick(),
    look(3, K63214, 0x14).in_air().kick().when(When::AirHigh(0x20)),
];

const CODY: &[Look] = &[
    over(4, P236236, 0x18).not(V).or(X, 0x1E).when(When::LaterIfX).punch(),
    over(5, K23623, 0x1A).only(A).kick(),
    look(1, P412, 0xA).not(X).when(When::Falling),
    look(3, P236, 0xE).few_shots().punch(),
    look(0, P214, 0x8).few_shots().punch(),
    look(2, K236, 0xC).kick(),
    look(6, START_236, 0x1C).not(X),
];

const VEGA: &[Look] = &[
    over(3, K1319, 0x12).not(V).kick().when(When::OrInCage(0x1E)),
    over(5, K4646, 0x1A).only(A).kick(),
    over(6, P4646, 0x1C).only(A).whole().when(When::HasClaw),
    look(1, K28, 0x6).kick().when(When::OrInCage(0x1E)),
    look(4, K16, 0x18).kick().only(V),
    look(0, P46, 0x4).punch(),
    look(2, P28, 0xA).punch(),
    look(0, ALL_PUNCHES, 0x0),
    look(0, ALL_KICKS, 0x2),
];

const KARIN: &[Look] = &[
    over(6, P236236, 0x10).not(V).punch(),
    over(8, K23623, 0x12).only(A).kick(),
    look(3, P623, 0x6).punch().by_look(),
    look(9, K_CIRCLE, 0x18).kick(),
    look(2, K2369, 0x4).kick().by_look(),
    look(0, P236, 0x2).punch().by_look(),
    look(1, K623, 0x8).kick().by_look(),
    look(7, P421, 0x14).punch().by_look(),
    look(4, P214, 0xA).punch().by_look(),
    look(4, K214, 0xA).kick().by_look().starting_at(2),
];

const JUNI: &[Look] = &[
    over(10, PUNCHES_AND_KICK, 0x1C).when(When::Never),
    over(11, K21421, 0x1E).not(V).kick(),
    over(4, K23623, 0xC).only(A).kick(),
    over(13, P23623, 0x22).when(When::Never),
    look(0, K623, 0x4).kick(),
    look(2, P63214, 0x8).punch(),
    look(8, K236, 0x18).kick(),
];

const JULI: &[Look] = &[
    over(10, PUNCHES_AND_KICK, 0x1C).when(When::Never),
    over(13, P23623, 0x22).when(When::Never),
    look(7, P_CIRCLE, 0x16).punch(),
    over(14, P4646, 0x26).not(V).punch(),
    over(4, K1319, 0xC).only(A).kick(),
    look(3, P1239, 0xA).punch(),
    look(9, K236, 0x10).or_in_air(0x12).when(When::JumpsForward).kick().or_else(Else::SkipInAir(2)),
    look(0, K28, 0x4).kick(),
    look(1, K46, 0x6).or_in_air(0x6).when(When::Rises).kick(),
];

/// What a character looks for, in order.
pub(super) fn looks(who: u8) -> &'static [Look] {
    match who {
        1 => KEN,
        2 => AKUMA,
        3 => CHARLIE,
        4 => CHUN_LI,
        5 => ADON,
        6 => SODOM,
        7 => GUY,
        8 => BIRDIE,
        9 => ROSE,
        10 => BISON,
        11 => SAGAT,
        12 => DAN,
        13 => SAKURA,
        14 => ROLENTO,
        15 => DHALSIM,
        16 => ZANGIEF,
        17 | 19 => GEN,
        21 => BALROG,
        22 => CAMMY,
        24 => HONDA,
        25 => BLANKA,
        26 => MIKA,
        27 => CODY,
        28 => VEGA,
        29 => KARIN,
        30 => JUNI,
        31 => JULI,
        _ => RYU,
    }
}

/// The number of the shadows of style V, which follow them for a while (`0x2E096`).
pub(super) fn shadows(who: u8) -> u8 {
    const ALL: [u8; 32] = [
        0x10, 0x12, 0x1E, 0x10, 0x18, 0x12, 0x12, 0x10, 0x10, 0x12, 0x14, 0x14, 0x10, 2, 0x16,
        8, //
        0, 0x18, 0x10, 0x18, 0x10, 0x10, 2, 0x10, 0, 4, 0, 0x12, 0x10, 0, 2, 2,
    ];
    ALL[usize::from(who)]
}

/// The number of provoking the other one (`0x2E0CC`).
pub(super) fn taunt(who: u8) -> u8 {
    const ALL: [u8; 32] = [
        0xC, 0xE, 0x18, 0xC, 0x12, 0xE, 0xE, 0xE, 0xC, 0xE, 0x10, 0x12, 0xE, 0x12, 0x10,
        0x14, //
        2, 0x12, 0xC, 0x12, 0xC, 0xC, 0, 0xC, 0xE, 0x12, 4, 0x10, 0x16, 0xC, 0x2A, 0x2A,
    ];
    ALL[usize::from(who)]
}

/// How many moves are looked for before the blow right after guarding. For most of them it is after all.
pub(super) fn answer_place(who: u8) -> usize {
    match who {
        3 | 24 => 4,
        12 | 16 | 25 | 27 => 6,
        11 => 8,
        _ => usize::MAX,
    }
}

/// A blow right after guarding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Answer {
    /// The special move that it is, and from which part.
    pub(super) id: u8,
    pub(super) part: u8,
    /// For how many steps the other one stops. For some more, nothing can hit who does it.
    pub(super) stop: u8,
    /// Its first animation, if it is not that of the first part.
    pub(super) show: Option<u8>,
    /// Its strength, if it is always the same.
    pub(super) strength: Option<u8>,
}

/// The one of a character, with style A or V.
pub(super) fn answer(who: u8, style: Style) -> Answer {
    // What there is not, or stays as it was.
    const NO: u8 = 0xFF;
    let [a, v] = match who {
        1 => [(0, 0xA, 0x15, 3, 4), (0x10, 0, 0x19, 0x28, NO)],
        2 => [(0, 0xA, 0x15, 0x44, NO), (0xC, 0, 0x1A, 0x43, NO)],
        3 => [(0xA, 0, 0x19, 5, NO), (0xE, 0, 0x18, 5, NO)],
        4 => [(0x14, 0, 0x14, 7, 2), (0x16, 0, 0x14, 6, 4)],
        5 => [(0x10, 0, 0x11, 0, 4), (2, 0xA, 0x1B, 1, 4)],
        6 => [(8, 0, 0x1A, 0x1A, 0), (0x10, 0, 0x1B, 0x1A, 0)],
        7 => [(0xC, 0, 0x12, 5, NO), (8, 0, 0x11, 6, NO)],
        8 => [(0xA, 0, 0x15, 3, NO), (0xE, 0, 0x16, 4, NO)],
        9 => [(6, 0, 8, NO, 0), (0x10, 0, 0x11, NO, 0)],
        10 => [(0x12, 0, 0x1C, 0x19, NO), (0xE, 0, 0x16, 0x19, NO)],
        11 => [(0x10, 0, 0xD, 0x1A, 4), (0xE, 0, 0x13, 0x13, 4)],
        12 => [(0xA, 0, 0x14, 1, NO), (4, 0, 0x17, 2, NO)],
        13 => [(4, 0, 0x18, 0x19, NO), (6, 0, 0x1C, 0x19, NO)],
        14 => [(0x12, 0, 0x18, NO, NO), (0x14, 0, 0x17, NO, NO)],
        15 => [(0xA, 0, 0x15, 0x16, NO), (0x12, 0, 0x1A, 0x16, NO)],
        16 => [(4, 0, 0x20, 8, 4), (6, 0, 0x16, 0x2E, 4)],
        17 => [(0x16, 0, 0x13, 8, 4), (0x14, 0, 0x10, 7, 4)],
        19 => [(0x16, 0, 0x18, 0xA, 4), (0x14, 0, 0x13, 9, 4)],
        21 => [(8, 0xA, 0x15, 3, 4), (0xE, 0, 0x15, 4, NO)],
        22 => [(0xE, 0, 0x14, 0x28, 4), (4, 0xC, 0x15, 0x28, 4)],
        24 => [(6, 0, 0x16, 0xB, 0), (6, 0, 0x17, 0xB, NO)],
        25 => [(0x16, 0, 0x15, 0x31, 4), (0x14, 0, 0x16, 0x31, NO)],
        26 => [(6, 0, 0x1C, 0x1E, NO), (6, 0, 0x18, 0x1E, NO)],
        27 => [(0x14, 0, 0x15, 0x18, NO), (0x16, 0, 0x1A, 0x19, NO)],
        28 => [(0xC, 0, 0x1A, 7, 4), (0xE, 0, 0x15, 7, NO)],
        29 => [(0xE, 0, 0x18, 0xC, 4), (0xE, 0, 0x17, 0xC, NO)],
        30 | 31 => [(0x10, 6, 0x14, 0x28, 4), (4, 0xC, 0x15, 0x28, 4)],
        _ => [(0, 0xA, 0x15, 0x16, 4), (0xE, 0, 0x16, 0x16, NO)],
    };
    let (id, part, stop, show, strength) = if style == Style::A { a } else { v };
    let there = |one: u8| (one != NO).then_some(one);
    Answer { id, part, stop, show: there(show), strength: there(strength) }
}

/// How a special move starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Start {
    /// Whether they attack since then, if this does not leave it as it was.
    pub(super) attacks: Option<bool>,
    /// Whether they look at the other one.
    pub(super) turns: bool,
    /// Its strength, if the buttons do not say it.
    pub(super) strength: Option<u8>,
}

/// How each move of a character starts.
pub(super) fn start(who: u8, id: u8, is_super: bool, is_in_air: bool) -> Start {
    if is_super && id == shadows(who) {
        return Start { attacks: None, turns: !is_in_air, strength: None };
    }
    let leaves = match (who, is_super) {
        (0, false) => id == 0xC,
        (1, false) => matches!(id, 0xC | 0xE | 0x14),
        (2, false) => matches!(id, 6 | 0x10 | 0x18 | 0x1A | 0x1C),
        (2, true) => matches!(id, 0x16 | 0x1E),
        (3, false) => id == 0xC,
        (8, false) => matches!(id, 4 | 0xC | 0x12),
        (21 | 29, false) => matches!(id, 0xC | 0x12),
        (5 | 24, false) => id == 0xE,
        (6, false) => matches!(id, 0 | 0x14),
        (6, true) => id == 6,
        (7, false) => matches!(id, 0 | 0xE),
        (7, true) => id == 0x14,
        (10, false) => matches!(id, 6 | 0xE | 0x10 | 0x12),
        (12, false) => matches!(id, 0xE | 0x12 | 0x14),
        (12, true) => matches!(id, 0x18 | 0x1C),
        (15, false) => matches!(id, 0x14 | 0x16),
        (15, true) => id == 0x10,
        (17 | 19, false) => matches!(id, 0x10 | 0x12),
        (22, false) => id == 0x18,
        (25, false) => matches!(id, 0 | 2 | 0x12),
        (26, _) => !matches!(id, 6),
        (27, false) => matches!(id, 2 | 0x10),
        (28, false) => matches!(id, 6 | 0xA | 0x16 | 0x1E),
        (28, true) => matches!(id, 0x12 | 0x1A | 0x1C | 0x1E),
        (30 | 31, true) => id == 0x1C,
        _ => false,
    };
    let clears = !is_super
        && match who {
            0 => id == 0x12,
            9 => id == 0xE,
            14 => matches!(id, 4 | 6 | 0x10 | 0x14),
            15 => matches!(id, 0 | 0xC),
            27 => id == 0x1C,
            28 => matches!(id, 0 | 2),
            30 | 31 => matches!(id, 0 | 0xE | 0x10 | 0x14 | 0x16 | 0x2A),
            _ => false,
        }
        || is_super && matches!((who, id), (9, 0xC) | (11, 0x16) | (27, 0x1E));
    let stays = match who {
        0 | 1 => id == 6,
        2 => {
            if is_super {
                id == 0x12
            } else {
                matches!(id, 6 | 8)
            }
        }
        4 => id == 4 && is_in_air,
        6 => matches!(id, 0xC | 0x18) && !is_super,
        10 => id == 6 || id == 0xE && is_in_air,
        17 | 19 => id == 0xE && is_in_air,
        12 => matches!(id, 0x12 | 0x1A) && !is_super,
        13 => id == 0x16,
        15 => id == 0xC,
        22 => id == 0x12,
        _ => false,
    };
    let strength = match (who, id, is_super) {
        (0..=2, 0x16, true) | (7 | 21 | 22, 0x14, true) | (24, 0x12, true) => Some(4),
        (12 | 28 | 30 | 31, 0x1C, true) | (27, 0x1E, true) => Some(4),
        (6, 0xC, false) | (27, 0xA, false) => Some(2),
        (12, 0x18, true) => Some(0),
        _ => None,
    };
    Start { attacks: if leaves { None } else { Some(!clears) }, turns: !stays, strength }
}

/// The motions that are forgotten when a move starts, by their place.
pub(super) fn forgets(who: u8, id: u8, is_super: bool) -> &'static [u8] {
    match (who, is_super) {
        (3, false) if id == 0 => &[1, 2, 4],
        (3, true) if id == 6 => &[1, 2, 4],
        (4, false) if id == 0xA => &[6],
        (4, true) if id == 0xE => &[6],
        (10, _) if !(is_super && id == shadows(who)) => &[0, 1, 2, 5, 6, 7, 8],
        (29, _) if matches!(id, 2 | 0x14) => &[0, 1, 3, 4, 5, 7],
        _ => &[],
    }
}

/// The motions that they start again when their style V does, one bit each.
pub(super) fn forgets_with_shadows(who: u8) -> u16 {
    match who {
        1 | 6 => 0b1011_1111,
        2 | 8 => 0xFFF,
        4 => 0b1_1111_1011,
        5 | 9 | 11 => 0x7F,
        10 | 12 | 14 | 21 | 22 => 0x1FF,
        13 => 7,
        15 | 17 | 19 => 0xFF,
        24 => 1,
        25 => 0b101_1111,
        26 | 29 => 0,
        27 => 0x3F,
        28 => 3,
        30 | 31 => 0x7FFF,
        _ => 0x1F,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_in_the_middle_for_some() {
        let is_inside = |who: &u8| answer_place(*who) < looks(*who).len();
        assert!((0..32).filter(is_inside).eq([3, 11, 12, 16, 24, 25, 27]));
    }

    /// Nobody can ask for a move that is not there.
    #[test]
    fn all_the_moves_are_there() {
        use crate::alpha::fight::{Special, moves::script};
        let mut missing = alloc::vec::Vec::new();
        // Nobody has these places.
        const NOBODY: [u8; 3] = [18, 20, 23];
        for who in (0..32).filter(|who| !NOBODY.contains(who)) {
            for look in looks(who).iter().filter(|look| !matches!(look.when, When::Never)) {
                let in_air = if let Place::Both(id) = look.place { Some(id) } else { None };
                let or_kick = match look.when {
                    When::OrKick(id) | When::OrInCage(id) => Some(id),
                    _ => None,
                };
                let other = look.other.map(|(_, id)| id);
                for id in [Some(look.id), in_air, or_kick, other].into_iter().flatten() {
                    let who = look.who.unwrap_or(who);
                    if script(who, Special { id, is_super: look.is_super }).is_none() {
                        missing.push((who, id, look.is_super));
                    }
                }
            }
        }
        assert_eq!(missing, []);
    }
}

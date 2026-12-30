//! The blows that only some characters have, or that they do in their own way.
//!
//! In the original each character has a program for them. Here there is a list, and a few ways to go on with a blow.

use super::{
    FLOOR, Player,
    blows::{Blow, Buttons, Side},
    effects,
    knife::{CODY, Hand},
    player::{Action, Asked, Jump},
};
use crate::{
    DataError,
    alpha::{
        character::{Character, Frame, List, Motion, Style, Way, word},
        sound::common,
    },
    rom::Memory,
};

/// Where the stick has to be for one of these blows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Any,
    Forward,
    Back,
    /// Forward or back.
    ToASide,
    /// With the usual blow that is chosen when the other one is near.
    Near,
    /// The same, and the stick forward or back.
    NearToASide,
}

/// How a blow goes on. The parts have the numbers of the original (`$7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Course {
    /// As the others.
    Usual,
    /// They go forward at this speed while the frame has a mark.
    Glide(i32),
    /// They go on this far with each frame that has a mark.
    Marks(i16),
    /// The same, with each step in which it has it.
    WhileMarked(i16),
    /// The mark of the frame says how far.
    ByMark,
    /// The same, and it goes on as the others.
    UsualByMark,
    /// The stride of the frame does.
    ByStride,
    /// In one of these, which the stride of the frame chooses.
    ByList(&'static [i16; 8]),
    /// They go on this far once, in the first frame with a mark. Then there is another part.
    Once(i16, u8),
    /// *Karin* steps as in her other blows, and it does not end before a mark.
    Pass,
    /// They slide while the frame has a mark (or while it does not), until they stop.
    Slide(Slide),
    /// They leave the floor and come down.
    Leap(Leap),
    /// *Charlie*, with the medium kick at a side.
    AfterMark,
    /// *Charlie*, with the strong kick at a side.
    ByChange,
    /// *R. Mika* goes back after her strong kick hits.
    BackAfterHit,
    /// *R. Mika*, with the medium kick.
    Follow,
    /// *Birdie* with style X jumps if he hits twice.
    TwoHits,
    /// *R. Mika*, when she throws herself crouched.
    Dive,
    /// *Sagat* can change his medium kick while the frame has a mark.
    Feint,
    /// *Dhalsim*, who has other ways to follow a blow with another one.
    Dhalsim,
    /// His weak punch with the stick back, which waits while the button is held.
    Hold,
    /// *Cody* takes the knife from the floor.
    TakeKnife,
    /// In the air.
    Air(Air),
}

/// The blows that change how they fall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Air {
    /// *Chun-Li* jumps again from the head of the other one.
    Stomp,
    /// *Adon* falls faster.
    KickDown,
    /// *Zangief*, who falls some more than the others.
    Drop,
    /// With an animation of the third list for the end.
    Fall(u8),
    /// *Gen* can kick again after a hit.
    Twice,
    /// *Balrog* goes to where the stick is.
    Steered,
    /// *Dhalsim*.
    Drill,
    /// *Akuma* goes down to where he looks (`0x37C62`).
    DiveKick,
}

/// The ways of sliding that there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slide {
    /// While the frame has a mark.
    Marked,
    /// The same, but it stops when they would go back.
    MarkedForward,
    /// The same, and then the frame ends.
    MarkedUntilStop,
    /// While it does not have it, and not back.
    Unmarked,
    /// The same, and then there is another part.
    ThenWait,
    /// From the first mark until they stop, with this motion.
    Whole(i32, i32),
    /// The same without seeing the next frames.
    WholeStill(i32, i32),
    /// From the first mark until they would go back, as *Vega* does.
    WholeUsual,
    /// From the first frame without a mark, for some steps.
    Timed(i32, i32),
    /// From the first mark until he stops, with another animation for the end.
    Dhalsim,
}

/// The ways of leaving the floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Leap {
    /// *Ryu* and *Akuma*. They are in the air while the frame does not have a mark.
    Unmarked,
    /// *Chun-Li*, back.
    Flip,
    /// *Cody*.
    Knee,
    /// *Charlie*.
    Step,
    /// *Zangief*, who falls in another way.
    Body,
    /// *Guy*, back.
    BackKick,
    /// *Vega*, with the strong kick, and forward with it.
    VegaKick,
    VegaForward,
    /// *Rolento*, who counts as in the air until the end.
    Hop,
}

/// One of these blows.
#[derive(Debug, PartialEq, Eq)]
pub struct Own {
    who: &'static [u8],
    styles: &'static [Style],
    blow: Blow,
    ask: Ask,
    /// The one of the fourth list that is seen, if it is not the usual one.
    animation: Option<u8>,
    /// The part where it starts.
    part: u8,
    /// To where they look.
    motion: Motion,
    /// How far they go when it starts.
    step: i16,
    course: Course,
}

const ALL: &[Style] = &Style::ALL;
const A_V: &[Style] = &[Style::A, Style::V];
const V_X: &[Style] = &[Style::V, Style::X];
const V: &[Style] = &[Style::V];
const X: &[Style] = &[Style::X];

const RYU: &[u8] = &[0, 18, 20, 23];
const AKUMA: u8 = 2;
const RYU_AND_AKUMA: &[u8] = &[0, 2, 18, 20, 23];

const fn button(name: &str) -> Blow {
    let [height, kind, strength] = *name.as_bytes() else { panic!() };
    Blow { is_low: height == b'L', is_kick: kind == b'K', strength: strength - b'1' }
}

const STILL: Motion = Motion { x: 0, y: 0, more_x: 0, more_y: 0 };

const fn slide(x: i32, more_x: i32) -> Motion {
    Motion { x, more_x, ..STILL }
}

const fn leap(x: i32, more_x: i32, y: i32, more_y: i32) -> Motion {
    Motion { x, y, more_x, more_y }
}

/// `S` is standing and `L` crouched, `P` a punch and `K` a kick, and then there is the strength.
const fn own(
    who: &'static [u8],
    styles: &'static [Style],
    name: &str,
    ask: Ask,
    animation: u8,
    part: u8,
    course: Course,
) -> Own {
    // Zero is one of the usual ones.
    let animation = if animation == 0 { None } else { Some(animation) };
    Own { who, styles, blow: button(name), ask, animation, part, motion: STILL, step: 0, course }
}

const fn moving(own: Own, motion: Motion) -> Own {
    Own { motion, ..own }
}

/// The first one that fits is the one that comes out.
static BLOWS: &[Own] = {
    use Ask::{Any, Back, Forward, Near, NearToASide, ToASide};
    use Course::{
        AfterMark, BackAfterHit, ByChange, ByList, ByMark, ByStride, Dive, Feint, Follow, Glide,
        Leap as Jump, Marks, Once, Pass, Slide as Go, TwoHits, Usual, UsualByMark, WhileMarked,
    };
    const MIKA: &[i16; 8] = &[0, 0xA, 8, 0x18, 0, 2, 0xA, 4];
    &[
        own(RYU_AND_AKUMA, ALL, "SP2", Forward, 0x1E, 4, Glide(0x2_0000)),
        moving(
            own(RYU, A_V, "SK2", Forward, 0x1F, 4, Jump(Leap::Unmarked)),
            leap(0x3_6000, 0, 0x4_0000, -0x6000),
        ),
        own(RYU, V_X, "SP3", Forward, 0x21, 6, Glide(0x3_8000)),
        own(&[1], ALL, "SK2", Forward, 0x1E, 4, Glide(0x2_0000)),
        Own { step: 0x10, ..own(&[1], ALL, "SK3", Forward, 0x1F, 6, ByMark) },
        moving(
            own(&[2], ALL, "SK2", Forward, 0x1F, 4, Jump(Leap::Unmarked)),
            leap(0x3_6000, 0, 0x4_0000, -0x6000),
        ),
        own(&[2], X, "SK3", Near, 0x22, 2, Usual),
        moving(own(&[3], ALL, "SK2", Forward, 0x20, 6, AfterMark), slide(0x3_0000, -0x1800)),
        moving(own(&[3], ALL, "SK2", Back, 0x20, 6, AfterMark), slide(-0x3_0000, 0x1800)),
        own(&[3], ALL, "SK3", ToASide, 0x1F, 4, ByChange),
        own(&[3], X, "SK1", ToASide, 0x21, 0xA, Jump(Leap::Step)),
        own(&[4], ALL, "LK2", Forward, 0x1E, 4, Jump(Leap::Flip)),
        moving(
            own(&[4], ALL, "LK3", Forward, 0x1F, 6, Jump(Leap::Flip)),
            leap(0x1_8000, 0, 0x7_8000, -0x5000),
        ),
        moving(
            own(&[5], ALL, "SP2", Forward, 0x1E, 4, Go(Slide::Unmarked)),
            slide(0x6_8000, -0x8000),
        ),
        own(&[6], ALL, "SK3", Any, 0, 2, Once(0x10, 4)),
        moving(
            own(&[6], ALL, "LK3", Any, 0, 2, Go(Slide::MarkedForward)),
            slide(0xA_0000, -0xC000),
        ),
        own(&[7], ALL, "SP2", Forward, 0x1E, 4, ByMark),
        own(&[7], ALL, "SK3", Any, 0, 4, WhileMarked(0x1C)),
        own(&[7], ALL, "LK3", Forward, 0x1F, 6, Jump(Leap::BackKick)),
        moving(
            own(&[7], ALL, "LK3", Any, 0, 4, Go(Slide::MarkedUntilStop)),
            slide(0x9_0000, -0x8000),
        ),
        own(&[8], ALL, "SP3", Near, 0, 4, TwoHits),
        own(&[8], ALL, "SK3", Forward, 0x1F, 2, Usual),
        own(&[8], ALL, "SK3", Any, 0, 4, Marks(0x10)),
        own(&[9], A_V, "SK3", Forward, 0x1F, 4, UsualByMark),
        own(&[9], ALL, "LK2", Forward, 0x1E, 4, Go(Slide::Whole(0xD_0000, -0xD000))),
        own(&[10], ALL, "LK3", Any, 0, 4, Go(Slide::WholeStill(0xC_0000, -0x8000))),
        own(&[11], ALL, "SK2", Any, 0, 2, Feint),
        own(&[12], ALL, "SK3", Any, 0, 4, Once(8, 4)),
        own(&[13], ALL, "SP3", Near, 0, 4, Once(0x18, 6)),
        own(&[13], ALL, "SK2", Forward, 0x1E, 4, Glide(0x2_0000)),
        own(&[14], ALL, "SK2", Forward, 0x1E, 4, Jump(Leap::Hop)),
        moving(own(&[14], ALL, "LK3", Any, 0, 4, Go(Slide::Marked)), slide(0xA_0000, -0xC000)),
        moving(
            own(&[16], X, "SP3", Forward, 0x20, 4, Jump(Leap::Body)),
            leap(0x12_0000, -0x1000, 0x4_8000, -0x6000),
        ),
        moving(
            own(&[16], V, "SP2", Forward, 0x21, 4, Jump(Leap::Body)),
            leap(0xA_0000, -0x1000, 0x4_8000, -0x6000),
        ),
        own(&[16], ALL, "LK2", Back, 0x1E, 2, Usual),
        own(&[16], ALL, "LK3", Back, 0x1F, 2, Usual),
        own(&[24], X, "SK2", ToASide, 0x1E, 2, Usual),
        own(&[24], X, "SK3", ToASide, 0x1F, 2, Usual),
        own(&[24], ALL, "SK2", Forward, 0x1E, 2, Usual),
        own(&[24], ALL, "SK3", Forward, 0x1F, 2, Usual),
        moving(
            own(&[25], ALL, "LP3", Forward, 0x1E, 4, Go(Slide::Marked)),
            slide(0x9_0000, -0x9000),
        ),
        Own { step: 0xC, ..own(&[26], ALL, "SP3", Any, 0, 4, ByList(MIKA)) },
        moving(own(&[26], ALL, "SK2", Forward, 0x22, 4, Follow), slide(0x2_0000, 0)),
        moving(own(&[26], X, "SK2", Back, 0x22, 4, Follow), slide(-0x1_0000, 0)),
        own(&[26], ALL, "SK2", Any, 0, 4, Follow),
        own(&[26], ALL, "SK3", Any, 0, 6, BackAfterHit),
        moving(own(&[26], X, "LP2", Any, 0, 4, Dive), leap(0x4_0000, 0, 0x5_0000, -0x8000)),
        moving(own(&[26], A_V, "LP2", Any, 0, 4, Dive), leap(0x4_0000, 0, 0x4_0000, -0x8000)),
        moving(own(&[26], ALL, "LP3", Any, 0, 8, Dive), leap(0x6_0000, -0x6000, 0x3_0000, -0x8000)),
        moving(own(&[26], ALL, "LK3", Any, 0, 4, Go(Slide::ThenWait)), slide(0x9_0000, -0x8000)),
        own(&[27], ALL, "SP2", Forward, 0x1E, 2, Usual),
        moving(
            own(&[27], ALL, "SK3", Forward, 0x1F, 4, Jump(Leap::Knee)),
            leap(0x3_6000, 0, 0x4_0000, -0x6000),
        ),
        own(&[27], ALL, "LK2", Any, 0, 6, Go(Slide::Timed(0x7_0000, -0x7000))),
        own(&[28], ALL, "SK3", Forward, 0x1E, 8, Jump(Leap::VegaForward)),
        own(&[28], ALL, "SK3", Any, 0, 2, Jump(Leap::VegaKick)),
        moving(
            own(&[28], ALL, "LK3", Any, 0, 4, Go(Slide::WholeUsual)),
            slide(0xE_0000, -0x1_0000),
        ),
        own(&[25], ALL, "SP2", NearToASide, 0x1F, 2, Usual),
        own(&[29], ALL, "SK2", Forward, 0x1E, 4, Pass),
        own(&[30, 31], ALL, "SK2", Forward, 0x1E, 4, ByStride),
    ]
};

/// Where they are in relation to the other one, and the stick.
#[derive(Clone, Copy)]
struct Place {
    side: Side,
    is_near: bool,
}

impl Ask {
    fn is_met(self, Place { side, is_near }: Place) -> bool {
        let is_to_a_side = side.is_forward || side.is_back;
        match self {
            Self::Any => true,
            Self::Forward => side.is_forward,
            Self::Back => side.is_back,
            Self::ToASide => is_to_a_side,
            Self::Near => is_near,
            Self::NearToASide => is_near && is_to_a_side,
        }
    }
}

/// *Dhalsim* has two of nearly everything.
mod dhalsim {
    use super::*;

    pub const INDEX: u8 = 15;
    /// The distances of style X, for the punches and the kicks, standing and crouched.
    const NEAR: [[u32; 2]; 2] = [[0x5_1F90, 0x5_2102], [0x5_21BE, 0x5_227C]];
    /// Where the others start.
    const MORE: u8 = 0x18;
    /// The blows that can follow each one.
    pub const LINKS: u32 = 0xD_CA2A;

    pub static USUAL: Own = own(&[INDEX], ALL, "SP1", Ask::Any, 0, 2, Course::Usual);
    pub static LOW_KICK: Own =
        own(&[INDEX], ALL, "LK1", Ask::Any, 0, 4, Course::Slide(Slide::Dhalsim));
    pub static HOLD: Own = own(&[INDEX], ALL, "SP1", Ask::Any, 0, 6, Course::Hold);
    pub static OTHER: Own = own(&[INDEX], ALL, "SP1", Ask::Any, 0, 4, Course::Dhalsim);

    pub fn blow(
        program: &Memory,
        style: Style,
        blow: Blow,
        side: Side,
        distance: i16,
    ) -> Result<(&'static Own, u8), DataError> {
        let is_low_kick = blow.is_low && blow.is_kick;
        // The computer chooses by the distance, whatever the style.
        let is_x = style == Style::X || side.is_ignored;
        if !is_x && !blow.is_low && blow.number() == 0 {
            const HELD: u8 = 0x37;
            return Ok(match (side.is_forward, side.is_back && style == Style::A) {
                (true, _) => (&USUAL, 0),
                (_, true) => (&HOLD, HELD),
                _ => (&OTHER, MORE),
            });
        }
        let (is_other, is_usual) = if is_x {
            let table = NEAR[usize::from(blow.is_low)][usize::from(blow.is_kick)];
            let at = Memory::encrypted(table + 2 * u32::from(blow.strength));
            let is_near = distance as u16 <= word(program, at)?;
            (is_near, is_near && is_low_kick)
        } else {
            (side.is_back, side.is_back == is_low_kick)
        };
        let index = blow.number() + if blow.is_low { 6 } else { 0 };
        let own = match (is_usual, is_low_kick) {
            (true, _) => &USUAL,
            (false, true) => &LOW_KICK,
            (false, false) => &OTHER,
        };
        Ok((own, index + if is_other { MORE } else { 0 }))
    }

    pub fn blow_in_air(
        program: &Memory,
        player: &Player,
        blow: Blow,
        side: Side,
        is_up: bool,
    ) -> Result<InAir, DataError> {
        const NEAR: [u32; 2] = [0x5_243A, 0x5_2540];
        const HIGH: i16 = 0x30;
        const DRILL_HEAD: u8 = 0x30;
        const DRILL_FEET: u8 = 0x31;
        let is_x = player.character.style == Style::X || side.is_ignored;
        let usual = InAir {
            list: List::Fourth,
            index: 0,
            own: None,
            gain: Some(blow.strength),
            is_slower: false,
        };
        let is_high = player.row() >= (FLOOR >> 16) as i16 + HIGH;
        if blow.is_low && (is_x || !is_up) && is_high && (blow.is_kick || blow.strength == 2) {
            let index = if blow.is_kick { DRILL_FEET + blow.strength } else { DRILL_HEAD };
            return Ok(InAir { index, own: Some(&DRILL), gain: Some(2), ..usual });
        }
        let is_other = if is_x {
            let table = NEAR[usize::from(blow.is_kick)];
            let at = Memory::encrypted(table + 2 * u32::from(blow.strength));
            player.distance as u16 <= word(program, at)?
        } else {
            side.is_back && !is_up && !blow.is_low
        };
        let first = if player.way == Way::None { 0xC } else { 0x12 };
        let index = first + blow.number() + if is_other { MORE } else { 0 };
        Ok(InAir { index, ..usual })
    }
}

/// The blow that comes out on the floor, and its animation in the fourth list.
pub(super) fn choose(
    program: &Memory,
    character: Character,
    blow: Blow,
    side: Side,
    distance: i16,
) -> Result<(Option<&'static Own>, u8), DataError> {
    let Character { index, style, .. } = character;
    if index == dhalsim::INDEX {
        let (own, animation) = dhalsim::blow(program, style, blow, side, distance)?;
        return Ok((Some(own), animation));
    }
    let usual = blow.animation(program, character, side, distance)?;
    let place = Place { side, is_near: !blow.is_low && usual.is_multiple_of(2) };
    let own = BLOWS.iter().find(|one| {
        one.blow == blow
            && one.who.contains(&index)
            && one.styles.contains(&style)
            && one.ask.is_met(place)
    });
    Ok((own, own.and_then(|one| one.animation).unwrap_or(usual)))
}

/// A blow in the air.
pub(super) struct InAir {
    pub list: List,
    pub index: u8,
    /// If they do not go on falling as they were.
    pub own: Option<&'static Own>,
    /// What the meter wins besides the usual.
    pub gain: Option<u8>,
    /// They go on at half of the speed.
    pub is_slower: bool,
}

static STOMP: Own = in_air(&[4], Air::Stomp);
static KICK_DOWN: Own = in_air(&[5], Air::KickDown);
static DROP: Own = in_air(&[16], Air::Drop);
static KNEE_DROP: Own = in_air(&[16], Air::Fall(0x2B));
static SPLASH: Own = in_air(&[16], Air::Fall(0x2C));
static TWO_KICKS: Own = in_air(&[19], Air::Twice);
static STEERED: Own = in_air(&[21], Air::Steered);
static DIVE_KICK: Own = in_air(&[AKUMA], Air::DiveKick);
static DRILL: Own = in_air(&[dhalsim::INDEX], Air::Drill);

const fn in_air(who: &'static [u8], air: Air) -> Own {
    own(who, ALL, "SP1", Ask::Any, 0, 0, Course::Air(air))
}

/// What comes out in the air.
pub(super) fn choose_in_air(
    program: &Memory,
    player: &Player,
    blow: Blow,
    side: Side,
    is_up: bool,
) -> Result<InAir, DataError> {
    const DIVES_OVER: i16 = (FLOOR >> 16) as i16 + 0x50;
    let Character { index, style, .. } = player.character;
    let is_to_a_side = player.way != Way::None;
    let is_x = style == Style::X;
    // Whether the stick is down.
    let is_down = blow.is_low;
    let usual = InAir {
        list: List::Fourth,
        index: blow.animation_in_air(is_to_a_side),
        own: None,
        gain: None,
        is_slower: false,
    };
    let other = |index| InAir { index, ..usual };
    let third = |index| InAir { list: List::Third, ..other(index) };
    let with = |own, one| InAir { own: Some(own), ..one };
    let of_side = |alone, to_a_side| if is_to_a_side { to_a_side } else { alone };
    Ok(match (index, blow.is_kick, blow.strength) {
        // Akuma
        (AKUMA, true, 1) if is_down && player.way == Way::Forward && player.row() > DIVES_OVER => {
            with(&DIVE_KICK, other(0x21))
        }
        // Chun-Li
        (4, true, 1) if is_down && !side.is_forward && !side.is_back => {
            with(&STOMP, other(of_side(0x20, 0x21)))
        }
        // Adon
        (5, true, _) if is_x => with(&KICK_DOWN, third(0x24 + blow.strength)),
        // Guy
        (7, false, 1) if is_down => InAir { is_slower: true, ..other(0x21) },
        // Birdie
        (8, false, 2) if is_down => InAir { gain: Some(2), ..other(0x1E) },
        // Rolento
        (14, true, 1) if is_down && is_x => InAir { is_slower: true, ..third(0x39) },
        (dhalsim::INDEX, ..) => return dhalsim::blow_in_air(program, player, blow, side, is_up),
        // Zangief
        (16, false, 2) if is_down && is_to_a_side => {
            InAir { gain: Some(1), ..with(&DROP, third(0x34)) }
        }
        (16, true, 0 | 1) if is_down && is_to_a_side => {
            InAir { gain: Some(1), ..with(&KNEE_DROP, third(0x35 + blow.strength)) }
        }
        (16, false, 1 | 2) if is_up && !is_to_a_side => {
            let first = if is_x { 0x40 } else { 0x37 };
            InAir { gain: Some(1), ..with(&SPLASH, third(first + blow.strength - 1)) }
        }
        // Gen
        (19, true, 2) => with(&TWO_KICKS, usual),
        // Balrog
        (21, false, 2) if is_x && !is_to_a_side => with(&STEERED, usual),
        // Honda
        (24, true, 1) if is_down && is_to_a_side && is_x => other(0x20),
        // R. Mika
        (26, false, 2) if is_down && is_to_a_side => other(0x20),
        (26, true, 0) if is_down && is_to_a_side => other(0x21),
        // Cody, with the knife
        (27, false, strength) if player.hand == Hand::Holds => {
            other(strength + of_side(0x29, 0x2C))
        }
        _ => usual,
    })
}

/// Whether what they press can follow a blow that has hit (`0x2EB06`).
pub(super) fn can_link(
    program: &Memory,
    character: Character,
    from: Blow,
    to: Blow,
    side: Side,
) -> Result<bool, DataError> {
    const LINKS: u32 = 0xD_C9EA;
    /// Those that they have of their own cannot.
    const NOT_TO_A_SIDE: u32 = 0xD_CA72;
    let list = |table: u32| {
        let offset = word(program, table + 2 * u32::from(character.index))?;
        Ok(table + u32::from(offset))
    };
    let index = 2 * u32::from(from.number() + if from.is_low { 6 } else { 0 });
    let links = word(program, list(LINKS)? + index)?;
    if links >> (to.number() + if to.is_low { 6 } else { 0 }) & 1 == 0 {
        return Ok(false);
    }
    if !side.is_forward && !side.is_back {
        return Ok(true);
    }
    let own = word(program, list(NOT_TO_A_SIDE)? + if to.is_low { 2 } else { 0 })?;
    Ok(own >> (2 * to.number() + u8::from(!side.is_forward)) & 1 == 0)
}

/// The same for *Dhalsim*, with the stick back.
fn dhalsim_can_link(program: &Memory, from: Blow, to: Blow, side: Side) -> Result<bool, DataError> {
    let index = 2 * u32::from(from.number() + if from.is_low { 6 } else { 0 });
    let links = word(program, dhalsim::LINKS + index)?;
    Ok(side.is_back && links >> (to.number() + if to.is_low { 6 } else { 0 }) & 1 != 0)
}

impl Own {
    pub(super) fn part(&self) -> u8 {
        self.part
    }

    /// *Cody* slides, which takes random numbers some of the times.
    pub(super) fn raises_dust(&self, part: u8) -> bool {
        part == 8 && matches!(self.course, Course::Slide(Slide::Timed(..)))
    }

    /// Whether they are crouched.
    pub(super) fn is_low(&self, blow: Blow, part: u8) -> bool {
        blow.is_low
            && match self.course {
                Course::Leap(Leap::Flip) => part == 8,
                Course::Air(_) => false,
                _ => true,
            }
    }
}

/// With its animation.
pub(super) static TAKES_KNIFE: (Option<&Own>, u8) =
    (Some(&own(&[CODY], ALL, "LP1", Ask::Any, 0, 4, Course::TakeKnife)), 0x22);

impl Player {
    /// *Cody* can hit as soon as he has the knife.
    fn go_on_taking(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
    ) -> Result<(), DataError> {
        const PUNCHES: u16 = 7;
        if self.hand == Hand::Holds {
            if self.pressed >> 8 & PUNCHES != 0 {
                self.action = Action::start_attack(Blow { is_low: asked.down, ..blow });
                return self.animation.step(program);
            }
            self.take_mark();
        }
        if self.animation.is_over() {
            return self.start_standing(program);
        }
        self.animation.step(program)
    }

    /// Starts one of these, before its animation.
    pub(super) fn start_own(&mut self, own: &Own) {
        // That of *Rolento* keeps what was left of the last one, which his moves look at.
        if own.course != Course::Leap(Leap::Hop) {
            self.motion = own.motion;
        }
        self.go_on(own.step);
        match own.course {
            Course::ByChange => self.harm.timer = u16::MAX,
            Course::Hold => self.harm.timer = 0x20,
            Course::TwoHits => self.harm.timer = 0,
            Course::TakeKnife => self.is_attacking = false,
            Course::Leap(Leap::Hop | Leap::BackKick) => self.is_in_air = true,
            // The one that starts in the air.
            Course::Leap(Leap::Flip) if own.part == 6 => {
                self.is_in_air = true;
                self.y += 0x10 << 16;
            }
            _ => {}
        }
    }

    fn change_part(&mut self, part: u8) {
        if let Action::Attack { part: now, .. } = &mut self.action {
            *now = part;
        }
    }

    /// Moves to where they look, or away from it, with 16 bits of fraction.
    fn advance(&mut self, columns: i32) {
        self.x += if self.looks_right { columns } else { -columns };
    }

    fn slide_forward(&mut self) {
        self.advance(self.motion.x);
        self.motion.x += self.motion.more_x;
    }

    /// Moves in the air, and says whether they are on the floor.
    fn fly_forward(&mut self) -> bool {
        self.slide_forward();
        self.y += self.motion.y;
        self.motion.y += self.motion.more_y;
        self.y >> 16 <= FLOOR >> 16
    }

    /// The same, with what the frame says of where the feet are.
    fn fall_forward(&mut self) -> bool {
        self.fly_forward();
        self.row() + i16::from(self.animation.frame.rise) < (FLOOR >> 16) as i16
    }

    fn come_down(&mut self, part: u8) {
        self.touch_floor(part);
        self.y = FLOOR;
    }

    /// The same, but the fraction of the row stays.
    fn touch_floor(&mut self, part: u8) {
        self.y = FLOOR | self.y & 0xFFFF;
        self.is_in_air = false;
        self.change_part(part);
    }

    /// What the frame says once, and not again.
    fn take_mark(&mut self) -> u8 {
        core::mem::take(&mut self.animation.frame.mark)
    }

    /// Ends the blow if its animation does, and goes on with it if not.
    fn end_or_step(&mut self, program: &Memory, is_low: bool) -> Result<(), DataError> {
        if !self.animation.is_over() {
            return self.animation.step(program);
        }
        if is_low { self.start_crouch(program) } else { self.start_standing(program) }
    }

    /// Goes on with one of these blows.
    pub(super) fn go_on_with(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
        part: u8,
        own: &Own,
    ) -> Result<(), DataError> {
        let is_low = blow.is_low;
        let has_mark = self.animation.frame.mark != 0;
        match own.course {
            Course::Usual => return self.go_on_as_usual(program, asked, blow),
            Course::Dhalsim => return self.go_on_as_dhalsim(program, asked, blow),
            Course::Hold => return self.go_on_holding(program, asked, blow, part),
            Course::TakeKnife => return self.go_on_taking(program, asked, blow),
            Course::Slide(kind) => return self.go_on_sliding(program, asked, blow, part, kind),
            Course::Leap(kind) => return self.go_on_leaping(program, blow, part, kind),
            Course::Dive => return self.go_on_diving(program, part),
            Course::Air(kind) => return self.go_on_in_air(program, asked, blow, part, kind),
            Course::Feint => {
                const FEINT: u8 = 0x1F;
                if part == 2 {
                    let is_changed = has_mark
                        && self.character.style != Style::X
                        && asked.buttons.0 & Buttons::MEDIUM_KICK != 0;
                    if is_changed || !has_mark {
                        self.change_part(4);
                    }
                    if is_changed {
                        return self.show_from(program, List::Third, FEINT);
                    }
                }
                return self.go_on_as_usual(program, asked, blow);
            }
            Course::UsualByMark => {
                let columns = self.take_mark() as i8;
                self.go_on(columns.into());
                return self.go_on_as_usual(program, asked, blow);
            }
            Course::Marks(_)
            | Course::WhileMarked(_)
            | Course::ByMark
            | Course::ByStride
            | Course::ByList(_)
            | Course::Follow => {
                if matches!(own.course, Course::ByList(_)) && self.animation.is_over() {
                    return self.start_standing(program);
                }
                self.animation.step(program)?;
                let frame = &mut self.animation.frame;
                let columns = match own.course {
                    Course::Marks(columns) => {
                        if core::mem::take(&mut frame.mark) == 0 {
                            0
                        } else {
                            columns
                        }
                    }
                    Course::WhileMarked(columns) if frame.mark != 0 => columns,
                    Course::WhileMarked(_) => 0,
                    Course::ByMark => core::mem::take(&mut frame.mark).into(),
                    Course::ByStride => (core::mem::take(&mut frame.stride) as u8).into(),
                    Course::ByList(list) => {
                        list[usize::from(core::mem::take(&mut frame.stride) as u8 & 7)]
                    }
                    _ => {
                        if frame.stride == 0 {
                            self.advance(self.motion.x);
                        }
                        0
                    }
                };
                self.go_on(columns);
                if self.animation.is_over() && !matches!(own.course, Course::ByList(_)) {
                    return self.start_standing(program);
                }
                return Ok(());
            }
            Course::Glide(speed) => {
                if has_mark && !self.animation.is_over() {
                    self.advance(speed);
                }
            }
            Course::Once(columns, next) => {
                if has_mark && part == own.part && !self.animation.is_over() {
                    self.take_mark();
                    self.change_part(next);
                    self.go_on(columns);
                }
            }
            Course::Pass => {
                const LAST: u8 = 0x80;
                if part == 4 && self.animation.frame.mark & LAST != 0 {
                    self.change_part(6);
                }
                if part == 4 || !self.animation.is_over() {
                    self.animation.step(program)?;
                    self.follow_frame(blow);
                    return Ok(());
                }
            }
            Course::AfterMark => match part {
                6 => {
                    if !has_mark {
                        self.change_part(8);
                    }
                    return self.animation.step(program);
                }
                _ => {
                    if !has_mark && !self.animation.is_over() {
                        self.slide_forward();
                    }
                }
            },
            Course::ByChange => {
                const SPEED: i32 = 3 << 16;
                const LAST: u8 = 0x16;
                let Frame { stride, mark, .. } = self.animation.frame;
                if !self.animation.is_over() && (u16::from(mark) != self.harm.timer || stride != 0)
                {
                    self.harm.timer = mark.into();
                    if mark == LAST {
                        self.take_mark();
                    }
                    if matches!(mark, 0 | 4) {
                        self.advance(SPEED);
                    }
                }
            }
            Course::BackAfterHit => {
                if !self.animation.is_over() {
                    if part == 6 && self.has_hit {
                        self.change_part(8);
                    } else if part == 8 && self.animation.frame.stride == 0 {
                        self.go_on(-3);
                    }
                }
            }
            Course::TwoHits => return self.hit_twice(program, asked, part),
        }
        self.end_or_step(program, is_low)
    }

    fn go_on_sliding(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
        part: u8,
        kind: Slide,
    ) -> Result<(), DataError> {
        const STEPS: u16 = 0xC;
        let has_mark = self.animation.frame.mark != 0;
        let is_over = self.animation.is_over();
        match (kind, part) {
            (Slide::Marked, _) => {
                if has_mark && !is_over {
                    self.slide_forward();
                }
            }
            (Slide::MarkedForward, _) => {
                if has_mark && !is_over && self.motion.x >= 0 {
                    self.slide_forward();
                }
            }
            (Slide::MarkedUntilStop, _) => {
                if has_mark && !is_over {
                    self.slide_forward();
                    if self.motion.x < 0 {
                        self.animation.steps = 1;
                        self.animation.step(program)?;
                    }
                }
            }
            (Slide::Unmarked, _) => {
                if !has_mark && !is_over {
                    self.slide_forward();
                    if self.motion.x < 0 {
                        self.motion = Motion::default();
                    }
                }
            }
            (Slide::ThenWait, 4) => {
                if !has_mark {
                    self.slide_forward();
                    if self.motion.x < 0 {
                        self.change_part(6);
                        return Ok(());
                    }
                }
                return self.animation.step(program);
            }
            (Slide::Whole(x, more_x) | Slide::WholeStill(x, more_x), 4) => {
                if has_mark {
                    self.change_part(6);
                    self.motion = Motion { x, more_x, ..Motion::default() };
                }
                return self.animation.step(program);
            }
            (Slide::Whole(..) | Slide::WholeStill(..), 6) => {
                self.slide_forward();
                let is_still = matches!(kind, Slide::WholeStill(..));
                if !is_still && asked.view.pictures & 3 == 0 {
                    self.made.push(effects::puff_at(self, effects::DUST, [-0x30, 0]));
                }
                if self.motion.x == 0 {
                    self.change_part(8);
                    self.x &= !0xFFFF;
                    if is_still {
                        self.animation.steps = 1;
                    }
                } else if is_still {
                    return Ok(());
                }
                return self.animation.step(program);
            }
            (Slide::Dhalsim, 4) => {
                self.motion.x = (8 + 2 * i32::from(blow.strength)) << 16;
                self.motion.more_x = -0x1_0000;
                self.change_part(6);
                return self.animation.step(program);
            }
            (Slide::Dhalsim, 6) => {
                if has_mark {
                    self.change_part(8);
                }
                return self.animation.step(program);
            }
            (Slide::Dhalsim, 8) => {
                const END: u8 = 0x34;
                self.slide_forward();
                if self.motion.x == 0 {
                    self.change_part(0xA);
                    return self.show_from(program, List::Fourth, END + blow.strength);
                }
                return self.animation.step(program);
            }
            (Slide::WholeUsual, 4) => {
                if has_mark {
                    self.change_part(6);
                }
                return self.go_on_as_usual(program, asked, blow);
            }
            (Slide::WholeUsual, 6) => {
                self.slide_forward();
                if self.motion.x < 0 {
                    self.change_part(8);
                }
                return self.go_on_as_usual(program, asked, blow);
            }
            (Slide::Timed(x, more_x), 6) => {
                self.go_on_as_usual(program, asked, blow)?;
                if self.animation.frame.mark == 0 {
                    self.change_part(8);
                    self.harm.timer = STEPS;
                    self.motion = Motion { x, more_x, ..Motion::default() };
                }
                return Ok(());
            }
            (Slide::Timed(..), 8) => {
                self.slide_forward();
                if self.harm.timer == 0 {
                    self.change_part(0xA);
                    self.animation.steps = 1;
                }
                self.harm.timer = self.harm.timer.wrapping_sub(1);
                return self.animation.step(program);
            }
            _ => {}
        }
        self.end_or_step(program, blow.is_low)
    }

    fn go_on_leaping(
        &mut self,
        program: &Memory,
        blow: Blow,
        part: u8,
        kind: Leap,
    ) -> Result<(), DataError> {
        const FLIP_BACK: Motion = leap(-0x1_8000, 0, 0x7_8000, -0x6800);
        const STEP: Motion = leap(0x4_0000, 0, 0x4_8000, -0x8000);
        const BACK_KICK: Motion = leap(-0x2_8000, 0, 0x5_8000, -0x5000);
        const VEGA: Motion = leap(0x2_0000, 0, 0x6_0000, -0xA800);
        const VEGA_FORWARD: Motion = leap(0x5_0000, -0x1000, 0x2_E000, -0x5400);
        /// What *Ryu* says when he touches them.
        const TOUCHES: u8 = 0xD;
        let has_mark = self.animation.frame.mark != 0;
        match (kind, part) {
            (Leap::Unmarked, 4) if !has_mark => {
                if self.character.index != AKUMA && core::mem::take(&mut self.has_hit) {
                    self.say_voice(program, TOUCHES)?;
                }
                self.is_in_air = true;
                if self.fly_forward() {
                    self.touch_floor(6);
                    if self.character.index != AKUMA {
                        self.say_on_floor(common::LAND);
                    }
                    self.is_attacking = false;
                    return self.show_from(program, List::Fourth, 0x20);
                }
            }
            (Leap::Flip, 4) => {
                self.animation.step(program)?;
                let mark = self.animation.frame.mark as i8;
                if mark >= 0 {
                    self.is_in_air = true;
                }
                if mark == 0 {
                    self.change_part(6);
                    self.motion = FLIP_BACK;
                }
                return Ok(());
            }
            (Leap::Flip, 6) => {
                if self.fly_forward() && self.motion.y < 0 {
                    self.come_down(8);
                    self.say_on_floor(common::LAND);
                    if blow.strength == 2 {
                        self.looks_right = !self.looks_right;
                    }
                    return self.show_from(program, List::Fourth, 0x22);
                }
            }
            (Leap::Flip, _) => return self.end_or_step(program, true),
            (Leap::Knee, 4) => {
                if !has_mark {
                    self.change_part(6);
                    self.is_in_air = true;
                }
            }
            (Leap::Knee, 6) => {
                if self.fall_forward() {
                    self.come_down(8);
                    self.say_on_floor(common::LAND);
                    self.animation.steps = 1;
                    self.x &= !0xFFFF;
                }
            }
            (Leap::Step, 0xA) => {
                let columns = core::mem::take(&mut self.animation.frame.stride);
                self.go_on(columns.into());
                if has_mark {
                    self.change_part(0xC);
                    self.motion = STEP;
                    self.is_in_air = true;
                }
            }
            (Leap::Step, 0xC) => {
                if self.fly_forward() {
                    self.come_down(0xE);
                    self.say_on_floor(common::LAND);
                    return self.show_from(program, List::Third, 0x31);
                }
            }
            (Leap::Step, _) => return self.end_or_step(program, true),
            (Leap::Body, 4) => {
                if !has_mark {
                    self.change_part(6);
                    self.is_in_air = true;
                }
            }
            (Leap::Body, 6) => {
                self.fall_forward();
                let is_down = self.motion.y < 0;
                if is_down {
                    self.change_part(8);
                }
                self.motion.x = if is_down && blow.strength == 2 { 0x2_0000 } else { 0x2_4000 };
                self.motion.more_x = -0x800;
            }
            (Leap::Body, 8) => {
                if self.fall_forward() {
                    self.come_down(0xA);
                    return self.show_from(program, List::Third, 0x2C);
                }
            }
            (Leap::BackKick, 6) => {
                if has_mark {
                    self.change_part(8);
                    self.motion = BACK_KICK;
                }
            }
            (Leap::BackKick, 8) => {
                if self.fly_forward() && self.motion.y < 0 {
                    self.come_down(2);
                    return self.show_from(program, List::Fourth, 0x20);
                }
            }
            (Leap::VegaKick, 2) => {
                if has_mark {
                    self.take_mark();
                    self.change_part(4);
                    self.is_in_air = true;
                    self.motion = VEGA;
                }
            }
            (Leap::VegaKick, 4) => {
                if self.fly_forward() {
                    self.come_down(6);
                    self.say_on_floor(common::LAND);
                    self.animation.steps = 1;
                }
                if has_mark {
                    return Ok(());
                }
            }
            (Leap::VegaForward, 8) => {
                self.animation.step(program)?;
                if self.take_mark() != 0 {
                    self.change_part(0xA);
                    self.go_on(0x18);
                    self.is_in_air = true;
                    self.motion = VEGA_FORWARD;
                }
                return Ok(());
            }
            (Leap::VegaForward, 0xA) => {
                let is_on_floor = self.fly_forward();
                if !has_mark {
                    self.animation.step(program)?;
                }
                if !is_on_floor {
                    return Ok(());
                }
                self.come_down(0xC);
                self.say_on_floor(common::LAND);
                self.animation.steps = 1;
            }
            (Leap::Unmarked, 4) => {}
            _ => {
                if kind == Leap::Hop && self.animation.is_over() {
                    self.is_in_air = false;
                }
                return self.end_or_step(program, blow.is_low);
            }
        }
        self.animation.step(program)
    }

    /// Starts one of those in the air, after its animation.
    pub(super) fn start_own_in_air(&mut self, own: &'static Own, blow: Blow) {
        const STEERED: i32 = 0x1_8000;
        self.action = Action::Attack { blow, part: own.part, own: Some(own) };
        if own.course == Course::Air(Air::Steered) {
            self.motion.x = STEERED;
        }
    }

    fn go_on_in_air(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
        part: u8,
        kind: Air,
    ) -> Result<(), DataError> {
        let to_the_front = |columns: i32| if self.looks_right { columns } else { -columns };
        match kind {
            Air::Stomp if self.has_hit => {
                const JUMPS: u8 = 0x10;
                self.say_voice(program, JUMPS)?;
                self.stomp(asked);
                return Ok(());
            }
            Air::Stomp => {
                self.go_through_air();
                if self.motion.y < 0 && self.row() <= (FLOOR >> 16) as i16 {
                    return self.land_facing(program, asked);
                }
            }
            Air::KickDown => {
                const SPEED: [i32; 3] = [0x8000, 0x1_0000, 0x1_8000];
                match part {
                    0 => {
                        self.motion.x += to_the_front(SPEED[usize::from(blow.strength)]);
                        self.motion.more_x += to_the_front(-0x600);
                        self.motion.y = 0x4_8000;
                        self.motion.more_y = -0x5000;
                        self.change_part(2);
                    }
                    2 => {
                        self.go_through_air();
                        if self.motion.y < 0 {
                            self.change_part(4);
                        }
                    }
                    4 => {
                        self.motion.more_y -= 0x2000;
                        self.go_through_air();
                        if self.row() <= (FLOOR >> 16) as i16 {
                            self.come_down(6);
                            self.say_on_floor(common::LAND);
                        }
                        const WAITS: u8 = 0x80;
                        if self.animation.frame.mark & WAITS != 0 {
                            return Ok(());
                        }
                    }
                    _ if self.animation.is_over() => return self.start_standing(program),
                    _ => {}
                }
            }
            Air::Drop => {
                const UNDER: i16 = 0x14;
                if self.go_through_air() && self.row() <= (FLOOR >> 16) as i16 - UNDER {
                    self.is_attacking = false;
                    return self.land_facing(program, asked);
                }
            }
            Air::Fall(end) => {
                if self.go_through_air() {
                    self.is_attacking = false;
                    self.land_facing(program, asked)?;
                    if self.action == Action::Jump(Jump::Land) {
                        return self.show_from(program, List::Third, end);
                    }
                    return Ok(());
                }
            }
            Air::Twice => {
                const AGAIN: u8 = 0x1E;
                let frame = self.animation.frame;
                let is_asked = if self.is_alone() {
                    self.asked_stick() & 2 != 0
                } else {
                    asked.buttons.0 & Buttons::STRONG_KICK != 0
                };
                if self.has_hit && frame.stride != 0 && is_asked {
                    let index = AGAIN + u8::from(self.way != Way::None);
                    return self.show_from(program, List::Fourth, index);
                }
                self.go_through_air();
                if self.row() + i16::from(frame.rise) <= (FLOOR >> 16) as i16 {
                    return self.land_facing(program, asked);
                }
            }
            Air::Steered => {
                if asked.forward {
                    self.advance(self.motion.x);
                } else if asked.back {
                    self.advance(-self.motion.x);
                }
                self.y += self.motion.y;
                self.motion.y += self.motion.more_y;
                if self.motion.y < 0 && self.row() <= (FLOOR >> 16) as i16 {
                    return self.land_facing(program, asked);
                }
            }
            Air::DiveKick => {
                if part == 0 {
                    self.motion.x = to_the_front(0x4_0000);
                    self.motion.y = -0x4_C000;
                    self.change_part(2);
                }
                self.x += self.motion.x;
                self.y += self.motion.y;
                if self.y >> 16 <= FLOOR >> 16 {
                    self.y = FLOOR | self.y & 0xFFFF;
                    self.is_in_air = false;
                    return self.start_standing(program);
                }
            }
            Air::Drill => match part {
                0 => {
                    const MOTIONS: [[i32; 2]; 3] =
                        [[0x5_4000, -0x1_F000], [0x3_4000, -0x2_E000], [0x1_4000, -0x3_D000]];
                    let index = if blow.is_kick { usize::from(blow.strength) } else { 0 };
                    let [x, y] = MOTIONS[index];
                    self.motion.x = to_the_front(x);
                    self.motion.y = y;
                    self.change_part(2);
                    return Ok(());
                }
                2 => {
                    self.x += self.motion.x;
                    self.y += self.motion.y;
                    if self.row() <= (FLOOR >> 16) as i16 {
                        const WAIT: u16 = 8;
                        self.touch_floor(4);
                        self.say_on_floor(common::LAND);
                        self.is_attacking = false;
                        self.harm.timer = WAIT;
                        return self.show(program, 0x10);
                    }
                }
                _ => {
                    self.harm.timer = self.harm.timer.wrapping_sub(1);
                    if self.harm.timer == 0 {
                        return self.start_standing(program);
                    }
                }
            },
        }
        self.animation.step(program)
    }

    /// Jumps from the other one, away from the edges of the view.
    fn stomp(&mut self, asked: Asked<'_>) {
        const SIDE: i32 = 0x1_8000;
        const JUMP: Motion = leap(0x4_0000, -0x500, 0x6_0000, -0x4800);
        const EDGES: [i16; 2] = [0x60, 0x120];
        self.is_attacking = false;
        self.action = Action::Jump(Jump::Air);
        let stick = match (asked.forward, asked.back) {
            (true, _) => SIDE,
            (_, true) => -SIDE,
            _ => 0,
        };
        let stick = if self.looks_right { stick } else { -stick };
        let column = asked.view.place(self.column());
        let is_to_the_right = if column < EDGES[0] {
            true
        } else if column > EDGES[1] || self.motion.x < 0 {
            false
        } else {
            self.motion.x > 0 || self.looks_right
        };
        let sign = if is_to_the_right { 1 } else { -1 };
        self.motion = Motion { x: sign * JUMP.x + stick, more_x: sign * JUMP.more_x, ..JUMP };
        self.way = if (self.motion.x > 0) == self.looks_right { Way::Forward } else { Way::Back };
    }

    /// *R. Mika*, with a crouched punch.
    fn go_on_diving(&mut self, program: &Memory, part: u8) -> Result<(), DataError> {
        let has_mark = self.animation.frame.mark != 0;
        match part {
            4 | 8 if has_mark => self.animation.step(program),
            4 | 8 => {
                self.is_in_air = true;
                self.slide_forward();
                self.motion.y += self.motion.more_y;
                self.y += self.motion.y;
                if part == 8 && self.has_hit {
                    self.come_down(0xA);
                    return self.show_from(program, List::Fourth, 0x1F);
                }
                if self.y >> 16 >= FLOOR >> 16 {
                    return if part == 8 { Ok(()) } else { self.animation.step(program) };
                }
                self.come_down(if part == 8 { 0xC } else { 6 });
                if part == 8 { Ok(()) } else { self.show_from(program, List::Fourth, 0x1E) }
            }
            0xC => {
                if !has_mark {
                    self.advance(self.motion.x);
                }
                if self.has_hit {
                    self.come_down(0xA);
                    return self.show_from(program, List::Fourth, 0x1F);
                }
                self.end_or_step(program, true)
            }
            _ => self.end_or_step(program, true),
        }
    }

    /// *Birdie*: after hitting twice, he jumps with the stick up.
    fn hit_twice(&mut self, program: &Memory, asked: Asked<'_>, part: u8) -> Result<(), DataError> {
        const JUMP: Motion = leap(0x2_0000, 0, 0x8_0000, -0xC000);
        if part == 6 {
            if self.fall_forward() {
                self.y = FLOOR;
                return self.start_standing(program);
            }
            if self.motion.y < 0 {
                self.motion.more_y = -0x4000;
            }
            return self.animation.step(program);
        }
        if self.has_hit && !self.animation.is_over() {
            self.has_hit = false;
            self.harm.timer += 1;
            if self.harm.timer == 2 && self.character.style == Style::X && asked.up {
                self.change_part(6);
                self.is_in_air = true;
                self.motion = JUMP;
                return self.show_from(program, List::Fourth, 0x20);
            }
        }
        self.end_or_step(program, false)
    }

    /// *Dhalsim* with the arm back.
    fn go_on_holding(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
        part: u8,
    ) -> Result<(), DataError> {
        const LONG: u8 = 0x38;
        const RELEASED: u8 = 0x18;
        match part {
            6 if self.harm.timer == 0 => {
                self.change_part(8);
                self.show_from(program, List::Fourth, LONG)?;
                self.take_mark();
                Ok(())
            }
            6 => {
                self.harm.timer -= 1;
                if (self.inputs[0] >> 8) as u8 & Buttons::WEAK_PUNCH != 0 {
                    return self.animation.step(program);
                }
                self.change_part(2);
                self.show_from(program, List::Fourth, RELEASED)
            }
            2 => self.go_on_as_usual(program, asked, blow),
            8 if self.animation.frame.mark != 1 => {
                self.change_part(4);
                Ok(())
            }
            _ => self.go_on_as_dhalsim(program, asked, blow),
        }
    }

    fn go_on_as_dhalsim(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        blow: Blow,
    ) -> Result<(), DataError> {
        if self.animation.is_over() || self.repeat(asked, blow) {
            return self.end_or_step(program, blow.is_low);
        }
        if let Some(to) = asked.blow().filter(|_| self.has_hit) {
            let side = Side { is_forward: asked.forward, is_back: asked.back, is_ignored: false };
            if self.doing.is_free || dhalsim_can_link(program, blow, to, side)? {
                self.action = Action::start_attack(to);
            }
        }
        self.animation.step(program)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blow_of_their_own_needs_the_stick_and_the_style() {
        let program = Memory::plain(alloc::vec![0; 0xE_0000]);
        let choose = |index, style, name: &str, is_forward| {
            let side = Side { is_forward, is_back: false, is_ignored: false };
            choose(&program, Character { index, style, is_bare: false }, button(name), side, 50)
                .unwrap()
        };
        let (own, animation) = choose(0, Style::A, "SP2", true);
        assert_eq!((own.map(|one| one.part), animation), (Some(4), 0x1E));
        assert_eq!(choose(0, Style::A, "SP2", false), (None, 3));
        assert_eq!(choose(0, Style::A, "SP3", true), (None, 5), "only with the other styles");
        assert_eq!(choose(0, Style::X, "SP3", true).1, 0x21);
        assert_eq!(choose(0, Style::A, "LP2", true), (None, 0xD));
        // Without another animation, it goes on in its own way.
        let (own, animation) = choose(14, Style::A, "LK3", false);
        assert_eq!(
            (own.map(|one| one.course), animation),
            (Some(Course::Slide(Slide::Marked)), 0x11)
        );
    }

    #[test]
    fn dhalsim_has_two_of_each() {
        let mut data = alloc::vec![0; 0xE_0000];
        data[0x5_1F91] = 0x4D;
        let program = Memory::plain(data);
        let choose = |style, name: &str, is_back, distance| {
            let side = Side { is_forward: false, is_back, is_ignored: false };
            let character = Character { index: 15, style, is_bare: false };
            choose(&program, character, button(name), side, distance).unwrap()
        };
        assert_eq!(choose(Style::A, "SP2", false, 0), (Some(&dhalsim::USUAL), 1));
        assert_eq!(choose(Style::A, "SP2", true, 0), (Some(&dhalsim::OTHER), 0x19));
        assert_eq!(choose(Style::V, "LK3", true, 0), (Some(&dhalsim::USUAL), 0x23));
        assert_eq!(choose(Style::X, "SP1", false, 0x4D), (Some(&dhalsim::OTHER), 0x18));
        assert_eq!(choose(Style::X, "SP1", false, 0x4E), (Some(&dhalsim::OTHER), 0));
    }

    #[test]
    fn a_link_is_in_the_tables() {
        let mut data = alloc::vec![0; 0xE_0000];
        // From a weak standing punch to a medium one, but not with the stick forward.
        data[0xD_C9EB] = 0x40;
        data[0xD_C9EA + 0x41] = 0b10;
        data[0xD_CA73] = 0x40;
        data[0xD_CA72 + 0x41] = 0b100;
        let program = Memory::plain(data);
        let character = Character { index: 0, style: Style::A, is_bare: false };
        let link = |to: &str, is_forward, is_back| {
            let side = Side { is_forward, is_back, is_ignored: false };
            can_link(&program, character, button("SP1"), button(to), side).unwrap()
        };
        assert!(link("SP2", false, false));
        assert!(!link("SP3", false, false));
        assert!(!link("SP2", true, false));
        assert!(link("SP2", false, true));
    }
}

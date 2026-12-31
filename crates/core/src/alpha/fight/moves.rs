//! What each special move does, as a list of things for each part of it.

mod adon;
mod akuma;
mod balrog;
mod birdie;
mod bison;
mod blanka;
mod cammy;
mod cammy_dives;
mod charlie;
mod chun_li;
mod cody;
mod dan;
mod dan_alone;
mod dhalsim;
mod r#gen;
mod guy;
mod honda;
mod juni;
mod karin;
mod ken;
mod mika;
mod partners;
mod rolento;
mod rose;
mod ryu;
mod sagat;
mod sakura;
mod sodom;
pub(super) mod vega;
mod zangief;

use super::glow::glows;
use super::{
    Action, Edge, FLOOR, Jump, Player,
    player::Shadows,
    script::{
        Do::{self, *},
        If::*,
        Part, Scene, Script,
    },
    special::{Special, WHOLE},
};

use crate::{DataError, rom::Memory};

pub(super) use guy::CHAIN_HOLD;
pub(super) use mika::{Rope, move_rope};
pub(super) use partners::{HEALS, SPIN};

const CHARLIE: u8 = 3;
/// How much is added to their speed up in each step.
const FALLS: i32 = -0x6000;

/// Some of them count their blows.
pub(super) fn count_blow(player: &mut Player) {
    const DAN: u8 = 12;
    if player.character.index == DAN {
        dan::count_move(player);
    }
}

/// They stand when it ends, and the other one cannot be held at once.
const RECOVER: Part = &[When(Playing, &[AllowBlows, Step]), SaveOther, Stand];
/// The same, but blows cannot stop it.
const END: Part = &[When(Playing, &[Step]), SaveOther, Stand];
/// The same, without anything else.
const FINISH: Part = &[When(Playing, &[Step]), Stand];
/// They end crouched.
const CROUCH: Part = &[When(Playing, &[Step]), Crouch];
/// Slides, slower and slower, until they stop.
const SLIDE: &[Do] = &[Also(HasSlowed, &[StopAcross])];

/// Some of them change when they hit, while both are stopped.
pub(super) fn go_on_after_hit(player: &mut Player, program: &Memory) -> Result<(), DataError> {
    match player.character.index {
        4 => chun_li::go_on_after_hit(player, program),
        _ => Ok(()),
    }
}

/// They go to the side, slower or faster each time.
const ACROSS: Do = Also(HasSlowed, &[]);

/// They go up, or do not move.
fn rises(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.y >= 0
}

/// They are on the floor, or under it.
fn is_down(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.row() <= (FLOOR >> 16) as i16
}

/// They have touched the other one with this.
fn has_hit(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.has_hit
}

/// They are against the other one.
fn touches(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.touches
}

/// Something at the end of the view stops them, on the side to where they look.
fn is_at_edge(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.edge == Some(if player.looks_right { Edge::Right } else { Edge::Left })
}

/// From now on, only the next hit counts.
fn forget_hit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    Ok(false)
}

/// For how many steps each press of a button counts.
const TIME: u8 = 0xF;

/// Many blows, for as long as they press any of three buttons. The animations are one for each strength, and after each
/// one of them there is that of how it ends.
fn strike_again(
    player: &mut Player,
    scene: &mut Scene<'_>,
    buttons: u16,
    first: u8,
) -> Result<bool, DataError> {
    /// The buttons have to be faster to change to a stronger one: how many steps are left at most.
    const SOONER: [u8; 3] = [0, 3, 6];
    let end = [Next, Unbind, ShowByLevel(first + 1)];
    if player.is_beaten() || scene.other.is_beaten() {
        return player.follow(scene, &end);
    }
    if scene.other.harm.wall != 0 {
        scene.other.harm.wall = 0;
        scene.other.harm.is_out = true;
    }
    if player.is_alone() {
        return strike_alone(player, scene, first);
    }
    if player.animation.steps == 1 && player.animation.frame.stride != 0 {
        player.animation.frame.stride = 0;
        player.doing.weakness = 0;
        player.doing.is_chained = true;
    }
    let strength = (buttons & 7).trailing_zeros() as usize;
    if strength < SOONER.len() && SOONER[strength] < player.hold.count {
        player.hold.count = TIME;
        let strength = 2 * strength as u8;
        if strength != player.last_strength {
            player.last_strength = strength;
            let same = u32::from(player.animation.frame.mark);
            player.follow_one(scene, ShowByLevel(first))?;
            return player.show_frame_at(scene.program, same);
        }
        return player.follow_one(scene, Step);
    }
    if player.follow(scene, &[Tick, When(IsWaiting, &[Step])])? {
        return Ok(true);
    }
    player.follow(scene, &end)
}

/// The computer goes on for some turns of the animation, or until it does not dare to.
fn strike_alone(player: &mut Player, scene: &mut Scene<'_>, first: u8) -> Result<bool, DataError> {
    const CHUN_LI: u8 = 4;
    let end = [Next, Unbind, ShowByLevel(first + 1)];
    let is_chun_li = player.character.index == CHUN_LI;
    if player.hold.count == TIME {
        player.hold.count = match (is_chun_li, player.doing.is_other_way) {
            (_, false) => 0,
            (true, true) => 3,
            (false, true) => 2,
        };
    }
    if player.animation.steps != 1 || player.animation.frame.stride == 0 {
        return player.follow_one(scene, Step);
    }
    player.animation.frame.stride = 0;
    player.doing.weakness = 0;
    player.doing.is_chained = true;
    let ends = if player.doing.is_other_way {
        player.hold.count = player.hold.count.wrapping_sub(1);
        player.hold.count == 0
    } else {
        player.dares(scene, if is_chun_li { 0x3_D9CC } else { 0x5_9590 })?
    };
    if ends { player.follow(scene, &end) } else { player.follow_one(scene, Step) }
}

/// Style V: from then on their shadow does what they do, some steps after them (`0x35480` and others).
const SHADOWS: Script = &[
    &[
        Next,
        Threaten,
        Glow(glows::FREE),
        When(IsOnFloor, &[ShowUsual(0x2B), Call(aura_of_akuma)]),
        ShowUsual(0x2F),
    ],
    &[Also(HasStride, STOPS_ALL), Step],
    SHADOWS_COME,
];
/// The same for *Charlie*, whose frames have a mark.
const SHADOWS_BY_MARK: Script = &[SHADOWS[0], &[Also(Marked, STOPS_ALL), Step], SHADOWS_COME];
fn aura_of_akuma(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const AKUMA: u8 = 2;
    if player.character.index == AKUMA {
        player.made.push(super::effects::aura(player));
    }
    Ok(false)
}
const STOPS_ALL: &[Do] =
    &[Next, FreezeQuietly, Wait(0x1E), Call(shine_for_shadows), Call(forget_motions)];
fn shine_for_shadows(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.say_freeze();
    let shine = super::effects::calls_shadows(player);
    player.made.extend(shine);
    Ok(false)
}
/// What they had done for other moves.
fn forget_motions(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let forgotten = super::looks::forgets_with_shadows(player.character.index);
    for slot in (0..player.motions.len()).filter(|slot| forgotten >> slot & 1 != 0) {
        player.motions[slot] = Default::default();
    }
    Ok(false)
}
const SHADOWS_COME: Part = &[When(Waits, &[Step]), Call(call_shadow)];

/// `0x2F796`.
fn call_shadow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// With all of the meter the other one stops for this, and they are safe for some more steps.
    const STOPS: u8 = 0xA;
    const MORE_SAFE: [u8; 2] = [8, 6];
    let is_whole = player.meter == WHOLE;
    let shadows = Shadows::new(player.meter);
    let stop = if is_whole { STOPS } else { shadows.left / 16 + 2 };
    scene.other.stop = stop;
    player.harm.safe = stop + MORE_SAFE[usize::from(!is_whole)];
    player.shadows = Some(shadows);
    player.glow.kind = glows::NONE;
    player.harm.is_out = false;
    player.doing.is_freezing = false;
    player.is_low = false;
    player.last_is_kick = false;
    player.last_strength = 0;
    let images = super::effects::shadows(player, player.images_wait);
    player.made.extend(images);
    scene.shots.add_shadow(player, scene.program)?;
    if !player.is_in_air {
        return player.follow_one(scene, Stand);
    }
    player.action = Action::Jump(Jump::Air);
    Ok(false)
}

/// What a character does, if we have it.
pub(super) fn script(who: u8, special: Special) -> Option<Script> {
    if special.is_super && special.id == super::looks::shadows(who) {
        return Some(if who == CHARLIE { SHADOWS_BY_MARK } else { SHADOWS });
    }
    match who {
        0 => ryu::script(special.id),
        1 => ken::script(special.id),
        2 => akuma::script(special.id),
        3 => charlie::script(special.id),
        4 => chun_li::script(special.id),
        5 => adon::script(special.id),
        6 => sodom::script(special.id),
        7 => guy::script(special.id),
        8 => birdie::script(special.id),
        9 => rose::script(special.id),
        10 => bison::script(special.id),
        11 => sagat::script(special.id),
        12 => dan::script(special.id),
        13 => sakura::script(special.id),
        14 => rolento::script(special.id),
        15 => dhalsim::script(special.id),
        16 => zangief::script(special.id),
        17 | 19 => r#gen::script(special.id),
        21 => balrog::script(special.id),
        22 => cammy::script(special.id),
        24 => honda::script(special.id),
        25 => blanka::script(special.id),
        26 => mika::script(special.id),
        27 => cody::script(special.id),
        30 | 31 => juni::script(who, special.id),
        29 => karin::script(special.id),
        28 => vega::script(special.id),
        _ => None,
    }
}

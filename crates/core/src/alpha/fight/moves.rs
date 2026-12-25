//! What each special move does, as a list of things for each part of it.

mod akuma;
mod charlie;
mod ken;
mod ryu;

use super::{
    script::{
        Do::{self, *},
        If::*,
        Part, Script,
    },
    special::Special,
};

/// How much is added to their speed up in each step.
const FALLS: i32 = -0x6000;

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

/// What a character does, if we have it.
pub(super) fn script(who: u8, special: Special) -> Option<Script> {
    match who {
        0 => ryu::script(special.id),
        1 => ken::script(special.id),
        2 => akuma::script(special.id),
        3 => charlie::script(special.id),
        _ => None,
    }
}

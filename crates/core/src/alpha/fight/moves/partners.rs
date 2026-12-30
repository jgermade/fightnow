//! What *Juni* and *Juli* do together when both fight against somebody (`$276`). One of them leads, and moves the other one
//! in her own steps.

use super::super::{
    FLOOR, Player, effects,
    glow::glows,
    hits::HEALTH,
    player::{Action, Doing},
    script::{
        Do::{self, *},
        If::*,
        Place, Scene, Script,
    },
    special::Special,
};
use crate::{
    DataError,
    alpha::character::{List, Motion, byte},
    rom::Memory,
};

/// What she remembers of these moves: how far she is with the other one (`$84`), whether she only does what the other one
/// wants (`$85`), what she waits for (`$3C`), and some counters.
const WITH: usize = 0;
const IS_LED: usize = 1;
const SIGNAL: usize = 2;
const BEAT: usize = 3;
const COUNT: usize = 4;
const COLOR: usize = 5;
/// All of it is ready.
const NOW: i16 = -1;

pub(in crate::alpha::fight) const HEALS: Special = Special { id: 0xE, is_super: false };
const CRASH: Special = Special { id: 0x1C, is_super: true };
pub(in crate::alpha::fight) const SPIN: Special = Special { id: 0x22, is_super: true };

impl Player {
    /// The other one is there and can be moved (`0x6F088`).
    pub(in crate::alpha::fight) fn has_free_partner(
        &self,
        program: &Memory,
    ) -> Result<bool, DataError> {
        /// Whether something else can come after this frame.
        const CAN_STOP: u32 = 0x13;
        let Some(partner) = &self.partner else { return Ok(false) };
        Ok(!partner.is_beaten()
            && partner.shadows.is_none()
            && byte(program, partner.animation.frame.address + CAN_STOP)? != 0)
    }

    /// The other one does this from now on (`0x6BCE8` and `0x6BEEE`).
    pub(in crate::alpha::fight) fn lead(&mut self, special: Special) {
        let part = match special {
            HEALS => 6,
            CRASH => 0x10,
            _ => 0xE,
        };
        let Some(partner) = &mut self.partner else { return };
        partner.action = Action::Special { special, part };
        partner.doing = Doing::default();
        partner.doing.more[IS_LED] = if special == HEALS { 0 } else { NOW };
        if special == CRASH {
            partner.last_strength = 4;
            partner.doing.more[IS_LED] = 0;
        } else {
            partner.is_attacking = special.is_super;
            partner.looks_right = partner.wants_right;
        }
        if let Some(computer) = &mut partner.computer {
            computer.be_led();
        }
    }
}

fn set(player: &mut Player, at: usize, value: i16) {
    player.doing.more[at] = value;
}
fn next_with(player: &mut Player) {
    player.doing.more[WITH] += 1;
}
fn is_partner_doing(player: &Player, is_super: bool) -> bool {
    player.partner.as_ref().is_some_and(|partner| {
        matches!(partner.action, Action::Special { special, .. } if special.is_super == is_super)
    })
}

/// She goes to where she is needed (`0x6D0F4`, `0x6DB14` and `0x6E598`).
fn leaves(player: &mut Player, scene: &Scene<'_>) -> Result<(), DataError> {
    const OUT: u8 = 0x7F;
    next_with(player);
    let Some(partner) = &mut player.partner else { return Ok(()) };
    partner.doing.is_bound = true;
    partner.is_low = false;
    partner.harm.safe = OUT;
    partner.hold.is_left_out = true;
    partner.show_from(scene.program, List::Third, 0x58)
}

/// She is there. They can be touched soon after it.
fn comes(partner: &mut Player) {
    const SOON: u8 = 0x1A;
    partner.harm.safe = SOON;
    partner.hold.is_left_out = false;
}
fn let_go(player: &mut Player) {
    player.harm.safe = 0;
    player.hold.is_left_out = false;
}
fn put_on_floor(partner: &mut Player) {
    partner.y = FLOOR | partner.y & 0xFFFF;
}
fn put_at(partner: &mut Player, column: i16) {
    partner.x = i32::from(column) << 16 | partner.x & 0xFFFF;
}

/// Starts another animation of hers once this one has ended. If not, it goes on.
fn follows(player: &mut Player, scene: &Scene<'_>, show: u8) -> Result<bool, DataError> {
    let Some(partner) = &mut player.partner else { return Ok(false) };
    if !partner.animation.is_over() {
        partner.animation.step_as_shot(scene.program)?;
        return Ok(false);
    }
    partner.show_from(scene.program, List::Third, show)?;
    next_with(player);
    Ok(true)
}

/// She stays with punches kept, and both get some of the meter.
pub(super) const CHARGE: Script = &[
    &[Next, Wait(0x7F), Bind, NotLow, Call(start_charge), Show(0)],
    &[
        When(Marked, &[Step]),
        Call(charge),
        Tick,
        When(Is(has_charged), &[Voice(0x1C), Stand]),
        When(Is(has_to_go_on), &[Step]),
        Unbind,
        When(Is(has_let_go), &[Voice(0x1C), Stand]),
        Step,
    ],
];
const FIRST_GLOW: i16 = 0x48;
fn start_charge(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    set(player, COLOR, 2);
    set(player, COUNT, FIRST_GLOW);
    set(player, BEAT, 2);
    player.made.extend(effects::gets_meter(player));
    Ok(false)
}
fn charge(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const LAST_GLOW: i16 = 0x4E;
    if !player.doing.is_free {
        player.doing.more[BEAT] -= 1;
        if player.doing.more[BEAT] < 0 {
            set(player, BEAT, 2);
            player.follow_one(scene, Gain(1))?;
        }
    }
    player.doing.more[COLOR] -= 1;
    if player.doing.more[COLOR] < 0 {
        set(player, COLOR, 2);
        let glow = player.doing.more[COUNT];
        player.glow.kind = glow as u8;
        set(player, COUNT, if glow + 2 < LAST_GLOW { glow + 2 } else { FIRST_GLOW });
    }
    Ok(false)
}
fn has_charged(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count > 0x7F
}
fn has_to_go_on(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const LEAST: u8 = 0x5F;
    player.hold.count >= LEAST
}
fn has_let_go(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.computer().is_none() && player.input().held_by_look >> 8 & 0x77 != 7
}

/// They give each other some health. *Juni* calls *Juli* for it, who does it alone too.
pub(super) const HEALING: Script = &[
    &[
        Next,
        Bind,
        NotLow,
        Glow(0x46),
        Gain(6),
        Wait(0x50),
        Call(start_healing),
        Show(0x51),
        WITH_HER,
    ],
    &[Call(heal), WITH_HER],
    &[When(Over, &[WITH_HER, Stand]), Step, WITH_HER],
];
pub(super) const HEALING_ALONE: Script = &[
    &[
        Next,
        Bind,
        NotLow,
        Glow(0x46),
        Gain(6),
        Wait(0x50),
        Call(start_healing),
        Call(light_feet),
        Show(0x51),
    ],
    &[Call(heal_alone), Step],
    &[When(Over, &[Stand]), Step],
    &[Call(is_led_to_heal)],
];
const WITH_HER: Do = Call(heal_with_her);
fn start_healing(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    [player.doing.more[BEAT], player.doing.more[COUNT]] = [5, 1];
    Ok(false)
}
fn light_feet(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.push(effects::lights_feet(player));
    Ok(false)
}
/// One more in each two steps, with something that falls on her from time to time.
fn get_health(player: &mut Player) {
    if player.animation.frame.mark != 0 {
        return;
    }
    player.glow.kind = player.animation.frame.stride as u8;
    player.doing.more[COUNT] -= 1;
    if player.doing.more[COUNT] < 0 {
        set(player, COUNT, 1);
        if !player.ending.is_near() && !player.is_beaten() {
            player.health = (player.health + 1).min(HEALTH);
        }
    }
    player.doing.more[BEAT] -= 1;
    if player.doing.more[BEAT] < 0 {
        set(player, BEAT, 5);
        let ball = effects::gets_health(player, player.doing.more[COLOR] as u8);
        player.made.push(ball);
        player.doing.more[COLOR] += 2;
    }
}
const END_HEALING: &[Do] = &[Next, Glow(glows::NONE), Show(0x52)];
fn heal(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if is_partner_doing(player, false) {
        if player.doing.more[SIGNAL] == 0 {
            return player.follow_one(scene, Step);
        }
        get_health(player);
        player.hold.count = player.hold.count.wrapping_sub(1);
        if player.hold.count <= 0x7F {
            return player.follow_one(scene, Step);
        }
    }
    set(player, SIGNAL, NOW);
    player.follow(scene, END_HEALING)
}
fn heal_alone(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    get_health(player);
    player.hold.count = player.hold.count.wrapping_sub(1);
    if player.hold.count <= 0x7F {
        return Ok(false);
    }
    player.follow(scene, END_HEALING)?;
    Ok(true)
}
fn is_led_to_heal(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    set(player, IS_LED, NOW);
    if is_partner_doing(player, false) {
        return Ok(true);
    }
    let_go(player);
    player.follow_one(scene, Stand)
}
fn heal_with_her(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const APART: i16 = 0x30;
    match player.doing.more[WITH] {
        0 => {
            leaves(player, scene)?;
            if let Some(partner) = &mut player.partner {
                partner.glow.kind = 0x46;
            }
        }
        1 => {
            if follows(player, scene, 0x59)? {
                let (looks_right, column) = (player.looks_right, player.column());
                if let Some(partner) = &mut player.partner {
                    comes(partner);
                    partner.looks_right = looks_right;
                    put_at(partner, column + if looks_right { -APART } else { APART });
                    put_on_floor(partner);
                }
            }
        }
        2 => {
            if follows(player, scene, 0x65)?
                && let Some(partner) = &mut player.partner
            {
                partner.made.push(effects::lights_feet(partner));
            }
        }
        3 => {
            let has_mark = player.partner.as_ref().is_some_and(|one| one.animation.frame.mark != 0);
            if !has_mark {
                next_with(player);
                set(player, SIGNAL, 1);
                player.animation.steps = 1;
            }
            step_partner(player, scene)?;
        }
        4 if player.doing.more[SIGNAL] < 0 => {
            next_with(player);
            if let Some(partner) = &mut player.partner {
                partner.show_from(scene.program, List::Third, 0x66)?;
            }
        }
        _ => step_partner(player, scene)?,
    }
    Ok(false)
}
fn step_partner(player: &mut Player, scene: &Scene<'_>) -> Result<(), DataError> {
    match &mut player.partner {
        Some(partner) => partner.animation.step_as_shot(scene.program),
        None => Ok(()),
    }
}

/// One holds the other player, and both fall on them.
const BLOW: u8 = 0x9F;
const FLIES: [i32; 4] = [7 << 16, 4 << 16, 0x1000, -0x6000];
pub(super) const CRASHES: Script = &[
    &[Next, NotLow, Call(forget), SAFE, Spend, Threaten, Show(0x61)],
    &[SAFE, Also(HighMark, &[Next, Wait(0x32), Freeze]), Step],
    &[
        SAFE,
        Step,
        When(Waits, &[]),
        Next,
        Unfreeze,
        StopOther([0, 2, 5]),
        Safe([0x12; 3]),
        SpeedAcross([9 << 16, -0x8000]),
        Show(0x62),
    ],
    &[
        Also(Marked, &[Call(slide)]),
        When(Over, &[Stand]),
        When(Is(has_not_hit), &[Step]),
        Call(hold_for_both),
        Call(forget),
        Step,
    ],
    &[
        Put(Place::Nothing),
        When(Is(has_no_signal), &[CRASH_WITH_HER]),
        Next,
        Call(clear_signal),
        Throw(BLOW),
    ],
    &[
        When(Playing, &[Step, CRASH_WITH_HER]),
        Call(is_ready),
        When(Is(has_not_both), &[Step, CRASH_WITH_HER]),
        Next,
        Fly,
        Call(signal),
        Speed(FLIES),
        Show(0x64),
        CRASH_WITH_HER,
    ],
    &[
        Step,
        CRASH_WITH_HER,
        When(Is(comes_to_floor), &[Next, Wait(0x10), LandQuietly, Show(0x5D)]),
        Also(Marked, &[ClearMark, Call(show_blow)]),
    ],
    &[When(Playing, &[Step, CRASH_WITH_HER]), When(Waits, &[Step, CRASH_WITH_HER]), Crouch],
    &[Call(is_led_to_crash)],
];
const SAFE: Do = SafeFromHolds(2);
const CRASH_WITH_HER: Do = Call(crash_with_her);
fn forget(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    Ok(false)
}
fn slide(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x += player.motion.x;
    player.motion.x += player.motion.more_x;
    Ok(false)
}
fn has_not_hit(player: &mut Player, _: &mut Scene<'_>) -> bool {
    !player.has_hit || player.was_guarded
}
fn hold_for_both(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const THEN: &[Do] = &[Next, Call(lead_crash), Show(0x63), PutNow, CRASH_WITH_HER];
    if !player.has_free_partner(scene.program)? {
        return Ok(false);
    }
    player.follow_one(scene, Grab(BLOW, THEN))
}
fn lead_crash(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    set(player, WITH, 0);
    player.lead(CRASH);
    Ok(false)
}
fn has_no_signal(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[SIGNAL] == 0
}
fn clear_signal(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    set(player, SIGNAL, 0);
    Ok(false)
}
fn signal(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    set(player, SIGNAL, NOW);
    Ok(false)
}
fn is_ready(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[SIGNAL] |= 1;
    Ok(false)
}
fn has_not_both(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[SIGNAL] != 3
}
fn comes_to_floor(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.animation.frame.stride != 0 && matches!(player.is_so(scene, Falls), Ok(true))
}
fn show_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.extend(effects::blow_of_both(player, scene.other));
    Ok(false)
}
fn is_led_to_crash(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    set(player, IS_LED, NOW);
    if is_partner_doing(player, true) {
        return Ok(true);
    }
    let_go(player);
    player.is_in_air = false;
    put_on_floor(player);
    player.follow_one(scene, Crouch)
}
fn crash_with_her(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    match player.doing.more[WITH] {
        0 => leaves(player, scene)?,
        1 => {
            if !follows(player, scene, 0x59)? {
                return Ok(false);
            }
            let looks_right = !player.looks_right;
            let column = 2 * scene.other.column() - player.column();
            if let Some(partner) = &mut player.partner {
                comes(partner);
                put_on_floor(partner);
                partner.looks_right = looks_right;
                put_at(partner, column);
            }
            // If she is out of what is seen, the first one goes to the other side.
            let edges = scene.view.edges();
            let left = column - player.half_width - edges.left;
            let right = column + player.half_width - edges.right;
            if left <= 0 {
                player.x -= i32::from(left) << 16;
            } else if right > 0 {
                player.x -= i32::from(right) << 16;
            }
            player.place(scene.program, scene.other, Place::Held)?;
        }
        2 => {
            if follows(player, scene, 0x63)? {
                set(player, SIGNAL, NOW);
                leave_her_trail(player);
            }
        }
        3 => {
            let is_over = player.partner.as_ref().is_some_and(|one| one.animation.is_over());
            if is_over {
                player.doing.more[SIGNAL] |= 2;
            }
            if !is_over || player.doing.more[SIGNAL] >= 0 {
                step_partner(player, scene)?;
                return Ok(false);
            }
            next_with(player);
            if let Some(partner) = &mut player.partner {
                partner.is_in_air = true;
                let [x, y, more_x, more_y] = FLIES;
                let [x, more_x] = [x, more_x].map(|speed| partner.ahead(speed));
                partner.motion = Motion { x, y, more_x, more_y };
                partner.show_from(scene.program, List::Third, 0x64)?;
            }
        }
        4 => {
            step_partner(player, scene)?;
            let Some(partner) = &mut player.partner else { return Ok(false) };
            if partner.animation.frame.stride == 0 || !partner.fall() {
                return Ok(false);
            }
            partner.is_in_air = false;
            put_on_floor(partner);
            partner.show_from(scene.program, List::Third, 0x5D)?;
            next_with(player);
        }
        _ => step_partner(player, scene)?,
    }
    Ok(false)
}
fn leave_her_trail(player: &mut Player) {
    if let Some(partner) = &mut player.partner {
        partner.leave_trail();
    }
}

/// They turn together through the other player.
pub(super) const SPINS: Script = &[
    &[Next, Low, SAFE, Call(forget), Spend, Threaten, Show(0x67), SPIN_WITH_HER],
    &[Step, Also(HighMark, &[Next, Wait(0x32), Freeze]), SPIN_WITH_HER],
    &[Call(leap_to_spin), SPIN_WITH_HER],
    &[
        When(Is(is_waiting_to_go), &[SPIN_WITH_HER]),
        Next,
        Fly,
        Unfreeze,
        StopOther([0, 2, 5]),
        Safe([4, 8, 0xC]),
        Call(launch),
        SPIN_WITH_HER,
    ],
    &[Call(spin), SPIN_WITH_HER],
    &[When(Falls, &[Next, Show(0xC), SPIN_WITH_HER]), Step, SPIN_WITH_HER],
    &[When(Playing, &[Step, SPIN_WITH_HER]), SaveOther, SPIN_WITH_HER, Stand],
    &[Call(is_led_to_spin)],
];
const SPIN_WITH_HER: Do = Call(spin_with_her);
/// The steps left, which can be over since some time ago.
fn is_time_over(player: &Player) -> bool {
    player.hold.count as i8 <= 0
}
fn leap_to_spin(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const UP: i32 = 0x28 << 16;
    player.hold.count = player.hold.count.wrapping_sub(1);
    player.follow_one(scene, Step)?;
    let stride = player.animation.frame.stride;
    if stride == 0 {
        return Ok(false);
    }
    if stride < 0 {
        player.animation.frame.stride = 1;
        player.y += UP;
        [player.motion.y, player.motion.more_y] = [4 << 16, -0x6000];
    }
    player.y += player.motion.y;
    player.motion.y += player.motion.more_y;
    if player.y < FLOOR {
        [player.motion.y, player.motion.more_y] = [0; 2];
        player.y = FLOOR | player.y & 0xFFFF;
        player.follow(scene, &[Next, Fly, ShowBy(0x68)])?;
    }
    Ok(false)
}
fn is_waiting_to_go(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count = player.hold.count.wrapping_sub(1);
    !is_time_over(player)
}
fn launch(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// How many blows, and how fast she goes with each strength.
    const TIMES: [u8; 3] = [3, 6, 0xA];
    const SPEEDS: [[i32; 2]; 3] = [[5 << 16, 3 << 16], [6 << 16, 0x4_8000], [7 << 16, 0x6_A000]];
    let strength = usize::from(player.last_strength / 2).min(2);
    let [x, y] = SPEEDS[strength];
    player.hold.count = TIMES[strength];
    player.follow_one(scene, Speed([x, y, 0, -0x6000]))
}
fn spin(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.fall() || !is_partner_doing(player, true) {
        return bounce(player, scene);
    }
    if core::mem::take(&mut player.has_hit) {
        player.hold.count = player.hold.count.wrapping_sub(1);
        if player.hold.count == 0 {
            return bounce(player, scene);
        }
    }
    player.follow(scene, &[Step])
}
/// She goes back over the floor.
fn bounce(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    set(player, SIGNAL, NOW);
    player.follow(scene, &[Part(0xA), Speed([-1 << 16, 0xA << 16, 0, -0x8000]), ShowBy(9)])
}
fn is_led_to_spin(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    set(player, IS_LED, NOW);
    let has_signal = player.partner.as_ref().is_some_and(|one| one.doing.more[SIGNAL] != 0);
    if is_partner_doing(player, true) && !has_signal {
        return Ok(true);
    }
    let_go(player);
    bounce(player, scene)?;
    player.motion.x *= 2;
    Ok(true)
}
fn spin_with_her(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const TURNS: u8 = 0x6C;
    if player.doing.more[IS_LED] != 0 {
        return Ok(false);
    }
    match player.doing.more[WITH] {
        0 => leaves(player, scene)?,
        1 => {
            if !follows(player, scene, 0x6B)? {
                return Ok(false);
            }
            let (looks_right, column) = (player.looks_right, player.column());
            if let Some(partner) = &mut player.partner {
                comes(partner);
                partner.looks_right = looks_right;
                put_at(partner, column);
                put_on_floor(partner);
                partner.leave_trail();
            }
        }
        2 => {
            follows(player, scene, TURNS)?;
        }
        3 if player.doing.is_freezing => {}
        3 => {
            next_with(player);
            if let Some(partner) = &mut player.partner {
                partner.is_in_air = true;
            }
        }
        _ if player.doing.more[SIGNAL] != 0 => {}
        _ => {
            let (column, row) = (player.column(), player.row());
            let show = TURNS.wrapping_add(player.animation.frame.mark);
            if let Some(partner) = &mut player.partner {
                put_at(partner, column);
                partner.y = i32::from(row) << 16 | partner.y & 0xFFFF;
                partner.show_from(scene.program, List::Third, show)?;
            }
        }
    }
    Ok(false)
}

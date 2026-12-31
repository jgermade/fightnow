//! Which attack each button gives in *Super Street Fighter II* (`0x6D7F0`, `0x6D840` and `0x6D890`). Each
//! character has its own code there, but nearly all of it says the same with other numbers.

use super::{Place, Repeat, THROW};
use crate::{
    DataError,
    fight::{
        Attack, Fighter, World,
        attack::Area,
        fighter::{AirThrowPhase, Style, ThrowPhase},
        input,
    },
    rom::Program,
    sound::orders,
};

/// Directions that a throw can need, any of them.
const SIDES: u16 = input::LEFT | input::RIGHT;
const NOT_DOWN: u16 = SIDES | input::UP;
const NOT_UP: u16 = SIDES | input::DOWN;

/// An attack that holds the opponent, if they are in one of the areas of the character.
#[derive(Clone, Copy)]
struct Hold {
    directions: u16,
    area: u8,
    variant: u8,
}

/// What a button does: one of two variants, by the distance.
#[derive(Clone, Copy)]
struct Button {
    /// From this distance on it is the far one.
    limit: u16,
    near: u8,
    far: u8,
    hold: Option<Hold>,
    /// What it sounds like, if that is not its strength.
    swing: Option<u8>,
    /// The same button starts it again.
    repeats: bool,
}

const fn by_distance(limit: u16, near: u8, far: u8) -> Button {
    Button { limit, near, far, hold: None, swing: None, repeats: false }
}

const fn always(variant: u8) -> Button {
    by_distance(0, variant, variant)
}

impl Button {
    const fn repeats(self) -> Self {
        Self { repeats: true, ..self }
    }

    const fn swings(self, strength: u8) -> Self {
        Self { swing: Some(strength), ..self }
    }

    const fn holds(self, directions: u16, area: u8, variant: u8) -> Self {
        Self { hold: Some(Hold { directions, area, variant }), ..self }
    }
}

/// By kick and strength.
type Buttons = [[Button; 3]; 2];

const RYU: Buttons = [
    [
        by_distance(0x19, 0, 1).repeats(),
        by_distance(0x1F, 2, 3).holds(NOT_DOWN, 0, THROW),
        by_distance(0x29, 4, 5).holds(NOT_DOWN, 0, THROW),
    ],
    [
        // These two are the near ones only when both touch.
        by_distance(1, 0, 1).repeats(),
        by_distance(1, 2, 3).holds(NOT_DOWN, 1, THROW),
        by_distance(0x28, 4, 5).holds(NOT_DOWN, 1, THROW),
    ],
];
const HONDA: Buttons = [
    [always(0), always(1).holds(NOT_DOWN, 0, 3), always(2).holds(NOT_DOWN, 1, 4)],
    [
        by_distance(0x39, 0, 3),
        by_distance(0x46, 1, 4),
        by_distance(0x46, 2, 5).holds(NOT_DOWN, 2, 7),
    ],
];
const BLANKA: Buttons = [
    [by_distance(0x28, 0, 3), by_distance(0x28, 1, 4).swings(0), always(5).holds(NOT_DOWN, 0, 7)],
    [by_distance(0x2B, 0, 3), by_distance(0x2E, 1, 4), always(5)],
];
const GUILE: Buttons = [
    [
        always(0).repeats(),
        by_distance(0x28, 2, 3).holds(NOT_DOWN, 0, 6),
        by_distance(0x3D, 4, 5).holds(NOT_DOWN, 1, 7),
    ],
    [always(0).repeats(), by_distance(0x26, 1, 2), by_distance(0x28, 3, 4)],
];
const CHUN_LI: Buttons = [
    [
        by_distance(0x15, 0, 1).repeats(),
        by_distance(0x24, 2, 3).holds(NOT_DOWN, 0, 6),
        by_distance(0x29, 4, 5).holds(NOT_DOWN, 0, 7),
    ],
    [by_distance(0x24, 0, 1), by_distance(0x29, 2, 4), by_distance(0x38, 5, 7)],
];
const ZANGIEF: Buttons = [
    [by_distance(0x29, 0, 1).repeats(), always(2).holds(SIDES, 0, 4), always(3).holds(SIDES, 3, 5)],
    [
        by_distance(0x21, 1, 0),
        by_distance(0x39, 2, 3).holds(SIDES, 4, 7),
        by_distance(0x39, 5, 4).holds(SIDES, 1, 6),
    ],
];
const DHALSIM: Buttons = [
    [
        by_distance(0x15, 0, 1),
        by_distance(0x30, 2, 3).holds(SIDES, 0, 6),
        by_distance(0x3C, 4, 5).holds(SIDES, 1, 7),
    ],
    [by_distance(0x33, 0, 1), by_distance(0x38, 2, 3), by_distance(0x42, 4, 5)],
];
const BISON: Buttons = [
    [
        by_distance(0x2A, 0, 1).repeats(),
        by_distance(0x1D, 2, 3).holds(SIDES, 0, 6),
        by_distance(0x35, 4, 5).holds(SIDES, 0, 7),
    ],
    [by_distance(0x18, 0, 1).repeats(), by_distance(0x10, 2, 3), by_distance(0x35, 4, 5)],
];
const SAGAT: Buttons = [
    [
        by_distance(0x2A, 0, 1),
        by_distance(0x1D, 2, 3).holds(SIDES, 0, 6),
        by_distance(0x35, 4, 5).holds(SIDES, 0, 6),
    ],
    [always(0), always(1), always(2)],
];
/// His two strongest buttons are the other way round. He holds only from near.
const BALROG: Buttons = [
    [
        always(0).repeats(),
        by_distance(0x29, 2, 4).swings(2).holds(NOT_DOWN, 0, 5),
        by_distance(0x1F, 1, 3).swings(1).holds(SIDES, 0, 6),
    ],
    [always(0), by_distance(0x1F, 1, 3), by_distance(0x29, 2, 4)],
];
const VEGA: Buttons = [
    [
        by_distance(0x2A, 0, 1),
        by_distance(0x31, 2, 3).holds(SIDES, 0, 6),
        by_distance(0x35, 4, 5).holds(SIDES, 0, 7),
    ],
    [by_distance(0x29, 0, 1), by_distance(0x31, 2, 3), by_distance(0x21, 4, 5)],
];

const CAMMY: Buttons = [
    [
        by_distance(0x14, 0, 1).repeats(),
        by_distance(0x40, 2, 3).holds(SIDES, 0, THROW),
        by_distance(4, 4, 5).holds(SIDES, 0, THROW),
    ],
    [
        by_distance(8, 0, 1).repeats(),
        by_distance(0x18, 2, 3).holds(SIDES, 0, THROW),
        by_distance(0x18, 4, 5).holds(SIDES, 0, THROW),
    ],
];
const HAWK: Buttons = [
    [
        // With the stick to a side it is another one.
        always(1),
        by_distance(0x30, 2, 3).holds(SIDES, 0, THROW),
        by_distance(0x28, 4, 5).holds(SIDES, 1, 7),
    ],
    [
        by_distance(0x28, 0, 1),
        by_distance(0x28, 2, 3),
        by_distance(0x48, 4, 5).holds(SIDES, 2, THROW),
    ],
];
const FEI_LONG: Buttons = [
    [
        by_distance(0x2A, 0, 1).repeats(),
        by_distance(0x1D, 2, 3).holds(SIDES, 0, THROW),
        by_distance(0x30, 4, 5).holds(SIDES, 0, THROW),
    ],
    [
        by_distance(0x18, 0, 1).repeats(),
        by_distance(0x24, 2, 3).holds(SIDES, 1, THROW),
        by_distance(0x28, 4, 5).holds(SIDES, 1, THROW),
    ],
];
const DEE_JAY: Buttons = [
    [
        by_distance(0x2A, 0, 1).repeats(),
        by_distance(8, 2, 3).holds(SIDES, 0, THROW),
        by_distance(0x28, 4, 5).holds(SIDES, 0, THROW),
    ],
    [
        by_distance(0x18, 0, 1).repeats(),
        by_distance(0x10, 2, 3).holds(SIDES, 1, THROW),
        by_distance(8, 4, 5).holds(SIDES, 1, THROW),
    ],
];
const DHALSIM_LOW: Buttons = [
    [by_distance(0x2F, 0, 1), by_distance(0x2F, 2, 3), always(4)],
    [always(1), by_distance(0x3C, 2, 3), always(4)],
];

/// From this height on, going up and going down, somebody can be thrown in the air.
const HIGH: [i16; 2] = [0x30, 0x30];
const HIGH_FOR_GUILE: [i16; 2] = [0x20, 0x30];
const HIGH_FOR_ZANGIEF: [i16; 2] = [0x30, 0x30];
/// From here Dhalsim can dive.
const DRILL_HEIGHT: i16 = 0x48;
/// How the strong punch of Fei Long sounds from near, when the computer plays with him.
const STRONG_PUNCH_SOUND: u16 = 0xA0;
/// The computer does not hold with her from farther.
const FAR_FOR_CHUN_LI: i16 = 0x23;
/// How the strong kick of Chun-Li sounds from near.
const STRONG_KICK_SOUND: u16 = 0x6B;

fn standing(style: Style) -> &'static Buttons {
    match style {
        Style::Ryu => &RYU,
        Style::Honda => &HONDA,
        Style::Blanka => &BLANKA,
        Style::Guile => &GUILE,
        Style::ChunLi => &CHUN_LI,
        Style::Zangief => &ZANGIEF,
        Style::Dhalsim => &DHALSIM,
        Style::Bison => &BISON,
        Style::Sagat => &SAGAT,
        Style::Balrog => &BALROG,
        Style::Vega => &VEGA,
        Style::Cammy => &CAMMY,
        Style::Hawk => &HAWK,
        Style::FeiLong => &FEI_LONG,
        Style::DeeJay => &DEE_JAY,
    }
}

/// Which buttons of the crouching attacks can be repeated: the weak punch and the weak kick.
fn low_repeats(style: Style) -> [bool; 2] {
    match style {
        Style::Ryu | Style::Guile | Style::Cammy | Style::FeiLong | Style::DeeJay => [true, true],
        Style::Zangief | Style::Bison | Style::Balrog | Style::Hawk => [true, false],
        _ => [false, false],
    }
}

/// One of the areas of a character for holding somebody (`0x8C4D4`).
pub(in crate::fight) fn throw_area(
    program: &Program,
    character: u8,
    number: u8,
) -> Result<Area, DataError> {
    let table = program.at(super::THROW_LISTS);
    let list = program
        .list(super::THROW_LISTS, 2 * u32::from(character))
        .ok_or(DataError { address: table })?;
    let address = list + 8 * u32::from(number);
    let mut area: Area = [0; 4];
    for (value, at) in area.iter_mut().zip([0, 2, 4, 6]) {
        *value = program.i16(address + at).ok_or(DataError { address })?;
    }
    Ok(area)
}

impl Fighter {
    fn try_to_hold(
        &mut self,
        world: &World,
        opponent: &mut Fighter,
        hold: Hold,
        in_air: bool,
    ) -> Result<bool, DataError> {
        if world.buttons.held & hold.directions == 0 {
            return Ok(false);
        }
        let area = throw_area(world.program, self.character.index, hold.area)?;
        if !self.grab(opponent, world.program, area, in_air)? {
            return Ok(false);
        }
        self.variant = hold.variant;
        Ok(true)
    }

    /// The same button when the computer uses it, whose code is another one.
    fn as_computer(&self, button: Button) -> Button {
        let limit = |limit| Button { limit, ..button };
        match (self.character.style, self.kick, self.strength) {
            (Style::Ryu, true, 2) => button.swings(1).holds(NOT_DOWN, 0, THROW),
            (Style::Ryu | Style::Sagat, false, 2) => button.swings(1),
            (Style::Blanka, false, 1) => button.swings(1),
            (Style::Balrog, false, 1) => button.swings(1),
            (Style::Balrog, false, 2) => button.swings(2),
            (Style::Zangief, false, 0) => limit(0x28),
            (Style::Zangief, true, 0) => by_distance(0x20, 0, 1),
            (Style::Zangief, true, 1) => limit(0x38).holds(SIDES, 4, 9),
            (Style::Zangief, true, 2) => limit(0x26),
            (Style::Vega, false, 1) => limit(0x1D),
            (Style::Vega, true, 0) => limit(0x18),
            (Style::Vega, true, 1) => limit(0x1D),
            (Style::Vega, true, 2) => limit(0x35),
            (Style::Cammy, false, 1) => limit(0x14),
            (Style::Cammy, false, 2) => limit(0x20),
            (Style::FeiLong | Style::DeeJay, false, 2) => limit(0x35),
            (Style::DeeJay, false, 1) => limit(0x1D),
            _ => button,
        }
    }

    fn swing_with_strength(&self, world: &mut World, strength: u8) {
        self.say(world, orders::SWING + u16::from(strength));
    }

    /// Chooses an attack standing.
    pub(in crate::fight) fn revised_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_revised_button(world) {
            return Ok(false);
        }
        let style = self.character.style;
        let strength = usize::from(self.strength);
        let mut button = standing(style)[usize::from(self.kick)][strength];
        if self.cpu.plays {
            button = self.as_computer(button);
            if button.hold.is_some() && style == Style::ChunLi && world.distance > FAR_FOR_CHUN_LI {
                button.hold = None;
            }
        }
        let distance = world.distance as u16;
        let is_near = distance < button.limit;
        let aims = world.buttons.held & NOT_DOWN != 0;
        if let Some(hold) = button.hold
            && (style != Style::Balrog || is_near)
            && self.try_to_hold(world, opponent, hold, false)?
        {
            let left = world.buttons.held & input::LEFT != 0;
            match style {
                Style::Cammy => self.faces_right = left == self.kick,
                Style::Bison | Style::Sagat => self.faces_right = left,
                Style::Vega => self.faces_right = !left,
                _ => {}
            }
            self.zangief.crouching = false;
            self.start_attack(Attack::Throw(ThrowPhase::Hold));
            return Ok(true);
        }
        self.variant = if is_near { button.near } else { button.far };
        let mut sound = Some(orders::SWING + u16::from(button.swing.unwrap_or(self.strength)));
        match (style, self.kick, self.strength) {
            (Style::Honda, true, 1) | (Style::Blanka, false, 1) if is_near && aims => {
                self.variant = 6;
            }
            // Forward, it is always the far one. For the computer, when it does not hold.
            (Style::Guile, false, 2)
                if world.buttons.mirrored & input::LEFT != 0 || self.cpu.plays && aims =>
            {
                self.variant = button.far;
            }
            (Style::Guile, true, 1) if aims => self.variant = 5,
            (Style::Guile, true, 2) if aims && distance < 0x47 => self.variant = 6,
            (Style::FeiLong, false, 2) if self.cpu.plays && is_near => {
                sound = Some(STRONG_PUNCH_SOUND);
            }
            (Style::Hawk, false, 0) if world.sideways() => self.variant = 0,
            (Style::FeiLong, true, 1) if world.sideways() => (self.variant, sound) = (7, None),
            (Style::FeiLong, true, 2)
                if world.sideways()
                    && world.buttons.mirrored & input::LEFT != 0
                    && world.perfect.is_none() =>
            {
                (self.variant, sound) = (8, None);
            }
            (Style::ChunLi, true, 1) if is_near && aims => (self.variant, sound) = (3, None),
            (Style::ChunLi, true, 2) if distance < 0x29 && aims => self.variant = 6,
            (Style::ChunLi, true, 2) if is_near => sound = Some(STRONG_KICK_SOUND),
            _ => {}
        }
        self.revised.repeat = Repeat {
            allowed: button.repeats,
            limit: button.limit,
            near: button.near,
            far: button.far,
        };
        if style.is_challenger() && self.strength == 0 {
            self.repeat_as_challenger(button.limit, button.far);
        }
        if style == Style::Ryu && !world.program.fixes() {
            // The near punch forgets to say it, and the kick is always the far one then.
            self.revised.repeat.allowed &= self.kick || !is_near;
            self.revised.repeat.near = self.variant;
            if self.kick {
                self.revised.repeat.limit = 0;
            }
        }
        if let Some(sound) = sound {
            self.say(world, sound);
        }
        self.start_attack(Attack::Standing);
        Ok(true)
    }

    /// How the weak attacks of the new ones go on.
    fn repeat_as_challenger(&mut self, limit: u16, far: u8) {
        let repeat = &mut self.revised.repeat;
        match self.character.style {
            Style::Cammy | Style::Hawk => {}
            _ => {
                repeat.near = self.variant;
                self.revised.own.last_far = (limit, far);
            }
        }
    }

    /// Chooses an attack crouching.
    pub(in crate::fight) fn revised_crouching(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_revised_button(world) {
            return Ok(false);
        }
        let style = self.character.style;
        let hold = Hold { directions: NOT_UP, area: 8, variant: 3 };
        if style == Style::Zangief
            && !self.kick
            && self.strength > 0
            && self.try_to_hold(world, opponent, hold, false)?
        {
            self.zangief.crouching = true;
            self.start_attack(Attack::Throw(ThrowPhase::Hold));
            return Ok(true);
        }
        self.variant = self.strength;
        let mut sounds = true;
        match style {
            Style::Dhalsim => {
                let button = DHALSIM_LOW[usize::from(self.kick)][usize::from(self.strength)];
                let is_near = (world.distance as u16) < button.limit;
                self.variant = if is_near { button.near } else { button.far };
                sounds = !self.kick || is_near;
            }
            // Theirs sound later.
            Style::Guile | Style::Bison => sounds = !self.kick || self.strength < 2,
            _ => {}
        }
        let allowed = self.strength == 0 && low_repeats(style)[usize::from(self.kick)];
        self.revised.repeat = Repeat { allowed, limit: 0, near: self.variant, far: self.variant };
        if style == Style::FeiLong && self.strength == 0 {
            // He forgets to say it, so it is that of his last weak attack standing.
            let (limit, far) = self.revised.own.last_far;
            (self.revised.repeat.limit, self.revised.repeat.far) = (limit, far);
        }
        if sounds {
            self.swing_with_strength(world, self.strength);
        }
        self.start_attack(Attack::Crouching);
        Ok(true)
    }

    /// The attack that throws somebody in the air, if this button can.
    fn air_hold(&self) -> Option<Hold> {
        let (area, variant) = match (self.character.style, self.kick) {
            (Style::Guile, kick) => (2 + u8::from(kick), kick.into()),
            (Style::ChunLi, false) => (1, 5 + self.strength),
            (Style::Cammy, kick) if self.strength == 2 => (2 - u8::from(kick), THROW),
            (Style::Zangief, false) if self.cpu.plays => (3 * (1 + self.strength), 9),
            (Style::Zangief, true) if self.cpu.plays => return None,
            (Style::Zangief, false) => (6, 9),
            (Style::Zangief, true) => (9, 8),
            (Style::Vega, false) => {
                return Some(Hold { directions: SIDES, area: 1, variant: 3 + self.strength });
            }
            _ => return None,
        };
        Some(Hold { directions: NOT_UP, area, variant })
    }

    /// Attacks in the air.
    pub(in crate::fight) fn revised_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_revised_button(world) {
            return Ok(false);
        }
        let style = self.character.style;
        if style == Style::Ryu {
            return self.show_jump_attack(world).map(|()| true);
        }
        let height = self.pixel_y() - Self::GROUND;
        let limits = match style {
            Style::Guile => HIGH_FOR_GUILE,
            Style::Zangief => HIGH_FOR_ZANGIEF,
            _ => HIGH,
        };
        let is_high = !(0..limits[usize::from(self.velocity.1 < 0)]).contains(&height);
        if self.strength > 0
            && is_high
            && let Some(hold) = self.air_hold()
            && self.try_to_hold(world, opponent, hold, true)?
        {
            self.start_attack(Attack::AirThrow(AirThrowPhase::Hold));
            if style == Style::Cammy {
                self.starts_hold_in_air(world)?;
            } else if style == Style::Vega {
                self.starts_air_throw(world)?;
            }
            return Ok(true);
        }
        let moves = self.velocity.0 != 0;
        self.variant = self.strength + if moves { 3 } else { 0 };
        let mut sounds = true;
        match (style, self.kick) {
            (Style::Honda, true) if self.strength == 1 && moves && world.down() => self.variant = 6,
            (Style::Guile, false) => self.variant = self.strength + if moves { 0 } else { 3 },
            (Style::Guile, true) => {
                self.variant =
                    [[0, 2], [1, 3], [4, 5]][usize::from(self.strength)][usize::from(moves)];
            }
            (Style::ChunLi, true) => {
                self.variant =
                    [[0, 5], [3, 6], [4, 7]][usize::from(self.strength)][usize::from(moves)];
                if self.strength == 1 && world.down() {
                    self.variant = if moves { 8 } else { 1 };
                    self.numbered.has_hit = false;
                    self.start_attack(Attack::Stomp);
                }
            }
            (Style::Zangief, false) => {
                (self.variant, sounds) = match (self.strength, moves) {
                    (0, _) => (if moves { 7 } else { 0 }, true),
                    (1, true) => (1, true),
                    (1, false) if world.up() => (2, false),
                    (1, false) => (8, true),
                    (_, false) if world.up() => (4, false),
                    (_, false) => (3, true),
                    (_, true) if world.down() => (6, false),
                    (_, true) => (5, true),
                };
            }
            (Style::Zangief, true) if self.strength < 2 && moves && world.down() => {
                self.variant = 6 + self.strength;
            }
            (Style::Hawk, false) if self.strength > 0 && moves && world.down() => {
                self.variant = 8 - self.strength;
            }
            (Style::DeeJay, true) if self.strength == 0 && moves && world.down() => {
                self.variant = 6;
            }
            (Style::Dhalsim, _) => {
                if self.strength == 2 && height + Self::GROUND >= DRILL_HEIGHT && world.down() {
                    self.variant = 6;
                    self.start_attack(Attack::Stomp);
                    return Ok(true);
                }
                self.variant = 2 * self.strength + u8::from(moves);
                sounds = false;
            }
            _ => {}
        }
        if sounds {
            self.swing_with_strength(world, self.strength);
        }
        let action = self.revised_action(world.program, Place::Air);
        self.show_entry(world.program, action, self.variant)?;
        Ok(true)
    }
}

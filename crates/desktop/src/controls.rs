//! Who plays with what, and with which keys and buttons.

use fightnow_core::{fight::input, game::SECOND_PLAYER};
use sdl3::{gamepad::Button, keyboard::Scancode};

/// What a player can do: the name, and the bit of the input.
pub const ACTIONS: [(&str, u16); 10] = [
    ("Right", input::RIGHT),
    ("Left", input::LEFT),
    ("Down", input::DOWN),
    ("Up", input::UP),
    ("Weak punch", input::LOW_PUNCH),
    ("Medium punch", input::MIDDLE_PUNCH),
    ("Strong punch", input::HIGH_PUNCH),
    ("Weak kick", input::LOW_KICK),
    ("Medium kick", input::MIDDLE_KICK),
    ("Strong kick", input::HIGH_KICK),
];
/// The keys to play of each player, which are always the same.
const STARTS: [&[Scancode]; 2] =
    [&[Scancode::_1, Scancode::Return, Scancode::KpEnter], &[Scancode::_2]];
/// The first of [`ACTIONS`] that is an attack. Gamepads always move with the stick and the pad.
pub const FIRST_ATTACK: usize = 4;

/// What can be pressed in a gamepad for an attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadButton {
    /// Any button.
    Button(Button),
    /// The left trigger, which is not a button.
    LeftTrigger,
    /// The right one.
    RightTrigger,
}

impl PadButton {
    /// A short name, for the settings.
    fn id(self) -> String {
        match self {
            Self::Button(button) => button.string(),
            Self::LeftTrigger => "lefttrigger".into(),
            Self::RightTrigger => "righttrigger".into(),
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        match id {
            "lefttrigger" => Some(Self::LeftTrigger),
            "righttrigger" => Some(Self::RightTrigger),
            _ => Button::from_string(id).map(Self::Button).filter(|button| button.is_free()),
        }
    }

    /// What the player reads. The four main buttons are those of an Xbox gamepad.
    pub fn name(self) -> String {
        match self {
            Self::Button(Button::South) => "A".into(),
            Self::Button(Button::East) => "B".into(),
            Self::Button(Button::West) => "X".into(),
            Self::Button(Button::North) => "Y".into(),
            Self::Button(Button::LeftShoulder) => "LB".into(),
            Self::Button(Button::RightShoulder) => "RB".into(),
            Self::LeftTrigger => "LT".into(),
            Self::RightTrigger => "RT".into(),
            Self::Button(button) => format!("{button:?}"),
        }
    }

    /// Whether it can be chosen. The others move, or open the menu.
    pub fn is_free(self) -> bool {
        use Button::{Back, DPadDown, DPadLeft, DPadRight, DPadUp, Guide, Start};
        !matches!(
            self,
            Self::Button(Back | Guide | Start | DPadDown | DPadLeft | DPadRight | DPadUp)
        )
    }
}

/// Something that a player holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    /// One of the three sets of keys: who plays alone at the keyboard, and two who share it.
    Keys(usize),
    /// The gamepad of a player.
    Pad(usize),
}

/// The keys and buttons of everybody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controls {
    /// There are two players.
    pub two: bool,
    keys: [[Scancode; 10]; 3],
    pads: [[PadButton; 6]; 2],
}

impl Default for Controls {
    fn default() -> Self {
        use Button::{East, North, RightShoulder, South, West};
        use Scancode::{A, C, D, Down, F, G, I, J, K, L, Left, O, Q, R, Right, S, U, Up, W, X, Z};
        let pad = [
            PadButton::Button(West),
            PadButton::Button(North),
            PadButton::Button(RightShoulder),
            PadButton::Button(South),
            PadButton::Button(East),
            PadButton::RightTrigger,
        ];
        Self {
            two: false,
            keys: [
                [Right, Left, Down, Up, A, S, D, Z, X, C],
                [G, D, F, R, W, S, X, Q, A, Z],
                [Right, Left, Down, Up, U, I, O, J, K, L],
            ],
            pads: [pad; 2],
        }
    }
}

impl Controls {
    /// Who uses what, with some gamepads connected. With two players and one gamepad, it is for
    /// the second one, and the first one has the keyboard.
    pub fn devices(&self, pads: usize) -> [(usize, Device); 2] {
        use Device::{Keys, Pad};
        match (self.two, pads) {
            (false, _) => [(0, Keys(0)), (0, Pad(0))],
            (true, 0) => [(0, Keys(1)), (1, Keys(2))],
            (true, 1) => [(0, Keys(0)), (1, Pad(1))],
            (true, _) => [(0, Pad(0)), (1, Pad(1))],
        }
    }

    /// Who has one of the gamepads, of which there are `pads`.
    pub fn owner(&self, pad: usize, pads: usize) -> usize {
        usize::from(self.two && (pads == 1 || pad > 0))
    }

    /// What the players hold. `gamepads` says, for each one, the directions and the buttons.
    pub fn inputs(
        &self,
        key: impl Fn(Scancode) -> bool,
        gamepads: &[(u16, &dyn Fn(PadButton) -> bool)],
    ) -> u32 {
        let mut held = [0; 2];
        for (player, keys) in STARTS.iter().enumerate().take(if self.two { 2 } else { 1 }) {
            if keys.iter().any(|one| key(*one)) {
                held[player] |= input::START;
            }
        }
        for (player, device) in self.devices(gamepads.len()) {
            match device {
                Device::Keys(set) => {
                    for (scancode, (_, bit)) in self.keys[set].iter().zip(ACTIONS) {
                        held[player] |= if key(*scancode) { bit } else { 0 };
                    }
                }
                Device::Pad(pad) => {
                    // One player can use any of them.
                    let mine = |i: usize| !self.two || gamepads.len() == 1 || i == pad;
                    for (_, (directions, button)) in
                        gamepads.iter().enumerate().filter(|(i, _)| mine(*i))
                    {
                        held[player] |= directions;
                        if button(PadButton::Button(Button::Start)) {
                            held[player] |= input::START;
                        }
                        for (chosen, (_, bit)) in
                            self.pads[pad].iter().zip(&ACTIONS[FIRST_ATTACK..])
                        {
                            held[player] |= if button(*chosen) { *bit } else { 0 };
                        }
                    }
                }
            }
        }
        u32::from(held[0]) | u32::from(held[1]) << SECOND_PLAYER
    }

    /// The name of what does an action.
    pub fn name(&self, device: Device, action: usize) -> String {
        match device {
            Device::Keys(set) => self.keys[set][action].name().into(),
            Device::Pad(_) if action < FIRST_ATTACK => "Stick or pad".into(),
            Device::Pad(pad) => self.pads[pad][action - FIRST_ATTACK].name(),
        }
    }

    /// Chooses a key. If something else used it, it gets the one that is left, so that nothing
    /// is without a key.
    pub fn set_key(&mut self, set: usize, action: usize, key: Scancode) {
        let old = core::mem::replace(&mut self.keys[set][action], key);
        // The two who share the keyboard cannot use the same keys.
        let others = if set == 0 { 0..1 } else { 1..3 };
        for other in others {
            for i in 0..ACTIONS.len() {
                if self.keys[other][i] == key && (other, i) != (set, action) {
                    self.keys[other][i] = old;
                }
            }
        }
    }

    /// The same with the button of a gamepad. `action` has to be an attack.
    pub fn set_button(&mut self, pad: usize, action: usize, button: PadButton) {
        let action = action - FIRST_ATTACK;
        let old = core::mem::replace(&mut self.pads[pad][action], button);
        for (i, other) in self.pads[pad].iter_mut().enumerate() {
            if *other == button && i != action {
                *other = old;
            }
        }
    }

    /// Whether a key is for something of the ones who play now.
    pub fn uses_key(&self, key: Scancode) -> bool {
        let sets = if self.two { 0..3 } else { 0..1 };
        self.keys[sets].iter().flatten().any(|one| *one == key)
    }

    /// The same with a button.
    pub fn uses_button(&self, button: PadButton) -> bool {
        self.pads.iter().flatten().any(|one| *one == button)
    }

    /// Goes back to the first keys and buttons.
    pub fn reset(&mut self) {
        *self = Self { two: self.two, ..Self::default() };
    }

    /// The lines for the settings: a name and a value.
    pub fn save(&self) -> Vec<(String, String)> {
        let mut lines = vec![("players".into(), if self.two { "2" } else { "1" }.into())];
        for (i, keys) in self.keys.iter().enumerate() {
            let codes: Vec<_> = keys.iter().map(|key| (*key as i32).to_string()).collect();
            lines.push((format!("keys{i}"), codes.join(" ")));
        }
        for (i, buttons) in self.pads.iter().enumerate() {
            let ids: Vec<_> = buttons.iter().map(|button| button.id()).collect();
            lines.push((format!("gamepad{i}"), ids.join(" ")));
        }
        lines
    }

    /// Reads one of those lines. A wrong one changes nothing.
    pub fn load(&mut self, name: &str, value: &str) {
        if name == "players" {
            self.two = value == "2";
        } else if let Some(i) = name.strip_prefix("keys") {
            let read = |code: &str| code.parse().ok().and_then(Scancode::from_i32);
            if let (Some(keys), Some(new)) = (entry(&mut self.keys, i), list(value, read)) {
                *keys = new;
            }
        } else if let Some(i) = name.strip_prefix("gamepad")
            && let (Some(pad), Some(new)) =
                (entry(&mut self.pads, i), list(value, PadButton::from_id))
        {
            *pad = new;
        }
    }
}

fn entry<'a, T>(all: &'a mut [T], number: &str) -> Option<&'a mut T> {
    all.get_mut(number.parse::<usize>().ok()?)
}

/// Exactly as many as there have to be, or nothing.
fn list<T, const N: usize>(text: &str, read: impl Fn(&str) -> Option<T>) -> Option<[T; N]> {
    text.split(' ').map(read).collect::<Option<Vec<_>>>()?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_BUTTON: &dyn Fn(PadButton) -> bool = &|_| false;

    #[test]
    fn the_only_gamepad_is_for_the_second_of_two_players() {
        let mut controls = Controls::default();
        assert_eq!([(0, 1), (1, 2)].map(|(pad, pads)| controls.owner(pad, pads)), [0, 0]);
        controls.two = true;
        let owners = [(0, 1), (0, 2), (1, 2)].map(|(pad, pads)| controls.owner(pad, pads));
        assert_eq!(owners, [1, 0, 1]);
    }

    #[test]
    fn each_player_has_something_to_play_with() {
        let mut controls = Controls::default();
        let west = |button| button == PadButton::Button(Button::West);
        let (punch, kick) = (u32::from(input::LOW_PUNCH), u32::from(input::MIDDLE_KICK));
        let x = |key| key == Scancode::X;
        assert_eq!(controls.inputs(x, &[]), kick);
        assert_eq!(controls.inputs(x, &[(0, NO_BUTTON), (0, &west)]), kick | punch);
        controls.two = true;
        // X is the strong punch of the first one when they share the keyboard.
        assert_eq!(controls.inputs(x, &[]), u32::from(input::HIGH_PUNCH));
        let left = |key| key == Scancode::Left;
        assert_eq!(controls.inputs(left, &[]), u32::from(input::LEFT) << SECOND_PLAYER);
        assert_eq!(controls.inputs(x, &[(0, &west)]), kick | punch << SECOND_PLAYER);
        assert_eq!(controls.inputs(x, &[(input::UP, &west), (0, NO_BUTTON)]), punch | 8);
    }

    #[test]
    fn each_player_can_start() {
        let mut controls = Controls::default();
        let start = u32::from(input::START);
        let (enter, two) = (|key| key == Scancode::Return, |key| key == Scancode::_2);
        assert_eq!((controls.inputs(enter, &[]), controls.inputs(two, &[])), (start, 0));
        controls.two = true;
        assert_eq!(controls.inputs(two, &[]), start << SECOND_PLAYER);
        let pad = |button| button == PadButton::Button(Button::Start);
        assert_eq!(controls.inputs(|_| false, &[(0, &pad)]), start << SECOND_PLAYER);
    }

    #[test]
    fn a_key_that_was_taken_is_swapped() {
        let mut controls = Controls::default();
        controls.set_key(0, 4, Scancode::S);
        assert_eq!([controls.keys[0][4], controls.keys[0][5]], [Scancode::S, Scancode::A]);
        // The other sets do not play at the same time as that one.
        assert_eq!(controls.keys[1..], Controls::default().keys[1..]);
        controls.set_key(1, 0, Scancode::U);
        assert_eq!((controls.keys[1][0], controls.keys[2][4]), (Scancode::U, Scancode::G));
        controls.set_button(0, 4, PadButton::RightTrigger);
        assert_eq!(controls.name(Device::Pad(0), 4), "RT");
        assert_eq!(controls.name(Device::Pad(0), 9), "X");
        assert_eq!(controls.name(Device::Pad(1), 4), "X");
    }

    #[test]
    fn wrong_settings_change_nothing() {
        let mut controls = Controls::default();
        for (name, value) in [
            ("keys0", "4 5"),
            ("keys9", "4"),
            ("keys1", "a b c d e f g h i j"),
            ("gamepad0", "x"),
            // Those open the menu.
            ("gamepad0", "start back guide a b x"),
            ("other", ""),
        ] {
            controls.load(name, value);
        }
        assert_eq!(controls, Controls::default());
    }
}
